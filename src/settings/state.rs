//! What the app remembers between launches besides the settings: recent Scripts and
//! where the presenter was in each.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{Point, RecentScripts, Size};

/// A window's top-left corner and inner size, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowFrame {
    pub position: Point,
    pub size: Size,
}

impl WindowFrame {
    /// Smallest size a remembered pop-up is given back.
    pub const MIN_SIZE: Size = Size {
        width: 320.0,
        height: 240.0,
    };

    /// This frame, grown to at least [`Self::MIN_SIZE`], or `None` when it holds
    /// numbers no window could have (for example from a hand-edited state file).
    pub fn sanitized(self) -> Option<Self> {
        let numbers = [
            self.position.x,
            self.position.y,
            self.size.width,
            self.size.height,
        ];
        if numbers.iter().any(|n| !n.is_finite()) {
            return None;
        }
        Some(Self {
            position: self.position,
            size: Size {
                width: self.size.width.max(Self::MIN_SIZE.width),
                height: self.size.height.max(Self::MIN_SIZE.height),
            },
        })
    }
}

/// How the window was laid out when the app last ran.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WindowLayout {
    /// The topics list beside the Prompter was hidden.
    pub topics_hidden: bool,
    /// Where the Script pop-up was, once it has been opened.
    pub script_popup: Option<WindowFrame>,
    /// Where the Settings pop-up was, once it has been opened.
    pub settings_popup: Option<WindowFrame>,
}

/// Recent Scripts, the Section each was last read at, and the window layout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppState {
    pub recent: RecentScripts,
    /// The presenter has seen the first-launch screen-share tip.
    pub share_tip_seen: bool,
    pub layout: WindowLayout,
    /// Section index (counted from 0) per Script. Kept only for recent Scripts.
    positions: BTreeMap<PathBuf, usize>,
}

impl AppState {
    pub fn new(recent: RecentScripts, positions: BTreeMap<PathBuf, usize>) -> Self {
        let mut state = Self {
            recent,
            share_tip_seen: false,
            layout: WindowLayout::default(),
            positions,
        };
        state.forget_stale_positions();
        state
    }

    /// Records that `path` was opened.
    pub fn opened(&mut self, path: &Path) {
        self.recent.push(path.to_owned());
        self.forget_stale_positions();
    }

    /// Takes `path` off the recent list, for example because the file is gone.
    pub fn forget(&mut self, path: &Path) {
        self.recent.remove(path);
        self.positions.remove(path);
    }

    pub fn clear_recent(&mut self) {
        self.recent.clear();
        self.positions.clear();
    }

    /// Remembers the Section the presenter is in, or forgets it when they are before the
    /// first Section. Ignored for Scripts not on the recent list.
    pub fn set_section(&mut self, path: &Path, section: Option<usize>) {
        match section {
            Some(section) if self.recent.contains(path) => {
                self.positions.insert(path.to_owned(), section);
            }
            _ => {
                self.positions.remove(path);
            }
        }
    }

    pub fn section(&self, path: &Path) -> Option<usize> {
        self.positions.get(path).copied()
    }

    pub fn positions(&self) -> &BTreeMap<PathBuf, usize> {
        &self.positions
    }

    fn forget_stale_positions(&mut self) {
        let recent = &self.recent;
        self.positions.retain(|path, _| recent.contains(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("/talks/{name}.md"))
    }

    #[test]
    fn positions_are_kept_only_for_recent_scripts() {
        let mut state = AppState::default();
        state.set_section(&p("a"), Some(2));
        assert_eq!(state.section(&p("a")), None);

        state.opened(&p("a"));
        state.set_section(&p("a"), Some(2));
        assert_eq!(state.section(&p("a")), Some(2));
    }

    #[test]
    fn a_script_pushed_off_the_list_loses_its_position() {
        let mut state = AppState::default();
        state.opened(&p("old"));
        state.set_section(&p("old"), Some(1));
        for i in 0..RecentScripts::CAPACITY {
            state.opened(&p(&i.to_string()));
        }
        assert_eq!(state.section(&p("old")), None);
        assert!(state.positions().is_empty());
    }

    #[test]
    fn loading_drops_positions_for_scripts_not_on_the_list() {
        let positions = BTreeMap::from([(p("a"), 1), (p("b"), 3)]);
        let state = AppState::new(RecentScripts::from_paths([p("a")]), positions);
        assert_eq!(state.positions().len(), 1);
        assert_eq!(state.section(&p("a")), Some(1));
    }

    #[test]
    fn being_before_the_first_section_forgets_the_position() {
        let mut state = AppState::default();
        state.opened(&p("a"));
        state.set_section(&p("a"), Some(1));
        state.set_section(&p("a"), None);
        assert_eq!(state.section(&p("a")), None);
    }

    #[test]
    fn forgetting_removes_the_script_and_its_position() {
        let mut state = AppState::default();
        state.opened(&p("a"));
        state.set_section(&p("a"), Some(1));
        state.forget(&p("a"));
        assert!(state.recent.paths().is_empty());
        assert_eq!(state.section(&p("a")), None);
    }

    #[test]
    fn remembered_frames_are_kept_sane() {
        let frame = WindowFrame {
            position: Point { x: 40.0, y: 60.0 },
            size: Size {
                width: 100.0,
                height: 500.0,
            },
        };
        let sane = frame.sanitized().unwrap();
        assert_eq!(sane.position, frame.position);
        assert_eq!(sane.size.width, WindowFrame::MIN_SIZE.width);
        assert_eq!(sane.size.height, 500.0);

        let broken = WindowFrame {
            position: Point {
                x: f32::NAN,
                y: 0.0,
            },
            ..frame
        };
        assert_eq!(broken.sanitized(), None);
    }
}
