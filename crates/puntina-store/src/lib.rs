// SPDX-License-Identifier: GPL-3.0-or-later
//! SQLite storage for Puntina notes.
//!
//! Every change is written to disk before the call returns. Deleting is done in
//! two steps: [`Store::trash`] can be undone, [`Store::purge_trashed_before`]
//! cannot.

mod error;
mod files;
mod migrate;
mod schema;
mod search;

use std::path::Path;
use std::time::Duration;

use puntina_core::{Color, Note, NoteId, Position, Size, Timestamp};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};

pub use error::Error;

const COLUMNS: &str = "note.id, note.text, note.color, note.pinned, note.open, \
                       note.monitor, note.x, note.y, note.width, note.height, \
                       note.created_at, note.updated_at";

/// The notes of one user.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens the database at `path`, creating or upgrading it if needed.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be used, is not a database, or was written by a
    /// newer version of Puntina. In all these cases it is left as it was.
    pub fn open(path: &Path) -> Result<Self, Error> {
        files::prepare(path)?;
        Self::set_up(Connection::open(path)?, Some(path))
    }

    /// Creates an empty store that disappears when it is dropped.
    ///
    /// # Errors
    ///
    /// Fails if SQLite cannot be initialized.
    pub fn open_in_memory() -> Result<Self, Error> {
        Self::set_up(Connection::open_in_memory()?, None)
    }

    fn set_up(mut connection: Connection, path: Option<&Path>) -> Result<Self, Error> {
        connection.busy_timeout(Duration::from_secs(1))?;
        migrate::migrate(&mut connection, path, schema::MIGRATIONS)?;
        connection.pragma_update(None, "journal_mode", "wal")?;
        connection.pragma_update(None, "synchronous", "full")?;
        Ok(Self { connection })
    }

    /// Creates an empty note, open and with the default size.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub fn create(&self, color: Color, pinned: bool, now: Timestamp) -> Result<Note, Error> {
        let size = Size::default();
        self.connection.execute(
            "INSERT INTO note (text, color, pinned, open, width, height, created_at, updated_at)
             VALUES ('', ?1, ?2, 1, ?3, ?4, ?5, ?5)",
            params![color.as_str(), pinned, size.width(), size.height(), now.as_millis()],
        )?;
        self.get(NoteId::new(self.connection.last_insert_rowid()))
    }

    /// Returns a note that is not in the trash.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn get(&self, id: NoteId) -> Result<Note, Error> {
        self.connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM note WHERE id = ?1 AND trashed_at IS NULL"),
                [id.get()],
                read_note,
            )
            .optional()?
            .ok_or(Error::NotFound(id))
    }

    /// Returns every note that is not in the trash, last edited first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub fn list(&self) -> Result<Vec<Note>, Error> {
        self.select("FROM note WHERE trashed_at IS NULL ORDER BY updated_at DESC, id DESC", [])
    }

    /// Returns every note in the trash, last deleted first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub fn list_trashed(&self) -> Result<Vec<Note>, Error> {
        self.select("FROM note WHERE trashed_at IS NOT NULL ORDER BY trashed_at DESC, id DESC", [])
    }

    /// Returns the notes that contain a word starting with each word of `query`,
    /// best match first. Upper case and accents make no difference.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub fn search(&self, query: &str) -> Result<Vec<Note>, Error> {
        let Some(expression) = search::expression(query) else {
            return Ok(Vec::new());
        };
        self.select(
            "FROM note_search JOIN note ON note.id = note_search.rowid
             WHERE note_search MATCH ?1 AND trashed_at IS NULL
             ORDER BY note_search.rank, updated_at DESC",
            [expression],
        )
    }

    /// Replaces the text of a note.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn set_text(&self, id: NoteId, text: &str, now: Timestamp) -> Result<(), Error> {
        self.update(id, "text = ?2, updated_at = ?3", &[&text, &now.as_millis()])
    }

    /// Changes the color of a note.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn set_color(&self, id: NoteId, color: Color, now: Timestamp) -> Result<(), Error> {
        self.update(id, "color = ?2, updated_at = ?3", &[&color.as_str(), &now.as_millis()])
    }

    /// Pins a note above other windows, or releases it.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn set_pinned(&self, id: NoteId, pinned: bool) -> Result<(), Error> {
        self.update(id, "pinned = ?2", &[&pinned])
    }

    /// Remembers whether a note is on screen.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn set_open(&self, id: NoteId, open: bool) -> Result<(), Error> {
        self.update(id, "open = ?2", &[&open])
    }

    /// Remembers where the user left a note.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn set_position(&self, id: NoteId, position: &Position) -> Result<(), Error> {
        self.update(
            id,
            "monitor = ?2, x = ?3, y = ?4",
            &[&position.monitor, &position.x, &position.y],
        )
    }

    /// Remembers the size of a note.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn set_size(&self, id: NoteId, size: Size) -> Result<(), Error> {
        self.update(id, "width = ?2, height = ?3", &[&size.width(), &size.height()])
    }

    /// Moves a note to the trash, where [`Store::restore`] can still recover it.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn trash(&self, id: NoteId, now: Timestamp) -> Result<(), Error> {
        self.update(id, "trashed_at = ?2", &[&now.as_millis()])
    }

    /// Takes a note out of the trash, exactly as it was.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if the note is not in the trash.
    pub fn restore(&self, id: NoteId) -> Result<Note, Error> {
        let changed = self.connection.execute(
            "UPDATE note SET trashed_at = NULL WHERE id = ?1 AND trashed_at IS NOT NULL",
            [id.get()],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id));
        }
        self.get(id)
    }

    /// Deletes a note forever, without going through the trash, if it is blank.
    ///
    /// Returns whether it was deleted.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::NotFound`] if there is no such note.
    pub fn delete_blank(&self, id: NoteId) -> Result<bool, Error> {
        let blank = self.get(id)?.is_blank();
        if blank {
            self.connection.execute("DELETE FROM note WHERE id = ?1", [id.get()])?;
        }
        Ok(blank)
    }

    /// Deletes forever every note in the trash, and returns how many.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub fn empty_trash(&self) -> Result<usize, Error> {
        Ok(self.connection.execute("DELETE FROM note WHERE trashed_at IS NOT NULL", [])?)
    }

    /// Deletes forever the notes trashed before `limit`, and returns how many.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub fn purge_trashed_before(&self, limit: Timestamp) -> Result<usize, Error> {
        Ok(self
            .connection
            .execute("DELETE FROM note WHERE trashed_at < ?1", [limit.as_millis()])?)
    }

    fn select(&self, tail: &str, params: impl rusqlite::Params) -> Result<Vec<Note>, Error> {
        let mut statement = self.connection.prepare_cached(&format!("SELECT {COLUMNS} {tail}"))?;
        let notes = statement.query_map(params, read_note)?.collect::<Result<_, _>>()?;
        Ok(notes)
    }

    /// Runs `UPDATE note SET <assignments>`, where `values` start at `?2`.
    fn update(
        &self,
        id: NoteId,
        assignments: &'static str,
        values: &[&dyn ToSql],
    ) -> Result<(), Error> {
        let id_value = id.get();
        let mut params: Vec<&dyn ToSql> = vec![&id_value];
        params.extend_from_slice(values);
        let changed = self.connection.execute(
            &format!("UPDATE note SET {assignments} WHERE id = ?1 AND trashed_at IS NULL"),
            params.as_slice(),
        )?;
        if changed == 0 { Err(Error::NotFound(id)) } else { Ok(()) }
    }
}

/// Reads a row selected with [`COLUMNS`].
fn read_note(row: &Row<'_>) -> rusqlite::Result<Note> {
    let position = match (row.get(5)?, row.get(6)?, row.get(7)?) {
        (Some(monitor), Some(x), Some(y)) => Some(Position { monitor, x, y }),
        _ => None,
    };
    Ok(Note {
        id: NoteId::new(row.get(0)?),
        text: row.get(1)?,
        color: row.get_ref(2)?.as_str()?.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(error))
        })?,
        pinned: row.get(3)?,
        open: row.get(4)?,
        position,
        size: Size::new(row.get(8)?, row.get(9)?),
        created_at: Timestamp::from_millis(row.get(10)?),
        updated_at: Timestamp::from_millis(row.get(11)?),
    })
}
