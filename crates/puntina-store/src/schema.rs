// SPDX-License-Identifier: GPL-3.0-or-later
//! Database schema, one migration per version.

/// `MIGRATIONS[n]` takes the database from version `n` to version `n + 1`.
///
/// Never edit a migration that has been released: add a new one.
pub(crate) const MIGRATIONS: &[&str] = &[
    // Version 1. AUTOINCREMENT guarantees that identifiers are never reused.
    "
    CREATE TABLE note (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        text       TEXT    NOT NULL,
        color      TEXT    NOT NULL,
        pinned     INTEGER NOT NULL CHECK (pinned IN (0, 1)),
        open       INTEGER NOT NULL CHECK (open IN (0, 1)),
        monitor    TEXT,
        x          INTEGER,
        y          INTEGER,
        width      INTEGER NOT NULL,
        height     INTEGER NOT NULL,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        trashed_at INTEGER,
        CHECK ((monitor IS NULL) = (x IS NULL) AND (x IS NULL) = (y IS NULL))
    ) STRICT;

    CREATE VIRTUAL TABLE note_search USING fts5 (
        text,
        content = 'note',
        content_rowid = 'id',
        tokenize = 'unicode61 remove_diacritics 2'
    );

    CREATE TRIGGER note_search_insert AFTER INSERT ON note BEGIN
        INSERT INTO note_search (rowid, text) VALUES (new.id, new.text);
    END;
    CREATE TRIGGER note_search_delete AFTER DELETE ON note BEGIN
        INSERT INTO note_search (note_search, rowid, text)
        VALUES ('delete', old.id, old.text);
    END;
    CREATE TRIGGER note_search_update AFTER UPDATE OF text ON note BEGIN
        INSERT INTO note_search (note_search, rowid, text)
        VALUES ('delete', old.id, old.text);
        INSERT INTO note_search (rowid, text) VALUES (new.id, new.text);
    END;
    ",
];
