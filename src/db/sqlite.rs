use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Row};

use super::{DbError, Session, SessionRepository, DEFAULT_BREAK_MINUTES, DEFAULT_SESSION_MINUTES};

/// SQLite-backed implementation of [`SessionRepository`].
pub struct SqliteDatabase {
    conn: Connection,
}

impl SqliteDatabase {
    /// Opens (or creates) a SQLite database at `path` and ensures the schema is up to date.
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
            &format!(
                "CREATE TABLE IF NOT EXISTS sessions (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL UNIQUE,
                    completed_count INTEGER NOT NULL DEFAULT 0,
                    session_minutes INTEGER NOT NULL DEFAULT {DEFAULT_SESSION_MINUTES},
                    break_minutes INTEGER NOT NULL DEFAULT {DEFAULT_BREAK_MINUTES}
                )"
            ),
            [],
        )?;

        Self::migrate_columns(&conn)?;
        Ok(Self { conn })
    }

    fn migrate_columns(conn: &Connection) -> Result<(), DbError> {
        let mut stmt = conn.prepare("PRAGMA table_info(sessions)")?;
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;

        if !columns.iter().any(|c| c == "session_minutes") {
            conn.execute(
                &format!(
                    "ALTER TABLE sessions ADD COLUMN session_minutes INTEGER NOT NULL DEFAULT {DEFAULT_SESSION_MINUTES}"
                ),
                [],
            )?;
        }

        if !columns.iter().any(|c| c == "break_minutes") {
            conn.execute(
                &format!(
                    "ALTER TABLE sessions ADD COLUMN break_minutes INTEGER NOT NULL DEFAULT {DEFAULT_BREAK_MINUTES}"
                ),
                [],
            )?;
        }

        Ok(())
    }

    fn row_to_session(row: &Row<'_>) -> rusqlite::Result<Session> {
        Ok(Session {
            id: row.get(0)?,
            name: row.get(1)?,
            completed_count: row.get(2)?,
            session_minutes: row.get::<_, i64>(3)?.max(1) as u64,
            break_minutes: row.get::<_, i64>(4)?.max(1) as u64,
        })
    }

    fn validate_durations(session_minutes: u64, break_minutes: u64) -> Result<(), DbError> {
        if session_minutes == 0 || break_minutes == 0 {
            return Err(DbError::InvalidDuration);
        }
        Ok(())
    }
}

impl SessionRepository for SqliteDatabase {
    fn list_sessions(&self) -> Result<Vec<Session>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, completed_count, session_minutes, break_minutes
             FROM sessions
             ORDER BY name",
        )?;

        let sessions = stmt
            .query_map([], Self::row_to_session)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(sessions)
    }

    fn create_session(
        &self,
        name: &str,
        session_minutes: u64,
        break_minutes: u64,
    ) -> Result<Session, DbError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(DbError::EmptySessionName);
        }
        Self::validate_durations(session_minutes, break_minutes)?;

        let session_i64 = i64::try_from(session_minutes).map_err(|_| DbError::InvalidDuration)?;
        let break_i64 = i64::try_from(break_minutes).map_err(|_| DbError::InvalidDuration)?;

        match self.conn.execute(
            "INSERT INTO sessions (name, completed_count, session_minutes, break_minutes)
             VALUES (?1, 0, ?2, ?3)",
            params![trimmed, session_i64, break_i64],
        ) {
            Ok(_) => Ok(Session {
                id: self.conn.last_insert_rowid(),
                name: trimmed.to_owned(),
                completed_count: 0,
                session_minutes,
                break_minutes,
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
        let mut stmt = self.conn.prepare(
            "SELECT id, name, completed_count, session_minutes, break_minutes
             FROM sessions
             WHERE name = ?1",
        )?;

        let session = stmt
            .query_row([name.trim()], Self::row_to_session)
            .optional()?;

        Ok(session)
    }

    fn update_session_times(
        &self,
        session_id: i64,
        session_minutes: u64,
        break_minutes: u64,
    ) -> Result<(), DbError> {
        Self::validate_durations(session_minutes, break_minutes)?;

        let session_i64 = i64::try_from(session_minutes).map_err(|_| DbError::InvalidDuration)?;
        let break_i64 = i64::try_from(break_minutes).map_err(|_| DbError::InvalidDuration)?;

        let affected = self.conn.execute(
            "UPDATE sessions SET session_minutes = ?1, break_minutes = ?2 WHERE id = ?3",
            params![session_i64, break_i64, session_id],
        )?;

        if affected == 0 {
            return Err(DbError::SessionNotFound(session_id));
        }

        Ok(())
    }

    fn delete_session(&self, session_id: i64) -> Result<(), DbError> {
        let affected = self
            .conn
            .execute("DELETE FROM sessions WHERE id = ?1", [session_id])?;

        if affected == 0 {
            return Err(DbError::SessionNotFound(session_id));
        }

        Ok(())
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
    fn create_and_fetch_session_with_custom_times() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        let created = db
            .create_session("rust-study", 50, 10)
            .expect("should create");

        assert_eq!(created.name, "rust-study");
        assert_eq!(created.completed_count, 0);
        assert_eq!(created.session_minutes, 50);
        assert_eq!(created.break_minutes, 10);

        let fetched = db
            .get_session_by_name("rust-study")
            .expect("query should succeed")
            .expect("session should exist");
        assert_eq!(fetched, created);
    }

    #[test]
    fn migrates_legacy_schema_without_duration_columns() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute(
            "CREATE TABLE sessions (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                completed_count INTEGER NOT NULL DEFAULT 0
            )",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sessions (name, completed_count) VALUES ('legacy', 4)",
            [],
        )
        .unwrap();

        let db = SqliteDatabase::from_connection(conn).unwrap();
        let legacy = db.get_session_by_name("legacy").unwrap().unwrap();
        assert_eq!(legacy.completed_count, 4);
        assert_eq!(legacy.session_minutes, DEFAULT_SESSION_MINUTES);
        assert_eq!(legacy.break_minutes, DEFAULT_BREAK_MINUTES);
    }

    #[test]
    fn update_and_delete_session() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("work", 25, 5).unwrap();

        db.update_session_times(session.id, 45, 15).unwrap();
        let updated = db.get_session_by_name("work").unwrap().unwrap();
        assert_eq!(updated.session_minutes, 45);
        assert_eq!(updated.break_minutes, 15);

        db.delete_session(session.id).unwrap();
        assert!(db.get_session_by_name("work").unwrap().is_none());
        assert!(matches!(
            db.delete_session(session.id).unwrap_err(),
            DbError::SessionNotFound(_)
        ));
    }

    #[test]
    fn list_sessions_is_sorted_by_name() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        db.create_session("zebra", 25, 5).unwrap();
        db.create_session("alpha", 30, 10).unwrap();

        let names: Vec<String> = db
            .list_sessions()
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, vec!["alpha", "zebra"]);
    }

    #[test]
    fn duplicate_and_invalid_inputs_return_errors() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        db.create_session("work", 25, 5).unwrap();

        assert!(matches!(
            db.create_session("work", 25, 5).unwrap_err(),
            DbError::DuplicateSession(name) if name == "work"
        ));
        assert!(matches!(
            db.create_session("   ", 25, 5).unwrap_err(),
            DbError::EmptySessionName
        ));
        assert!(matches!(
            db.create_session("zero", 0, 5).unwrap_err(),
            DbError::InvalidDuration
        ));
    }

    #[test]
    fn increment_completed_count_updates_and_validates_id() {
        let db = SqliteDatabase::open_in_memory().expect("in-memory db should open");
        let session = db.create_session("deep-work", 25, 5).unwrap();

        db.increment_completed_count(session.id).unwrap();
        db.increment_completed_count(session.id).unwrap();

        let updated = db.get_session_by_name("deep-work").unwrap().unwrap();
        assert_eq!(updated.completed_count, 2);

        let missing = db.increment_completed_count(9999).unwrap_err();
        assert!(matches!(missing, DbError::SessionNotFound(9999)));
    }
}
