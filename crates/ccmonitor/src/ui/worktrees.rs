use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use super::icons;
use super::theme::Theme;
use crate::app::AppState;
use crate::config::Config;

pub fn render(f: &mut Frame, area: Rect, state: &mut AppState, cfg: &Config, theme: &Theme) {
    let icons = icons::pick(cfg.ascii);
    let title = format!(" {} worktrees ", icons.folder);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(title, theme.accent()));
    let inner = block.inner(area);
    f.render_widget(block, area);

    use ratatui::style::Modifier;
    let header_style = theme.dim().add_modifier(Modifier::BOLD);

    // icon(1) + "  " + branch + "  " + path + "  " + sessions(8) = 1+2+B+2+P+2+8 = 15+B+P
    let avail = (inner.width as usize).saturating_sub(15);
    let branch_w = (avail * 30 / 100).clamp(10, 28);
    let path_w = avail.saturating_sub(branch_w).max(12);

    let header = Line::from(vec![
        Span::styled(" ", header_style),
        Span::raw("  "),
        Span::styled(pad("BRANCH", branch_w), header_style),
        Span::raw("  "),
        Span::styled(pad("PATH", path_w), header_style),
        Span::raw("  "),
        Span::styled(pad("SESSIONS", 8), header_style),
    ]);

    let rows = state
        .snapshot
        .worktrees
        .iter()
        .map(|w| {
            let branch = w
                .branch
                .clone()
                .unwrap_or_else(|| "(detached)".to_string());
            let count = w.linked_sessions.len();
            let count_str = if count == 0 {
                "─ ".into()
            } else {
                format!("{count} sess")
            };
            Line::from(vec![
                Span::styled(icons.folder.to_string(), theme.folder_icon()),
                Span::raw("  "),
                Span::styled(truncate(&branch, branch_w), theme.branch_icon(true)),
                Span::raw("  "),
                Span::styled(truncate(&w.path.display().to_string(), path_w), theme.fg_default()),
                Span::raw("  "),
                Span::styled(count_str, theme.meta()),
            ])
        });

    let lines: Vec<Line> = std::iter::once(header).chain(rows).collect();
    f.render_widget(Paragraph::new(lines), inner);
    state.worktrees_rect = Some(inner);
}

fn pad(s: &str, n: usize) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w >= n {
        return truncate(s, n);
    }
    let mut out = String::from(s);
    out.extend(std::iter::repeat_n(' ', n - w));
    out
}

fn truncate(s: &str, n: usize) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w <= n {
        let mut out = String::from(s);
        out.extend(std::iter::repeat_n(' ', n - w));
        return out;
    }
    let mut out = String::new();
    let mut acc = 0usize;
    for c in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if acc + cw + 1 > n {
            break;
        }
        out.push(c);
        acc += cw;
    }
    out.push('…');
    while unicode_width::UnicodeWidthStr::width(out.as_str()) < n {
        out.push(' ');
    }
    out
}
