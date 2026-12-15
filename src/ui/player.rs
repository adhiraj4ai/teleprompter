//! The one window: the Script on a translucent stage, with media-player bars that appear
//! when the mouse is over the window, a settings drawer, and editing in place.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::Bindings;
use crate::reading::{Anchors, Phase, Reading};
use crate::script::ScriptDocument;
use crate::settings::{Appearance, MouseActions};

use super::action::{PendingChoice, ShareView, UiAction};
use super::controls::{self, BOTTOM_BAR_HEIGHT, ControlsView, TOP_BAR_HEIGHT, Toggles};
use super::notices::Notices;
use super::settings_panel::{self, SettingsView};
use super::stage::{Stage, StageOutput, StageView};
use super::window::{self, WindowSync};

/// Everything the window draws, read-only.
pub struct PlayerView<'a, Next> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    pub mouse: MouseActions,
    pub hotkeys: &'a Bindings,
    pub share: ShareView,
    pub pending: Option<&'a PendingChoice<Next>>,
    pub recent: &'a [PathBuf],
    pub end_offset: f32,
    pub anchors: &'a Anchors,
}

/// What happened in the window this frame.
#[derive(Debug, Default)]
pub struct PlayerOutput {
    pub actions: Vec<UiAction>,
    /// Layout facts from the stage, when it was drawn (not while editing).
    pub stage: Option<StageOutput>,
}

/// UI-only state: which mode the window is in, and what the OS has been told.
#[derive(Default)]
pub struct Player {
    stage: Stage,
    window: WindowSync,
    editing: bool,
    settings_open: bool,
    /// The window's title as last sent, so it is only sent on change.
    title: String,
}

impl Player {
    pub fn is_editing(&self) -> bool {
        self.editing
    }

    pub fn show<Next>(
        &mut self,
        ui: &mut egui::Ui,
        view: PlayerView<'_, Next>,
        buffer: &mut String,
        notices: &mut Notices,
    ) -> PlayerOutput {
        let ctx = ui.ctx().clone();
        let mut output = PlayerOutput::default();
        self.set_title(&ctx, view.document);
        output
            .actions
            .extend(self.window.sync(&ctx, view.appearance));
        super::hotkeys::capture_keys(&ctx, &mut output.actions);
        self.shortcuts(&ctx, &mut output.actions);
        if let Some(path) = first_dropped_file(&ctx) {
            output.actions.push(UiAction::OpenPath(path));
        }

        let mut settings_open = self.settings_open;
        egui::Panel::right("settings")
            .resizable(false)
            .exact_size(settings_panel::WIDTH)
            .frame(drawer_frame())
            .show_collapsible(ui, &mut settings_open, |ui| {
                let settings = SettingsView {
                    reading: view.reading,
                    appearance: view.appearance,
                    mouse: view.mouse,
                    hotkeys: view.hotkeys,
                    share: view.share,
                    recent: view.recent,
                };
                settings_panel::show(ui, &settings, &mut output.actions);
            });
        self.settings_open = settings_open;

        let rect = ui.available_rect_before_wrap();
        paint_background(ui, rect, view.appearance, self.editing);
        if self.editing {
            self.editor(ui, rect, buffer, &mut output.actions);
        } else {
            let stage = StageView {
                document: view.document,
                reading: view.reading,
                appearance: view.appearance,
                share_badge: view.share.safety.needs_badge(),
            };
            let mut stage_output = self.stage.show(ui, rect, &stage);
            output.actions.append(&mut stage_output.actions);
            output.stage = Some(stage_output);
        }
        self.chrome(ui, rect, &view, notices, &mut output.actions);
        window::resize_grip(ui, rect);
        if let Some(choice) = view.pending {
            super::dialogs::show(&ctx, choice, &mut output.actions);
        }
        output
    }

    /// The bars, faded in while the mouse is over the window or the Reading isn't playing.
    fn chrome<Next>(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        view: &PlayerView<'_, Next>,
        notices: &mut Notices,
        actions: &mut Vec<UiAction>,
    ) {
        let ctx = ui.ctx().clone();
        let pointer_inside = ctx.input(|i| i.pointer.hover_pos().is_some());
        let playing = matches!(
            view.reading.phase(),
            Phase::Playing | Phase::Countdown { .. }
        );
        let wanted = pointer_inside || !playing || self.editing || self.settings_open;
        let opacity = ctx.animate_bool_with_time(egui::Id::unique("chrome"), wanted, 0.25);

        let top = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), TOP_BAR_HEIGHT));
        let bottom = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - BOTTOM_BAR_HEIGHT),
            rect.max,
        );
        let controls = ControlsView {
            document: view.document,
            reading: view.reading,
            appearance: view.appearance,
            end_offset: view.end_offset,
            sections: &view.anchors.sections,
            share: view.share.safety,
            recent: view.recent,
        };
        let mut toggles = Toggles::default();
        if opacity > 0.01 {
            ui.scope(|ui| {
                ui.set_opacity(opacity);
                let drag = controls::top_bar(ui, top, &controls, actions, &mut toggles);
                actions.extend(self.window.drag_with(ui, &drag));
                controls::bottom_bar(
                    ui,
                    bottom,
                    &controls,
                    self.editing,
                    self.settings_open,
                    actions,
                    &mut toggles,
                );
            });
        }
        notices_overlay(ui, rect, top.bottom(), notices);
        if toggles.edit {
            self.editing = !self.editing;
        }
        if toggles.settings {
            self.settings_open = !self.settings_open;
        }
        if toggles.minimise {
            window::toggle_minimised(&ctx);
        }
    }

    /// Editing in place: the Script's text fills the stage between the bars.
    fn editor(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        buffer: &mut String,
        actions: &mut Vec<UiAction>,
    ) {
        let area = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 16.0, rect.top() + TOP_BAR_HEIGHT + 8.0),
            egui::pos2(rect.right() - 16.0, rect.bottom() - BOTTOM_BAR_HEIGHT - 8.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(buffer)
                        .hint_text("Type or paste your Script, or open a .md or .txt file…")
                        .font(egui::TextStyle::Monospace)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .desired_rows(12);
                    if ui.add(edit).changed() {
                        actions.push(UiAction::TextChanged);
                    }
                });
        });
    }

    fn set_title(&mut self, ctx: &egui::Context, document: &ScriptDocument) {
        let marker = if document.is_dirty() { "• " } else { "" };
        let title = format!("{marker}{} — Teleprompter", document.display_name());
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Window-wide keys. Space and the arrows only steer the Reading when not editing.
    fn shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<UiAction>) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let command = [
            (
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::S,
                UiAction::SaveAs,
            ),
            (Modifiers::COMMAND, Key::S, UiAction::Save),
            (Modifiers::COMMAND, Key::O, UiAction::Open),
            (Modifiers::COMMAND, Key::N, UiAction::New),
            (Modifiers::COMMAND, Key::Plus, UiAction::FontLarger),
            (Modifiers::COMMAND, Key::Equals, UiAction::FontLarger),
            (Modifiers::COMMAND, Key::Minus, UiAction::FontSmaller),
            (Modifiers::COMMAND, Key::Num0, UiAction::FontReset),
        ];
        let mut toggle_edit = false;
        let mut toggle_settings = false;
        ctx.input_mut(|input| {
            for (modifiers, key, action) in command {
                if input.consume_shortcut(&KeyboardShortcut::new(modifiers, key)) {
                    actions.push(action);
                }
            }
            toggle_edit =
                input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::E));
            toggle_settings =
                input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma));
            if self.editing {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    toggle_edit = true;
                }
                return;
            }
            let reading = [
                (Key::Space, UiAction::TogglePlay),
                (Key::ArrowUp, UiAction::Faster),
                (Key::ArrowDown, UiAction::Slower),
                (
                    Key::ArrowLeft,
                    UiAction::Jump(crate::reading::Jump::PreviousParagraph),
                ),
                (
                    Key::ArrowRight,
                    UiAction::Jump(crate::reading::Jump::NextParagraph),
                ),
                (
                    Key::PageUp,
                    UiAction::Jump(crate::reading::Jump::PreviousSection),
                ),
                (
                    Key::PageDown,
                    UiAction::Jump(crate::reading::Jump::NextSection),
                ),
                (Key::Home, UiAction::Jump(crate::reading::Jump::Top)),
            ];
            for (key, action) in reading {
                if input.consume_key(Modifiers::NONE, key) {
                    actions.push(action);
                }
            }
        });
        if toggle_edit {
            self.editing = !self.editing;
        }
        if toggle_settings {
            self.settings_open = !self.settings_open;
        }
    }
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

/// The translucent backdrop. Editing uses a nearly solid one so the text is easy to work on.
fn paint_background(ui: &egui::Ui, rect: egui::Rect, appearance: &Appearance, editing: bool) {
    let [r, g, b, a] = appearance.background_rgba();
    let alpha = if editing { a.max(235) } else { a };
    ui.painter().rect_filled(
        rect,
        10.0,
        egui::Color32::from_rgba_unmultiplied(r, g, b, alpha),
    );
}

fn drawer_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(24, 24, 28, 245))
        .inner_margin(egui::Margin::same(14))
        .corner_radius(10.0)
}

/// Notices float at the top of the stage, under the top bar.
fn notices_overlay(ui: &mut egui::Ui, rect: egui::Rect, top: f32, notices: &mut Notices) {
    if notices.items().is_empty() {
        return;
    }
    let area = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, top + 6.0),
        egui::pos2(rect.right() - 12.0, rect.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        egui::Frame::new()
            .fill(egui::Color32::from_rgba_unmultiplied(30, 30, 36, 240))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| notices.show(ui));
    });
}
