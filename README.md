# Rustime

A terminal-based Pomodoro timer built in Rust with `ratatui`, SQLite session persistence, sound alerts, and Discord Rich Presence.

## Features

- **Ratatui TUI**: Interactive session picker, ASCII countdown clock, progress gauge, and focus/break ASCII art.
- **Session Persistence**: Saves sessions and completed Pomodoro counts locally in `~/.config/rustime/sessions.db`.
- **Sound Alerts**: Plays an end-of-session chime (toggleable via `-M`/`--mute` or `m` in the TUI).
- **Discord Rich Presence**: Updates your Discord activity while focusing or on break (gracefully degrades if Discord is not running).

## Installation

1. Install Rust:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

2. Install with Cargo:

```sh
cargo install rustime
```

## Usage

```sh
$ rustime -h
A pomodoro time in rust

Usage: rustime [OPTIONS]

Options:
  -s, --session-time <SESSION_TIME>    Duration of each focus session in minutes (overrides saved session; default: 25)
  -b, --break-time <BREAK_TIME>        Duration of each break in minutes (overrides saved session; default: 5)
  -t, --session-title <SESSION_TITLE>  Name of an existing or new session to use
  -m, --minimal-version                Hide decorative ASCII art during countdown
  -M, --mute                           Mute the end-of-session sound clip
  -l, --list-sessions                  List all saved sessions and exit
  -n, --new-session <NEW_SESSION>      Create a new session and start immediately
  -d, --delete-session <DELETE_SESSION> Delete a saved session by name and exit
  -h, --help                           Print help
  -V, --version                        Print version
```

### TUI Controls

- **Session Picker**: `↑`/`↓` or `j`/`k` to move, `Enter` to start, `n` to create a new session (with custom focus/break minutes using `Tab` between fields), `e` to edit a session's focus/break times, `d` to delete a session, `m` to mute/unmute, `q` to quit.
- **Timer**: `Enter`/`y` to start a session or break, `Space`/`p` to pause/resume, `s` to skip the current phase/break, `b` to return to the session picker (warns if a session is actively running), `m` to mute/unmute, `q` to quit.

## Credits

- End-of-session notification sound (`end-time.mp3`) from Pixabay: [technology-new-notification-036-485897](https://pixabay.com/sound-effects/technology-new-notification-036-485897/)
