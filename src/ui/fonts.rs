//! Bundled reading fonts (Atkinson Hyperlegible, SIL OFL) with real bold and italic faces.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

const REGULAR: &str = "reading";
const BOLD: &str = "reading-bold";
const ITALIC: &str = "reading-italic";
const BOLD_ITALIC: &str = "reading-bold-italic";

/// Registers the reading font families, each falling back to egui's defaults for missing glyphs.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let faces: [(&str, &'static [u8]); 4] = [
        (
            REGULAR,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Regular.ttf"),
        ),
        (
            BOLD,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Bold.ttf"),
        ),
        (
            ITALIC,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Italic.ttf"),
        ),
        (
            BOLD_ITALIC,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-BoldItalic.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![name.to_owned()];
        chain.extend(fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), chain);
    }
    ctx.set_fonts(fonts);
}

/// The reading font family for a combination of bold and italic.
pub fn family(bold: bool, italic: bool) -> FontFamily {
    let name = match (bold, italic) {
        (false, false) => REGULAR,
        (true, false) => BOLD,
        (false, true) => ITALIC,
        (true, true) => BOLD_ITALIC,
    };
    FontFamily::Name(name.into())
}
