pub mod state;
pub mod view;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::config::Args;
use crate::db::{Session, SessionRepository};
use crate::services::{notify_completion, DiscordPresence, SessionType};

use self::state::{TuiAction, TuiState};

const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// RAII wrapper ensuring `ratatui::restore()` always runs when leaving TUI mode.
struct TerminalSession {
    terminal: DefaultTerminal,
}

impl TerminalSession {
    fn enter() -> Self {
        Self {
            terminal: ratatui::init(),
        }
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

pub fn run_tui<R: SessionRepository>(
    repo: &R,
    initial_session: Option<Session>,
    args: &Args,
    discord_presence: &mut DiscordPresence,
) -> io::Result<u32> {
    let mut state = match initial_session {
        Some(session) => {
            let _ = discord_presence.update_activity(&session.name, "Getting ready to work");
            TuiState::with_session(
                session,
                args.session_duration(),
                args.break_duration(),
                args.minimal_version,
                discord_presence.is_connected(),
            )
        }
        None => {
            let sessions = repo.list_sessions().map_err(io::Error::other)?;
            TuiState::with_picker(
                sessions,
                args.session_duration(),
                args.break_duration(),
                args.minimal_version,
                discord_presence.is_connected(),
            )
        }
    };

    let mut session = TerminalSession::enter();
    let mut last_tick = Instant::now();

    while !state.should_quit {
        session.terminal.draw(|frame| view::render(frame, &state))?;

        if event::poll(POLL_INTERVAL)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match state.handle_key(key, repo) {
                        TuiAction::SessionSelected(name) => {
                            let _ =
                                discord_presence.update_activity(&name, "Getting ready to work");
                            last_tick = Instant::now();
                        }
                        TuiAction::PhaseStarted(phase) => {
                            if let Some(active) = state.active_session() {
                                let details = match phase {
                                    SessionType::Session => "Focusing",
                                    SessionType::Break => "Taking a break",
                                };
                                let _ = discord_presence.update_activity(&active.name, details);
                            }
                            last_tick = Instant::now();
                        }
                        TuiAction::Quit | TuiAction::None => {}
                    }
                }
            }
        }

        let now = Instant::now();
        let elapsed = now.saturating_duration_since(last_tick);
        last_tick = now;

        if let Some(completed_phase) = state.tick(elapsed, repo) {
            if let Err(err) = notify_completion(completed_phase) {
                state.status_message = Some(format!("Notification failed: {err}"));
            }
        }
    }

    Ok(state.completed_this_run())
}
