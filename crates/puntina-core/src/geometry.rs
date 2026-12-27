// SPDX-License-Identifier: GPL-3.0-or-later

/// Where a note is: its top left corner, in logical pixels, on a given monitor.
///
/// It is relative to the monitor so that it stays valid when monitors are
/// rearranged, or unplugged and connected again. Coordinates can be negative: part
/// of a note may be outside the monitor.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Position {
    /// Identifies the monitor. Only the GNOME Shell extension knows its meaning.
    pub monitor: String,
    /// Distance from the left edge of the monitor.
    pub x: i32,
    /// Distance from the top edge of the monitor.
    pub y: i32,
}

/// Size of a note in logical pixels, always within usable limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    width: i32,
    height: i32,
}

impl Size {
    /// The smallest note that still shows its header and a line of text.
    pub const MIN: Self = Self { width: 200, height: 120 };
    /// A bound against corrupted values, larger than any real monitor.
    pub const MAX: Self = Self { width: 16_384, height: 16_384 };

    /// Creates a size, bringing each side within [`Size::MIN`] and [`Size::MAX`].
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.clamp(Self::MIN.width, Self::MAX.width),
            height: height.clamp(Self::MIN.height, Self::MAX.height),
        }
    }

    /// Width in logical pixels.
    pub const fn width(self) -> i32 {
        self.width
    }

    /// Height in logical pixels.
    pub const fn height(self) -> i32 {
        self.height
    }
}

impl Default for Size {
    fn default() -> Self {
        Self { width: 280, height: 240 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_brought_within_the_limits() {
        assert_eq!(Size::new(0, -5), Size::MIN);
        assert_eq!(Size::new(i32::MAX, i32::MAX), Size::MAX);
        let size = Size::new(300, 200);
        assert_eq!((size.width(), size.height()), (300, 200));
    }

    #[test]
    fn the_default_size_is_valid() {
        let size = Size::default();
        assert_eq!(Size::new(size.width(), size.height()), size);
    }
}
