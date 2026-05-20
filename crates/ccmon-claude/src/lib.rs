use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use ccmon_core::model::{Session, SessionStatus};
use ccmon_core::watcher::{Watcher, WatcherError, WatcherResult};
use serde::Deserialize;
use tokio::fs;
use tracing::warn;

#[derive(Debug, Clone)]
pub struct ClaudeWatcher {
    sessions_dir: PathBuf,
}

impl ClaudeWatcher {
    /// Looks at `~/.claude/sessions/` by default.
    pub fn new() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        Self::with_dir(home.join(".claude").join("sessions"))
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        Self { sessions_dir: dir }
    }
}

impl Default for ClaudeWatcher {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSession {
    pid: u32,
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    cwd: String,
    #[serde(default)]
    started_at: Option<i64>,
    #[serde(default)]
    updated_at: Option<i64>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

#[async_trait]
impl Watcher for ClaudeWatcher {
    type Item = Session;

    fn name(&self) -> &'static str {
        "claude"
    }

    async fn snapshot(&self) -> WatcherResult<Vec<Session>> {
        let mut out = Vec::new();
        let mut rd = match fs::read_dir(&self.sessions_dir).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(WatcherError::Io(e)),
        };

        while let Some(entry) = rd.next_entry().await.map_err(WatcherError::Io)? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            match parse_session_file(&path).await {
                Ok(Some(s)) => out.push(s),
                Ok(None) => {}
                Err(e) => warn!(?path, %e, "failed to parse claude session file"),
            }
        }
        Ok(out)
    }
}

async fn parse_session_file(path: &Path) -> WatcherResult<Option<Session>> {
    let bytes = match fs::read(path).await {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(WatcherError::Io(e)),
    };
    let raw: RawSession = serde_json::from_slice(&bytes)
        .map_err(|e| WatcherError::Parse(format!("{}: {e}", path.display())))?;

    // Sanity: if the PID isn't alive, skip. Stale session files linger after crashes.
    if !pid_alive(raw.pid) {
        return Ok(None);
    }

    let status = raw
        .status
        .as_deref()
        .map(SessionStatus::from_raw)
        .unwrap_or(SessionStatus::Unknown);

    Ok(Some(Session {
        pid: raw.pid,
        session_id: raw.session_id,
        cwd: PathBuf::from(raw.cwd),
        started_at: raw.started_at.and_then(ms_to_systime),
        updated_at: raw.updated_at.and_then(ms_to_systime),
        version: raw.version,
        status,
        tmux: None,
        worktree: None,
        branch_fallback: None,
    }))
}

fn ms_to_systime(ms: i64) -> Option<SystemTime> {
    if ms < 0 {
        return None;
    }
    UNIX_EPOCH.checked_add(Duration::from_millis(ms as u64))
}

#[cfg(unix)]
fn pid_alive(pid: u32) -> bool {
    // `kill -0` semantics: returns 0 if process exists and we can signal it,
    // or ESRCH if it doesn't. EPERM means it exists but we can't signal.
    unsafe {
        let r = libc_kill(pid as i32, 0);
        if r == 0 {
            true
        } else {
            // errno via std isn't ergonomic; just treat any non-ESRCH as alive.
            let err = std::io::Error::last_os_error();
            err.raw_os_error() != Some(3) // ESRCH
        }
    }
}

#[cfg(not(unix))]
fn pid_alive(_pid: u32) -> bool {
    true
}

#[cfg(unix)]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[cfg(unix)]
#[inline]
unsafe fn libc_kill(pid: i32, sig: i32) -> i32 {
    kill(pid, sig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn parses_real_format() {
        let dir = tempdir();
        let path = dir.join("12554.json");
        tokio::fs::write(
            &path,
            br#"{"pid":12554,"sessionId":"abc","cwd":"/repos/x","startedAt":1779264185619,"version":"2.1.145","status":"busy","updatedAt":1779264280557}"#,
        )
        .await
        .unwrap();
        // Force pid_alive to be true on our own PID by using std::process::id.
        let our = std::process::id();
        let path2 = dir.join(format!("{our}.json"));
        tokio::fs::write(
            &path2,
            format!(
                r#"{{"pid":{our},"sessionId":"x","cwd":"/tmp","status":"busy"}}"#
            )
            .as_bytes(),
        )
        .await
        .unwrap();

        let w = ClaudeWatcher::with_dir(dir);
        let sessions = w.snapshot().await.unwrap();
        assert!(sessions.iter().any(|s| s.pid == our && s.status == SessionStatus::Working));
    }

    #[test]
    fn missing_status_is_unknown() {
        let raw: RawSession = serde_json::from_str(r#"{"pid":42}"#).unwrap();
        assert!(raw.status.is_none());
    }

    fn tempdir() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "ccmon-claude-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}
