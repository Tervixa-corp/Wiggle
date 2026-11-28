//! The session list, synced with OpenCode ACP `session/list` and persisted
//! locally at `%USERPROFILE%\.wiggle\sessions.json`.

use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::settings::config_dir;

pub const MAX_SESSIONS: usize = 30;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// Convert the engine's ISO-8601 `updatedAt` (e.g. `2026-11-27T18:04:12.000Z`)
/// into the millisecond stamps this store uses.
///
/// Without it every listed session reached `upsert_opencode` with `0`, so a
/// session that was actively used never rose in the list and the 30-session cap
/// evicted whichever one happened to be first.
pub fn iso_to_epoch_millis(value: &str) -> Option<i64> {
    if value.len() < 19 {
        return None;
    }
    let part = |from: usize, to: usize| value.get(from..to)?.parse::<i64>().ok();
    let year = part(0, 4)?;
    let month = part(5, 7)?;
    let day = part(8, 10)?;
    let hour = part(11, 13)?;
    let minute = part(14, 16)?;
    let second = part(17, 19)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    // Days from civil date (Howard Hinnant's algorithm), valid for any year.
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let year_of_era = y - era * 400;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let millis = value
        .get(20..23)
        .and_then(|fraction| fraction.parse::<i64>().ok())
        .unwrap_or(0);
    Some((days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000 + millis)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredBlock {
    pub id: String,
    pub kind: i32,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub failed: bool,
    pub diff_added: i32,
    pub diff_removed: i32,
    pub turn_id: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub is_opencode: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub messages: Vec<Value>,
}

impl Session {
    pub fn store_blocks(&mut self, blocks: &[StoredBlock]) {
        self.messages = blocks
            .iter()
            .filter_map(|b| serde_json::to_value(b).ok())
            .collect();
    }

    pub fn load_blocks(&self) -> Vec<StoredBlock> {
        self.messages
            .iter()
            .filter_map(|v| serde_json::from_value::<StoredBlock>(v.clone()).ok())
            .collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct SessionFile {
    version: u32,
    sessions: Vec<Session>,
}

pub struct SessionStore {
    path: PathBuf,
    pub sessions: Vec<Session>,
}

fn is_untouched_placeholder(session: &Session) -> bool {
    let n = session.name.trim();
    session.messages.is_empty()
        && (n == "New chat" || n.starts_with("New session - ") || n.starts_with("Session "))
}

fn dedup_untouched_placeholders(mut sessions: Vec<Session>) -> Vec<Session> {
    sessions.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
    let mut seen_empty_cwds = std::collections::HashSet::new();
    sessions.retain(|s| {
        if !s.archived && is_untouched_placeholder(s) {
            seen_empty_cwds.insert(s.cwd.to_ascii_lowercase())
        } else {
            true
        }
    });
    sessions.reverse();
    sessions
}

impl SessionStore {
    pub fn load() -> Self {
        let path = sessions_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(file) = serde_json::from_str::<SessionFile>(&text) {
                let sessions: Vec<Session> = file
                    .sessions
                    .into_iter()
                    .filter(|session| {
                        session.is_opencode
                            || !session.messages.is_empty()
                            || session.updated_at > session.created_at
                    })
                    .collect();
                let sessions = dedup_untouched_placeholders(sessions);
                return Self { path, sessions };
            }
        }
        Self {
            path,
            sessions: Vec::new(),
        }
    }

    pub fn upsert_opencode(
        &mut self,
        id: &str,
        title: &str,
        cwd: &str,
        updated_at: i64,
    ) -> usize {
        if let Some(pos) = self.sessions.iter().position(|s| s.id == id) {
            if !title.trim().is_empty() {
                self.sessions[pos].name = title.trim().to_string();
            }
            if !cwd.is_empty() {
                self.sessions[pos].cwd = cwd.to_string();
            }
            if updated_at > self.sessions[pos].updated_at {
                self.sessions[pos].updated_at = updated_at;
            }
            self.sessions[pos].is_opencode = true;
            return pos;
        }
        while self.sessions.len() >= MAX_SESSIONS {
            if let Some(oldest) = self
                .sessions
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.updated_at)
                .map(|(i, _)| i)
            {
                self.sessions.remove(oldest);
            } else {
                break;
            }
        }
        let stamp = if updated_at > 0 { updated_at } else { now() };
        let clean_title = if title.trim().is_empty() {
            "New chat".to_string()
        } else {
            title.trim().to_string()
        };
        self.sessions.push(Session {
            id: id.to_string(),
            name: clean_title,
            created_at: stamp,
            updated_at: stamp,
            cwd: cwd.to_string(),
            is_opencode: true,
            archived: false,
            messages: Vec::new(),
        });
        self.sessions.len() - 1
    }

    #[allow(dead_code)]
    pub fn create(&mut self) -> usize {
        self.create_in_workspace("")
    }

    pub fn create_in_workspace(&mut self, cwd: &str) -> usize {
        while self.sessions.len() >= MAX_SESSIONS {
            let oldest = self
                .sessions
                .iter()
                .enumerate()
                .min_by_key(|(_, session)| session.updated_at)
                .map(|(index, _)| index);
            match oldest {
                Some(index) => {
                    self.sessions.remove(index);
                }
                None => break,
            }
        }
        let stamp = now();
        self.sessions.push(Session {
            id: format!("s{stamp}"),
            name: "New chat".to_string(),
            created_at: stamp,
            updated_at: stamp,
            cwd: cwd.to_string(),
            is_opencode: false,
            archived: false,
            messages: Vec::new(),
        });
        self.sessions.len() - 1
    }

    pub fn toggle_archive(&mut self, index: usize) -> bool {
        if let Some(session) = self.sessions.get_mut(index) {
            session.archived = !session.archived;
            session.updated_at = now();
            return session.archived;
        }
        false
    }

    pub fn rename(&mut self, index: usize, name: &str) {
        if let Some(session) = self.sessions.get_mut(index) {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                session.name = trimmed.to_string();
                session.updated_at = now();
            }
        }
    }

    pub fn touch(&mut self, index: usize, fallback_title: Option<&str>) {
        if let Some(session) = self.sessions.get_mut(index) {
            session.updated_at = now();
            if let Some(title) = fallback_title {
                let is_generic = session.name == "New chat"
                    || session.name.starts_with("New session")
                    || session.name.starts_with("Session ");
                if is_generic && !title.trim().is_empty() {
                    let preview: String = title.trim().chars().take(42).collect();
                    session.name = preview;
                }
            }
        }
    }

    pub fn delete(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.sessions.remove(index);
        }
    }

    pub fn save(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = SessionFile {
            version: 1,
            sessions: self.sessions.clone(),
        };
        let body = serde_json::to_vec_pretty(&file)
            .map_err(io::Error::other)?;
        let temporary = self.path.with_extension("json.tmp");
        std::fs::write(&temporary, body)?;
        std::fs::rename(&temporary, &self.path)
    }

    #[cfg(test)]
    pub(crate) fn for_test(path: PathBuf, sessions: Vec<Session>) -> Self {
        Self { path, sessions }
    }
}

pub fn sessions_path() -> PathBuf {
    config_dir().join("sessions.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_timestamps_convert_to_epoch_millis() {
        assert_eq!(iso_to_epoch_millis("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(iso_to_epoch_millis("1970-01-01T00:00:01Z"), Some(1_000));
        assert_eq!(
            iso_to_epoch_millis("2024-02-29T12:34:56.789Z"),
            Some(1_709_210_096_789)
        );
        // Timezone suffixes are ignored on purpose: OpenCode writes UTC `Z`.
        assert_eq!(
            iso_to_epoch_millis("2024-02-29T12:34:56.789+05:30"),
            Some(1_709_210_096_789)
        );
    }

    #[test]
    fn iso_timestamps_reject_junk() {
        assert_eq!(iso_to_epoch_millis(""), None);
        assert_eq!(iso_to_epoch_millis("not-a-timestamp"), None);
        assert_eq!(iso_to_epoch_millis("2024-13-01T00:00:00Z"), None);
        assert_eq!(iso_to_epoch_millis("2024-01-01T24:00:00Z"), None);
    }

    #[test]
    fn create_rename_delete_round_trip() {
        let dir = std::env::temp_dir().join(format!("wiggle-ui-sessions-{}", std::process::id()));
        let path = dir.join("sessions.json");
        let mut store = SessionStore::for_test(
            path.clone(),
            vec![Session {
                id: "s0".into(),
                name: "first".into(),
                created_at: 1,
                updated_at: 1,
                cwd: String::new(),
                is_opencode: false,
                archived: false,
                messages: Vec::new(),
            }],
        );

        let index = store.create();
        assert_eq!(index, 1);
        store.rename(index, "renamed");
        store.save().expect("save");

        let text = std::fs::read_to_string(&path).expect("read back");
        let file: SessionFile = serde_json::from_str(&text).expect("parse");
        assert_eq!(file.sessions.len(), 2);
        assert_eq!(file.sessions[1].name, "renamed");

        store.delete(0);
        store.save().expect("save again");
        let text = std::fs::read_to_string(&path).expect("read back");
        let file: SessionFile = serde_json::from_str(&text).expect("parse");
        assert_eq!(file.sessions.len(), 1);
        assert_eq!(file.sessions[0].name, "renamed");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_keeps_cap_sessions() {
        let dir = std::env::temp_dir().join(format!("wiggle-ui-cap-{}", std::process::id()));
        let path = dir.join("sessions.json");
        let seeded: Vec<Session> = (0..MAX_SESSIONS)
            .map(|i| Session {
                id: format!("s{i}"),
                name: format!("filler {i}"),
                created_at: i as i64,
                updated_at: i as i64,
                cwd: String::new(),
                is_opencode: false,
                archived: false,
                messages: Vec::new(),
            })
            .collect();
        let mut store = SessionStore::for_test(path.clone(), seeded);

        store.create();
        store.save().expect("save");

        let text = std::fs::read_to_string(&path).expect("read back");
        let file: SessionFile = serde_json::from_str(&text).expect("parse");
        assert_eq!(file.sessions.len(), MAX_SESSIONS, "cap holds at max");
        assert!(!file.sessions.iter().any(|s| s.id == "s0"));
        assert!(file.sessions.iter().any(|s| s.id == "s29"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dedups_untouched_placeholder_clutter() {
        let mk = |id: &str, name: &str, cwd: &str, ts: i64| Session {
            id: id.into(),
            name: name.into(),
            created_at: ts,
            updated_at: ts,
            cwd: cwd.into(),
            is_opencode: true,
            archived: false,
            messages: Vec::new(),
        };
        let cleaned = dedup_untouched_placeholders(vec![
            mk("s1", "New chat", "C:/ws", 10),
            mk("s2", "New session - 2026-11-28T04:05:00Z", "C:/ws", 20),
            mk("s3", "New chat", "C:/ws", 30),
            mk("s4", "Fix auth bug", "C:/ws", 15),
        ]);
        let ids: Vec<&str> = cleaned.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["s4", "s3"]);
    }
}
