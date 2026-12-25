//! Lays a parsed Script out for the Prompter window: positioned text, images, tables and rules.

use std::sync::Arc;

use eframe::egui::{self, Galley, text::CCursor, text::LayoutJob};

use crate::reading::Anchors;
use crate::script::{Block, Cell, ImageSource, ListMarker, Span};
use crate::voice::ScriptWords;
use crate::voice::words::tokenize;

use super::fonts;

/// Visual settings the layout depends on.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle {
    pub font: crate::settings::ReadingFont,
    pub font_size: f32,
    pub color: egui::Color32,
    pub cue_color: egui::Color32,
    pub link_color: egui::Color32,
}

/// A positioned table cell, relative to the table's top-left corner.
pub struct PlacedCell {
    pub rect: egui::Rect,
    pub galley: Arc<Galley>,
}

pub enum Content {
    Text(Arc<Galley>),
    Code(Arc<Galley>),
    Image {
        texture: egui::load::SizedTexture,
    },
    Table {
        cells: Vec<PlacedCell>,
        size: egui::Vec2,
    },
    Rule,
}

/// One laid-out piece, positioned relative to the top-left of the Script.
pub struct Placed {
    /// Which top-level Script block this came from.
    pub block_index: usize,
    pub top: f32,
    pub x: f32,
    pub height: f32,
    /// Quote nesting, drawn as bars on the left.
    pub quote_depth: u8,
    /// A list marker drawn to the left of `x`.
    pub marker: Option<Arc<Galley>>,
    pub content: Content,
}

/// The whole Script, laid out at one width.
pub struct ScriptLayout {
    pub items: Vec<Placed>,
    /// The scroll offset that puts the last line on the Reading line.
    pub end_offset: f32,
    /// Top of each top-level block, in Script order.
    pub block_tops: Vec<f32>,
}

impl ScriptLayout {
    /// `spoken` is how many of the Script's spoken words the presenter has already said.
    /// They are drawn greyed. Zero greys nothing.
    pub fn build(
        ctx: &egui::Context,
        blocks: &[Block],
        style: TextStyle,
        wrap_width: f32,
        spoken: usize,
    ) -> Self {
        let mut builder = LayoutBuilder {
            ctx,
            style,
            wrap_width: wrap_width.max(style.font_size * 4.0),
            items: Vec::new(),
            cursor: 0.0,
            spoken,
            seen: 0,
        };
        let mut block_tops = Vec::with_capacity(blocks.len());
        for (index, block) in blocks.iter().enumerate() {
            block_tops.push(builder.cursor);
            builder.block(index, block, 0, 0.0);
        }
        let end_offset = builder.end_offset();
        Self {
            items: builder.items,
            end_offset,
            block_tops,
        }
    }

    /// How tall the line of text at scroll `offset` is: headings are taller than the rest.
    /// `None` when that spot isn't text.
    pub fn line_height_at(&self, offset: f32) -> Option<f32> {
        let item = self.items.iter().rev().find(|i| i.top <= offset + 0.5)?;
        match &item.content {
            Content::Text(galley) => galley.rows.first().map(|row| row.rect().height()),
            _ => None,
        }
    }

    /// Jump targets: every laid-out item is a paragraph stop, every heading a Section stop.
    pub fn anchors(&self, blocks: &[Block]) -> Anchors {
        let paragraphs = self.items.iter().map(|item| item.top).collect();
        let sections = blocks
            .iter()
            .zip(&self.block_tops)
            .filter(|(block, _)| block.is_section_start())
            .map(|(_, top)| *top)
            .collect();
        Anchors::new(paragraphs, sections)
    }

    /// The words a presenter reads aloud, each with the offset that puts its line on the
    /// Reading line, for Voice follow. Code blocks and tables are left out.
    pub fn spoken_words(&self) -> ScriptWords {
        let mut words = ScriptWords::default();
        for item in &self.items {
            if let Content::Text(galley) = &item.content {
                words.push_text(galley.text(), |at| {
                    item.top + galley.pos_from_cursor(CCursor::new(at)).min.y
                });
            }
        }
        words
    }
}

/// `format` with its colours faded, for words already said.
fn dimmed(mut format: egui::TextFormat) -> egui::TextFormat {
    format.color = format.color.gamma_multiply(SAID_STRENGTH);
    format.underline.color = format.underline.color.gamma_multiply(SAID_STRENGTH);
    format.strikethrough.color = format.strikethrough.color.gamma_multiply(SAID_STRENGTH);
    format
}

struct LayoutBuilder<'a> {
    ctx: &'a egui::Context,
    style: TextStyle,
    wrap_width: f32,
    items: Vec<Placed>,
    cursor: f32,
    /// Spoken words the presenter has already said.
    spoken: usize,
    /// Spoken words laid out so far, in the order Voice follow counts them.
    seen: usize,
}

/// Height of a line of text, as a multiple of its size: roomy enough to read from afar.
pub(super) const LINE_HEIGHT: f32 = 1.4;

/// How much of its colour already-said text keeps.
const SAID_STRENGTH: f32 = 0.38;

/// Where greying ends in `text` when its first `said` spoken words have been said: the
/// `char` index the next word starts at (or the end, if all were). `None` greys nothing.
fn said_boundary(text: &str, said: usize) -> Option<usize> {
    if said == 0 {
        return None;
    }
    let tokens = tokenize(text);
    Some(
        tokens
            .get(said)
            .map_or_else(|| text.chars().count(), |next| next.char_index),
    )
}

impl LayoutBuilder<'_> {
    fn gap(&self) -> f32 {
        self.style.font_size * 0.75
    }

    fn indent_step(&self) -> f32 {
        self.style.font_size * 1.2
    }

    fn block(&mut self, index: usize, block: &Block, quote_depth: u8, x: f32) {
        let width = self.wrap_width - x;
        let size = self.style.font_size;
        match block {
            Block::Heading { level, spans } => {
                let scale = match level {
                    1 => 1.5,
                    2 => 1.3,
                    3 => 1.15,
                    _ => 1.0,
                };
                let galley = self.spoken_text(spans, size * scale, true, width);
                self.push(index, quote_depth, x, None, Content::Text(galley));
            }
            Block::Paragraph(spans) => {
                let galley = self.spoken_text(spans, size, false, width);
                self.push(index, quote_depth, x, None, Content::Text(galley));
            }
            Block::ListItem {
                depth,
                marker,
                spans,
            } => {
                let indent = x + self.indent_step() * f32::from(depth + 1);
                let marker = self.marker(*marker);
                let galley = self.spoken_text(spans, size, false, self.wrap_width - indent);
                self.push(index, quote_depth, indent, marker, Content::Text(galley));
            }
            Block::Quote(children) => {
                let inner_x = x + self.indent_step();
                for child in children {
                    self.block(index, child, quote_depth + 1, inner_x);
                }
            }
            Block::Code(code) => {
                let job = LayoutJob::simple(
                    code.clone(),
                    egui::FontId::monospace(size * 0.8),
                    self.style.color,
                    width,
                );
                let galley = self.ctx.fonts_mut(|f| f.layout_job(job));
                self.push(index, quote_depth, x, None, Content::Code(galley));
            }
            Block::Table { header, rows } => {
                let content = self.table(header, rows, width);
                self.push(index, quote_depth, x, None, content);
            }
            Block::Image { source, alt } => {
                let content = match self.image(source, width) {
                    Some(texture) => Content::Image { texture },
                    None => Content::Text(self.spoken_text(
                        &[Span::plain(format!("[image: {alt}]"))],
                        size,
                        false,
                        width,
                    )),
                };
                self.push(index, quote_depth, x, None, content);
            }
            Block::Rule => self.push(index, quote_depth, x, None, Content::Rule),
        }
    }

    fn push(
        &mut self,
        block_index: usize,
        quote_depth: u8,
        x: f32,
        marker: Option<Arc<Galley>>,
        content: Content,
    ) {
        let height = match &content {
            Content::Text(galley) | Content::Code(galley) => galley.size().y,
            Content::Image { texture } => texture.size.y,
            Content::Table { size, .. } => size.y,
            Content::Rule => self.style.font_size * 0.5,
        };
        self.items.push(Placed {
            block_index,
            top: self.cursor,
            x,
            height,
            quote_depth,
            marker,
            content,
        });
        self.cursor += height + self.gap();
    }

    fn end_offset(&self) -> f32 {
        let Some(last) = self.items.last() else {
            return 0.0;
        };
        match &last.content {
            Content::Text(galley) | Content::Code(galley) => {
                last.top + galley.rows.last().map_or(0.0, |row| row.rect().top())
            }
            _ => last.top,
        }
    }

    /// Like [`Self::text`] for a piece Voice follow counts: the words already said are
    /// greyed. Every such piece goes through here, in order, to keep the count in step
    /// with [`ScriptLayout::spoken_words`].
    fn spoken_text(&mut self, spans: &[Span], size: f32, bold: bool, width: f32) -> Arc<Galley> {
        if self.spoken == 0 {
            return self.text(spans, size, bold, width);
        }
        let whole: String = spans.iter().map(|span| span.text.as_str()).collect();
        let count = tokenize(&whole).len();
        let said = self.spoken.saturating_sub(self.seen).min(count);
        self.seen += count;
        let Some(boundary) = said_boundary(&whole, said) else {
            return self.text(spans, size, bold, width);
        };
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        let mut start = 0;
        for span in spans {
            let length = span.text.chars().count();
            let format = self.format(span, size, bold);
            // How many of this span's chars come before the boundary.
            let grey = boundary.saturating_sub(start).min(length);
            let split = span
                .text
                .char_indices()
                .nth(grey)
                .map_or(span.text.len(), |(at, _)| at);
            let (said_part, rest) = span.text.split_at(split);
            if !said_part.is_empty() {
                job.append(said_part, 0.0, dimmed(format.clone()));
            }
            if !rest.is_empty() {
                job.append(rest, 0.0, format);
            }
            start += length;
        }
        self.ctx.fonts_mut(|f| f.layout_job(job))
    }

    fn text(&self, spans: &[Span], size: f32, bold: bool, width: f32) -> Arc<Galley> {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        for span in spans {
            job.append(&span.text, 0.0, self.format(span, size, bold));
        }
        self.ctx.fonts_mut(|f| f.layout_job(job))
    }

    fn format(&self, span: &Span, size: f32, bold: bool) -> egui::TextFormat {
        let style = span.style;
        let font_id = if style.code {
            egui::FontId::monospace(size * 0.9)
        } else {
            egui::FontId::new(
                size,
                fonts::family(
                    self.style.font,
                    bold || style.strong || style.cue,
                    style.emphasis,
                ),
            )
        };
        let color = if style.cue {
            self.style.cue_color
        } else if style.link {
            self.style.link_color
        } else {
            self.style.color
        };
        let line = egui::Stroke::new((size / 20.0).max(1.0), color);
        egui::TextFormat {
            font_id,
            color,
            line_height: Some(size * LINE_HEIGHT),
            valign: egui::Align::Center,
            strikethrough: if style.strikethrough {
                line
            } else {
                egui::Stroke::NONE
            },
            underline: if style.link { line } else { egui::Stroke::NONE },
            background: if style.code {
                egui::Color32::from_white_alpha(24)
            } else {
                egui::Color32::TRANSPARENT
            },
            ..Default::default()
        }
    }

    fn marker(&self, marker: ListMarker) -> Option<Arc<Galley>> {
        let text = match marker {
            ListMarker::Bullet => "•".to_owned(),
            ListMarker::Ordered(number) => format!("{number}."),
            ListMarker::Task { checked: true } => "☑".to_owned(),
            ListMarker::Task { checked: false } => "☐".to_owned(),
            ListMarker::Continuation => return None,
        };
        Some(self.text(
            &[Span::plain(text)],
            self.style.font_size,
            false,
            f32::INFINITY,
        ))
    }

    fn table(&self, header: &[Cell], rows: &[Vec<Cell>], width: f32) -> Content {
        let columns = header
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0))
            .max(1);
        let pad = self.style.font_size * 0.3;
        let cell_width = width / columns as f32 - 2.0 * pad;
        let size = self.style.font_size * 0.85;

        let mut laid_rows: Vec<Vec<Arc<Galley>>> = Vec::new();
        for (row_index, row) in std::iter::once(header)
            .chain(rows.iter().map(Vec::as_slice))
            .enumerate()
        {
            let is_header = row_index == 0;
            let galleys = (0..columns)
                .map(|col| {
                    let spans = row.get(col).map(Vec::as_slice).unwrap_or(&[]);
                    self.text(spans, size, is_header, cell_width)
                })
                .collect();
            laid_rows.push(galleys);
        }

        let col_widths: Vec<f32> = (0..columns)
            .map(|col| {
                laid_rows
                    .iter()
                    .map(|row| row[col].size().x)
                    .fold(0.0, f32::max)
                    + 2.0 * pad
            })
            .collect();

        let mut cells = Vec::new();
        let mut y = 0.0;
        for row in laid_rows {
            let row_height = row.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * pad;
            let mut x = 0.0;
            for (col, galley) in row.into_iter().enumerate() {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(x, y),
                    egui::vec2(col_widths[col], row_height),
                );
                cells.push(PlacedCell { rect, galley });
                x += col_widths[col];
            }
            y += row_height;
        }
        Content::Table {
            cells,
            size: egui::vec2(col_widths.iter().sum(), y),
        }
    }

    /// The image's texture, scaled to fit, or `None` to show its alt text.
    fn image(&self, source: &ImageSource, max_width: f32) -> Option<egui::load::SizedTexture> {
        let ImageSource::File(path) = source else {
            return None;
        };
        let uri = format!("file://{}", path.display());
        let poll = self
            .ctx
            .try_load_texture(
                &uri,
                egui::TextureOptions::LINEAR,
                egui::SizeHint::default(),
            )
            .ok()?;
        let egui::load::TexturePoll::Ready { texture } = poll else {
            // Still loading: show alt text this frame. The loader repaints when ready.
            return None;
        };
        let max = egui::vec2(max_width, self.style.font_size * 8.0);
        let scale = (max.x / texture.size.x)
            .min(max.y / texture.size.y)
            .min(1.0);
        Some(egui::load::SizedTexture::new(
            texture.id,
            texture.size * scale,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_said_greys_nothing() {
        assert_eq!(said_boundary("Good morning everyone", 0), None);
    }

    #[test]
    fn greying_stops_where_the_next_word_starts() {
        // "Good morning " is 13 chars, so "everyone" starts at 13.
        assert_eq!(said_boundary("Good morning everyone", 2), Some(13));
        assert_eq!(said_boundary("Good morning everyone", 1), Some(5));
    }

    #[test]
    fn a_fully_said_piece_is_greyed_to_the_end() {
        assert_eq!(said_boundary("Good morning", 2), Some(12));
        assert_eq!(said_boundary("Good morning", 9), Some(12));
    }

    #[test]
    fn cues_between_words_are_not_counted_as_said_words() {
        // Cues aren't spoken, so two said words stop before "welcome", after the cue.
        let text = "Good morning [PAUSE] welcome";
        assert_eq!(said_boundary(text, 2), Some(21));
    }
}
