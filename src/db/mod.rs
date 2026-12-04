pub mod error;
pub mod sqlite;

pub use error::DbError;
pub use sqlite::SqliteDatabase;

pub const DEFAULT_SESSION_MINUTES: u64 = 25;
pub const DEFAULT_BREAK_MINUTES: u64 = 5;

/// Domain model representing a persisted Pomodoro session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: i64,
    pub name: String,
    pub completed_count: u32,
    pub session_minutes: u64,
    pub break_minutes: u64,
}

/// Persistence interface for Pomodoro sessions.
pub trait SessionRepository {
    fn list_sessions(&self) -> Result<Vec<Session>, DbError>;
    fn create_session(
        &self,
        name: &str,
        session_minutes: u64,
        break_minutes: u64,
    ) -> Result<Session, DbError>;
    fn get_session_by_name(&self, name: &str) -> Result<Option<Session>, DbError>;
    fn update_session_times(
        &self,
        session_id: i64,
        session_minutes: u64,
        break_minutes: u64,
    ) -> Result<(), DbError>;
    fn delete_session(&self, session_id: i64) -> Result<(), DbError>;
    fn increment_completed_count(&self, session_id: i64) -> Result<(), DbError>;
}
