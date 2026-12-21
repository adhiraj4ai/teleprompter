//! The on-disk shapes of the settings and state files, kept apart from the domain types
//! so those stay free of serde. Every field has a default, so older or hand-edited files
//! with missing keys still load.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::hotkeys::{Binding, Bindings, HotkeyAction};
use crate::reading::SpeedLevel;
use crate::settings::clicker::{Clicker, ClickerAction, ClickerKey, ClickerPreset};
use crate::settings::{
    AppState, Appearance, ClickAction, DoubleClickAction, FontSize, MouseActions, Placement, Point,
    ReadingFont, RecentScripts, Rgb, Settings, Size, WheelAction, WindowFrame, WindowLayout,
};

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsFile {
    prompter: PrompterSection,
    reading: ReadingSection,
    mouse: MouseSection,
    hotkeys: HotkeysSection,
    clicker: ClickerSection,
    editor: EditorSection,
    sharing: SharingSection,
    voice: VoiceSection,
}

/// `[voice]`: Voice follow. An empty `model` means none has been chosen.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct VoiceSection {
    model: String,
}

impl From<&Option<PathBuf>> for VoiceSection {
    fn from(model: &Option<PathBuf>) -> Self {
        Self {
            model: model
                .as_deref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }
}

impl VoiceSection {
    fn model(&self) -> Option<PathBuf> {
        let model = self.model.trim();
        (!model.is_empty()).then(|| PathBuf::from(model))
    }
}

/// `[sharing]`: screen sharing.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct SharingSection {
    /// Keep the windows out of screen shares. Older files, without it, get on.
    hide: bool,
}

impl Default for SharingSection {
    fn default() -> Self {
        Self { hide: true }
    }
}

/// `[editor]`: the Script editor.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct EditorSection {
    autosave: bool,
}

impl Default for EditorSection {
    fn default() -> Self {
        Self { autosave: true }
    }
}

/// `[clicker]`: the preset, and for Custom one key per action, such as
/// `next_paragraph = "PageDown"` or `resume = "shift+F5"`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ClickerSection {
    preset: String,
    custom: BTreeMap<String, String>,
}

impl From<&Clicker> for ClickerSection {
    fn from(clicker: &Clicker) -> Self {
        Self {
            preset: clicker.preset.key_name().to_owned(),
            custom: clicker
                .custom
                .iter()
                .map(|(key, action)| {
                    let shift = if key.shift { "shift+" } else { "" };
                    (action.key_name().to_owned(), format!("{shift}{}", key.key))
                })
                .collect(),
        }
    }
}

impl From<ClickerSection> for Clicker {
    fn from(section: ClickerSection) -> Self {
        let custom = section
            .custom
            .iter()
            .filter_map(|(action, key)| {
                let action = ClickerAction::from_key_name(action)?;
                let key = match key.strip_prefix("shift+") {
                    Some(key) => ClickerKey::shifted(key),
                    None => ClickerKey::new(key),
                };
                (!key.key.is_empty()).then_some((key, action))
            })
            .collect();
        Self {
            preset: ClickerPreset::from_key_name(&section.preset),
            custom,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct PrompterSection {
    font: String,
    font_size: f32,
    text_color: HexColor,
    background_color: HexColor,
    transparency: f32,
    always_on_top: bool,
    mirror: bool,
    placement: PlacementDto,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct ReadingSection {
    speed: u8,
    countdown: bool,
    pause_on_blur: bool,
    resume_on_focus: bool,
    /// The talk's target length in seconds; 0 means none.
    target_seconds: u32,
}

/// `action = "Ctrl+Alt+Space"`, with `""` for no hotkey. Actions left out keep their
/// default; unknown action names are ignored so newer files still load.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<String, String>",
    into = "BTreeMap<String, String>"
)]
struct HotkeysSection(Bindings);

impl TryFrom<BTreeMap<String, String>> for HotkeysSection {
    type Error = String;

    fn try_from(table: BTreeMap<String, String>) -> Result<Self, Self::Error> {
        let mut bindings = Bindings::default();
        for action in HotkeyAction::ALL {
            let Some(text) = table.get(action.key_name()) else {
                continue;
            };
            let binding = match text.trim() {
                "" => None,
                text => Some(text.parse::<Binding>().map_err(|e| e.to_string())?),
            };
            bindings.assign(action, binding);
        }
        Ok(Self(bindings))
    }
}

impl From<HotkeysSection> for BTreeMap<String, String> {
    fn from(HotkeysSection(bindings): HotkeysSection) -> Self {
        HotkeyAction::ALL
            .into_iter()
            .map(|action| {
                let text = bindings
                    .get(action)
                    .map_or_else(String::new, |b| b.to_string());
                (action.key_name().to_owned(), text)
            })
            .collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct MouseSection {
    wheel: WheelDto,
    click: ClickDto,
    double_click: DoubleClickDto,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WheelDto {
    #[default]
    PauseAndScroll,
    ScrollAndKeepPlaying,
    ChangeSpeed,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ClickDto {
    #[default]
    PlayPause,
    Nothing,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum DoubleClickDto {
    #[default]
    Nothing,
    NextSection,
}

impl From<MouseActions> for MouseSection {
    fn from(mouse: MouseActions) -> Self {
        Self {
            wheel: match mouse.wheel {
                WheelAction::PauseAndScroll => WheelDto::PauseAndScroll,
                WheelAction::ScrollAndKeepPlaying => WheelDto::ScrollAndKeepPlaying,
                WheelAction::ChangeSpeed => WheelDto::ChangeSpeed,
            },
            click: match mouse.click {
                ClickAction::PlayPause => ClickDto::PlayPause,
                ClickAction::Nothing => ClickDto::Nothing,
            },
            double_click: match mouse.double_click {
                DoubleClickAction::Nothing => DoubleClickDto::Nothing,
                DoubleClickAction::NextSection => DoubleClickDto::NextSection,
            },
        }
    }
}

impl From<MouseSection> for MouseActions {
    fn from(mouse: MouseSection) -> Self {
        Self {
            wheel: match mouse.wheel {
                WheelDto::PauseAndScroll => WheelAction::PauseAndScroll,
                WheelDto::ScrollAndKeepPlaying => WheelAction::ScrollAndKeepPlaying,
                WheelDto::ChangeSpeed => WheelAction::ChangeSpeed,
            },
            click: match mouse.click {
                ClickDto::PlayPause => ClickAction::PlayPause,
                ClickDto::Nothing => ClickAction::Nothing,
            },
            double_click: match mouse.double_click {
                DoubleClickDto::Nothing => DoubleClickAction::Nothing,
                DoubleClickDto::NextSection => DoubleClickAction::NextSection,
            },
        }
    }
}

impl Default for MouseSection {
    fn default() -> Self {
        MouseActions::default().into()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum PlacementDto {
    TopCenter,
    TopLeft,
    TopRight,
    Center,
    BottomCenter,
    UnderCamera,
    Custom { x: f32, y: f32 },
}

/// A colour written as `#rrggbb`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct HexColor(Rgb);

impl TryFrom<String> for HexColor {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let invalid = || format!("\"{text}\" is not a #rrggbb colour");
        let hex = text.strip_prefix('#').ok_or_else(invalid)?;
        if hex.len() != 6 || !hex.is_ascii() {
            return Err(invalid());
        }
        let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).map_err(|_| invalid());
        Ok(Self(Rgb(channel(0)?, channel(2)?, channel(4)?)))
    }
}

impl From<HexColor> for String {
    fn from(HexColor(Rgb(r, g, b)): HexColor) -> Self {
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

impl From<Placement> for PlacementDto {
    fn from(placement: Placement) -> Self {
        match placement {
            Placement::TopCenter => Self::TopCenter,
            Placement::TopLeft => Self::TopLeft,
            Placement::TopRight => Self::TopRight,
            Placement::Center => Self::Center,
            Placement::BottomCenter => Self::BottomCenter,
            Placement::UnderCamera => Self::UnderCamera,
            Placement::Custom(Point { x, y }) => Self::Custom { x, y },
        }
    }
}

impl From<PlacementDto> for Placement {
    fn from(placement: PlacementDto) -> Self {
        match placement {
            PlacementDto::TopCenter => Self::TopCenter,
            PlacementDto::TopLeft => Self::TopLeft,
            PlacementDto::TopRight => Self::TopRight,
            PlacementDto::Center => Self::Center,
            PlacementDto::BottomCenter => Self::BottomCenter,
            PlacementDto::UnderCamera => Self::UnderCamera,
            PlacementDto::Custom { x, y } if x.is_finite() && y.is_finite() => {
                Self::Custom(Point { x, y })
            }
            PlacementDto::Custom { .. } => Self::TopCenter,
        }
    }
}

impl From<&Settings> for SettingsFile {
    fn from(settings: &Settings) -> Self {
        let a = &settings.appearance;
        Self {
            prompter: PrompterSection {
                font: a.font.key_name().to_owned(),
                font_size: a.font_size.points(),
                text_color: HexColor(a.text_color),
                background_color: HexColor(a.background_color),
                transparency: a.transparency,
                always_on_top: a.always_on_top,
                mirror: a.mirror,
                placement: a.placement.into(),
            },
            reading: ReadingSection {
                speed: settings.speed.get(),
                countdown: settings.countdown,
                pause_on_blur: settings.pause_on_blur,
                resume_on_focus: settings.resume_on_focus,
                target_seconds: settings.target_seconds.unwrap_or(0),
            },
            mouse: settings.mouse.into(),
            hotkeys: HotkeysSection(settings.hotkeys.clone()),
            clicker: (&settings.clicker).into(),
            editor: EditorSection {
                autosave: settings.autosave,
            },
            sharing: SharingSection {
                hide: settings.hide_from_shares,
            },
            voice: (&settings.voice_model).into(),
        }
    }
}

impl From<SettingsFile> for Settings {
    fn from(file: SettingsFile) -> Self {
        let p = file.prompter;
        let mut appearance = Appearance {
            font: ReadingFont::from_key(&p.font),
            font_size: FontSize::new(p.font_size),
            text_color: p.text_color.0,
            background_color: p.background_color.0,
            always_on_top: p.always_on_top,
            mirror: p.mirror,
            placement: p.placement.into(),
            // Click-through is deliberately not stored.
            ..Appearance::default()
        };
        appearance.set_transparency(p.transparency);
        Self {
            appearance,
            speed: SpeedLevel::new(file.reading.speed),
            countdown: file.reading.countdown,
            pause_on_blur: file.reading.pause_on_blur,
            resume_on_focus: file.reading.resume_on_focus,
            target_seconds: (file.reading.target_seconds > 0)
                .then_some(file.reading.target_seconds),
            mouse: file.mouse.into(),
            hotkeys: file.hotkeys.0,
            clicker: file.clicker.into(),
            autosave: file.editor.autosave,
            hide_from_shares: file.sharing.hide,
            voice_model: file.voice.model(),
        }
    }
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self::from(&Settings::default())
    }
}

impl Default for PrompterSection {
    fn default() -> Self {
        SettingsFile::default().prompter
    }
}

impl Default for ReadingSection {
    fn default() -> Self {
        SettingsFile::default().reading
    }
}

impl Default for PlacementDto {
    fn default() -> Self {
        Placement::TopCenter.into()
    }
}

impl Default for HexColor {
    fn default() -> Self {
        Self(Rgb::WHITE)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StateFile {
    /// Newest first.
    recent: Vec<PathBuf>,
    positions: Vec<PositionEntry>,
    share_tip_seen: bool,
    topics_hidden: bool,
    script_popup: Option<FrameDto>,
    settings_popup: Option<FrameDto>,
}

/// A remembered window spot and size.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct FrameDto {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl From<WindowFrame> for FrameDto {
    fn from(frame: WindowFrame) -> Self {
        Self {
            x: frame.position.x,
            y: frame.position.y,
            width: frame.size.width,
            height: frame.size.height,
        }
    }
}

impl FrameDto {
    /// The frame, or `None` when it holds numbers no window could have.
    fn into_frame(self) -> Option<WindowFrame> {
        WindowFrame {
            position: Point {
                x: self.x,
                y: self.y,
            },
            size: Size {
                width: self.width,
                height: self.height,
            },
        }
        .sanitized()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct PositionEntry {
    script: PathBuf,
    section: usize,
}

impl From<&AppState> for StateFile {
    fn from(state: &AppState) -> Self {
        Self {
            recent: state.recent.paths().to_vec(),
            positions: state
                .positions()
                .iter()
                .map(|(script, &section)| PositionEntry {
                    script: script.clone(),
                    section,
                })
                .collect(),
            share_tip_seen: state.share_tip_seen,
            topics_hidden: state.layout.topics_hidden,
            script_popup: state.layout.script_popup.map(FrameDto::from),
            settings_popup: state.layout.settings_popup.map(FrameDto::from),
        }
    }
}

impl From<StateFile> for AppState {
    fn from(file: StateFile) -> Self {
        let positions = file
            .positions
            .into_iter()
            .map(|entry| (entry.script, entry.section))
            .collect();
        let mut state = AppState::new(RecentScripts::from_paths(file.recent), positions);
        state.share_tip_seen = file.share_tip_seen;
        state.layout = WindowLayout {
            topics_hidden: file.topics_hidden,
            script_popup: file.script_popup.and_then(FrameDto::into_frame),
            settings_popup: file.settings_popup.and_then(FrameDto::into_frame),
        };
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_round_trip_as_hex() {
        let colour = HexColor::try_from("#0a80FF".to_owned()).unwrap();
        assert_eq!(colour.0, Rgb(10, 128, 255));
        assert_eq!(String::from(colour), "#0a80ff");
    }

    #[test]
    fn malformed_colours_are_rejected() {
        for text in ["0a80ff", "#0a80f", "#0a80fg", "#ééé"] {
            assert!(HexColor::try_from(text.to_owned()).is_err(), "{text}");
        }
    }

    #[test]
    fn out_of_range_numbers_are_clamped_on_load() {
        let file: SettingsFile = toml::from_str(
            "[prompter]\nfont_size = 900\ntransparency = 7\n[reading]\nspeed = 99\n",
        )
        .unwrap();
        let settings = Settings::from(file);
        assert_eq!(settings.appearance.font_size.points(), FontSize::MAX);
        assert_eq!(settings.appearance.transparency, 1.0);
        assert_eq!(settings.speed.get(), SpeedLevel::MAX);
    }

    #[test]
    fn mouse_choices_are_written_in_words() {
        let mut settings = Settings::default();
        settings.mouse.wheel = WheelAction::ChangeSpeed;
        settings.mouse.double_click = DoubleClickAction::NextSection;

        let text = toml::to_string(&SettingsFile::from(&settings)).unwrap();

        assert!(text.contains("wheel = \"change-speed\""), "{text}");
        assert!(text.contains("double_click = \"next-section\""), "{text}");
        let back: SettingsFile = toml::from_str(&text).unwrap();
        assert_eq!(Settings::from(back).mouse, settings.mouse);
    }

    #[test]
    fn hotkeys_round_trip_including_unbound_ones() {
        let mut settings = Settings::default();
        let pedal: Binding = "PageDown".parse().unwrap();
        settings
            .hotkeys
            .set(HotkeyAction::NextSection, Some(pedal))
            .unwrap();
        settings
            .hotkeys
            .set(HotkeyAction::TogglePrompter, None)
            .unwrap();

        let text = toml::to_string(&SettingsFile::from(&settings)).unwrap();

        assert!(text.contains("next_section = \"PageDown\""), "{text}");
        assert!(text.contains("toggle_prompter = \"\""), "{text}");
        let back: SettingsFile = toml::from_str(&text).unwrap();
        assert_eq!(Settings::from(back).hotkeys, settings.hotkeys);
    }

    #[test]
    fn hotkeys_left_out_keep_their_defaults_and_unknown_ones_are_ignored() {
        let file: SettingsFile = toml::from_str(
            "[hotkeys]
faster = \"Ctrl+Shift+Up\"
teleport = \"F9\"
",
        )
        .unwrap();
        let hotkeys = Settings::from(file).hotkeys;
        assert_eq!(
            hotkeys.get(HotkeyAction::Faster).map(|b| b.to_string()),
            Some("Ctrl+Shift+Up".to_owned())
        );
        assert_eq!(
            hotkeys.get(HotkeyAction::Slower),
            Bindings::default().get(HotkeyAction::Slower)
        );
    }

    #[test]
    fn an_unreadable_hotkey_makes_the_file_unreadable() {
        let result = toml::from_str::<SettingsFile>(
            "[hotkeys]
faster = \"Ctrl+Banana\"
",
        );
        assert!(result.is_err());
    }

    #[test]
    fn missing_keys_take_their_defaults() {
        let file: SettingsFile = toml::from_str("[prompter]\nmirror = true\n").unwrap();
        let settings = Settings::from(file);
        let expected = Settings {
            appearance: Appearance {
                mirror: true,
                ..Appearance::default()
            },
            ..Settings::default()
        };
        assert_eq!(settings, expected);
    }

    #[test]
    fn the_window_layout_round_trips_and_old_files_get_the_default() {
        let mut state = AppState::default();
        state.layout = WindowLayout {
            topics_hidden: true,
            script_popup: Some(WindowFrame {
                position: Point { x: 30.0, y: 50.0 },
                size: Size {
                    width: 600.0,
                    height: 480.0,
                },
            }),
            settings_popup: None,
        };
        let text = serde_json::to_string(&StateFile::from(&state)).unwrap();
        let back = AppState::from(serde_json::from_str::<StateFile>(&text).unwrap());
        assert_eq!(back.layout, state.layout);

        let old = AppState::from(
            serde_json::from_str::<StateFile>(r#"{"recent":[],"share_tip_seen":true}"#).unwrap(),
        );
        assert_eq!(old.layout, WindowLayout::default());
    }

    #[test]
    fn an_older_settings_file_without_the_focus_hotkey_gets_its_default() {
        let file: SettingsFile = toml::from_str(
            "[hotkeys]
play_pause = \"Ctrl+Alt+Space\"
",
        )
        .expect("an older file still parses");
        let hotkeys = Settings::from(file).hotkeys;
        assert_eq!(
            hotkeys.get(HotkeyAction::Focus),
            Some(HotkeyAction::Focus.default_binding())
        );
    }

    #[test]
    fn an_older_settings_file_pauses_on_outside_clicks_by_default() {
        let file: SettingsFile = toml::from_str(
            "[reading]
speed = 4
countdown = false
",
        )
        .expect("an older file still parses");
        let settings = Settings::from(file);
        assert!(settings.pause_on_blur);
        assert!(settings.resume_on_focus);
        assert!(!settings.countdown);
    }

    #[test]
    fn turning_off_pause_on_outside_clicks_is_remembered() {
        let settings = Settings {
            pause_on_blur: false,
            ..Settings::default()
        };
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        let back: SettingsFile = toml::from_str(&text).expect("parses");
        assert!(!Settings::from(back).pause_on_blur);
    }

    #[test]
    fn the_reading_font_is_remembered() {
        let mut settings = Settings::default();
        settings.appearance.font = ReadingFont::Serif;
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        assert!(text.contains("font = \"serif\""), "{text}");
        let back: SettingsFile = toml::from_str(&text).expect("parses");
        assert_eq!(Settings::from(back).appearance.font, ReadingFont::Serif);
    }

    #[test]
    fn older_or_unknown_font_settings_get_atkinson_hyperlegible() {
        let old: SettingsFile = toml::from_str("[prompter]\nfont_size = 50.0\n").expect("parses");
        assert_eq!(
            Settings::from(old).appearance.font,
            ReadingFont::Hyperlegible
        );
        let odd: SettingsFile = toml::from_str("[prompter]\nfont = \"comic\"\n").expect("parses");
        assert_eq!(
            Settings::from(odd).appearance.font,
            ReadingFont::Hyperlegible
        );
    }

    #[test]
    fn under_the_camera_is_remembered() {
        let mut settings = Settings::default();
        settings.appearance.placement = Placement::UnderCamera;
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        let back: SettingsFile = toml::from_str(&text).expect("parses");
        assert_eq!(
            Settings::from(back).appearance.placement,
            Placement::UnderCamera
        );
    }

    #[test]
    fn custom_clicker_keys_are_remembered() {
        let mut settings = Settings::default();
        settings.clicker.preset = ClickerPreset::Custom;
        settings.clicker.custom = vec![
            (ClickerKey::new("PageDown"), ClickerAction::NextParagraph),
            (ClickerKey::shifted("F5"), ClickerAction::Resume),
        ];
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        assert!(text.contains("resume = \"shift+F5\""), "{text}");
        let back = Settings::from(toml::from_str::<SettingsFile>(&text).expect("parses"));
        assert_eq!(back.clicker.preset, ClickerPreset::Custom);
        let mut custom = back.clicker.custom;
        custom.sort_by_key(|(_, a)| a.key_name());
        assert_eq!(
            custom,
            vec![
                (ClickerKey::new("PageDown"), ClickerAction::NextParagraph),
                (ClickerKey::shifted("F5"), ClickerAction::Resume),
            ]
        );
    }

    #[test]
    fn older_settings_files_get_the_standard_clicker_keys() {
        let file: SettingsFile = toml::from_str("[reading]\nspeed = 3\n").expect("parses");
        assert_eq!(Settings::from(file).clicker, Clicker::default());
        let odd: SettingsFile =
            toml::from_str("[clicker]\npreset = \"custom\"\n[clicker.custom]\nwarp = \"F9\"\n")
                .expect("parses");
        let clicker = Settings::from(odd).clicker;
        assert_eq!(clicker.preset, ClickerPreset::Custom);
        assert!(clicker.custom.is_empty());
    }

    #[test]
    fn the_target_length_is_remembered_and_off_by_default() {
        let old: SettingsFile = toml::from_str("[reading]\nspeed = 3\n").expect("parses");
        assert_eq!(Settings::from(old).target_seconds, None);
        let settings = Settings {
            target_seconds: Some(720),
            ..Settings::default()
        };
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        let back: SettingsFile = toml::from_str(&text).expect("parses");
        assert_eq!(Settings::from(back).target_seconds, Some(720));
    }

    #[test]
    fn hiding_from_shares_is_on_by_default_and_turning_it_off_is_remembered() {
        let old: SettingsFile = toml::from_str("[editor]\nautosave = true\n").unwrap();
        assert!(Settings::from(old).hide_from_shares);
        let settings = Settings {
            hide_from_shares: false,
            ..Settings::default()
        };
        let text = toml::to_string(&SettingsFile::from(&settings)).unwrap();
        assert!(text.contains("[sharing]"));
        let back: SettingsFile = toml::from_str(&text).unwrap();
        assert!(!Settings::from(back).hide_from_shares);
    }

    #[test]
    fn the_voice_model_is_remembered_and_unset_by_default() {
        let old: SettingsFile = toml::from_str("[reading]\nspeed = 3\n").expect("parses");
        assert_eq!(Settings::from(old).voice_model, None);
        let blank: SettingsFile = toml::from_str("[voice]\nmodel = \"  \"\n").expect("parses");
        assert_eq!(Settings::from(blank).voice_model, None);
        let settings = Settings {
            voice_model: Some(PathBuf::from("/models/ggml-base.en.bin")),
            ..Settings::default()
        };
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        assert!(text.contains("[voice]"));
        let back: SettingsFile = toml::from_str(&text).expect("parses");
        assert_eq!(Settings::from(back).voice_model, settings.voice_model);
    }

    #[test]
    fn autosave_is_on_by_default_and_turning_it_off_is_remembered() {
        let old: SettingsFile = toml::from_str("[reading]\nspeed = 3\n").expect("parses");
        assert!(Settings::from(old).autosave);
        let settings = Settings {
            autosave: false,
            ..Settings::default()
        };
        let text = toml::to_string(&SettingsFile::from(&settings)).expect("serialises");
        let back: SettingsFile = toml::from_str(&text).expect("parses");
        assert!(!Settings::from(back).autosave);
    }
}
