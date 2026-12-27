// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(missing_docs, clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use puntina_core::{Color, NoteId, Position, Size, Timestamp};
use puntina_store::{Error, Store};

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millis(millis)
}

fn note_with(store: &Store, text: &str, now: i64) -> NoteId {
    let id = store.create(Color::Yellow, true, at(now)).unwrap().id;
    store.set_text(id, text, at(now)).unwrap();
    id
}

fn found(store: &Store, query: &str) -> Vec<NoteId> {
    store.search(query).unwrap().into_iter().map(|note| note.id).collect()
}

#[test]
fn a_new_note_is_empty_and_open() {
    let store = Store::open_in_memory().unwrap();
    let note = store.create(Color::Pink, true, at(7)).unwrap();
    assert_eq!(note.text, "");
    assert_eq!(note.color, Color::Pink);
    assert!(note.pinned && note.open);
    assert!(!store.create(Color::Pink, false, at(7)).unwrap().pinned);
    assert_eq!(note.position, None);
    assert_eq!(note.size, Size::default());
    assert_eq!((note.created_at, note.updated_at), (at(7), at(7)));
}

#[test]
fn everything_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("puntina/notes.db");
    let store = Store::open(&path).unwrap();
    let id = note_with(&store, "Perché no? 🎉\nseconda riga", 1);
    store.set_color(id, Color::Blue, at(2)).unwrap();
    store.set_pinned(id, false).unwrap();
    store.set_open(id, false).unwrap();
    let position = Position { monitor: "ACME:24:1@DP-1".to_owned(), x: -20, y: 40 };
    store.set_position(id, &position).unwrap();
    store.set_size(id, Size::new(400, 300)).unwrap();
    let saved = store.get(id).unwrap();
    drop(store);

    let note = Store::open(&path).unwrap().get(id).unwrap();
    assert_eq!(note, saved);
    assert_eq!(note.text, "Perché no? 🎉\nseconda riga");
    assert_eq!(note.color, Color::Blue);
    assert!(!note.pinned && !note.open);
    assert_eq!(note.position, Some(position));
    assert_eq!(note.size, Size::new(400, 300));
}

#[test]
fn only_edits_change_the_order_of_the_list() {
    let store = Store::open_in_memory().unwrap();
    let first = note_with(&store, "first", 1);
    let second = note_with(&store, "second", 2);
    let order = || store.list().unwrap().iter().map(|note| note.id).collect::<Vec<_>>();

    store.set_position(first, &Position { monitor: String::new(), x: 1, y: 1 }).unwrap();
    store.set_size(first, Size::new(500, 500)).unwrap();
    store.set_pinned(first, false).unwrap();
    assert_eq!(order(), [second, first]);

    store.set_text(first, "edited", at(3)).unwrap();
    assert_eq!(order(), [first, second]);
}

#[test]
fn search_ignores_case_and_accents_and_matches_prefixes() {
    let store = Store::open_in_memory().unwrap();
    let coffee = note_with(&store, "Comprare il CAFFÈ", 1);
    let call = note_with(&store, "Chiamare l'idraulico per il caffè", 2);

    assert_eq!(found(&store, "caffe").len(), 2);
    assert_eq!(found(&store, "compr caff"), [coffee]);
    assert_eq!(found(&store, "l'idraul"), [call]);
    assert!(found(&store, "affè").is_empty());
    assert!(found(&store, "").is_empty());
}

#[test]
fn search_never_fails_on_what_the_user_types() {
    let store = Store::open_in_memory().unwrap();
    note_with(&store, "testo", 1);
    for query in ["\"", "*", "a AND", "NOT", "NEAR(", "text:x", "^a", "🎉", "a\0b", "²", "日本"]
    {
        store.search(query).unwrap_or_else(|error| panic!("{query:?}: {error:?}"));
    }
}

#[test]
fn search_follows_edits() {
    let store = Store::open_in_memory().unwrap();
    let id = note_with(&store, "latte", 1);
    store.set_text(id, "pane", at(2)).unwrap();
    assert!(found(&store, "latte").is_empty());
    assert_eq!(found(&store, "pane"), [id]);
}

#[test]
fn a_trashed_note_is_hidden_until_it_is_restored() {
    let store = Store::open_in_memory().unwrap();
    let id = note_with(&store, "latte", 1);
    let before = store.get(id).unwrap();
    store.trash(id, at(5)).unwrap();

    assert!(store.list().unwrap().is_empty());
    assert!(found(&store, "latte").is_empty());
    assert!(matches!(store.get(id), Err(Error::NotFound(missing)) if missing == id));
    assert!(matches!(store.set_text(id, "x", at(6)), Err(Error::NotFound(_))));
    assert!(matches!(store.trash(id, at(6)), Err(Error::NotFound(_))));

    assert_eq!(store.restore(id).unwrap(), before);
    assert_eq!(found(&store, "latte"), [id]);
    assert!(matches!(store.restore(id), Err(Error::NotFound(_))));
}

#[test]
fn purging_deletes_only_old_trash_and_never_reuses_identifiers() {
    let store = Store::open_in_memory().unwrap();
    let kept = note_with(&store, "kept", 1);
    let recent = note_with(&store, "recent", 1);
    let old = note_with(&store, "old", 1);
    store.trash(old, at(10)).unwrap();
    store.trash(recent, at(20)).unwrap();

    assert_eq!(store.purge_trashed_before(at(20)).unwrap(), 1);
    assert!(matches!(store.restore(old), Err(Error::NotFound(_))));
    store.restore(recent).unwrap();
    store.get(kept).unwrap();
    assert!(store.create(Color::Gray, true, at(30)).unwrap().id > old);
}

#[test]
fn the_trash_can_be_listed_and_emptied() {
    let store = Store::open_in_memory().unwrap();
    let kept = note_with(&store, "kept", 1);
    let first = note_with(&store, "first", 1);
    let second = note_with(&store, "second", 1);
    store.trash(second, at(5)).unwrap();
    store.trash(first, at(6)).unwrap();

    let trashed: Vec<_> = store.list_trashed().unwrap().iter().map(|note| note.id).collect();
    assert_eq!(trashed, [first, second]);
    assert_eq!(store.empty_trash().unwrap(), 2);
    assert!(store.list_trashed().unwrap().is_empty());
    assert_eq!(store.list().unwrap()[0].id, kept);
}

#[test]
fn only_blank_notes_can_skip_the_trash() {
    let store = Store::open_in_memory().unwrap();
    let blank = note_with(&store, " \n\t", 1);
    let written = note_with(&store, "text", 1);
    assert!(store.delete_blank(blank).unwrap());
    assert!(!store.delete_blank(written).unwrap());
    assert!(matches!(store.get(blank), Err(Error::NotFound(_))));
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn the_files_are_private() {
    let dir = tempfile::tempdir().unwrap();
    let directory = dir.path().join("puntina");
    let store = Store::open(&directory.join("notes.db")).unwrap();
    note_with(&store, "secret", 1);

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&directory), 0o700);
    let files: Vec<_> = fs::read_dir(&directory).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(files.len() >= 2, "the write-ahead log should exist: {files:?}");
    for file in files {
        assert_eq!(mode(&file), 0o600, "{}", file.display());
    }
}

#[test]
fn a_file_that_is_not_a_database_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.db");
    let content = "not a database, but maybe important ".repeat(50);
    fs::write(&path, &content).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Sqlite(_))));
    assert_eq!(fs::read_to_string(&path).unwrap(), content);
}

#[test]
fn two_connections_see_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.db");
    let (one, two) = (Store::open(&path).unwrap(), Store::open(&path).unwrap());
    let id = note_with(&one, "shared", 1);
    assert_eq!(two.get(id).unwrap().text, "shared");
}
