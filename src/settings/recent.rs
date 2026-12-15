//! The recently opened Scripts, newest first.

use std::path::{Path, PathBuf};

/// Up to [`RecentScripts::CAPACITY`] paths, newest first, with no repeats.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentScripts(Vec<PathBuf>);

impl RecentScripts {
    pub const CAPACITY: usize = 10;

    /// Builds a list from stored paths, dropping repeats and anything past the capacity.
    pub fn from_paths(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut recent = Self::default();
        for path in paths {
            // The first copy is the newest; later copies are older repeats.
            if !recent.contains(&path) {
                recent.0.push(path);
            }
        }
        recent.0.truncate(Self::CAPACITY);
        recent
    }

    /// Moves `path` to the front, adding it if new.
    pub fn push(&mut self, path: PathBuf) {
        self.remove(&path);
        self.0.insert(0, path);
        self.0.truncate(Self::CAPACITY);
    }

    pub fn remove(&mut self, path: &Path) {
        self.0.retain(|p| p != path);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.0.iter().any(|p| p == path)
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("/talks/{name}.md"))
    }

    #[test]
    fn newest_comes_first() {
        let mut recent = RecentScripts::default();
        recent.push(p("a"));
        recent.push(p("b"));
        assert_eq!(recent.paths(), [p("b"), p("a")]);
    }

    #[test]
    fn reopening_moves_a_script_to_the_front_without_a_repeat() {
        let mut recent = RecentScripts::default();
        recent.push(p("a"));
        recent.push(p("b"));
        recent.push(p("a"));
        assert_eq!(recent.paths(), [p("a"), p("b")]);
    }

    #[test]
    fn the_list_is_capped_and_drops_the_oldest() {
        let mut recent = RecentScripts::default();
        for i in 0..12 {
            recent.push(p(&i.to_string()));
        }
        assert_eq!(recent.paths().len(), RecentScripts::CAPACITY);
        assert_eq!(recent.paths()[0], p("11"));
        assert!(!recent.contains(&p("1")));
        assert!(recent.contains(&p("2")));
    }

    #[test]
    fn stored_paths_keep_their_order_and_lose_repeats_and_overflow() {
        let stored = [p("x"), p("0"), p("x")]
            .into_iter()
            .chain((1..12).map(|i| p(&i.to_string())));
        let recent = RecentScripts::from_paths(stored);
        assert_eq!(recent.paths().len(), RecentScripts::CAPACITY);
        assert_eq!(recent.paths()[..2], [p("x"), p("0")]);
        assert_eq!(recent.paths()[9], p("8"));
    }

    #[test]
    fn remove_and_clear() {
        let mut recent = RecentScripts::from_paths([p("a"), p("b")]);
        recent.remove(&p("a"));
        assert_eq!(recent.paths(), [p("b")]);
        recent.clear();
        assert!(recent.paths().is_empty());
    }
}
