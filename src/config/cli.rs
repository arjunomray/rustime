use clap::Parser;

use crate::db::{DEFAULT_BREAK_MINUTES, DEFAULT_SESSION_MINUTES};

#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Args {
    /// Duration of each focus session in minutes (overrides saved session; default: 25)
    #[arg(short, long)]
    pub session_time: Option<u64>,

    /// Duration of each break in minutes (overrides saved session; default: 5)
    #[arg(short, long)]
    pub break_time: Option<u64>,

    /// Name of an existing or new session to use
    #[arg(short = 't', long)]
    pub session_title: Option<String>,

    /// Hide decorative ASCII art during countdown
    #[arg(short, long)]
    pub minimal_version: bool,

    /// Mute the end-of-session sound clip
    #[arg(short = 'M', long)]
    pub mute: bool,

    /// List all saved sessions and exit
    #[arg(short, long)]
    pub list_sessions: bool,

    /// Create a new session and start immediately
    #[arg(short, long)]
    pub new_session: Option<String>,

    /// Delete a saved session by name and exit
    #[arg(short = 'd', long)]
    pub delete_session: Option<String>,
}

impl Args {
    pub fn default_session_minutes(&self) -> u64 {
        self.session_time.unwrap_or(DEFAULT_SESSION_MINUTES)
    }

    pub fn default_break_minutes(&self) -> u64 {
        self.break_time.unwrap_or(DEFAULT_BREAK_MINUTES)
    }
}
