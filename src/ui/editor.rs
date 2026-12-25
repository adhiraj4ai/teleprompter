//! The Script drawer, and the actions every part of the window reports.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::{Binding, HotkeyAction};
use crate::platform::{SHARE_TIP, ShareSafety};
use crate::reading::{Jump, SpeedLevel};

use super::icons::Icon;
use super::layout::{ScriptLayout, TextStyle};
use super::menu::{self, MenuItem, keys};
use super::widgets::IconButton;
use super::{fonts, prompter, theme};
use crate::script::edit::{self, Format};
use crate::script::{
    ScriptDocument, ScriptFormat, ScriptStats, SourceRun, SourceStyle, highlight_markdown, stats,
};
use crate::settings::{Appearance, MouseActions, ReadingFont};

/// What the presenter asked for this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorAction {
    Open,
    OpenPath(PathBuf),
    New,
    Save,
    SaveAs,
    Quit,
    /// The editor buffer changed.
    TextChanged,
    TogglePlay,
    Faster,
    Slower,
    /// Pick a Scroll speed level directly.
    SetSpeed(u8),
    SetCountdown(bool),
    /// Pause when the presenter clicks into another app.
    SetPauseOnBlur(bool),
    /// Dock the Prompter under the camera, or put it back where it was.
    ToggleUnderCamera,
    /// A target length for the talk, in seconds, or none.
    SetTarget(Option<u32>),
    /// Pick the speed that finishes the Script at the target length.
    FitSpeedToTarget,
    /// Load the Script's file again, dropping edits made here.
    ReloadFromDisk,
    /// Save the Script by itself a moment after typing stops.
    SetAutosave(bool),
    /// Keep the windows out of screen shares, or let them show.
    SetHideFromShares(bool),
    /// Scroll with the presenter's voice, or at the Scroll speed.
    SetVoiceFollow(bool),
    /// Pick the Whisper model file Voice follow uses.
    ChooseVoiceModel,
    /// Use one of the offered speech models, downloading it if it isn't here yet.
    SelectVoiceModel(crate::voice::SpeechModel),
    /// Stop downloading a speech model.
    CancelModelDownload,
    /// Bring back the untitled Script kept from last time.
    RestoreRecovery,
    /// Throw away the untitled Script kept from last time.
    DiscardRecovery,
    /// A presentation clicker button was pressed.
    Clicker(crate::settings::clicker::ClickerAction),
    /// New clicker settings: the preset, or a custom key cleared.
    SetClicker(crate::settings::clicker::Clicker),
    /// A custom clicker key was pressed while setting one.
    SetClickerKey(
        crate::settings::clicker::ClickerAction,
        crate::settings::clicker::ClickerKey,
    ),
    /// Carry on when the presenter comes back after an outside-click pause.
    SetResumeOnFocus(bool),
    Jump(Jump),
    /// Scrub to this fraction (0.0 to 1.0) of the Script.
    Seek(f32),
    /// Go to the start of Section `index`, counted from 0.
    GoToSection(usize),
    FontLarger,
    FontSmaller,
    FontReset,
    SetAppearance(Appearance),
    SetMouse(MouseActions),
    /// Bind (or with `None`, unbind) a global hotkey.
    SetHotkey(HotkeyAction, Option<Binding>),
    ResetHotkeys,
    /// Go ahead with a binding that needs an OS permission.
    AllowPermission,
    SetPrompterVisible(bool),
    ShowShareTip,
    DismissShareTip,
    TestShare,
    SaveThenContinue,
    DiscardThenContinue,
    OpenLossy,
    /// Go to the Section the presenter was in last time.
    Resume,
    ClearRecent,
    CancelChoice,
}

/// A question waiting for the presenter's answer before the app goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingChoice<Next> {
    UnsavedChanges {
        name: String,
        then: Next,
    },
    OpenLossy {
        path: PathBuf,
    },
    /// Offer to go back to Section `section`, titled `title`.
    Resume {
        title: String,
        section: usize,
    },
    /// Explain the permission `binding` needs before binding it to `action`.
    HotkeyPermission {
        action: HotkeyAction,
        binding: Binding,
    },
    /// The safe-setup advice for screen sharing.
    ShareTip,
    /// The Script's file was changed by another app while it has unsaved edits here.
    ChangedOnDisk {
        name: String,
    },
    /// An untitled Script was kept from last time: bring it back?
    RecoverUntitled {
        text: String,
    },
}

/// What the editor shows about screen-share safety.
#[derive(Debug, Clone, Copy)]
pub struct ShareView {
    pub safety: ShareSafety,
    /// "Test my share" exists on this OS.
    pub test_available: bool,
    pub test_running: bool,
}

/// Narrower than this, the editor and the Preview take turns instead of sitting side by side.
const SPLIT_WIDTH: f32 = 700.0;

/// The Script pop-up: one row of file buttons, one of formatting, and the text with a live
/// Preview beside it.
pub fn script_popup(
    ui: &mut egui::Ui,
    document: &ScriptDocument,
    speed: SpeedLevel,
    autosave: bool,
    buffer: &mut String,
    recent: &[PathBuf],
    actions: &mut Vec<EditorAction>,
) {
    let markdown = document.format() == ScriptFormat::Markdown;
    let ctx = ui.ctx().clone();
    if markdown && ui.input_mut(|i| i.consume_shortcut(&keys::PREVIEW)) {
        toggle_preview(&ctx);
    }
    let wide = ui.available_width() >= SPLIT_WIDTH;
    // Side by side from the start when there's room; otherwise only when asked for.
    let wanted = ctx.data(|d| d.get_temp::<bool>(preview_id()));
    let preview = markdown && wanted.unwrap_or(wide);
    ctx.data_mut(|d| d.insert_temp(preview_id().with("shown"), preview));

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        open_buttons(ui, recent, actions);
        ui.add_space(6.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui
                .add(IconButton::new(Icon::Save, "Save (⌘S)").label("Save"))
                .clicked()
            {
                actions.push(EditorAction::Save);
            }
            if markdown {
                let tip = match (preview, wide) {
                    (true, true) => "Hide the Preview (⌘⇧P)",
                    (true, false) => "Back to editing (⌘⇧P)",
                    (false, _) => "Preview how it reads (⌘⇧P)",
                };
                if ui
                    .add(IconButton::new(Icon::Preview, tip).selected(preview))
                    .clicked()
                {
                    toggle_preview(ui.ctx());
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                document_status(ui, document, autosave);
            });
        });
    });
    let writing = !preview || wide;
    if writing {
        ui.add_space(2.0);
        format_bar(ui, markdown, buffer, actions);
    }
    ui.add_space(6.0);
    egui::Panel::bottom("script-stats")
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(6, 6)))
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(stats_line(stats(document.blocks()), speed))
                    .small()
                    .weak(),
            )
            .on_hover_text(
                "Spoken words only: headings, code and Cues aren't counted. \
                 The time is at the current Scroll speed.",
            );
        });

    let area = ui.available_rect_before_wrap();
    let (left, right) = if preview && wide {
        area.split_left_right_at_fraction(0.5)
    } else {
        (area, area)
    };
    let mut scrolled_to = None;
    if writing {
        let mut pane = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("write")
                .max_rect(left.shrink2(egui::vec2(4.0, 0.0))),
        );
        scrolled_to = text_pane(&mut pane, markdown, buffer, actions);
    }
    if preview {
        let mut pane = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("read")
                .max_rect(right.shrink2(egui::vec2(4.0, 0.0))),
        );
        pane.painter()
            .rect_filled(right, 12.0, egui::Color32::from_white_alpha(8));
        markdown_preview(&mut pane, document.blocks(), scrolled_to);
    }
    ui.advance_cursor_after_rect(area);
}

/// The file's name, and whether it's saved.
fn document_status(ui: &mut egui::Ui, document: &ScriptDocument, autosave: bool) {
    let name = document.display_name();
    let (text, tip, color) = if document.is_dirty() && autosave && document.path().is_some() {
        (
            format!("{name} · Saving…"),
            "Saves by itself a moment after you stop typing".to_owned(),
            ui.visuals().weak_text_color(),
        )
    } else if document.is_dirty() {
        (
            format!("● {name}"),
            "Unsaved changes".to_owned(),
            ui.visuals().warn_fg_color,
        )
    } else {
        let tip = document.path().map_or_else(
            || "Nothing to save yet".to_owned(),
            |path| {
                format!(
                    "{}\nEdits made in other apps show up here by themselves.",
                    path.display()
                )
            },
        );
        (name, tip, egui::Color32::from_gray(190))
    };
    ui.add(egui::Label::new(egui::RichText::new(text).color(color)).truncate())
        .on_hover_text(tip);
}

fn editor_id() -> egui::Id {
    egui::Id::unique("script-text")
}

/// Buttons that write the markup, so nobody has to know Markdown.
fn format_bar(
    ui: &mut egui::Ui,
    markdown: bool,
    buffer: &mut String,
    actions: &mut Vec<EditorAction>,
) {
    use egui::{Key, KeyboardShortcut, Modifiers};
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut button = |ui: &mut egui::Ui, text: egui::RichText, tip: &str, format: Format| {
            let button = egui::Button::new(text.size(13.0))
                .corner_radius(8)
                .min_size(egui::vec2(30.0, 26.0))
                .stroke(egui::Stroke::NONE);
            if ui.add(button).on_hover_text(tip).clicked() {
                chosen = Some(format);
            }
        };
        let text = |t: &str| egui::RichText::new(t).color(egui::Color32::from_gray(225));
        if markdown {
            button(ui, text("Title"), "A big heading (#)", Format::Heading(1));
            button(
                ui,
                text("Topic"),
                "A heading you can jump to (##)",
                Format::Heading(2),
            );
            button(
                ui,
                text("B").family(fonts::family(ReadingFont::Hyperlegible, true, false)),
                "Bold (⌘B)",
                Format::Bold,
            );
            button(
                ui,
                text("I").family(fonts::family(ReadingFont::Hyperlegible, false, true)),
                "Italic (⌘I)",
                Format::Italic,
            );
            button(ui, text("• List"), "Bullet points", Format::Bullets);
        }
        button(
            ui,
            text("Pause").color(theme::CUE),
            "Drop in a [PAUSE] Cue: shown, never counted as a word",
            Format::Pause,
        );
    });
    if markdown {
        ui.input_mut(|i| {
            for (key, format) in [(Key::B, Format::Bold), (Key::I, Format::Italic)] {
                if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, key)) {
                    chosen = Some(format);
                }
            }
        });
    }
    if let Some(format) = chosen {
        format_selection(ui.ctx(), buffer, format);
        actions.push(EditorAction::TextChanged);
    }
}

/// Applies `format` where the cursor is, and puts the cursor back so typing carries on.
fn format_selection(ctx: &egui::Context, buffer: &mut String, format: Format) {
    use egui::text::{CCursor, CCursorRange};
    let id = editor_id();
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    // Never clicked in yet: add to the end.
    let end = buffer.chars().count();
    let selection = state.cursor.char_range().map_or(end..end, |range| {
        let range = range.as_sorted_char_range();
        range.start.0..range.end.0
    });
    let edited = edit::apply(buffer, selection, format);
    *buffer = edited.text;
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(edited.selection.start),
        CCursor::new(edited.selection.end),
    )));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// The text being written. Returns how far down it's scrolled (0 to 1) when that changed.
fn text_pane(
    ui: &mut egui::Ui,
    markdown: bool,
    buffer: &mut String,
    actions: &mut Vec<EditorAction>,
) -> Option<f32> {
    let output = egui::ScrollArea::vertical()
        .id_salt("script-write")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                let mut job = if markdown {
                    markdown_job(ui, text.as_str())
                } else {
                    plain_job(text.as_str(), fonts::current(ui.ctx()))
                };
                job.wrap.max_width = wrap;
                ui.fonts_mut(|fonts| fonts.layout_job(job))
            };
            let edit = egui::TextEdit::multiline(buffer)
                .id(editor_id())
                .hint_text("Type or paste your Script here, or drop a file on this window.")
                .desired_width(f32::INFINITY)
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6)))
                .lock_focus(true)
                .layouter(&mut layouter);
            if ui.add_sized(ui.available_size(), edit).changed() {
                actions.push(EditorAction::TextChanged);
            }
        });
    let room = output.content_size.y - output.inner_rect.height();
    let fraction = if room > 1.0 {
        (output.state.clamped_offset().y / room).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let id = editor_id().with("scrolled");
    let before = ui.data(|d| d.get_temp::<f32>(id));
    ui.data_mut(|d| d.insert_temp(id, fraction));
    (before != Some(fraction)).then_some(fraction)
}

/// Where the Script editor keeps whether the presenter asked for the Preview, so the menu
/// bar can flip it. Unset until they do.
pub fn preview_id() -> egui::Id {
    egui::Id::unique("script-preview")
}

/// Whether the Script editor is showing the Preview.
pub fn preview_shown(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(preview_id().with("shown"))
            .unwrap_or(false)
    })
}

/// Shows or hides the Script editor's Preview.
pub fn toggle_preview(ctx: &egui::Context) {
    let shown = preview_shown(ctx);
    ctx.data_mut(|d| d.insert_temp(preview_id(), !shown));
}

/// Body text size in the Script editor.
const EDITOR_FONT: f32 = 16.0;
/// Line height in the Script editor, as a multiple of the text size.
const EDITOR_LINE: f32 = 1.5;

/// A plain-text Script: one even style, nothing interpreted.
fn plain_job(text: &str, font: ReadingFont) -> egui::text::LayoutJob {
    let mut format = egui::TextFormat::simple(
        egui::FontId::new(EDITOR_FONT, fonts::family(font, false, false)),
        egui::Color32::from_gray(225),
    );
    format.line_height = Some(EDITOR_FONT * EDITOR_LINE);
    egui::text::LayoutJob::single_section(text.to_owned(), format)
}

/// A Markdown Script, styled as it's typed. The parse is cached by the text's hash, so
/// redrawing without edits doesn't parse again.
fn markdown_job(ui: &egui::Ui, text: &str) -> egui::text::LayoutJob {
    let font = fonts::current(ui.ctx());
    let hash = egui::util::hash(text);
    let id = egui::Id::unique("script-highlight-cache");
    let runs = ui.data_mut(
        |d| match d.get_temp::<(u64, std::sync::Arc<Vec<SourceRun>>)>(id) {
            Some((cached, runs)) if cached == hash => runs,
            _ => {
                let runs = std::sync::Arc::new(highlight_markdown(text));
                d.insert_temp(id, (hash, runs.clone()));
                runs
            }
        },
    );
    let mut job = egui::text::LayoutJob::default();
    for run in runs.iter() {
        job.append(
            &text[run.range.clone()],
            0.0,
            source_format(run.style, font),
        );
    }
    if runs.is_empty() {
        job.append(text, 0.0, source_format(SourceStyle::default(), font));
    }
    job
}

/// How one kind of Markdown source text looks in the editor.
pub fn source_format(style: SourceStyle, font: ReadingFont) -> egui::TextFormat {
    let size = match style.heading {
        1 => EDITOR_FONT * 1.6,
        2 => EDITOR_FONT * 1.35,
        3 => EDITOR_FONT * 1.15,
        _ => EDITOR_FONT,
    };
    let bold = style.strong || style.heading > 0;
    let family = if style.code && style.heading == 0 {
        egui::FontFamily::Monospace
    } else {
        fonts::family(font, bold, style.emphasis)
    };
    let size = if style.code { size * 0.92 } else { size };
    let mut color = if style.heading > 0 {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_gray(225)
    };
    if style.quote {
        color = egui::Color32::from_gray(170);
    }
    if style.link {
        color = theme::ACCENT;
    }
    if style.list_marker {
        color = theme::ACCENT;
    }
    if style.cue {
        color = theme::CUE;
    }
    if style.syntax {
        color = egui::Color32::from_white_alpha(70);
    }
    let mut format = egui::TextFormat::simple(egui::FontId::new(size, family), color);
    format.line_height = Some(size * EDITOR_LINE);
    if style.code && !style.syntax {
        format.background = egui::Color32::from_white_alpha(16);
    }
    if style.strikethrough && !style.syntax {
        format.strikethrough = egui::Stroke::new(1.0, color);
    }
    if style.link && !style.syntax {
        format.underline = egui::Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.6));
    }
    format
}

/// The Script as the Prompter will show it, without the markup, using the Prompter's
/// own layout at a comfortable reading size. Follows the text pane to `scroll_to` (0 to 1)
/// when that moves, and scrolls freely otherwise.
fn markdown_preview(ui: &mut egui::Ui, blocks: &[crate::script::Block], scroll_to: Option<f32>) {
    let room_id = preview_id().with("room");
    let room = ui.data(|d| d.get_temp::<f32>(room_id).unwrap_or(0.0));
    let mut area = egui::ScrollArea::vertical()
        .id_salt("script-read")
        .auto_shrink([false, false]);
    if let Some(fraction) = scroll_to {
        area = area.vertical_scroll_offset(fraction * room);
    }
    let output = area.show(ui, |ui| {
        let style = TextStyle {
            font: fonts::current(ui.ctx()),
            font_size: 20.0,
            color: egui::Color32::WHITE,
            cue_color: theme::CUE,
            link_color: theme::ACCENT,
        };
        let width = ui.available_width() - 2.0 * prompter::MARGIN;
        let layout = ScriptLayout::build(ui.ctx(), blocks, style, width, 0);
        let height = layout
            .items
            .last()
            .map_or(0.0, |last| last.top + last.height)
            + 24.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let mut shapes = Vec::new();
        prompter::script_shapes(
            &mut shapes,
            &layout,
            rect,
            rect.top() + 12.0,
            style.font_size,
        );
        ui.painter().extend(shapes);
    });
    let room = (output.content_size.y - output.inner_rect.height()).max(0.0);
    ui.data_mut(|d| d.insert_temp(room_id, room));
}

/// "412 words · 3 Cues · about 2:45 at speed 5".
pub fn stats_line(stats: ScriptStats, speed: SpeedLevel) -> String {
    let words = match stats.words {
        1 => "1 word".to_owned(),
        n => format!("{n} words"),
    };
    let cues = match stats.cues {
        0 => String::new(),
        1 => " · 1 Cue".to_owned(),
        n => format!(" · {n} Cues"),
    };
    let time = super::chrome::format_duration(speed.reading_seconds(stats.words));
    format!("{words}{cues} · about {time} at speed {}", speed.get())
}

/// Open and Recent, for the title bar: one click to the file picker, one to the list.
pub fn quick_open(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<EditorAction>) {
    let open = IconButton::new(Icon::OpenFile, "Open a Script (⌘O)");
    if ui.add(open).clicked() {
        actions.push(EditorAction::Open);
    }
    let button =
        ui.add(IconButton::new(Icon::Recent, "Scripts opened lately").enabled(!recent.is_empty()));
    menu::popup(&button).show(|ui| recent_menu(ui, recent, actions));
}

fn open_buttons(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<EditorAction>) {
    let new = IconButton::new(Icon::NewFile, "New Script (⌘N)");
    if ui.add(new).clicked() {
        actions.push(EditorAction::New);
    }
    quick_open(ui, recent, actions);
}

/// What an empty Prompter shows: a button to open a Script, and the latest few.
pub fn empty_stage(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    recent: &[PathBuf],
    actions: &mut Vec<EditorAction>,
) {
    const SHOWN: usize = 3;
    let recent = if rect.height() >= 190.0 { recent } else { &[] };
    let rows = recent.len().min(SHOWN);
    let height = 80.0 + 34.0 * rows as f32;
    let spot =
        egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width().min(360.0), height));
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("empty-stage")
            .max_rect(spot)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    let open = egui::Button::new(
        egui::RichText::new("Open a Script")
            .size(16.0)
            .color(theme::ON_ACCENT),
    )
    .fill(theme::ACCENT)
    .corner_radius(20)
    .min_size(egui::vec2(170.0, 40.0));
    if ui.add(open).on_hover_text("⌘O").clicked() {
        actions.push(EditorAction::Open);
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("or drop a .md or .txt file here")
            .color(egui::Color32::from_white_alpha(150)),
    );
    for path in recent.iter().take(SHOWN) {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let row = egui::Button::new(name)
            .truncate()
            .corner_radius(14)
            .min_size(egui::vec2(170.0, 28.0));
        if ui
            .add(row)
            .on_hover_text(path.display().to_string())
            .clicked()
        {
            actions.push(EditorAction::OpenPath(path.clone()));
        }
    }
}

/// Offers to go back to the Section read last time, without getting in the way: starting
/// to read, or moving, turns it down. Sits `above` points up from the window's bottom.
pub fn resume_offer(ctx: &egui::Context, title: &str, above: f32, actions: &mut Vec<EditorAction>) {
    egui::Area::new(egui::Id::unique("resume-offer"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -above))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::POPUP_FILL)
                .corner_radius(18)
                .inner_margin(egui::Margin::symmetric(14, 6))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30)))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let short: String = title.chars().take(40).collect();
                        ui.label(format!("Last time you stopped at \"{short}\""));
                        let go = egui::Button::new(
                            egui::RichText::new("Resume").color(theme::ON_ACCENT),
                        )
                        .fill(theme::ACCENT)
                        .corner_radius(13);
                        if ui.add(go).clicked() {
                            actions.push(EditorAction::Resume);
                        }
                        if super::notices::close_mark(ui).clicked() {
                            actions.push(EditorAction::CancelChoice);
                        }
                    });
                });
        });
}

/// The ☰ menu in the title bar.
pub fn main_menu(
    ui: &mut egui::Ui,
    recent: &[PathBuf],
    share: ShareView,
    under_camera: bool,
    actions: &mut Vec<EditorAction>,
) {
    let hide_from_shares = share.safety != ShareSafety::Off;
    let mut add = |ui: &mut egui::Ui, row: MenuItem<'_>, action: EditorAction| {
        if menu::item(ui, row).clicked() {
            actions.push(action);
        }
    };
    add(
        ui,
        MenuItem::new("New").shortcut(keys::NEW),
        EditorAction::New,
    );
    add(
        ui,
        MenuItem::new("Open…").shortcut(keys::OPEN),
        EditorAction::Open,
    );
    let mut recent_actions = Vec::new();
    menu::submenu(ui, "Open Recent", !recent.is_empty(), |ui| {
        recent_menu(ui, recent, &mut recent_actions);
    });
    menu::separator(ui);
    add(
        ui,
        MenuItem::new("Save").shortcut(keys::SAVE),
        EditorAction::Save,
    );
    add(
        ui,
        MenuItem::new("Save As…").shortcut(keys::SAVE_AS),
        EditorAction::SaveAs,
    );
    menu::separator(ui);
    add(
        ui,
        MenuItem::new("Place Under Camera")
            .shortcut(keys::UNDER_CAMERA)
            .checked(under_camera),
        EditorAction::ToggleUnderCamera,
    );
    menu::separator(ui);
    add(
        ui,
        MenuItem::new("Hide from Screen Sharing").checked(hide_from_shares),
        EditorAction::SetHideFromShares(!hide_from_shares),
    );
    add(
        ui,
        MenuItem::new("Screen-Share Tips"),
        EditorAction::ShowShareTip,
    );
    if share.test_available {
        let row = MenuItem::new("Test My Share").enabled(!share.test_running);
        add(ui, row, EditorAction::TestShare);
    }
    menu::separator(ui);
    add(
        ui,
        MenuItem::new("Quit Lectern").shortcut(keys::QUIT),
        EditorAction::Quit,
    );
    actions.extend(recent_actions);
}

fn recent_menu(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<EditorAction>) {
    for path in recent {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let row = menu::item(ui, MenuItem::new(&name)).on_hover_text(path.display().to_string());
        if row.clicked() {
            actions.push(EditorAction::OpenPath(path.clone()));
        }
    }
    menu::separator(ui);
    if menu::item(ui, MenuItem::new("Clear Menu")).clicked() {
        actions.push(EditorAction::ClearRecent);
    }
}

pub fn shortcuts(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
    let table = [
        (keys::SAVE_AS, EditorAction::SaveAs),
        (keys::SAVE, EditorAction::Save),
        (keys::OPEN, EditorAction::Open),
        (keys::NEW, EditorAction::New),
        (keys::QUIT, EditorAction::Quit),
    ];
    ctx.input_mut(|input| {
        for (shortcut, action) in table {
            if input.consume_shortcut(&shortcut) {
                actions.push(action);
            }
        }
    });
}

/// Files dropped on the window. Only the first is opened.
pub fn first_dropped_file(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .find(|p| !p.as_os_str().is_empty())
    })
}

pub fn dropped_files(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
    if let Some(path) = first_dropped_file(ctx) {
        actions.push(EditorAction::OpenPath(path));
    }
}

pub fn choice_dialog<Next>(
    ctx: &egui::Context,
    choice: &PendingChoice<Next>,
    actions: &mut Vec<EditorAction>,
) {
    egui::Modal::new(egui::Id::unique("pending-choice")).show(ctx, |ui| {
        ui.set_max_width(360.0);
        match choice {
            PendingChoice::UnsavedChanges { name, .. } => {
                ui.heading(format!("Save changes to \"{name}\"?"));
                ui.label("Your edits will be lost if you don't save them.");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        actions.push(EditorAction::SaveThenContinue);
                    }
                    if ui.button("Don't save").clicked() {
                        actions.push(EditorAction::DiscardThenContinue);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
            // Not a question to stop for: see `resume_offer`.
            PendingChoice::Resume { .. } => {}
            PendingChoice::HotkeyPermission { binding, .. } => {
                ui.heading(format!("{} needs a permission", binding.label()));
                ui.label(
                    "macOS only lets apps watch media keys with Accessibility permission. \
                     After you continue, allow Lectern in System Settings › Privacy & \
                     Security › Accessibility. Ordinary key combinations need no permission.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Continue").clicked() {
                        actions.push(EditorAction::AllowPermission);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
            PendingChoice::ShareTip => {
                ui.heading("Keeping the Prompter out of your share");
                ui.label(SHARE_TIP);
                ui.label(
                    egui::RichText::new("You can see this again under ☰ › Screen-share tips.")
                        .weak(),
                );
                if ui.button("Got it").clicked() {
                    actions.push(EditorAction::DismissShareTip);
                }
            }
            PendingChoice::RecoverUntitled { text } => {
                ui.heading("Bring back your untitled Script?");
                let words = text.split_whitespace().count();
                ui.label(format!(
                    "Lectern kept an unsaved Script from last time ({words} words)."
                ));
                ui.horizontal(|ui| {
                    if ui.button("Restore").clicked() {
                        actions.push(EditorAction::RestoreRecovery);
                    }
                    if ui.button("Discard").clicked() {
                        actions.push(EditorAction::DiscardRecovery);
                    }
                });
            }
            PendingChoice::ChangedOnDisk { name } => {
                ui.heading(format!("\"{name}\" changed in another app"));
                ui.label("You also have unsaved edits here. Load the new version, or keep yours?");
                ui.horizontal(|ui| {
                    if ui.button("Reload").clicked() {
                        actions.push(EditorAction::ReloadFromDisk);
                    }
                    if ui.button("Keep mine").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
            PendingChoice::OpenLossy { path } => {
                ui.heading("This file isn't UTF-8 or UTF-16 text");
                ui.label(format!(
                    "\"{}\" can still be opened, but characters that can't be read will be replaced.",
                    path.display()
                ));
                ui.horizontal(|ui| {
                    if ui.button("Open anyway").clicked() {
                        actions.push(EditorAction::OpenLossy);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stats_line_reads_naturally() {
        let one = ScriptStats { words: 1, cues: 0 };
        assert_eq!(
            stats_line(one, SpeedLevel::DEFAULT),
            "1 word · about 0:00 at speed 5"
        );
        let talk = ScriptStats {
            words: 450,
            cues: 3,
        };
        assert_eq!(
            stats_line(talk, SpeedLevel::DEFAULT),
            "450 words · 3 Cues · about 3:00 at speed 5"
        );
        assert_eq!(
            stats_line(
                ScriptStats {
                    words: 450,
                    cues: 1
                },
                SpeedLevel::new(10)
            ),
            "450 words · 1 Cue · about 1:30 at speed 10"
        );
    }
}
