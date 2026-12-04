use std::thread;
use std::time::Duration;

use notify_rust::Notification;

use crate::services::ascii_art::render_art;
use crate::services::num_to_ascii::digit_art;

const CLEAR_SCREEN: &str = "\x1B[2J\x1B[1;1H";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionType {
    Break,
    Session,
}

pub struct Clock {
    session_name: String,
    session_duration: Duration,
    break_duration: Duration,
    is_minimal: bool,
}

impl Clock {
    pub fn new(
        session_name: impl Into<String>,
        session_duration: Duration,
        break_duration: Duration,
        is_minimal: bool,
    ) -> Self {
        Self {
            session_name: session_name.into(),
            session_duration,
            break_duration,
            is_minimal,
        }
    }

    pub fn countdown(&self, session_type: SessionType, completed_sessions: u32) {
        let total_secs = match session_type {
            SessionType::Session => self.session_duration.as_secs(),
            SessionType::Break => self.break_duration.as_secs(),
        };

        for remaining in (1..=total_secs).rev() {
            print!("{CLEAR_SCREEN}");
            let minutes = remaining / 60;
            let seconds = remaining % 60;

            println!("Currently working on : {}", self.session_name);
            Self::render_clock(minutes, seconds);
            println!();

            if !self.is_minimal {
                render_art(session_type);
            }

            println!("{completed_sessions} session(s) so far...");
            thread::sleep(Duration::from_secs(1));
        }

        print!("{CLEAR_SCREEN}");
        Self::render_clock(0, 0);
        notify_completion(session_type);
    }

    fn render_clock(minutes: u64, seconds: u64) {
        println!();
        for line in format_clock_lines(minutes, seconds) {
            println!("{line}");
        }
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

fn notify_completion(session_type: SessionType) {
    let (summary, body) = match session_type {
        SessionType::Break => ("Break ended", "Your break has ended get back to work"),
        SessionType::Session => ("Session ended", "Your session has ended, take a break"),
    };

    match Notification::new().summary(summary).body(body).show() {
        Ok(_) => println!("Sent notification"),
        Err(err) => eprintln!("Failed to send notification: {err}"),
    }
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
}
