//! Presentation clickers: the handheld remotes that send Page Up/Down, B, F5 and the
//! like. They work while Teleprompter has focus, alongside its playback keys.

/// What a clicker button can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClickerAction {
    NextParagraph,
    PreviousParagraph,
    PlayPause,
    Pause,
    Resume,
    PlayFromTop,
}

impl ClickerAction {
    pub const ALL: [Self; 6] = [
        Self::NextParagraph,
        Self::PreviousParagraph,
        Self::PlayPause,
        Self::Pause,
        Self::Resume,
        Self::PlayFromTop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::NextParagraph => "Next paragraph",
            Self::PreviousParagraph => "Previous paragraph",
            Self::PlayPause => "Play / pause",
            Self::Pause => "Pause",
            Self::Resume => "Resume",
            Self::PlayFromTop => "Play from the top",
        }
    }

    /// The name used in the settings file.
    pub fn key_name(self) -> &'static str {
        match self {
            Self::NextParagraph => "next_paragraph",
            Self::PreviousParagraph => "previous_paragraph",
            Self::PlayPause => "play_pause",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::PlayFromTop => "play_from_top",
        }
    }

    pub fn from_key_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key_name() == name)
    }
}

/// A key a clicker sends, by its egui name ("PageDown", "F5", "B", "Period"), with or
/// without Shift.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClickerKey {
    pub shift: bool,
    pub key: String,
}

impl ClickerKey {
    pub fn new(key: &str) -> Self {
        Self {
            shift: false,
            key: key.to_owned(),
        }
    }

    pub fn shifted(key: &str) -> Self {
        Self {
            shift: true,
            key: key.to_owned(),
        }
    }

    /// How it's written in the app, e.g. "⇧F5" or "Page Down".
    pub fn label(&self) -> String {
        let key = match self.key.as_str() {
            "PageDown" => "Page Down",
            "PageUp" => "Page Up",
            "Period" => ".",
            "Escape" => "Esc",
            "ArrowLeft" => "←",
            "ArrowRight" => "→",
            "ArrowUp" => "↑",
            "ArrowDown" => "↓",
            other => other,
        };
        if self.shift {
            format!("⇧{key}")
        } else {
            key.to_owned()
        }
    }
}

/// Which set of clicker keys is in use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ClickerPreset {
    Off,
    /// What most clickers send, as PowerPoint and Keynote read them.
    #[default]
    Standard,
    /// Keys the presenter picked, one per action.
    Custom,
}

impl ClickerPreset {
    pub const ALL: [Self; 3] = [Self::Off, Self::Standard, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Standard => "Standard",
            Self::Custom => "Custom",
        }
    }

    pub fn key_name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Standard => "standard",
            Self::Custom => "custom",
        }
    }

    /// The preset a settings-file name stands for; unknown names get the default.
    pub fn from_key_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.key_name() == name)
            .unwrap_or_default()
    }
}

/// The keys most clickers send.
pub fn standard() -> Vec<(ClickerKey, ClickerAction)> {
    use ClickerAction as A;
    vec![
        (ClickerKey::new("PageDown"), A::NextParagraph),
        (ClickerKey::new("PageUp"), A::PreviousParagraph),
        (ClickerKey::new("B"), A::PlayPause),
        (ClickerKey::new("Period"), A::PlayPause),
        (ClickerKey::shifted("F5"), A::Resume),
        (ClickerKey::new("F5"), A::PlayFromTop),
        (ClickerKey::new("Escape"), A::Pause),
    ]
}

/// Why a custom clicker key was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClickerError {
    #[error("{} already does \"{}\" in Teleprompter, so it can't also be a clicker key.", .key.label(), .what)]
    Reserved { key: ClickerKey, what: String },
    #[error("{} is already the clicker key for \"{}\".", .key.label(), .action.label())]
    TakenBy {
        key: ClickerKey,
        action: ClickerAction,
    },
}

/// The clicker settings: a preset, plus the keys picked for Custom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clicker {
    pub preset: ClickerPreset,
    /// One key per action, used when the preset is Custom.
    pub custom: Vec<(ClickerKey, ClickerAction)>,
}

impl Clicker {
    /// The keys in force, shifted ones first so ⇧F5 isn't read as F5.
    pub fn bindings(&self) -> Vec<(ClickerKey, ClickerAction)> {
        let mut bindings = match self.preset {
            ClickerPreset::Off => Vec::new(),
            ClickerPreset::Standard => standard(),
            ClickerPreset::Custom => self.custom.clone(),
        };
        bindings.sort_by_key(|(key, _)| !key.shift);
        bindings
    }

    /// What `key` does, if anything.
    pub fn action_for(&self, key: &ClickerKey) -> Option<ClickerAction> {
        self.bindings()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, action)| action)
    }

    /// The keys that do `action` right now.
    pub fn keys_for(&self, action: ClickerAction) -> Vec<ClickerKey> {
        self.bindings()
            .into_iter()
            .filter(|(_, a)| *a == action)
            .map(|(key, _)| key)
            .collect()
    }

    /// Makes `key` the custom key for `action`, unless the app already uses it
    /// (`reserved` lists those keys and what they do) or another action has it.
    pub fn set_custom(
        &mut self,
        action: ClickerAction,
        key: ClickerKey,
        reserved: &[(ClickerKey, String)],
    ) -> Result<(), ClickerError> {
        if let Some((_, what)) = reserved.iter().find(|(k, _)| *k == key) {
            return Err(ClickerError::Reserved {
                key,
                what: what.clone(),
            });
        }
        if let Some((_, other)) = self.custom.iter().find(|(k, a)| *k == key && *a != action) {
            return Err(ClickerError::TakenBy {
                key,
                action: *other,
            });
        }
        self.custom.retain(|(_, a)| *a != action);
        self.custom.push((key, action));
        Ok(())
    }

    /// Takes away the custom key for `action`.
    pub fn clear_custom(&mut self, action: ClickerAction) {
        self.custom.retain(|(_, a)| *a != action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reserved() -> Vec<(ClickerKey, String)> {
        vec![
            (ClickerKey::new("Space"), "Play / Pause".to_owned()),
            (
                ClickerKey::new("ArrowRight"),
                "Forward a Paragraph".to_owned(),
            ),
        ]
    }

    #[test]
    fn the_standard_preset_maps_what_clickers_send() {
        let clicker = Clicker::default();
        let does = |key: ClickerKey| clicker.action_for(&key);
        assert_eq!(
            does(ClickerKey::new("PageDown")),
            Some(ClickerAction::NextParagraph)
        );
        assert_eq!(
            does(ClickerKey::new("PageUp")),
            Some(ClickerAction::PreviousParagraph)
        );
        assert_eq!(does(ClickerKey::new("B")), Some(ClickerAction::PlayPause));
        assert_eq!(
            does(ClickerKey::new("Period")),
            Some(ClickerAction::PlayPause)
        );
        assert_eq!(
            does(ClickerKey::new("F5")),
            Some(ClickerAction::PlayFromTop)
        );
        assert_eq!(does(ClickerKey::shifted("F5")), Some(ClickerAction::Resume));
        assert_eq!(does(ClickerKey::new("Escape")), Some(ClickerAction::Pause));
        assert_eq!(does(ClickerKey::new("A")), None);
    }

    #[test]
    fn shifted_keys_come_first_so_they_win() {
        let bindings = Clicker::default().bindings();
        let first_plain = bindings.iter().position(|(k, _)| !k.shift).unwrap();
        assert!(bindings[..first_plain].iter().all(|(k, _)| k.shift));
        assert!(bindings[first_plain..].iter().all(|(k, _)| !k.shift));
    }

    #[test]
    fn off_maps_nothing() {
        let clicker = Clicker {
            preset: ClickerPreset::Off,
            ..Clicker::default()
        };
        assert!(clicker.bindings().is_empty());
    }

    #[test]
    fn a_custom_key_replaces_the_old_one_for_that_action() {
        let mut clicker = Clicker {
            preset: ClickerPreset::Custom,
            custom: Vec::new(),
        };
        let next = ClickerAction::NextParagraph;
        clicker
            .set_custom(next, ClickerKey::new("N"), &reserved())
            .unwrap();
        clicker
            .set_custom(next, ClickerKey::new("Tab"), &reserved())
            .unwrap();
        assert_eq!(clicker.keys_for(next), vec![ClickerKey::new("Tab")]);
        assert_eq!(clicker.action_for(&ClickerKey::new("N")), None);
    }

    #[test]
    fn a_key_the_app_already_uses_is_refused() {
        let mut clicker = Clicker::default();
        let err = clicker
            .set_custom(ClickerAction::Pause, ClickerKey::new("Space"), &reserved())
            .unwrap_err();
        assert!(matches!(err, ClickerError::Reserved { .. }));
        assert!(err.to_string().contains("Play / Pause"), "{err}");
    }

    #[test]
    fn a_key_another_action_has_is_refused() {
        let mut clicker = Clicker::default();
        clicker
            .set_custom(ClickerAction::Pause, ClickerKey::new("P"), &reserved())
            .unwrap();
        let err = clicker
            .set_custom(ClickerAction::Resume, ClickerKey::new("P"), &reserved())
            .unwrap_err();
        assert_eq!(
            err,
            ClickerError::TakenBy {
                key: ClickerKey::new("P"),
                action: ClickerAction::Pause
            }
        );
    }

    #[test]
    fn keys_read_the_way_the_app_writes_them() {
        assert_eq!(ClickerKey::shifted("F5").label(), "⇧F5");
        assert_eq!(ClickerKey::new("PageDown").label(), "Page Down");
        assert_eq!(ClickerKey::new("Period").label(), ".");
    }

    #[test]
    fn names_round_trip() {
        for action in ClickerAction::ALL {
            assert_eq!(
                ClickerAction::from_key_name(action.key_name()),
                Some(action)
            );
        }
        for preset in ClickerPreset::ALL {
            assert_eq!(ClickerPreset::from_key_name(preset.key_name()), preset);
        }
        assert_eq!(ClickerPreset::from_key_name("odd"), ClickerPreset::Standard);
    }
}
