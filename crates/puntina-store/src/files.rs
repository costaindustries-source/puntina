// SPDX-License-Identifier: GPL-3.0-or-later
//! Notes are private: only their owner may read the files.

use std::fs::{DirBuilder, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use crate::Error;

pub(crate) fn io_error(path: &Path) -> impl FnOnce(io::Error) -> Error {
    let path = path.to_owned();
    move |source| Error::Io { path, source }
}

/// Creates a database file and its directory, if missing, readable only by the
/// owner. SQLite gives its companion files the same permissions.
pub(crate) fn prepare(database: &Path) -> Result<(), Error> {
    if let Some(directory) = database.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)
            .map_err(io_error(directory))?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(database)
        .map_err(io_error(database))?;
    Ok(())
}
