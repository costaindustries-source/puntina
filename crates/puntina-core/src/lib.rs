// SPDX-License-Identifier: GPL-3.0-or-later
//! Domain types of Puntina: what a note is and which values are valid.
//!
//! This crate does no I/O and knows nothing about GTK, D-Bus or SQL.

mod color;
mod geometry;
mod note;
mod timestamp;

pub use color::{Color, UnknownColor};
pub use geometry::{Position, Size};
pub use note::{Note, NoteId};
pub use timestamp::Timestamp;
