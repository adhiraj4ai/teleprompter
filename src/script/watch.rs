//! Noticing when the open Script's file is changed by another app, and keeping the
//! presenter's place when it's reloaded.

use std::path::Path;
use std::time::SystemTime;

/// A file's change time and size: enough to tell that it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub modified: Option<SystemTime>,
    pub len: u64,
}

impl Stamp {
    /// The file's stamp now, or `None` if it can't be read (gone, or mid-save).
    pub fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

/// How long a change must sit still before it's acted on, so a burst of writes (an
/// editor saving in steps) reloads once.
pub const SETTLE_SECONDS: f64 = 0.4;

/// Watches one file by comparing stamps.
#[derive(Debug, Clone, Default)]
pub struct FileWatch {
    /// The file as the app last loaded or wrote it.
    known: Option<Stamp>,
    /// A different stamp, and when it was first seen.
    seen: Option<(Stamp, f64)>,
}

impl FileWatch {
    pub fn new(known: Option<Stamp>) -> Self {
        Self { known, seen: None }
    }

    /// The app wrote the file itself: that's the new normal, not a change to reload.
    pub fn note_write(&mut self, stamp: Option<Stamp>) {
        self.known = stamp;
        self.seen = None;
    }

    /// Looks at the file's `stamp` at `now` (seconds). True once it has changed from
    /// what the app knows and then held still for [`SETTLE_SECONDS`].
    pub fn poll(&mut self, stamp: Option<Stamp>, now: f64) -> bool {
        let Some(stamp) = stamp else {
            // Gone for a moment, as when an editor saves by replacing the file.
            return false;
        };
        if Some(stamp) == self.known {
            self.seen = None;
            return false;
        }
        match self.seen {
            Some((seen, since)) if seen == stamp => {
                if now - since >= SETTLE_SECONDS {
                    self.known = Some(stamp);
                    self.seen = None;
                    true
                } else {
                    false
                }
            }
            _ => {
                self.seen = Some((stamp, now));
                false
            }
        }
    }
}

/// Which Section of the reloaded Script matches Section `index` (titled `title`) of
/// the old one: the same title, nearest the old place, or else the same number.
pub fn remap_section(title: Option<&str>, index: usize, new_titles: &[String]) -> Option<usize> {
    if new_titles.is_empty() {
        return None;
    }
    if let Some(title) = title {
        let same = new_titles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.as_str() == title)
            .min_by_key(|(i, _)| i.abs_diff(index));
        if let Some((i, _)) = same {
            return Some(i);
        }
    }
    Some(index.min(new_titles.len() - 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn stamp(secs: u64, len: u64) -> Option<Stamp> {
        Some(Stamp {
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
            len,
        })
    }

    #[test]
    fn a_change_is_reported_once_it_settles() {
        let mut watch = FileWatch::new(stamp(1, 10));
        assert!(!watch.poll(stamp(1, 10), 0.0));
        assert!(!watch.poll(stamp(2, 12), 1.0), "not straight away");
        assert!(!watch.poll(stamp(2, 12), 1.2));
        assert!(watch.poll(stamp(2, 12), 1.5));
        assert!(!watch.poll(stamp(2, 12), 2.0), "only once");
    }

    #[test]
    fn a_burst_of_writes_reloads_once_at_the_end() {
        let mut watch = FileWatch::new(stamp(1, 10));
        assert!(!watch.poll(stamp(2, 11), 0.0));
        assert!(!watch.poll(stamp(3, 12), 0.3));
        assert!(!watch.poll(stamp(4, 13), 0.6));
        assert!(!watch.poll(stamp(4, 13), 0.8));
        assert!(watch.poll(stamp(4, 13), 1.1));
    }

    #[test]
    fn the_apps_own_saves_are_not_changes() {
        let mut watch = FileWatch::new(stamp(1, 10));
        watch.note_write(stamp(2, 20));
        assert!(!watch.poll(stamp(2, 20), 0.0));
        assert!(!watch.poll(stamp(2, 20), 5.0));
    }

    #[test]
    fn a_file_missing_for_a_moment_is_waited_out() {
        let mut watch = FileWatch::new(stamp(1, 10));
        assert!(!watch.poll(None, 0.0));
        assert!(!watch.poll(stamp(1, 10), 1.0));
    }

    fn titles(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_same_section_is_found_by_title_after_edits_above_it() {
        let new = titles(&["Intro", "New bit", "Results", "Close"]);
        assert_eq!(remap_section(Some("Results"), 1, &new), Some(2));
    }

    #[test]
    fn a_renamed_section_keeps_its_number() {
        let new = titles(&["Intro", "Findings", "Close"]);
        assert_eq!(remap_section(Some("Results"), 1, &new), Some(1));
        assert_eq!(remap_section(Some("Gone"), 7, &new), Some(2));
        assert_eq!(remap_section(None, 0, &[]), None);
    }

    #[test]
    fn of_two_matching_titles_the_nearer_one_wins() {
        let new = titles(&["Q&A", "Part", "Q&A", "Part"]);
        assert_eq!(remap_section(Some("Part"), 3, &new), Some(3));
        assert_eq!(remap_section(Some("Part"), 0, &new), Some(1));
    }
}
