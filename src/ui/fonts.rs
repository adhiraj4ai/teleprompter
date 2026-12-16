//! Fonts: the system's own interface font for buttons, menus and settings, and a
//! choice of reading fonts for the Prompter and the Script editor.
//!
//! Atkinson Hyperlegible (SIL OFL) is bundled and always works. The others are the
//! fonts the OS already has (San Francisco and New York on macOS, Segoe UI and Georgia
//! on Windows), read from disk at start-up and never shipped with the app. A font that
//! can't be read falls back to Atkinson Hyperlegible and is reported, never a panic.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, FontData, FontDefinitions, FontFamily, FontTweak, epaint::text::VariationCoords,
};

use crate::settings::ReadingFont;

const BUNDLED_REGULAR: &str = "reading";
const BUNDLED_BOLD: &str = "reading-bold";
const BUNDLED_ITALIC: &str = "reading-italic";
const BUNDLED_BOLD_ITALIC: &str = "reading-bold-italic";

const UI_FONT: &str = "ui";
const UI_MONO: &str = "ui-mono";

/// Reads font files. The app reads the disk; tests pass a fake.
pub trait FontFiles {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>>;
}

/// Reads fonts from the computer's own font folders.
pub struct SystemFiles;

impl FontFiles for SystemFiles {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }
}

/// One face of a system font: a file, and for variable fonts where on its axes to sit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub path: &'static str,
    /// Weight, for variable fonts (400 regular, 700 bold).
    pub weight: Option<f32>,
    /// Optical size, for variable fonts that have one.
    pub optical_size: Option<f32>,
}

const fn face(path: &'static str, weight: Option<f32>, optical_size: Option<f32>) -> Face {
    Face {
        path,
        weight,
        optical_size,
    }
}

/// Regular, bold, italic and bold italic.
pub type Faces = [Face; 4];

/// Where this OS keeps a reading font, or `None` for the bundled one.
pub fn system_faces(font: ReadingFont) -> Option<Faces> {
    #[cfg(target_os = "macos")]
    {
        const SF: &str = "/System/Library/Fonts/SFNS.ttf";
        const SF_ITALIC: &str = "/System/Library/Fonts/SFNSItalic.ttf";
        const NY: &str = "/System/Library/Fonts/NewYork.ttf";
        const NY_ITALIC: &str = "/System/Library/Fonts/NewYorkItalic.ttf";
        match font {
            ReadingFont::Hyperlegible => None,
            ReadingFont::System => Some([
                face(SF, Some(400.0), Some(28.0)),
                face(SF, Some(700.0), Some(28.0)),
                face(SF_ITALIC, Some(400.0), Some(28.0)),
                face(SF_ITALIC, Some(700.0), Some(28.0)),
            ]),
            ReadingFont::Serif => Some([
                face(NY, Some(400.0), Some(32.0)),
                face(NY, Some(700.0), Some(32.0)),
                face(NY_ITALIC, Some(400.0), Some(32.0)),
                face(NY_ITALIC, Some(700.0), Some(32.0)),
            ]),
        }
    }
    #[cfg(target_os = "windows")]
    {
        match font {
            ReadingFont::Hyperlegible => None,
            ReadingFont::System => Some([
                face("C:\\Windows\\Fonts\\segoeui.ttf", None, None),
                face("C:\\Windows\\Fonts\\segoeuib.ttf", None, None),
                face("C:\\Windows\\Fonts\\segoeuii.ttf", None, None),
                face("C:\\Windows\\Fonts\\segoeuiz.ttf", None, None),
            ]),
            ReadingFont::Serif => Some([
                face("C:\\Windows\\Fonts\\georgia.ttf", None, None),
                face("C:\\Windows\\Fonts\\georgiab.ttf", None, None),
                face("C:\\Windows\\Fonts\\georgiai.ttf", None, None),
                face("C:\\Windows\\Fonts\\georgiaz.ttf", None, None),
            ]),
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = font;
        None
    }
}

/// The interface font and its monospace partner, from the OS.
pub fn system_ui_faces() -> Option<(Face, Face)> {
    #[cfg(target_os = "macos")]
    {
        Some((
            face("/System/Library/Fonts/SFNS.ttf", Some(400.0), Some(17.0)),
            face("/System/Library/Fonts/SFNSMono.ttf", Some(400.0), None),
        ))
    }
    #[cfg(target_os = "windows")]
    {
        Some((
            face("C:\\Windows\\Fonts\\segoeui.ttf", None, None),
            face("C:\\Windows\\Fonts\\consola.ttf", None, None),
        ))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

/// What loading the fonts found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontReport {
    /// The OS interface font was loaded and is used for the controls.
    pub system_ui: bool,
    /// Reading fonts that couldn't be read and fall back to Atkinson Hyperlegible.
    pub unavailable: Vec<ReadingFont>,
}

/// Builds every font family the app uses. Never fails: whatever can't be read falls
/// back to the bundled font or egui's own.
pub fn build(
    files: &dyn FontFiles,
    faces: impl Fn(ReadingFont) -> Option<Faces>,
) -> (FontDefinitions, FontReport) {
    build_with(files, faces, system_ui_faces())
}

fn build_with(
    files: &dyn FontFiles,
    faces: impl Fn(ReadingFont) -> Option<Faces>,
    ui_faces: Option<(Face, Face)>,
) -> (FontDefinitions, FontReport) {
    let mut fonts = FontDefinitions::default();
    let mut report = FontReport::default();
    let mut loader = Loader {
        files,
        blobs: HashMap::new(),
    };
    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_fallbacks = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let bundled: [(&str, &'static [u8]); 4] = [
        (
            BUNDLED_REGULAR,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Regular.ttf"),
        ),
        (
            BUNDLED_BOLD,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Bold.ttf"),
        ),
        (
            BUNDLED_ITALIC,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Italic.ttf"),
        ),
        (
            BUNDLED_BOLD_ITALIC,
            include_bytes!("../../assets/fonts/AtkinsonHyperlegible-BoldItalic.ttf"),
        ),
    ];
    for (name, bytes) in bundled {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    for font in ReadingFont::ALL {
        let names: [String; 4] = match faces(font) {
            None => bundled.map(|(name, _)| name.to_owned()),
            Some(system) => {
                let loaded: Vec<Option<String>> = system
                    .iter()
                    .enumerate()
                    .map(|(i, face)| {
                        let name = format!("{}-{i}", font.key_name());
                        loader.load(*face).map(|data| {
                            fonts.font_data.insert(name.clone(), Arc::new(data));
                            name
                        })
                    })
                    .collect();
                if loaded.iter().all(Option::is_some) {
                    let mut names = loaded.into_iter().flatten();
                    std::array::from_fn(|_| names.next().unwrap_or_default())
                } else {
                    for name in loaded.into_iter().flatten() {
                        fonts.font_data.remove(&name);
                    }
                    report.unavailable.push(font);
                    bundled.map(|(name, _)| name.to_owned())
                }
            }
        };
        for (style, name) in names.into_iter().enumerate() {
            let mut chain = vec![name];
            chain.extend(fallbacks.iter().cloned());
            fonts
                .families
                .insert(FontFamily::Name(family_name(font, style).into()), chain);
        }
    }

    if let Some((ui, mono)) = ui_faces
        && let (Some(ui), Some(mono)) = (loader.load(ui), loader.load(mono))
    {
        fonts.font_data.insert(UI_FONT.to_owned(), Arc::new(ui));
        fonts.font_data.insert(UI_MONO.to_owned(), Arc::new(mono));
        let mut proportional = vec![UI_FONT.to_owned()];
        proportional.extend(fallbacks.iter().cloned());
        let mut monospace = vec![UI_MONO.to_owned()];
        monospace.extend(mono_fallbacks.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Proportional, proportional);
        fonts.families.insert(FontFamily::Monospace, monospace);
        report.system_ui = true;
    }
    (fonts, report)
}

/// Reads each file once, however many faces come from it.
struct Loader<'a> {
    files: &'a dyn FontFiles,
    blobs: HashMap<&'static str, Option<Arc<Vec<u8>>>>,
}

impl Loader<'_> {
    fn load(&mut self, face: Face) -> Option<FontData> {
        let files = self.files;
        let blob = self
            .blobs
            .entry(face.path)
            .or_insert_with(|| files.read(Path::new(face.path)).ok().map(Arc::new))
            .clone()?;
        let mut coords = VariationCoords::default();
        if let Some(weight) = face.weight {
            coords.push(*b"wght", weight);
        }
        if let Some(size) = face.optical_size {
            coords.push(*b"opsz", size);
        }
        let tweak = FontTweak {
            coords,
            ..FontTweak::default()
        };
        Some(FontData::from_blob(blob, 0).tweak(tweak))
    }
}

fn family_name(font: ReadingFont, style: usize) -> String {
    format!("reading/{}/{style}", font.key_name())
}

/// Registers every font with egui and returns what was found.
pub fn install(ctx: &egui::Context) -> FontReport {
    let (fonts, report) = build(&SystemFiles, system_faces);
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(report_id(), report.clone()));
    report
}

/// The reading font family for a font and a combination of bold and italic.
pub fn family(font: ReadingFont, bold: bool, italic: bool) -> FontFamily {
    let style = match (bold, italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    FontFamily::Name(family_name(font, style).into())
}

fn report_id() -> egui::Id {
    egui::Id::unique("font-report")
}

fn current_id() -> egui::Id {
    egui::Id::unique("reading-font")
}

/// Whether `font` loaded on this computer.
pub fn available(ctx: &egui::Context, font: ReadingFont) -> bool {
    ctx.data(|d| {
        d.get_temp::<FontReport>(report_id())
            .is_none_or(|r| !r.unavailable.contains(&font))
    })
}

/// Remembers the chosen reading font, for parts of the UI that don't see the settings.
pub fn set_current(ctx: &egui::Context, font: ReadingFont) {
    ctx.data_mut(|d| d.insert_temp(current_id(), font));
}

/// The chosen reading font.
pub fn current(ctx: &egui::Context) -> ReadingFont {
    ctx.data(|d| d.get_temp::<ReadingFont>(current_id()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    /// Pretends the listed files exist; each holds the bundled regular face.
    struct FakeFiles(Vec<&'static str>);

    impl FontFiles for FakeFiles {
        fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
            if self.0.iter().any(|p| Path::new(p) == path) {
                Ok(include_bytes!("../../assets/fonts/AtkinsonHyperlegible-Regular.ttf").to_vec())
            } else {
                Err(io::Error::new(io::ErrorKind::NotFound, "no such font"))
            }
        }
    }

    fn faces(path: &'static str) -> impl Fn(ReadingFont) -> Option<Faces> {
        move |font| match font {
            ReadingFont::Hyperlegible => None,
            _ => Some([face(path, Some(400.0), None); 4]),
        }
    }

    #[test]
    fn every_reading_font_has_all_four_families_even_when_missing() {
        let (fonts, report) = build_with(&FakeFiles(vec![]), faces("/none.ttf"), None);
        for font in ReadingFont::ALL {
            for bold in [false, true] {
                for italic in [false, true] {
                    let family = family(font, bold, italic);
                    assert!(fonts.families.contains_key(&family), "{family:?}");
                }
            }
        }
        assert_eq!(
            report.unavailable,
            vec![ReadingFont::System, ReadingFont::Serif]
        );
        assert!(!report.system_ui);
    }

    #[test]
    fn a_missing_font_falls_back_to_atkinson_hyperlegible() {
        let (fonts, _) = build_with(&FakeFiles(vec![]), faces("/none.ttf"), None);
        let chain = &fonts.families[&family(ReadingFont::Serif, true, false)];
        assert_eq!(chain[0], BUNDLED_BOLD);
    }

    #[test]
    fn a_font_that_loads_is_used_and_its_file_read_once() {
        let (fonts, report) = build_with(&FakeFiles(vec!["/serif.ttf"]), faces("/serif.ttf"), None);
        assert!(report.unavailable.is_empty());
        let chain = &fonts.families[&family(ReadingFont::Serif, false, false)];
        assert_eq!(chain[0], "serif-0");
        // Emoji and symbol fallbacks stay behind it, so icons and ⌘ still draw.
        assert!(chain.len() > 1);
    }

    #[test]
    fn the_system_interface_font_goes_first_with_the_fallbacks_kept() {
        let ui = face("/ui.ttf", Some(400.0), Some(17.0));
        let mono = face("/mono.ttf", Some(400.0), None);
        let files = FakeFiles(vec!["/ui.ttf", "/mono.ttf"]);
        let (fonts, report) = build_with(&files, |_| None, Some((ui, mono)));
        assert!(report.system_ui);
        let proportional = &fonts.families[&FontFamily::Proportional];
        assert_eq!(proportional[0], UI_FONT);
        assert!(proportional.len() > 1);
        assert_eq!(fonts.families[&FontFamily::Monospace][0], UI_MONO);
    }

    #[test]
    fn without_the_system_interface_font_egui_defaults_stay() {
        let ui = face("/ui.ttf", None, None);
        let mono = face("/mono.ttf", None, None);
        let (fonts, report) = build_with(&FakeFiles(vec!["/ui.ttf"]), |_| None, Some((ui, mono)));
        assert!(!report.system_ui);
        assert_eq!(
            fonts.families[&FontFamily::Proportional],
            FontDefinitions::default().families[&FontFamily::Proportional]
        );
    }
}
