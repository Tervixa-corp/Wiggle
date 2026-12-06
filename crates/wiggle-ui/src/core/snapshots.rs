//! Lightweight per-turn workspace snapshot engine for real Turn Revert.
//!
//! Captures pre-turn file contents for modified/untracked files before an agent
//! turn mutates the workspace so reverting a turn restores both the transcript
//! and the edited files on disk.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

const MAX_SNAPSHOT_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone)]
enum SnapshotState {
    Present(Vec<u8>),
    TooLarge,
    Absent,
}

#[derive(Default)]
pub struct TurnSnapshotTracker {
    snapshots: BTreeMap<i32, HashMap<String, SnapshotState>>,
}

impl TurnSnapshotTracker {
    /// Capture current state of changed/untracked workspace files at turn start.
    pub fn record_turn_start(&mut self, root: &Path, turn_id: i32) {
        if turn_id <= 0 || self.snapshots.contains_key(&turn_id) {
            return;
        }
        let mut map = HashMap::new();
        for rel in git_touched_paths(root) {
            let abs = root.join(&rel);
            map.insert(rel, capture_file_state(&abs));
        }
        self.snapshots.insert(turn_id, map);
    }

    /// Ensure `rel_path` has a recorded pre-turn state for `turn_id` before edits complete.
    pub fn record_path_for_turn(&mut self, root: &Path, turn_id: i32, rel_path: &str) {
        if turn_id <= 0 {
            return;
        }
        let clean = rel_path.trim().replace('\\', "/");
        if clean.is_empty() || clean.starts_with(".wiggle") || clean.starts_with(".git") {
            return;
        }
        use std::collections::hash_map::Entry;
        let entry = self.snapshots.entry(turn_id).or_default();
        if let Entry::Vacant(v) = entry.entry(clean) {
            let abs = root.join(v.key());
            let data = capture_file_state(&abs);
            v.insert(data);
        }
    }

    /// Restore all files captured at or after `target_turn` to their earliest saved state.
    pub fn revert_to_turn(&mut self, root: &Path, target_turn: i32) -> usize {
        let mut restore_map: BTreeMap<String, SnapshotState> = BTreeMap::new();
        let keys: Vec<i32> = self
            .snapshots
            .range(target_turn..)
            .map(|(k, _)| *k)
            .collect();
        for tid in &keys {
            if let Some(files) = self.snapshots.remove(tid) {
                for (path, bytes) in files {
                    restore_map.entry(path).or_insert(bytes);
                }
            }
        }
        let mut restored = 0usize;
        for (rel, before) in restore_map {
            let abs = root.join(&rel);
            match before {
                SnapshotState::Present(bytes) => {
                    if let Some(parent) = abs.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::write(&abs, bytes).is_ok() {
                        restored += 1;
                    }
                }
                SnapshotState::TooLarge => {
                    // Never delete an oversized file (>2 MiB) that was too large to buffer.
                }
                SnapshotState::Absent => {
                    if abs.is_file() && std::fs::remove_file(&abs).is_ok() {
                        restored += 1;
                    }
                }
            }
        }
        restored
    }
}

fn capture_file_state(path: &Path) -> SnapshotState {
    let Ok(meta) = std::fs::metadata(path) else {
        return SnapshotState::Absent;
    };
    if !meta.is_file() {
        return SnapshotState::Absent;
    }
    if meta.len() > MAX_SNAPSHOT_BYTES {
        return SnapshotState::TooLarge;
    }
    match std::fs::read(path) {
        Ok(bytes) => SnapshotState::Present(bytes),
        Err(_) => SnapshotState::TooLarge,
    }
}

fn git_touched_paths(root: &Path) -> Vec<String> {
    let mut cmd = std::process::Command::new("git");
    cmd.args(["status", "--porcelain"]).current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| crate::core::workspace::parse_porcelain_entry(line).map(|(_, p)| p))
        .take(64)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_restore_and_remove_files_on_revert() {
        let dir = std::env::temp_dir().join(format!("wiggle-snap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let existing = dir.join("main.rs");
        std::fs::write(&existing, b"v1").expect("write v1");

        let mut mgr = TurnSnapshotTracker::default();
        mgr.record_path_for_turn(&dir, 2, "main.rs");
        mgr.record_path_for_turn(&dir, 2, "added.rs");

        std::fs::write(&existing, b"v2").expect("write v2");
        std::fs::write(dir.join("added.rs"), b"new").expect("write added");

        let count = mgr.revert_to_turn(&dir, 2);
        assert_eq!(count, 2);
        assert_eq!(std::fs::read(&existing).expect("read"), b"v1");
        assert!(!dir.join("added.rs").exists());

        // Oversized (>2 MiB) files must never be erased when reverting a turn.
        let big = dir.join("big.bin");
        std::fs::write(&big, vec![0x42u8; (MAX_SNAPSHOT_BYTES + 128) as usize]).expect("write big");
        mgr.record_path_for_turn(&dir, 3, "big.bin");
        mgr.revert_to_turn(&dir, 3);
        assert!(big.is_file());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
