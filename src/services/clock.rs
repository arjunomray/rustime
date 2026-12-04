use std::time::Duration;

use notify_rust::Notification;

use crate::services::num_to_ascii::digit_art;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionType {
    Break,
    Session,
}

impl SessionType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Session => "FOCUS",
            Self::Break => "BREAK",
        }
    }
}

/// Pure, time-driven state machine for a Pomodoro focus/break timer.
#[derive(Debug, Clone)]
pub struct Timer {
    session_duration: Duration,
    break_duration: Duration,
    phase: SessionType,
    remaining: Duration,
    paused: bool,
    completed_sessions: u32,
}

impl Timer {
    pub fn new(session_duration: Duration, break_duration: Duration) -> Self {
        Self {
            session_duration,
            break_duration,
            phase: SessionType::Session,
            remaining: session_duration,
            paused: false,
            completed_sessions: 0,
        }
    }

    pub fn start_phase(&mut self, phase: SessionType) {
        self.phase = phase;
        self.remaining = self.phase_duration(phase);
        self.paused = false;
    }

    pub fn phase(&self) -> SessionType {
        self.phase
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    pub fn completed_sessions(&self) -> u32 {
        self.completed_sessions
    }

    pub fn record_completed_session(&mut self) {
        self.completed_sessions += 1;
    }

    pub fn phase_duration(&self, phase: SessionType) -> Duration {
        match phase {
            SessionType::Session => self.session_duration,
            SessionType::Break => self.break_duration,
        }
    }

    /// Advances the timer by `elapsed`. Returns `true` when the phase has reached zero.
    pub fn tick(&mut self, elapsed: Duration) -> bool {
        if self.paused {
            return false;
        }

        self.remaining = self.remaining.saturating_sub(elapsed);
        self.remaining.is_zero()
    }

    /// Returns `(minutes, seconds)` rounded up to the nearest whole second so `00:00`
    /// is shown only once the timer actually reaches zero.
    pub fn remaining_minutes_and_seconds(&self) -> (u64, u64) {
        let total_secs = self.remaining.as_secs() + u64::from(self.remaining.subsec_nanos() > 0);
        (total_secs / 60, total_secs % 60)
    }

    /// Returns completion ratio in `0.0..=1.0`.
    pub fn progress_ratio(&self) -> f64 {
        let total = self.phase_duration(self.phase).as_secs_f64();
        if total <= 0.0 {
            return 1.0;
        }
        ((total - self.remaining.as_secs_f64()) / total).clamp(0.0, 1.0)
    }
}

pub fn format_clock_lines(minutes: u64, seconds: u64) -> [String; 5] {
    let min_tens = digit_art((minutes / 10) % 10);
    let min_ones = digit_art(minutes % 10);
    let sec_tens = digit_art((seconds / 10) % 10);
    let sec_ones = digit_art(seconds % 10);

    std::array::from_fn(|row| {
        format!(
            "{}  {}      :     {}  {}",
            min_tens[row], min_ones[row], sec_tens[row], sec_ones[row]
        )
    })
}

pub fn notify_completion(session_type: SessionType) -> Result<(), String> {
    let (summary, body) = match session_type {
        SessionType::Break => ("Break ended", "Your break has ended get back to work"),
        SessionType::Session => ("Session ended", "Your session has ended, take a break"),
    };

    Notification::new()
        .summary(summary)
        .body(body)
        .show()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_clock_lines_renders_zero_zero() {
        let lines = format_clock_lines(0, 0);
        assert_eq!(lines[0], " 0000    0000       :      0000    0000 ");
        assert_eq!(lines[1], "00  00  00  00      :     00  00  00  00");
        assert_eq!(lines[4], " 0000    0000       :      0000    0000 ");
    }

    #[test]
    fn format_clock_lines_renders_25_09() {
        let lines = format_clock_lines(25, 9);
        assert_eq!(lines[0], " 2222   55555       :      0000    9999 ");
        assert_eq!(lines[4], "222222  55555       :      0000    9999 ");
    }

    #[test]
    fn timer_ticks_pauses_and_completes() {
        let mut timer = Timer::new(Duration::from_secs(10), Duration::from_secs(5));
        assert_eq!(timer.remaining_minutes_and_seconds(), (0, 10));
        assert!(!timer.tick(Duration::from_millis(4500)));
        assert_eq!(timer.remaining_minutes_and_seconds(), (0, 6));

        timer.toggle_pause();
        assert!(!timer.tick(Duration::from_secs(10)));
        assert_eq!(timer.remaining_minutes_and_seconds(), (0, 6));

        timer.toggle_pause();
        assert!(timer.tick(Duration::from_secs(6)));
        assert_eq!(timer.remaining_minutes_and_seconds(), (0, 0));
        assert!((timer.progress_ratio() - 1.0).abs() < f64::EPSILON);
    }
}
