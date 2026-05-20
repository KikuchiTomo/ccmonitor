use ccmon_core::aggregator::Snapshot;
use ccmon_core::model::SessionStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    LastActive,
    Cwd,
    Status,
}

pub struct AppState {
    pub snapshot: Snapshot,
    pub selected: usize,
    pub sort: SortKey,
    pub filter: String,
    pub editing_filter: bool,
    pub group_by_worktree: bool,
    pub show_help: bool,
    pub should_quit: bool,
    /// Animation frame counter, advanced on every AnimTick.
    pub frame: u64,
    /// When false, the frame counter is held at 0 so spinners and marquees do
    /// not animate. Toggle with the `a` key.
    pub animate: bool,
}

impl AppState {
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            selected: 0,
            sort: SortKey::LastActive,
            filter: String::new(),
            editing_filter: false,
            group_by_worktree: false,
            show_help: false,
            should_quit: false,
            frame: 0,
            animate: false,
        }
    }

    /// The frame value that the UI should use. Held at 0 when animation is off
    /// so spinner glyphs render as a stable first frame and marquee text shows
    /// the head of each string.
    pub fn anim_frame(&self) -> u64 {
        if self.animate {
            self.frame
        } else {
            0
        }
    }

    pub fn replace_snapshot(&mut self, snap: Snapshot) {
        let prev_len = self.visible_sessions_len();
        self.snapshot = snap;
        let new_len = self.visible_sessions_len();
        if new_len == 0 {
            self.selected = 0;
        } else if self.selected >= new_len {
            self.selected = new_len - 1;
        } else if prev_len == 0 {
            self.selected = 0;
        }
    }

    pub fn visible_sessions(&self) -> Vec<&ccmon_core::model::Session> {
        let mut v: Vec<_> = self
            .snapshot
            .sessions
            .iter()
            .filter(|s| self.matches_filter(s))
            .collect();
        match self.sort {
            SortKey::LastActive => {
                v.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
            }
            SortKey::Cwd => v.sort_by(|a, b| a.cwd.cmp(&b.cwd)),
            SortKey::Status => v.sort_by_key(|s| status_rank(s.status)),
        }
        v
    }

    pub fn visible_sessions_len(&self) -> usize {
        self.visible_sessions().len()
    }

    fn matches_filter(&self, s: &ccmon_core::model::Session) -> bool {
        if self.filter.is_empty() {
            return true;
        }
        let needle = self.filter.to_ascii_lowercase();
        let cwd = s.cwd.to_string_lossy().to_ascii_lowercase();
        let branch = s
            .worktree
            .as_ref()
            .and_then(|w| w.branch.as_deref())
            .unwrap_or("")
            .to_ascii_lowercase();
        cwd.contains(&needle) || branch.contains(&needle)
    }
}

fn status_rank(s: SessionStatus) -> u8 {
    match s {
        SessionStatus::AwaitingInput => 0,
        SessionStatus::Working => 1,
        SessionStatus::Idle => 2,
        SessionStatus::Unknown => 3,
    }
}
