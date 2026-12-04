use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, ListState, Paragraph},
    Frame,
};

use crate::services::{art_for, format_clock_lines, SessionType};
use crate::tui::state::{PhaseState, PickerState, Screen, TimerScreenState, TuiState};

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
                "Select or create a session",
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
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(if picker.creating {
            vec![Constraint::Min(5), Constraint::Length(3)]
        } else {
            vec![Constraint::Min(5)]
        })
        .split(area);

    let items: Vec<ListItem> = if picker.sessions.is_empty() {
        vec![ListItem::new(Span::styled(
            "No saved sessions yet. Enter a name below to create one.",
            Style::default().fg(Color::DarkGray),
        ))]
    } else {
        picker
            .sessions
            .iter()
            .map(|session| {
                ListItem::new(format!(
                    "{} (completed {} times)",
                    session.name, session.completed_count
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

    if picker.creating {
        let input = Paragraph::new(format!("{}_", picker.new_name))
            .style(Style::default().fg(Color::Yellow))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" New Session Name (Enter to create, Esc to cancel) "),
            );
        frame.render_widget(input, chunks[1]);
    }
}

fn render_timer(frame: &mut Frame, area: Rect, timer_state: &TimerScreenState, is_minimal: bool) {
    let show_prompt = timer_state.phase_state != PhaseState::Running;
    let body_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(if show_prompt {
            vec![Constraint::Min(10), Constraint::Length(3)]
        } else {
            vec![Constraint::Min(10)]
        })
        .split(area);

    let main_area = body_chunks[0];
    let (minutes, seconds) = timer_state.timer.remaining_minutes_and_seconds();
    let clock_color = if timer_state.timer.is_paused() {
        Color::Yellow
    } else {
        match timer_state.timer.phase() {
            SessionType::Session => Color::Cyan,
            SessionType::Break => Color::Magenta,
        }
    };

    if !is_minimal && main_area.width >= 80 && main_area.height >= 13 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(42), Constraint::Length(38)])
            .split(main_area);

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
        let show_art = !is_minimal && main_area.height >= 10 + art_height;

        if show_art {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(10), Constraint::Min(art_height)])
                .split(main_area);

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
                main_area,
                minutes,
                seconds,
                timer_state.timer.progress_ratio(),
                clock_color,
            );
        }
    }

    if show_prompt {
        let prompt_text = match timer_state.phase_state {
            PhaseState::PromptStartSession => {
                "Start focus session?  [Enter / y] Start   [n / q] Quit"
            }
            PhaseState::PromptStartBreak => {
                "Session complete! Start break?  [Enter / y] Break   [s] Skip break   [n / q] Quit"
            }
            PhaseState::Running => "",
        };
        let prompt = Paragraph::new(prompt_text)
            .alignment(Alignment::Center)
            .style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
            .block(Block::default().borders(Borders::ALL).title(" Ready "));
        frame.render_widget(prompt, body_chunks[1]);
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
    let hints = match &state.screen {
        Screen::SessionPicker(picker) if picker.creating => {
            "Type name  |  [Enter] Create  |  [Esc] Cancel"
        }
        Screen::SessionPicker(_) => {
            "[↑/↓ or j/k] Move  |  [Enter] Select  |  [n] New session  |  [q] Quit"
        }
        Screen::Timer(timer_state) => match timer_state.phase_state {
            PhaseState::PromptStartSession => "[Enter / y] Start session  |  [n / q] Quit",
            PhaseState::Running => "[Space / p] Pause/Resume  |  [s] Skip phase  |  [q] Quit",
            PhaseState::PromptStartBreak => {
                "[Enter / y] Start break  |  [s] Skip break  |  [n / q] Quit"
            }
        },
    };

    let content = match &state.status_message {
        Some(msg) => Line::from(vec![
            Span::styled(
                format!("{msg}   "),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(hints, Style::default().fg(Color::DarkGray)),
        ]),
        None => Line::from(Span::styled(hints, Style::default().fg(Color::DarkGray))),
    };

    let footer = Paragraph::new(content)
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    frame.render_widget(footer, area);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::{backend::TestBackend, Terminal};

    use super::*;
    use crate::db::{Session, SessionRepository, SqliteDatabase};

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
            },
            Duration::from_secs(25 * 60),
            Duration::from_secs(5 * 60),
            false,
            false,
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
        let session = db.create_session("rust-study").unwrap();
        let mut state = TuiState::with_session(
            session,
            Duration::from_secs(1),
            Duration::from_secs(5 * 60),
            false,
            false,
        );
        state.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &db);
        state.tick(Duration::from_secs(1), &db);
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
    fn renders_session_picker_with_saved_sessions() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();

        let state = TuiState::with_picker(
            vec![
                Session {
                    id: 1,
                    name: "alpha".to_owned(),
                    completed_count: 2,
                },
                Session {
                    id: 2,
                    name: "beta".to_owned(),
                    completed_count: 0,
                },
            ],
            Duration::from_secs(25 * 60),
            Duration::from_secs(5 * 60),
            false,
            false,
        );

        terminal.draw(|frame| render(frame, &state)).unwrap();
        let rendered = buffer_text(&terminal);

        assert!(rendered.contains("Saved Sessions"));
        assert!(rendered.contains("alpha (completed 2 times)"));
        assert!(rendered.contains("beta (completed 0 times)"));
    }
}
