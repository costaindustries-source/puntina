// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::str::FromStr;

/// Background color of a note.
///
/// The names are stored in the database: never rename an existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Color {
    /// The color of a new note.
    #[default]
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Pink.
    Pink,
    /// Purple.
    Purple,
    /// Gray.
    Gray,
}

impl Color {
    /// Every color, in the order the interface shows them.
    pub const ALL: [Self; 6] =
        [Self::Yellow, Self::Green, Self::Blue, Self::Pink, Self::Purple, Self::Gray];

    /// The stable name of the color.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Pink => "pink",
            Self::Purple => "purple",
            Self::Gray => "gray",
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Color {
    type Err = UnknownColor;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|color| color.as_str() == name)
            .ok_or_else(|| UnknownColor(name.to_owned()))
    }
}

/// The name does not belong to any [`Color`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownColor(pub String);

impl fmt::Display for UnknownColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown note color: {:?}", self.0)
    }
}

impl std::error::Error for UnknownColor {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_read_back_as_the_same_color() {
        for color in Color::ALL {
            assert_eq!(color.as_str().parse(), Ok(color));
        }
    }

    #[test]
    fn unknown_names_are_rejected() {
        assert_eq!("Yellow".parse::<Color>(), Err(UnknownColor("Yellow".into())));
    }
}
