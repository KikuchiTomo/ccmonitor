mod icons;
mod sessions;
mod statusbar;
mod theme;
mod worktrees;

use std::io;
use std::time::Duration;

use anyhow::Result;
use ccmon_core::aggregator::{Aggregator, Snapshot};
use ccmon_core::model::SessionStatus;
use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::Paragraph;
use ratatui::Terminal;

use crate::app::{AppState, SortKey};
use crate::config::{Config, WorktreeSectionMode};
use crate::event::{spawn, Event};

pub async fn run(agg: Aggregator, cfg: Config) -> Result<()> {
    let mut initial = agg.collect().await;
    crate::enrich_branches(&mut initial).await;
    let mut state = AppState::new(initial);

    enable_raw_mode()?;
    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(out);
    let mut term = Terminal::new(backend)?;

    let mut rx = spawn(cfg.poll_interval());
    let theme = theme::Theme::for_name(&cfg.theme);

    loop {
        term.draw(|f| draw(f, &mut state, &cfg, &theme))?;
        let Some(ev) = rx.recv().await else { break };
        match ev {
            Event::Tick => {
                let mut snap = agg.collect().await;
                crate::enrich_branches(&mut snap).await;
                state.replace_snapshot(snap);
            }
            Event::AnimTick if state.animate => {
                state.frame = state.frame.wrapping_add(1);
            }
            Event::Term(crossterm::event::Event::Key(k)) => {
                handle_key(&mut state, k, &agg, &cfg).await
            }
            Event::Term(crossterm::event::Event::Mouse(m)) => handle_mouse(&mut state, m),
            Event::Term(crossterm::event::Event::Resize(_, _)) => {}
            _ => {}
        }
        if state.should_quit {
            break;
        }
    }

    disable_raw_mode().ok();
    execute!(
        term.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )
    .ok();
    term.show_cursor().ok();
    Ok(())
}

async fn handle_key(state: &mut AppState, k: KeyEvent, agg: &Aggregator, _cfg: &Config) {
    if k.kind != KeyEventKind::Press {
        return;
    }
    if state.editing_filter {
        match k.code {
            KeyCode::Esc => {
                state.editing_filter = false;
                state.filter.clear();
            }
            KeyCode::Enter => state.editing_filter = false,
            KeyCode::Backspace => {
                state.filter.pop();
            }
            KeyCode::Char(c) => state.filter.push(c),
            _ => {}
        }
        return;
    }
    let ctrl_c = k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c');
    if ctrl_c {
        state.should_quit = true;
        return;
    }
    match k.code {
        KeyCode::Char('q') | KeyCode::Esc => state.should_quit = true,
        KeyCode::Char('r') => state.replace_snapshot(agg.collect().await),
        KeyCode::Char('?') => state.show_help = !state.show_help,
        KeyCode::Char('j') | KeyCode::Down => move_sel(state, 1),
        KeyCode::Char('k') | KeyCode::Up => move_sel(state, -1),
        KeyCode::Char('s') => {
            state.sort = match state.sort {
                SortKey::LastActive => SortKey::Cwd,
                SortKey::Cwd => SortKey::Status,
                SortKey::Status => SortKey::LastActive,
            }
        }
        KeyCode::Char('f') => {
            state.editing_filter = true;
            state.filter.clear();
        }
        KeyCode::Char('g') => state.group_by_worktree = !state.group_by_worktree,
        KeyCode::Char('a') => state.animate = !state.animate,
        _ => {}
    }
}

fn handle_mouse(state: &mut AppState, m: MouseEvent) {
    match m.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            if let Some(idx) = state.session_index_at(m.row) {
                state.selected = idx;
            }
        }
        MouseEventKind::ScrollUp => move_sel(state, -1),
        MouseEventKind::ScrollDown => move_sel(state, 1),
        _ => {}
    }
}

fn move_sel(state: &mut AppState, d: i32) {
    let len = state.visible_sessions_len();
    if len == 0 {
        return;
    }
    let cur = state.selected as i32;
    let new = (cur + d).rem_euclid(len as i32);
    state.selected = new as usize;
}

fn draw(f: &mut ratatui::Frame, state: &mut AppState, cfg: &Config, theme: &theme::Theme) {
    let show_wt = match cfg.worktree_section {
        WorktreeSectionMode::Always => true,
        WorktreeSectionMode::Never => false,
        WorktreeSectionMode::Auto => !state.snapshot.worktrees.is_empty(),
    };
    let summary_h = if !state.snapshot.errors.is_empty() {
        2
    } else {
        1
    };
    // We compute the inner width from the full frame width minus the borders
    // (1 each side). This drives narrow vs. wide layout decisions.
    let inner_w = f.area().width.saturating_sub(2);
    let rows_per = sessions::rows_per_session(inner_w);
    let header_h = if sessions::has_header(inner_w) { 1 } else { 0 };
    let visible = state.visible_sessions_len().max(1) as u16;
    // narrow mode inserts a blank between sessions, so we already over-counted
    // by rows_per for one session; subtract one separator since the last row
    // has no trailing blank.
    let body_rows = if rows_per > 1 {
        visible * rows_per - 1
    } else {
        visible
    };
    let sess_h = body_rows + header_h + 2; // borders
    let wt_h = state.snapshot.worktrees.len().max(1) as u16 + 3;

    // A 1-line gap separates the summary from the first section so the eye
    // gets a beat of whitespace before the dense table.
    let constraints: Vec<Constraint> = if show_wt {
        vec![
            Constraint::Length(summary_h),
            Constraint::Length(1),
            Constraint::Length(sess_h),
            Constraint::Length(wt_h),
            Constraint::Min(0),
            Constraint::Length(1),
        ]
    } else {
        vec![
            Constraint::Length(summary_h),
            Constraint::Length(1),
            Constraint::Length(sess_h),
            Constraint::Min(0),
            Constraint::Length(1),
        ]
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(f.area());

    let (sess_area, wt_area, hints_area) = if show_wt {
        (chunks[2], Some(chunks[3]), chunks[5])
    } else {
        (chunks[2], None, chunks[4])
    };
    sessions::render(f, sess_area, state, cfg, theme);
    if let Some(a) = wt_area {
        worktrees::render(f, a, state, cfg, theme);
    } else {
        state.worktrees_rect = None;
    }
    statusbar::render_summary(f, chunks[0], state, cfg, theme);
    statusbar::render_hints(f, hints_area, state, theme);

    if state.show_help {
        render_help(f, theme);
    }
}

fn render_help(f: &mut ratatui::Frame, theme: &theme::Theme) {
    use ratatui::layout::Rect;
    use ratatui::widgets::{Block, Borders};
    let area = f.area();
    let w = 50.min(area.width.saturating_sub(4));
    let h = 12.min(area.height.saturating_sub(4));
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let rect = Rect {
        x,
        y,
        width: w,
        height: h,
    };
    let text: Vec<&str> = vec![
        "q / Esc / Ctrl-C   quit",
        "r                  refresh",
        "j / k              move selection",
        "s                  cycle sort",
        "f                  filter (Esc to clear)",
        "g                  group by worktree",
        "?                  toggle this help",
    ];
    let para = Paragraph::new(text.join("\n"))
        .style(theme.fg_default())
        .block(Block::default().borders(Borders::ALL).title(" help "));
    f.render_widget(ratatui::widgets::Clear, rect);
    f.render_widget(para, rect);
}

/// Used by `--once`.
pub fn print_plain(snap: &Snapshot, cfg: &Config) {
    let theme = theme::Theme::for_name(&cfg.theme);
    let _ = theme;
    println!("sessions ({}):", snap.sessions.len());
    for s in &snap.sessions {
        let status = match s.status {
            SessionStatus::Working => "working",
            SessionStatus::Idle => "idle",
            SessionStatus::AwaitingInput => "input",
            SessionStatus::Unknown => "?",
        };
        let branch = s
            .worktree
            .as_ref()
            .and_then(|w| w.branch.as_deref())
            .unwrap_or("-");
        let tmux = s
            .tmux
            .as_ref()
            .map(|t| format!("{}:{}", t.session, t.window_name))
            .unwrap_or_else(|| "-".into());
        println!(
            "  {:<6}  pid={}  cwd={}  branch={}  tmux={}  last={}",
            status,
            s.pid,
            s.cwd.display(),
            branch,
            tmux,
            short_age(s.updated_at),
        );
    }
    if !snap.worktrees.is_empty() {
        println!("worktrees ({}):", snap.worktrees.len());
        for w in &snap.worktrees {
            println!(
                "  {} {}  {} sessions",
                w.branch.as_deref().unwrap_or("(detached)"),
                w.path.display(),
                w.linked_sessions.len()
            );
        }
    }
    if !snap.errors.is_empty() {
        eprintln!("errors:");
        for (n, m) in &snap.errors {
            eprintln!("  {n}: {m}");
        }
    }
}

pub(crate) fn short_age(t: Option<std::time::SystemTime>) -> String {
    use std::time::SystemTime;
    let Some(t) = t else { return "-".into() };
    let Ok(d) = SystemTime::now().duration_since(t) else {
        return "-".into();
    };
    let s = d.as_secs();
    if s < 60 {
        "<1m".into()
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else if s < 86400 {
        format!("{}h", s / 3600)
    } else {
        format!("{}d", s / 86400)
    }
}

#[allow(dead_code)]
fn _dummy_duration() -> Duration {
    Duration::from_secs(0)
}
