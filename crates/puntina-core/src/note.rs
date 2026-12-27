// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use crate::{Color, Position, Size, Timestamp};

/// Identifies a note. Never reused, even after the note is deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(i64);

impl NoteId {
    /// Wraps a raw identifier.
    pub const fn new(raw: i64) -> Self {
        Self(raw)
    }

    /// The raw identifier.
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Display for NoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A sticky note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Identifier of the note.
    pub id: NoteId,
    /// What the user wrote.
    pub text: String,
    /// Background color.
    pub color: Color,
    /// Whether the note stays above other windows, on every workspace.
    pub pinned: bool,
    /// Whether the note is on screen, or only in the list.
    pub open: bool,
    /// Where the user left it, or `None` if it was never placed.
    pub position: Option<Position>,
    /// Size of its window.
    pub size: Size,
    /// When it was created.
    pub created_at: Timestamp,
    /// When its text or color last changed. Moving a note does not count.
    pub updated_at: Timestamp,
}

impl Note {
    const TITLE_MAX_CHARS: usize = 60;
    const SUMMARY_MAX_CHARS: usize = 120;

    /// Whether the note contains nothing but white space.
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// The first line with some text, shortened if needed.
    ///
    /// Returns `None` for a blank note, so that the interface can show a
    /// translated placeholder.
    pub fn title(&self) -> Option<String> {
        self.lines_with_text().next().map(|line| shorten(line, Self::TITLE_MAX_CHARS))
    }

    /// The text after the title on a single line, shortened if needed.
    pub fn summary(&self) -> String {
        let rest: Vec<&str> = self.lines_with_text().skip(1).collect();
        shorten(&rest.join(" "), Self::SUMMARY_MAX_CHARS)
    }

    fn lines_with_text(&self) -> impl Iterator<Item = &str> {
        self.text.lines().map(str::trim).filter(|line| !line.is_empty())
    }
}

fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut short: String = text.chars().take(max_chars - 1).collect();
    short.truncate(short.trim_end().len());
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str) -> Note {
        Note {
            id: NoteId::new(1),
            text: text.to_owned(),
            color: Color::default(),
            pinned: true,
            open: true,
            position: None,
            size: Size::default(),
            created_at: Timestamp::from_millis(0),
            updated_at: Timestamp::from_millis(0),
        }
    }

    fn title_of(text: &str) -> Option<String> {
        note(text).title()
    }

    #[test]
    fn the_summary_is_everything_after_the_title() {
        assert_eq!(note("Spesa\n\n latte \npane").summary(), "latte pane");
        assert_eq!(note("Spesa").summary(), "");
        assert_eq!(note("").summary(), "");
        assert_eq!(note(&format!("a\n{}", "b".repeat(200))).summary().chars().count(), 120);
    }

    #[test]
    fn the_title_is_the_first_line_with_text() {
        assert_eq!(title_of("\n  \n  Spesa  \nlatte").as_deref(), Some("Spesa"));
    }

    #[test]
    fn a_blank_note_has_no_title() {
        assert_eq!(title_of(""), None);
        assert_eq!(title_of(" \n\t\n"), None);
    }

    #[test]
    fn long_titles_are_cut_between_characters() {
        assert_eq!(title_of(&"è".repeat(60)), Some("è".repeat(60)));
        assert_eq!(title_of(&"è".repeat(61)), Some("è".repeat(59) + "…"));
    }
}
