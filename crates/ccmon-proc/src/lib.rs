use std::collections::HashMap;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

/// Resolves ancestor PIDs by snapshotting the process table.
pub struct ProcTree {
    parent_of: HashMap<u32, u32>,
}

impl ProcTree {
    pub fn snapshot() -> Self {
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::new(),
        );
        let parent_of = sys
            .processes()
            .iter()
            .filter_map(|(pid, p)| p.parent().map(|pp| (pid.as_u32(), pp.as_u32())))
            .collect();
        Self { parent_of }
    }

    /// Walks up from `pid` and returns the first ancestor (or `pid` itself)
    /// present in `candidates`.
    pub fn ancestor_in(&self, mut pid: u32, candidates: &[u32]) -> Option<u32> {
        let mut hops = 0;
        loop {
            if candidates.contains(&pid) {
                return Some(pid);
            }
            let &parent = self.parent_of.get(&pid)?;
            if parent == 0 || parent == pid {
                return None;
            }
            pid = parent;
            hops += 1;
            if hops > 64 {
                return None;
            }
        }
    }
}

impl ccmon_core::aggregator::ProcResolver for ProcTree {
    fn ancestor_in(&self, target: u32, candidates: &[u32]) -> Option<u32> {
        ProcTree::ancestor_in(self, target, candidates)
    }
}
