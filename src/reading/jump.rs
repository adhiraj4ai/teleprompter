//! Jumps within a Reading: by paragraph, by Section, or back to the top.

/// Where the presenter wants to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    PreviousParagraph,
    NextParagraph,
    PreviousSection,
    NextSection,
    Top,
}

/// Scroll offsets that put each paragraph and each Section start on the Reading line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Anchors {
    pub paragraphs: Vec<f32>,
    pub sections: Vec<f32>,
}

/// How close to an anchor still counts as "at" it.
const AT_ANCHOR: f32 = 1.0;

impl Anchors {
    pub fn new(mut paragraphs: Vec<f32>, mut sections: Vec<f32>) -> Self {
        paragraphs.sort_by(f32::total_cmp);
        sections.sort_by(f32::total_cmp);
        Self {
            paragraphs,
            sections,
        }
    }

    /// The offset to move to, or `None` when there is nowhere to go in that direction.
    ///
    /// Going back from the middle of a paragraph returns to its start first.
    pub fn target(&self, jump: Jump, offset: f32) -> Option<f32> {
        match jump {
            Jump::Top => Some(0.0),
            Jump::PreviousParagraph => previous(&self.paragraphs, offset),
            Jump::NextParagraph => next(&self.paragraphs, offset),
            Jump::PreviousSection => previous(&self.sections, offset),
            Jump::NextSection => next(&self.sections, offset),
        }
    }

    /// Which Section (counted from 0) the Reading line is in, or `None` before the first one.
    pub fn section_at(&self, offset: f32) -> Option<usize> {
        self.sections
            .iter()
            .rposition(|&start| start <= offset + AT_ANCHOR)
    }

    /// Where Section `index` (counted from 0) starts.
    pub fn section_offset(&self, index: usize) -> Option<f32> {
        self.sections.get(index).copied()
    }
}

fn previous(anchors: &[f32], offset: f32) -> Option<f32> {
    anchors
        .iter()
        .rev()
        .copied()
        .find(|&a| a < offset - AT_ANCHOR)
}

fn next(anchors: &[f32], offset: f32) -> Option<f32> {
    anchors.iter().copied().find(|&a| a > offset + AT_ANCHOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchors() -> Anchors {
        Anchors::new(vec![0.0, 100.0, 250.0, 400.0], vec![0.0, 250.0])
    }

    #[test]
    fn next_paragraph_from_the_start_and_mid_paragraph() {
        assert_eq!(anchors().target(Jump::NextParagraph, 0.0), Some(100.0));
        assert_eq!(anchors().target(Jump::NextParagraph, 150.0), Some(250.0));
    }

    #[test]
    fn previous_paragraph_from_its_start_goes_to_the_one_before() {
        assert_eq!(
            anchors().target(Jump::PreviousParagraph, 250.0),
            Some(100.0)
        );
    }

    #[test]
    fn previous_paragraph_from_mid_paragraph_goes_to_its_start() {
        assert_eq!(
            anchors().target(Jump::PreviousParagraph, 180.0),
            Some(100.0)
        );
    }

    #[test]
    fn nothing_before_the_first_or_after_the_last() {
        assert_eq!(anchors().target(Jump::PreviousParagraph, 0.0), None);
        assert_eq!(anchors().target(Jump::NextParagraph, 400.0), None);
        assert_eq!(anchors().target(Jump::NextSection, 300.0), None);
    }

    #[test]
    fn sections_skip_paragraphs() {
        assert_eq!(anchors().target(Jump::NextSection, 10.0), Some(250.0));
        assert_eq!(anchors().target(Jump::PreviousSection, 260.0), Some(250.0));
        assert_eq!(anchors().target(Jump::PreviousSection, 250.0), Some(0.0));
    }

    #[test]
    fn top_is_always_zero() {
        assert_eq!(anchors().target(Jump::Top, 400.0), Some(0.0));
        assert_eq!(Anchors::default().target(Jump::Top, 0.0), Some(0.0));
    }

    #[test]
    fn a_script_without_headings_has_no_section_jumps() {
        let plain = Anchors::new(vec![0.0, 50.0], vec![]);
        assert_eq!(plain.target(Jump::NextSection, 0.0), None);
    }

    #[test]
    fn being_a_hair_off_an_anchor_counts_as_on_it() {
        assert_eq!(anchors().target(Jump::NextParagraph, 99.5), Some(250.0));
    }

    #[test]
    fn section_at_counts_the_sections_started_so_far() {
        let anchors = Anchors::new(vec![], vec![50.0, 250.0]);
        assert_eq!(anchors.section_at(0.0), None);
        assert_eq!(anchors.section_at(49.5), Some(0));
        assert_eq!(anchors.section_at(300.0), Some(1));
        assert_eq!(anchors.section_offset(1), Some(250.0));
        assert_eq!(anchors.section_offset(2), None);
    }
}
