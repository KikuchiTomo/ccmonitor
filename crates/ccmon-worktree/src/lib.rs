use std::path::{Path, PathBuf};

use async_trait::async_trait;
use ccmon_core::model::Worktree;
use ccmon_core::watcher::{Watcher, WatcherError, WatcherResult};
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct WorktreeWatcher {
    repo_dir: PathBuf,
}

impl WorktreeWatcher {
    pub fn new(repo_dir: PathBuf) -> Self {
        Self { repo_dir }
    }

    /// Tries to locate a repo root from the current working directory; returns
    /// `None` if we are not inside a git repository.
    pub async fn from_cwd() -> Option<Self> {
        let cwd = std::env::current_dir().ok()?;
        let out = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .current_dir(&cwd)
            .output()
            .await
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let top = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if top.is_empty() {
            return None;
        }
        Some(Self {
            repo_dir: PathBuf::from(top),
        })
    }

    pub fn repo_dir(&self) -> &Path {
        &self.repo_dir
    }
}

#[async_trait]
impl Watcher for WorktreeWatcher {
    type Item = Worktree;

    fn name(&self) -> &'static str {
        "worktree"
    }

    async fn snapshot(&self) -> WatcherResult<Vec<Worktree>> {
        let out = Command::new("git")
            .args(["worktree", "list", "--porcelain"])
            .current_dir(&self.repo_dir)
            .output()
            .await
            .map_err(WatcherError::Io)?;
        if !out.status.success() {
            return Err(WatcherError::Unavailable(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        let s = String::from_utf8_lossy(&out.stdout);
        Ok(parse_porcelain(&s))
    }
}

fn parse_porcelain(s: &str) -> Vec<Worktree> {
    let mut out = Vec::new();
    let mut cur: Option<Worktree> = None;
    for line in s.lines() {
        if line.is_empty() {
            if let Some(w) = cur.take() {
                out.push(w);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("worktree ") {
            if let Some(w) = cur.take() {
                out.push(w);
            }
            cur = Some(Worktree {
                path: PathBuf::from(rest),
                branch: None,
                head: String::new(),
                is_main: out.is_empty(),
                linked_sessions: Vec::new(),
            });
        } else if let Some(rest) = line.strip_prefix("HEAD ") {
            if let Some(w) = cur.as_mut() {
                w.head = rest.to_string();
            }
        } else if let Some(rest) = line.strip_prefix("branch ") {
            if let Some(w) = cur.as_mut() {
                w.branch = Some(short_branch(rest));
            }
        } else if line == "detached" {
            if let Some(w) = cur.as_mut() {
                w.branch = None;
            }
        }
    }
    if let Some(w) = cur.take() {
        out.push(w);
    }
    out
}

fn short_branch(ref_name: &str) -> String {
    ref_name
        .strip_prefix("refs/heads/")
        .unwrap_or(ref_name)
        .to_string()
}

/// Resolves the current branch of an arbitrary directory by invoking
/// `git -C <cwd> rev-parse --abbrev-ref HEAD`. Returns `None` if the cwd is
/// not a git repository, the command fails, or HEAD is detached ("HEAD").
pub async fn branch_at(cwd: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["-C"])
        .arg(cwd)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() || s == "HEAD" {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_porcelain() {
        let input = "worktree /repos/app\nHEAD abc123\nbranch refs/heads/main\n\nworktree /repos/app-feat\nHEAD def456\nbranch refs/heads/feat/x\n\nworktree /repos/app-detached\nHEAD 0000\ndetached\n\n";
        let v = parse_porcelain(input);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].path, PathBuf::from("/repos/app"));
        assert_eq!(v[0].branch.as_deref(), Some("main"));
        assert!(v[0].is_main);
        assert_eq!(v[1].branch.as_deref(), Some("feat/x"));
        assert!(!v[1].is_main);
        assert!(v[2].branch.is_none());
    }
}
