use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub pid: u32,
    pub session_id: String,
    pub cwd: PathBuf,
    pub started_at: Option<SystemTime>,
    pub updated_at: Option<SystemTime>,
    pub version: Option<String>,
    pub status: SessionStatus,
    pub tmux: Option<TmuxLocation>,
    pub worktree: Option<WorktreeRef>,
    /// Branch resolved by `git -C <cwd>` when the session isn't inside a known
    /// worktree of the local repo. Used as a fallback display value.
    pub branch_fallback: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Idle,
    Working,
    AwaitingInput,
    Unknown,
}

impl SessionStatus {
    /// Map a raw status string (from Claude session json) to our enum.
    /// Unknown values fall back to `Unknown` rather than failing.
    pub fn from_raw(s: &str) -> Self {
        let s = s.to_ascii_lowercase();
        match s.as_str() {
            "busy" | "working" | "running" | "processing" => Self::Working,
            "idle" | "ready" => Self::Idle,
            "awaiting_input" | "awaiting-input" | "waiting_input" | "input_required" => {
                Self::AwaitingInput
            }
            other if other.contains("input") || other.contains("wait") => Self::AwaitingInput,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxLocation {
    pub session: String,
    pub window_index: u32,
    pub window_name: String,
    pub pane_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxPane {
    pub session: String,
    pub window_index: u32,
    pub window_name: String,
    pub pane_id: String,
    pub pane_pid: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub head: String,
    pub is_main: bool,
    pub linked_sessions: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeRef {
    pub path: PathBuf,
    pub branch: Option<String>,
}
