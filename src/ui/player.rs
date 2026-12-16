//! The one window, laid out like a media player: the Prompter fills it, topic navigation
//! sits on the left, a title bar and control bar float over it (fading out during a
//! Reading), and Script and Settings open as floating pop-ups.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::Bindings;
use crate::reading::{Jump, Phase, Reading, SpeedLevel};
use crate::script::{ScriptDocument, SectionTopic};
use crate::settings::{
    Appearance, MouseActions, Placement, Point, Size, WindowFrame, WindowLayout,
};

use super::chrome::{
    ChromeFade, ControlGroups, Popups, TopicFollower, TopicState, format_duration, row_zones,
    topic_state,
};
use super::editor::{self, EditorAction, PendingChoice, ShareView};
use super::notices::Notices;
use super::prompter::{LINK_COLOR, PrompterEvent, PrompterOutput, PrompterView, Stage};
use super::settings_panel::{self, SettingsTab, SettingsView};

const TITLE_HEIGHT: f32 = 40.0;
const CONTROLS_HEIGHT: f32 = 86.0;
const BAR_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(16, 17, 21, 232);
const TOPICS_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(12, 13, 18, 195);
const POPUP_FILL: egui::Color32 = egui::Color32::from_rgb(24, 25, 30);
const ACCENT: egui::Color32 = LINK_COLOR;
const GRIP_SIZE: f32 = 16.0;
/// Sizes in the control bar's lower row, so the play controls can be centred exactly.
const ICON_SIZE: f32 = 28.0;
const PLAY_SIZE: f32 = 38.0;
const CONTROL_SPACING: f32 = 6.0;
/// The window's size on first launch: a strip under the webcam.
pub const DEFAULT_SIZE: [f32; 2] = [960.0, 340.0];
pub const MIN_SIZE: [f32; 2] = [480.0, 220.0];

/// Read-only state the window draws.
pub struct PlayerView<'a, Next> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    pub mouse: MouseActions,
    pub hotkeys: &'a Bindings,
    /// False while hidden by its hotkey: nothing is drawn and the mouse passes through.
    pub visible: bool,
    pub share: ShareView,
    pub share_badge: bool,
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
    dragging: bool,
    started: bool,
}

impl Player {
    /// A window laid out as it was last time.
    pub fn with_layout(layout: WindowLayout) -> Self {
        let mut player = Self {
            show_topics: !layout.topics_hidden,
            ..Self::default()
        };
        player.script_place.remembered = layout.script_popup;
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
            if std::env::var_os("TELEPROMPTER_DEV_DRAWERS").is_some() {
                self.popups = Popups {
                    script: true,
                    settings: true,
                };
            }
        }
        set_title(&ctx, view.document);
        super::hotkeys::capture_keys(&ctx, &mut out.actions);
        editor::shortcuts(&ctx, &mut out.actions);
        editor::dropped_files(&ctx, &mut out.actions);
        self.popup_shortcuts(&ctx);
        // Before any widget runs, so a focused button never also takes Space or an arrow.
        playback_keys(&ctx, &mut out.actions);
        self.sync_window(&ctx, &view, &mut out.prompter.events);

        let choice_in_script = self.popups.script
            && matches!(
                view.pending,
                Some(PendingChoice::UnsavedChanges { .. } | PendingChoice::OpenLossy { .. })
            );
        let choice_in_settings = !choice_in_script
            && self.popups.settings
            && matches!(
                view.pending,
                Some(PendingChoice::HotkeyPermission { .. } | PendingChoice::ShareTip)
            );

        if view.visible {
            let now = ctx.input(|i| i.time);
            if user_active(&ctx) {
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

            egui::CentralPanel::no_frame().show(ui, |ui| {
                let rect = ui.max_rect();
                let [r, g, b, a] = view.appearance.background_rgba();
                ui.painter().rect_filled(
                    rect,
                    10.0,
                    egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                );

                let show_topics = self.show_topics && rect.width() >= 520.0;
                let topics_width = if show_topics {
                    (rect.width() * 0.23).clamp(175.0, 225.0)
                } else {
                    0.0
                };
                let stage_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + topics_width, rect.top()),
                    rect.right_bottom(),
                );

                let prompter = PrompterView {
                    document: view.document,
                    reading: view.reading,
                    appearance: view.appearance,
                    share_badge: view.share_badge,
                };
                self.stage
                    .show(ui, stage_rect, &prompter, &mut out.prompter);

                if show_topics {
                    let topics_rect = egui::Rect::from_min_max(
                        egui::pos2(rect.left(), rect.top() + TITLE_HEIGHT * alpha),
                        egui::pos2(
                            rect.left() + topics_width,
                            rect.bottom() - CONTROLS_HEIGHT * alpha,
                        ),
                    );
                    let reveal = self.topic_follower.update(view.current_section);
                    topics_nav(
                        ui,
                        topics_rect,
                        &mut self.show_topics,
                        reveal,
                        &view,
                        &mut out.actions,
                    );
                }

                if alpha > 0.0 {
                    self.title_bar(ui, rect, alpha, &view, &mut out);
                    control_bar(ui, rect, alpha, &view, &mut out.actions);
                }
            });

            resize_grip(&ctx);
            notices_overlay(&ctx, notices);
            if !choice_in_script
                && !choice_in_settings
                && let Some(choice) = view.pending
            {
                editor::choice_dialog(&ctx, choice, &mut out.actions);
            }
        } else {
            // Keep reporting the last layout, so the Reading isn't clamped to nothing.
            let (end_offset, anchors) = self.stage.last_layout();
            out.prompter.end_offset = end_offset;
            out.prompter.anchors = anchors;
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
        use egui::{Key, KeyboardShortcut, Modifiers};
        ctx.input_mut(|input| {
            if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::E)) {
                self.popups.script = !self.popups.script;
            }
            if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma)) {
                self.popups.settings = !self.popups.settings;
            }
        });
        let typing = ctx.egui_wants_keyboard_input();
        if !typing && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.popups = Popups::default();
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
                egui::ViewportBuilder::default()
                    .with_title("Script — Teleprompter")
                    .with_inner_size([560.0, 480.0])
                    .with_min_inner_size([380.0, 280.0])
                    .with_resizable(true)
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
                editor::shortcuts(&popup_ctx, actions);
                editor::dropped_files(&popup_ctx, actions);
                self.popup_shortcuts(&popup_ctx);
                let frame = egui::Frame::new()
                    .fill(POPUP_FILL)
                    .inner_margin(egui::Margin::same(14));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                    editor::script_popup(
                        ui,
                        view.document,
                        view.reading.speed(),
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
                egui::ViewportBuilder::default()
                    .with_title("Settings — Teleprompter")
                    .with_inner_size([480.0, 460.0])
                    .with_min_inner_size([380.0, 320.0])
                    .with_resizable(true)
                    .with_window_level(level),
            );
            let settings = SettingsView {
                reading: view.reading,
                appearance: view.appearance,
                mouse: view.mouse,
                hotkeys: view.hotkeys,
                share: view.share,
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
                self.popup_shortcuts(&popup_ctx);
                let frame = egui::Frame::new()
                    .fill(POPUP_FILL)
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

        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(egui::vec2(10.0, 6.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.multiply_opacity(alpha);
        child.painter().rect_filled(
            bar,
            egui::CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            },
            BAR_FILL,
        );
        let ui = &mut child;
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);

        ui.menu_button(egui::RichText::new("☰").size(16.0), |ui| {
            editor::main_menu(ui, view.recent, view.share, &mut out.actions);
        })
        .response
        .on_hover_text("Menu");

        ui.add(
            egui::Button::new("📑 Topics")
                .selected(self.show_topics)
                .min_size(egui::vec2(0.0, 26.0)),
        )
        .on_hover_text("Show or hide topic navigation")
        .clicked()
        .then(|| self.show_topics = !self.show_topics);

        ui.separator();

        let dirty = if view.document.is_dirty() { "● " } else { "" };
        ui.label(
            egui::RichText::new(format!("{dirty}{}", view.document.display_name()))
                .strong()
                .color(egui::Color32::from_gray(225)),
        );
        let (icon, colour) = settings_panel::share_badge(view.share.safety);
        ui.colored_label(colour, icon).on_hover_text(format!(
            "{}\n{}",
            view.share.safety.label(),
            view.share.safety.explanation()
        ));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if icon_button(ui, "×", "Quit", 18.0).clicked() {
                out.actions.push(EditorAction::Quit);
            }
            if icon_button(ui, "–", "Minimise", 16.0).clicked() {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            ui.separator();
            if ui
                .add(
                    egui::Button::new("⚙ Settings")
                        .selected(self.popups.settings)
                        .min_size(egui::vec2(0.0, 26.0)),
                )
                .on_hover_text("Settings (⌘,)")
                .clicked()
            {
                self.popups.settings = !self.popups.settings;
            }
            if ui
                .add(
                    egui::Button::new("✏ Script")
                        .selected(self.popups.script)
                        .min_size(egui::vec2(0.0, 26.0)),
                )
                .on_hover_text("Open or edit the Script (⌘E)")
                .clicked()
            {
                self.popups.script = !self.popups.script;
            }
        });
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
            let window = Size {
                width: outer.width(),
                height: outer.height(),
            };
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
        egui::pos2(window_rect.left(), window_rect.bottom() - CONTROLS_HEIGHT),
        window_rect.right_bottom(),
    );
    // Swallow clicks on the bar's background so they don't reach the Prompter.
    ui.interact(bar, ui.scope_id().with("controls-bg"), egui::Sense::click());
    let inner = egui::Rect::from_min_max(
        bar.min + egui::vec2(14.0, 8.0),
        bar.max - egui::vec2(20.0, 8.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.multiply_opacity(alpha);
    child.painter().rect_filled(
        bar,
        egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: 10,
            se: 10,
        },
        BAR_FILL,
    );
    let ui = &mut child;
    let groups = ControlGroups::for_width(bar.width());
    let reading = view.reading;
    let font = view.appearance.font_size.points();

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 20.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            let remaining = format_duration(reading.remaining_seconds(view.end_offset, font));
            let percent = (reading.progress(view.end_offset) * 100.0).round();
            ui.label(
                egui::RichText::new(format!("{percent:>3.0}%  −{remaining}"))
                    .monospace()
                    .color(egui::Color32::from_gray(200)),
            )
            .on_hover_text("How far through, and time left at this speed");
            ui.add_space(6.0);
            let scrub_width = ui.available_width().max(80.0);
            if let Some(fraction) = scrub_bar(ui, scrub_width, view) {
                actions.push(EditorAction::Seek(fraction));
            }
        },
    );

    ui.add_space(4.0);

    // Lower row: speed on the left, play controls in the exact middle, look on the right.
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PLAY_SIZE),
        egui::Sense::hover(),
    );
    let zones = row_zones(
        row.left(),
        row.right(),
        transport_width(groups.paragraphs),
        16.0,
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
    speed(&mut left, reading, groups.speed_label, actions);

    let mut centre = zone(
        ui,
        zones.centre,
        egui::Layout::left_to_right(egui::Align::Center),
    );
    // No padding, so each button is exactly its minimum size and the measured width holds.
    centre.spacing_mut().button_padding = egui::Vec2::ZERO;
    transport(&mut centre, reading.phase(), groups, actions);

    let mut right = zone(
        ui,
        zones.right,
        egui::Layout::right_to_left(egui::Align::Center),
    );
    toggles(&mut right, view.appearance, reading, actions);
    if groups.look {
        right.separator();
        look(&mut right, view.appearance, actions);
    }
}

/// Width of the play controls: the round Play button, the topic jumps and, when they
/// fit, the paragraph steps, with the spacing between them.
fn transport_width(paragraphs: bool) -> f32 {
    let icons: u8 = if paragraphs { 4 } else { 2 };
    let gaps = f32::from(icons);
    PLAY_SIZE + f32::from(icons) * ICON_SIZE + gaps * CONTROL_SPACING
}

fn transport(
    ui: &mut egui::Ui,
    phase: Phase,
    groups: ControlGroups,
    actions: &mut Vec<EditorAction>,
) {
    if icon_button(ui, "⏪", "Previous Topic", 17.0).clicked() {
        actions.push(EditorAction::Jump(Jump::PreviousSection));
    }
    if groups.paragraphs && icon_button(ui, "‹", "Back a paragraph (←)", 20.0).clicked() {
        actions.push(EditorAction::Jump(Jump::PreviousParagraph));
    }
    let (icon, tip) = match phase {
        Phase::Playing | Phase::Countdown { .. } => ("⏸", "Pause (Space)"),
        Phase::Idle | Phase::Paused | Phase::Finished => ("▶", "Play (Space)"),
    };
    let play = egui::Button::new(
        egui::RichText::new(icon)
            .size(20.0)
            .color(egui::Color32::BLACK),
    )
    .fill(ACCENT)
    .corner_radius(PLAY_SIZE / 2.0)
    .min_size(egui::vec2(PLAY_SIZE, PLAY_SIZE));
    if ui.add(play).on_hover_text(tip).clicked() {
        actions.push(EditorAction::TogglePlay);
    }
    if groups.paragraphs && icon_button(ui, "›", "Forward a paragraph (→)", 20.0).clicked() {
        actions.push(EditorAction::Jump(Jump::NextParagraph));
    }
    if icon_button(ui, "⏩", "Next Topic", 17.0).clicked() {
        actions.push(EditorAction::Jump(Jump::NextSection));
    }
}

fn speed(ui: &mut egui::Ui, reading: &Reading, label: bool, actions: &mut Vec<EditorAction>) {
    if icon_button(ui, "⏮", "Back to the top", 15.0).clicked() {
        actions.push(EditorAction::Jump(Jump::Top));
    }
    if icon_button(ui, "−", "Slower (↓)", 18.0).clicked() {
        actions.push(EditorAction::Slower);
    }
    let mut level = reading.speed().get();
    let slider = egui::Slider::new(&mut level, SpeedLevel::MIN..=SpeedLevel::MAX)
        .show_value(false)
        .trailing_fill(true);
    ui.spacing_mut().slider_width = if label { 90.0 } else { 64.0 };
    if ui.add(slider).on_hover_text("Scroll speed").changed() {
        actions.push(EditorAction::SetSpeed(level));
    }
    if icon_button(ui, "+", "Faster (↑)", 18.0).clicked() {
        actions.push(EditorAction::Faster);
    }
    if label {
        ui.label(
            egui::RichText::new(format!("Speed {level:>2}"))
                .monospace()
                .color(egui::Color32::from_gray(200)),
        );
    }
}

/// Transparency and font size, right in the bar.
fn look(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<EditorAction>) {
    if icon_button(ui, "A+", "Larger text (⌘+)", 14.0).clicked() {
        actions.push(EditorAction::FontLarger);
    }
    ui.label(
        egui::RichText::new(format!("{:>3.0}", appearance.font_size.points()))
            .monospace()
            .color(egui::Color32::from_gray(200)),
    )
    .on_hover_text("Font size (⌘0 resets)");
    if icon_button(ui, "A−", "Smaller text (⌘−)", 13.0).clicked() {
        actions.push(EditorAction::FontSmaller);
    }
    ui.separator();
    let mut percent = appearance.transparency * 100.0;
    ui.spacing_mut().slider_width = 80.0;
    let slider = egui::Slider::new(&mut percent, 0.0..=100.0)
        .show_value(false)
        .trailing_fill(true);
    if ui
        .add(slider)
        .on_hover_text(format!("Transparency {percent:.0}%"))
        .changed()
    {
        let mut edited = appearance.clone();
        edited.set_transparency(percent / 100.0);
        actions.push(EditorAction::SetAppearance(edited));
    }
    ui.label(egui::RichText::new("◐").size(16.0))
        .on_hover_text("Transparency: how much of the screen behind shows through");
}

fn toggles(
    ui: &mut egui::Ui,
    appearance: &Appearance,
    reading: &Reading,
    actions: &mut Vec<EditorAction>,
) {
    let mut mirror = appearance.mirror;
    if ui
        .add(
            egui::Button::new("⇋")
                .selected(mirror)
                .min_size(egui::vec2(28.0, 26.0)),
        )
        .on_hover_text("Mirror the text")
        .clicked()
    {
        mirror = !mirror;
        let mut edited = appearance.clone();
        edited.mirror = mirror;
        actions.push(EditorAction::SetAppearance(edited));
    }
    let mut countdown = reading.countdown_enabled();
    if ui
        .add(
            egui::Button::new("3·2·1")
                .selected(countdown)
                .min_size(egui::vec2(44.0, 26.0)),
        )
        .on_hover_text("Countdown before the Script moves")
        .clicked()
    {
        countdown = !countdown;
        actions.push(EditorAction::SetCountdown(countdown));
    }
}

/// A slim progress bar with a tick at each Section. Returns where it was clicked or
/// dragged to, as a fraction of the Script.
fn scrub_bar<Next>(ui: &mut egui::Ui, width: f32, view: &PlayerView<'_, Next>) -> Option<f32> {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::click_and_drag());
    let track = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 4.0));
    let hovered = response.hovered() || response.dragged();
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, egui::Color32::from_white_alpha(50));
    let progress = view.reading.progress(view.end_offset);
    let filled = egui::Rect::from_min_max(
        track.min,
        egui::pos2(track.left() + track.width() * progress, track.bottom()),
    );
    painter.rect_filled(filled, 2.0, ACCENT);
    if view.end_offset > 0.0 {
        for &start in view.section_offsets {
            let x = track.left() + track.width() * (start / view.end_offset).clamp(0.0, 1.0);
            painter.vline(
                x,
                track.top() - 3.0..=track.bottom() + 3.0,
                egui::Stroke::new(2.0, egui::Color32::from_white_alpha(160)),
            );
        }
    }
    let knob = egui::pos2(track.left() + track.width() * progress, track.center().y);
    painter.circle_filled(knob, if hovered { 7.0 } else { 5.0 }, egui::Color32::WHITE);
    let response = response.on_hover_text("Click or drag to move through the Script");
    if response.clicked() || response.dragged() {
        let x = response.interact_pointer_pos()?.x;
        return Some(((x - track.left()) / track.width()).clamp(0.0, 1.0));
    }
    None
}

fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str, size: f32) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(icon)
            .size(size)
            .color(egui::Color32::from_gray(230)),
    )
    .frame(false)
    .min_size(egui::vec2(ICON_SIZE, ICON_SIZE));
    ui.add(button).on_hover_text(tip)
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let cut: String = text.chars().take(max - 1).collect();
        format!("{cut}…")
    }
}

/// What a plain key press does over the Prompter: Space plays or pauses, ←/→ move a
/// paragraph, ↑/↓ change speed.
fn playback_action(key: egui::Key) -> Option<EditorAction> {
    use egui::Key;
    Some(match key {
        Key::Space => EditorAction::TogglePlay,
        Key::ArrowLeft => EditorAction::Jump(Jump::PreviousParagraph),
        Key::ArrowRight => EditorAction::Jump(Jump::NextParagraph),
        Key::ArrowUp => EditorAction::Faster,
        Key::ArrowDown => EditorAction::Slower,
        _ => return None,
    })
}

/// Playback keys and ⌘ +/−/0 in the main window.
///
/// The keys are taken out of the frame's input, so the widget that last had focus (a
/// button, say) can't act on them too, and a stray focus is dropped so arrows don't walk
/// it around the controls. Only a text field in this window keeps its keys; the Script
/// editor lives in its own window, so it only ever sees keys typed there.
fn playback_keys(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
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
    });
    if ctx.text_edit_focused() {
        return;
    }
    if let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    ctx.input_mut(|input| {
        for key in [
            Key::Space,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
        ] {
            if input.consume_key(Modifiers::NONE, key)
                && let Some(action) = playback_action(key)
            {
                actions.push(action);
            }
        }
    });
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
    let title = format!("{marker}{} — Teleprompter", document.display_name());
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
fn notices_overlay(ctx: &egui::Context, notices: &mut Notices) {
    if notices.items().is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("notices"))
        .anchor(
            egui::Align2::CENTER_TOP,
            egui::vec2(0.0, TITLE_HEIGHT + 8.0),
        )
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(34, 36, 44))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(30)))
                .show(ui, |ui| {
                    ui.set_max_width(520.0);
                    notices.show(ui);
                });
        });
}

/// The look shared by every part of the window: dark, roomy, rounded.
pub fn install_style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.55);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
        style.visuals.panel_fill = POPUP_FILL;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
                playback_keys(ui.ctx(), &mut actions);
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
    fn the_play_controls_width_counts_every_button_and_gap() {
        // Play, two topic jumps, two paragraph steps, four gaps.
        assert_eq!(transport_width(true), 38.0 + 4.0 * 28.0 + 4.0 * 6.0);
        assert_eq!(transport_width(false), 38.0 + 2.0 * 28.0 + 2.0 * 6.0);
    }

    #[test]
    fn plain_keys_drive_playback_and_others_do_nothing() {
        use egui::Key;
        assert_eq!(playback_action(Key::Space), Some(EditorAction::TogglePlay));
        assert_eq!(
            playback_action(Key::ArrowLeft),
            Some(EditorAction::Jump(Jump::PreviousParagraph))
        );
        assert_eq!(
            playback_action(Key::ArrowRight),
            Some(EditorAction::Jump(Jump::NextParagraph))
        );
        assert_eq!(playback_action(Key::ArrowUp), Some(EditorAction::Faster));
        assert_eq!(playback_action(Key::ArrowDown), Some(EditorAction::Slower));
        assert_eq!(playback_action(Key::A), None);
        assert_eq!(playback_action(Key::Enter), None);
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
