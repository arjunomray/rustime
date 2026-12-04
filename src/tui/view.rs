use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, ListState, Paragraph},
    Frame,
};

use crate::services::{art_for, format_clock_lines, SessionType};
use crate::tui::state::{
    FormField, PendingConfirm, PhaseState, PickerMode, PickerState, Screen, SessionForm,
    TimerScreenState, TuiState,
};

pub fn render(frame: &mut Frame, state: &TuiState) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(frame.area());

    render_header(frame, outer[0], state);

    match &state.screen {
        Screen::SessionPicker(picker) => render_picker(frame, outer[1], picker),
        Screen::Timer(timer) => render_timer(frame, outer[1], timer, state.is_minimal),
    }

    render_footer(frame, outer[2], state);
}

fn render_header(frame: &mut Frame, area: Rect, state: &TuiState) {
    let mut spans = vec![
        Span::styled(
            " rustime ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
    ];

    match &state.screen {
        Screen::SessionPicker(_) => {
            spans.push(Span::styled(
                "Select, create, or edit a session",
                Style::default().fg(Color::White),
            ));
        }
        Screen::Timer(timer_state) => {
            let phase = timer_state.timer.phase();
            let (badge_label, badge_color) = if timer_state.timer.is_paused() {
                ("PAUSED", Color::Yellow)
            } else {
                match phase {
                    SessionType::Session => (phase.label(), Color::Green),
                    SessionType::Break => (phase.label(), Color::Magenta),
                }
            };

            spans.push(Span::styled(
                format!("Session: {}", timer_state.session.name),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw("   "));
            spans.push(Span::styled(
                format!(" {badge_label} "),
                Style::default()
                    .fg(Color::Black)
                    .bg(badge_color)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(format!(
                "   Completed: {} (total {})",
                timer_state.timer.completed_sessions(),
                timer_state.session.completed_count
            )));
        }
    }

    if state.muted {
        spans.push(Span::raw("   "));
        spans.push(Span::styled("[Muted]", Style::default().fg(Color::Red)));
    }

    if state.discord_connected {
        spans.push(Span::raw("   "));
        spans.push(Span::styled(
            "[Discord]",
            Style::default().fg(Color::LightBlue),
        ));
    }

    let header = Paragraph::new(Line::from(spans))
        .block(Block::default().borders(Borders::ALL).title(" Pomodoro "));
    frame.render_widget(header, area);
}

fn render_picker(frame: &mut Frame, area: Rect, picker: &PickerState) {
    let is_form = matches!(picker.mode, PickerMode::Form(_));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(if is_form {
            vec![Constraint::Min(5), Constraint::Length(5)]
        } else {
            vec![Constraint::Min(5)]
        })
        .split(area);

    let items: Vec<ListItem> = if picker.sessions.is_empty() {
        vec![ListItem::new(Span::styled(
            "No saved sessions yet. Press [n] to create one.",
            Style::default().fg(Color::DarkGray),
        ))]
    } else {
        picker
            .sessions
            .iter()
            .map(|session| {
                ListItem::new(format!(
                    "{} ({}m / {}m • completed {} times)",
                    session.name,
                    session.session_minutes,
                    session.break_minutes,
                    session.completed_count
                ))
            })
            .collect()
    };

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Saved Sessions "),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    let mut list_state = ListState::default();
    if !picker.sessions.is_empty() {
        list_state.select(Some(picker.selected));
    }
    frame.render_stateful_widget(list, chunks[0], &mut list_state);

    if let PickerMode::Form(form) = &picker.mode {
        render_session_form(frame, chunks[1], form);
    }
}

fn render_session_form(frame: &mut Frame, area: Rect, form: &SessionForm) {
    let title = match form.editing_id {
        None => " New Session ".to_owned(),
        Some(_) => format!(" Edit Times for '{}' ", form.name),
    };

    let outer_block = Block::default().borders(Borders::ALL).title(title);
    let inner = outer_block.inner(area);
    frame.render_widget(outer_block, area);

    let cols = if form.editing_id.is_none() {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(50),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
            ])
            .split(inner)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(inner)
    };

    let mut col_idx = 0;
    if form.editing_id.is_none() {
        render_form_field(
            frame,
            cols[col_idx],
            " Name ",
            &form.name,
            form.active_field == FormField::Name,
        );
        col_idx += 1;
    }

    render_form_field(
        frame,
        cols[col_idx],
        " Focus (min) ",
        &form.session_minutes,
        form.active_field == FormField::SessionMinutes,
    );
    render_form_field(
        frame,
        cols[col_idx + 1],
        " Break (min) ",
        &form.break_minutes,
        form.active_field == FormField::BreakMinutes,
    );
}

fn render_form_field(frame: &mut Frame, area: Rect, title: &str, value: &str, active: bool) {
    let (display, style) = if active {
        (
            format!("{value}_"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        (value.to_owned(), Style::default().fg(Color::White))
    };

    let widget = Paragraph::new(display)
        .style(style)
        .block(Block::default().borders(Borders::ALL).title(title));
    frame.render_widget(widget, area);
}

fn render_timer(frame: &mut Frame, area: Rect, timer_state: &TimerScreenState, is_minimal: bool) {
    let (minutes, seconds) = timer_state.timer.remaining_minutes_and_seconds();
    let clock_color = if timer_state.timer.is_paused() {
        Color::Yellow
    } else {
        match timer_state.timer.phase() {
            SessionType::Session => Color::Cyan,
            SessionType::Break => Color::Magenta,
        }
    };

    if !is_minimal && area.width >= 80 && area.height >= 13 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(42), Constraint::Length(38)])
            .split(area);

        render_clock_and_gauge(
            frame,
            cols[0],
            minutes,
            seconds,
            timer_state.timer.progress_ratio(),
            clock_color,
        );
        render_art_panel(frame, cols[1], timer_state.timer.phase(), clock_color);
    } else {
        let art = art_for(timer_state.timer.phase());
        let art_height = art.lines().count() as u16 + 2;
        let show_art = !is_minimal && area.height >= 10 + art_height;

        if show_art {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(10), Constraint::Min(art_height)])
                .split(area);

            render_clock_and_gauge(
                frame,
                rows[0],
                minutes,
                seconds,
                timer_state.timer.progress_ratio(),
                clock_color,
            );
            render_art_panel(frame, rows[1], timer_state.timer.phase(), clock_color);
        } else {
            render_clock_and_gauge(
                frame,
                area,
                minutes,
                seconds,
                timer_state.timer.progress_ratio(),
                clock_color,
            );
        }
    }
}

fn render_clock_and_gauge(
    frame: &mut Frame,
    area: Rect,
    minutes: u64,
    seconds: u64,
    ratio: f64,
    color: Color,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(7), Constraint::Length(3)])
        .split(area);

    let clock_lines: Vec<Line> = format_clock_lines(minutes, seconds)
        .into_iter()
        .map(|line| {
            Line::from(Span::styled(
                line,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ))
        })
        .collect();

    let clock_block = Block::default().borders(Borders::ALL).title(" Timer ");
    let inner_clock = clock_block.inner(chunks[0]);
    frame.render_widget(clock_block, chunks[0]);

    let clock_height = 5u16.min(inner_clock.height);
    let clock_y = inner_clock.y + inner_clock.height.saturating_sub(clock_height) / 2;
    let clock_rect = Rect::new(inner_clock.x, clock_y, inner_clock.width, clock_height);
    let clock_widget = Paragraph::new(clock_lines).alignment(Alignment::Center);
    frame.render_widget(clock_widget, clock_rect);

    let percent = (ratio * 100.0).round() as u16;
    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(" Progress "))
        .gauge_style(Style::default().fg(color).bg(Color::DarkGray))
        .ratio(ratio)
        .label(format!("{minutes:02}:{seconds:02} remaining ({percent}%)"));
    frame.render_widget(gauge, chunks[1]);
}

fn render_art_panel(frame: &mut Frame, area: Rect, phase: SessionType, color: Color) {
    let block = Block::default().borders(Borders::ALL).title(match phase {
        SessionType::Session => " Focus ",
        SessionType::Break => " Break ",
    });
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines: Vec<Line> = art_for(phase).lines().map(Line::from).collect();
    let art_width = lines.iter().map(Line::width).max().unwrap_or(0) as u16;
    let art_height = lines.len() as u16;

    let x = inner.x + inner.width.saturating_sub(art_width) / 2;
    let y = inner.y + inner.height.saturating_sub(art_height) / 2;
    let target = Rect::new(
        x,
        y,
        art_width.min(inner.width),
        art_height.min(inner.height),
    );

    // Left-align inside a centered bounding box so multi-line ASCII art keeps its shape.
    let art_widget = Paragraph::new(lines)
        .alignment(Alignment::Left)
        .style(Style::default().fg(color));
    frame.render_widget(art_widget, target);
}

fn render_footer(frame: &mut Frame, area: Rect, state: &TuiState) {
    let mute_hint = if state.muted {
        "[m] Unmute"
    } else {
        "[m] Mute"
    };

    let (title, lead, lead_color, hints): (&str, Option<String>, Color, String) = match &state.screen
    {
        Screen::SessionPicker(picker) => match &picker.mode {
            PickerMode::Form(_) => (
                "",
                state.status_message.clone(),
                Color::Yellow,
                "Type value | [Tab] Next field | [Enter] Save | [Esc] Cancel".to_owned(),
            ),
            PickerMode::ConfirmDelete { name, .. } => (
                " Confirm Delete ",
                Some(format!("Delete session '{name}'?")),
                Color::Red,
                "[Enter/y] Delete | [n/Esc] Cancel".to_owned(),
            ),
            PickerMode::Browse => (
                "",
                state.status_message.clone(),
                Color::Yellow,
                format!(
                    "[↑/↓] Move | [Enter] Start | [n] New | [e] Edit | [d] Del | {mute_hint} | [q] Quit"
                ),
            ),
        },
        Screen::Timer(timer_state) if timer_state.pending_confirm.is_some() => {
            let confirm_hints = match timer_state.pending_confirm {
                Some(PendingConfirm::BackToPicker) => "[Enter/y] Go back | [n/Esc] Stay",
                Some(PendingConfirm::QuitApp) => "[Enter/y] Quit | [n/Esc] Stay",
                None => "",
            };
            (
                " Warning ",
                Some("Active session will be abruptly ended!".to_owned()),
                Color::Red,
                confirm_hints.to_owned(),
            )
        }
        Screen::Timer(timer_state) => match timer_state.phase_state {
            PhaseState::PromptStartSession => (
                " Ready ",
                Some(
                    state
                        .status_message
                        .clone()
                        .unwrap_or_else(|| "Start focus session?".to_owned()),
                ),
                Color::Yellow,
                format!("[Enter/y] Start | [b] Sessions | {mute_hint} | [n/q] Quit"),
            ),
            PhaseState::Running => (
                "",
                state.status_message.clone(),
                Color::Yellow,
                format!("[Space/p] Pause | [s] Skip | [b] Sessions | {mute_hint} | [q] Quit"),
            ),
            PhaseState::PromptStartBreak => (
                " Ready ",
                Some(
                    state
                        .status_message
                        .clone()
                        .unwrap_or_else(|| "Start break?".to_owned()),
                ),
                Color::Yellow,
                format!("[Enter/y] Break | [s] Skip | [b] Sessions | {mute_hint} | [n/q] Quit"),
            ),
        },
    };

    let content = match lead {
        Some(msg) => Line::from(vec![
            Span::styled(
                format!("{msg}  "),
                Style::default().fg(lead_color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(hints, Style::default().fg(Color::DarkGray)),
        ]),
        None => Line::from(Span::styled(hints, Style::default().fg(Color::DarkGray))),
    };

    let block = if title.is_empty() {
        Block::default().borders(Borders::ALL)
    } else {
        Block::default()
            .borders(Borders::ALL)
            .title(title)
            .border_style(Style::default().fg(lead_color))
    };

    let footer = Paragraph::new(content)
        .alignment(Alignment::Center)
        .block(block);
    frame.render_widget(footer, area);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::{backend::TestBackend, Terminal};

    use super::*;
    use crate::db::{Session, SessionRepository, SqliteDatabase};
    use crate::tui::state::TuiConfig;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area.height {
            let mut x = 0;
            while x < buf.area.width {
                let sym = buf[(x, y)].symbol();
                out.push_str(sym);
                let w = Line::from(sym).width().max(1) as u16;
                x += w;
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn renders_timer_screen_with_session_and_clock() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();

        let state = TuiState::with_session(
            Session {
                id: 1,
                name: "rust-study".to_owned(),
                completed_count: 3,
                session_minutes: 25,
                break_minutes: 5,
            },
            TuiConfig::default(),
        );

        terminal.draw(|frame| render(frame, &state)).unwrap();
        let rendered = buffer_text(&terminal);

        assert!(rendered.contains("rustime"));
        assert!(rendered.contains("rust-study"));
        assert!(rendered.contains("25:00 remaining"));
        assert!(rendered.contains("Start focus session?"));
        // Verify full active-session graphic renders intact on 80x24 without line skew.
        assert!(rendered.contains("│  ______________ "));
        assert!(rendered.contains("│ ||            ||"));
        assert!(rendered.contains("│ |______________|        /| ､"));
        assert!(rendered.contains(r" \\############\\      (°､ ｡ 7"));
        assert!(rendered.contains(r"  \\############\\      |､  ~ヽ"));
        assert!(rendered.contains(r"   \      ____    \     じしf_,)〳"));
        assert!(rendered.contains(r"    \_____\___\____\"));
    }

    #[test]
    fn renders_break_graphic_intact() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("rust-study", 1, 5).unwrap();
        let mut state = TuiState::with_session(session, TuiConfig::default());
        state.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &db);
        state.tick(Duration::from_secs(60), &db);
        state.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &db);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| render(frame, &state)).unwrap();
        let rendered = buffer_text(&terminal);

        assert!(rendered.contains("        /| ､"));
        assert!(rendered.contains("Zzz~   (~､ ~ 7"));
        assert!(rendered.contains("        |､  ~ヽ"));
        assert!(rendered.contains("        じしf_,)〳"));
    }

    #[test]
    fn renders_session_picker_with_saved_sessions_and_edit_form() {
        let backend = TestBackend::new(90, 24);
        let mut terminal = Terminal::new(backend).unwrap();

        let db = SqliteDatabase::open_in_memory().unwrap();
        let s1 = db.create_session("alpha", 25, 5).unwrap();
        let s2 = db.create_session("beta", 40, 10).unwrap();

        let mut state = TuiState::with_picker(vec![s1, s2], TuiConfig::default());

        terminal.draw(|frame| render(frame, &state)).unwrap();
        let rendered = buffer_text(&terminal);

        assert!(rendered.contains("Saved Sessions"));
        assert!(rendered.contains("alpha (25m / 5m • completed 0 times)"));
        assert!(rendered.contains("beta (40m / 10m • completed 0 times)"));

        state.handle_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE), &db);
        terminal.draw(|frame| render(frame, &state)).unwrap();
        let edit_rendered = buffer_text(&terminal);
        assert!(edit_rendered.contains("Edit Times for 'alpha'"));
        assert!(edit_rendered.contains("Focus (min)"));
        assert!(edit_rendered.contains("Break (min)"));

        state.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &db);
        state.handle_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE), &db);
        terminal.draw(|frame| render(frame, &state)).unwrap();
        let delete_rendered = buffer_text(&terminal);
        assert_eq!(delete_rendered.matches("Confirm Delete").count(), 1);
        assert!(delete_rendered.contains("Delete session 'alpha'?"));
    }

    #[test]
    fn renders_abrupt_end_warning_when_returning_from_running_session() {
        let db = SqliteDatabase::open_in_memory().unwrap();
        let session = db.create_session("rust-study", 25, 5).unwrap();
        let mut state = TuiState::with_session(session, TuiConfig::default());

        state.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &db);
        state.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE), &db);

        let backend = TestBackend::new(100, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| render(frame, &state)).unwrap();
        let rendered = buffer_text(&terminal);

        assert!(rendered.contains("Active session will be abruptly ended!"));
    }
}
