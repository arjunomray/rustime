pub mod error;
pub mod sqlite;

pub use error::DbError;
pub use sqlite::SqliteDatabase;

/// Domain model representing a persisted Pomodoro session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: i64,
    pub name: String,
    pub completed_count: u32,
}

/// Persistence interface for Pomodoro sessions.
pub trait SessionRepository {
    fn list_sessions(&self) -> Result<Vec<Session>, DbError>;
    fn create_session(&self, name: &str) -> Result<Session, DbError>;
    fn get_session_by_name(&self, name: &str) -> Result<Option<Session>, DbError>;
    fn increment_completed_count(&self, session_id: i64) -> Result<(), DbError>;
}
