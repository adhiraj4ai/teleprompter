//! The app's icon: the Dock and window icon, and the small logo in the Prompter's corner.

use eframe::egui;

/// The Orange tile icon, rendered from `assets/icon/teleprompter.svg`.
pub const ICON_PNG: &[u8] = include_bytes!("../../assets/icon/icon-512.png");

/// The same icon cropped to its tile, without the icon grid's margin, for the corner logo.
pub const LOGO_PNG: &[u8] = include_bytes!("../../assets/icon/logo-128.png");

/// The URI the logo's texture is cached under, so it's decoded once.
const ICON_URI: &str = "bytes://teleprompter-logo.png";

/// Size of the corner logo, in points.
pub const LOGO_SIZE: f32 = 22.0;
/// Gap between the logo and the window's edges, in points.
pub const LOGO_MARGIN: f32 = 10.0;
/// The logo is a little see-through so it never draws the eye from the Script.
const LOGO_OPACITY: f32 = 0.85;

/// The icon for the Dock and window, or `None` (egui's default) if it can't be decoded.
pub fn icon_data() -> Option<egui::IconData> {
    let image = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Some(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

/// The icon to give a window: none inside Teleprompter.app, where macOS shows the
/// bundle's icon best (setting one at run time puts it on a white plate), else the
/// embedded one, so egui's default never shows.
pub fn window_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let icon = if running_from_bundle() {
        egui::IconData::default()
    } else {
        icon_data()?
    };
    Some(std::sync::Arc::new(icon))
}

/// Whether the app runs from inside a `.app` bundle (`…/Contents/MacOS/teleprompter`).
pub fn running_from_bundle() -> bool {
    std::env::current_exe()
        .ok()
        .is_some_and(|exe| is_bundle_executable(&exe))
}

fn is_bundle_executable(exe: &std::path::Path) -> bool {
    let mut parts = exe.components().rev().skip(1).map(|c| c.as_os_str());
    parts.next() == Some("MacOS".as_ref()) && parts.next() == Some("Contents".as_ref())
}

/// Where the logo goes in a window of `window`: the top-left corner, centred in the
/// title strip of `title_height`, just before the menu and Topics buttons. It stays
/// there when the strip fades, inside the Prompter's text margin. `None` when the
/// window is too small to spare the room.
pub fn logo_rect(window: egui::Rect, title_height: f32, offset: f32) -> Option<egui::Rect> {
    let needed = LOGO_SIZE + 2.0 * LOGO_MARGIN;
    if window.width() < needed * 6.0 || window.height() < title_height + needed * 2.0 {
        return None;
    }
    let min = egui::pos2(
        window.left() + LOGO_MARGIN.max(offset),
        window.top() + (title_height - LOGO_SIZE) / 2.0,
    );
    Some(egui::Rect::from_min_size(
        min,
        egui::vec2(LOGO_SIZE, LOGO_SIZE),
    ))
}

/// Draws the logo in the window's top-left corner, whether or not the controls are
/// showing.
pub fn show_logo(ctx: &egui::Context, window: egui::Rect, title_height: f32, offset: f32) {
    let Some(rect) = logo_rect(window, title_height, offset) else {
        return;
    };
    egui::Area::new(egui::Id::unique("brand-logo"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .interactable(true)
        .show(ctx, |ui| {
            ui.add(
                egui::Image::from_bytes(ICON_URI, LOGO_PNG)
                    .fit_to_exact_size(rect.size())
                    .tint(egui::Color32::WHITE.gamma_multiply(LOGO_OPACITY))
                    .sense(egui::Sense::hover()),
            )
            .on_hover_text("Teleprompter");
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_decodes_to_a_square_rgba_image() {
        let icon = icon_data().expect("the embedded icon decodes");
        assert_eq!(icon.width, icon.height);
        assert!(icon.width >= 256);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
    }

    #[test]
    fn the_logo_sits_in_the_top_left_centred_in_the_title_strip() {
        let window = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(980.0, 340.0));
        // After the window buttons while they show.
        let shown = logo_rect(window, 40.0, 70.0).expect("room for it");
        assert_eq!(shown.left(), 70.0);
        // In the corner once they've faded.
        let rect = logo_rect(window, 40.0, 0.0).expect("room for it");
        assert_eq!(rect.left(), LOGO_MARGIN);
        assert_eq!(rect.center().y, 20.0);
        assert_eq!(rect.width(), LOGO_SIZE);
        // Inside the Prompter's text margin, so it never covers the Script.
        assert!(rect.right() <= super::super::prompter::MARGIN);
    }

    fn alpha_at(png: &[u8], x: u32, y: u32) -> u8 {
        let image = image::load_from_memory(png).unwrap();
        assert!(image.color().has_alpha(), "the icon keeps its transparency");
        image.into_rgba8().get_pixel(x, y)[3]
    }

    #[test]
    fn the_icons_are_transparent_outside_the_tile() {
        for png in [ICON_PNG, LOGO_PNG] {
            let size = image::load_from_memory(png).unwrap().width();
            assert_eq!(alpha_at(png, 0, 0), 0, "corner is see-through");
            assert_eq!(alpha_at(png, size - 1, size - 1), 0);
            assert_eq!(alpha_at(png, size / 2, size / 2), 255, "centre is solid");
        }
    }

    #[test]
    fn a_bundle_executable_is_recognised() {
        use std::path::Path;
        assert!(is_bundle_executable(Path::new(
            "/Applications/Teleprompter.app/Contents/MacOS/teleprompter"
        )));
        assert!(!is_bundle_executable(Path::new(
            "/repo/target/release/teleprompter"
        )));
    }

    #[test]
    fn a_tiny_window_has_no_logo() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 90.0));
        assert_eq!(logo_rect(window, 40.0, 0.0), None);
    }
}
