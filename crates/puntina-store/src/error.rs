// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use std::{fmt, io};

use puntina_core::NoteId;

/// Why a storage operation failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The note does not exist, or is in the trash.
    NotFound(NoteId),
    /// The database was written by a newer version of Puntina. It was not touched.
    NewerSchema {
        /// Version of the database.
        found: usize,
        /// Latest version this program understands.
        supported: usize,
    },
    /// A file or directory could not be prepared.
    Io {
        /// The file or directory.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// SQLite reported an error.
    Sqlite(rusqlite::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "note {id} does not exist"),
            Self::NewerSchema { found, supported } => write!(
                f,
                "the database has version {found}, but this program supports up to {supported}"
            ),
            Self::Io { path, .. } => write!(f, "cannot access {}", path.display()),
            Self::Sqlite(_) => f.write_str("the database reported an error"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotFound(_) | Self::NewerSchema { .. } => None,
            Self::Io { source, .. } => Some(source),
            Self::Sqlite(source) => Some(source),
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}
