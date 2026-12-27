// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::{fs, io};

use rusqlite::{Connection, TransactionBehavior};

use crate::Error;
use crate::files::{self, io_error};

/// Brings the database to the latest version, all or nothing.
///
/// An existing database is first copied next to the original. `path` is `None`
/// for a database in memory, which has nothing to back up.
pub(crate) fn migrate(
    connection: &mut Connection,
    path: Option<&Path>,
    migrations: &[&str],
) -> Result<(), Error> {
    let found = supported_version(connection, migrations)?;
    if found == migrations.len() {
        return Ok(());
    }
    if let Some(path) = path.filter(|_| found > 0) {
        back_up(connection, path, found)?;
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Exclusive)?;
    // Check again: another process may have migrated while we waited for the lock.
    let found = supported_version(&transaction, migrations)?;
    for migration in &migrations[found..] {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "user_version", migrations.len() as i64)?;
    transaction.commit()?;
    Ok(())
}

/// The version of the database, which is at most `migrations.len()`.
fn supported_version(connection: &Connection, migrations: &[&str]) -> Result<usize, Error> {
    let (found, supported) = (version(connection)?, migrations.len());
    if found > supported { Err(Error::NewerSchema { found, supported }) } else { Ok(found) }
}

fn version(connection: &Connection) -> Result<usize, Error> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    // Puntina never writes a negative version: treat it as unknown, so unsupported.
    Ok(usize::try_from(version).unwrap_or(usize::MAX))
}

/// Path of the copy made before leaving `version`.
pub(crate) fn backup_path(database: &Path, version: usize) -> PathBuf {
    database.with_extension(format!("v{version}.backup.db"))
}

fn back_up(connection: &Connection, database: &Path, version: usize) -> Result<(), Error> {
    let backup = backup_path(database, version);
    // Written under another name first, so that a backup is never half done.
    let partial = backup.with_extension("partial");
    if partial.exists() {
        fs::remove_file(&partial).map_err(io_error(&partial))?;
    }
    // SQLite accepts an empty file: creating it here makes it private from the start.
    files::prepare(&partial)?;
    let name = partial.to_str().ok_or_else(|| {
        io_error(&partial)(io::Error::new(io::ErrorKind::InvalidInput, "the path is not UTF-8"))
    })?;
    connection.execute("VACUUM INTO ?1", [name])?;
    fs::rename(&partial, &backup).map_err(io_error(&backup))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use tempfile::TempDir;

    use super::*;

    const V1: &str = "CREATE TABLE t (a TEXT); INSERT INTO t VALUES ('kept');";
    const V2: &str = "ALTER TABLE t ADD COLUMN b TEXT DEFAULT 'new';";
    const BROKEN: &str = "DROP TABLE t; CREATE TABLE oops (";

    fn database() -> (TempDir, PathBuf, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.db");
        let connection = Connection::open(&path).unwrap();
        (dir, path, connection)
    }

    fn value(connection: &Connection) -> String {
        connection.query_row("SELECT a FROM t", [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn a_new_database_needs_no_backup() {
        let (_dir, path, mut connection) = database();
        migrate(&mut connection, Some(&path), &[V1, V2]).unwrap();
        assert_eq!(version(&connection).unwrap(), 2);
        assert!(!backup_path(&path, 0).exists());
    }

    #[test]
    fn an_existing_database_is_backed_up_before_migrating() {
        let (_dir, path, mut connection) = database();
        migrate(&mut connection, Some(&path), &[V1]).unwrap();
        migrate(&mut connection, Some(&path), &[V1, V2]).unwrap();
        assert_eq!(version(&connection).unwrap(), 2);

        let backup = backup_path(&path, 1);
        assert_eq!(fs::metadata(&backup).unwrap().permissions().mode() & 0o777, 0o600);
        let backup = Connection::open(backup).unwrap();
        assert_eq!(version(&backup).unwrap(), 1);
        assert_eq!(value(&backup), "kept");
    }

    #[test]
    fn a_failed_migration_changes_nothing() {
        let (_dir, path, mut connection) = database();
        migrate(&mut connection, Some(&path), &[V1]).unwrap();
        assert!(migrate(&mut connection, Some(&path), &[V1, V2, BROKEN]).is_err());
        assert_eq!(version(&connection).unwrap(), 1);
        assert_eq!(value(&connection), "kept");

        // Trying again replaces the previous backup.
        migrate(&mut connection, Some(&path), &[V1, V2]).unwrap();
        assert_eq!(version(&connection).unwrap(), 2);
    }

    #[test]
    fn a_newer_database_is_refused() {
        let (_dir, path, mut connection) = database();
        migrate(&mut connection, Some(&path), &[V1, V2]).unwrap();
        assert!(matches!(
            migrate(&mut connection, Some(&path), &[V1]),
            Err(Error::NewerSchema { found: 2, supported: 1 })
        ));
        assert_eq!(value(&connection), "kept");
    }
}
