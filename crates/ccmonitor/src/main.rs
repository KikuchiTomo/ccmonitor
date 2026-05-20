use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use ccmon_claude::ClaudeWatcher;
use ccmon_core::aggregator::{Aggregator, ProcResolver};
use ccmon_proc::ProcTree;
use ccmon_tmux::TmuxWatcher;
use ccmon_worktree::WorktreeWatcher;
use clap::Parser;

mod app;
mod config;
mod event;
mod json;
mod ui;

#[derive(Debug, Parser)]
#[command(
    name = "ccmonitor",
    version,
    about = "Observe Claude Code sessions across tmux/worktrees"
)]
struct Cli {
    /// Use ASCII-only icons instead of Nerd Font glyphs.
    #[arg(long)]
    ascii: bool,

    /// Built-in theme: default, tokyonight, catppuccin.
    #[arg(long)]
    theme: Option<String>,

    /// Polling interval in milliseconds.
    #[arg(long)]
    poll_ms: Option<u64>,

    /// Print one snapshot and exit (no TUI).
    #[arg(long)]
    once: bool,

    /// Emit JSON on stdout instead of rendering a TUI. Implies --once unless --watch is set.
    #[arg(long)]
    json: bool,

    /// With --json, keep emitting newline-delimited JSON on each tick.
    #[arg(long)]
    watch: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let cfg = config::Config::load_with_overrides(&cli)?;

    let claude = Arc::new(ClaudeWatcher::new());
    let tmux: Arc<dyn ccmon_core::Watcher<Item = ccmon_core::TmuxPane>> =
        Arc::new(TmuxWatcher::new());
    let worktree_w = WorktreeWatcher::from_cwd().await;
    let worktree: Option<Arc<dyn ccmon_core::Watcher<Item = ccmon_core::Worktree>>> =
        worktree_w.map(|w| Arc::new(w) as _);

    let aggregator = Aggregator {
        claude,
        tmux: Some(tmux),
        worktree,
        proc: Some(Arc::new(ProcSnapshotResolver) as Arc<dyn ProcResolver>),
    };

    if cli.json {
        return json::run(&aggregator, cli.watch, cfg.poll_interval()).await;
    }
    if cli.once {
        let mut snap = aggregator.collect().await;
        enrich_branches(&mut snap).await;
        ui::print_plain(&snap, &cfg);
        return Ok(());
    }

    ui::run(aggregator, cfg).await
}

/// Fills in `branch_fallback` for sessions whose cwd is not inside a known
/// worktree of the local repo. Runs `git -C` in parallel for each session.
pub async fn enrich_branches(snap: &mut ccmon_core::aggregator::Snapshot) {
    let need: Vec<(usize, std::path::PathBuf)> = snap
        .sessions
        .iter()
        .enumerate()
        .filter(|(_, s)| s.worktree.is_none() && s.branch_fallback.is_none())
        .map(|(i, s)| (i, s.cwd.clone()))
        .collect();
    let results = futures::future::join_all(
        need.iter()
            .map(|(_, cwd)| async move { ccmon_worktree::branch_at(cwd).await }),
    )
    .await;
    for ((idx, _), branch) in need.into_iter().zip(results) {
        if let Some(b) = branch {
            snap.sessions[idx].branch_fallback = Some(b);
        }
    }
}

/// We re-snapshot the process table on every call so stale processes don't
/// linger between ticks.
struct ProcSnapshotResolver;

impl ProcResolver for ProcSnapshotResolver {
    fn ancestor_in(&self, target: u32, candidates: &[u32]) -> Option<u32> {
        ProcTree::snapshot().ancestor_in(target, candidates)
    }
}

#[allow(dead_code)]
fn _ensure_send_sync() {
    fn assert_send<T: Send>() {}
    assert_send::<Duration>();
}
