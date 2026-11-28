//! Tervixa Wiggle — Freebuff Desktop UI powered by OpenCode ACP.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod core;
mod engine;
mod platform;
mod transcript;
mod wiring;

use transcript::*;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// Bumped on every filter keystroke so a walk that is already running can tell
/// it has been superseded and skip the filesystem scan entirely.
static FILE_SEARCH_GEN: AtomicU64 = AtomicU64::new(0);

use slint::{Brush, Color, ComponentHandle, ModelRc, VecModel};

use crate::engine::acp::{
    ConfigOptionItem, EngineEvent, PermissionChoice, PermissionOption, SessionConfigState,
    SlashCommandInfo, StreamUpdate,
};

const DEFAULT_MODEL: &str = "opencode/beam-free";

#[derive(Debug, Clone)]
struct TranscriptBlock {
    id: String,
    kind: i32,
    title: String,
    subtitle: String,
    body: String,
    expanded: bool,
    running: bool,
    failed: bool,
    diff_added: i32,
    diff_removed: i32,
    turn_id: i32,
}

#[derive(Debug, Clone)]
struct TerminalEntry {
    id: String,
    command: String,
    output: String,
    status: String,
    running: bool,
    failed: bool,
}

struct PendingPermission {
    request_id: u64,
    title: String,
    kind: String,
    detail: String,
    diff_preview: String,
    has_always: bool,
    options: Vec<PermissionOption>,
}

#[derive(Debug, PartialEq, Eq)]
enum Submit {
    Send,
    Queued,
}

#[derive(Default)]
struct TurnQueue {
    active: bool,
    waiting: VecDeque<(String, Vec<PathBuf>)>,
}

impl TurnQueue {
    fn submit(&mut self, prompt: String, attachments: Vec<PathBuf>) -> Submit {
        if self.active {
            self.waiting.push_back((prompt, attachments));
            Submit::Queued
        } else {
            self.active = true;
            Submit::Send
        }
    }

    fn finished(&mut self) -> Option<(String, Vec<PathBuf>)> {
        self.active = false;
        let next = self.waiting.pop_front();
        if next.is_some() {
            self.active = true;
        }
        next
    }

    fn failed(&mut self) {
        self.active = false;
        self.waiting.clear();
    }
}

enum BgTaskEvent {
    PickedFolder(PathBuf),
    PickedFile(PathBuf),
    ShellChunk {
        id: String,
        line: String,
    },
    ShellDone {
        id: String,
        ok: bool,
        output: String,
        next_cwd: Option<PathBuf>,
    },
    ChangesLoaded(Vec<core::workspace::ChangedFileItem>),
    GitInfo {
        root: PathBuf,
        branch: String,
        branches: Vec<String>,
    },
    FileMatches {
        root: PathBuf,
        query: String,
        files: Vec<String>,
    },
    DictationDone(Result<String, String>),
    EnvInfoLoaded {
        providers: Vec<core::opencode_info::ProviderInfo>,
        mcp: Vec<core::opencode_info::McpServerInfo>,
        skills: Vec<core::opencode_info::SkillInfo>,
    },
}

struct App {
    settings: core::settings::Settings,
    store: core::sessions::SessionStore,
    active: usize,
    active_session_id: Option<String>,
    pending_local_session_id: Option<String>,
    open_tab_ids: Vec<String>,
    nav_history: Vec<String>,
    nav_cursor: usize,
    collapsed_projects: HashSet<String>,
    collapsed_turns: HashSet<i32>,
    query: String,
    renaming: i32,
    blocks: Vec<TranscriptBlock>,
    compacted_block_offset: usize,
    active_working_id: Option<String>,
    current_turn_id: i32,
    turn_started_at: Option<Instant>,
    work_seq: u64,
    finished_runs: i32,
    last_turn_tokens: u64,
    last_error: String,
    compacting_turn: bool,
    compacted_since_turn: i32,
    last_user_prompt: String,
    session_stopped_banner: bool,
    session_paused: bool,
    daily_active_secs: u64,
    last_tick_at: Instant,
    last_daily_save_secs: u64,
    block_feedback: BTreeMap<String, i32>,
    diff_comments: Vec<(String, String)>,
    expanded_tool_groups: HashSet<String>,
    engine: Option<engine::worker::EngineWorker>,
    turns: TurnQueue,
    permissions: VecDeque<PendingPermission>,
    config: SessionConfigState,
    slash_commands: Vec<SlashCommandInfo>,
    attachments: Vec<PathBuf>,
    model_query: String,
    free_only: bool,
    current_rel_dir: String,
    file_filter: String,
    selected_file_path: String,
    selected_file_preview: String,
    changed_files: Vec<core::workspace::ChangedFileItem>,
    /// Git state is cached here and refreshed on a worker thread: spawning
    /// `git` on the UI thread froze the window on every refresh tick.
    branch: String,
    git_branch_list: Vec<String>,
    /// Fingerprint of the last transcript that was pushed into Slint, so an
    /// unchanged transcript is not rebuilt every 80 ms.
    transcript_fingerprint: Cell<Option<u64>>,
    selected_diff_path: String,
    selected_diff_text: String,
    terminal_entries: Vec<TerminalEntry>,
    providers: Vec<core::opencode_info::ProviderInfo>,
    mcp_servers: Vec<core::opencode_info::McpServerInfo>,
    skills: Vec<core::opencode_info::SkillInfo>,
    todos: Vec<core::usage::TodoItem>,
    right_tab: i32,
    aux_open: bool,
    is_dictating: bool,
    snapshots: core::snapshots::TurnSnapshotTracker,
    shell_cwd: PathBuf,
    shell_pid: std::sync::Arc<std::sync::Mutex<Option<u32>>>,
    shell_history: Vec<String>,
    shell_hist_idx: usize,
    prompt_history: Vec<String>,
    prompt_hist_idx: usize,
    expanded_diff_files: HashSet<String>,
    usage_cost_label: String,
    cached_read_tokens: u64,
    reasoning_tokens: u64,
    bg_tx: Sender<BgTaskEvent>,
    bg_rx: Receiver<BgTaskEvent>,
    replaying: bool,
}

impl App {
    fn save_active_local_blocks(&mut self) {
        if let Some(session) = self.store.sessions.get_mut(self.active) {
            if !session.is_opencode {
                let stored: Vec<core::sessions::StoredBlock> = self
                    .blocks
                    .iter()
                    .map(|b| core::sessions::StoredBlock {
                        id: b.id.clone(),
                        kind: b.kind,
                        title: b.title.clone(),
                        subtitle: b.subtitle.clone(),
                        body: b.body.clone(),
                        failed: b.failed,
                        diff_added: b.diff_added,
                        diff_removed: b.diff_removed,
                        turn_id: b.turn_id,
                    })
                    .collect();
                session.store_blocks(&stored);
            }
        }
    }
    /// Persist settings and keep a failure visible.
    ///
    /// These writes used to be `let _ =`, so a read-only or full disk silently
    /// discarded the user's theme, model and workspace choice.
    fn persist_settings(&mut self) {
        if let Err(err) = self.settings.save() {
            self.last_error = format!("Could not save settings: {err}");
        }
    }

    fn persist_sessions(&mut self) {
        if let Err(err) = self.store.save() {
            self.last_error = format!("Could not save sessions: {err}");
        }
    }

    fn normalized_session_cwd(&self, session: &core::sessions::Session) -> String {
        let raw = session.cwd.trim();
        let lower = raw.to_ascii_lowercase().replace('/', "\\");
        if raw.is_empty()
            || lower.contains("\\windows")
            || lower.contains("\\system32")
            || lower.contains("\\syswow64")
        {
            self.settings.workspace().display().to_string()
        } else {
            session.cwd.clone()
        }
    }

    fn ensure_tab_open(&mut self, session_id: &str) {
        if session_id.trim().is_empty() {
            return;
        }
        if !self.open_tab_ids.iter().any(|id| id == session_id) {
            self.open_tab_ids.push(session_id.to_string());
            if self.open_tab_ids.len() > 8 {
                self.open_tab_ids.remove(0);
            }
        }
    }

    fn record_history(&mut self, session_id: &str) {
        if session_id.trim().is_empty() {
            return;
        }
        if self.nav_history.get(self.nav_cursor).map(|s| s.as_str()) == Some(session_id) {
            return;
        }
        if self.nav_cursor + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_cursor + 1);
        }
        self.nav_history.push(session_id.to_string());
        if self.nav_history.len() > 24 {
            self.nav_history.remove(0);
        }
        self.nav_cursor = self.nav_history.len().saturating_sub(1);
    }

    fn project_groups(&self) -> Vec<crate::ProjectGroup> {
        let active_ws = self.settings.workspace().display().to_string();
        let needle = self.query.trim().to_lowercase();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        counts.entry(active_ws.clone()).or_insert(0);

        for session in &self.store.sessions {
            if session.archived {
                continue;
            }
            if !needle.is_empty() && !session.name.to_lowercase().contains(&needle) {
                continue;
            }
            let cwd = self.normalized_session_cwd(session);
            *counts.entry(cwd).or_insert(0) += 1;
        }

        let mut list: Vec<crate::ProjectGroup> = counts
            .into_iter()
            .map(|(path, count)| {
                let name = Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| path.clone());
                let is_active = path.eq_ignore_ascii_case(&active_ws);
                crate::ProjectGroup {
                    expanded: !self.collapsed_projects.contains(&path),
                    active: is_active,
                    path: path.into(),
                    name: name.into(),
                    count: count as i32,
                }
            })
            .collect();

        list.sort_by(|a, b| (!a.active).cmp(&(!b.active)).then(a.name.cmp(&b.name)));
        list
    }

    fn rows(&self) -> Vec<crate::SessionItem> {
        let needle = self.query.trim().to_lowercase();
        let active_ws = self.settings.workspace().display().to_string();
        let branch_label = self.branch.clone();
        let has_git_branch = !branch_label.is_empty() && branch_label != "local";

        let mut picked: Vec<(usize, &core::sessions::Session)> = self
            .store
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, session)| {
                !session.archived
                    && (needle.is_empty() || session.name.to_lowercase().contains(&needle))
            })
            .collect();
        picked.sort_by_key(|(_, session)| std::cmp::Reverse(session.updated_at));

        let grouped = self.settings.groups_sessions();
        let banded = grouped && picked.len() > 6;

        let mut rows = Vec::with_capacity(picked.len());
        for (position, (index, session)) in picked.iter().enumerate() {
            let header = if banded && position == 0 {
                "Recent".to_string()
            } else if banded && position == 6 {
                "Earlier".to_string()
            } else {
                String::new()
            };
            let is_active = *index == self.active;
            let cwd = self.normalized_session_cwd(session);
            let proj = Path::new(&cwd)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "workspace".to_string());
            let meta = if is_active && self.turns.active {
                "running".to_string()
            } else if cwd.eq_ignore_ascii_case(&active_ws) && has_git_branch && is_active {
                branch_label.clone()
            } else {
                String::new()
            };

            rows.push(crate::SessionItem {
                id: *index as i32,
                name: session.name.clone().into(),
                meta: meta.into(),
                header: header.into(),
                cwd: cwd.into(),
                project: proj.into(),
                active: is_active,
                running: is_active && self.turns.active,
                has_branch: has_git_branch,
            });
        }
        rows
    }

    fn archived_rows(&self) -> Vec<crate::SessionItem> {
        self.store
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| s.archived)
            .map(|(index, session)| crate::SessionItem {
                id: index as i32,
                name: session.name.clone().into(),
                meta: "".into(),
                header: "".into(),
                cwd: self.normalized_session_cwd(session).into(),
                project: "".into(),
                active: index == self.active,
                running: false,
                has_branch: false,
            })
            .collect()
    }

    fn tab_rows(&self) -> Vec<crate::TabItem> {
        let active_ws = self.settings.workspace();
        let branch_label = core::workspace::git_branch(&active_ws);
        let has_branch = !branch_label.is_empty() && branch_label != "local";

        let mut tabs = Vec::new();
        for sid in &self.open_tab_ids {
            if let Some((idx, sess)) = self
                .store
                .sessions
                .iter()
                .enumerate()
                .find(|(_, s)| s.id == *sid)
            {
                let is_active = idx == self.active;
                tabs.push(crate::TabItem {
                    session_id: idx as i32,
                    title: sess.name.clone().into(),
                    active: is_active,
                    running: is_active && self.turns.active,
                    failed: is_active && !self.last_error.is_empty(),
                    has_branch,
                });
            }
        }
        if tabs.is_empty() {
            let active_idx = self.active.min(self.store.sessions.len().saturating_sub(1));
            let title = self.active_name();
            tabs.push(crate::TabItem {
                session_id: active_idx as i32,
                title: title.into(),
                active: true,
                running: self.turns.active,
                failed: !self.last_error.is_empty(),
                has_branch,
            });
        }
        tabs
    }

    fn right_tab_rows(&self) -> Vec<crate::RightTabItem> {
        let chg_badge = if self.changed_files.is_empty() {
            String::new()
        } else {
            self.changed_files.len().to_string()
        };
        let mut base = vec![
            (0, "Overview", String::new()),
            (2, "Terminal", String::new()),
            (1, "Files", String::new()),
            (3, "Changes", chg_badge),
        ];
        if self.right_tab == 4 {
            base.push((4, "Usage", String::new()));
        } else if self.right_tab == 5 {
            base.push((5, "Skills", String::new()));
        }
        base.into_iter()
            .map(|(id, label, badge)| crate::RightTabItem {
                id,
                label: label.into(),
                active: self.right_tab == id,
                badge: badge.into(),
            })
            .collect()
    }

    fn active_name(&self) -> String {
        self.store
            .sessions
            .get(self.active)
            .map(|session| session.name.clone())
            .unwrap_or_else(|| "New chat".to_string())
    }
}

fn format_duration(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {}s", secs / 60, secs % 60)
    }
}

fn plain(text: &str) -> String {
    text.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            trimmed
                .strip_prefix("### ")
                .or_else(|| trimmed.strip_prefix("## "))
                .or_else(|| trimmed.strip_prefix("# "))
                .unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("**", "")
}

fn engine_model(settings: &core::settings::Settings) -> Option<String> {
    let model = settings.model.trim();
    if model.is_empty() {
        return Some(DEFAULT_MODEL.to_string());
    }
    if model.contains('/') {
        return Some(model.to_string());
    }
    Some(format!("opencode/{model}"))
}

fn palette_options(active: &str, is_light: bool) -> Vec<crate::OptionItem> {
    core::palette::presets()
        .iter()
        .map(|p| {
            let selected = if is_light {
                p.id == "freebuff-light"
            } else {
                p.id == active && p.id != "freebuff-light"
            };
            crate::OptionItem {
                value: p.id.into(),
                label: p.label.into(),
                description: p.description.into(),
                selected,
            }
        })
        .collect()
}

fn palette_card_rows(active: &str, is_light: bool) -> Vec<crate::PaletteCard> {
    let swatch = |(r, g, b, a): (u8, u8, u8, u8)| -> Brush {
        Brush::SolidColor(Color::from_argb_u8(a, r, g, b))
    };
    core::palette::presets()
        .iter()
        .map(|p| {
            let selected = if p.id == "freebuff-light" {
                is_light && active == "freebuff"
            } else {
                p.id == active && !(is_light && active == "freebuff")
            };
            crate::PaletteCard {
                id: p.id.into(),
                label: p.label.into(),
                description: p.description.into(),
                is_light: p.is_light,
                swatch_bg: swatch(p.swatch_bg),
                swatch_panel: swatch(p.swatch_panel),
                swatch_accent: swatch(p.swatch_accent),
                selected,
            }
        })
        .collect()
}

fn filtered_models(app: &App) -> Vec<crate::OptionItem> {
    let q = app.model_query.trim().to_lowercase();
    let mut items: Vec<&ConfigOptionItem> = app
        .config
        .models
        .iter()
        .filter(|m| {
            if app.free_only {
                let low = m.value.to_lowercase();
                let nm = m.name.to_lowercase();
                if !low.contains("free") && !nm.contains("free") {
                    return false;
                }
            }
            q.is_empty()
                || m.name.to_lowercase().contains(&q)
                || m.value.to_lowercase().contains(&q)
        })
        .collect();
    if q.is_empty() {
        items.sort_by_key(|m| {
            let is_current = m.value == app.config.current_model;
            let is_opencode_free = m.value.starts_with("opencode/") && m.value.contains("free");
            let is_opencode = m.value.starts_with("opencode/");
            (!is_current, !is_opencode_free, !is_opencode, m.name.clone())
        });
    }
    items
        .into_iter()
        .take(150)
        .map(|m| crate::OptionItem {
            value: m.value.clone().into(),
            label: m.name.clone().into(),
            description: m.description.clone().into(),
            selected: m.value == app.config.current_model,
        })
        .collect()
}

fn build_slash_commands(app: &App, filter: &str) -> Vec<crate::OptionItem> {
    let needle = filter.trim().trim_start_matches('/').to_lowercase();
    let mut all = app.slash_commands.clone();
    for (name, desc) in [
        ("review", "Inspect git diff & suggest improvements"),
        ("compact", "Summarize conversation & free context window"),
        ("new", "Start a brand new OpenCode chat session"),
        ("clear", "Clear visible transcript blocks"),
        ("model", "Open the OpenCode model selector"),
        ("help", "Show keyboard shortcuts & slash commands"),
    ] {
        if !all.iter().any(|c| c.name == name) {
            all.push(SlashCommandInfo {
                name: name.to_string(),
                description: desc.to_string(),
            });
        }
    }
    all.into_iter()
        .filter(|c| {
            needle.is_empty()
                || c.name.to_lowercase().contains(&needle)
                || c.description.to_lowercase().contains(&needle)
        })
        .map(|c| crate::OptionItem {
            value: c.name.clone().into(),
            label: c.name.into(),
            description: c.description.into(),
            selected: false,
        })
        .collect()
}

fn short_model_display(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Auto model".to_string();
    }
    if let Some((_, model_part)) = trimmed.split_once('/') {
        let m = model_part.trim();
        if !m.is_empty() {
            return m.to_string();
        }
    }
    trimmed.to_string()
}

fn sync_config_to_ui(ui: &AppWindow, app: &App) {
    let raw_display = app
        .config
        .models
        .iter()
        .find(|m| m.value == app.config.current_model)
        .map(|m| m.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            if app.config.current_model.is_empty() {
                app.settings.model_label()
            } else {
                app.config.current_model.clone()
            }
        });
    let model_display = short_model_display(&raw_display);
    ui.set_model_label(model_display.into());

    let provider_hint = app
        .config
        .current_model
        .split('/')
        .next()
        .filter(|p| !p.is_empty())
        .unwrap_or("opencode");
    ui.set_active_provider(provider_hint.into());

    let effort_display = app
        .config
        .efforts
        .iter()
        .find(|e| e.value == app.config.current_effort)
        .map(|e| e.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Default".to_string());
    ui.set_effort_label(effort_display.into());

    let mode_id = if app.config.current_mode.is_empty() {
        "build".to_string()
    } else {
        app.config.current_mode.clone()
    };
    ui.set_mode_id(mode_id.into());

    ui.set_models(ModelRc::new(VecModel::from(filtered_models(app))));

    let efforts: Vec<crate::OptionItem> = app
        .config
        .efforts
        .iter()
        .map(|e| crate::OptionItem {
            value: e.value.clone().into(),
            label: e.name.clone().into(),
            description: e.description.clone().into(),
            selected: e.value == app.config.current_effort,
        })
        .collect();
    ui.set_efforts(ModelRc::new(VecModel::from(efforts)));

    let modes: Vec<crate::OptionItem> = if app.config.modes.is_empty() {
        vec![
            crate::OptionItem {
                value: "build".into(),
                label: "Build".into(),
                description: "Execute tools".into(),
                selected: true,
            },
            crate::OptionItem {
                value: "plan".into(),
                label: "Plan".into(),
                description: "Read-only planning".into(),
                selected: false,
            },
        ]
    } else {
        app.config
            .modes
            .iter()
            .map(|m| crate::OptionItem {
                value: m.value.clone().into(),
                label: m.name.clone().into(),
                description: m.description.clone().into(),
                selected: m.value == app.config.current_mode,
            })
            .collect()
    };
    ui.set_modes(ModelRc::new(VecModel::from(modes)));
}

fn sync_appearance_to_ui(ui: &AppWindow, settings: &core::settings::Settings) {
    let is_light = matches!(settings.theme.as_str(), "light" | "porcelain")
        || matches!(
            settings.ui_palette.as_str(),
            "catppuccin-latte" | "solarized-light" | "freebuff-light"
        );
    let is_compact = settings.density == "compact";
    let is_strong = settings.contrast == "strong";
    ui.set_is_light(is_light);
    ui.set_is_compact(is_compact);
    ui.set_is_high_contrast(is_strong);
    ui.set_approval_mode(settings.approval_mode.clone().into());
    ui.set_active_palette(settings.ui_palette.clone().into());
    ui.set_palettes(ModelRc::new(VecModel::from(palette_options(
        &settings.ui_palette,
        is_light,
    ))));
    ui.set_palette_cards(ModelRc::new(VecModel::from(palette_card_rows(
        &settings.ui_palette,
        is_light,
    ))));
}

fn spawn_git_refresh(tx: Sender<BgTaskEvent>, root: PathBuf) {
    std::thread::spawn(move || {
        let branch = core::workspace::git_branch(&root);
        let branches = if branch.is_empty() {
            Vec::new()
        } else {
            core::workspace::git_branches(&root)
        };
        let _ = tx.send(BgTaskEvent::GitInfo {
            root,
            branch,
            branches,
        });
    });
}

/// Debounced, off-thread replacement for searching on every filter keystroke.
fn spawn_file_search(tx: Sender<BgTaskEvent>, root: PathBuf, query: String) {
    let generation = FILE_SEARCH_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        // Coalesce a burst of keystrokes into a single filesystem walk.
        std::thread::sleep(Duration::from_millis(140));
        if FILE_SEARCH_GEN.load(Ordering::SeqCst) != generation {
            return;
        }
        let files = core::workspace::search_files(&root, &query, 80);
        let _ = tx.send(BgTaskEvent::FileMatches { root, query, files });
    });
}

fn tree_rows_from_files(files: &[String]) -> Vec<crate::TreeNode> {
    files
        .iter()
        .map(|rel| {
            let name = Path::new(rel)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| rel.clone());
            crate::TreeNode {
                name: name.into(),
                rel_path: rel.clone().into(),
                meta: "match".into(),
                folder: false,
            }
        })
        .collect()
}

/// Push the cached git branch and branch list into the UI. Never spawns `git`,
/// so it is safe to call after a background refresh has landed.
fn apply_branch_to_ui(ui: &AppWindow, app: &App) {
    ui.set_branch(app.branch.clone().into());
    let branches: Vec<crate::OptionItem> = app
        .git_branch_list
        .iter()
        .map(|b| crate::OptionItem {
            selected: *b == app.branch,
            value: b.clone().into(),
            label: b.clone().into(),
            description: "".into(),
        })
        .collect();
    ui.set_git_branches(ModelRc::new(VecModel::from(branches)));
}

fn sync_workspace_views(ui: &AppWindow, app: &App) {
    let root = app.settings.workspace();
    ui.set_workspace(app.settings.workspace_name().into());
    ui.set_workspace_full(root.display().to_string().into());
    apply_branch_to_ui(ui, app);
    ui.set_current_rel_dir(app.current_rel_dir.clone().into());

    // While a filter is active the file list is owned by the background search,
    // so a stray refresh must not overwrite it with the current directory.
    if app.file_filter.trim().is_empty() {
        let entries: Vec<crate::TreeNode> = core::workspace::list_dir(&root, &app.current_rel_dir)
            .into_iter()
            .map(|e| crate::TreeNode {
                name: e.name.into(),
                rel_path: e.rel_path.into(),
                meta: e.size_label.into(),
                folder: e.is_dir,
            })
            .collect();
        ui.set_files(ModelRc::new(VecModel::from(entries)));
    }
    spawn_git_refresh(app.bg_tx.clone(), root.clone());

    let recent_rows: Vec<crate::OptionItem> = {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let active_str = root.display().to_string();
        for p in std::iter::once(&active_str).chain(app.settings.recent_workspaces.iter()) {
            let trimmed = p.trim();
            if trimmed.is_empty() || !seen.insert(trimmed.to_lowercase()) {
                continue;
            }
            if !Path::new(trimmed).is_dir() {
                continue;
            }
            let lbl = Path::new(trimmed)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| trimmed.to_string());
            out.push(crate::OptionItem {
                selected: trimmed.eq_ignore_ascii_case(&active_str),
                value: trimmed.to_string().into(),
                label: lbl.into(),
                description: "".into(),
            });
        }
        out
    };
    ui.set_recent_projects(ModelRc::new(VecModel::from(recent_rows)));
}

fn file_ext_badge(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() && !ext.contains('/') => {
            ext.chars().take(4).collect::<String>().to_ascii_uppercase()
        }
        _ => "FILE".to_string(),
    }
}

fn apply_changes_to_ui(
    ui: &AppWindow,
    app: &mut App,
    items: Vec<core::workspace::ChangedFileItem>,
) {
    app.changed_files = items;
    let mut sum_adds = 0i32;
    let mut sum_dels = 0i32;
    let rows: Vec<crate::ChangedFileRow> = app
        .changed_files
        .iter()
        .map(|c| {
            let (a, d) = core::markdown::count_diff_lines(&c.diff);
            let added = a as i32;
            let removed = d as i32;
            sum_adds += added;
            sum_dels += removed;
            let norm = c.path.replace('\\', "/");
            let (dir, name) = match norm.rsplit_once('/') {
                Some((parent, file)) => (parent.to_string(), file.to_string()),
                None => (String::new(), norm),
            };
            let ext = file_ext_badge(&name);
            let expanded = app.expanded_diff_files.contains(&c.path);
            let diff_lines = ModelRc::new(VecModel::from(split_diff_rows(&c.diff)));
            crate::ChangedFileRow {
                path: c.path.clone().into(),
                dir: dir.into(),
                ext: ext.into(),
                name: name.into(),
                status: c.status.clone().into(),
                added,
                removed,
                diff: c.diff.clone().into(),
                expanded,
                diff_lines,
            }
        })
        .collect();
    ui.set_total_adds(sum_adds);
    ui.set_total_dels(sum_dels);
    ui.set_changed_files(ModelRc::new(VecModel::from(rows)));

    if app.selected_diff_path.is_empty() && !app.changed_files.is_empty() {
        app.selected_diff_path = app.changed_files[0].path.clone();
    }
    if !app.selected_diff_path.is_empty() {
        let diff = app
            .changed_files
            .iter()
            .find(|c| c.path == app.selected_diff_path)
            .map(|c| c.diff.clone())
            .unwrap_or_default();
        app.selected_diff_text = diff.clone();
        ui.set_selected_diff_path(app.selected_diff_path.clone().into());
        ui.set_selected_diff_lines(ModelRc::new(VecModel::from(split_diff_rows(&diff))));
        ui.set_selected_diff_text(diff.into());
    } else {
        ui.set_selected_diff_lines(ModelRc::new(VecModel::from(Vec::<crate::DiffLineRow>::new())));
        ui.set_selected_diff_text("".into());
    }
}

fn spawn_changes_refresh(tx: Sender<BgTaskEvent>, root: PathBuf) {
    std::thread::spawn(move || {
        let items = core::workspace::git_changes(&root);
        let _ = tx.send(BgTaskEvent::ChangesLoaded(items));
    });
}

fn spawn_env_info_refresh(tx: Sender<BgTaskEvent>, root: PathBuf) {
    std::thread::spawn(move || {
        let bin = engine::acp::engine_binary();
        let providers = core::opencode_info::list_providers(&bin);
        let mcp = core::opencode_info::list_mcp_servers(&bin);
        let skills = core::opencode_info::discover_skills(&root);
        let _ = tx.send(BgTaskEvent::EnvInfoLoaded {
            providers,
            mcp,
            skills,
        });
    });
}

fn sync_env_lists_to_ui(ui: &AppWindow, app: &App) {
    let provs: Vec<crate::ProviderRow> = app
        .providers
        .iter()
        .map(|p| crate::ProviderRow {
            name: p.name.clone().into(),
            account: p.account.clone().into(),
            status: p.status.clone().into(),
            stored: p.stored,
        })
        .collect();
    ui.set_providers(ModelRc::new(VecModel::from(provs)));

    let mcps: Vec<crate::McpRow> = app
        .mcp_servers
        .iter()
        .map(|m| crate::McpRow {
            name: m.name.clone().into(),
            transport: m.transport.clone().into(),
            target: m.target.clone().into(),
            status: m.status.clone().into(),
            enabled: m.enabled,
        })
        .collect();
    ui.set_mcp_servers(ModelRc::new(VecModel::from(mcps)));

    let sks: Vec<crate::SkillRow> = app
        .skills
        .iter()
        .map(|s| crate::SkillRow {
            name: s.name.clone().into(),
            scope: s.scope.clone().into(),
            description: s.description.clone().into(),
            path: s.path.clone().into(),
        })
        .collect();
    ui.set_skills(ModelRc::new(VecModel::from(sks)));
}

fn sync_usage_telemetry_to_ui(ui: &AppWindow, session_id: Option<&str>) {
    let usage = core::usage::read();
    let pct = core::usage::percent(usage.as_ref());
    ui.set_usage_remaining(pct);
    ui.set_usage_tip(core::usage::tip(usage.as_ref()).into());
    if let Some(u) = usage {
        ui.set_usage_used(u.used as i32);
        ui.set_usage_limit(u.limit as i32);
    } else {
        ui.set_usage_used(0);
        ui.set_usage_limit(core::usage::daily_limit() as i32);
    }

    let tel = core::usage::read_telemetry();
    ui.set_total_sessions_db(tel.total_sessions as i32);
    ui.set_streak_days(tel.streak_days as i32);
    let week: Vec<crate::ActivityDay> = (0..7)
        .map(|i| crate::ActivityDay {
            label: tel.week_labels[i].into(),
            count: tel.week_counts[i] as i32,
            active: tel.week_counts[i] > 0,
            today: false,
        })
        .collect();
    ui.set_week_days(ModelRc::new(VecModel::from(week)));

    if let Some(sid) = session_id {
        let todos: Vec<crate::TodoRow> = core::usage::read_session_todos(sid)
            .into_iter()
            .map(|t| crate::TodoRow {
                content: t.content.into(),
                status: t.status.into(),
            })
            .collect();
        ui.set_todos(ModelRc::new(VecModel::from(todos)));
    }
}

fn sync_permission(ui: &AppWindow, app: &App) {
    match app.permissions.front() {
        Some(pending) => {
            ui.set_permission_text(pending.title.clone().into());
            ui.set_permission_kind(pending.kind.clone().into());
            ui.set_permission_detail(pending.detail.clone().into());
            ui.set_permission_diff(pending.diff_preview.clone().into());
            ui.set_permission_has_always(pending.has_always);
            let opts: Vec<crate::OptionItem> = pending
                .options
                .iter()
                .filter(|o| !matches!(o.kind.as_str(), "allow_once" | "allow_always" | "reject_once" | "reject_always"))
                .map(|o| crate::OptionItem {
                    value: o.option_id.clone().into(),
                    label: o.label.clone().into(),
                    description: o.kind.clone().into(),
                    selected: false,
                })
                .collect();
            ui.set_permission_options(ModelRc::new(VecModel::from(opts)));
            ui.set_permission_pending(true);
        }
        None => {
            ui.set_permission_text("".into());
            ui.set_permission_kind("other".into());
            ui.set_permission_detail("".into());
            ui.set_permission_diff("".into());
            ui.set_permission_has_always(false);
            ui.set_permission_options(ModelRc::default());
            ui.set_permission_pending(false);
        }
    }
}

fn model_context_capacity(model: &str) -> usize {
    let lower = model.to_ascii_lowercase();
    if lower.contains("32k") {
        32_000
    } else if lower.contains("64k") {
        64_000
    } else if lower.contains("gemini") {
        1_000_000
    } else if lower.contains("claude")
        || lower.contains("sonnet")
        || lower.contains("opus")
        || lower.contains("haiku")
        || lower.contains("200k")
        || lower.contains("glm")
        || lower.contains("kimi")
        || lower.contains("minimax")
    {
        200_000
    } else {
        128_000
    }
}

fn context_usage_stats(app: &App) -> (usize, usize, i32) {
    let start = app.compacted_block_offset.min(app.blocks.len());
    let char_count: usize = app.blocks[start..]
        .iter()
        .map(|b| b.title.len() + b.body.len())
        .sum();
    let active_model = if !app.config.current_model.is_empty() {
        app.config.current_model.as_str()
    } else {
        app.settings.model.as_str()
    };
    let cap_tokens = model_context_capacity(active_model).max(32_000);
    let est_tokens = (app.last_turn_tokens as usize).max(char_count / 4);
    let pct = ((est_tokens * 100) / cap_tokens).min(100) as i32;
    (est_tokens, cap_tokens, pct)
}

fn should_auto_compact(app: &App) -> bool {
    if !app.settings.auto_compact || app.compacting_turn {
        return false;
    }
    let start = app.compacted_block_offset.min(app.blocks.len());
    if app.compacted_since_turn == app.current_turn_id || !app.blocks[start..].iter().any(|b| b.kind == 3) {
        return false;
    }
    let (_, _, pct) = context_usage_stats(app);
    pct >= app.settings.auto_compact_threshold.clamp(50, 95) as i32
}

fn today_date_str() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn format_daily_hours(secs: u64) -> String {
    let mins = secs / 60;
    let h = mins / 60;
    let m = mins % 60;
    format!("{h}:{m:02}")
}

/// Cheap hash of everything `build_transcript_items` reads.
///
/// `refresh()` runs on every 80 ms engine tick, and rebuilding the transcript
/// re-parses markdown, tables and diffs for every block. When nothing changed
/// the rebuild is skipped; when a block streams, only that content differs.
fn refresh(ui: &AppWindow, app: &App) {
    ui.set_projects(ModelRc::new(VecModel::from(app.project_groups())));
    ui.set_sessions(ModelRc::new(VecModel::from(app.rows())));
    ui.set_archived_sessions(ModelRc::new(VecModel::from(app.archived_rows())));
    ui.set_open_tabs(ModelRc::new(VecModel::from(app.tab_rows())));
    ui.set_right_tabs(ModelRc::new(VecModel::from(app.right_tab_rows())));
    ui.set_active_name(app.active_name().into());
    ui.set_session_count(app.store.sessions.len() as i32);
    ui.set_renaming_id(app.renaming);
    ui.set_is_busy(app.turns.active);
    ui.set_is_dictating(app.is_dictating);
    ui.set_finished_runs(app.finished_runs);
    ui.set_last_error(app.last_error.clone().into());
    ui.set_can_go_back(app.nav_cursor > 0);
    ui.set_can_go_forward(app.nav_cursor + 1 < app.nav_history.len());
    ui.set_auto_compact(app.settings.auto_compact);
    ui.set_auto_compact_threshold(app.settings.auto_compact_threshold as i32);
    ui.set_daily_hours_label(format_daily_hours(app.daily_active_secs).into());
    ui.set_session_paused(app.session_paused);
    ui.set_session_stopped_banner(app.session_stopped_banner);
    ui.set_session_timer_label(if app.session_paused { "Paused" } else { "Active" }.into());

    let fingerprint = transcript_fingerprint(app);
    if app.transcript_fingerprint.get() != Some(fingerprint) {
        ui.set_items(ModelRc::new(VecModel::from(build_transcript_items(app))));
        app.transcript_fingerprint.set(Some(fingerprint));
    }

    let (est_tokens, cap_tokens, ctx_pct) = context_usage_stats(app);
    ui.set_context_percent(ctx_pct);
    ui.set_context_summary(
        format!(
            "~{}k / {}k tokens ({} blocks)",
            (est_tokens / 1000).max(if est_tokens > 0 { 1 } else { 0 }),
            cap_tokens / 1000,
            app.blocks.len()
        )
        .into(),
    );

    // Follow-up chips beneath completed response
    let followups: Vec<crate::FollowupChip> = if !app.turns.active
        && app.blocks.iter().any(|b| b.kind == 3)
    {
        let had_err = !app.last_error.is_empty()
            || app.blocks.iter().any(|b| b.failed);
        core::markdown::suggested_followups(!app.changed_files.is_empty(), had_err)
            .into_iter()
            .map(|(l, p)| crate::FollowupChip {
                label: l.into(),
                prompt: p.into(),
            })
            .collect()
    } else {
        Vec::new()
    };
    ui.set_followups(ModelRc::new(VecModel::from(followups)));

    // Queue items
    let queue_rows: Vec<crate::QueueRow> = app
        .turns
        .waiting
        .iter()
        .enumerate()
        .map(|(idx, (txt, _))| crate::QueueRow {
            index: idx as i32,
            text: txt.clone().into(),
        })
        .collect();
    ui.set_queue_items(ModelRc::new(VecModel::from(queue_rows)));

    // Terminal entries & live preview site detection
    let mut term_texts = Vec::with_capacity(app.terminal_entries.len());
    let term_rows: Vec<crate::TerminalEntryRow> = app
        .terminal_entries
        .iter()
        .map(|t| {
            term_texts.push(t.output.clone());
            crate::TerminalEntryRow {
                command: t.command.clone().into(),
                output: t.output.clone().into(),
                status: t.status.clone().into(),
                running: t.running,
                failed: t.failed,
            }
        })
        .collect();
    ui.set_terminal_entries(ModelRc::new(VecModel::from(term_rows)));

    let sites: Vec<crate::PreviewSiteRow> =
        core::workspace::find_preview_targets(&app.settings.workspace(), &term_texts)
            .into_iter()
            .map(|(label, url)| crate::PreviewSiteRow {
                label: label.into(),
                url: url.into(),
            })
            .collect();
    ui.set_preview_sites(ModelRc::new(VecModel::from(sites)));

    // Attachments
    let att_rows: Vec<crate::OptionItem> = app
        .attachments
        .iter()
        .map(|p| {
            let label = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| p.display().to_string());
            let is_img = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif"))
                .unwrap_or(false);
            crate::OptionItem {
                value: p.display().to_string().into(),
                label: label.into(),
                description: if is_img { "image" } else { "file" }.into(),
                selected: false,
            }
        })
        .collect();
    ui.set_attachments(ModelRc::new(VecModel::from(att_rows)));

    // Diff review comments
    let dc_rows: Vec<crate::OptionItem> = app
        .diff_comments
        .iter()
        .map(|(target, comment)| crate::OptionItem {
            value: target.clone().into(),
            label: format!("{target}: {comment}").into(),
            description: comment.clone().into(),
            selected: true,
        })
        .collect();
    ui.set_diff_comments(ModelRc::new(VecModel::from(dc_rows)));

    // Todos
    let todo_rows: Vec<crate::TodoRow> = app
        .todos
        .iter()
        .map(|t| crate::TodoRow {
            content: t.content.clone().into(),
            status: t.status.clone().into(),
        })
        .collect();
    ui.set_todos(ModelRc::new(VecModel::from(todo_rows)));

    sync_permission(ui, app);
}

fn sync_static_lists(ui: &AppWindow, app: &App) {
    ui.set_slash_commands(ModelRc::new(VecModel::from(build_slash_commands(app, ""))));
    sync_appearance_to_ui(ui, &app.settings);
    sync_env_lists_to_ui(ui, app);
}

fn short_path(path: &str, root: &Path) -> String {
    let root_str = root.to_string_lossy().replace('\\', "/");
    let norm = path.replace('\\', "/");
    norm.strip_prefix(&root_str)
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(norm)
}

fn push_block(app: &mut App, block: TranscriptBlock) {
    app.blocks.push(block);
    if app.blocks.len() > 280 {
        let excess = app.blocks.len() - 280;
        app.blocks.drain(0..excess);
    }
}

/// `/clear` empties the transcript.
///
/// Clearing only the local blocks used to leave the engine's session context
/// intact, so the very next prompt still carried the whole conversation. Unless
/// a turn is running, the engine session is restarted as well.
fn clear_transcript(app: &Rc<RefCell<App>>, ui: &AppWindow) {
    let busy = app.borrow().turns.active;
    {
        let mut state = app.borrow_mut();
        state.blocks.clear();
        state.collapsed_turns.clear();
        state.block_feedback.clear();
        state.last_error.clear();
        state.transcript_fingerprint.set(None);
    }
    if busy {
        show_notice(
            ui,
            "Transcript cleared — the running turn keeps its context.",
            false,
        );
        refresh(ui, &app.borrow());
    } else {
        ui.invoke_new_session();
    }
}

fn start_prompt_turn(app: &Rc<RefCell<App>>, ui: &AppWindow, raw: &str) {
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        return;
    }
    if trimmed == "/new" {
        ui.set_composer("".into());
        ui.set_slash_menu_open(false);
        ui.invoke_new_session();
        return;
    }
    if trimmed == "/clear" {
        ui.set_composer("".into());
        ui.set_slash_menu_open(false);
        clear_transcript(app, ui);
        return;
    }
    if trimmed == "/model" {
        ui.set_composer("".into());
        ui.set_slash_menu_open(false);
        ui.set_model_picker_open(true);
        return;
    }
    if trimmed == "/help" {
        ui.set_composer("".into());
        ui.set_slash_menu_open(false);
        ui.set_help_modal_open(true);
        return;
    }
    if trimmed == "/compact" || trimmed.starts_with("/compact ") {
        ui.set_composer("".into());
        ui.set_slash_menu_open(false);
        start_compaction_turn(app, ui, false);
        return;
    }

    let (attachments, diff_comments) = {
        let mut state = app.borrow_mut();
        (
            std::mem::take(&mut state.attachments),
            std::mem::take(&mut state.diff_comments),
        )
    };
    let mut sub_parts: Vec<String> = attachments
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .collect();
    if !diff_comments.is_empty() {
        sub_parts.push(format!("{} diff comment(s)", diff_comments.len()));
    }
    let att_names = sub_parts.join(", ");
    let engine_prompt = format_prompt_with_diff_comments(&trimmed, &diff_comments);

    ui.set_composer("".into());
    ui.set_slash_menu_open(false);
    ui.set_mention_menu_open(false);
    ui.set_diff_comment_target("".into());
    ui.set_diff_comment_draft("".into());
    show_notice(ui, "", false);

    {
        let mut state = app.borrow_mut();
        state.last_error.clear();
        state.last_user_prompt = trimmed.clone();
        if state.prompt_history.last() != Some(&trimmed) {
            state.prompt_history.push(trimmed.clone());
            if state.prompt_history.len() > 80 {
                let extra = state.prompt_history.len() - 80;
                state.prompt_history.drain(0..extra);
            }
        }
        state.prompt_hist_idx = state.prompt_history.len();
        state.session_stopped_banner = false;
        state.work_seq += 1;
        state.current_turn_id += 1;
        let tid = state.current_turn_id;
        let ws = state.settings.workspace();
        state.snapshots.record_turn_start(&ws, tid);
        let user_id = format!("u_{}", state.work_seq);
        push_block(
            &mut state,
            TranscriptBlock {
                id: user_id,
                kind: 0,
                title: String::new(),
                subtitle: att_names,
                body: trimmed.clone(),
                expanded: true,
                running: false,
                failed: false,
                diff_added: 0,
                diff_removed: 0,
                turn_id: tid,
            },
        );
        let active_idx = state.active;
        state.store.touch(active_idx, Some(&trimmed));
        state.save_active_local_blocks();
        state.persist_sessions();

        if state.engine.is_none() {
            show_notice(
                ui,
                "OpenCode engine is not running — click Restart Engine or check opencode.exe.",
                true,
            );
            refresh(ui, &state);
            return;
        }
        let outcome = state.turns.submit(engine_prompt.clone(), attachments.clone());
        if outcome == Submit::Send {
            state.work_seq += 1;
            let work_id = format!("work_{}", state.work_seq);
            state.active_working_id = Some(work_id.clone());
            state.turn_started_at = Some(Instant::now());
            push_block(
                &mut state,
                TranscriptBlock {
                    id: work_id,
                    kind: 1,
                    title: "Working for 0s".to_string(),
                    subtitle: String::new(),
                    body: String::new(),
                    expanded: true,
                    running: true,
                    failed: false,
                    diff_added: 0,
                    diff_removed: 0,
                    turn_id: tid,
                },
            );
            if let Some(engine) = state.engine.as_ref() {
                engine.prompt(engine_prompt, attachments);
            }
            ui.set_status("Working…".into());
            ui.set_elapsed_label("Working · 0s".into());
        } else {
            ui.set_status("Queued behind active turn…".into());
        }
    }
    refresh(ui, &app.borrow());
}

fn dispatch_compaction_on_state(state: &mut App, automatic: bool) -> bool {
    if state.engine.is_none() {
        return false;
    }
    state.compacting_turn = true;
    state.session_stopped_banner = false;
    state.turns.active = true;
    state.work_seq += 1;
    state.current_turn_id += 1;
    let tid = state.current_turn_id;
    let work_id = format!("work_{}", state.work_seq);
    state.active_working_id = Some(work_id.clone());
    state.turn_started_at = Some(Instant::now());
    push_block(
        state,
        TranscriptBlock {
            id: work_id,
            kind: 1,
            title: if automatic {
                "Auto-compacting context…".to_string()
            } else {
                "Compacting context…".to_string()
            },
            subtitle: String::new(),
            body: String::new(),
            expanded: true,
            running: true,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: tid,
        },
    );
    state.work_seq += 1;
    let cmp_id = format!("cmp_{}", state.work_seq);
    push_block(
        state,
        TranscriptBlock {
            id: cmp_id,
            kind: 6,
            title: if automatic {
                format!("Auto-compacting context (≥{}% threshold)", state.settings.auto_compact_threshold)
            } else {
                "Compacting context".to_string()
            },
            subtitle: "compact".to_string(),
            body: String::new(),
            expanded: false,
            running: true,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: tid,
        },
    );
    if let Some(engine) = state.engine.as_ref() {
        engine.prompt(
            "/compact Summarize our conversation, modified files, decisions made, and exact next steps concisely so we can continue cleanly with reduced context.",
            Vec::new(),
        );
    }
    true
}

fn start_compaction_turn(app: &Rc<RefCell<App>>, ui: &AppWindow, automatic: bool) {
    let started = {
        let mut state = app.borrow_mut();
        if state.engine.is_none() {
            show_notice(ui, "OpenCode engine is not running — check opencode.exe.", true);
            return;
        }
        if state.turns.active {
            show_notice(ui, "Wait for active turn to finish before manual compaction.", false);
            return;
        }
        dispatch_compaction_on_state(&mut state, automatic)
    };
    if started {
        ui.set_status("Compacting context…".into());
        ui.set_elapsed_label("Compacting · 0s".into());
        refresh(ui, &app.borrow());
    }
}

fn answer_permission(app: &Rc<RefCell<App>>, ui: &AppWindow, choice: PermissionChoice) {
    {
        let mut state = app.borrow_mut();
        let Some(pending) = state.permissions.pop_front() else {
            return;
        };
        if let Some(engine) = state.engine.as_ref() {
            engine.answer_permission(pending.request_id, choice);
        }
        let label = match choice {
            PermissionChoice::AllowOnce => "Allowed once",
            PermissionChoice::AllowAlways => "Always allowed",
            PermissionChoice::Reject => "Rejected",
        };
        state.work_seq += 1;
        let id = format!("perm_{}", state.work_seq);
        let tid = state.current_turn_id;
        push_block(
            &mut state,
            TranscriptBlock {
                id,
                kind: 7,
                title: String::new(),
                subtitle: String::new(),
                body: format!("{label}: {}", pending.title),
                expanded: false,
                running: false,
                failed: choice == PermissionChoice::Reject,
                diff_added: 0,
                diff_removed: 0,
                turn_id: tid,
            },
        );
    }
    ui.set_status("Working…".into());
    refresh(ui, &app.borrow());
}

/// Push a notice strip into the composer footer.
///
/// `is_error` drives the colour and wrapping in the UI: failures used to be
/// rendered in the brand accent and elided at one line, which made an engine
/// crash look like a success hint with a truncated message.
fn show_notice(ui: &AppWindow, text: &str, is_error: bool) {
    ui.set_notice(text.into());
    ui.set_notice_is_error(is_error);
}

fn turn_failure_notice(app: &App, detail: &str) -> String {
    let lower = detail.to_ascii_lowercase();
    if lower.contains("not running") || lower.contains("could not start") {
        return "OpenCode engine couldn't start — check that `opencode.exe` is installed.".into();
    }
    if detail.trim().is_empty() {
        return "Turn failed — check your OpenCode model or provider configuration.".into();
    }
    if app.settings.model.is_empty() && detail.contains("credits") {
        return "That model requires credits — click the model chip to pick a free OpenCode model.".into();
    }
    format!("Turn failed: {detail}")
}

fn activate_workspace_folder(state: &mut App, ui: &AppWindow, folder: PathBuf, new_engine_session: bool) {
    let folder_str = folder.display().to_string();
    state.settings.last_workspace = folder_str.clone();
    state.settings.recent_workspaces.retain(|w| !w.eq_ignore_ascii_case(&folder_str));
    state.settings.recent_workspaces.insert(0, folder_str);
    state.settings.recent_workspaces.truncate(10);
    state.persist_settings();

    state.current_rel_dir.clear();
    state.file_filter.clear();
    FILE_SEARCH_GEN.fetch_add(1, Ordering::SeqCst);
    // Drop the old repository's branch data before the new refresh lands.
    state.branch.clear();
    state.git_branch_list.clear();
    state.transcript_fingerprint.set(None);
    ui.set_file_filter("".into());
    state.selected_file_path.clear();
    state.selected_file_preview.clear();
    ui.set_selected_file_path("".into());
    ui.set_selected_file_preview("".into());
    state.blocks.clear();
    state.compacted_block_offset = 0;
    state.active_working_id = None;
    state.turn_started_at = None;
    state.turns.failed();
    state.permissions.clear();
    state.snapshots.clear();
    state.expanded_diff_files.clear();
    state.shell_cwd = folder.clone();
    ui.set_shell_cwd(folder.display().to_string().into());
    if new_engine_session {
        let model = engine_model(&state.settings);
        if let Some(engine) = state.engine.as_ref() {
            engine.new_session(folder.clone(), model);
        }
    }
    sync_workspace_views(ui, state);
    spawn_changes_refresh(state.bg_tx.clone(), folder.clone());
    spawn_env_info_refresh(state.bg_tx.clone(), folder);
}

fn switch_to_session(state: &mut App, ui: &AppWindow, idx: usize, record_nav: bool) {
    if idx >= state.store.sessions.len() {
        return;
    }
    state.save_active_local_blocks();
    state.persist_sessions();
    state.active = idx;
    let sid = state.store.sessions[idx].id.clone();
    let is_oc = state.store.sessions[idx].is_opencode;
    let cwd_str = state.store.sessions[idx].cwd.clone();
    let ws = if !cwd_str.is_empty() && PathBuf::from(&cwd_str).is_dir() {
        PathBuf::from(cwd_str)
    } else {
        state.settings.workspace()
    };
    state.ensure_tab_open(&sid);
    if record_nav {
        state.record_history(&sid);
    }
    state.blocks.clear();
    state.compacted_block_offset = 0;
    state.collapsed_turns.clear();
    state.active_working_id = None;
    state.turn_started_at = None;
    state.turns.failed();
    state.permissions.clear();
    state.last_error.clear();
    state.snapshots.clear();
    state.expanded_diff_files.clear();
    state.shell_cwd = ws.clone();
    ui.set_shell_cwd(ws.display().to_string().into());
    if is_oc {
        state.replaying = true;
        state.active_session_id = Some(sid.clone());
        if let Some(engine) = state.engine.as_ref() {
            engine.load_session(sid, ws);
        }
        ui.set_status("Loading session…".into());
    } else {
        state.pending_local_session_id = Some(sid.clone());
        state.active_session_id = None;
        let restored: Vec<TranscriptBlock> = state.store.sessions[idx]
            .load_blocks()
            .into_iter()
            .map(|sb| TranscriptBlock {
                id: sb.id,
                kind: sb.kind,
                title: sb.title,
                subtitle: sb.subtitle,
                body: sb.body,
                expanded: sb.kind != 2,
                running: false,
                failed: sb.failed,
                diff_added: sb.diff_added,
                diff_removed: sb.diff_removed,
                turn_id: sb.turn_id,
            })
            .collect();
        let max_tid = restored.iter().map(|b| b.turn_id).max().unwrap_or(0);
        state.blocks = restored;
        state.current_turn_id = max_tid;
        ui.set_status("Local chat ready".into());
    }
}

fn engine_selftest() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(dwProcessId: u32) -> i32;
        }
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
    use engine::acp::Engine;
    use std::time::Duration;

    let settings = core::settings::Settings::load();
    let workspace = settings.workspace();
    let prompt = std::env::args()
        .skip_while(|arg| arg != "--acp-selftest")
        .nth(1)
        .unwrap_or_else(|| "Reply with exactly: ACP OK".to_string());

    println!("engine binary: {}", engine::acp::engine_binary().display());
    let mut engine = Engine::start(&workspace)?;
    let (session, cfg) = engine.new_session(&workspace)?;
    println!("session: {session} (models={}, modes={})", cfg.models.len(), cfg.modes.len());
    if let Some(model) = engine_model(&settings) {
        let _ = engine.set_model(&model);
        println!("model: {model}");
    }
    engine.prompt(&prompt)?;
    println!("prompt: {prompt}");

    let deadline = Instant::now() + Duration::from_secs(90);
    while Instant::now() < deadline {
        match engine.wait_event(Duration::from_millis(500)) {
            Some(EngineEvent::Ready { agent, version }) => println!("ready: {agent} {version}"),
            Some(EngineEvent::Update(u)) => println!("update: {u:?}"),
            Some(EngineEvent::TurnDone { ok, detail, .. }) => {
                println!("turn done: ok={ok} {detail}");
                break;
            }
            Some(EngineEvent::Failed(err)) => {
                println!("engine error: {err}");
                break;
            }
            Some(EngineEvent::Exited) => break,
            _ => {}
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|arg| arg == "--acp-selftest") {
        return engine_selftest();
    }

    let mut settings = core::settings::Settings::load();
    // The workbench has a single shell now; the legacy theme value is kept only
    // so an old settings.json still loads cleanly.
    if settings.ui_theme != "modern" {
        settings.ui_theme = "modern".to_string();
    }
    let store = core::sessions::SessionStore::load();
    let (bg_tx, bg_rx) = channel::<BgTaskEvent>();

    let initial_tab_ids = store
        .sessions
        .first()
        .map(|s| vec![s.id.clone()])
        .unwrap_or_default();
    let initial_history = initial_tab_ids.clone();
    let today = today_date_str();
    let restored_daily_secs = if settings.daily_date == today {
        settings.daily_secs
    } else {
        0
    };

    let initial_pending_local = store
        .sessions
        .first()
        .filter(|s| !s.is_opencode && s.messages.is_empty())
        .map(|s| s.id.clone());
    let initial_ws = settings.workspace();

    let app = Rc::new(RefCell::new(App {
        settings,
        store,
        active: 0,
        active_session_id: None,
        pending_local_session_id: initial_pending_local,
        open_tab_ids: initial_tab_ids,
        nav_history: initial_history,
        nav_cursor: 0,
        collapsed_projects: HashSet::new(),
        collapsed_turns: HashSet::new(),
        query: String::new(),
        renaming: -1,
        blocks: Vec::new(),
        active_working_id: None,
        current_turn_id: 0,
        turn_started_at: None,
        work_seq: 0,
        finished_runs: 0,
        last_turn_tokens: 0,
        last_error: String::new(),
        compacting_turn: false,
        compacted_since_turn: -1,
        compacted_block_offset: 0,
        last_user_prompt: String::new(),
        session_stopped_banner: false,
        session_paused: false,
        daily_active_secs: restored_daily_secs,
        last_tick_at: Instant::now(),
        last_daily_save_secs: restored_daily_secs,
        block_feedback: BTreeMap::new(),
        diff_comments: Vec::new(),
        expanded_tool_groups: HashSet::new(),
        engine: None,
        turns: TurnQueue::default(),
        permissions: VecDeque::new(),
        config: SessionConfigState::default(),
        slash_commands: Vec::new(),
        attachments: Vec::new(),
        model_query: String::new(),
        free_only: false,
        current_rel_dir: String::new(),
        file_filter: String::new(),
        selected_file_path: String::new(),
        selected_file_preview: String::new(),
        changed_files: Vec::new(),
        branch: String::new(),
        git_branch_list: Vec::new(),
        transcript_fingerprint: Cell::new(None),
        selected_diff_path: String::new(),
        selected_diff_text: String::new(),
        terminal_entries: Vec::new(),
        providers: Vec::new(),
        mcp_servers: Vec::new(),
        skills: Vec::new(),
        todos: Vec::new(),
        right_tab: 0,
        aux_open: true,
        is_dictating: false,
        bg_tx,
        bg_rx,
        snapshots: core::snapshots::TurnSnapshotTracker::default(),
        shell_cwd: initial_ws,
        shell_pid: std::sync::Arc::new(std::sync::Mutex::new(None)),
        shell_history: Vec::new(),
        shell_hist_idx: 0,
        prompt_history: Vec::new(),
        prompt_hist_idx: 0,
        expanded_diff_files: HashSet::new(),
        usage_cost_label: String::new(),
        cached_read_tokens: 0,
        reasoning_tokens: 0,
        replaying: false,
    }));

    let ui = AppWindow::new()?;
    let mut startup_warning: Option<String> = None;

    {
        let (workspace, model, auto_compact, compact_pct) = {
            let state = app.borrow();
            (
                state.settings.workspace(),
                engine_model(&state.settings),
                state.settings.auto_compact,
                state.settings.auto_compact_threshold,
            )
        };
        if let Err(err) =
            core::opencode_info::sync_opencode_compaction_config(auto_compact, compact_pct)
        {
            startup_warning = Some(format!(
                "Could not update the OpenCode compaction config: {err}"
            ));
        }
        let worker = engine::worker::EngineWorker::start(workspace, model);
        app.borrow_mut().engine = Some(worker);
    }

    {
        let state = app.borrow();
        core::palette::apply(&ui, &state.settings);
        sync_workspace_views(&ui, &state);
        sync_config_to_ui(&ui, &state);
        sync_static_lists(&ui, &state);
        spawn_changes_refresh(state.bg_tx.clone(), state.settings.workspace());
        spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
        ui.set_shell_cwd(state.shell_cwd.display().to_string().into());
        ui.set_shell_running(false);
        ui.set_status("Starting OpenCode…".into());
        ui.set_engine_info("OpenCode ACP".into());
    }
    refresh(&ui, &app.borrow());
    sync_usage_telemetry_to_ui(&ui, app.borrow().active_session_id.as_deref());
    if let Some(warning) = startup_warning {
        show_notice(&ui, &warning, true);
    }

    // --- Window handlers (see `wiring`) ---
    wiring::wire_navigation(&ui, &app);
    wiring::wire_sessions(&ui, &app);
    wiring::wire_composer(&ui, &app);
    wiring::wire_mentions(&ui, &app);
    wiring::wire_model(&ui, &app);
    wiring::wire_files(&ui, &app);
    wiring::wire_settings(&ui, &app);
    wiring::wire_permissions(&ui, &app);

    ui.show()?;

    ui.on_start_drag(platform::chrome::begin_drag);
    ui.on_minimize(platform::chrome::minimize);
    ui.on_toggle_maximize(platform::chrome::toggle_maximize);
    {
        let app = app.clone();
        ui.on_close_app(move || {
            {
                let mut state = app.borrow_mut();
                state.settings.daily_date = today_date_str();
                state.settings.daily_secs = state.daily_active_secs;
                state.persist_settings();
            }
            platform::chrome::close();
            let _ = slint::quit_event_loop();
        });
    }

    let frame = {
        let state = app.borrow();
        let palette = core::palette::resolve(&state.settings);
        platform::chrome::FrameColors::from_palette(&palette)
    };

    // Main UI poll timer (drains OpenCode ACP events + background shell/picker/env events + live timer)
    let engine_timer = slint::Timer::default();
    {
        let app = app.clone();
        let weak = ui.as_weak();
        engine_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(80),
            move || {
                let Some(ui) = weak.upgrade() else { return };

                // 1. Update live working elapsed clock & active daily hours counter
                let (elapsed_str, daily_label) = {
                    let mut state = app.borrow_mut();
                    let mut daily_updated = None;
                    if !state.session_paused && state.last_tick_at.elapsed().as_secs() >= 1 {
                        let secs = state.last_tick_at.elapsed().as_secs();
                        state.daily_active_secs += secs;
                        state.last_tick_at = Instant::now();
                        daily_updated = Some(format_daily_hours(state.daily_active_secs));
                        if state
                            .daily_active_secs
                            .saturating_sub(state.last_daily_save_secs)
                            >= 30
                        {
                            state.settings.daily_date = today_date_str();
                            state.settings.daily_secs = state.daily_active_secs;
                            state.last_daily_save_secs = state.daily_active_secs;
                            state.persist_settings();
                        }
                    } else if state.session_paused {
                        state.last_tick_at = Instant::now();
                    }
                    let el = if let (Some(started), Some(wid)) =
                        (state.turn_started_at, state.active_working_id.clone())
                    {
                        let s = format_duration(started.elapsed().as_secs());
                        let label = format!("Working for {s}");
                        if let Some(b) = state.blocks.iter_mut().find(|b| b.id == wid) {
                            if b.title != label {
                                b.title = label;
                            }
                        }
                        Some(format!("Working · {s}"))
                    } else {
                        None
                    };
                    (el, daily_updated)
                };
                if let Some(el) = elapsed_str {
                    ui.set_elapsed_label(el.into());
                }
                if let Some(dl) = daily_label {
                    ui.set_daily_hours_label(dl.into());
                }

                // 2. Drain background UI tasks
                let bg_events: Vec<BgTaskEvent> = {
                    let state = app.borrow();
                    let mut list = Vec::new();
                    while let Ok(ev) = state.bg_rx.try_recv() {
                        list.push(ev);
                    }
                    list
                };
                let mut changed_ui = false;
                for ev in bg_events {
                    changed_ui = true;
                    match ev {
                        BgTaskEvent::PickedFolder(folder) => {
                            let mut state = app.borrow_mut();
                            let idx = state.store.create_in_workspace(&folder.display().to_string());
                            state.active = idx;
                            let sid = state.store.sessions.get(idx).map(|s| s.id.clone()).unwrap_or_default();
                            state.pending_local_session_id = Some(sid.clone());
                            state.ensure_tab_open(&sid);
                            state.record_history(&sid);
                            state.persist_sessions();
                            activate_workspace_folder(&mut state, &ui, folder, true);
                            ui.set_status("Switched workspace".into());
                        }
                        BgTaskEvent::PickedFile(file) => {
                            let mut state = app.borrow_mut();
                            if !state.attachments.contains(&file) {
                                state.attachments.push(file);
                            }
                        }
                        BgTaskEvent::ShellChunk { id, line } => {
                            let mut state = app.borrow_mut();
                            if let Some(entry) =
                                state.terminal_entries.iter_mut().find(|t| t.id == id)
                            {
                                if !entry.output.is_empty() {
                                    entry.output.push('\n');
                                }
                                entry.output.push_str(&line);
                            }
                        }
                        BgTaskEvent::ShellDone { id, ok, output, next_cwd } => {
                            let mut state = app.borrow_mut();
                            if let Some(next) = next_cwd {
                                if next.is_dir() {
                                    state.shell_cwd = next.clone();
                                    ui.set_shell_cwd(next.display().to_string().into());
                                }
                            }
                            if let Some(entry) =
                                state.terminal_entries.iter_mut().find(|t| t.id == id)
                            {
                                entry.running = false;
                                entry.failed = !ok;
                                entry.status = if ok { "done".into() } else { "failed".into() };
                                entry.output = output;
                            }
                            let still_running = state.terminal_entries.iter().any(|t| t.running);
                            ui.set_shell_running(still_running);
                            spawn_changes_refresh(state.bg_tx.clone(), state.settings.workspace());
                        }
                        BgTaskEvent::ChangesLoaded(items) => {
                            let mut state = app.borrow_mut();
                            apply_changes_to_ui(&ui, &mut state, items);
                        }
                        BgTaskEvent::GitInfo {
                            root,
                            branch,
                            branches,
                        } => {
                            let mut state = app.borrow_mut();
                            if root == state.settings.workspace() {
                                state.branch = branch;
                                state.git_branch_list = branches;
                                apply_branch_to_ui(&ui, &state);
                            }
                        }
                        BgTaskEvent::FileMatches { root, query, files } => {
                            let state = app.borrow();
                            if root == state.settings.workspace()
                                && state.file_filter.trim() == query
                            {
                                ui.set_files(ModelRc::new(VecModel::from(tree_rows_from_files(
                                    &files,
                                ))));
                            }
                        }
                        BgTaskEvent::DictationDone(res) => {
                            let mut state = app.borrow_mut();
                            state.is_dictating = false;
                            ui.set_is_dictating(false);
                            match res {
                                Ok(spoken) => {
                                    let existing = ui.get_composer().to_string();
                                    let combined = if existing.trim().is_empty() {
                                        spoken
                                    } else {
                                        format!("{} {spoken}", existing.trim_end())
                                    };
                                    ui.set_composer(combined.into());
                                    ui.set_status("Dictated into composer".into());
                                }
                                Err(msg) => {
                                    show_notice(&ui, &msg, true);
                                    ui.set_status("Dictation stopped".into());
                                }
                            }
                        }
                        BgTaskEvent::EnvInfoLoaded {
                            providers,
                            mcp,
                            skills,
                        } => {
                            let mut state = app.borrow_mut();
                            state.providers = providers;
                            state.mcp_servers = mcp;
                            state.skills = skills;
                            sync_env_lists_to_ui(&ui, &state);
                        }
                    }
                }

                // 3. Drain OpenCode ACP engine events
                let events = match app.borrow().engine.as_ref() {
                    Some(engine) => engine.drain(),
                    None => Vec::new(),
                };
                if events.is_empty() {
                    if changed_ui || app.borrow().turn_started_at.is_some() {
                        refresh(&ui, &app.borrow());
                    }
                    return;
                }

                let mut status: Option<String> = None;
                let mut notice: Option<(String, bool)> = None;
                let mut refresh_config = false;
                let mut refresh_git = false;
                let mut refresh_todos = false;

                {
                    let mut state = app.borrow_mut();
                    for event in events {
                        match event {
                            EngineEvent::Ready { agent, version } => {
                                ui.set_engine_info(format!("{agent} {version} · ACP").into());
                                status = Some(format!("{agent} {version} · ready"));
                            }
                            EngineEvent::SessionReady {
                                session_id,
                                config,
                                replayed,
                            } => {
                                state.replaying = false;
                                state.active_session_id = Some(session_id.clone());
                                if !config.models.is_empty()
                                    || !config.efforts.is_empty()
                                    || !config.modes.is_empty()
                                {
                                    state.config = config;
                                    refresh_config = true;
                                }
                                let cwd = state.settings.workspace().display().to_string();
                                if !replayed {
                                    let upgraded = if let Some(local_id) = state.pending_local_session_id.take() {
                                        if let Some(pos) = state.store.sessions.iter().position(|s| s.id == local_id) {
                                            state.store.sessions[pos].id = session_id.clone();
                                            state.store.sessions[pos].is_opencode = true;
                                            state.store.sessions[pos].cwd = cwd.clone();
                                            for tab in &mut state.open_tab_ids {
                                                if *tab == local_id {
                                                    *tab = session_id.clone();
                                                }
                                            }
                                            for hist in &mut state.nav_history {
                                                if *hist == local_id {
                                                    *hist = session_id.clone();
                                                }
                                            }
                                            Some(pos)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    };
                                    let idx = upgraded.unwrap_or_else(|| {
                                        state.store.upsert_opencode(
                                            &session_id,
                                            "New chat",
                                            &cwd,
                                            0,
                                        )
                                    });
                                    state.active = idx;
                                    state.ensure_tab_open(&session_id);
                                    state.record_history(&session_id);
                                    state.persist_sessions();
                                } else {
                                    state.pending_local_session_id = None;
                                    state.ensure_tab_open(&session_id);
                                    refresh_todos = true;
                                }
                                status = Some("Ready".to_string());
                            }
                            EngineEvent::ConfigUpdated(config) => {
                                if !config.models.is_empty() {
                                    state.config.models = config.models;
                                }
                                if !config.current_model.is_empty() {
                                    state.config.current_model = config.current_model;
                                }
                                if !config.efforts.is_empty() {
                                    state.config.efforts = config.efforts;
                                }
                                if !config.current_effort.is_empty() {
                                    state.config.current_effort = config.current_effort;
                                }
                                if !config.modes.is_empty() {
                                    state.config.modes = config.modes;
                                }
                                if !config.current_mode.is_empty() {
                                    state.config.current_mode = config.current_mode;
                                }
                                refresh_config = true;
                            }
                            EngineEvent::CommandsUpdated(cmds) => {
                                state.slash_commands = cmds;
                                ui.set_slash_commands(ModelRc::new(VecModel::from(
                                    build_slash_commands(&state, ""),
                                )));
                            }
                            EngineEvent::SessionsListed(remote_sessions) => {
                                let ws_now = state.settings.workspace();
                                let ws_now = ws_now.to_string_lossy().to_string();
                                for rs in remote_sessions.into_iter().take(24) {
                                    // The engine lists every workspace it knows; an
                                    // empty cwd means the engine did not say, so
                                    // it is kept as a session for this workspace.
                                    let here = rs.cwd.trim().is_empty()
                                        || rs.cwd.eq_ignore_ascii_case(&ws_now);
                                    if !here {
                                        continue;
                                    }
                                    let stamp =
                                        core::sessions::iso_to_epoch_millis(&rs.updated_at)
                                            .unwrap_or(0);
                                    state.store.upsert_opencode(
                                        &rs.session_id,
                                        &rs.title,
                                        &rs.cwd,
                                        stamp,
                                    );
                                }
                                state.persist_sessions();
                            }
                            EngineEvent::PlanUpdated(items) => {
                                state.todos = items;
                                refresh_todos = false;
                            }
                            EngineEvent::SessionInfoUpdate { title, retry } => {
                                if let Some(t) = title {
                                    let idx = state.active;
                                    state.store.rename(idx, &t);
                                    state.persist_sessions();
                                }
                                if let Some(r) = retry {
                                    status = Some(r);
                                }
                            }
                            EngineEvent::Update(upd) => {
                                apply_stream_update(&mut state, upd);
                            }
                            EngineEvent::Permission {
                                request_id,
                                session: _,
                                title,
                                kind,
                                detail,
                                diff_preview,
                                has_always,
                                options,
                            } => {
                                let is_question = kind == "question"
                                    || options.iter().any(|o| {
                                        !matches!(
                                            o.kind.as_str(),
                                            "allow_once"
                                                | "allow_always"
                                                | "reject_once"
                                                | "reject_always"
                                        )
                                    });
                                if state.settings.approval_mode == "auto" && !is_question {
                                    let choice = if has_always {
                                        PermissionChoice::AllowAlways
                                    } else {
                                        PermissionChoice::AllowOnce
                                    };
                                    if let Some(engine) = state.engine.as_ref() {
                                        engine.answer_permission(request_id, choice);
                                    }
                                    state.work_seq += 1;
                                    let id = format!("auto_{}", state.work_seq);
                                    let tid = state.current_turn_id;
                                    push_block(
                                        &mut state,
                                        TranscriptBlock {
                                            id,
                                            kind: 7,
                                            title: String::new(),
                                            subtitle: String::new(),
                                            body: format!("Mission auto-approved: {title}"),
                                            expanded: false,
                                            running: false,
                                            failed: false,
                                            diff_added: 0,
                                            diff_removed: 0,
                                            turn_id: tid,
                                        },
                                    );
                                } else {
                                    state.permissions.push_back(PendingPermission {
                                        request_id,
                                        kind,
                                        title,
                                        detail,
                                        diff_preview,
                                        has_always,
                                        options,
                                    });
                                    status = Some(
                                        if is_question {
                                            "Waiting for answer"
                                        } else {
                                            "Waiting for approval"
                                        }
                                        .to_string(),
                                    );
                                }
                            }
                            EngineEvent::TurnDone {
                                ok,
                                stop_reason: _,
                                detail,
                                total_tokens,
                                input_tokens,
                                output_tokens,
                                cached_read_tokens,
                                reasoning_tokens,
                                cost_label,
                            } => {
                                let elapsed = state
                                    .turn_started_at
                                    .take()
                                    .map(|s| format_duration(s.elapsed().as_secs()))
                                    .unwrap_or_else(|| "0s".to_string());
                                let was_compacting = state.compacting_turn;
                                state.compacting_turn = false;
                                if was_compacting {
                                    let mut summary_len = 0usize;
                                    if let Some(cmp) = state
                                        .blocks
                                        .iter_mut()
                                        .rev()
                                        .find(|b| b.kind == 6 && b.subtitle == "compact")
                                    {
                                        cmp.running = false;
                                        cmp.failed = !ok;
                                        cmp.title = if ok {
                                            "Compacted context".to_string()
                                        } else {
                                            "Context compaction failed".to_string()
                                        };
                                        summary_len = cmp.body.len();
                                    }
                                    if let Some(wid) = state.active_working_id.take() {
                                        if let Some(b) = state.blocks.iter_mut().find(|b| b.id == wid) {
                                            b.running = false;
                                            b.failed = !ok;
                                            b.title = if ok {
                                                format!("Compacted context · {elapsed}")
                                            } else {
                                                format!("Compaction stopped after {elapsed}")
                                            };
                                        }
                                    }
                                    if ok {
                                        let (_, cap, _) = context_usage_stats(&state);
                                        let post_tokens = (summary_len / 4).max(1_500).min(cap / 3) as u64;
                                        state.last_turn_tokens = post_tokens;
                                        state.compacted_since_turn = state.current_turn_id;
                                        state.compacted_block_offset = state.blocks.len();
                                    }
                                } else if let Some(wid) = state.active_working_id.take() {
                                    if let Some(b) = state.blocks.iter_mut().find(|b| b.id == wid) {
                                        b.running = false;
                                        b.failed = !ok;
                                        b.title = if ok {
                                            format!("Worked for {elapsed}")
                                        } else {
                                            format!("Stopped after {elapsed}")
                                        };
                                        if total_tokens > 0 {
                                            b.subtitle = format!("{total_tokens} tokens");
                                        }
                                    }
                                }
                                for b in &mut state.blocks {
                                    if b.running {
                                        b.running = false;
                                    }
                                }
                                if !was_compacting && total_tokens > 0 {
                                    state.last_turn_tokens = total_tokens;
                                    if cached_read_tokens > 0 {
                                        state.cached_read_tokens = cached_read_tokens;
                                    }
                                    if reasoning_tokens > 0 {
                                        state.reasoning_tokens = reasoning_tokens;
                                    }
                                    if !cost_label.is_empty() {
                                        state.usage_cost_label = cost_label.clone();
                                    }
                                    let mut summary = format!(
                                        "Last turn: {total_tokens} ({input_tokens} in / {output_tokens} out"
                                    );
                                    if cached_read_tokens > 0 {
                                        summary.push_str(&format!(" / {cached_read_tokens} cached"));
                                    }
                                    if reasoning_tokens > 0 {
                                        summary.push_str(&format!(" / {reasoning_tokens} reason"));
                                    }
                                    summary.push(')');
                                    if !cost_label.is_empty() {
                                        summary.push_str(&format!(" · {cost_label}"));
                                    }
                                    ui.set_tokens_label(summary.into());
                                }
                                if ok {
                                    state.finished_runs += 1;
                                } else {
                                    state.last_error = detail.clone();
                                }
                                state.permissions.clear();
                                state.save_active_local_blocks();
                                state.persist_sessions();
                                refresh_git = true;
                                refresh_todos = true;
                                if ok {
                                    notice = Some((String::new(), false));
                                } else {
                                    notice = Some((turn_failure_notice(&state, &detail), true));
                                }

                                // Proactive early compaction: compact at 80% threshold instead of waiting until context is full!
                                if ok && !was_compacting && should_auto_compact(&state) {
                                    if dispatch_compaction_on_state(&mut state, true) {
                                        status = Some("Auto-compacting context (early threshold)…".to_string());
                                        ui.set_elapsed_label("Compacting · 0s".into());
                                    } else {
                                        state.turns.active = false;
                                        status = Some("Ready".to_string());
                                        ui.set_elapsed_label("".into());
                                    }
                                } else {
                                    match state.turns.finished() {
                                        Some((next_prompt, next_att)) => {
                                            state.work_seq += 1;
                                            state.current_turn_id += 1;
                                            let tid = state.current_turn_id;
                                            let work_id = format!("work_{}", state.work_seq);
                                            state.active_working_id = Some(work_id.clone());
                                            state.turn_started_at = Some(Instant::now());
                                            push_block(
                                                &mut state,
                                                TranscriptBlock {
                                                    id: work_id,
                                                    kind: 1,
                                                    title: "Working for 0s".to_string(),
                                                    subtitle: String::new(),
                                                    body: String::new(),
                                                    expanded: true,
                                                    running: true,
                                                    failed: false,
                                                    diff_added: 0,
                                                    diff_removed: 0,
                                                    turn_id: tid,
                                                },
                                            );
                                            if let Some(engine) = state.engine.as_ref() {
                                                engine.prompt(next_prompt, next_att);
                                                status = Some("Working…".to_string());
                                            } else {
                                                state.turns.failed();
                                                status = Some("Engine error".to_string());
                                            }
                                        }
                                        None => {
                                            status = Some(if was_compacting && ok { "Context compacted" } else { "Ready" }.to_string());
                                            ui.set_elapsed_label("".into());
                                        }
                                    }
                                }
                            }
                            EngineEvent::Diagnostic(raw) => {
                                state.work_seq += 1;
                                let id = format!("diag_{}", state.work_seq);
                                let tid = state.current_turn_id;
                                push_block(
                                    &mut state,
                                    TranscriptBlock {
                                        id,
                                        kind: 7,
                                        title: String::new(),
                                        subtitle: String::new(),
                                        body: format!("opencode · {raw}"),
                                        expanded: false,
                                        running: false,
                                        failed: false,
                                        diff_added: 0,
                                        diff_removed: 0,
                                        turn_id: tid,
                                    },
                                );
                            }
                            EngineEvent::UsageUpdate { used, size, cached_read, reasoning, cost_label } => {
                                if used > 0 {
                                    state.last_turn_tokens = used;
                                }
                                if cached_read > 0 {
                                    state.cached_read_tokens = cached_read;
                                }
                                if reasoning > 0 {
                                    state.reasoning_tokens = reasoning;
                                }
                                if !cost_label.is_empty() {
                                    state.usage_cost_label = cost_label;
                                }
                                if used > 0 {
                                    let mut parts = if size > 0 {
                                        vec![format!("Context: {used} / {size}")]
                                    } else {
                                        vec![format!("Context: {used} tokens")]
                                    };
                                    if state.cached_read_tokens > 0 {
                                        parts.push(format!("{} cached", state.cached_read_tokens));
                                    }
                                    if state.reasoning_tokens > 0 {
                                        parts.push(format!("{} reason", state.reasoning_tokens));
                                    }
                                    if !state.usage_cost_label.is_empty() {
                                        parts.push(state.usage_cost_label.clone());
                                    }
                                    ui.set_tokens_label(parts.join(" · ").into());
                                }
                            }
                            EngineEvent::Failed(err) => {
                                state.last_error = err.clone();
                                notice = Some((turn_failure_notice(&state, &err), true));
                                state.turn_started_at = None;
                                state.active_working_id = None;
                                state.permissions.clear();
                                state.turns.failed();
                                status = Some("Engine error".to_string());
                            }
                            EngineEvent::Exited => {
                                state.last_error = "OpenCode engine stopped".into();
                                notice = Some((
                                    "OpenCode engine stopped — click Restart Engine or reopen Tervixa Wiggle."
                                        .to_string(),
                                    true,
                                ));
                                state.turn_started_at = None;
                                state.active_working_id = None;
                                state.permissions.clear();
                                state.turns.failed();
                                status = Some("Engine stopped".to_string());
                            }
                        }
                    }
                    if refresh_config {
                        sync_config_to_ui(&ui, &state);
                    }
                    if refresh_git {
                        sync_workspace_views(&ui, &state);
                        spawn_changes_refresh(state.bg_tx.clone(), state.settings.workspace());
                    }
                    if refresh_todos {
                        if let Some(sid) = state.active_session_id.as_deref() {
                            let db_todos = core::usage::read_session_todos(sid);
                            if !db_todos.is_empty() {
                                state.todos = db_todos;
                            }
                        }
                    }
                }
                if let Some(status) = status {
                    ui.set_status(status.into());
                }
                if let Some((text, is_error)) = notice {
                    show_notice(&ui, &text, is_error);
                }
                refresh(&ui, &app.borrow());
            },
        );
    }
    let _keep_timer = engine_timer;

    // Periodic usage & telemetry meter refresh (reads opencode.db safely RO every 5s)
    let usage_timer = slint::Timer::default();
    {
        let app = app.clone();
        let weak = ui.as_weak();
        usage_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(5),
            move || {
                let Some(ui) = weak.upgrade() else { return };
                let sid = app.borrow().active_session_id.clone();
                sync_usage_telemetry_to_ui(&ui, sid.as_deref());
            },
        );
    }
    let _keep_usage = usage_timer;

    platform::chrome::install(ui.as_weak(), frame);
    ui.run()?;
    Ok(())
}

#[cfg(test)]
mod tests_focus;

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    fn test_app() -> App {
        let (bg_tx, bg_rx) = channel();
        App {
            settings: core::settings::Settings::default(),
            store: core::sessions::SessionStore::for_test(
                std::env::temp_dir().join("wiggle-ui-test-sessions.json"),
                Vec::new(),
            ),
            active: 0,
            active_session_id: None,
            pending_local_session_id: None,
            open_tab_ids: Vec::new(),
            nav_history: Vec::new(),
            nav_cursor: 0,
            collapsed_projects: HashSet::new(),
            collapsed_turns: HashSet::new(),
            query: String::new(),
            renaming: -1,
            blocks: Vec::new(),
            compacted_block_offset: 0,
            active_working_id: None,
            current_turn_id: 1,
            turn_started_at: None,
            work_seq: 0,
            finished_runs: 0,
            last_turn_tokens: 0,
            last_error: String::new(),
            compacting_turn: false,
            compacted_since_turn: -1,
            last_user_prompt: String::new(),
            session_stopped_banner: false,
            session_paused: false,
            daily_active_secs: 0,
            last_tick_at: Instant::now(),
            last_daily_save_secs: 0,
            block_feedback: BTreeMap::new(),
            diff_comments: Vec::new(),
            expanded_tool_groups: HashSet::new(),
            engine: None,
            turns: TurnQueue::default(),
            permissions: VecDeque::new(),
            config: SessionConfigState::default(),
            slash_commands: Vec::new(),
            attachments: Vec::new(),
            model_query: String::new(),
            free_only: false,
            current_rel_dir: String::new(),
            file_filter: String::new(),
            selected_file_path: String::new(),
            selected_file_preview: String::new(),
            changed_files: Vec::new(),
            selected_diff_path: String::new(),
            selected_diff_text: String::new(),
            terminal_entries: Vec::new(),
            providers: Vec::new(),
            mcp_servers: Vec::new(),
            skills: Vec::new(),
            todos: Vec::new(),
            right_tab: 0,
            aux_open: true,
            is_dictating: false,
            branch: String::new(),
            git_branch_list: Vec::new(),
            transcript_fingerprint: Cell::new(None),
            bg_tx,
            bg_rx,
            snapshots: core::snapshots::TurnSnapshotTracker::default(),
            shell_cwd: PathBuf::new(),
            shell_pid: std::sync::Arc::new(std::sync::Mutex::new(None)),
            shell_history: Vec::new(),
            shell_hist_idx: 0,
            prompt_history: Vec::new(),
            prompt_hist_idx: 0,
            expanded_diff_files: HashSet::new(),
            usage_cost_label: String::new(),
            cached_read_tokens: 0,
            reasoning_tokens: 0,
            replaying: false,
        }
    }

    #[test]
    fn maps_terminal_tool_call_and_output_to_freebuff_command_block() {
        let mut app = test_app();
        apply_stream_update(
            &mut app,
            StreamUpdate::ToolCall {
                id: "call_1".into(),
                name: "bash".into(),
                title: "cargo test".into(),
                kind: "execute".into(),
                status: "pending".into(),
                command: "cargo test".into(),
                locations: vec![],
                child_title: None,
            },
        );
        assert_eq!(app.blocks.len(), 1);
        assert_eq!(app.blocks[0].kind, 4);
        assert_eq!(app.blocks[0].title, "cargo test");
        assert!(app.blocks[0].running);
        assert_eq!(app.terminal_entries.len(), 1);

        apply_stream_update(
            &mut app,
            StreamUpdate::ToolCallUpdate {
                id: "call_1".into(),
                status: "completed".into(),
                title: None,
                kind: None,
                command: None,
                output: Some("test result: ok".into()),
                error: None,
                diffs: vec![],
                locations: vec![],
                child_title: None,
            },
        );
        assert!(!app.blocks[0].running);
        assert_eq!(app.blocks[0].subtitle, "done");
        assert_eq!(app.blocks[0].body, "test result: ok");
        assert_eq!(app.terminal_entries[0].output, "test result: ok");
    }

    #[test]
    fn turn_queue_serializes_prompts() {
        let mut turns = TurnQueue::default();
        assert_eq!(turns.submit("one".into(), vec![]), Submit::Send);
        assert_eq!(turns.submit("two".into(), vec![]), Submit::Queued);
        assert_eq!(turns.finished().unwrap().0, "two");
        assert!(turns.finished().is_none());
    }

    #[test]
    fn early_compaction_triggers_at_80_percent_and_routes_output() {
        let mut app = test_app();
        app.last_turn_tokens = 102_400; // 80% of 128k default window
        app.current_turn_id = 2;
        push_block(
            &mut app,
            TranscriptBlock {
                id: "m1".into(),
                kind: 3,
                title: String::new(),
                subtitle: String::new(),
                body: "Answer".into(),
                expanded: true,
                running: false,
                failed: false,
                diff_added: 0,
                diff_removed: 0,
                turn_id: 2,
            },
        );
        let (_, cap, pct) = context_usage_stats(&app);
        assert_eq!(cap, 128_000);
        assert_eq!(pct, 80);
        assert!(should_auto_compact(&app));

        // While compacting_turn is active, assistant summary text routes cleanly into the compact block
        app.compacting_turn = true;
        push_block(
            &mut app,
            TranscriptBlock {
                id: "cmp_1".into(),
                kind: 6,
                title: "Compacting context".into(),
                subtitle: "compact".into(),
                body: String::new(),
                expanded: false,
                running: true,
                failed: false,
                diff_added: 0,
                diff_removed: 0,
                turn_id: 3,
            },
        );
        apply_stream_update(&mut app, StreamUpdate::AgentMessageChunk("Key summary".into()));
        assert_eq!(app.blocks.last().unwrap().id, "cmp_1");
        assert_eq!(app.blocks.last().unwrap().body, "Key summary");
        assert!(!should_auto_compact(&app));

        // After compaction finishes and advances compacted_block_offset + current_turn_id,
        // old blocks must NOT inflate context_usage_stats or re-trigger compaction on the next turn.
        app.compacting_turn = false;
        app.compacted_since_turn = 3;
        app.compacted_block_offset = app.blocks.len();
        app.last_turn_tokens = 2_000;
        app.current_turn_id = 4;
        push_block(
            &mut app,
            TranscriptBlock {
                id: "m_huge".into(),
                kind: 3,
                title: String::new(),
                subtitle: String::new(),
                body: "x".repeat(480_000),
                expanded: true,
                running: false,
                failed: false,
                diff_added: 0,
                diff_removed: 0,
                turn_id: 2,
            },
        );
        // Push small post-compaction reply: only post-compaction slice is counted!
        let _old_len = app.blocks.len();
        app.compacted_block_offset = app.blocks.len();
        push_block(
            &mut app,
            TranscriptBlock {
                id: "m_after".into(),
                kind: 3,
                title: String::new(),
                subtitle: String::new(),
                body: "Short answer after compact.".into(),
                expanded: true,
                running: false,
                failed: false,
                diff_added: 0,
                diff_removed: 0,
                turn_id: 4,
            },
        );
        let (_, _, after_pct) = context_usage_stats(&app);
        assert!(after_pct < 10);
        assert!(!should_auto_compact(&app));
    }

    #[test]
    fn parses_colored_diff_lines_for_transcript() {
        let rows = parse_diff_lines_for_block("@@ -1,2 +1,2 @@\n-old line\n+new line\n ctx");
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].kind, 3);
        assert_eq!(rows[1].kind, 2);
        assert_eq!(rows[2].kind, 1);
        assert_eq!(rows[3].kind, 0);
    }

    #[test]
    fn groups_consecutive_finished_tool_blocks() {
        let mut app = test_app();
        app.blocks.push(TranscriptBlock {
            id: "c1".into(),
            kind: 4,
            title: "git status".into(),
            subtitle: "done".into(),
            body: "clean".into(),
            expanded: false,
            running: false,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: 1,
        });
        app.blocks.push(TranscriptBlock {
            id: "c2".into(),
            kind: 4,
            title: "cargo test".into(),
            subtitle: "done".into(),
            body: "20 passed".into(),
            expanded: false,
            running: false,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: 1,
        });
        app.blocks.push(TranscriptBlock {
            id: "r1".into(),
            kind: 6,
            title: "Read".into(),
            subtitle: "src/main.rs".into(),
            body: String::new(),
            expanded: false,
            running: false,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: 1,
        });
        app.blocks.push(TranscriptBlock {
            id: "r2".into(),
            kind: 6,
            title: "Search".into(),
            subtitle: "build_transcript_items".into(),
            body: String::new(),
            expanded: false,
            running: false,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: 1,
        });
        let items = build_transcript_items(&app);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id.as_str(), "grp_4_c1");
        assert_eq!(items[0].group_count, 2);
        assert!(!items[0].expanded);
        assert_eq!(items[1].id.as_str(), "grp_6_r1");
        assert_eq!(items[1].title.as_str(), "Explored 2 items");

        app.expanded_tool_groups.insert("grp_4_c1".into());
        let expanded_items = build_transcript_items(&app);
        assert!(expanded_items[0].expanded);
    }

    #[test]
    fn prepends_diff_comments_to_prompt_and_renders_table_rows() {
        let prompt = format_prompt_with_diff_comments(
            "Fix this",
            &[("main.rs:12 | +foo()".into(), "Use bar() instead".into())],
        );
        assert!(prompt.starts_with("Inline diff review comments:\n- main.rs:12 | +foo(): Use bar() instead\n\nFix this"));

        let mut app = test_app();
        app.blocks.push(TranscriptBlock {
            id: "m_tbl".into(),
            kind: 3,
            title: String::new(),
            subtitle: String::new(),
            body: "| Col A | Col B |\n| --- | --- |\n| 1 | 2 |".into(),
            expanded: true,
            running: false,
            failed: false,
            diff_added: 0,
            diff_removed: 0,
            turn_id: 1,
        });
        let items = build_transcript_items(&app);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].table_rows.row_count(), 2);
    }
}
