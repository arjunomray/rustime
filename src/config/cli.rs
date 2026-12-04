use std::time::Duration;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Args {
    /// Duration of each focus session in minutes
    #[arg(short, long, default_value_t = 25)]
    pub session_time: u64,

    /// Duration of each break in minutes
    #[arg(short, long, default_value_t = 5)]
    pub break_time: u64,

    /// Name of an existing or new session to use
    #[arg(short = 't', long)]
    pub session_title: Option<String>,

    /// Hide decorative ASCII art during countdown
    #[arg(short, long)]
    pub minimal_version: bool,

    /// List all saved sessions and exit
    #[arg(short, long)]
    pub list_sessions: bool,

    /// Create a new session and start immediately
    #[arg(short, long)]
    pub new_session: Option<String>,
}

impl Args {
    pub fn session_duration(&self) -> Duration {
        Duration::from_secs(self.session_time.saturating_mul(60))
    }

    pub fn break_duration(&self) -> Duration {
        Duration::from_secs(self.break_time.saturating_mul(60))
    }
}
