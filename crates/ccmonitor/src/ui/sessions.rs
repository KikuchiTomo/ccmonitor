use ccmon_core::model::Session;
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
    let title = format!(" {} sessions ", icons.sessions);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(title, theme.accent()));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let w = inner.width as usize;
    let narrow = w < NARROW_THRESHOLD;
    let sessions = state.visible_sessions();
    let mut lines: Vec<Line<'_>> = Vec::new();

    if !narrow {
        let cols = column_widths(w);
        lines.push(header_line(theme, cols));
        for (i, s) in sessions.iter().enumerate() {
            let selected = i == state.selected;
            lines.push(format_line(
                s,
                selected,
                theme,
                cfg,
                cols,
                state.frame,
                state.animate,
            ));
        }
    } else {
        for (i, s) in sessions.iter().enumerate() {
            let selected = i == state.selected;
            push_compact_lines(
                &mut lines,
                s,
                selected,
                theme,
                cfg,
                w,
                state.frame,
                state.animate,
            );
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

    // Record geometry for mouse hit-testing on the next event. Mutations are
    // deferred until after the borrow of `state` taken by `visible_sessions`
    // has been released.
    state.sessions_rect = Some(inner);
    state.sessions_has_header = !narrow;
    state.rows_per_session = if narrow { 4 } else { 1 };
}

const NARROW_THRESHOLD: usize = 70;

/// How many text rows each session takes in the current layout. Used by the
/// outer layout to size the sessions block. Narrow mode renders three info
/// rows per session (status, tmux, cwd) plus a blank separator between them.
pub fn rows_per_session(inner_width: u16) -> u16 {
    if (inner_width as usize) < NARROW_THRESHOLD {
        4
    } else {
        1
    }
}

/// Whether a header row is shown.
pub fn has_header(inner_width: u16) -> bool {
    (inner_width as usize) >= NARROW_THRESHOLD
}

#[allow(clippy::too_many_arguments)]
fn push_compact_lines<'a>(
    lines: &mut Vec<Line<'a>>,
    s: &'a ccmon_core::model::Session,
    selected: bool,
    theme: &Theme,
    cfg: &Config,
    width: usize,
    frame: u64,
    animate: bool,
) {
    let icons = icons::pick(cfg.ascii);
    let tmux_text = s
        .tmux
        .as_ref()
        .map(|t| format!("{}:{}", t.session, t.window_name))
        .unwrap_or_else(|| "-".into());
    let bm = branch_marker(s, icons);
    let cwd_text = compact_path(&s.cwd.to_string_lossy());
    let age_text = crate::ui::short_age(s.updated_at);

    // Line 1: status icon · branch ............................... age
    //   The age right-aligns; branch expands into the remaining room.
    let age_w =
        1 /* clock icon */ + 2 /* gap */ + unicode_width::UnicodeWidthStr::width(age_text.as_str());
    let head_w = 1 /* status */ + 2 /* gap */;
    let branch_marker_w = 1 + 2; // icon + 2-space gap
    let right_pad = 2; // gap before age
    let branch_room = width
        .saturating_sub(head_w + branch_marker_w + right_pad + age_w)
        .max(6);
    let branch_text = fit(&bm.text, branch_room, frame, animate);
    let line1 = Line::from(vec![
        Span::styled(
            icons.status_frame(s.status, frame, animate).to_string(),
            theme.status(s.status),
        ),
        Span::raw("  "),
        Span::styled(
            bm.marker.to_string(),
            theme.branch_icon(bm.kind.is_linked()),
        ),
        Span::raw("  "),
        Span::styled(branch_text, bm.style(theme)),
        Span::raw("  "),
        Span::styled(icons.clock.to_string(), theme.clock_icon()),
        Span::raw("  "),
        Span::styled(age_text, theme.meta()),
    ]);

    // Lines 2 & 3: tree-style continuation. Middle rows use a vertical bar,
    // the last row uses an L-corner to close out the session group.
    let (mid, last) = if cfg.ascii {
        ("|", "`")
    } else {
        ("│", "└")
    };
    let cont_lead = 3; // "│  " or "└  "
    let cell_lead = 1 /* icon */ + 2 /* "  " */;
    let body_room = width.saturating_sub(cont_lead + cell_lead).max(6);
    let line2 = Line::from(vec![
        Span::styled(mid, theme.dim()),
        Span::raw("  "),
        Span::styled(icons.tmux.to_string(), theme.tmux_icon()),
        Span::raw("  "),
        Span::styled(fit(&tmux_text, body_room, frame, animate), theme.meta()),
    ]);

    let line3 = Line::from(vec![
        Span::styled(last, theme.dim()),
        Span::raw("  "),
        Span::styled(icons.folder.to_string(), theme.folder_icon()),
        Span::raw("  "),
        Span::styled(
            fit(&cwd_text, body_room, frame, animate),
            theme.fg_default(),
        ),
    ]);

    let (line1, line2, line3) = if selected {
        (
            line1.style(theme.selected()),
            line2.style(theme.selected()),
            line3.style(theme.selected()),
        )
    } else {
        (line1, line2, line3)
    };

    lines.push(line1);
    lines.push(line2);
    lines.push(line3);
}

#[derive(Clone, Copy)]
struct Cols {
    tmux: usize,
    branch: usize,
    cwd: usize,
    age: usize,
}

/// Distributes the inner width across the flexible columns. The age column
/// holds a clock icon plus the short age string (`<1m`, `12m`, `2h`, …), and
/// the line ends with a trailing space so the right border has breathing room.
fn column_widths(inner_width: usize) -> Cols {
    const FIXED_AGE: usize = 7; // icon + "  " + up to 4 chars of age
    const SPACERS: usize = 2 * 4;
    const ICONS: usize = 1; // status icon, no leading indent (the border draws it)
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
    Cols {
        tmux,
        branch,
        cwd,
        age: FIXED_AGE,
    }
}

fn header_line<'a>(theme: &Theme, c: Cols) -> Line<'a> {
    use ratatui::style::Modifier;
    let style = theme.dim().add_modifier(Modifier::BOLD);
    Line::from(vec![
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
    animate: bool,
) -> Line<'a> {
    let icons = icons::pick(cfg.ascii);
    let tmux_text = s
        .tmux
        .as_ref()
        .map(|t| format!("{}:{}", t.session, t.window_name))
        .unwrap_or_else(|| "-".into());
    let bm = branch_marker(s, icons);
    let cwd_text = compact_path(&s.cwd.to_string_lossy());
    let age_text = crate::ui::short_age(s.updated_at);

    // Each column reserves 3 columns for "icon + two spaces"; the remainder
    // belongs to the text and shrinks/marquees within it.
    let tmux_inner = c.tmux.saturating_sub(3);
    let branch_inner = c.branch.saturating_sub(3);
    let cwd_inner = c.cwd.saturating_sub(3);
    let age_inner = c.age.saturating_sub(3);

    let spans = vec![
        Span::styled(
            icons.status_frame(s.status, frame, animate).to_string(),
            theme.status(s.status),
        ),
        Span::raw("  "),
        Span::styled(icons.tmux.to_string(), theme.tmux_icon()),
        Span::raw("  "),
        Span::styled(fit(&tmux_text, tmux_inner, frame, animate), theme.meta()),
        Span::raw("  "),
        Span::styled(
            bm.marker.to_string(),
            theme.branch_icon(bm.kind.is_linked()),
        ),
        Span::raw("  "),
        Span::styled(fit(&bm.text, branch_inner, frame, animate), bm.style(theme)),
        Span::raw("  "),
        Span::styled(icons.folder.to_string(), theme.folder_icon()),
        Span::raw("  "),
        Span::styled(
            fit(&cwd_text, cwd_inner, frame, animate),
            theme.fg_default(),
        ),
        Span::raw("  "),
        Span::styled(icons.clock.to_string(), theme.clock_icon()),
        Span::raw("  "),
        Span::styled(fixed(&age_text, age_inner), theme.meta()),
    ];

    let mut line = Line::from(spans);
    if selected {
        line = line.style(theme.selected());
    }
    line
}

/// Pad to `n` columns. If the string is too long, marquee-scroll it (when
/// animation is on) or truncate with an ellipsis (when off).
fn fit(s: &str, n: usize, frame: u64, animate: bool) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w <= n {
        return fixed(s, n);
    }
    if !animate {
        return ellipsize(s, n);
    }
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

fn ellipsize(s: &str, n: usize) -> String {
    if n == 0 {
        return String::new();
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

struct BranchMarker {
    marker: &'static str,
    text: String,
    kind: BranchKind,
}

enum BranchKind {
    /// Branch came from a worktree row we know about in the local repo.
    Linked,
    /// Branch resolved via `git -C <cwd>` because the session is outside our
    /// repo. Weaker signal: we know the branch but not the worktree row.
    Loose,
    None,
}

impl BranchKind {
    fn is_linked(&self) -> bool {
        matches!(self, BranchKind::Linked)
    }
}

impl BranchMarker {
    fn style(&self, theme: &Theme) -> ratatui::style::Style {
        match self.kind {
            BranchKind::Linked => theme.accent(),
            BranchKind::Loose => theme.meta(),
            BranchKind::None => theme.dim(),
        }
    }
}

fn branch_marker(s: &ccmon_core::model::Session, icons: &icons::Icons) -> BranchMarker {
    if let Some(w) = &s.worktree {
        BranchMarker {
            marker: icons.branch_linked,
            text: w.branch.clone().unwrap_or_else(|| "(detached)".into()),
            kind: BranchKind::Linked,
        }
    } else if let Some(b) = &s.branch_fallback {
        BranchMarker {
            marker: icons.branch_loose,
            text: b.clone(),
            kind: BranchKind::Loose,
        }
    } else {
        BranchMarker {
            marker: icons.branch_none,
            text: String::new(),
            kind: BranchKind::None,
        }
    }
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
