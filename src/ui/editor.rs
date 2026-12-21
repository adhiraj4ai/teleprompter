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

/// The Script pop-up: file buttons above a text editor.
pub fn script_popup(
    ui: &mut egui::Ui,
    document: &ScriptDocument,
    speed: SpeedLevel,
    autosave: bool,
    buffer: &mut String,
    recent: &[PathBuf],
    actions: &mut Vec<EditorAction>,
) {
    ui.horizontal(|ui| {
        let name = document.display_name();
        let (text, tip, color) = if document.is_dirty() && autosave && document.path().is_some() {
            (
                format!("{name} · Saving…"),
                "Saves by itself a moment after you stop typing",
                ui.visuals().weak_text_color(),
            )
        } else if document.is_dirty() {
            (
                format!("● {name}"),
                "Unsaved changes",
                ui.visuals().warn_fg_color,
            )
        } else {
            (name, "Saved", ui.visuals().weak_text_color())
        };
        ui.label(egui::RichText::new(text).strong().color(color))
            .on_hover_text(tip);
    });
    ui.add_space(2.0);
    file_buttons(ui, recent, actions);
    ui.add_space(4.0);
    egui::Panel::bottom("script-stats")
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 6)))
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
    let markdown = document.format() == ScriptFormat::Markdown;
    let preview_id = preview_id();
    let mut preview = markdown && ui.data(|d| d.get_temp::<bool>(preview_id).unwrap_or(false));
    if preview {
        markdown_preview(ui, document.blocks());
    } else {
        egui::ScrollArea::vertical()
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
                    .hint_text(
                        "Type or paste your Script here. ## headings start Topics; [PAUSE] is a Cue.",
                    )
                    .desired_width(f32::INFINITY)
                    .lock_focus(true)
                    .layouter(&mut layouter);
                if ui.add_sized(ui.available_size(), edit).changed() {
                    actions.push(EditorAction::TextChanged);
                }
            });
    }
    if markdown {
        // Floating Edit/Preview switch in the editor's top-right corner.
        let corner = ui.min_rect().right_top() + egui::vec2(-8.0, 8.0);
        egui::Area::new(preview_id.with("switch"))
            .fixed_pos(corner)
            .pivot(egui::Align2::RIGHT_TOP)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                let tip = if preview {
                    "Back to editing (⌘⇧P)"
                } else {
                    "Preview the rendered Script (⌘⇧P)"
                };
                let button = IconButton::new(Icon::Preview, tip)
                    .label(if preview { "Edit" } else { "Preview" })
                    .selected(preview);
                if ui.add(button).clicked() {
                    preview = !preview;
                }
            });
        let shortcut = keys::PREVIEW;
        if ui.input_mut(|i| i.consume_shortcut(&shortcut)) {
            preview = !preview;
        }
        ui.data_mut(|d| d.insert_temp(preview_id, preview));
    }
}

/// Where the Script editor keeps whether it shows the Preview, so the menu bar can flip it.
pub fn preview_id() -> egui::Id {
    egui::Id::unique("script-preview")
}

/// Whether the Script editor is showing the Preview.
pub fn preview_shown(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(preview_id()).unwrap_or(false))
}

/// Switches the Script editor between editing and the Preview.
pub fn toggle_preview(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        let shown = d.get_temp::<bool>(preview_id()).unwrap_or(false);
        d.insert_temp(preview_id(), !shown);
    });
}

/// Body text size in the Script editor.
const EDITOR_FONT: f32 = 15.0;

/// A plain-text Script: one even style, nothing interpreted.
fn plain_job(text: &str, font: ReadingFont) -> egui::text::LayoutJob {
    egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(
            egui::FontId::new(EDITOR_FONT, fonts::family(font, false, false)),
            egui::Color32::from_gray(225),
        ),
    )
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
/// own layout at a comfortable reading size.
fn markdown_preview(ui: &mut egui::Ui, blocks: &[crate::script::Block]) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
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
            prompter::script_shapes(&mut shapes, &layout, rect, rect.top(), style.font_size);
            ui.painter().extend(shapes);
        });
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

fn file_buttons(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<EditorAction>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let new = IconButton::new(Icon::NewFile, "New Script (⌘N)").label("New");
        if ui.add(new).clicked() {
            actions.push(EditorAction::New);
        }
        let open = IconButton::new(Icon::OpenFile, "Open a .md or .txt file (⌘O)").label("Open");
        if ui.add(open).clicked() {
            actions.push(EditorAction::Open);
        }
        let recent_button = ui.add(
            IconButton::new(Icon::Recent, "Scripts opened lately")
                .label("Recent")
                .enabled(!recent.is_empty()),
        );
        menu::popup(&recent_button).show(|ui| recent_menu(ui, recent, actions));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let save_as = IconButton::new(Icon::Save, "Save to a new file (⇧⌘S)").label("Save As…");
            if ui.add(save_as).clicked() {
                actions.push(EditorAction::SaveAs);
            }
            let save = IconButton::new(Icon::Save, "Save (⌘S)").label("Save");
            if ui.add(save).clicked() {
                actions.push(EditorAction::Save);
            }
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
        MenuItem::new("Quit Teleprompter").shortcut(keys::QUIT),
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
            PendingChoice::Resume { title, .. } => {
                ui.heading(format!("Resume from \"{title}\"?"));
                ui.label("You were in this Section the last time you read this Script.");
                ui.horizontal(|ui| {
                    if ui.button("Resume").clicked() {
                        actions.push(EditorAction::Resume);
                    }
                    if ui.button("Start from the top").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
            PendingChoice::HotkeyPermission { binding, .. } => {
                ui.heading(format!("{} needs a permission", binding.label()));
                ui.label(
                    "macOS only lets apps watch media keys with Accessibility permission. \
                     After you continue, allow Teleprompter in System Settings › Privacy & \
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
                    "Teleprompter kept an unsaved Script from last time ({words} words)."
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
