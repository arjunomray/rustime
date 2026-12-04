use std::error::Error;
use std::fmt;
use std::io::{self, BufRead, Write};

use clap::Parser;

use crate::config::Args;
use crate::db::{DbError, Session, SessionRepository, SqliteDatabase};
use crate::services::{Clock, DiscordPresence, SessionType};

const DISCORD_CLIENT_ID: &str = "1419366249745350666";

#[derive(Debug)]
pub enum AppError {
    Db(DbError),
    Io(io::Error),
    InvalidSelection(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(err) => write!(f, "{err}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::InvalidSelection(input) => write!(f, "invalid selection: '{input}'"),
        }
    }
}

impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Db(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::InvalidSelection(_) => None,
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

pub fn run() -> Result<(), AppError> {
    let args = Args::parse();
    let db = SqliteDatabase::open_default()?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();

    let Some(session) = resolve_session(&db, &args, &mut reader, &mut writer)? else {
        return Ok(());
    };

    let mut discord_presence = DiscordPresence::connect(DISCORD_CLIENT_ID);
    discord_presence.update_activity(&session.name, "Getting ready to work");

    let clock = Clock::new(
        session.name.clone(),
        args.session_duration(),
        args.break_duration(),
        args.minimal_version,
    );

    run_pomodoro_loop(
        &db,
        &session,
        &mut reader,
        &mut writer,
        |phase, completed| {
            let details = match phase {
                SessionType::Session => "Focusing",
                SessionType::Break => "Taking a break",
            };
            discord_presence.update_activity(&session.name, details);
            clock.countdown(phase, completed);
        },
    )?;

    Ok(())
}

pub fn resolve_session<R: SessionRepository>(
    repo: &R,
    args: &Args,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<Option<Session>, AppError> {
    if args.list_sessions {
        list_all_sessions(repo, writer)?;
        return Ok(None);
    }

    if let Some(new_session_name) = &args.new_session {
        let session = create_new_session(repo, new_session_name, writer)?;
        return Ok(Some(session));
    }

    if let Some(session_title) = &args.session_title {
        return handle_specified_session(repo, session_title, reader, writer);
    }

    handle_session_selection(repo, reader, writer)
}

pub fn run_pomodoro_loop<R: SessionRepository>(
    repo: &R,
    session: &Session,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    mut on_phase: impl FnMut(SessionType, u32),
) -> Result<u32, AppError> {
    let mut completed = 0;

    loop {
        if !prompt_yes_no("Start session? (Y/n): ", reader, writer)? {
            break;
        }

        on_phase(SessionType::Session, completed);
        completed += 1;

        if let Err(err) = repo.increment_completed_count(session.id) {
            eprintln!("Failed to update session count: {err}");
        }

        if !prompt_yes_no("Start break? (Y/n): ", reader, writer)? {
            break;
        }

        on_phase(SessionType::Break, completed);
    }

    writeln!(
        writer,
        "Exiting program... worked for {completed} session(s)"
    )?;
    Ok(completed)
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
            "{}. {} (completed {} times)",
            i + 1,
            session.name,
            session.completed_count
        )?;
    }

    Ok(())
}

fn create_new_session<R: SessionRepository>(
    repo: &R,
    name: &str,
    writer: &mut impl Write,
) -> Result<Session, AppError> {
    let session = repo.create_session(name)?;
    writeln!(writer, "Created new session: {}", session.name)?;
    Ok(session)
}

fn handle_specified_session<R: SessionRepository>(
    repo: &R,
    name: &str,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<Option<Session>, AppError> {
    if let Some(session) = repo.get_session_by_name(name)? {
        writeln!(
            writer,
            "Using existing session: {} (completed {} times)",
            session.name, session.completed_count
        )?;
        return Ok(Some(session));
    }

    let prompt = format!("Session '{name}' doesn't exist. Create it? (Y/n): ");
    if prompt_yes_no(&prompt, reader, writer)? {
        let session = create_new_session(repo, name, writer)?;
        Ok(Some(session))
    } else {
        writeln!(writer, "Session creation cancelled")?;
        Ok(None)
    }
}

fn handle_session_selection<R: SessionRepository>(
    repo: &R,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<Option<Session>, AppError> {
    let mut sessions = repo.list_sessions()?;
    if sessions.is_empty() {
        writeln!(writer, "No sessions found. Please create one:")?;
        let Some(new_name) = prompt_line("Enter session name: ", reader, writer)? else {
            return Ok(None);
        };
        let session = create_new_session(repo, &new_name, writer)?;
        return Ok(Some(session));
    }

    writeln!(writer, "Select a session or enter n to create a new one:")?;
    for (i, session) in sessions.iter().enumerate() {
        writeln!(
            writer,
            "{}. {} (completed {} times)",
            i + 1,
            session.name,
            session.completed_count
        )?;
    }

    let Some(selection) = prompt_line("Selection: ", reader, writer)? else {
        return Ok(None);
    };

    if selection.eq_ignore_ascii_case("n") {
        let Some(new_name) = prompt_line("Enter new session name: ", reader, writer)? else {
            return Ok(None);
        };
        let session = create_new_session(repo, &new_name, writer)?;
        return Ok(Some(session));
    }

    let index = selection
        .parse::<usize>()
        .map_err(|_| AppError::InvalidSelection(selection.clone()))?;

    if index == 0 || index > sessions.len() {
        return Err(AppError::InvalidSelection(selection));
    }

    Ok(Some(sessions.swap_remove(index - 1)))
}

fn prompt_line(
    prompt: &str,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> io::Result<Option<String>> {
    write!(writer, "{prompt}")?;
    writer.flush()?;

    let mut input = String::new();
    let bytes = reader.read_line(&mut input)?;
    if bytes == 0 {
        return Ok(None);
    }

    Ok(Some(input.trim().to_owned()))
}

fn prompt_yes_no(
    prompt: &str,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> io::Result<bool> {
    loop {
        let Some(answer) = prompt_line(prompt, reader, writer)? else {
            return Ok(false);
        };

        match answer.to_ascii_lowercase().as_str() {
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
            session_time: 25,
            break_time: 5,
            session_title: None,
            minimal_version: false,
            list_sessions: false,
            new_session: None,
        }
    }

    #[test]
    fn list_sessions_prints_empty_message_and_returns_none() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut args = default_args();
        args.list_sessions = true;

        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let result = resolve_session(&db, &args, &mut input, &mut output).unwrap();

        assert!(result.is_none());
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("No sessions found"));
    }

    #[test]
    fn new_session_flag_creates_and_returns_session() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut args = default_args();
        args.new_session = Some("coding".to_owned());

        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let session = resolve_session(&db, &args, &mut input, &mut output)
            .unwrap()
            .expect("session should be returned");

        assert_eq!(session.name, "coding");
        assert_eq!(session.completed_count, 0);
    }

    #[test]
    fn specified_missing_session_can_be_cancelled() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut args = default_args();
        args.session_title = Some("reading".to_owned());

        let mut input = Cursor::new(b"n\n");
        let mut output = Vec::new();
        let result = resolve_session(&db, &args, &mut input, &mut output).unwrap();

        assert!(result.is_none());
        assert!(db.get_session_by_name("reading").unwrap().is_none());
    }

    #[test]
    fn interactive_selection_picks_existing_session() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        db.create_session("alpha").unwrap();
        db.create_session("beta").unwrap();

        let args = default_args();
        let mut input = Cursor::new(b"2\n");
        let mut output = Vec::new();
        let session = resolve_session(&db, &args, &mut input, &mut output)
            .unwrap()
            .expect("session should be selected");

        assert_eq!(session.name, "beta");
    }

    #[test]
    fn interactive_selection_invalid_index_returns_error() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        db.create_session("alpha").unwrap();

        let args = default_args();
        let mut input = Cursor::new(b"5\n");
        let mut output = Vec::new();
        let err = resolve_session(&db, &args, &mut input, &mut output).unwrap_err();

        assert!(matches!(err, AppError::InvalidSelection(s) if s == "5"));
    }

    #[test]
    fn pomodoro_loop_increments_db_count_and_tracks_phases() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("writing").unwrap();

        // Start session (Enter), start break (y), start session (y), decline break (n)
        let mut input = Cursor::new(b"\ny\ny\nn\n");
        let mut output = Vec::new();
        let mut phases = Vec::new();

        let completed =
            run_pomodoro_loop(&db, &session, &mut input, &mut output, |phase, count| {
                phases.push((phase, count));
            })
            .unwrap();

        assert_eq!(completed, 2);
        assert_eq!(
            phases,
            vec![
                (SessionType::Session, 0),
                (SessionType::Break, 1),
                (SessionType::Session, 1),
            ]
        );

        let persisted = db.get_session_by_name("writing").unwrap().unwrap();
        assert_eq!(persisted.completed_count, 2);
    }
}
