//! Which hotkey triggers which action, with the checks a new binding must pass.

use super::{Binding, Key, Modifiers};

/// Something a global hotkey can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HotkeyAction {
    PlayPause,
    Faster,
    Slower,
    PreviousParagraph,
    NextParagraph,
    PreviousSection,
    NextSection,
    ToggleClickThrough,
    TogglePrompter,
    /// Brings the Prompter to the front with the keyboard, from any app.
    Focus,
}

impl HotkeyAction {
    pub const ALL: [Self; 10] = [
        Self::PlayPause,
        Self::Faster,
        Self::Slower,
        Self::PreviousParagraph,
        Self::NextParagraph,
        Self::PreviousSection,
        Self::NextSection,
        Self::ToggleClickThrough,
        Self::TogglePrompter,
        Self::Focus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PlayPause => "Play / pause",
            Self::Faster => "Faster",
            Self::Slower => "Slower",
            Self::PreviousParagraph => "Back a paragraph",
            Self::NextParagraph => "Forward a paragraph",
            Self::PreviousSection => "Previous Section",
            Self::NextSection => "Next Section",
            Self::ToggleClickThrough => "Click-through on/off",
            Self::TogglePrompter => "Show/hide Prompter",
            Self::Focus => "Focus Teleprompter",
        }
    }

    /// The name used in the settings file.
    pub fn key_name(self) -> &'static str {
        match self {
            Self::PlayPause => "play_pause",
            Self::Faster => "faster",
            Self::Slower => "slower",
            Self::PreviousParagraph => "previous_paragraph",
            Self::NextParagraph => "next_paragraph",
            Self::PreviousSection => "previous_section",
            Self::NextSection => "next_section",
            Self::ToggleClickThrough => "toggle_click_through",
            Self::TogglePrompter => "toggle_prompter",
            Self::Focus => "focus",
        }
    }

    fn default_key(self) -> Key {
        match self {
            Self::PlayPause => Key::Space,
            Self::Faster => Key::Up,
            Self::Slower => Key::Down,
            Self::PreviousParagraph => Key::Left,
            Self::NextParagraph => Key::Right,
            Self::PreviousSection => Key::PageUp,
            Self::NextSection => Key::PageDown,
            Self::ToggleClickThrough => Key::C,
            Self::TogglePrompter => Key::H,
            Self::Focus => Key::F,
        }
    }

    pub fn default_binding(self) -> Binding {
        Binding::new(Modifiers::CTRL_ALT, self.default_key())
    }
}

/// Why a binding was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BindingError {
    #[error("{} needs a modifier such as Ctrl or Alt, or it would stop working for typing in other apps.", .0.label())]
    NeedsModifier(Binding),

    #[error("{} is already used for \"{}\".", .binding.label(), .action.label())]
    TakenBy {
        binding: Binding,
        action: HotkeyAction,
    },
}

/// One optional binding per action. `None` means the action has no hotkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindings([Option<Binding>; HotkeyAction::ALL.len()]);

impl Default for Bindings {
    fn default() -> Self {
        Self(HotkeyAction::ALL.map(|action| Some(action.default_binding())))
    }
}

impl Bindings {
    /// No hotkeys at all.
    pub fn none() -> Self {
        Self([None; HotkeyAction::ALL.len()])
    }

    pub fn get(&self, action: HotkeyAction) -> Option<Binding> {
        self.0[Self::index(action)]
    }

    /// Every action that has a binding.
    pub fn bound(&self) -> impl Iterator<Item = (HotkeyAction, Binding)> + '_ {
        HotkeyAction::ALL
            .into_iter()
            .filter_map(|action| self.get(action).map(|binding| (action, binding)))
    }

    /// The action bound to `binding`, if any.
    pub fn action_for(&self, binding: Binding) -> Option<HotkeyAction> {
        self.bound()
            .find(|&(_, bound)| bound == binding)
            .map(|(action, _)| action)
    }

    /// Binds `action` to `binding` (or unbinds it with `None`) after checking that it
    /// leaves typing alone and isn't used by another action.
    pub fn set(
        &mut self,
        action: HotkeyAction,
        binding: Option<Binding>,
    ) -> Result<(), BindingError> {
        if let Some(binding) = binding {
            check(binding)?;
            if let Some(other) = self.action_for(binding).filter(|&a| a != action) {
                return Err(BindingError::TakenBy {
                    binding,
                    action: other,
                });
            }
        }
        self.0[Self::index(action)] = binding;
        Ok(())
    }

    /// Binds without any checks, as when loading a hand-edited settings file.
    /// [`Bindings::problems`] then lists anything that breaks a rule.
    pub fn assign(&mut self, action: HotkeyAction, binding: Option<Binding>) {
        self.0[Self::index(action)] = binding;
    }

    /// Bindings that break a rule, for example after a hand edit of the settings file.
    /// A later duplicate of an earlier binding is reported against the earlier action.
    pub fn problems(&self) -> Vec<BindingError> {
        let mut problems = Vec::new();
        let mut checked = Bindings::none();
        for (action, binding) in self.bound() {
            if let Err(err) = checked.set(action, Some(binding)) {
                problems.push(err);
            }
        }
        problems
    }

    fn index(action: HotkeyAction) -> usize {
        action as usize
    }
}

fn check(binding: Binding) -> Result<(), BindingError> {
    if !binding.modifiers.any() && binding.key.is_typing() {
        return Err(BindingError::NeedsModifier(binding));
    }
    Ok(())
}

/// Shortcuts the OS or common apps already own. Binding one is allowed but warned about.
pub fn known_clash(binding: Binding) -> Option<&'static str> {
    const CMD: Modifiers = Modifiers {
        command: true,
        ..Modifiers::NONE
    };
    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    const ALT: Modifiers = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let known: &[(Modifiers, Key, &str)] = if cfg!(target_os = "macos") {
        &[
            (CMD, Key::Space, "Spotlight"),
            (CMD, Key::Tab, "switching apps"),
            (CMD, Key::Q, "quitting apps"),
            (CTRL, Key::Space, "switching input sources"),
            (CTRL, Key::Up, "Mission Control"),
            (CTRL, Key::Down, "App Exposé"),
            (CTRL, Key::Left, "moving between Spaces"),
            (CTRL, Key::Right, "moving between Spaces"),
        ]
    } else {
        &[
            (ALT, Key::Tab, "switching apps"),
            (ALT, Key::F4, "closing windows"),
            (CMD, Key::L, "locking the PC"),
            (CMD, Key::D, "showing the desktop"),
            (CMD, Key::Tab, "Task View"),
        ]
    };
    if let Some((_, _, what)) = known
        .iter()
        .find(|(modifiers, key, _)| binding == Binding::new(*modifiers, *key))
    {
        return Some(what);
    }
    if cfg!(target_os = "macos") && binding.modifiers == Modifiers::CTRL_ALT {
        return Some("VoiceOver, while VoiceOver is on");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctrl_alt(key: Key) -> Option<Binding> {
        Some(Binding::new(Modifiers::CTRL_ALT, key))
    }

    #[test]
    fn the_default_table_matches_the_spec() {
        let defaults = Bindings::default();
        let expected = [
            (HotkeyAction::PlayPause, Key::Space),
            (HotkeyAction::Faster, Key::Up),
            (HotkeyAction::Slower, Key::Down),
            (HotkeyAction::PreviousParagraph, Key::Left),
            (HotkeyAction::NextParagraph, Key::Right),
            (HotkeyAction::PreviousSection, Key::PageUp),
            (HotkeyAction::NextSection, Key::PageDown),
            (HotkeyAction::ToggleClickThrough, Key::C),
            (HotkeyAction::TogglePrompter, Key::H),
            (HotkeyAction::Focus, Key::F),
        ];
        for (action, key) in expected {
            assert_eq!(defaults.get(action), ctrl_alt(key), "{action:?}");
        }
        assert!(defaults.problems().is_empty());
    }

    #[test]
    fn no_two_defaults_share_a_key() {
        let keys: std::collections::HashSet<_> = HotkeyAction::ALL
            .iter()
            .map(|action| action.default_binding())
            .collect();
        assert_eq!(keys.len(), HotkeyAction::ALL.len());
    }

    #[test]
    fn space_alone_is_never_allowed() {
        let mut bindings = Bindings::default();
        let space = Binding::new(Modifiers::NONE, Key::Space);

        let err = bindings
            .set(HotkeyAction::PlayPause, Some(space))
            .unwrap_err();

        assert_eq!(err, BindingError::NeedsModifier(space));
        assert_eq!(bindings, Bindings::default(), "unchanged");
    }

    #[test]
    fn clicker_keys_without_modifiers_are_allowed() {
        let mut bindings = Bindings::default();
        let page_down = Some(Binding::new(Modifiers::NONE, Key::PageDown));
        bindings.set(HotkeyAction::NextSection, page_down).unwrap();
        assert_eq!(bindings.get(HotkeyAction::NextSection), page_down);
    }

    #[test]
    fn a_binding_used_by_another_action_is_refused() {
        let mut bindings = Bindings::default();

        let err = bindings
            .set(HotkeyAction::Faster, ctrl_alt(Key::Space))
            .unwrap_err();

        assert_eq!(
            err,
            BindingError::TakenBy {
                binding: Binding::new(Modifiers::CTRL_ALT, Key::Space),
                action: HotkeyAction::PlayPause
            }
        );
    }

    #[test]
    fn rebinding_an_action_to_its_own_binding_is_fine() {
        let mut bindings = Bindings::default();
        bindings
            .set(HotkeyAction::PlayPause, ctrl_alt(Key::Space))
            .unwrap();
        assert_eq!(bindings, Bindings::default());
    }

    #[test]
    fn unbinding_frees_the_combination() {
        let mut bindings = Bindings::default();
        bindings.set(HotkeyAction::PlayPause, None).unwrap();
        bindings
            .set(HotkeyAction::Faster, ctrl_alt(Key::Space))
            .unwrap();
        assert_eq!(bindings.get(HotkeyAction::PlayPause), None);
        assert_eq!(
            bindings.action_for(Binding::new(Modifiers::CTRL_ALT, Key::Space)),
            Some(HotkeyAction::Faster)
        );
    }

    #[test]
    fn problems_find_duplicates_and_unsafe_bindings() {
        let mut raw = Bindings::none();
        raw.assign(HotkeyAction::PlayPause, ctrl_alt(Key::Space));
        raw.assign(HotkeyAction::Faster, ctrl_alt(Key::Space));
        raw.assign(
            HotkeyAction::Slower,
            Some(Binding::new(Modifiers::NONE, Key::A)),
        );

        let problems = raw.problems();

        assert_eq!(problems.len(), 2);
        assert!(matches!(problems[0], BindingError::TakenBy { .. }));
        assert!(matches!(problems[1], BindingError::NeedsModifier(_)));
    }

    #[test]
    fn known_system_shortcuts_are_flagged() {
        let ordinary = Binding::new(
            Modifiers {
                shift: true,
                ..Modifiers::CTRL_ALT
            },
            Key::P,
        );
        assert_eq!(known_clash(ordinary), None);
        let taken = if cfg!(target_os = "macos") {
            Binding::new(
                Modifiers {
                    command: true,
                    ..Modifiers::NONE
                },
                Key::Space,
            )
        } else {
            Binding::new(
                Modifiers {
                    alt: true,
                    ..Modifiers::NONE
                },
                Key::Tab,
            )
        };
        assert!(known_clash(taken).is_some());
    }
}
