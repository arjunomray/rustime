pub mod state;
pub mod view;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;

use crate::config::Args;
use crate::db::{Session, SessionRepository};
use crate::services::{play_session_end, DiscordPresence, SessionType};

use self::state::{TuiAction, TuiConfig, TuiState};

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
    let config = TuiConfig {
        session_time_override: args.session_time,
        break_time_override: args.break_time,
        default_session_minutes: args.default_session_minutes(),
        default_break_minutes: args.default_break_minutes(),
        is_minimal: args.minimal_version,
        muted: args.mute,
        discord_connected: discord_presence.is_connected(),
    };

    let mut state = match initial_session {
        Some(session) => {
            let _ = discord_presence.update_activity(&session.name, "Getting ready to work");
            TuiState::with_session(session, config)
        }
        None => {
            let sessions = repo.list_sessions().map_err(io::Error::other)?;
            TuiState::with_picker(sessions, config)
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
                        TuiAction::ReturnedToPicker => {
                            let _ = discord_presence
                                .update_activity("Idle", "Choosing a Pomodoro session");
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
            if completed_phase == SessionType::Session && !state.muted {
                play_session_end();
            }
        }
    }

    Ok(state.completed_this_run())
}
