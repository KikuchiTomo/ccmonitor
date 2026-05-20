use std::io::Write;
use std::time::Duration;

use anyhow::Result;
use ccmon_core::aggregator::{Aggregator, Snapshot};
use ccmon_core::model::SessionStatus;
use serde::Serialize;
use tokio::time::sleep;

pub async fn run(agg: &Aggregator, watch: bool, poll: Duration) -> Result<()> {
    loop {
        let snap = agg.collect().await;
        let out = to_serializable(&snap);
        let mut stdout = std::io::stdout().lock();
        serde_json::to_writer(&mut stdout, &out)?;
        writeln!(stdout)?;
        stdout.flush()?;
        if !watch {
            return Ok(());
        }
        sleep(poll).await;
    }
}

#[derive(Serialize)]
struct SnapshotOut<'a> {
    taken_at_unix_ms: u128,
    sessions: Vec<SessionOut<'a>>,
    worktrees: Vec<WorktreeOut<'a>>,
    errors: Vec<ErrorOut<'a>>,
}

#[derive(Serialize)]
struct SessionOut<'a> {
    pid: u32,
    session_id: &'a str,
    cwd: String,
    status: &'static str,
    version: Option<&'a str>,
    updated_at_unix_ms: Option<u128>,
    tmux: Option<TmuxOut<'a>>,
    worktree: Option<WorktreeRefOut<'a>>,
}

#[derive(Serialize)]
struct TmuxOut<'a> {
    session: &'a str,
    window_index: u32,
    window_name: &'a str,
    pane_id: &'a str,
}

#[derive(Serialize)]
struct WorktreeRefOut<'a> {
    path: String,
    branch: Option<&'a str>,
}

#[derive(Serialize)]
struct WorktreeOut<'a> {
    path: String,
    branch: Option<&'a str>,
    head: &'a str,
    is_main: bool,
    linked_sessions: &'a [u32],
}

#[derive(Serialize)]
struct ErrorOut<'a> {
    watcher: &'a str,
    message: &'a str,
}

fn to_serializable(s: &Snapshot) -> SnapshotOut<'_> {
    SnapshotOut {
        taken_at_unix_ms: s
            .taken_at
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0),
        sessions: s
            .sessions
            .iter()
            .map(|x| SessionOut {
                pid: x.pid,
                session_id: &x.session_id,
                cwd: x.cwd.to_string_lossy().into_owned(),
                status: status_str(x.status),
                version: x.version.as_deref(),
                updated_at_unix_ms: x
                    .updated_at
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis()),
                tmux: x.tmux.as_ref().map(|t| TmuxOut {
                    session: &t.session,
                    window_index: t.window_index,
                    window_name: &t.window_name,
                    pane_id: &t.pane_id,
                }),
                worktree: x.worktree.as_ref().map(|w| WorktreeRefOut {
                    path: w.path.to_string_lossy().into_owned(),
                    branch: w.branch.as_deref(),
                }),
            })
            .collect(),
        worktrees: s
            .worktrees
            .iter()
            .map(|w| WorktreeOut {
                path: w.path.to_string_lossy().into_owned(),
                branch: w.branch.as_deref(),
                head: &w.head,
                is_main: w.is_main,
                linked_sessions: &w.linked_sessions,
            })
            .collect(),
        errors: s
            .errors
            .iter()
            .map(|(n, m)| ErrorOut {
                watcher: n,
                message: m,
            })
            .collect(),
    }
}

fn status_str(s: SessionStatus) -> &'static str {
    match s {
        SessionStatus::Working => "working",
        SessionStatus::Idle => "idle",
        SessionStatus::AwaitingInput => "awaiting_input",
        SessionStatus::Unknown => "unknown",
    }
}
