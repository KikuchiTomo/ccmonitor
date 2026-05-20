use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use crate::model::{Session, TmuxLocation, TmuxPane, Worktree, WorktreeRef};
use crate::watcher::{Watcher, WatcherError};

/// A consistent picture of the world at a moment in time.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub sessions: Vec<Session>,
    pub worktrees: Vec<Worktree>,
    pub taken_at: SystemTime,
    pub errors: Vec<(String, String)>, // (watcher name, message)
}

/// Resolves an arbitrary descendant PID back to the originating tmux pane PID.
/// Implemented by ccmon-proc.
pub trait ProcResolver: Send + Sync {
    /// Given a set of candidate ancestor PIDs and a target PID, return the
    /// ancestor that is itself or an ancestor of `target`, if any.
    fn ancestor_in(&self, target: u32, candidates: &[u32]) -> Option<u32>;
}

pub struct Aggregator {
    pub claude: Arc<dyn Watcher<Item = Session>>,
    pub tmux: Option<Arc<dyn Watcher<Item = TmuxPane>>>,
    pub worktree: Option<Arc<dyn Watcher<Item = Worktree>>>,
    pub proc: Option<Arc<dyn ProcResolver>>,
}

impl Aggregator {
    pub async fn collect(&self) -> Snapshot {
        let mut errors: Vec<(String, String)> = Vec::new();

        let mut sessions = match self.claude.snapshot().await {
            Ok(v) => v,
            Err(e) => {
                errors.push((self.claude.name().to_string(), format_err(&e)));
                Vec::new()
            }
        };

        let tmux_panes = if let Some(w) = &self.tmux {
            match w.snapshot().await {
                Ok(v) => v,
                Err(e) => {
                    errors.push((w.name().to_string(), format_err(&e)));
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };

        let worktrees = if let Some(w) = &self.worktree {
            match w.snapshot().await {
                Ok(v) => v,
                Err(e) => {
                    errors.push((w.name().to_string(), format_err(&e)));
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };

        link_tmux(&mut sessions, &tmux_panes, self.proc.as_deref());
        let worktrees = link_worktrees(worktrees, &mut sessions);

        Snapshot {
            sessions,
            worktrees,
            taken_at: SystemTime::now(),
            errors,
        }
    }
}

fn format_err(e: &WatcherError) -> String {
    e.to_string()
}

fn link_tmux(sessions: &mut [Session], panes: &[TmuxPane], proc: Option<&dyn ProcResolver>) {
    if panes.is_empty() {
        return;
    }
    let pane_pids: Vec<u32> = panes.iter().map(|p| p.pane_pid).collect();
    let by_pid: HashMap<u32, &TmuxPane> = panes.iter().map(|p| (p.pane_pid, p)).collect();

    for s in sessions.iter_mut() {
        // Direct match: claude is itself the pane's foreground (rare).
        if let Some(p) = by_pid.get(&s.pid) {
            s.tmux = Some(loc(p));
            continue;
        }
        // Resolve via process ancestry.
        if let Some(resolver) = proc {
            if let Some(pane_pid) = resolver.ancestor_in(s.pid, &pane_pids) {
                if let Some(p) = by_pid.get(&pane_pid) {
                    s.tmux = Some(loc(p));
                }
            }
        }
    }
}

fn loc(p: &TmuxPane) -> TmuxLocation {
    TmuxLocation {
        session: p.session.clone(),
        window_index: p.window_index,
        window_name: p.window_name.clone(),
        pane_id: p.pane_id.clone(),
    }
}

fn link_worktrees(mut worktrees: Vec<Worktree>, sessions: &mut [Session]) -> Vec<Worktree> {
    // For each session, find the longest-prefix worktree path that contains its cwd.
    for s in sessions.iter_mut() {
        let mut best: Option<(usize, usize)> = None; // (index, path len)
        for (i, w) in worktrees.iter().enumerate() {
            if path_contains(&w.path, &s.cwd) {
                let len = w.path.as_os_str().len();
                if best.map(|(_, l)| len > l).unwrap_or(true) {
                    best = Some((i, len));
                }
            }
        }
        if let Some((i, _)) = best {
            let w = &mut worktrees[i];
            w.linked_sessions.push(s.pid);
            s.worktree = Some(WorktreeRef {
                path: w.path.clone(),
                branch: w.branch.clone(),
            });
        }
    }
    worktrees
}

fn path_contains(parent: &Path, child: &Path) -> bool {
    let p = parent.components();
    let c = child.components();
    let pv: Vec<_> = p.collect();
    let cv: Vec<_> = c.collect();
    if cv.len() < pv.len() {
        return false;
    }
    pv.iter().zip(cv.iter()).all(|(a, b)| a == b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SessionStatus;
    use std::path::PathBuf;

    fn s(pid: u32, cwd: &str) -> Session {
        Session {
            pid,
            session_id: format!("sid-{pid}"),
            cwd: PathBuf::from(cwd),
            started_at: None,
            updated_at: None,
            version: None,
            status: SessionStatus::Unknown,
            tmux: None,
            worktree: None,
            branch_fallback: None,
        }
    }

    #[test]
    fn worktree_linking_picks_longest_prefix() {
        let mut sessions = vec![s(1, "/repos/app/sub/dir"), s(2, "/repos/app")];
        let wts = vec![
            Worktree {
                path: PathBuf::from("/repos/app"),
                branch: Some("main".into()),
                head: "abc".into(),
                is_main: true,
                linked_sessions: vec![],
            },
            Worktree {
                path: PathBuf::from("/repos/app/sub"),
                branch: Some("feat".into()),
                head: "def".into(),
                is_main: false,
                linked_sessions: vec![],
            },
        ];
        let out = link_worktrees(wts, &mut sessions);
        assert_eq!(
            sessions[0].worktree.as_ref().unwrap().branch.as_deref(),
            Some("feat")
        );
        assert_eq!(
            sessions[1].worktree.as_ref().unwrap().branch.as_deref(),
            Some("main")
        );
        assert!(out.iter().any(|w| w.linked_sessions == vec![1]));
        assert!(out.iter().any(|w| w.linked_sessions == vec![2]));
    }

    #[test]
    fn status_mapping() {
        assert_eq!(SessionStatus::from_raw("busy"), SessionStatus::Working);
        assert_eq!(SessionStatus::from_raw("IDLE"), SessionStatus::Idle);
        assert_eq!(
            SessionStatus::from_raw("awaiting_input"),
            SessionStatus::AwaitingInput
        );
        assert_eq!(SessionStatus::from_raw("zorblax"), SessionStatus::Unknown);
    }
}
