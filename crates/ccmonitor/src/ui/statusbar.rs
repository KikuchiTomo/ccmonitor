use ccmon_core::model::SessionStatus;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use super::icons;
use super::theme::Theme;
use crate::app::{AppState, SortKey};
use crate::config::Config;

pub fn render_summary(
    f: &mut Frame,
    area: Rect,
    state: &mut AppState,
    cfg: &Config,
    theme: &Theme,
) {
    let icons = icons::pick(cfg.ascii);
    let sessions = &state.snapshot.sessions;
    let total = sessions.len();
    let working = sessions
        .iter()
        .filter(|s| s.status == SessionStatus::Working)
        .count();
    let input = sessions
        .iter()
        .filter(|s| s.status == SessionStatus::AwaitingInput)
        .count();
    let idle = sessions
        .iter()
        .filter(|s| s.status == SessionStatus::Idle)
        .count();

    let sort = match state.sort {
        SortKey::LastActive => "last-active",
        SortKey::Cwd => "cwd",
        SortKey::Status => "status",
    };

    let spinner = if working > 0 {
        icons.status_frame(SessionStatus::Working, state.frame, state.animate)
    } else {
        " "
    };

    let mut summary = vec![
        Span::styled(
            format!(" {} ", spinner),
            theme.status(SessionStatus::Working),
        ),
        Span::styled(format!("{} {}", icons.sessions, total), theme.fg_default()),
        Span::styled(" sessions", theme.meta()),
        Span::raw("   "),
        Span::styled(
            format!("{} {}", icons.working, working),
            theme.status(SessionStatus::Working),
        ),
        Span::styled(" working", theme.meta()),
        Span::raw("   "),
        Span::styled(
            format!("{} {}", icons.awaiting, input),
            theme.status(SessionStatus::AwaitingInput),
        ),
        Span::styled(" input", theme.meta()),
        Span::raw("   "),
        Span::styled(
            format!("{} {}", icons.idle, idle),
            theme.status(SessionStatus::Idle),
        ),
        Span::styled(" idle", theme.meta()),
        Span::raw("     "),
        Span::styled(format!("sort:{sort}"), theme.dim()),
    ];

    if state.editing_filter {
        summary.push(Span::raw("   "));
        summary.push(Span::styled(
            format!("filter: {}_", state.filter),
            theme.accent(),
        ));
    } else if !state.filter.is_empty() {
        summary.push(Span::raw("   "));
        summary.push(Span::styled(
            format!("filter:{}", state.filter),
            theme.dim(),
        ));
    }

    let mut lines = vec![Line::from(summary)];
    if !state.snapshot.errors.is_empty() {
        let mut spans = vec![Span::styled(
            " ! ",
            theme.status(SessionStatus::AwaitingInput),
        )];
        for (i, (n, m)) in state.snapshot.errors.iter().enumerate() {
            if i > 0 {
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(
                format!("{n}: {m}"),
                theme.status(SessionStatus::AwaitingInput),
            ));
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines), area);
}

pub fn render_hints(f: &mut Frame, area: Rect, _state: &AppState, theme: &Theme) {
    let line = Line::from(Span::styled(
        " q quit   r refresh   j/k move   s sort   f filter   g group   ? help",
        theme.dim(),
    ));
    f.render_widget(Paragraph::new(line), area);
}
