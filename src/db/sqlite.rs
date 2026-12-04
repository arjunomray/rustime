use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row};

use super::{DbError, Session, SessionRepository};

/// SQLite-backed implementation of [`SessionRepository`].
pub struct SqliteDatabase {
    conn: Connection,
}

impl SqliteDatabase {
    /// Opens (or creates) a SQLite database at `path` and ensures the schema exists.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;
        Self::from_connection(conn)
    }

    /// Opens the default user database (`~/.config/rustime/sessions.db`).
    pub fn open_default() -> Result<Self, DbError> {
        Self::open(default_db_path())
    }

    /// Opens an ephemeral in-memory SQLite database (useful for tests).
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn)
    }

    fn from_connection(conn: Connection) -> Result<Self, DbError> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS sessions (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                completed_count INTEGER NOT NULL DEFAULT 0
            )",
            [],
        )?;

        Ok(Self { conn })
    }

    fn row_to_session(row: &Row<'_>) -> rusqlite::Result<Session> {
        Ok(Session {
            id: row.get(0)?,
            name: row.get(1)?,
            completed_count: row.get(2)?,
        })
    }
}

impl SessionRepository for SqliteDatabase {
    fn list_sessions(&self) -> Result<Vec<Session>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, completed_count FROM sessions ORDER BY name")?;

        let sessions = stmt
            .query_map([], Self::row_to_session)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(sessions)
    }

    fn create_session(&self, name: &str) -> Result<Session, DbError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(DbError::EmptySessionName);
        }

        match self.conn.execute(
            "INSERT INTO sessions (name, completed_count) VALUES (?1, 0)",
            [trimmed],
        ) {
            Ok(_) => Ok(Session {
                id: self.conn.last_insert_rowid(),
                name: trimmed.to_owned(),
                completed_count: 0,
            }),
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == ErrorCode::ConstraintViolation =>
            {
                Err(DbError::DuplicateSession(trimmed.to_owned()))
            }
            Err(err) => Err(DbError::Sqlite(err)),
        }
    }

    fn get_session_by_name(&self, name: &str) -> Result<Option<Session>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, completed_count FROM sessions WHERE name = ?1")?;

        let session = stmt
            .query_row([name.trim()], Self::row_to_session)
            .optional()?;

        Ok(session)
    }

    fn increment_completed_count(&self, session_id: i64) -> Result<(), DbError> {
        let affected = self.conn.execute(
            "UPDATE sessions SET completed_count = completed_count + 1 WHERE id = ?1",
            [session_id],
        )?;

        if affected == 0 {
            return Err(DbError::SessionNotFound(session_id));
        }

        Ok(())
    }
}

/// Returns the default path to the SQLite database file.
pub fn default_db_path() -> PathBuf {
    match dirs::home_dir() {
        Some(home) => home.join(".config").join("rustime").join("sessions.db"),
        None => PathBuf::from(".rustime.db"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_fetch_session() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        let created = db.create_session("rust-study").expect("should create");

        assert_eq!(created.name, "rust-study");
        assert_eq!(created.completed_count, 0);

        let fetched = db
            .get_session_by_name("rust-study")
            .expect("query should succeed")
            .expect("session should exist");
        assert_eq!(fetched, created);
    }

    #[test]
    fn list_sessions_is_sorted_by_name() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        db.create_session("zebra").unwrap();
        db.create_session("alpha").unwrap();

        let names: Vec<String> = db
            .list_sessions()
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, vec!["alpha", "zebra"]);
    }

    #[test]
    fn duplicate_session_returns_error() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        db.create_session("work").unwrap();

        let err = db.create_session("work").unwrap_err();
        assert!(matches!(err, DbError::DuplicateSession(name) if name == "work"));
    }

    #[test]
    fn empty_session_name_returns_error() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        let err = db.create_session("   ").unwrap_err();
        assert!(matches!(err, DbError::EmptySessionName));
    }

    #[test]
    fn increment_completed_count_updates_and_validates_id() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        let session = db.create_session("deep-work").unwrap();

        db.increment_completed_count(session.id).unwrap();
        db.increment_completed_count(session.id).unwrap();

        let updated = db.get_session_by_name("deep-work").unwrap().unwrap();
        assert_eq!(updated.completed_count, 2);

        let missing = db.increment_completed_count(9999).unwrap_err();
        assert!(matches!(missing, DbError::SessionNotFound(9999)));
    }
}
