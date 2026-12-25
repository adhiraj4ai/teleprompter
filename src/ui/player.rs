//! The one window, laid out like a media player: the Prompter fills it, topic navigation
//! sits on the left, a title bar and control bar float over it (fading out during a
//! Reading), and Script and Settings open as floating pop-ups.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::Bindings;
use crate::reading::{Jump, Phase, Reading, SpeedLevel};
use crate::script::{ScriptDocument, SectionTopic};
use crate::settings::camera::camera_strip;
use crate::settings::{
    Appearance, MouseActions, Placement, Point, Size, WindowFrame, WindowLayout,
};

use super::chrome::{
    ChromeFade, ControlGroups, GroupWidths, Popups, TopicFollower, TopicState, fit_groups,
    format_duration, row_zones, topic_state,
};
use super::editor::{self, EditorAction, PendingChoice, ShareView};
use super::icons::Icon;
use super::menu_bar::MenuCommand;
use super::notices::Notices;
use super::prompter::{PrompterEvent, PrompterOutput, PrompterView, Stage};
use super::settings_panel::{self, SettingsTab, SettingsView};
use super::theme::{self, ACCENT};
use super::voice::{self, VoiceView};
use super::widgets::{
    self, ICON_BUTTON, IconButton, PLAY_BUTTON, PillToggle, PlayButton, ThinSlider,
};

const TITLE_HEIGHT: f32 = 40.0;
const CONTROLS_HEIGHT: f32 = 86.0;
/// The control dock floats this far from the window's edges.
const DOCK_MARGIN: f32 = 12.0;
const DOCK_RADIUS: f32 = 24.0;
const TOPICS_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(12, 13, 18, 195);
const GRIP_SIZE: f32 = 16.0;
/// The window's size on first launch: a strip under the webcam.
pub const DEFAULT_SIZE: [f32; 2] = [980.0, 440.0];
pub const MIN_SIZE: [f32; 2] = [480.0, 220.0];

/// Read-only state the window draws.
pub struct PlayerView<'a, Next> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    pub mouse: MouseActions,
    pub hotkeys: &'a Bindings,
    pub clicker: &'a crate::settings::clicker::Clicker,
    pub pause_on_blur: bool,
    pub resume_on_focus: bool,
    pub target_seconds: Option<u32>,
    pub autosave: bool,
    /// False while hidden by its hotkey: nothing is drawn and the mouse passes through.
    pub visible: bool,
    pub share: ShareView,
    pub share_badge: Option<&'static str>,
    pub pending: Option<&'a PendingChoice<Next>>,
    /// Recently opened Scripts, newest first.
    pub recent: &'a [PathBuf],
    /// Section topics, in order.
    pub topics: &'a [SectionTopic],
    /// Where each Section starts, from the last layout.
    pub section_offsets: &'a [f32],
    /// The Section the Reading line is in.
    pub current_section: Option<usize>,
    /// From the last layout.
    pub end_offset: f32,
    pub voice: VoiceView<'a>,
}

#[derive(Default)]
pub struct PlayerOutput {
    pub actions: Vec<EditorAction>,
    pub prompter: PrompterOutput,
}

pub fn script_viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("script-popup")
}

pub fn settings_viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("settings-popup")
}

/// Where one pop-up window sits, remembered between launches.
#[derive(Default)]
struct PopupPlace {
    /// Its latest frame on screen, or the one from last launch until it opens.
    remembered: Option<WindowFrame>,
    /// The frame it opened with, kept fixed while open so moving it isn't undone.
    opened_with: Option<WindowFrame>,
    open: bool,
}

impl PopupPlace {
    /// The builder for the pop-up, placed where it was last time.
    fn builder(&mut self, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        if !self.open {
            self.open = true;
            self.opened_with = self.remembered;
        }
        match self.opened_with {
            Some(frame) => builder
                .with_position([frame.position.x, frame.position.y])
                .with_inner_size([frame.size.width, frame.size.height]),
            None => builder,
        }
    }

    /// Notes where the open pop-up is now.
    fn track(&mut self, ctx: &egui::Context) {
        let (outer, inner) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
        if let (Some(outer), Some(inner)) = (outer, inner) {
            let frame = WindowFrame {
                position: Point {
                    x: outer.min.x,
                    y: outer.min.y,
                },
                size: Size {
                    width: inner.width(),
                    height: inner.height(),
                },
            };
            self.remembered = frame.sanitized().or(self.remembered);
        }
    }

    fn closed(&mut self) {
        self.open = false;
    }
}

/// Window state that lives between frames.
#[derive(Default)]
pub struct Player {
    script_place: PopupPlace,
    settings_place: PopupPlace,
    popups: Popups,
    show_topics: bool,
    /// Presentation mode: the Script, with its topics beside it on hover, and a slim control strip.
    presenting: bool,
    /// Presentation mode: the pointer is at the left edge, so the window grows to the
    /// left to hold the topics.
    topics_peek: bool,
    /// The window's outer position and inner size from before it grew for the topics.
    peek_base: Option<(egui::Pos2, egui::Vec2)>,
    topic_follower: TopicFollower,
    settings_tab: SettingsTab,
    fade: ChromeFade,
    stage: Stage,
    /// What the OS was last told, so commands are only sent on change.
    always_on_top: Option<bool>,
    script_always_on_top: Option<bool>,
    settings_always_on_top: Option<bool>,
    passthrough: Option<bool>,
    placement: Option<Placement>,
    /// The window's size before it was docked under the camera, to go back to.
    size_before_camera: Option<egui::Vec2>,
    dragging: bool,
    started: bool,
    /// A text field in any of the windows had the keyboard last frame.
    typing: bool,
    /// The focus hotkey was pressed: flash the window's outline on the next frame.
    flash_requested: bool,
    /// When the focus flash started, in egui time.
    flash_started: Option<f64>,
}

impl Player {
    /// A window laid out as it was last time.
    pub fn with_layout(layout: WindowLayout) -> Self {
        let mut player = Self {
            show_topics: !layout.topics_hidden,
            ..Self::default()
        };
        // A window never resized from the old, narrow default opens at the new one, which
        // has room for the Preview beside the text.
        player.script_place.remembered = layout.script_popup.filter(|frame| {
            let Size { width, height } = frame.size;
            (width, height) != (560.0, 480.0)
        });
        player.settings_place.remembered = layout.settings_popup;
        player
    }

    /// The layout to remember for next time.
    pub fn layout(&self) -> WindowLayout {
        WindowLayout {
            topics_hidden: !self.show_topics,
            script_popup: self.script_place.remembered,
            settings_popup: self.settings_place.remembered,
        }
    }

    pub fn popups(&self) -> Popups {
        self.popups
    }

    /// Briefly outlines the window in orange, to show the focus hotkey worked.
    pub fn flash_focus(&mut self) {
        self.flash_requested = true;
    }

    pub fn topics_shown(&self) -> bool {
        self.show_topics
    }

    pub fn presenting(&self) -> bool {
        self.presenting
    }

    /// A text field in any window has the keyboard.
    pub fn typing(&self) -> bool {
        self.typing
    }

    /// Carries out a menu-bar command that belongs to the window rather than the app.
    pub fn menu_command(&mut self, ctx: &egui::Context, command: MenuCommand) {
        match command {
            MenuCommand::Topics => self.show_topics = !self.show_topics,
            MenuCommand::Present => self.presenting = !self.presenting,
            MenuCommand::Script => self.popups.script = !self.popups.script,
            MenuCommand::Settings => self.popups.settings = true,
            MenuCommand::Minimise => minimise(ctx),
            MenuCommand::Preview => {
                self.popups.script = true;
                editor::toggle_preview(ctx);
            }
            _ => {}
        }
    }

    pub fn show<Next>(
        &mut self,
        ui: &mut egui::Ui,
        view: PlayerView<'_, Next>,
        buffer: &mut String,
        notices: &mut Notices,
    ) -> PlayerOutput {
        let ctx = ui.ctx().clone();
        let mut out = PlayerOutput::default();
        if !self.started {
            self.started = true;
            // Start with pop-ups closed; Script and Settings open on click or shortcut.
            // Debug builds only: open both pop-ups, for screenshots while developing.
            #[cfg(debug_assertions)]
            if std::env::var_os("LECTERN_DEV_DRAWERS").is_some() {
                self.popups = Popups {
                    script: true,
                    settings: true,
                };
            }
        }
        set_title(&ctx, view.document);
        self.typing = ctx.egui_wants_keyboard_input();
        super::hotkeys::capture_keys(&ctx, &mut out.actions);
        super::clicker::capture_keys(&ctx, &mut out.actions);
        editor::shortcuts(&ctx, &mut out.actions);
        editor::dropped_files(&ctx, &mut out.actions);
        self.popup_shortcuts(&ctx);
        // Before any widget runs, so a focused button never also takes Space or an arrow.
        let escape_closes = self.popups.any_open() || self.presenting;
        playback_keys(&ctx, view.clicker, escape_closes, &mut out.actions);
        self.sync_window(&ctx, &view, &mut out.prompter.events);

        let choice_in_script = self.popups.script
            && matches!(
                view.pending,
                Some(
                    PendingChoice::UnsavedChanges { .. }
                        | PendingChoice::OpenLossy { .. }
                        | PendingChoice::ChangedOnDisk { .. }
                )
            );
        let choice_in_settings = !choice_in_script
            && self.popups.settings
            && matches!(
                view.pending,
                Some(PendingChoice::HotkeyPermission { .. } | PendingChoice::ShareTip)
            );

        if view.visible {
            let now = ctx.input(|i| i.time);
            // The tune panel is part of the controls: they stay while it's open.
            if user_active(&ctx) || egui::Popup::is_any_open(&ctx) {
                self.fade.note_activity(now);
            }
            let playing = view.reading.is_animating();
            let chrome = self.fade.visible(now, playing, self.popups);
            if let Some(secs) = self.fade.fades_in(now, playing, self.popups) {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(secs));
            }
            let alpha = ctx.animate_bool_with_time(egui::Id::unique("chrome-fade"), chrome, 0.3);
            if !chrome {
                ctx.set_cursor_icon(egui::CursorIcon::None);
            }

            let mut exit_presenting = false;
            egui::CentralPanel::no_frame().show(ui, |ui| {
                let rect = ui.max_rect();
                let [r, g, b, a] = view.appearance.background_rgba();
                let radius = WINDOW_RADIUS;
                ui.painter().rect_filled(
                    rect,
                    radius,
                    egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                );

                self.paint_focus_flash(ui, rect);
                // The logo sits after the window buttons, and moves into the corner
                // once they fade.
                if !self.presenting {
                    super::brand::show_logo(
                        ui.ctx(),
                        rect,
                        TITLE_HEIGHT,
                        super::traffic_lights::WIDTH * alpha,
                    );
                }
                // Presentation mode keeps the topics, so the presenter sees where they are
                // as the Script goes by, but only when the Script has any.
                // Folded away, the list leaves a slim rail of dots; Presentation mode always
                // has it waiting at the edge.
                let roomy = rect.width() >= 520.0;
                let show_topics = if self.presenting {
                    roomy && !view.topics.is_empty()
                } else {
                    roomy && self.show_topics
                };
                let rail = roomy && !self.presenting && !show_topics && !view.topics.is_empty();
                let panel_width = TOPICS_PANEL_WIDTH;
                // Presentation mode keeps the Script's own width: the topics sit outside it,
                // in room the window grows to the left to make, when the pointer asks.
                self.topics_peek = self.presenting
                    && show_topics
                    && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| {
                        let reach = if self.peek_base.is_some() {
                            panel_width + TOPICS_EDGE
                        } else {
                            TOPICS_EDGE
                        };
                        rect.contains(p) && p.x < rect.left() + reach
                    });
                self.sync_topics_room(&ctx, panel_width);
                let extended = self
                    .peek_base
                    .is_some_and(|(_, size)| rect.width() > size.x + 1.0);
                let topics_width = if (show_topics && !self.presenting) || extended {
                    panel_width
                } else if rail {
                    TOPICS_RAIL_WIDTH
                } else {
                    0.0
                };
                let topics_visible = show_topics && (!self.presenting || extended);
                let stage_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + topics_width, rect.top()),
                    rect.right_bottom(),
                );

                let prompter = PrompterView {
                    document: view.document,
                    reading: view.reading,
                    appearance: view.appearance,
                    share_badge: view.share_badge,
                    voice_follow: view.voice.on,
                    spoken: view.voice.spoken,
                };
                self.stage
                    .show(ui, stage_rect, &prompter, &mut out.prompter);
                if view.document.blocks().is_empty() {
                    let dock = dock_height(self.presenting);
                    let clear = egui::Rect::from_min_max(
                        stage_rect.min + egui::vec2(0.0, TITLE_HEIGHT),
                        stage_rect.max - egui::vec2(0.0, dock),
                    );
                    editor::empty_stage(ui, clear, view.recent, &mut out.actions);
                }

                if self.presenting && show_topics && !extended {
                    // A sliver at the edge says the topics are there.
                    let tab = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.top() + rect.height() * 0.35),
                        egui::vec2(3.0, rect.height() * 0.3),
                    );
                    ui.painter().rect_filled(
                        tab,
                        1.5,
                        egui::Color32::from_white_alpha((70.0 * (1.0 - alpha * 0.5)) as u8),
                    );
                }
                if rail {
                    let rail_rect = egui::Rect::from_min_max(
                        egui::pos2(rect.left(), rect.top() + TITLE_HEIGHT),
                        egui::pos2(
                            rect.left() + topics_width,
                            rect.bottom() - CONTROLS_HEIGHT - DOCK_MARGIN,
                        ),
                    );
                    topics_rail(ui, rail_rect, &view, &mut out.actions);
                }
                if topics_visible {
                    let bar_height = dock_height(self.presenting);
                    let topics_rect = egui::Rect::from_min_max(
                        // Below the logo even when the title strip has faded.
                        egui::pos2(rect.left(), rect.top() + topics_top(rect, alpha)),
                        egui::pos2(
                            rect.left() + topics_width,
                            rect.bottom() - bar_height * alpha,
                        ),
                    );
                    let reveal = self.topic_follower.update(view.current_section);
                    // Collapsing from the floating list would hide it for good.
                    let mut floating = true;
                    let collapse = if self.presenting {
                        &mut floating
                    } else {
                        &mut self.show_topics
                    };
                    topics_nav(ui, topics_rect, collapse, reveal, &view, &mut out.actions);
                }

                // A glowing edge while the Script is moving, so it's plain the prompter is live.
                let live = ctx.animate_bool_with_time(
                    egui::Id::unique("running-glow"),
                    view.reading.is_animating(),
                    0.4,
                );
                if live > 0.0 {
                    let now = ui.input(|i| i.time);
                    paint_running_glow(ui.painter(), rect, radius, live * glow_pulse(now));
                    if view.reading.is_animating() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(33));
                    }
                }
                ui.painter().rect_stroke(
                    rect,
                    radius,
                    egui::Stroke::new(1.0, egui::Color32::from_white_alpha(22)),
                    egui::StrokeKind::Inside,
                );
                if self.presenting {
                    // Whatever the controls aren't covering, a hairline shows the way.
                    progress_hairline(ui, rect, 1.0 - alpha, radius, &view);
                }
                if alpha > 0.0 {
                    self.title_bar(ui, rect, alpha, &view, &mut out);
                    if self.presenting {
                        exit_presenting = compact_bar(ui, rect, alpha, &view, &mut out.actions);
                    } else {
                        control_bar(ui, rect, alpha, &view, &mut out.actions);
                    }
                }
            });
            if exit_presenting {
                self.presenting = false;
            }

            resize_grip(&ctx);
            // Toasts and offers rise from just above the dock.
            let mut above = dock_height(self.presenting) + 10.0;
            match view.pending {
                Some(PendingChoice::Resume { title, .. }) => {
                    editor::resume_offer(&ctx, title, above, &mut out.actions);
                    above += 48.0;
                }
                Some(choice) if !choice_in_script && !choice_in_settings => {
                    editor::choice_dialog(&ctx, choice, &mut out.actions);
                }
                _ => {}
            }
            notices_overlay(&ctx, notices, self.presenting, above);
        } else {
            // Keep reporting the last layout, so the Reading isn't clamped to nothing.
            let (end_offset, anchors) = self.stage.last_layout();
            out.prompter.end_offset = end_offset;
            out.prompter.anchors = anchors;
            out.prompter.words = self.stage.last_words().filter(|_| view.voice.on);
        }

        self.popups_ui(
            &ctx,
            &view,
            buffer,
            choice_in_script,
            choice_in_settings,
            &mut out.actions,
        );
        out
    }

    /// ⌘E opens Script, ⌘, opens Settings, Escape closes open pop-ups.
    fn popup_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::Key;
        ctx.input_mut(|input| {
            if input.consume_shortcut(&super::menu::keys::SCRIPT) {
                self.popups.script = !self.popups.script;
            }
            if input.consume_shortcut(&super::menu::keys::SETTINGS) {
                self.popups.settings = !self.popups.settings;
            }
            if input.consume_shortcut(&super::menu::keys::PRESENT) {
                self.presenting = !self.presenting;
            }
            if input.consume_shortcut(&super::menu::keys::TOPICS) {
                self.show_topics = !self.show_topics;
            }
            if input.consume_shortcut(&super::menu::keys::MINIMISE) {
                minimise(ctx);
            }
        });
        let typing = ctx.egui_wants_keyboard_input();
        if !typing && ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.popups.any_open() {
                self.popups = Popups::default();
            } else {
                self.presenting = false;
            }
        }
    }

    fn popups_ui<Next>(
        &mut self,
        ctx: &egui::Context,
        view: &PlayerView<'_, Next>,
        buffer: &mut String,
        choice_in_script: bool,
        choice_in_settings: bool,
        actions: &mut Vec<EditorAction>,
    ) {
        let level = if view.appearance.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };

        if self.popups.script {
            let builder = self.script_place.builder(
                popup_viewport("Script — Lectern", [940.0, 620.0], [420.0, 320.0])
                    .with_drag_and_drop(true)
                    .with_window_level(level),
            );
            let mut close_script = false;
            ctx.show_viewport_immediate(script_viewport_id(), builder, |ui, _class| {
                let popup_ctx = ui.ctx().clone();
                if popup_ctx.input(|i| i.viewport().close_requested()) {
                    close_script = true;
                }
                self.script_place.track(&popup_ctx);
                if self.script_always_on_top != Some(view.appearance.always_on_top) {
                    popup_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                    self.script_always_on_top = Some(view.appearance.always_on_top);
                }
                self.typing |= popup_ctx.egui_wants_keyboard_input();
                editor::shortcuts(&popup_ctx, actions);
                editor::dropped_files(&popup_ctx, actions);
                self.popup_shortcuts(&popup_ctx);
                popup_title_bar(ui, "Script");
                let frame = egui::Frame::new()
                    .fill(theme::POPUP_FILL)
                    .inner_margin(egui::Margin::same(14));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                    editor::script_popup(
                        ui,
                        view.document,
                        view.reading.speed(),
                        view.autosave,
                        buffer,
                        view.recent,
                        actions,
                    );
                });
                if choice_in_script && let Some(choice) = view.pending {
                    editor::choice_dialog(&popup_ctx, choice, actions);
                }
            });
            if close_script {
                self.popups.script = false;
            }
        } else {
            self.script_place.closed();
            self.script_always_on_top = None;
        }

        if self.popups.settings {
            let builder = self.settings_place.builder(
                popup_viewport("Settings — Lectern", [480.0, 460.0], [380.0, 320.0])
                    .with_window_level(level),
            );
            let settings = SettingsView {
                reading: view.reading,
                pause_on_blur: view.pause_on_blur,
                resume_on_focus: view.resume_on_focus,
                target_seconds: view.target_seconds,
                autosave: view.autosave,
                appearance: view.appearance,
                mouse: view.mouse,
                hotkeys: view.hotkeys,
                clicker: view.clicker,
                share: view.share,
                voice: view.voice,
            };
            let mut close_settings = false;
            ctx.show_viewport_immediate(settings_viewport_id(), builder, |ui, _class| {
                let popup_ctx = ui.ctx().clone();
                if popup_ctx.input(|i| i.viewport().close_requested()) {
                    close_settings = true;
                }
                self.settings_place.track(&popup_ctx);
                if self.settings_always_on_top != Some(view.appearance.always_on_top) {
                    popup_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                    self.settings_always_on_top = Some(view.appearance.always_on_top);
                }
                self.typing |= popup_ctx.egui_wants_keyboard_input();
                // Key capture for hotkeys and clicker keys happens where the keys arrive.
                super::hotkeys::capture_keys(&popup_ctx, actions);
                super::clicker::capture_keys(&popup_ctx, actions);
                self.popup_shortcuts(&popup_ctx);
                popup_title_bar(ui, "Settings");
                let frame = egui::Frame::new()
                    .fill(theme::POPUP_FILL)
                    .inner_margin(egui::Margin::same(14));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                    settings_panel::popup(ui, &mut self.settings_tab, &settings, actions);
                });
                if choice_in_settings && let Some(choice) = view.pending {
                    editor::choice_dialog(&popup_ctx, choice, actions);
                }
            });
            if close_settings {
                self.popups.settings = false;
            }
        } else {
            self.settings_place.closed();
            self.settings_always_on_top = None;
        }
    }

    /// An orange outline that fades out after the focus hotkey.
    fn paint_focus_flash(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        let now = ui.input(|i| i.time);
        if std::mem::take(&mut self.flash_requested) {
            self.flash_started = Some(now);
        }
        let Some(started) = self.flash_started else {
            return;
        };
        let strength = focus_flash_strength(now - started);
        if strength <= 0.0 {
            self.flash_started = None;
            return;
        }
        ui.painter().rect_stroke(
            rect.shrink(1.5),
            10.0,
            egui::Stroke::new(3.0, theme::ACCENT.gamma_multiply(strength)),
            egui::StrokeKind::Inside,
        );
        ui.ctx().request_repaint();
    }

    /// Menu, topics toggle, name, share status and pop-up toggles; dragging moves the window.
    fn title_bar<Next>(
        &mut self,
        ui: &mut egui::Ui,
        window_rect: egui::Rect,
        alpha: f32,
        view: &PlayerView<'_, Next>,
        out: &mut PlayerOutput,
    ) {
        let bar = egui::Rect::from_min_size(
            window_rect.min,
            egui::vec2(window_rect.width(), TITLE_HEIGHT),
        );
        let drag = ui.interact(
            bar,
            ui.scope_id().with("title-drag"),
            egui::Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            self.dragging = true;
        }
        if self.dragging && !ui.input(|i| i.pointer.any_down()) {
            self.dragging = false;
            if let Some(outer) = ui.input(|i| i.viewport().outer_rect) {
                let point = Point {
                    x: outer.min.x,
                    y: outer.min.y,
                };
                // Remember the hand-picked spot so it isn't reapplied as a preset.
                self.placement = Some(Placement::Custom(point));
                out.prompter.events.push(PrompterEvent::Moved(point));
            }
        }

        if self.presenting {
            // No window chrome: a small grabber says the window can be moved by its top.
            let grab = egui::Rect::from_center_size(
                egui::pos2(bar.center().x, bar.top() + 9.0),
                egui::vec2(36.0, 4.0),
            );
            let lift = if drag.hovered() { 90.0 } else { 46.0 };
            ui.painter().rect_filled(
                grab,
                2.0,
                egui::Color32::from_white_alpha((lift * alpha) as u8),
            );
            return;
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(egui::vec2(10.0, 6.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.multiply_opacity(alpha);
        child.painter().rect_filled(
            bar,
            egui::CornerRadius {
                nw: WINDOW_RADIUS as u8,
                ne: WINDOW_RADIUS as u8,
                sw: 0,
                se: 0,
            },
            theme::BAR_FILL,
        );
        let ui = &mut child;
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);

        // Close, minimise and full screen, at the top left like any Mac window.
        match super::traffic_lights::show(ui, bar, alpha) {
            Some(super::traffic_lights::Light::Close) => out.actions.push(EditorAction::Quit),
            Some(super::traffic_lights::Light::Minimise) => minimise(ui.ctx()),
            Some(super::traffic_lights::Light::FullScreen) => {
                let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            None => {}
        }
        ui.add_space(super::traffic_lights::WIDTH - 10.0);
        // The rest of the strip stays quiet until the pointer comes to it.
        let near = ui.ctx().animate_bool_with_time(
            egui::Id::unique("title-near"),
            ui.rect_contains_pointer(bar),
            0.15,
        );
        ui.multiply_opacity(0.6 + 0.4 * near);

        // Room for the logo, which is drawn on its own so it stays when the strip fades.
        if super::brand::logo_rect(window_rect, TITLE_HEIGHT, 0.0).is_some() {
            ui.add_space(super::brand::LOGO_SIZE + 4.0);
        }
        let menu = ui.add(IconButton::new(
            Icon::Menu,
            "Menu: open, save, share tips, quit",
        ));
        super::menu::popup(&menu).show(|ui| {
            let under_camera = view.appearance.placement == Placement::UnderCamera;
            editor::main_menu(ui, view.recent, view.share, under_camera, &mut out.actions);
        });
        editor::quick_open(ui, view.recent, &mut out.actions);
        let topics = IconButton::new(Icon::Topics, "Topics: full list or slim rail (⌘T)")
            .selected(self.show_topics);
        if ui.add(topics).clicked() {
            self.show_topics = !self.show_topics;
        }
        widgets::divider(ui, DIVIDER);

        let dirty = if view.document.is_dirty() { "● " } else { "" };
        ui.label(
            egui::RichText::new(format!("{dirty}{}", view.document.display_name()))
                .color(egui::Color32::from_gray(200)),
        );
        // Share safety as a small status dot: green, amber or red.
        let (_, colour) = settings_panel::share_badge(view.share.safety);
        let (dot, response) =
            ui.allocate_exact_size(egui::vec2(16.0, ICON_BUTTON), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.5, colour);
        ui.painter().circle_stroke(
            dot.center(),
            7.0,
            egui::Stroke::new(1.0, colour.gamma_multiply(0.4)),
        );
        response.on_hover_text(format!(
            "{}\n{}",
            view.share.safety.label(),
            view.share.safety.explanation()
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let present =
                IconButton::new(Icon::Preview, "Presentation mode: just the Script (⇧⌘F)");
            if ui.add(present).clicked() {
                self.presenting = true;
            }
            let settings =
                IconButton::new(Icon::Settings, "Settings (⌘,)").selected(self.popups.settings);
            if ui.add(settings).clicked() {
                self.popups.settings = !self.popups.settings;
            }
            let script = IconButton::new(Icon::Script, "Open or edit the Script (⌘E)")
                .selected(self.popups.script);
            if ui.add(script).clicked() {
                self.popups.script = !self.popups.script;
            }
        });
    }

    /// Grows the window to the left by `width` while the topics are peeking, and puts it
    /// back after, so the Script never moves or gets covered.
    fn sync_topics_room(&mut self, ctx: &egui::Context, width: f32) {
        match (self.topics_peek, self.peek_base) {
            (true, None) => {
                let (outer, inner) =
                    ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
                if let (Some(outer), Some(inner)) = (outer, inner) {
                    self.peek_base = Some((outer.min, inner.size()));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                        inner.width() + width,
                        inner.height(),
                    )));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                        outer.min.x - width,
                        outer.min.y,
                    )));
                }
            }
            (false, Some((position, size))) => {
                self.peek_base = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
            }
            _ => {}
        }
    }

    /// Applies always-on-top, click-through and placement when they change.
    fn sync_window<Next>(
        &mut self,
        ctx: &egui::Context,
        view: &PlayerView<'_, Next>,
        events: &mut Vec<PrompterEvent>,
    ) {
        let appearance = view.appearance;
        if self.always_on_top != Some(appearance.always_on_top) {
            let level = if appearance.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            self.always_on_top = Some(appearance.always_on_top);
        }
        // Click-through waits until pop-ups close, so it can be turned off from them.
        let passthrough = !view.visible || (appearance.click_through && !self.popups.any_open());
        if self.passthrough != Some(passthrough) {
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(passthrough));
            self.passthrough = Some(passthrough);
        }

        let info = ctx.input(|i| i.viewport().clone());
        let (Some(monitor), Some(outer)) = (info.monitor_size, info.outer_rect) else {
            return;
        };
        let monitor = Size {
            width: monitor.x,
            height: monitor.y,
        };
        if self.placement != Some(appearance.placement) && !self.dragging {
            if appearance.placement == Placement::UnderCamera
                && let Some(strip) = camera_strip(&crate::platform::screens())
            {
                self.size_before_camera.get_or_insert(outer.size());
                let size = egui::vec2(strip.size.width, strip.size.height);
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                    strip.at.x, strip.at.y,
                )));
                self.placement = Some(Placement::UnderCamera);
                return;
            }
            let mut window = Size {
                width: outer.width(),
                height: outer.height(),
            };
            if appearance.placement != Placement::UnderCamera
                && let Some(size) = self.size_before_camera.take()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                window = Size {
                    width: size.x,
                    height: size.y,
                };
            }
            let placement = appearance.placement.on_screen_or_default(monitor, window);
            let at = placement.position(monitor, window);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(at.x, at.y)));
            self.placement = Some(placement);
            if placement != appearance.placement {
                events.push(PrompterEvent::PlacementReset);
            }
        }
    }
}

/// Left-side navigation listing every topic heading so the presenter can jump directly.
fn topics_nav<Next>(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    show_topics: &mut bool,
    reveal: Option<usize>,
    view: &PlayerView<'_, Next>,
    actions: &mut Vec<EditorAction>,
) {
    // Swallow clicks inside the sidebar so they don't reach the Prompter stage.
    ui.interact(
        rect,
        ui.scope_id().with("topics-nav-bg"),
        egui::Sense::click(),
    );
    ui.painter().rect_filled(rect, 0.0, TOPICS_FILL);
    ui.painter().vline(
        rect.right(),
        rect.y_range(),
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(26)),
    );

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(10.0, 8.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut child;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("TOPICS")
                .small()
                .strong()
                .color(egui::Color32::from_gray(165)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let collapse = egui::Button::new(
                egui::RichText::new("«")
                    .size(14.0)
                    .color(egui::Color32::from_gray(180)),
            )
            .frame(false)
            .min_size(egui::vec2(22.0, 22.0));
            if ui.add(collapse).on_hover_text("Hide topics").clicked() {
                *show_topics = false;
            }
        });
    });
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);

    if view.topics.is_empty() {
        ui.label(
            egui::RichText::new("No topics yet.\nAdd # or ## headings in your Script.")
                .small()
                .color(egui::Color32::from_gray(135)),
        );
        return;
    }

    let min_level = view.topics.iter().map(|t| t.level).min().unwrap_or(1);
    egui::ScrollArea::vertical()
        .id_salt("topics-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let row_width = ui.available_width();
            for (index, topic) in view.topics.iter().enumerate() {
                let state = topic_state(
                    view.section_offsets,
                    view.end_offset,
                    view.reading.offset(),
                    index,
                );
                let selected =
                    matches!(state, TopicState::Current(_)) || view.current_section == Some(index);
                let indent = f32::from(topic.level.saturating_sub(min_level).min(3)) * 10.0;
                let (row_rect, response) =
                    ui.allocate_exact_size(egui::vec2(row_width, 26.0), egui::Sense::click());
                if selected {
                    ui.painter()
                        .rect_filled(row_rect, 5.0, ACCENT.gamma_multiply(0.18));
                    let bar = egui::Rect::from_min_size(
                        row_rect.min + egui::vec2(2.0, 4.0),
                        egui::vec2(3.0, row_rect.height() - 8.0),
                    );
                    ui.painter().rect_filled(bar, 1.5, ACCENT);
                    if let TopicState::Current(fraction) = state {
                        // How far through this topic the Reading line is.
                        let track = egui::Rect::from_min_max(
                            egui::pos2(row_rect.left() + 10.0, row_rect.bottom() - 3.0),
                            egui::pos2(row_rect.right() - 6.0, row_rect.bottom() - 1.0),
                        );
                        ui.painter()
                            .rect_filled(track, 1.0, egui::Color32::from_white_alpha(30));
                        let done = egui::Rect::from_min_max(
                            track.min,
                            egui::pos2(track.left() + track.width() * fraction, track.bottom()),
                        );
                        ui.painter().rect_filled(done, 1.0, ACCENT);
                    }
                } else if response.hovered() {
                    ui.painter()
                        .rect_filled(row_rect, 5.0, egui::Color32::from_white_alpha(14));
                }
                let text_color = if selected {
                    egui::Color32::WHITE
                } else if response.hovered() {
                    egui::Color32::from_gray(235)
                } else if state == TopicState::Done {
                    // Already read: quieter, so what's ahead stands out.
                    egui::Color32::from_gray(125)
                } else {
                    egui::Color32::from_gray(190)
                };
                if reveal == Some(index) {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                let label_text = truncate(&topic.title, 24);
                let text_pos = egui::pos2(row_rect.left() + 10.0 + indent, row_rect.center().y);
                ui.painter()
                    .with_clip_rect(row_rect.shrink2(egui::vec2(4.0, 0.0)))
                    .text(
                        text_pos,
                        egui::Align2::LEFT_CENTER,
                        label_text,
                        egui::FontId::proportional(13.0),
                        text_color,
                    );
                let response = response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(&topic.title);
                if response.clicked() {
                    actions.push(EditorAction::GoToSection(index));
                }
            }
        });
}

/// The transport, scrub bar, speed and look controls along the bottom of the Prompter.
fn control_bar<Next>(
    ui: &mut egui::Ui,
    window_rect: egui::Rect,
    alpha: f32,
    view: &PlayerView<'_, Next>,
    actions: &mut Vec<EditorAction>,
) {
    let bar = egui::Rect::from_min_max(
        egui::pos2(
            window_rect.left() + DOCK_MARGIN,
            window_rect.bottom() - DOCK_MARGIN - CONTROLS_HEIGHT,
        ),
        egui::pos2(
            window_rect.right() - DOCK_MARGIN,
            window_rect.bottom() - DOCK_MARGIN,
        ),
    );
    // Swallow clicks on the bar's background so they don't reach the Prompter.
    ui.interact(bar, ui.scope_id().with("controls-bg"), egui::Sense::click());
    let inner = egui::Rect::from_min_max(
        bar.min + egui::vec2(BAR_INSET, 6.0),
        bar.max - egui::vec2(BAR_INSET, 6.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.multiply_opacity(alpha);
    let painter = child.painter();
    painter.add(
        egui::Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: egui::Color32::from_black_alpha(110),
        }
        .as_shape(bar, DOCK_RADIUS),
    );
    painter.rect_filled(bar, DOCK_RADIUS, theme::BAR_FILL);
    painter.rect_stroke(
        bar,
        DOCK_RADIUS,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30)),
        egui::StrokeKind::Inside,
    );
    let ui = &mut child;
    let reading = view.reading;
    let font = view.appearance.font_size.points();

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 20.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if let Some(target) = view.target_seconds {
                use crate::reading::pace::{minutes_seconds, pace};
                let pace = pace(
                    reading.elapsed(),
                    reading.progress(view.end_offset),
                    target as f32,
                );
                let color = if pace.is_behind() {
                    theme::ACCENT
                } else {
                    egui::Color32::from_gray(150)
                };
                ui.label(egui::RichText::new(pace.label()).monospace().color(color))
                    .on_hover_text("Against the target length, for how far through you are");
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {}",
                        minutes_seconds(pace.elapsed),
                        minutes_seconds(pace.target)
                    ))
                    .monospace()
                    .color(egui::Color32::from_gray(200)),
                )
                .on_hover_text("Time spent reading, and the target length");
            } else {
                let remaining = format_duration(reading.remaining_seconds(view.end_offset, font));
                let percent = (reading.progress(view.end_offset) * 100.0).round();
                ui.label(
                    egui::RichText::new(format!("{percent:>3.0}%  −{remaining}"))
                        .monospace()
                        .color(egui::Color32::from_gray(200)),
                )
                .on_hover_text("How far through, and time left at this speed");
            }
            ui.add_space(6.0);
            let scrub_width = ui.available_width().max(80.0);
            if let Some(fraction) = scrub_bar(ui, scrub_width, view) {
                actions.push(EditorAction::Seek(fraction));
            }
        },
    );

    // Lower row: Voice follow and speed on the left, play controls in the exact middle,
    // look on the right.
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PLAY_BUTTON),
        egui::Sense::hover(),
    );
    let groups = fit_groups(row.width(), ROW_GAP, group_widths);
    let widths = group_widths(groups);
    let zones = row_zones(
        row.left(),
        row.right(),
        widths.centre,
        widths.anchor,
        ROW_GAP,
    );
    let zone = |ui: &mut egui::Ui, (from, to): (f32, f32), layout: egui::Layout| {
        let rect = egui::Rect::from_x_y_ranges(from..=to, row.y_range());
        let mut zone = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
        zone.set_clip_rect(rect.intersect(ui.clip_rect()));
        zone.spacing_mut().item_spacing.x = CONTROL_SPACING;
        zone
    };

    let mut left = zone(
        ui,
        zones.left,
        egui::Layout::left_to_right(egui::Align::Center),
    );
    voice::pill(&mut left, view.voice, PILL_WIDTH, actions);
    widgets::divider(&mut left, DIVIDER);
    speed(&mut left, reading, groups.speed_label, actions);

    let mut centre = zone(
        ui,
        zones.centre,
        egui::Layout::left_to_right(egui::Align::Center),
    );
    transport(&mut centre, reading.phase(), groups, actions);

    let mut right = zone(
        ui,
        zones.right,
        egui::Layout::right_to_left(egui::Align::Center),
    );
    tune_button(&mut right, view.appearance, actions);
    countdown_pill(&mut right, reading, actions);
}

/// How bright the running glow is at `now` seconds: a slow breath between 60% and 100%.
fn glow_pulse(now: f64) -> f32 {
    let breath = (now * std::f64::consts::TAU / GLOW_PERIOD_SECS).sin() as f32;
    0.8 + 0.2 * breath
}

const GLOW_PERIOD_SECS: f64 = 3.0;

/// A soft orange glow just inside the window's edge: a few strokes, fading inwards.
fn paint_running_glow(painter: &egui::Painter, rect: egui::Rect, radius: f32, strength: f32) {
    const LAYERS: u8 = 6;
    for layer in 0..LAYERS {
        let falloff = 1.0 - f32::from(layer) / f32::from(LAYERS);
        let inset = 1.0 + f32::from(layer) * 1.5;
        painter.rect_stroke(
            rect.shrink(inset),
            (radius - inset).max(2.0),
            egui::Stroke::new(
                1.6,
                theme::ACCENT.gamma_multiply(0.75 * strength * falloff * falloff),
            ),
            egui::StrokeKind::Inside,
        );
    }
}

/// Width of the rail of dots the topics list folds into.
const TOPICS_RAIL_WIDTH: f32 = 34.0;
/// Most room one dot on the rail takes; a Script with many topics packs them closer.
const RAIL_STEP: f32 = 24.0;

/// Where each of `count` topics sits on a rail: evenly spaced, centred, always all in view.
fn rail_slots(rail: egui::Rect, count: usize) -> impl Iterator<Item = egui::Rect> {
    let step = (rail.height() / count.max(1) as f32).min(RAIL_STEP);
    let top = rail.center().y - step * count as f32 / 2.0;
    (0..count).map(move |index| {
        egui::Rect::from_min_size(
            egui::pos2(rail.left(), top + step * index as f32),
            egui::vec2(rail.width(), step),
        )
    })
}

/// The folded topics list: a dot for each topic, the current one a bright bar. Pointing at
/// one names it and clicking jumps there, so the Script is never covered.
fn topics_rail<Next>(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    view: &PlayerView<'_, Next>,
    actions: &mut Vec<EditorAction>,
) {
    let min_level = view.topics.iter().map(|t| t.level).min().unwrap_or(1);
    for (index, (topic, slot)) in view
        .topics
        .iter()
        .zip(rail_slots(rect, view.topics.len()))
        .enumerate()
    {
        let response = ui.interact(
            slot,
            ui.scope_id().with(("topic-dot", index)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, topic.title.as_str())
        });
        let state = topic_state(
            view.section_offsets,
            view.end_offset,
            view.reading.offset(),
            index,
        );
        let current =
            matches!(state, TopicState::Current(_)) || view.current_section == Some(index);
        let painter = ui.painter();
        if current {
            let bar = egui::Vec2::new(4.0, (slot.height() - 4.0).clamp(3.0, 16.0));
            painter.rect_filled(
                egui::Rect::from_center_size(slot.center(), bar),
                2.0,
                ACCENT,
            );
        } else {
            let base: f32 = if topic.level > min_level { 2.0 } else { 3.0 };
            let (radius, alpha) = match (response.hovered(), state) {
                (true, _) => (base + 1.5, 240),
                (false, TopicState::Done) => (base, 70),
                (false, _) => (base, 140),
            };
            painter.circle_filled(
                slot.center(),
                radius.min(slot.height() / 2.0),
                egui::Color32::from_white_alpha(alpha),
            );
        }
        let response = response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(&topic.title);
        if response.clicked() {
            actions.push(EditorAction::GoToSection(index));
        }
    }
}

/// Width of the topics list in Presentation mode, which sits outside the Script.
const TOPICS_PANEL_WIDTH: f32 = 200.0;
/// How close to the left edge the pointer brings out the topics in Presentation mode.
const TOPICS_EDGE: f32 = 28.0;
/// Height of the slim control strip used in presentation mode.
const COMPACT_HEIGHT: f32 = 84.0;
/// Height of the floating control pill, and the gap kept under and beside it.
const PILL_BAR_HEIGHT: f32 = 58.0;
const PILL_MARGIN: f32 = 14.0;
/// Widest the floating pill grows, so it stays a dock and not a bar.
const PILL_MAX_WIDTH: f32 = 680.0;
/// Corner radius of the window.
const WINDOW_RADIUS: f32 = 18.0;
const TIME_LABEL: f32 = 56.0;

/// A thin line along the bottom edge showing how far through the Script the presenter is.
fn progress_hairline<Next>(
    ui: &egui::Ui,
    window_rect: egui::Rect,
    opacity: f32,
    radius: f32,
    view: &PlayerView<'_, Next>,
) {
    if opacity <= 0.0 {
        return;
    }
    let fraction = view.reading.progress(view.end_offset).clamp(0.0, 1.0);
    let y = window_rect.bottom() - 2.0;
    let line = egui::Rect::from_min_max(
        egui::pos2(window_rect.left() + radius, y),
        egui::pos2(window_rect.right() - radius, y + 2.0),
    );
    let painter = ui.painter();
    painter.rect_filled(
        line,
        1.0,
        egui::Color32::from_white_alpha((40.0 * opacity) as u8),
    );
    let done = egui::Rect::from_min_max(
        line.min,
        egui::pos2(line.left() + line.width() * fraction, line.bottom()),
    );
    painter.rect_filled(done, 1.0, theme::ACCENT.gamma_multiply(0.8 * opacity));
}

/// Presentation mode's controls: Voice and speed, play and topic jumps, the time left,
/// and the way out. True when Exit was pressed.
fn compact_bar<Next>(
    ui: &mut egui::Ui,
    window_rect: egui::Rect,
    alpha: f32,
    view: &PlayerView<'_, Next>,
    actions: &mut Vec<EditorAction>,
) -> bool {
    let width = (window_rect.width() - 2.0 * PILL_MARGIN).min(PILL_MAX_WIDTH);
    let bar = egui::Rect::from_center_size(
        egui::pos2(
            window_rect.center().x,
            window_rect.bottom() - PILL_MARGIN - PILL_BAR_HEIGHT / 2.0,
        ),
        egui::vec2(width, PILL_BAR_HEIGHT),
    );
    ui.interact(bar, ui.scope_id().with("compact-bg"), egui::Sense::click());
    let inner = egui::Rect::from_min_max(
        bar.min + egui::vec2(16.0, 4.0),
        bar.max - egui::vec2(16.0, 8.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.multiply_opacity(alpha);
    let pill = f32::from(PILL_BAR_HEIGHT as u8 / 2);
    let painter = child.painter();
    painter.add(
        egui::Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: egui::Color32::from_black_alpha(110),
        }
        .as_shape(bar, pill),
    );
    painter.rect_filled(bar, pill, theme::BAR_FILL);
    painter.rect_stroke(
        bar,
        pill,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30)),
        egui::StrokeKind::Inside,
    );
    // How far through the Script: a thin line along the pill's lower edge.
    let track = egui::Rect::from_min_max(
        egui::pos2(bar.left() + 30.0, bar.bottom() - 7.0),
        egui::pos2(bar.right() - 30.0, bar.bottom() - 5.0),
    );
    let fraction = view.reading.progress(view.end_offset).clamp(0.0, 1.0);
    painter.rect_filled(track, 1.0, egui::Color32::from_white_alpha(28));
    painter.rect_filled(
        egui::Rect::from_min_max(
            track.min,
            egui::pos2(track.left() + track.width() * fraction, track.bottom()),
        ),
        1.0,
        theme::ACCENT,
    );
    let ui = &mut child;
    let reading = view.reading;
    let groups = ControlGroups {
        paragraphs: false,
        speed_label: false,
    };
    let full = group_widths(groups);
    let widths = GroupWidths {
        right: row_width(&[TIME_LABEL, PILL_WIDTH]),
        ..full
    };
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PLAY_BUTTON),
        egui::Sense::hover(),
    );
    let zones = row_zones(
        row.left(),
        row.right(),
        widths.centre,
        widths.anchor,
        ROW_GAP,
    );
    let zone = |ui: &mut egui::Ui, (from, to): (f32, f32), layout: egui::Layout| {
        let rect = egui::Rect::from_x_y_ranges(from..=to, row.y_range());
        let mut zone = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
        zone.set_clip_rect(rect.intersect(ui.clip_rect()));
        zone.spacing_mut().item_spacing.x = CONTROL_SPACING;
        zone
    };

    let mut left = zone(
        ui,
        zones.left,
        egui::Layout::left_to_right(egui::Align::Center),
    );
    voice::pill(&mut left, view.voice, PILL_WIDTH, actions);
    widgets::divider(&mut left, DIVIDER);
    speed(&mut left, reading, false, actions);

    let mut centre = zone(
        ui,
        zones.centre,
        egui::Layout::left_to_right(egui::Align::Center),
    );
    transport(&mut centre, reading.phase(), groups, actions);

    let mut right = zone(
        ui,
        zones.right,
        egui::Layout::right_to_left(egui::Align::Center),
    );
    let exit = right
        .add_sized(
            [PILL_WIDTH, 28.0],
            egui::Button::new("Exit").corner_radius(14),
        )
        .on_hover_text("Back to the full window (Esc)")
        .clicked();
    let left_over = format_duration(
        reading.remaining_seconds(view.end_offset, view.appearance.font_size.points()),
    );
    right
        .add_sized(
            [TIME_LABEL, 20.0],
            egui::Label::new(
                egui::RichText::new(format!("−{left_over}"))
                    .monospace()
                    .color(egui::Color32::from_gray(200)),
            ),
        )
        .on_hover_text("Time left at this speed");
    exit
}

/// Side padding of the control bar, equal on both sides so the row's middle is the
/// window's middle.
const BAR_INSET: f32 = 16.0;
/// Gap kept clear on each side of the centred play controls.
const ROW_GAP: f32 = 14.0;
const CONTROL_SPACING: f32 = 6.0;
const DIVIDER: f32 = 12.0;
const SPEED_SLIDER: f32 = 84.0;
const SPEED_LABEL: f32 = 64.0;
const TRANSPARENCY_SLIDER: f32 = 90.0;
const PERCENT_LABEL: f32 = 38.0;
/// Width of the panel the tune button opens.
const TUNE_WIDTH: f32 = 250.0;
const FONT_LABEL: f32 = 26.0;
const PILL_WIDTH: f32 = 56.0;

/// Total width of items laid side by side with [`CONTROL_SPACING`] between them.
fn row_width(items: &[f32]) -> f32 {
    items.iter().sum::<f32>() + CONTROL_SPACING * items.len().saturating_sub(1) as f32
}

/// How wide each group of the lower row is. Every widget in it has a fixed size, so this
/// is exact, and the play controls can be centred without measuring a frame first.
fn group_widths(groups: ControlGroups) -> GroupWidths {
    // Voice follow sits with the speed: both decide how the Script moves.
    let mut left = vec![PILL_WIDTH, DIVIDER, ICON_BUTTON, SPEED_SLIDER, ICON_BUTTON];
    if groups.speed_label {
        left.push(SPEED_LABEL);
    }
    // Before Play: top, previous topic and maybe back a paragraph. After it: maybe
    // forward a paragraph, and next topic.
    let before: f32 = if groups.paragraphs { 3.0 } else { 2.0 };
    let after: f32 = before - 1.0;
    let mut centre = vec![ICON_BUTTON; before as usize];
    centre.push(PLAY_BUTTON);
    centre.extend(vec![ICON_BUTTON; after as usize]);
    let anchor = before * (ICON_BUTTON + CONTROL_SPACING) + PLAY_BUTTON / 2.0;
    let right = [PILL_WIDTH, ICON_BUTTON];
    GroupWidths {
        left: row_width(&left),
        centre: row_width(&centre),
        right: row_width(&right),
        anchor,
    }
}

fn transport(
    ui: &mut egui::Ui,
    phase: Phase,
    groups: ControlGroups,
    actions: &mut Vec<EditorAction>,
) {
    let button = |ui: &mut egui::Ui, icon, tip| ui.add(IconButton::new(icon, tip)).clicked();
    if button(ui, Icon::SkipToStart, "Back to the top (Home)") {
        actions.push(EditorAction::Jump(Jump::Top));
    }
    if button(ui, Icon::PreviousSection, "Previous topic (⇧←)") {
        actions.push(EditorAction::Jump(Jump::PreviousSection));
    }
    if groups.paragraphs && button(ui, Icon::PreviousParagraph, "Back a paragraph (←)") {
        actions.push(EditorAction::Jump(Jump::PreviousParagraph));
    }
    let playing = matches!(phase, Phase::Playing | Phase::Countdown { .. });
    let tip = if playing {
        "Pause (Space)"
    } else {
        "Play (Space)"
    };
    if ui.add(PlayButton::new(playing, tip)).clicked() {
        actions.push(EditorAction::TogglePlay);
    }
    if groups.paragraphs && button(ui, Icon::NextParagraph, "Forward a paragraph (→)") {
        actions.push(EditorAction::Jump(Jump::NextParagraph));
    }
    if button(ui, Icon::NextSection, "Next topic (⇧→)") {
        actions.push(EditorAction::Jump(Jump::NextSection));
    }
}

fn speed(ui: &mut egui::Ui, reading: &Reading, label: bool, actions: &mut Vec<EditorAction>) {
    if ui.add(IconButton::new(Icon::Minus, "Slower (↓)")).clicked() {
        actions.push(EditorAction::Slower);
    }
    let mut level = f32::from(reading.speed().get());
    let range = f32::from(SpeedLevel::MIN)..=f32::from(SpeedLevel::MAX);
    let slider = ThinSlider::new(&mut level, range, SPEED_SLIDER, "Scroll speed (↑/↓)").step(1.0);
    if ui.add(slider).changed() {
        actions.push(EditorAction::SetSpeed(level as u8));
    }
    if ui.add(IconButton::new(Icon::Plus, "Faster (↑)")).clicked() {
        actions.push(EditorAction::Faster);
    }
    if label {
        fixed_label(ui, SPEED_LABEL, &format!("Speed {}", reading.speed().get()));
    }
}

/// The button that opens the look of the text: size, transparency and mirroring. They're
/// set up once and then left alone, so they don't take room in the dock.
fn tune_button(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<EditorAction>) {
    let button = ui.add(IconButton::new(
        Icon::Tune,
        "Text size, transparency and mirroring",
    ));
    egui::Popup::menu(&button)
        .align(egui::RectAlign::TOP_END)
        // Clear of the dock, so the scrub bar and time stay in view.
        .gap(CONTROLS_HEIGHT - PLAY_BUTTON + 4.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::new()
                .fill(theme::POPUP_FILL)
                .corner_radius(16)
                .inner_margin(egui::Margin::symmetric(16, 10))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30))),
        )
        .show(|ui| tune_panel(ui, appearance, actions));
}

fn tune_panel(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<EditorAction>) {
    ui.set_width(TUNE_WIDTH);
    let row = |ui: &mut egui::Ui, label: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).color(egui::Color32::from_gray(190)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = CONTROL_SPACING;
                add(ui);
            });
        });
    };
    // Each row is laid out right to left.
    row(ui, "Text size", &mut |ui| {
        if ui
            .add(IconButton::new(Icon::Plus, "Larger text (⌘+)"))
            .clicked()
        {
            actions.push(EditorAction::FontLarger);
        }
        let points = format!("{:.0}", appearance.font_size.points());
        fixed_label(ui, FONT_LABEL, &points).on_hover_text("Font size (⌘0 resets)");
        if ui
            .add(IconButton::new(Icon::Minus, "Smaller text (⌘−)"))
            .clicked()
        {
            actions.push(EditorAction::FontSmaller);
        }
    });
    row(ui, "Transparency", &mut |ui| {
        let mut percent = appearance.transparency * 100.0;
        fixed_label(ui, PERCENT_LABEL, &format!("{percent:.0}%"));
        let slider = ThinSlider::new(
            &mut percent,
            0.0..=100.0,
            TRANSPARENCY_SLIDER,
            "How much of the screen behind shows through",
        );
        if ui.add(slider).changed() {
            let mut edited = appearance.clone();
            edited.set_transparency(percent / 100.0);
            actions.push(EditorAction::SetAppearance(edited));
        }
    });
    row(ui, "Mirror text", &mut |ui| {
        let mut mirror = appearance.mirror;
        let pill = PillToggle::new(
            &mut mirror,
            "Mirror",
            "Mirror the text, for beam-splitter glass",
            PILL_WIDTH,
        );
        if ui.add(pill).changed() {
            let mut edited = appearance.clone();
            edited.mirror = mirror;
            actions.push(EditorAction::SetAppearance(edited));
        }
    });
}

fn countdown_pill(ui: &mut egui::Ui, reading: &Reading, actions: &mut Vec<EditorAction>) {
    let mut countdown = reading.countdown_enabled();
    let pill = PillToggle::new(
        &mut countdown,
        "3·2·1",
        "Countdown before the Script moves",
        PILL_WIDTH,
    );
    if ui.add(pill).changed() {
        actions.push(EditorAction::SetCountdown(countdown));
    }
}

/// A label in a box of fixed width, so the row's width never depends on the text.
fn fixed_label(ui: &mut egui::Ui, width: f32, text: &str) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ICON_BUTTON), egui::Sense::hover());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(12.5),
        egui::Color32::from_gray(205),
    );
    response
}

/// A slim progress bar with a tick at each Section. Returns where it was clicked or
/// dragged to, as a fraction of the Script.
fn scrub_bar<Next>(ui: &mut egui::Ui, width: f32, view: &PlayerView<'_, Next>) -> Option<f32> {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::click_and_drag());
    let track = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 4.0));
    let hovered = response.hovered() || response.dragged();
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, egui::Color32::from_white_alpha(46));
    let progress = view.reading.progress(view.end_offset);
    let filled = egui::Rect::from_min_max(
        track.min,
        egui::pos2(track.left() + track.width() * progress, track.bottom()),
    );
    painter.rect_filled(filled, 2.0, theme::ACCENT);
    if view.end_offset > 0.0 {
        for &start in view.section_offsets {
            let fraction = (start / view.end_offset).clamp(0.0, 1.0);
            let x = track.left() + track.width() * fraction;
            let color = if fraction <= progress {
                theme::ACCENT_DARK
            } else {
                egui::Color32::from_white_alpha(150)
            };
            painter.vline(
                x,
                track.top() - 3.0..=track.bottom() + 3.0,
                egui::Stroke::new(2.0, color),
            );
        }
    }
    let knob = egui::pos2(filled.right(), track.center().y);
    if hovered {
        painter.circle_filled(knob, 11.0, theme::ACCENT_TINT);
    }
    painter.circle_filled(knob, if hovered { 7.0 } else { 5.5 }, egui::Color32::WHITE);
    painter.circle_stroke(
        knob,
        if hovered { 7.0 } else { 5.5 },
        egui::Stroke::new(1.5, theme::ACCENT),
    );
    let response = response.on_hover_text("Click or drag to move through the Script");
    if response.clicked() || response.dragged() {
        let x = response.interact_pointer_pos()?.x;
        return Some(((x - track.left()) / track.width()).clamp(0.0, 1.0));
    }
    None
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let cut: String = text.chars().take(max - 1).collect();
        format!("{cut}…")
    }
}

/// What a key press does over the Prompter: Space plays or pauses, ←/→ move a
/// paragraph, ⇧←/⇧→ a topic, ↑/↓ change speed and Home goes back to the top.
fn playback_action(shift: bool, key: egui::Key) -> Option<EditorAction> {
    use egui::Key;
    Some(match (shift, key) {
        (false, Key::Space) => EditorAction::TogglePlay,
        (false, Key::ArrowLeft) => EditorAction::Jump(Jump::PreviousParagraph),
        (false, Key::ArrowRight) => EditorAction::Jump(Jump::NextParagraph),
        (true, Key::ArrowLeft) => EditorAction::Jump(Jump::PreviousSection),
        (true, Key::ArrowRight) => EditorAction::Jump(Jump::NextSection),
        (false, Key::ArrowUp) => EditorAction::Faster,
        (false, Key::ArrowDown) => EditorAction::Slower,
        (false, Key::Home) => EditorAction::Jump(Jump::Top),
        _ => return None,
    })
}

/// Playback keys and ⌘ +/−/0 in the main window.
///
/// The keys are taken out of the frame's input, so the widget that last had focus (a
/// button, say) can't act on them too, and a stray focus is dropped so arrows don't walk
/// it around the controls. Only a text field in this window keeps its keys; the Script
/// editor lives in its own window, so it only ever sees keys typed there.
fn playback_keys(
    ctx: &egui::Context,
    clicker: &crate::settings::clicker::Clicker,
    escape_closes: bool,
    actions: &mut Vec<EditorAction>,
) {
    use egui::{Key, KeyboardShortcut, Modifiers};
    ctx.input_mut(|input| {
        for (key, action) in [
            (Key::Plus, EditorAction::FontLarger),
            (Key::Equals, EditorAction::FontLarger),
            (Key::Minus, EditorAction::FontSmaller),
            (Key::Num0, EditorAction::FontReset),
        ] {
            if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, key)) {
                actions.push(action);
            }
        }
        if input.consume_shortcut(&super::menu::keys::UNDER_CAMERA) {
            actions.push(EditorAction::ToggleUnderCamera);
        }
    });
    if ctx.text_edit_focused() {
        return;
    }
    if let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    ctx.input_mut(|input| {
        for action in super::clicker::take_actions(input, clicker, escape_closes) {
            actions.push(EditorAction::Clicker(action));
        }
    });
    ctx.input_mut(|input| {
        let keys = [
            Key::Space,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::Home,
        ];
        for shift in [true, false] {
            let modifiers = if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };
            for key in keys {
                if let Some(action) = playback_action(shift, key)
                    && input.consume_key(modifiers, key)
                {
                    actions.push(action);
                }
            }
        }
    });
}

/// Height of the title strip the Script and Settings windows draw themselves.
const POPUP_TITLE_HEIGHT: f32 = 32.0;
/// Room left at the start of that strip for the macOS close/minimise/zoom buttons.
const TRAFFIC_LIGHTS: f32 = 78.0;

/// A Script or Settings window: always opaque, whatever the Prompter's transparency,
/// with the system title bar's background hidden so the app draws a solid, themed
/// title strip under the window buttons instead of a see-through one.
/// How far below the window's top the topics list starts: under the title strip,
/// or, once it fades, under the logo if there is one.
fn topics_top(window: egui::Rect, alpha: f32) -> f32 {
    if super::brand::logo_rect(window, TITLE_HEIGHT, 0.0).is_some() {
        TITLE_HEIGHT
    } else {
        TITLE_HEIGHT * alpha
    }
}

fn popup_viewport(title: &str, size: [f32; 2], min_size: [f32; 2]) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size(min_size)
        .with_resizable(true)
        .with_transparent(false)
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false);
    match super::brand::window_icon() {
        Some(icon) => builder.with_icon(icon),
        None => builder,
    }
}

/// The solid title strip of a pop-up window; dragging it moves the window.
fn popup_title_bar(ui: &mut egui::Ui, title: &str) {
    let frame = egui::Frame::new()
        .fill(theme::POPUP_FILL)
        .stroke(egui::Stroke::NONE);
    egui::Panel::top(ui.scope_id().with("popup-title"))
        .exact_size(POPUP_TITLE_HEIGHT)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let drag = ui.interact(
                rect,
                ui.scope_id().with("drag"),
                egui::Sense::click_and_drag(),
            );
            if drag.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            let label_at = egui::pos2(rect.left() + TRAFFIC_LIGHTS, rect.center().y);
            ui.painter().text(
                label_at,
                egui::Align2::LEFT_CENTER,
                title,
                egui::FontId::proportional(14.0),
                egui::Color32::from_gray(235),
            );
        });
}

/// How long the focus outline lasts, in seconds.
const FOCUS_FLASH_SECONDS: f64 = 0.9;

/// How strong the focus outline is `elapsed` seconds in: full at first, gone at the end.
fn focus_flash_strength(elapsed: f64) -> f32 {
    if elapsed < 0.0 {
        return 0.0;
    }
    (1.0 - elapsed / FOCUS_FLASH_SECONDS).clamp(0.0, 1.0) as f32
}

fn minimise(ctx: &egui::Context) {
    ctx.send_viewport_cmd_to(
        egui::ViewportId::ROOT,
        egui::ViewportCommand::Minimized(true),
    );
}

/// Mouse movement, clicks or keys this frame.
fn user_active(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.pointer.delta() != egui::Vec2::ZERO
            || i.pointer.any_pressed()
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Key { .. }))
    })
}

fn set_title(ctx: &egui::Context, document: &ScriptDocument) {
    let marker = if document.is_dirty() { "• " } else { "" };
    let title = format!("{marker}{} — Lectern", document.display_name());
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
}

/// The window has no frame, so a grip in the bottom-right corner resizes it.
fn resize_grip(ctx: &egui::Context) {
    egui::Area::new(egui::Id::unique("resize-grip"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-2.0, -2.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(GRIP_SIZE, GRIP_SIZE), egui::Sense::drag());
            let response = response.on_hover_cursor(egui::CursorIcon::ResizeNwSe);
            let color = egui::Color32::from_white_alpha(if response.hovered() { 180 } else { 70 });
            for i in 1..=3 {
                let d = i as f32 * 4.5;
                ui.painter().line_segment(
                    [
                        rect.right_bottom() - egui::vec2(d, 2.0),
                        rect.right_bottom() - egui::vec2(2.0, d),
                    ],
                    egui::Stroke::new(1.5, color),
                );
            }
            if response.drag_started() {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::BeginResize(
                        egui::ResizeDirection::SouthEast,
                    ));
            }
        });
}

/// Notices float under the title bar, where they can't be missed.
/// Room the controls take at the bottom of the window.
fn dock_height(presenting: bool) -> f32 {
    if presenting {
        COMPACT_HEIGHT
    } else {
        CONTROLS_HEIGHT + DOCK_MARGIN
    }
}

/// Shows the notices as toasts, `above` points up from the window's bottom.
fn notices_overlay(ctx: &egui::Context, notices: &mut Notices, presenting: bool, above: f32) {
    if notices.items().is_empty() {
        return;
    }
    // While presenting, only problems interrupt the Script. Tips wait.
    if presenting
        && !notices
            .items()
            .iter()
            .any(|n| n.level == super::notices::NoticeLevel::Error)
    {
        return;
    }
    notices.tick(ctx.input(|i| i.time));
    egui::Area::new(egui::Id::unique("notices"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -above))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_max_width(520.0);
            notices.show(ui);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tune panel opens from its button, stays while it's used, and closes on Escape
    /// or a click anywhere else.
    #[test]
    fn the_tune_panel_closes_on_escape_or_a_click_outside() {
        let ctx = egui::Context::default();
        let appearance = Appearance::default();
        let button = std::cell::Cell::new(egui::Pos2::ZERO);
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    DEFAULT_SIZE.into(),
                )),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(input, |ui| {
                let at =
                    egui::Rect::from_min_size(egui::pos2(900.0, 280.0), egui::vec2(32.0, 32.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
                tune_button(&mut child, &appearance, &mut actions);
                button.set(at.center());
            });
            output.textures_delta.clear();
        };
        let click = |pos: egui::Pos2| {
            frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            frame(vec![]);
        };
        let open = || egui::Popup::is_any_open(&ctx);
        frame(vec![]);
        assert!(!open());
        click(button.get());
        assert!(open(), "the button opens it");
        click(egui::pos2(800.0, 180.0));
        assert!(open(), "using the panel keeps it");
        click(egui::pos2(200.0, 100.0));
        assert!(!open(), "a click outside closes it");
        click(button.get());
        assert!(open());
        frame(vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        frame(vec![]);
        assert!(!open(), "Escape closes it");
    }

    #[test]
    fn every_topic_keeps_a_place_on_the_rail() {
        let rail = egui::Rect::from_min_size(egui::pos2(0.0, 40.0), egui::vec2(34.0, 240.0));
        let few: Vec<_> = rail_slots(rail, 3).collect();
        assert_eq!(few[0].height(), RAIL_STEP);
        assert_eq!(few[1].center().y, rail.center().y);
        let many: Vec<_> = rail_slots(rail, 80).collect();
        assert_eq!(many.len(), 80);
        assert!(many[0].top() >= rail.top() - 0.01);
        assert!(many[79].bottom() <= rail.bottom() + 0.01);
        assert_eq!(rail_slots(rail, 0).count(), 0);
    }

    #[test]
    fn the_running_glow_breathes_but_never_goes_out() {
        let samples: Vec<f32> = (0..300).map(|i| glow_pulse(f64::from(i) * 0.01)).collect();
        let (low, high) = samples
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(low >= 0.59 && high <= 1.01, "{low} {high}");
        assert!(high - low > 0.3, "it should visibly pulse");
    }

    fn space_press() -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        }
    }

    /// Runs frames of a window holding one button (focused) and, optionally, a text field
    /// (focused instead). Returns the actions from the last frame and whether the button
    /// was pressed in it.
    fn press_space(focus_text: bool) -> (Vec<EditorAction>, bool) {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut result = (Vec::new(), false);
        for input in [egui::RawInput::default(), space_press()] {
            let mut output = ctx.run_ui(input, |ui| {
                let mut actions = Vec::new();
                playback_keys(ui.ctx(), &Default::default(), false, &mut actions);
                let button = ui.add(egui::Button::new("Next"));
                let field = ui.add(egui::TextEdit::singleline(&mut text));
                let focus = if focus_text { field.id } else { button.id };
                ui.ctx().memory_mut(|m| m.request_focus(focus));
                result = (actions, button.clicked());
            });
            output.textures_delta.clear();
        }
        result
    }

    #[test]
    fn space_plays_even_when_a_button_has_focus() {
        let (actions, button_pressed) = press_space(false);
        assert_eq!(actions, vec![EditorAction::TogglePlay]);
        assert!(!button_pressed);
    }

    #[test]
    fn space_types_into_a_focused_text_field_instead() {
        let (actions, _) = press_space(true);
        assert!(actions.is_empty());
    }

    #[test]
    fn group_widths_count_every_control_and_gap() {
        let all = group_widths(ControlGroups::ALL);
        // Top, previous topic, back, Play, forward, next topic: five gaps.
        assert_eq!(all.centre, 44.0 + 5.0 * 32.0 + 5.0 * 6.0);
        // Voice, divider, −, slider, +, readout: five gaps.
        assert_eq!(
            all.left,
            56.0 + 12.0 + 32.0 + 84.0 + 32.0 + 64.0 + 5.0 * 6.0
        );
        let fewest = group_widths(ControlGroups {
            paragraphs: false,
            speed_label: false,
        });
        assert_eq!(fewest.centre, 44.0 + 3.0 * 32.0 + 3.0 * 6.0);
        assert_eq!(fewest.right, 56.0 + 32.0 + 6.0);
    }

    #[test]
    fn at_the_default_size_every_control_fits_with_play_centred() {
        let row = DEFAULT_SIZE[0] - 2.0 * (DOCK_MARGIN + BAR_INSET);
        let groups = fit_groups(row, ROW_GAP, group_widths);
        assert_eq!(groups, ControlGroups::ALL);
        let widths = group_widths(groups);
        let zones = row_zones(0.0, row, widths.centre, widths.anchor, ROW_GAP);
        let play_middle = zones.centre.0 + widths.anchor;
        assert_eq!(play_middle, row / 2.0);
        // Play's middle really is `anchor` in: three 32 px buttons and gaps before it.
        assert_eq!(widths.anchor, 3.0 * (32.0 + 6.0) + 22.0);
    }

    #[test]
    fn plain_keys_drive_playback_and_others_do_nothing() {
        use egui::Key;
        assert_eq!(
            playback_action(false, Key::Space),
            Some(EditorAction::TogglePlay)
        );
        assert_eq!(
            playback_action(false, Key::ArrowLeft),
            Some(EditorAction::Jump(Jump::PreviousParagraph))
        );
        assert_eq!(
            playback_action(false, Key::ArrowRight),
            Some(EditorAction::Jump(Jump::NextParagraph))
        );
        assert_eq!(
            playback_action(false, Key::ArrowUp),
            Some(EditorAction::Faster)
        );
        assert_eq!(
            playback_action(false, Key::ArrowDown),
            Some(EditorAction::Slower)
        );
        assert_eq!(
            playback_action(false, Key::Home),
            Some(EditorAction::Jump(Jump::Top))
        );
        assert_eq!(playback_action(false, Key::A), None);
        assert_eq!(playback_action(false, Key::Enter), None);
    }

    #[test]
    fn pop_up_windows_are_opaque_with_a_drawn_title_strip() {
        let builder = popup_viewport("Script", [560.0, 480.0], [380.0, 280.0]);
        assert_eq!(builder.transparent, Some(false));
        assert_eq!(builder.fullsize_content_view, Some(true));
        assert_eq!(builder.titlebar_shown, Some(false));
        assert_eq!(builder.title_shown, Some(false));
        assert_eq!(theme::POPUP_TITLE_FILL.a(), 255);
        assert_eq!(theme::POPUP_FILL.a(), 255);
    }

    #[test]
    fn the_focus_outline_fades_out() {
        assert_eq!(focus_flash_strength(0.0), 1.0);
        assert!(focus_flash_strength(0.45) > 0.4 && focus_flash_strength(0.45) < 0.6);
        assert_eq!(focus_flash_strength(FOCUS_FLASH_SECONDS), 0.0);
        assert_eq!(focus_flash_strength(5.0), 0.0);
    }

    #[test]
    fn shift_arrows_jump_by_topic() {
        use egui::Key;
        assert_eq!(
            playback_action(true, Key::ArrowLeft),
            Some(EditorAction::Jump(Jump::PreviousSection))
        );
        assert_eq!(
            playback_action(true, Key::ArrowRight),
            Some(EditorAction::Jump(Jump::NextSection))
        );
        assert_eq!(playback_action(true, Key::Space), None);
    }

    #[test]
    fn the_layout_from_last_launch_comes_back_unchanged() {
        let layout = WindowLayout {
            topics_hidden: true,
            script_popup: Some(WindowFrame {
                position: Point { x: 12.0, y: 34.0 },
                size: Size {
                    width: 600.0,
                    height: 500.0,
                },
            }),
            settings_popup: None,
        };
        assert_eq!(Player::with_layout(layout).layout(), layout);
        assert!(
            !Player::with_layout(WindowLayout::default())
                .layout()
                .topics_hidden
        );
    }

    #[test]
    fn a_pop_up_opens_where_it_was_and_keeps_that_spot_while_open() {
        let frame = WindowFrame {
            position: Point { x: 50.0, y: 70.0 },
            size: Size {
                width: 500.0,
                height: 400.0,
            },
        };
        let mut place = PopupPlace {
            remembered: Some(frame),
            ..PopupPlace::default()
        };
        let builder = place.builder(egui::ViewportBuilder::default());
        assert_eq!(builder.position, Some(egui::pos2(50.0, 70.0)));
        assert_eq!(builder.inner_size, Some(egui::vec2(500.0, 400.0)));

        // Moved by hand while open: the builder keeps the opening spot.
        place.remembered = Some(WindowFrame {
            position: Point { x: 300.0, y: 70.0 },
            ..frame
        });
        let builder = place.builder(egui::ViewportBuilder::default());
        assert_eq!(builder.position, Some(egui::pos2(50.0, 70.0)));

        // Reopened: it comes back where it was left.
        place.closed();
        let builder = place.builder(egui::ViewportBuilder::default());
        assert_eq!(builder.position, Some(egui::pos2(300.0, 70.0)));
    }
}
