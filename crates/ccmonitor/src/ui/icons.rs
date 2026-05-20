use ccmon_core::model::SessionStatus;

pub struct Icons {
    /// Static glyph for a working session (used when animation is off).
    pub working: &'static str,
    /// Static glyph for a session awaiting input.
    pub awaiting: &'static str,
    pub idle: &'static str,
    pub unknown: &'static str,
    pub sessions: &'static str,
    /// Marker shown before a branch name that came from a worktree we
    /// recognised in the current repo (the strongest signal).
    pub branch_linked: &'static str,
    /// Marker shown before a branch name we recovered by running `git -C` in
    /// the session's cwd — the session lives outside the local repo, so we
    /// only have a branch name, not a worktree row.
    pub branch_loose: &'static str,
    /// Placeholder when no branch can be resolved at all.
    pub branch_none: &'static str,
    /// Marker for the tmux location column (`session:window`).
    pub tmux: &'static str,
    /// Marker for a worktree row / the worktrees section title.
    pub folder: &'static str,
    /// Clock glyph shown next to "time since last activity".
    pub clock: &'static str,
    pub spinner: &'static [&'static str],
}

pub const NERD: Icons = Icons {
    working: "●",
    awaiting: "◆",
    idle: "○",
    unknown: "·",
    sessions: "\u{F0966}",
    branch_linked: "\u{F02A2}", // nf-md-git (logo)
    branch_loose: "\u{F062C}",  // nf-md-source-branch
    branch_none: "—",
    tmux: "\u{F0A04}",          // nf-md-console_line
    folder: "\u{F024B}",        // nf-md-folder
    clock: "\u{F0150}",         // nf-md-clock_outline
    spinner: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
};

pub const ASCII: Icons = Icons {
    working: "*",
    awaiting: "!",
    idle: "o",
    unknown: ".",
    sessions: "#",
    branch_linked: "*",
    branch_loose: "+",
    branch_none: "-",
    tmux: ">",
    folder: "D",
    clock: "~",
    spinner: &["|", "/", "-", "\\"],
};

impl Icons {
    /// Picks the glyph for `s`. When `animate` is true, Working cycles through
    /// the spinner and AwaitingInput blinks. Otherwise the static glyph is
    /// returned, so the display looks intentional rather than "paused mid-spin".
    pub fn status_frame(&self, s: SessionStatus, frame: u64, animate: bool) -> &'static str {
        if !animate {
            return self.static_for(s);
        }
        match s {
            SessionStatus::Working => {
                let i = (frame as usize) % self.spinner.len();
                self.spinner[i]
            }
            SessionStatus::AwaitingInput => {
                if (frame / 4).is_multiple_of(2) {
                    self.awaiting
                } else {
                    " "
                }
            }
            SessionStatus::Idle => self.idle,
            SessionStatus::Unknown => self.unknown,
        }
    }

    fn static_for(&self, s: SessionStatus) -> &'static str {
        match s {
            SessionStatus::Working => self.working,
            SessionStatus::AwaitingInput => self.awaiting,
            SessionStatus::Idle => self.idle,
            SessionStatus::Unknown => self.unknown,
        }
    }
}

pub fn pick(ascii: bool) -> &'static Icons {
    if ascii {
        &ASCII
    } else {
        &NERD
    }
}
