//! Markdown Scripts: CommonMark plus GitHub tables, strikethrough and task lists.

use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::cue::mark_cues;
use super::model::{Block, Cell, ImageSource, ListMarker, Span, SpanStyle};

pub fn parse_markdown(text: &str, base_dir: Option<&Path>) -> Vec<Block> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;
    let mut builder = Builder::new(base_dir);
    for event in Parser::new_ext(text, options) {
        builder.event(event);
    }
    builder.finish()
}

/// An inline piece before it is turned into spans: text, or an image waiting to
/// learn whether it stands alone (an image block) or sits in text (alt text).
enum Inline {
    Span(Span),
    Image { source: ImageSource, alt: String },
}

struct ListContext {
    next_number: Option<u64>,
}

#[derive(Default)]
struct TableBuilder {
    header: Vec<Cell>,
    rows: Vec<Vec<Cell>>,
    row: Vec<Cell>,
    in_head: bool,
}

struct Builder<'a> {
    base_dir: Option<&'a Path>,
    root: Vec<Block>,
    quotes: Vec<Vec<Block>>,
    inline: Vec<Inline>,
    style: StyleStack,
    lists: Vec<ListContext>,
    item_marker: Option<ListMarker>,
    image_alt: Option<(ImageSource, String)>,
    code: Option<String>,
    table: Option<TableBuilder>,
}

#[derive(Default)]
struct StyleStack {
    strong: u32,
    emphasis: u32,
    strikethrough: u32,
    link: u32,
}

impl StyleStack {
    fn current(&self) -> SpanStyle {
        SpanStyle {
            strong: self.strong > 0,
            emphasis: self.emphasis > 0,
            strikethrough: self.strikethrough > 0,
            link: self.link > 0,
            ..SpanStyle::default()
        }
    }
}

impl<'a> Builder<'a> {
    fn new(base_dir: Option<&'a Path>) -> Self {
        Self {
            base_dir,
            root: Vec::new(),
            quotes: Vec::new(),
            inline: Vec::new(),
            style: StyleStack::default(),
            lists: Vec::new(),
            item_marker: None,
            image_alt: None,
            code: None,
            table: None,
        }
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush_paragraph();
        while let Some(quote) = self.quotes.pop() {
            self.push_block(Block::Quote(quote));
        }
        self.root
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(code) => self.push_span(Span::new(
                code.to_string(),
                SpanStyle {
                    code: true,
                    ..self.style.current()
                },
            )),
            Event::Html(html) | Event::InlineHtml(html) => self.text(&html),
            Event::InlineMath(math) | Event::DisplayMath(math) => self.text(&math),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.text("\n"),
            Event::Rule => {
                self.flush_paragraph();
                self.push_block(Block::Rule);
            }
            Event::TaskListMarker(checked) => self.item_marker = Some(ListMarker::Task { checked }),
            Event::FootnoteReference(_) => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph | Tag::Heading { .. } | Tag::HtmlBlock => self.flush_paragraph(),
            Tag::BlockQuote(_) => {
                self.flush_paragraph();
                self.quotes.push(Vec::new());
            }
            Tag::CodeBlock(_) => {
                self.flush_paragraph();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                // Text already in the parent item belongs to the parent, before the nested list.
                self.flush_paragraph();
                self.lists.push(ListContext { next_number: start });
            }
            Tag::Item => {
                self.flush_paragraph();
                let marker = match self.lists.last_mut() {
                    Some(ListContext {
                        next_number: Some(number),
                    }) => {
                        let marker = ListMarker::Ordered(*number);
                        *number += 1;
                        marker
                    }
                    _ => ListMarker::Bullet,
                };
                self.item_marker = Some(marker);
            }
            Tag::Table(_) => {
                self.flush_paragraph();
                self.table = Some(TableBuilder::default());
            }
            Tag::TableHead => {
                if let Some(table) = &mut self.table {
                    table.in_head = true;
                }
            }
            Tag::TableRow | Tag::TableCell => {}
            Tag::Emphasis => self.style.emphasis += 1,
            Tag::Strong => self.style.strong += 1,
            Tag::Strikethrough => self.style.strikethrough += 1,
            Tag::Link { .. } => self.style.link += 1,
            Tag::Image { dest_url, .. } => {
                self.image_alt = Some((self.image_source(&dest_url), String::new()));
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.flush_paragraph(),
            TagEnd::Heading(level) => {
                let spans = self.take_spans();
                self.push_block(Block::Heading {
                    level: level as u8,
                    spans,
                });
            }
            TagEnd::BlockQuote(_) => {
                self.flush_paragraph();
                if let Some(quote) = self.quotes.pop() {
                    self.push_block(Block::Quote(quote));
                }
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    self.push_block(Block::Code(code.trim_end_matches('\n').to_owned()));
                }
            }
            TagEnd::List(_) => {
                self.flush_paragraph();
                self.lists.pop();
                // Back inside a parent item: its remaining text continues without a marker.
                self.item_marker = (!self.lists.is_empty()).then_some(ListMarker::Continuation);
            }
            TagEnd::Item => {
                self.flush_paragraph();
                self.item_marker = None;
            }
            TagEnd::TableCell => {
                let cell = self.take_spans();
                if let Some(table) = &mut self.table {
                    table.row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(table) = &mut self.table {
                    table.header = std::mem::take(&mut table.row);
                    table.in_head = false;
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table
                    && !table.in_head
                {
                    let row = std::mem::take(&mut table.row);
                    table.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.push_block(Block::Table {
                        header: table.header,
                        rows: table.rows,
                    });
                }
            }
            TagEnd::Emphasis => self.style.emphasis = self.style.emphasis.saturating_sub(1),
            TagEnd::Strong => self.style.strong = self.style.strong.saturating_sub(1),
            TagEnd::Strikethrough => {
                self.style.strikethrough = self.style.strikethrough.saturating_sub(1)
            }
            TagEnd::Link => self.style.link = self.style.link.saturating_sub(1),
            TagEnd::Image => {
                if let Some((source, alt)) = self.image_alt.take() {
                    self.inline.push(Inline::Image { source, alt });
                }
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
        } else if let Some((_, alt)) = &mut self.image_alt {
            alt.push_str(text);
        } else {
            self.push_span(Span::new(text, self.style.current()));
        }
    }

    fn push_span(&mut self, span: Span) {
        self.inline.push(Inline::Span(span));
    }

    fn image_source(&self, dest: &str) -> ImageSource {
        if dest.contains("://") {
            return ImageSource::Remote(dest.to_owned());
        }
        let path = Path::new(dest);
        let resolved = match self.base_dir {
            Some(dir) if path.is_relative() => dir.join(path),
            _ => path.to_path_buf(),
        };
        ImageSource::File(resolved)
    }

    /// Turns pending inline content into spans. Images become their alt text.
    fn take_spans(&mut self) -> Vec<Span> {
        let spans = self
            .inline
            .drain(..)
            .map(|inline| match inline {
                Inline::Span(span) => span,
                Inline::Image { alt, .. } => Span::plain(alt),
            })
            .collect();
        mark_cues(spans)
    }

    /// Ends the current run of inline text as a paragraph, list item, or image blocks.
    fn flush_paragraph(&mut self) {
        let marker = self.item_marker.take();
        if self.inline.is_empty() {
            // An item with no text of its own (for example only a nested list) keeps its marker.
            if let Some(marker) = marker {
                self.item_marker = Some(marker);
            }
            return;
        }
        if marker.is_none() && self.only_images() {
            let images: Vec<_> = self.inline.drain(..).collect();
            for inline in images {
                if let Inline::Image { source, alt } = inline {
                    self.push_block(Block::Image { source, alt });
                }
            }
            return;
        }
        let spans = self.take_spans();
        let block = match marker {
            Some(marker) => Block::ListItem {
                depth: u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(u8::MAX),
                marker,
                spans,
            },
            None => Block::Paragraph(spans),
        };
        let was_list_item = matches!(block, Block::ListItem { .. });
        self.push_block(block);
        if was_list_item {
            // Further paragraphs in the same item continue without a new marker.
            self.item_marker = Some(ListMarker::Continuation);
        }
    }

    fn only_images(&self) -> bool {
        self.inline.iter().all(|inline| match inline {
            Inline::Image { .. } => true,
            Inline::Span(span) => span.text.trim().is_empty(),
        }) && self
            .inline
            .iter()
            .any(|i| matches!(i, Inline::Image { .. }))
    }

    fn push_block(&mut self, block: Block) {
        match self.quotes.last_mut() {
            Some(quote) => quote.push(block),
            None => self.root.push(block),
        }
    }
}
