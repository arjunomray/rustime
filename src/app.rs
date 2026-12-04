use std::error::Error;
use std::fmt;
use std::io::{self, BufRead, Write};

use clap::Parser;

use crate::config::Args;
use crate::db::{DbError, Session, SessionRepository, SqliteDatabase};
use crate::services::DiscordPresence;
use crate::tui;

const DISCORD_CLIENT_ID: &str = "1419366249745350666";

#[derive(Debug)]
pub enum AppError {
    Db(DbError),
    Io(io::Error),
    SessionNotFound(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(err) => write!(f, "{err}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::SessionNotFound(name) => write!(f, "session '{name}' was not found"),
        }
    }
}

impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Db(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::SessionNotFound(_) => None,
        }
    }
}

impl From<DbError> for AppError {
    fn from(err: DbError) -> Self {
        Self::Db(err)
    }
}

impl From<io::Error> for AppError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Outcome of resolving CLI flags before launching the TUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupAction {
    Exit,
    OpenPicker,
    OpenSession(Session),
}

pub fn run() -> Result<(), AppError> {
    let args = Args::parse();
    let db = SqliteDatabase::open_default()?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();

    let initial_session = match resolve_startup(&db, &args, &mut reader, &mut writer)? {
        StartupAction::Exit => return Ok(()),
        StartupAction::OpenPicker => None,
        StartupAction::OpenSession(session) => Some(session),
    };

    drop(reader);
    drop(writer);

    let mut discord_presence = DiscordPresence::connect(DISCORD_CLIENT_ID);
    let completed = tui::run_tui(&db, initial_session, &args, &mut discord_presence)?;

    println!("Exiting program... worked for {completed} session(s)");
    Ok(())
}

pub fn resolve_startup<R: SessionRepository>(
    repo: &R,
    args: &Args,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<StartupAction, AppError> {
    if args.list_sessions {
        list_all_sessions(repo, writer)?;
        return Ok(StartupAction::Exit);
    }

    if let Some(delete_name) = &args.delete_session {
        delete_named_session(repo, delete_name, writer)?;
        return Ok(StartupAction::Exit);
    }

    if let Some(new_session_name) = &args.new_session {
        let session = repo.create_session(
            new_session_name,
            args.default_session_minutes(),
            args.default_break_minutes(),
        )?;
        return Ok(StartupAction::OpenSession(session));
    }

    if let Some(session_title) = &args.session_title {
        return handle_specified_session(repo, args, session_title, reader, writer);
    }

    Ok(StartupAction::OpenPicker)
}

fn list_all_sessions<R: SessionRepository>(
    repo: &R,
    writer: &mut impl Write,
) -> Result<(), AppError> {
    let sessions = repo.list_sessions()?;
    if sessions.is_empty() {
        writeln!(writer, "No sessions found. Create one with --new-session")?;
        return Ok(());
    }

    writeln!(writer, "Available sessions")?;
    for (i, session) in sessions.iter().enumerate() {
        writeln!(
            writer,
            "{}. {} ({}m / {}m, completed {} times)",
            i + 1,
            session.name,
            session.session_minutes,
            session.break_minutes,
            session.completed_count
        )?;
    }

    Ok(())
}

fn delete_named_session<R: SessionRepository>(
    repo: &R,
    name: &str,
    writer: &mut impl Write,
) -> Result<(), AppError> {
    let session = repo
        .get_session_by_name(name)?
        .ok_or_else(|| AppError::SessionNotFound(name.trim().to_owned()))?;
    repo.delete_session(session.id)?;
    writeln!(writer, "Deleted session: {}", session.name)?;
    Ok(())
}

fn handle_specified_session<R: SessionRepository>(
    repo: &R,
    args: &Args,
    name: &str,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<StartupAction, AppError> {
    if let Some(session) = repo.get_session_by_name(name)? {
        return Ok(StartupAction::OpenSession(session));
    }

    let prompt = format!("Session '{name}' doesn't exist. Create it? (Y/n): ");
    if prompt_yes_no(&prompt, reader, writer)? {
        let session = repo.create_session(
            name,
            args.default_session_minutes(),
            args.default_break_minutes(),
        )?;
        Ok(StartupAction::OpenSession(session))
    } else {
        writeln!(writer, "Session creation cancelled")?;
        Ok(StartupAction::Exit)
    }
}

fn prompt_yes_no(
    prompt: &str,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> io::Result<bool> {
    loop {
        write!(writer, "{prompt}")?;
        writer.flush()?;

        let mut input = String::new();
        if reader.read_line(&mut input)? == 0 {
            return Ok(false);
        }

        match input.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" | "" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => writeln!(writer, "Invalid input.")?,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::db::SqliteDatabase;

    fn default_args() -> Args {
        Args {
            session_time: None,
            break_time: None,
            session_title: None,
            minimal_version: false,
            mute: false,
            list_sessions: false,
            new_session: None,
            delete_session: None,
        }
    }

    #[test]
    fn list_sessions_prints_empty_message_and_exits() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut args = default_args();
        args.list_sessions = true;

        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let action = resolve_startup(&db, &args, &mut input, &mut output).unwrap();

        assert_eq!(action, StartupAction::Exit);
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("No sessions found"));
    }

    #[test]
    fn new_session_flag_creates_with_custom_times_and_opens_session() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut args = default_args();
        args.new_session = Some("coding".to_owned());
        args.session_time = Some(40);
        args.break_time = Some(8);

        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let action = resolve_startup(&db, &args, &mut input, &mut output).unwrap();

        assert!(matches!(
            action,
            StartupAction::OpenSession(session)
                if session.name == "coding"
                    && session.session_minutes == 40
                    && session.break_minutes == 8
        ));
    }

    #[test]
    fn delete_session_flag_removes_existing_session() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        db.create_session("temp", 25, 5).unwrap();

        let mut args = default_args();
        args.delete_session = Some("temp".to_owned());

        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let action = resolve_startup(&db, &args, &mut input, &mut output).unwrap();

        assert_eq!(action, StartupAction::Exit);
        assert!(db.get_session_by_name("temp").unwrap().is_none());
    }

    #[test]
    fn specified_missing_session_can_be_cancelled() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut args = default_args();
        args.session_title = Some("reading".to_owned());

        let mut input = Cursor::new(b"n\n");
        let mut output = Vec::new();
        let action = resolve_startup(&db, &args, &mut input, &mut output).unwrap();

        assert_eq!(action, StartupAction::Exit);
        assert!(db.get_session_by_name("reading").unwrap().is_none());
    }

    #[test]
    fn default_args_open_tui_picker() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let args = default_args();

        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let action = resolve_startup(&db, &args, &mut input, &mut output).unwrap();

        assert_eq!(action, StartupAction::OpenPicker);
    }
}
