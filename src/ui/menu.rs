//! Pop-up menus and drop-downs drawn the way macOS draws its menus: compact rows, a
//! checkmark column, a full-width accent highlight, dimmed shortcuts on the right in
//! the ⌃⌥⇧⌘ glyphs, thin separators and a chevron on submenus.

use std::sync::Arc;

use eframe::egui::{
    self, AtomKind, AtomPaintArgs, IntoSizedResult, KeyboardShortcut, SizedAtomKind, Stroke, Style,
    Ui, Vec2, style::StyleModifier, vec2,
};

use super::theme;

/// Height of one menu row.
pub const ROW_HEIGHT: f32 = 22.0;
/// Space between a row's edges and its text.
pub const ROW_PADDING: f32 = 10.0;
/// Width of the column on the left that holds checkmarks.
pub const CHECK_COLUMN: f32 = 14.0;
/// Corner radius of the menu panel.
pub const PANEL_RADIUS: u8 = 7;
/// Corner radius of the highlight behind the hovered row.
pub const HIGHLIGHT_RADIUS: u8 = 5;

/// One clickable menu row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem<'a> {
    pub label: &'a str,
    pub shortcut: Option<KeyboardShortcut>,
    /// `Some` for a toggle or a choice: shows a checkmark when true.
    pub checked: Option<bool>,
    pub enabled: bool,
}

impl<'a> MenuItem<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            shortcut: None,
            checked: None,
            enabled: true,
        }
    }

    pub fn shortcut(mut self, shortcut: KeyboardShortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The shortcut as macOS writes it, such as "⇧⌘S".
    pub fn shortcut_text(&self) -> Option<String> {
        self.shortcut.map(mac_shortcut)
    }
}

/// A shortcut as macOS shows it in menus: modifiers in the order ⌃⌥⇧⌘, then the key.
pub fn mac_shortcut(shortcut: KeyboardShortcut) -> String {
    let m = shortcut.modifiers;
    let mut text = String::new();
    if m.ctrl {
        text.push('⌃');
    }
    if m.alt {
        text.push('⌥');
    }
    if m.shift {
        text.push('⇧');
    }
    if m.command || m.mac_cmd {
        text.push('⌘');
    }
    text.push_str(&key_glyph(shortcut.logical_key));
    text
}

/// How macOS menus name a key.
pub fn key_glyph(key: egui::Key) -> String {
    use egui::Key;
    let glyph = match key {
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::Space => "Space",
        Key::Enter => "↩",
        Key::Escape => "⎋",
        Key::Tab => "⇥",
        Key::Backspace => "⌫",
        Key::Delete => "⌦",
        Key::Home => "↖",
        Key::End => "↘",
        Key::PageUp => "⇞",
        Key::PageDown => "⇟",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Plus | Key::Equals => "+",
        Key::Minus => "−",
        other => return other.name().to_uppercase(),
    };
    glyph.to_owned()
}

/// The widest a row needs to be: padding, checkmark column, label, a gap, then the
/// shortcut. Rows in one menu share the widest width.
pub fn row_width(label_width: f32, shortcut_width: f32) -> f32 {
    let gap = if shortcut_width > 0.0 { 28.0 } else { 0.0 };
    ROW_PADDING + CHECK_COLUMN + 6.0 + label_width + gap + shortcut_width + ROW_PADDING
}

/// The narrowest a menu gets, as in macOS.
pub const MIN_MENU_WIDTH: f32 = 180.0;
/// The widest a menu gets; longer labels are cut short.
pub const MAX_MENU_WIDTH: f32 = 320.0;
/// Room for a submenu's chevron.
const CHEVRON_WIDTH: f32 = 10.0;

/// A menu's width from its widest row, kept between [`MIN_MENU_WIDTH`] and
/// [`MAX_MENU_WIDTH`].
pub fn menu_width(widest_row: f32) -> f32 {
    widest_row.clamp(MIN_MENU_WIDTH, MAX_MENU_WIDTH)
}

/// Widest rows of a menu, measured as its rows are drawn, so the menu can be exactly that
/// wide. The current frame's widest row is used from the next frame on.
#[derive(Debug, Clone, Copy, Default)]
struct Widths {
    frame: u64,
    this_frame: f32,
    last_frame: f32,
}

/// Sizes the menu holding `ui` to fit its rows, and notes one row of `natural` width.
fn fit(ui: &mut Ui, natural: f32) {
    let root = egui::containers::menu::find_menu_root(ui)
        .unique_id
        .with("menu-widths");
    let frame = ui.ctx().cumulative_frame_nr();
    let width = ui.ctx().data_mut(|d| {
        let widths = d.get_temp_mut_or_default::<Widths>(root);
        if widths.frame != frame {
            widths.last_frame = widths.this_frame;
            widths.this_frame = 0.0;
            widths.frame = frame;
        }
        widths.this_frame = widths.this_frame.max(natural);
        widths.last_frame.max(widths.this_frame)
    });
    let width = menu_width(width);
    ui.set_max_width(width);
    ui.set_min_width(width);
}

/// How wide `text` is in the menu's font.
fn text_width(ui: &Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
    })
}

/// The look of a menu's contents: no frames on rows, an accent highlight with white
/// text on hover, compact spacing.
pub fn apply_style(style: &mut Style) {
    egui::containers::menu::menu_style(style);
    style.spacing.button_padding = vec2(ROW_PADDING, 2.0);
    style.spacing.item_spacing = vec2(0.0, 0.0);
    style.spacing.menu_margin = egui::Margin::symmetric(5, 5);
    style.spacing.interact_size.y = ROW_HEIGHT;
    style.visuals.menu_corner_radius = egui::CornerRadius::same(PANEL_RADIUS);
    style.visuals.window_stroke = Stroke::new(1.0, egui::Color32::from_white_alpha(30));
    let highlight = egui::CornerRadius::same(HIGHLIGHT_RADIUS);
    for (widget, fill) in [
        (&mut style.visuals.widgets.hovered, theme::ACCENT_DARK),
        (&mut style.visuals.widgets.active, theme::ACCENT),
        (&mut style.visuals.widgets.open, theme::ACCENT_DARK),
    ] {
        widget.weak_bg_fill = fill;
        widget.bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.5, egui::Color32::WHITE);
        widget.corner_radius = highlight;
        widget.expansion = 0.0;
    }
    style.visuals.widgets.inactive.corner_radius = highlight;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, egui::Color32::from_gray(230));
    style.visuals.widgets.noninteractive.fg_stroke =
        Stroke::new(1.0, egui::Color32::from_gray(110));
    // Selected rows in drop-downs keep the plain look and show a checkmark instead.
    style.visuals.selection.bg_fill = egui::Color32::TRANSPARENT;
    style.visuals.selection.stroke = Stroke::new(1.0, egui::Color32::from_gray(230));
}

/// [`apply_style`] in the form pop-ups and drop-downs take.
pub fn style_modifier() -> StyleModifier {
    StyleModifier::from(apply_style as fn(&mut Style))
}

/// A menu opened from `button`, in the macOS style.
pub fn popup(button: &egui::Response) -> egui::Popup<'_> {
    egui::Popup::menu(button).style(style_modifier())
}

/// Adds one menu row. Clicking it closes the menu.
pub fn item(ui: &mut Ui, item: MenuItem<'_>) -> egui::Response {
    let shortcut = item.shortcut_text().unwrap_or_default();
    let natural = row_width(text_width(ui, item.label), text_width(ui, &shortcut));
    fit(ui, natural);
    // Checkmark, label, then a stretch that pushes the shortcut to the right edge.
    let button = egui::Button::new((
        check_atom(item.checked == Some(true)),
        item.label,
        egui::Atom::grow(),
        egui::RichText::new(shortcut).weak(),
    ))
    .truncate()
    .min_size(vec2(0.0, ROW_HEIGHT));
    ui.add_enabled(item.enabled, button)
}

/// A row that opens a submenu to its right, marked with a chevron.
pub fn submenu<R>(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> egui::Response {
    let natural = row_width(text_width(ui, label), CHEVRON_WIDTH);
    fit(ui, natural);
    ui.add_enabled_ui(enabled, |ui| {
        let button = egui::Button::new((
            check_atom(false),
            label,
            egui::Atom::grow(),
            egui::RichText::new("›").size(15.0),
        ))
        .min_size(vec2(0.0, ROW_HEIGHT));
        egui::containers::menu::SubMenuButton::from_button(button)
            .ui(ui, content)
            .0
    })
    .inner
}

/// A thin line between groups of rows.
pub fn separator(ui: &mut Ui) {
    fit(ui, 0.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 9.0), egui::Sense::hover());
    let y = rect.center().y;
    ui.painter().hline(
        (rect.left() + ROW_PADDING)..=(rect.right() - ROW_PADDING),
        y,
        Stroke::new(1.0, egui::Color32::from_white_alpha(28)),
    );
}

/// One choice in a drop-down: a checkmark beside the current one.
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, current: &mut T, option: T, label: &str) {
    if item(ui, MenuItem::new(label).checked(*current == option)).clicked() {
        *current = option;
    }
}

/// The checkmark column: a tick when `checked`, otherwise empty space of the same width.
fn check_atom(checked: bool) -> egui::Atom<'static> {
    AtomKind::closure(move |_ui, _args| {
        let size = Vec2::new(CHECK_COLUMN, CHECK_COLUMN);
        IntoSizedResult {
            intrinsic_size: size,
            sized: SizedAtomKind::Paint {
                paint: Arc::new(move |ui: &Ui, args: AtomPaintArgs| {
                    if checked {
                        let r = args.rect;
                        let points = vec![
                            r.left_top() + vec2(r.width() * 0.18, r.height() * 0.52),
                            r.left_top() + vec2(r.width() * 0.42, r.height() * 0.76),
                            r.left_top() + vec2(r.width() * 0.84, r.height() * 0.26),
                        ];
                        ui.painter().add(egui::Shape::line(
                            points,
                            Stroke::new(1.8, args.fallback_text_color),
                        ));
                    }
                }),
                size,
            },
        }
    })
    .into()
}

/// The ⌘ shortcuts the app's menus show and handle, in one place so the menus and the
/// keyboard handling can't disagree.
pub mod keys {
    use eframe::egui::{Key, KeyboardShortcut, Modifiers};

    const fn cmd(key: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(Modifiers::COMMAND, key)
    }

    const fn shift_cmd(key: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(
            Modifiers {
                shift: true,
                ..Modifiers::COMMAND
            },
            key,
        )
    }

    pub const NEW: KeyboardShortcut = cmd(Key::N);
    pub const OPEN: KeyboardShortcut = cmd(Key::O);
    pub const SAVE: KeyboardShortcut = cmd(Key::S);
    pub const SAVE_AS: KeyboardShortcut = shift_cmd(Key::S);
    pub const QUIT: KeyboardShortcut = cmd(Key::Q);
    pub const SCRIPT: KeyboardShortcut = cmd(Key::E);
    pub const SETTINGS: KeyboardShortcut = cmd(Key::Comma);
    pub const TOPICS: KeyboardShortcut = cmd(Key::T);
    pub const MINIMISE: KeyboardShortcut = cmd(Key::M);
    pub const PREVIEW: KeyboardShortcut = shift_cmd(Key::P);
    /// ⇧⌘F: show only the Script and a slim control strip.
    pub const PRESENT: KeyboardShortcut = shift_cmd(Key::F);
    /// ⌥⌘C: dock the Prompter under the camera, or put it back.
    pub const UNDER_CAMERA: KeyboardShortcut = KeyboardShortcut::new(
        Modifiers {
            alt: true,
            ..Modifiers::COMMAND
        },
        Key::C,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Key, Modifiers};

    #[test]
    fn shortcuts_use_the_mac_glyphs_in_the_mac_order() {
        assert_eq!(mac_shortcut(keys::NEW), "⌘N");
        assert_eq!(mac_shortcut(keys::SAVE_AS), "⇧⌘S");
        assert_eq!(mac_shortcut(keys::SETTINGS), "⌘,");
        let all = KeyboardShortcut::new(
            Modifiers {
                alt: true,
                ctrl: true,
                shift: true,
                command: true,
                mac_cmd: false,
            },
            Key::Space,
        );
        assert_eq!(mac_shortcut(all), "⌃⌥⇧⌘Space");
    }

    #[test]
    fn special_keys_get_their_symbols() {
        assert_eq!(key_glyph(Key::ArrowUp), "↑");
        assert_eq!(key_glyph(Key::ArrowLeft), "←");
        assert_eq!(key_glyph(Key::Enter), "↩");
        assert_eq!(key_glyph(Key::Minus), "−");
        assert_eq!(key_glyph(Key::A), "A");
    }

    #[test]
    fn items_carry_their_shortcut_and_check_state() {
        let item = MenuItem::new("Save As…").shortcut(keys::SAVE_AS);
        assert_eq!(item.shortcut_text().as_deref(), Some("⇧⌘S"));
        assert_eq!(item.checked, None);
        assert!(item.enabled);
        let toggle = MenuItem::new("Mirror").checked(true).enabled(false);
        assert_eq!(toggle.checked, Some(true));
        assert!(!toggle.enabled);
        assert_eq!(toggle.shortcut_text(), None);
    }

    #[test]
    fn rows_leave_room_for_the_checkmark_and_a_gap_before_the_shortcut() {
        let plain = row_width(100.0, 0.0);
        assert_eq!(plain, 2.0 * ROW_PADDING + CHECK_COLUMN + 6.0 + 100.0);
        let with_shortcut = row_width(100.0, 30.0);
        assert_eq!(with_shortcut, plain + 28.0 + 30.0);
    }

    #[test]
    fn menu_style_has_compact_rows_and_an_accent_highlight_with_white_text() {
        let mut style = Style::default();
        apply_style(&mut style);
        assert_eq!(style.spacing.interact_size.y, ROW_HEIGHT);
        assert_eq!(
            style.visuals.widgets.hovered.weak_bg_fill,
            theme::ACCENT_DARK
        );
        assert_eq!(
            style.visuals.widgets.hovered.fg_stroke.color,
            egui::Color32::WHITE
        );
        assert_eq!(style.visuals.widgets.hovered.bg_stroke, Stroke::NONE);
        assert_eq!(
            style.visuals.widgets.inactive.weak_bg_fill,
            egui::Color32::TRANSPARENT
        );
        assert_eq!(
            style.visuals.menu_corner_radius,
            egui::CornerRadius::same(PANEL_RADIUS)
        );
    }

    #[test]
    fn menus_are_as_wide_as_their_widest_row_within_limits() {
        assert_eq!(menu_width(120.0), MIN_MENU_WIDTH);
        assert_eq!(menu_width(240.0), 240.0);
        assert_eq!(menu_width(900.0), MAX_MENU_WIDTH);
    }

    /// Draws a small menu for a few frames and returns where "Open…" was drawn, the
    /// row's rect and the shortcut text's left edge.
    fn draw_menu() -> (f32, egui::Rect, f32) {
        let ctx = egui::Context::default();
        crate::ui::fonts::install(&ctx);
        let mut row = egui::Rect::NOTHING;
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::Area::new(egui::Id::unique("test-menu")).show(ui.ctx(), |ui| {
                    apply_style(ui.style_mut());
                    // Laid out the way egui lays out a menu pop-up.
                    ui.set_max_width(MAX_MENU_WIDTH * 3.0);
                    let layout = egui::Layout::top_down_justified(egui::Align::Min);
                    let mut ui = ui.new_child(egui::UiBuilder::new().layout(layout));
                    let ui = &mut ui;
                    item(ui, MenuItem::new("New").shortcut(keys::NEW));
                    row = item(ui, MenuItem::new("Open…").shortcut(keys::OPEN)).rect;
                    separator(ui);
                    item(ui, MenuItem::new("Quit Teleprompter").shortcut(keys::QUIT));
                });
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let text_x = |wanted: &str| {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == wanted => Some(text.pos.x),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{wanted} drawn"))
        };
        (text_x("Open…"), row, text_x("⌘O"))
    }

    #[test]
    fn labels_sit_on_the_left_after_the_check_column() {
        let (label_x, row, _) = draw_menu();
        let offset = label_x - row.left();
        assert!(
            (ROW_PADDING + CHECK_COLUMN - 1.0..=ROW_PADDING + CHECK_COLUMN + 8.0).contains(&offset),
            "label {offset} from the row's left"
        );
    }

    #[test]
    fn shortcuts_sit_on_the_right_and_the_menu_fits_its_rows() {
        let (_, row, shortcut_x) = draw_menu();
        assert!(
            shortcut_x > row.center().x,
            "shortcut at {shortcut_x} in {row:?}"
        );
        assert!(
            row.width() >= MIN_MENU_WIDTH - 1.0 && row.width() <= MAX_MENU_WIDTH,
            "{row:?}"
        );
    }
}
