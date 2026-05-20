use async_trait::async_trait;
use ccmon_core::model::TmuxPane;
use ccmon_core::watcher::{Watcher, WatcherError, WatcherResult};
use tokio::process::Command;

#[derive(Debug, Clone, Default)]
pub struct TmuxWatcher;

impl TmuxWatcher {
    pub fn new() -> Self {
        Self
    }
}

// Format: session\twindow_index\twindow_name\tpane_id\tpane_pid
const FMT: &str = "#{session_name}\t#{window_index}\t#{window_name}\t#{pane_id}\t#{pane_pid}";

#[async_trait]
impl Watcher for TmuxWatcher {
    type Item = TmuxPane;

    fn name(&self) -> &'static str {
        "tmux"
    }

    async fn snapshot(&self) -> WatcherResult<Vec<TmuxPane>> {
        let out = match Command::new("tmux")
            .args(["list-panes", "-a", "-F", FMT])
            .output()
            .await
        {
            Ok(o) => o,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // tmux not installed — not an error worth surfacing.
                return Ok(Vec::new());
            }
            Err(e) => return Err(WatcherError::Io(e)),
        };

        if !out.status.success() {
            // tmux returns non-zero when no server is running. Treat as empty.
            let stderr = String::from_utf8_lossy(&out.stderr);
            if stderr.contains("no server running") || stderr.contains("no current") {
                return Ok(Vec::new());
            }
            return Err(WatcherError::Unavailable(stderr.trim().to_string()));
        }

        let s = String::from_utf8_lossy(&out.stdout);
        Ok(parse(&s))
    }
}

fn parse(s: &str) -> Vec<TmuxPane> {
    s.lines()
        .filter_map(|line| {
            let mut it = line.split('\t');
            let session = it.next()?.to_string();
            let window_index: u32 = it.next()?.parse().ok()?;
            let window_name = it.next()?.to_string();
            let pane_id = it.next()?.to_string();
            let pane_pid: u32 = it.next()?.parse().ok()?;
            Some(TmuxPane {
                session,
                window_index,
                window_name,
                pane_id,
                pane_pid,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typical_output() {
        let input = "work\t0\tedit\t%5\t12345\nwork\t1\tlogs\t%6\t12346\n";
        let v = parse(input);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].session, "work");
        assert_eq!(v[0].window_index, 0);
        assert_eq!(v[0].pane_id, "%5");
        assert_eq!(v[1].pane_pid, 12346);
    }
}
