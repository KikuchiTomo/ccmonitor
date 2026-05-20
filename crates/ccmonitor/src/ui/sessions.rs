use ccmon_core::model::Session;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use super::icons;
use super::theme::Theme;
use crate::app::AppState;
use crate::config::Config;

pub fn render(f: &mut Frame, area: Rect, state: &AppState, cfg: &Config, theme: &Theme) {
    let icons = icons::pick(cfg.ascii);
    let title = format!(" {} sessions ", icons.sessions);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(title, theme.accent()));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let sessions = state.visible_sessions();
    let mut lines: Vec<Line<'_>> = Vec::new();
    let w = inner.width as usize;
    let narrow = w < NARROW_THRESHOLD;

    if !narrow {
        let cols = column_widths(w);
        lines.push(header_line(theme, cols));
        for (i, s) in sessions.iter().enumerate() {
            let selected = i == state.selected;
            lines.push(format_line(s, selected, theme, cfg, cols, state.anim_frame()));
        }
    } else {
        for (i, s) in sessions.iter().enumerate() {
            let selected = i == state.selected;
            push_compact_lines(&mut lines, s, selected, theme, cfg, w, state.anim_frame());
            if i + 1 != sessions.len() {
                lines.push(Line::from(Span::raw("")));
            }
        }
    }

    if sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            "  (no sessions detected)",
            theme.dim(),
        )));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

const NARROW_THRESHOLD: usize = 70;

/// How many text rows each session takes in the current layout. Used by the
/// outer layout to size the sessions block.
pub fn rows_per_session(inner_width: u16) -> u16 {
    if (inner_width as usize) < NARROW_THRESHOLD {
        // Two info lines plus one blank separator between sessions.
        3
    } else {
        1
    }
}

/// Whether a header row is shown.
pub fn has_header(inner_width: u16) -> bool {
    (inner_width as usize) >= NARROW_THRESHOLD
}

fn push_compact_lines<'a>(
    lines: &mut Vec<Line<'a>>,
    s: &'a ccmon_core::model::Session,
    selected: bool,
    theme: &Theme,
    cfg: &Config,
    width: usize,
    frame: u64,
) {
    let icons = icons::pick(cfg.ascii);
    let tmux = s
        .tmux
        .as_ref()
        .map(|t| format!("{}:{}", t.session, t.window_name))
        .unwrap_or_else(|| "-".into());
    let branch = s
        .worktree
        .as_ref()
        .and_then(|w| w.branch.as_deref())
        .or(s.branch_fallback.as_deref())
        .unwrap_or("-")
        .to_string();
    let cwd = compact_path(&s.cwd.to_string_lossy());
    let age = crate::ui::short_age(s.updated_at);

    // line 1: status icon · branch · age (right-aligned)
    let head_used = 1 + 1 + 2 + 2 + age.chars().count(); // "[ ][ic]  [branch]  [age]"
    let branch_room = width.saturating_sub(head_used).max(6);
    let line1 = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            icons.status_frame(s.status, frame).to_string(),
            theme.status(s.status),
        ),
        Span::raw("  "),
        Span::styled(fit(&branch, branch_room, frame), theme.accent()),
        Span::raw("  "),
        Span::styled(age, theme.meta()),
    ]);

    // line 2: tmux · cwd
    let lead = 4; // "    "
    let tmux_w = (width.saturating_sub(lead) / 3).clamp(8, 22);
    let cwd_w = width.saturating_sub(lead + tmux_w + 2).max(8);
    let line2 = Line::from(vec![
        Span::raw("    "),
        Span::styled(fit(&tmux, tmux_w, frame), theme.meta()),
        Span::raw("  "),
        Span::styled(fit(&cwd, cwd_w, frame), theme.fg_default()),
    ]);

    let (line1, line2) = if selected {
        (line1.style(theme.selected()), line2.style(theme.selected()))
    } else {
        (line1, line2)
    };

    lines.push(line1);
    lines.push(line2);
}

#[derive(Clone, Copy)]
struct Cols {
    tmux: usize,
    branch: usize,
    cwd: usize,
    age: usize,
}

/// Distributes the inner width across the flexible columns. Fixed overhead is
/// the status icon, the leading space, the age column, and the 4 inter-column
/// spacers (2 cols each).
fn column_widths(inner_width: usize) -> Cols {
    const FIXED_AGE: usize = 5;
    const SPACERS: usize = 2 * 4;
    const ICONS: usize = 1 /* lead */ + 1 /* status */;
    let fixed = FIXED_AGE + SPACERS + ICONS;
    let avail = inner_width.saturating_sub(fixed);

    if avail < 24 {
        let third = avail / 3;
        return Cols {
            tmux: third.max(6),
            branch: third.max(6),
            cwd: avail.saturating_sub(2 * third).max(6),
            age: FIXED_AGE,
        };
    }

    let tmux = (avail * 22 / 100).clamp(10, 28);
    let branch = (avail * 26 / 100).clamp(10, 32);
    let cwd = avail.saturating_sub(tmux + branch).max(12);
    Cols { tmux, branch, cwd, age: FIXED_AGE }
}

fn header_line<'a>(theme: &Theme, c: Cols) -> Line<'a> {
    use ratatui::style::Modifier;
    let style = theme.dim().add_modifier(Modifier::BOLD);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("S", style),
        Span::raw("  "),
        Span::styled(fixed("TMUX", c.tmux), style),
        Span::raw("  "),
        Span::styled(fixed("BRANCH", c.branch), style),
        Span::raw("  "),
        Span::styled(fixed("CWD", c.cwd), style),
        Span::raw("  "),
        Span::styled(fixed("AGE", c.age), style),
    ])
}

fn format_line<'a>(
    s: &'a Session,
    selected: bool,
    theme: &Theme,
    cfg: &Config,
    c: Cols,
    frame: u64,
) -> Line<'a> {
    let icons = icons::pick(cfg.ascii);
    let tmux = s
        .tmux
        .as_ref()
        .map(|t| format!("{}:{}", t.session, t.window_name))
        .unwrap_or_else(|| "-".into());
    let branch = s
        .worktree
        .as_ref()
        .and_then(|w| w.branch.as_deref())
        .or(s.branch_fallback.as_deref())
        .unwrap_or("-")
        .to_string();
    let cwd = compact_path(&s.cwd.to_string_lossy());
    let age = crate::ui::short_age(s.updated_at);

    let spans = vec![
        Span::raw(" "),
        Span::styled(icons.status_frame(s.status, frame).to_string(), theme.status(s.status)),
        Span::raw("  "),
        Span::styled(fit(&tmux, c.tmux, frame), theme.meta()),
        Span::raw("  "),
        Span::styled(fit(&branch, c.branch, frame), theme.accent()),
        Span::raw("  "),
        Span::styled(fit(&cwd, c.cwd, frame), theme.fg_default()),
        Span::raw("  "),
        Span::styled(fixed(&age, c.age), theme.meta()),
    ];

    let mut line = Line::from(spans);
    if selected {
        line = line.style(theme.selected());
    }
    line
}

/// Pad to `n` columns, or marquee-scroll if the string is too long.
fn fit(s: &str, n: usize, frame: u64) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w <= n {
        return fixed(s, n);
    }
    // Advance one column every ~3 anim ticks (~360 ms). Insert a 4-char gap so
    // the start of the string is visibly separated from its tail when it wraps.
    let gap = "    ";
    let padded: String = format!("{s}{gap}");
    let chars: Vec<char> = padded.chars().collect();
    let total = chars.len();
    let step = (frame / 3) as usize % total;
    let mut out = String::with_capacity(n);
    let mut acc = 0;
    let mut i = step;
    while acc < n {
        let c = chars[i % total];
        let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if cw == 0 {
            i += 1;
            continue;
        }
        if acc + cw > n {
            out.push(' ');
            acc += 1;
        } else {
            out.push(c);
            acc += cw;
            i += 1;
        }
    }
    out
}

fn fixed(s: &str, n: usize) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w == n {
        s.to_string()
    } else if w < n {
        let mut out = String::from(s);
        out.extend(std::iter::repeat_n(' ', n - w));
        out
    } else {
        let mut out = String::new();
        let mut acc = 0;
        for c in s.chars() {
            let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
            if acc + cw + 1 > n {
                break;
            }
            out.push(c);
            acc += cw;
        }
        out.push('…');
        out
    }
}

fn compact_path(p: &str) -> String {
    let home = dirs::home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !home.is_empty() && p.starts_with(&home) {
        return format!("~{}", &p[home.len()..]);
    }
    p.to_string()
}
