use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::db::{Session, SessionRepository, DEFAULT_BREAK_MINUTES, DEFAULT_SESSION_MINUTES};
use crate::services::{SessionType, Timer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhaseState {
    PromptStartSession,
    Running,
    PromptStartBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormField {
    Name,
    SessionMinutes,
    BreakMinutes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionForm {
    pub editing_id: Option<i64>,
    pub name: String,
    pub session_minutes: String,
    pub break_minutes: String,
    pub active_field: FormField,
}

impl SessionForm {
    pub fn new_session(default_session_minutes: u64, default_break_minutes: u64) -> Self {
        Self {
            editing_id: None,
            name: String::new(),
            session_minutes: default_session_minutes.to_string(),
            break_minutes: default_break_minutes.to_string(),
            active_field: FormField::Name,
        }
    }

    pub fn edit_session(session: &Session) -> Self {
        Self {
            editing_id: Some(session.id),
            name: session.name.clone(),
            session_minutes: session.session_minutes.to_string(),
            break_minutes: session.break_minutes.to_string(),
            active_field: FormField::SessionMinutes,
        }
    }

    pub fn next_field(&mut self) {
        self.active_field = match (self.editing_id.is_some(), self.active_field) {
            (false, FormField::Name) => FormField::SessionMinutes,
            (false, FormField::SessionMinutes) => FormField::BreakMinutes,
            (false, FormField::BreakMinutes) => FormField::Name,
            (true, FormField::SessionMinutes) => FormField::BreakMinutes,
            (true, FormField::BreakMinutes | FormField::Name) => FormField::SessionMinutes,
        };
    }

    pub fn prev_field(&mut self) {
        self.active_field = match (self.editing_id.is_some(), self.active_field) {
            (false, FormField::Name) => FormField::BreakMinutes,
            (false, FormField::SessionMinutes) => FormField::Name,
            (false, FormField::BreakMinutes) => FormField::SessionMinutes,
            (true, FormField::SessionMinutes) => FormField::BreakMinutes,
            (true, FormField::BreakMinutes | FormField::Name) => FormField::SessionMinutes,
        };
    }

    fn active_buffer_mut(&mut self) -> &mut String {
        match self.active_field {
            FormField::Name => &mut self.name,
            FormField::SessionMinutes => &mut self.session_minutes,
            FormField::BreakMinutes => &mut self.break_minutes,
        }
    }

    fn parse_durations(&self) -> Result<(u64, u64), &'static str> {
        let session_mins = self
            .session_minutes
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|&v| v > 0)
            .ok_or("Session time must be a positive number of minutes")?;
        let break_mins = self
            .break_minutes
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|&v| v > 0)
            .ok_or("Break time must be a positive number of minutes")?;
        Ok((session_mins, break_mins))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerMode {
    Browse,
    Form(SessionForm),
    ConfirmDelete { id: i64, name: String },
}

#[derive(Debug, Clone)]
pub struct PickerState {
    pub sessions: Vec<Session>,
    pub selected: usize,
    pub mode: PickerMode,
}

impl PickerState {
    pub fn new(
        sessions: Vec<Session>,
        default_session_minutes: u64,
        default_break_minutes: u64,
    ) -> Self {
        let mode = if sessions.is_empty() {
            PickerMode::Form(SessionForm::new_session(
                default_session_minutes,
                default_break_minutes,
            ))
        } else {
            PickerMode::Browse
        };
        Self {
            sessions,
            selected: 0,
            mode,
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

    fn reload_sessions<R: SessionRepository>(
        &mut self,
        repo: &R,
        focus_id: Option<i64>,
    ) -> Result<(), String> {
        self.sessions = repo.list_sessions().map_err(|e| e.to_string())?;
        if self.sessions.is_empty() {
            self.selected = 0;
        } else if let Some(id) = focus_id {
            self.selected = self
                .sessions
                .iter()
                .position(|s| s.id == id)
                .unwrap_or_else(|| self.selected.min(self.sessions.len() - 1));
        } else {
            self.selected = self.selected.min(self.sessions.len() - 1);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingConfirm {
    BackToPicker,
    QuitApp,
}

#[derive(Debug, Clone)]
pub struct TimerScreenState {
    pub session: Session,
    pub timer: Timer,
    pub phase_state: PhaseState,
    pub pending_confirm: Option<PendingConfirm>,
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
    ReturnedToPicker,
}

#[derive(Debug, Clone)]
pub struct TuiConfig {
    pub session_time_override: Option<u64>,
    pub break_time_override: Option<u64>,
    pub default_session_minutes: u64,
    pub default_break_minutes: u64,
    pub is_minimal: bool,
    pub muted: bool,
    pub discord_connected: bool,
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            session_time_override: None,
            break_time_override: None,
            default_session_minutes: DEFAULT_SESSION_MINUTES,
            default_break_minutes: DEFAULT_BREAK_MINUTES,
            is_minimal: false,
            muted: false,
            discord_connected: false,
        }
    }
}

pub struct TuiState {
    pub screen: Screen,
    pub is_minimal: bool,
    pub muted: bool,
    pub discord_connected: bool,
    pub status_message: Option<String>,
    pub should_quit: bool,
    default_session_minutes: u64,
    default_break_minutes: u64,
    session_time_override: Option<u64>,
    break_time_override: Option<u64>,
    total_completed: u32,
}

impl TuiState {
    pub fn with_session(session: Session, config: TuiConfig) -> Self {
        let mut state = Self::with_picker(Vec::new(), config);
        state.enter_timer(session);
        state
    }

    pub fn with_picker(sessions: Vec<Session>, config: TuiConfig) -> Self {
        Self {
            screen: Screen::SessionPicker(PickerState::new(
                sessions,
                config.default_session_minutes,
                config.default_break_minutes,
            )),
            is_minimal: config.is_minimal,
            muted: config.muted,
            discord_connected: config.discord_connected,
            status_message: None,
            should_quit: false,
            default_session_minutes: config.default_session_minutes,
            default_break_minutes: config.default_break_minutes,
            session_time_override: config.session_time_override,
            break_time_override: config.break_time_override,
            total_completed: 0,
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.status_message = Some(if self.muted {
            "Sound muted".to_owned()
        } else {
            "Sound unmuted".to_owned()
        });
    }

    pub fn active_session(&self) -> Option<&Session> {
        match &self.screen {
            Screen::Timer(timer_state) => Some(&timer_state.session),
            Screen::SessionPicker(_) => None,
        }
    }

    pub fn completed_this_run(&self) -> u32 {
        self.total_completed
    }

    pub fn handle_key<R: SessionRepository>(&mut self, key: KeyEvent, repo: &R) -> TuiAction {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return TuiAction::Quit;
        }

        match &self.screen {
            Screen::SessionPicker(_) => self.handle_picker_key(key, repo),
            Screen::Timer(_) => self.handle_timer_key(key, repo),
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

        timer_state.pending_confirm = None;
        let completed_phase = timer_state.timer.phase();
        match completed_phase {
            SessionType::Session => {
                timer_state.timer.record_completed_session();
                self.total_completed += 1;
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

        match &mut picker.mode {
            PickerMode::Form(_) => self.handle_picker_form_key(key, repo),
            PickerMode::ConfirmDelete { .. } => self.handle_picker_delete_key(key, repo),
            PickerMode::Browse => match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    picker.move_up();
                    TuiAction::None
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    picker.move_down();
                    TuiAction::None
                }
                KeyCode::Char('n') => {
                    picker.mode = PickerMode::Form(SessionForm::new_session(
                        self.default_session_minutes,
                        self.default_break_minutes,
                    ));
                    self.status_message = None;
                    TuiAction::None
                }
                KeyCode::Char('e') => {
                    if let Some(session) = picker.sessions.get(picker.selected) {
                        picker.mode = PickerMode::Form(SessionForm::edit_session(session));
                        self.status_message = None;
                    }
                    TuiAction::None
                }
                KeyCode::Char('d') => {
                    if let Some(session) = picker.sessions.get(picker.selected) {
                        picker.mode = PickerMode::ConfirmDelete {
                            id: session.id,
                            name: session.name.clone(),
                        };
                        self.status_message = None;
                    }
                    TuiAction::None
                }
                KeyCode::Char('m') => {
                    self.toggle_mute();
                    TuiAction::None
                }
                KeyCode::Enter => {
                    if let Some(session) = picker.sessions.get(picker.selected).cloned() {
                        let name = session.name.clone();
                        self.enter_timer(session);
                        return TuiAction::SessionSelected(name);
                    }
                    TuiAction::None
                }
                KeyCode::Char('q') | KeyCode::Esc => {
                    self.should_quit = true;
                    TuiAction::Quit
                }
                _ => TuiAction::None,
            },
        }
    }

    fn handle_picker_form_key<R: SessionRepository>(
        &mut self,
        key: KeyEvent,
        repo: &R,
    ) -> TuiAction {
        let Screen::SessionPicker(picker) = &mut self.screen else {
            return TuiAction::None;
        };
        let PickerMode::Form(form) = &mut picker.mode else {
            return TuiAction::None;
        };

        match key.code {
            KeyCode::Esc => {
                if picker.sessions.is_empty() && form.editing_id.is_none() {
                    self.should_quit = true;
                    return TuiAction::Quit;
                }
                picker.mode = PickerMode::Browse;
                self.status_message = None;
            }
            KeyCode::Tab | KeyCode::Down => form.next_field(),
            KeyCode::BackTab | KeyCode::Up => form.prev_field(),
            KeyCode::Backspace => {
                form.active_buffer_mut().pop();
            }
            KeyCode::Char(c) => match form.active_field {
                FormField::Name => form.name.push(c),
                FormField::SessionMinutes | FormField::BreakMinutes => {
                    if c.is_ascii_digit() {
                        form.active_buffer_mut().push(c);
                    }
                }
            },
            KeyCode::Enter => {
                let (session_mins, break_mins) = match form.parse_durations() {
                    Ok(times) => times,
                    Err(msg) => {
                        self.status_message = Some(msg.to_owned());
                        return TuiAction::None;
                    }
                };

                match form.editing_id {
                    None => match repo.create_session(&form.name, session_mins, break_mins) {
                        Ok(session) => {
                            let name = session.name.clone();
                            self.enter_timer(session);
                            return TuiAction::SessionSelected(name);
                        }
                        Err(err) => {
                            self.status_message = Some(err.to_string());
                        }
                    },
                    Some(id) => match repo.update_session_times(id, session_mins, break_mins) {
                        Ok(()) => {
                            let edited_name = form.name.clone();
                            if let Err(err) = picker.reload_sessions(repo, Some(id)) {
                                self.status_message = Some(err);
                            } else {
                                picker.mode = PickerMode::Browse;
                                self.status_message = Some(format!(
                                    "Updated '{edited_name}' ({session_mins}m / {break_mins}m)"
                                ));
                            }
                        }
                        Err(err) => {
                            self.status_message = Some(err.to_string());
                        }
                    },
                }
            }
            _ => {}
        }

        TuiAction::None
    }

    fn handle_picker_delete_key<R: SessionRepository>(
        &mut self,
        key: KeyEvent,
        repo: &R,
    ) -> TuiAction {
        let Screen::SessionPicker(picker) = &mut self.screen else {
            return TuiAction::None;
        };
        let PickerMode::ConfirmDelete { id, name } = picker.mode.clone() else {
            return TuiAction::None;
        };

        match key.code {
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                match repo.delete_session(id) {
                    Ok(()) => {
                        if let Err(err) = picker.reload_sessions(repo, None) {
                            self.status_message = Some(err);
                        } else {
                            picker.mode = PickerMode::Browse;
                            self.status_message = Some(format!("Deleted '{name}'"));
                        }
                    }
                    Err(err) => {
                        picker.mode = PickerMode::Browse;
                        self.status_message = Some(err.to_string());
                    }
                }
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                picker.mode = PickerMode::Browse;
                self.status_message = None;
            }
            _ => {}
        }

        TuiAction::None
    }

    fn handle_timer_key<R: SessionRepository>(&mut self, key: KeyEvent, repo: &R) -> TuiAction {
        if let Screen::Timer(timer_state) = &mut self.screen {
            if let Some(confirm) = timer_state.pending_confirm {
                return match key.code {
                    KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => match confirm {
                        PendingConfirm::BackToPicker => {
                            let focus_id = timer_state.session.id;
                            self.return_to_picker(repo, Some(focus_id));
                            TuiAction::ReturnedToPicker
                        }
                        PendingConfirm::QuitApp => {
                            self.should_quit = true;
                            TuiAction::Quit
                        }
                    },
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        timer_state.pending_confirm = None;
                        TuiAction::None
                    }
                    _ => TuiAction::None,
                };
            }
        }

        if key.code == KeyCode::Char('m') {
            self.toggle_mute();
            return TuiAction::None;
        }

        if key.code == KeyCode::Char('b') {
            let Screen::Timer(timer_state) = &mut self.screen else {
                return TuiAction::None;
            };
            if timer_state.phase_state == PhaseState::Running {
                timer_state.pending_confirm = Some(PendingConfirm::BackToPicker);
                self.status_message = None;
                return TuiAction::None;
            }
            let focus_id = timer_state.session.id;
            self.return_to_picker(repo, Some(focus_id));
            return TuiAction::ReturnedToPicker;
        }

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
                    timer_state.pending_confirm = Some(PendingConfirm::QuitApp);
                    self.status_message = None;
                    TuiAction::None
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
        let session_mins = self
            .session_time_override
            .unwrap_or(session.session_minutes);
        let break_mins = self.break_time_override.unwrap_or(session.break_minutes);
        let timer = Timer::new(
            Duration::from_secs(session_mins.saturating_mul(60)),
            Duration::from_secs(break_mins.saturating_mul(60)),
        );
        self.screen = Screen::Timer(TimerScreenState {
            session,
            timer,
            phase_state: PhaseState::PromptStartSession,
            pending_confirm: None,
        });
    }

    fn return_to_picker<R: SessionRepository>(&mut self, repo: &R, focus_id: Option<i64>) {
        self.status_message = None;
        let sessions = match repo.list_sessions() {
            Ok(list) => list,
            Err(err) => {
                self.status_message = Some(format!("Failed to load sessions: {err}"));
                Vec::new()
            }
        };
        let mut picker = PickerState::new(
            sessions,
            self.default_session_minutes,
            self.default_break_minutes,
        );
        if !picker.sessions.is_empty() {
            picker.mode = PickerMode::Browse;
            if let Some(id) = focus_id {
                if let Some(pos) = picker.sessions.iter().position(|s| s.id == id) {
                    picker.selected = pos;
                }
            }
        }
        self.screen = Screen::SessionPicker(picker);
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
    fn picker_creates_session_with_custom_times_and_enters_timer() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let mut state = TuiState::with_picker(Vec::new(), TuiConfig::default());

        for c in "deep-work".chars() {
            state.handle_key(press(KeyCode::Char(c)), &db);
        }
        state.handle_key(press(KeyCode::Tab), &db);
        state.handle_key(press(KeyCode::Backspace), &db);
        state.handle_key(press(KeyCode::Backspace), &db);
        for c in "50".chars() {
            state.handle_key(press(KeyCode::Char(c)), &db);
        }
        state.handle_key(press(KeyCode::Tab), &db);
        state.handle_key(press(KeyCode::Backspace), &db);
        state.handle_key(press(KeyCode::Char('1')), &db);
        state.handle_key(press(KeyCode::Char('0')), &db);

        let action = state.handle_key(press(KeyCode::Enter), &db);

        assert_eq!(action, TuiAction::SessionSelected("deep-work".to_owned()));
        let active = state.active_session().expect("should enter timer");
        assert_eq!(active.name, "deep-work");
        assert_eq!(active.session_minutes, 50);
        assert_eq!(active.break_minutes, 10);

        let persisted = db.get_session_by_name("deep-work").unwrap().unwrap();
        assert_eq!(persisted.session_minutes, 50);
        assert_eq!(persisted.break_minutes, 10);
    }

    #[test]
    fn picker_edits_existing_session_times() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let s1 = db.create_session("alpha", 25, 5).unwrap();

        let mut state = TuiState::with_picker(vec![s1], TuiConfig::default());

        state.handle_key(press(KeyCode::Char('e')), &db);
        state.handle_key(press(KeyCode::Backspace), &db);
        state.handle_key(press(KeyCode::Backspace), &db);
        state.handle_key(press(KeyCode::Char('4')), &db);
        state.handle_key(press(KeyCode::Char('5')), &db);
        state.handle_key(press(KeyCode::Tab), &db);
        state.handle_key(press(KeyCode::Backspace), &db);
        state.handle_key(press(KeyCode::Char('8')), &db);
        state.handle_key(press(KeyCode::Enter), &db);

        let updated = db.get_session_by_name("alpha").unwrap().unwrap();
        assert_eq!(updated.session_minutes, 45);
        assert_eq!(updated.break_minutes, 8);
    }

    #[test]
    fn picker_deletes_existing_session_after_confirmation() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let s1 = db.create_session("alpha", 25, 5).unwrap();
        let s2 = db.create_session("beta", 30, 5).unwrap();

        let mut state = TuiState::with_picker(vec![s1, s2], TuiConfig::default());

        state.handle_key(press(KeyCode::Char('d')), &db);
        state.handle_key(press(KeyCode::Char('y')), &db);

        assert!(db.get_session_by_name("alpha").unwrap().is_none());
        assert!(db.get_session_by_name("beta").unwrap().is_some());
    }

    #[test]
    fn back_from_running_session_warns_before_aborting() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("coding", 25, 5).unwrap();

        let mut state = TuiState::with_session(session, TuiConfig::default());

        state.handle_key(press(KeyCode::Enter), &db);
        state.handle_key(press(KeyCode::Char('b')), &db);

        let Screen::Timer(timer_state) = &state.screen else {
            panic!("should still be on timer waiting for confirmation");
        };
        assert_eq!(
            timer_state.pending_confirm,
            Some(PendingConfirm::BackToPicker)
        );

        // Cancelling keeps us in the running session
        state.handle_key(press(KeyCode::Char('n')), &db);
        let Screen::Timer(timer_state) = &state.screen else {
            panic!("should stay on timer after cancelling");
        };
        assert_eq!(timer_state.pending_confirm, None);

        // Confirming returns to session picker without incrementing completed count
        state.handle_key(press(KeyCode::Char('b')), &db);
        let action = state.handle_key(press(KeyCode::Char('y')), &db);
        assert_eq!(action, TuiAction::ReturnedToPicker);
        assert!(matches!(state.screen, Screen::SessionPicker(_)));
        assert_eq!(
            db.get_session_by_name("coding")
                .unwrap()
                .unwrap()
                .completed_count,
            0
        );
    }

    #[test]
    fn quit_from_running_session_warns_before_exiting() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("coding", 25, 5).unwrap();

        let mut state = TuiState::with_session(session, TuiConfig::default());

        state.handle_key(press(KeyCode::Enter), &db);
        let action = state.handle_key(press(KeyCode::Char('q')), &db);
        assert_eq!(action, TuiAction::None);
        assert!(!state.should_quit);

        let Screen::Timer(timer_state) = &state.screen else {
            panic!("should still be on timer waiting for exit confirmation");
        };
        assert_eq!(timer_state.pending_confirm, Some(PendingConfirm::QuitApp));

        // Cancelling keeps the session running
        state.handle_key(press(KeyCode::Esc), &db);
        assert!(!state.should_quit);

        // Confirming quits the app
        state.handle_key(press(KeyCode::Char('q')), &db);
        let action = state.handle_key(press(KeyCode::Char('y')), &db);
        assert_eq!(action, TuiAction::Quit);
        assert!(state.should_quit);
    }

    #[test]
    fn back_from_idle_prompt_returns_immediately() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("coding", 25, 5).unwrap();

        let mut state = TuiState::with_session(session, TuiConfig::default());
        let action = state.handle_key(press(KeyCode::Char('b')), &db);

        assert_eq!(action, TuiAction::ReturnedToPicker);
        assert!(matches!(state.screen, Screen::SessionPicker(_)));
    }

    #[test]
    fn timer_completes_session_increments_db_and_transitions_to_break_prompt() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("coding", 1, 1).unwrap();

        let mut state = TuiState::with_session(session, TuiConfig::default());

        let action = state.handle_key(press(KeyCode::Enter), &db);
        assert_eq!(action, TuiAction::PhaseStarted(SessionType::Session));

        let completed = state.tick(Duration::from_secs(60), &db);
        assert_eq!(completed, Some(SessionType::Session));
        assert_eq!(state.completed_this_run(), 1);

        let persisted = db.get_session_by_name("coding").unwrap().unwrap();
        assert_eq!(persisted.completed_count, 1);

        let Screen::Timer(timer_state) = &state.screen else {
            panic!("expected timer screen");
        };
        assert_eq!(timer_state.phase_state, PhaseState::PromptStartBreak);
    }

    #[test]
    fn mute_key_toggles_muted_state_in_timer() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("focus", 25, 5).unwrap();

        let mut state = TuiState::with_session(session, TuiConfig::default());

        assert!(!state.muted);
        state.handle_key(press(KeyCode::Char('m')), &db);
        assert!(state.muted);
        state.handle_key(press(KeyCode::Char('m')), &db);
        assert!(!state.muted);
    }
}
