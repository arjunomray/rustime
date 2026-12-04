use std::error::Error;
use std::fmt;
use std::io;

#[derive(Debug)]
pub enum DbError {
    Io(io::Error),
    Sqlite(rusqlite::Error),
    EmptySessionName,
    InvalidDuration,
    DuplicateSession(String),
    SessionNotFound(i64),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Sqlite(err) => write!(f, "SQLite error: {err}"),
            Self::EmptySessionName => write!(f, "session name cannot be empty"),
            Self::InvalidDuration => write!(f, "session and break times must be at least 1 minute"),
            Self::DuplicateSession(name) => write!(f, "session '{name}' already exists"),
            Self::SessionNotFound(id) => write!(f, "session with id {id} was not found"),
        }
    }
}

impl Error for DbError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Sqlite(err) => Some(err),
            Self::EmptySessionName
            | Self::InvalidDuration
            | Self::DuplicateSession(_)
            | Self::SessionNotFound(_) => None,
        }
    }
}

impl From<io::Error> for DbError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<rusqlite::Error> for DbError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Sqlite(err)
    }
}
