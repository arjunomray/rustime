use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::db::{Session, SessionRepository};
use crate::services::{SessionType, Timer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhaseState {
    PromptStartSession,
    Running,
    PromptStartBreak,
}

#[derive(Debug, Clone)]
pub struct PickerState {
    pub sessions: Vec<Session>,
    pub selected: usize,
    pub creating: bool,
    pub new_name: String,
}

impl PickerState {
    pub fn new(sessions: Vec<Session>) -> Self {
        let creating = sessions.is_empty();
        Self {
            sessions,
            selected: 0,
            creating,
            new_name: String::new(),
        }
    }

    fn move_up(&mut self) {
        if self.sessions.is_empty() {
            return;
        }
        self.selected = if self.selected == 0 {
            self.sessions.len() - 1
        } else {
            self.selected - 1
        };
    }

    fn move_down(&mut self) {
        if self.sessions.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.sessions.len();
    }
}

#[derive(Debug, Clone)]
pub struct TimerScreenState {
    pub session: Session,
    pub timer: Timer,
    pub phase_state: PhaseState,
}

#[derive(Debug, Clone)]
pub enum Screen {
    SessionPicker(PickerState),
    Timer(TimerScreenState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiAction {
    None,
    Quit,
    SessionSelected(String),
    PhaseStarted(SessionType),
}

pub struct TuiState {
    pub screen: Screen,
    pub is_minimal: bool,
    pub discord_connected: bool,
    pub status_message: Option<String>,
    pub should_quit: bool,
    session_duration: Duration,
    break_duration: Duration,
}

impl TuiState {
    pub fn with_session(
        session: Session,
        session_duration: Duration,
        break_duration: Duration,
        is_minimal: bool,
        discord_connected: bool,
    ) -> Self {
        Self {
            screen: Screen::Timer(TimerScreenState {
                session,
                timer: Timer::new(session_duration, break_duration),
                phase_state: PhaseState::PromptStartSession,
            }),
            is_minimal,
            discord_connected,
            status_message: None,
            should_quit: false,
            session_duration,
            break_duration,
        }
    }

    pub fn with_picker(
        sessions: Vec<Session>,
        session_duration: Duration,
        break_duration: Duration,
        is_minimal: bool,
        discord_connected: bool,
    ) -> Self {
        Self {
            screen: Screen::SessionPicker(PickerState::new(sessions)),
            is_minimal,
            discord_connected,
            status_message: None,
            should_quit: false,
            session_duration,
            break_duration,
        }
    }

    pub fn active_session(&self) -> Option<&Session> {
        match &self.screen {
            Screen::Timer(timer_state) => Some(&timer_state.session),
            Screen::SessionPicker(_) => None,
        }
    }

    pub fn completed_this_run(&self) -> u32 {
        match &self.screen {
            Screen::Timer(timer_state) => timer_state.timer.completed_sessions(),
            Screen::SessionPicker(_) => 0,
        }
    }

    pub fn handle_key<R: SessionRepository>(&mut self, key: KeyEvent, repo: &R) -> TuiAction {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return TuiAction::Quit;
        }

        match &self.screen {
            Screen::SessionPicker(_) => self.handle_picker_key(key, repo),
            Screen::Timer(_) => self.handle_timer_key(key),
        }
    }

    pub fn tick<R: SessionRepository>(
        &mut self,
        elapsed: Duration,
        repo: &R,
    ) -> Option<SessionType> {
        let Screen::Timer(timer_state) = &mut self.screen else {
            return None;
        };

        if timer_state.phase_state != PhaseState::Running {
            return None;
        }

        if !timer_state.timer.tick(elapsed) {
            return None;
        }

        let completed_phase = timer_state.timer.phase();
        match completed_phase {
            SessionType::Session => {
                timer_state.timer.record_completed_session();
                timer_state.session.completed_count += 1;
                if let Err(err) = repo.increment_completed_count(timer_state.session.id) {
                    self.status_message = Some(format!("Failed to update session count: {err}"));
                } else {
                    self.status_message = Some("Focus session complete!".to_owned());
                }
                timer_state.phase_state = PhaseState::PromptStartBreak;
            }
            SessionType::Break => {
                self.status_message = Some("Break complete! Ready for next session.".to_owned());
                timer_state.timer.start_phase(SessionType::Session);
                timer_state.phase_state = PhaseState::PromptStartSession;
            }
        }

        Some(completed_phase)
    }

    fn handle_picker_key<R: SessionRepository>(&mut self, key: KeyEvent, repo: &R) -> TuiAction {
        let Screen::SessionPicker(picker) = &mut self.screen else {
            return TuiAction::None;
        };

        if picker.creating {
            match key.code {
                KeyCode::Esc => {
                    if picker.sessions.is_empty() {
                        self.should_quit = true;
                        return TuiAction::Quit;
                    }
                    picker.creating = false;
                    picker.new_name.clear();
                    self.status_message = None;
                }
                KeyCode::Backspace => {
                    picker.new_name.pop();
                }
                KeyCode::Char(c) => {
                    picker.new_name.push(c);
                }
                KeyCode::Enter => match repo.create_session(&picker.new_name) {
                    Ok(session) => {
                        let name = session.name.clone();
                        self.enter_timer(session);
                        return TuiAction::SessionSelected(name);
                    }
                    Err(err) => {
                        self.status_message = Some(err.to_string());
                    }
                },
                _ => {}
            }
            return TuiAction::None;
        }

        match key.code {
            KeyCode::Up | KeyCode::Char('k') => picker.move_up(),
            KeyCode::Down | KeyCode::Char('j') => picker.move_down(),
            KeyCode::Char('n') => {
                picker.creating = true;
                picker.new_name.clear();
                self.status_message = None;
            }
            KeyCode::Enter => {
                if let Some(session) = picker.sessions.get(picker.selected).cloned() {
                    let name = session.name.clone();
                    self.enter_timer(session);
                    return TuiAction::SessionSelected(name);
                }
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
                return TuiAction::Quit;
            }
            _ => {}
        }

        TuiAction::None
    }

    fn handle_timer_key(&mut self, key: KeyEvent) -> TuiAction {
        let Screen::Timer(timer_state) = &mut self.screen else {
            return TuiAction::None;
        };

        match timer_state.phase_state {
            PhaseState::PromptStartSession => match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    timer_state.timer.start_phase(SessionType::Session);
                    timer_state.phase_state = PhaseState::Running;
                    self.status_message = None;
                    TuiAction::PhaseStarted(SessionType::Session)
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('q') | KeyCode::Esc => {
                    self.should_quit = true;
                    TuiAction::Quit
                }
                _ => TuiAction::None,
            },
            PhaseState::Running => match key.code {
                KeyCode::Char(' ') | KeyCode::Char('p') => {
                    timer_state.timer.toggle_pause();
                    self.status_message = if timer_state.timer.is_paused() {
                        Some("Timer paused".to_owned())
                    } else {
                        None
                    };
                    TuiAction::None
                }
                KeyCode::Char('s') => {
                    match timer_state.timer.phase() {
                        SessionType::Session => {
                            timer_state.phase_state = PhaseState::PromptStartBreak;
                            self.status_message = Some("Skipped focus session".to_owned());
                        }
                        SessionType::Break => {
                            timer_state.timer.start_phase(SessionType::Session);
                            timer_state.phase_state = PhaseState::PromptStartSession;
                            self.status_message = Some("Skipped break".to_owned());
                        }
                    }
                    TuiAction::None
                }
                KeyCode::Char('q') | KeyCode::Esc => {
                    self.should_quit = true;
                    TuiAction::Quit
                }
                _ => TuiAction::None,
            },
            PhaseState::PromptStartBreak => match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    timer_state.timer.start_phase(SessionType::Break);
                    timer_state.phase_state = PhaseState::Running;
                    self.status_message = None;
                    TuiAction::PhaseStarted(SessionType::Break)
                }
                KeyCode::Char('s') => {
                    timer_state.timer.start_phase(SessionType::Session);
                    timer_state.phase_state = PhaseState::PromptStartSession;
                    self.status_message = Some("Skipped break".to_owned());
                    TuiAction::None
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('q') | KeyCode::Esc => {
                    self.should_quit = true;
                    TuiAction::Quit
                }
                _ => TuiAction::None,
            },
        }
    }

    fn enter_timer(&mut self, session: Session) {
        self.status_message = None;
        self.screen = Screen::Timer(TimerScreenState {
            session,
            timer: Timer::new(self.session_duration, self.break_duration),
            phase_state: PhaseState::PromptStartSession,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::SqliteDatabase;

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn picker_creates_session_and_enters_timer() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut state = TuiState::with_picker(
            Vec::new(),
            Duration::from_secs(1500),
            Duration::from_secs(300),
            false,
            false,
        );

        for c in "deep-work".chars() {
            state.handle_key(press(KeyCode::Char(c)), &db);
        }
        let action = state.handle_key(press(KeyCode::Enter), &db);

        assert_eq!(action, TuiAction::SessionSelected("deep-work".to_owned()));
        assert_eq!(
            state.active_session().map(|s| s.name.as_str()),
            Some("deep-work")
        );
        assert!(db.get_session_by_name("deep-work").unwrap().is_some());
    }

    #[test]
    fn picker_selects_existing_session_with_navigation() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let s1 = db.create_session("alpha").unwrap();
        let s2 = db.create_session("beta").unwrap();

        let mut state = TuiState::with_picker(
            vec![s1, s2],
            Duration::from_secs(1500),
            Duration::from_secs(300),
            false,
            false,
        );

        state.handle_key(press(KeyCode::Down), &db);
        let action = state.handle_key(press(KeyCode::Enter), &db);

        assert_eq!(action, TuiAction::SessionSelected("beta".to_owned()));
        assert_eq!(
            state.active_session().map(|s| s.name.as_str()),
            Some("beta")
        );
    }

    #[test]
    fn timer_completes_session_increments_db_and_transitions_to_break_prompt() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("coding").unwrap();

        let mut state = TuiState::with_session(
            session,
            Duration::from_secs(5),
            Duration::from_secs(3),
            false,
            false,
        );

        let action = state.handle_key(press(KeyCode::Enter), &db);
        assert_eq!(action, TuiAction::PhaseStarted(SessionType::Session));

        let completed = state.tick(Duration::from_secs(5), &db);
        assert_eq!(completed, Some(SessionType::Session));
        assert_eq!(state.completed_this_run(), 1);

        let persisted = db.get_session_by_name("coding").unwrap().unwrap();
        assert_eq!(persisted.completed_count, 1);

        let Screen::Timer(timer_state) = &state.screen else {
            panic!("expected timer screen");
        };
        assert_eq!(timer_state.phase_state, PhaseState::PromptStartBreak);
    }
}
