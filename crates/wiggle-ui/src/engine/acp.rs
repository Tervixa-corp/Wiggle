//! OpenCode AI engine integration over the Agent Client Protocol (ACP).
//!
//! Drives `opencode acp` over stdin/stdout NDJSON JSON-RPC (no HTTP listener).
//! Emits structured updates (message chunks, thinking, tool calls, diffs,
//! subagent child info, slash commands, model/effort/mode config options,
//! permission requests, token usage, and session lists) so the UI can render
//! the Freebuff visual experience powered entirely by OpenCode.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigOptionItem {
    pub value: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Default)]
pub struct SessionConfigState {
    pub current_model: String,
    pub current_effort: String,
    pub current_mode: String,
    pub models: Vec<ConfigOptionItem>,
    pub efforts: Vec<ConfigOptionItem>,
    pub modes: Vec<ConfigOptionItem>,
}

#[derive(Debug, Clone)]
pub struct SlashCommandInfo {
    pub name: String,
    pub description: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct OpenCodeSession {
    pub session_id: String,
    pub cwd: String,
    pub title: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct DiffChunk {
    pub path: String,
    pub preview: String,
    pub added: usize,
    pub removed: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum StreamUpdate {
    UserMessageChunk(String),
    AgentMessageChunk(String),
    AgentThoughtChunk(String),
    ToolCall {
        id: String,
        name: String,
        title: String,
        kind: String,
        status: String,
        command: String,
        locations: Vec<String>,
        child_title: Option<String>,
    },
    ToolCallUpdate {
        id: String,
        status: String,
        title: Option<String>,
        kind: Option<String>,
        command: Option<String>,
        output: Option<String>,
        error: Option<String>,
        diffs: Vec<DiffChunk>,
        locations: Vec<String>,
        child_title: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionChoice {
    AllowOnce,
    AllowAlways,
    Reject,
}

#[derive(Debug, Clone)]
pub struct PermissionOption {
    pub option_id: String,
    pub label: String,
    pub kind: String,
}

/// Structured events emitted by the OpenCode ACP child process.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum EngineEvent {
    Ready {
        agent: String,
        version: String,
    },
    SessionReady {
        session_id: String,
        config: SessionConfigState,
        replayed: bool,
    },
    ConfigUpdated(SessionConfigState),
    CommandsUpdated(Vec<SlashCommandInfo>),
    SessionsListed(Vec<OpenCodeSession>),
    PlanUpdated(Vec<crate::core::usage::TodoItem>),
    UsageUpdate {
        used: u64,
        size: u64,
        cached_read: u64,
        reasoning: u64,
        cost_label: String,
    },
    SessionInfoUpdate {
        title: Option<String>,
        retry: Option<String>,
    },
    Update(StreamUpdate),
    Permission {
        request_id: u64,
        session: String,
        title: String,
        kind: String,
        detail: String,
        diff_preview: String,
        has_always: bool,
        options: Vec<PermissionOption>,
    },
    TurnDone {
        ok: bool,
        stop_reason: String,
        detail: String,
        total_tokens: u64,
        input_tokens: u64,
        output_tokens: u64,
        cached_read_tokens: u64,
        reasoning_tokens: u64,
        cost_label: String,
    },
    Exited,
    Diagnostic(String),
    Failed(String),
}

#[derive(Debug, PartialEq)]
pub enum Frame {
    Request {
        id: u64,
        method: String,
        params: serde_json::Value,
    },
    Response {
        id: u64,
        result: Option<serde_json::Value>,
        error: Option<String>,
    },
    Notification {
        method: String,
        params: serde_json::Value,
    },
    Unknown(String),
}

pub fn parse_frame(line: &str) -> Frame {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Frame::Unknown(String::new());
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Frame::Unknown(trimmed.to_string());
    };
    let method = value.get("method").and_then(|m| m.as_str());
    match (value.get("id").and_then(|i| i.as_u64()), method) {
        (Some(id), Some(method)) => Frame::Request {
            id,
            method: method.to_string(),
            params: value.get("params").cloned().unwrap_or(serde_json::Value::Null),
        },
        (Some(id), None) => {
            let error = value.get("error").map(|e| {
                e.get("message")
                    .and_then(|m| m.as_str())
                    .map(|m| m.to_string())
                    .unwrap_or_else(|| e.to_string())
            });
            Frame::Response {
                id,
                result: value.get("result").cloned(),
                error,
            }
        }
        (None, Some(method)) => Frame::Notification {
            method: method.to_string(),
            params: value.get("params").cloned().unwrap_or(serde_json::Value::Null),
        },
        _ => Frame::Unknown(trimmed.to_string()),
    }
}

pub fn parse_config_options(value: &serde_json::Value) -> SessionConfigState {
    let mut state = SessionConfigState::default();
    let Some(options) = value
        .get("configOptions")
        .or_else(|| value.pointer("/update/configOptions"))
        .and_then(|v| v.as_array())
    else {
        return state;
    };

    for opt in options {
        let id = opt.get("id").and_then(|v| v.as_str()).unwrap_or_default();
        let current = opt
            .get("currentValue")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let items: Vec<ConfigOptionItem> = opt
            .get("options")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let value = item.get("value").and_then(|v| v.as_str())?.to_string();
                        let name = item
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or(&value)
                            .to_string();
                        let description = item
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        Some(ConfigOptionItem {
                            value,
                            name,
                            description,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        match id {
            "model" => {
                state.current_model = current;
                state.models = items;
            }
            "effort" => {
                state.current_effort = current;
                state.efforts = items;
            }
            "mode" => {
                state.current_mode = current;
                state.modes = items;
            }
            _ => {}
        }
    }
    state
}

fn update_text(update: &serde_json::Value) -> String {
    if let Some(text) = update.pointer("/content/text").and_then(|t| t.as_str()) {
        return text.to_string();
    }
    if let Some(text) = update.get("text").and_then(|t| t.as_str()) {
        return text.to_string();
    }
    String::new()
}

fn extract_locations(v: &serde_json::Value) -> Vec<String> {
    v.get("locations")
        .and_then(|l| l.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("path").and_then(|p| p.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn extract_command_from_input(raw: Option<&serde_json::Value>) -> String {
    let Some(obj) = raw.and_then(|v| v.as_object()) else {
        return String::new();
    };
    for key in ["command", "cmd"] {
        if let Some(cmd) = obj.get(key).and_then(|v| v.as_str()) {
            if !cmd.trim().is_empty() {
                return cmd.trim().to_string();
            }
        }
    }
    String::new()
}

fn format_diff_preview(path: &str, old_text: Option<&str>, new_text: &str) -> DiffChunk {
    let old_lines: Vec<&str> = old_text.unwrap_or("").lines().collect();
    let new_lines: Vec<&str> = new_text.lines().collect();

    if old_text.is_none() {
        let added = new_lines.len();
        let preview = new_lines
            .iter()
            .take(36)
            .map(|l| format!("+ {l}"))
            .collect::<Vec<_>>()
            .join("\n");
        return DiffChunk {
            path: path.to_string(),
            preview,
            added,
            removed: 0,
        };
    }

    let mut out = Vec::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    let mut i = 0usize;
    let mut j = 0usize;

    while i < old_lines.len() || j < new_lines.len() {
        if i < old_lines.len() && j < new_lines.len() && old_lines[i] == new_lines[j] {
            i += 1;
            j += 1;
            continue;
        }
        // Look ahead slightly for re-sync
        let mut synced = false;
        for look in 1..=6 {
            if j + look < new_lines.len() && i < old_lines.len() && old_lines[i] == new_lines[j + look] {
                for k in 0..look {
                    out.push(format!("+ {}", new_lines[j + k]));
                    added += 1;
                }
                j += look;
                synced = true;
                break;
            }
            if i + look < old_lines.len() && j < new_lines.len() && old_lines[i + look] == new_lines[j] {
                for k in 0..look {
                    out.push(format!("- {}", old_lines[i + k]));
                    removed += 1;
                }
                i += look;
                synced = true;
                break;
            }
        }
        if !synced {
            if i < old_lines.len() {
                out.push(format!("- {}", old_lines[i]));
                removed += 1;
                i += 1;
            }
            if j < new_lines.len() {
                out.push(format!("+ {}", new_lines[j]));
                added += 1;
                j += 1;
            }
        }
    }

    if out.len() > 40 {
        let extra = out.len() - 40;
        out.truncate(40);
        out.push(format!("… (+{extra} more diff lines)"));
    }

    DiffChunk {
        path: path.to_string(),
        preview: out.join("\n"),
        added,
        removed,
    }
}

fn extract_tool_content_and_diffs(v: &serde_json::Value) -> (Option<String>, Vec<DiffChunk>) {
    let mut text_parts = Vec::new();
    let mut diffs = Vec::new();
    if let Some(arr) = v.get("content").and_then(|c| c.as_array()) {
        for item in arr {
            match item.get("type").and_then(|t| t.as_str()) {
                Some("content") => {
                    if let Some(t) = item.pointer("/content/text").and_then(|x| x.as_str()) {
                        if !t.is_empty() {
                            text_parts.push(t.to_string());
                        }
                    }
                }
                Some("diff") => {
                    let path = item
                        .get("path")
                        .and_then(|p| p.as_str())
                        .unwrap_or("file");
                    let old_text = item.get("oldText").and_then(|o| o.as_str());
                    let new_text = item.get("newText").and_then(|n| n.as_str()).unwrap_or("");
                    diffs.push(format_diff_preview(path, old_text, new_text));
                }
                _ => {
                    if let Some(t) = item.get("text").and_then(|x| x.as_str()) {
                        if !t.is_empty() {
                            text_parts.push(t.to_string());
                        }
                    }
                }
            }
        }
    }
    let text = if text_parts.is_empty() {
        None
    } else {
        Some(text_parts.join("\n"))
    };
    (text, diffs)
}

fn request_session(params: &serde_json::Value) -> String {
    params
        .get("sessionId")
        .and_then(|s| s.as_str())
        .unwrap_or_default()
        .to_string()
}

pub fn permission_title(params: &serde_json::Value) -> String {
    for pointer in [
        "/title",
        "/toolCall/title",
        "/subject/toolCall/title",
        "/update/title",
    ] {
        if let Some(title) = params.pointer(pointer).and_then(|v| v.as_str()) {
            if !title.trim().is_empty() {
                return title.to_string();
            }
        }
    }
    if let Some(name) = params.get("toolName").and_then(|v| v.as_str()) {
        if !name.trim().is_empty() {
            return name.to_string();
        }
    }
    "a tool call".to_string()
}

fn permission_outcome(params: &serde_json::Value, choice: PermissionChoice) -> serde_json::Value {
    let Some(options) = params.get("options").and_then(|o| o.as_array()) else {
        return serde_json::json!({ "outcome": "cancelled" });
    };
    let wanted: &[&str] = match choice {
        PermissionChoice::AllowOnce => &["allow_once", "allow_always"],
        PermissionChoice::AllowAlways => &["allow_always", "allow_once"],
        PermissionChoice::Reject => &["reject_once", "reject_always"],
    };
    let by_kind = |kind: &str| {
        options
            .iter()
            .find(|option| option.get("kind").and_then(|k| k.as_str()) == Some(kind))
            .and_then(|option| option.get("optionId").and_then(|v| v.as_str()))
            .map(|id| serde_json::json!({ "outcome": "selected", "optionId": id }))
    };
    for kind in wanted {
        if let Some(outcome) = by_kind(kind) {
            return outcome;
        }
    }
    let prefix = match choice {
        PermissionChoice::Reject => "reject",
        _ => "allow",
    };
    for option in options {
        let matches = option
            .get("kind")
            .and_then(|k| k.as_str())
            .map(|kind| kind.contains(prefix))
            .unwrap_or(false);
        if matches {
            if let Some(id) = option.get("optionId").and_then(|v| v.as_str()) {
                return serde_json::json!({ "outcome": "selected", "optionId": id });
            }
        }
    }
    serde_json::json!({ "outcome": "cancelled" })
}

fn diagnostic_text(raw: &str) -> String {
    const LIMIT: usize = 400;
    let trimmed = raw.trim();
    if trimmed.chars().count() <= LIMIT {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(LIMIT).collect();
    out.push('…');
    out
}

/// Answer `fs/read_text_file` for the engine, confined to the open workspace.
///
/// The request arrives from the engine, not the user, so it never sees the
/// permission prompt. Serving any absolute path would hand the agent a silent
/// read of `~/.ssh`, the browser profile or the whole disk; only files inside
/// `root` are allowed.
fn read_text_file(
    params: &serde_json::Value,
    root: &Path,
) -> Result<serde_json::Value, (i64, String)> {
    const MAX_BYTES: u64 = 8 * 1024 * 1024;

    let path = params
        .get("path")
        .and_then(|p| p.as_str())
        .ok_or((-32602, "fs/read_text_file: path is missing".to_string()))?;
    let requested = Path::new(path);
    let candidate = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        root.join(requested)
    };
    let outside = || {
        (
            -32000,
            format!("cannot read {path}: outside the workspace"),
        )
    };
    let Ok(root) = root.canonicalize() else {
        return Err(outside());
    };
    let Ok(canonical) = candidate.canonicalize() else {
        return Err((-32000, format!("cannot read {path}: no such file")));
    };
    if !canonical.starts_with(&root) {
        return Err(outside());
    }
    if !canonical.is_file() {
        return Err((-32000, format!("cannot read {path}: not a file")));
    }
    if canonical
        .metadata()
        .map(|meta| meta.len() > MAX_BYTES)
        .unwrap_or(true)
    {
        return Err((-32000, format!("cannot read {path}: file is too large")));
    }
    let content = std::fs::read_to_string(&canonical)
        .map_err(|err| (-32000, format!("cannot read {path}: {err}")))?;

    let line = params
        .get("line")
        .and_then(|l| l.as_u64())
        .unwrap_or(1)
        .max(1) as usize;
    let limit = params.get("limit").and_then(|l| l.as_u64()).map(|l| l as usize);
    if line == 1 && limit.is_none() {
        return Ok(serde_json::json!({ "content": content }));
    }
    let lines: Vec<&str> = content.lines().collect();
    let from = (line - 1).min(lines.len());
    let to = match limit {
        Some(limit) => (from + limit).min(lines.len()),
        None => lines.len(),
    };
    let mut slice = lines[from..to].join("\n");
    if !slice.is_empty() {
        slice.push('\n');
    }
    Ok(serde_json::json!({ "content": slice }))
}

fn write_reply(
    stdin: &Arc<Mutex<ChildStdin>>,
    id: u64,
    result: Result<serde_json::Value, (i64, String)>,
) {
    let message = match result {
        Ok(result) => serde_json::json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message }
        }),
    };
    let Ok(line) = serde_json::to_string(&message) else {
        return;
    };
    let mut stdin = stdin.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let _ = stdin.write_all(line.as_bytes());
    let _ = stdin.write_all(b"\n");
    let _ = stdin.flush();
}

fn config_params(session: &str, config_id: &str, value: &str) -> serde_json::Value {
    serde_json::json!({
        "sessionId": session,
        "configId": config_id,
        "value": value
    })
}

pub fn engine_binary() -> PathBuf {
    resolve_engine(
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .as_deref(),
        std::env::var("WIGGLE_OPENCODE_BIN").ok().as_deref(),
        std::env::var("USERPROFILE").ok().as_deref(),
    )
}

pub fn resolve_engine(
    app_dir: Option<&Path>,
    custom: Option<&str>,
    home: Option<&str>,
) -> PathBuf {
    if let Some(dir) = app_dir {
        for candidate in [
            dir.join("engine").join("opencode.exe"),
            dir.join("opencode.exe"),
        ] {
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    if let Some(custom) = custom {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    if let Some(home) = home {
        let installed = Path::new(home)
            .join(".opencode")
            .join("bin")
            .join("opencode.exe");
        if installed.is_file() {
            return installed;
        }
    }
    PathBuf::from("opencode")
}

pub struct Engine {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    events: Receiver<EngineEvent>,
    pending: Arc<Mutex<HashMap<u64, Sender<Frame>>>>,
    permissions: Arc<Mutex<HashMap<u64, serde_json::Value>>>,
    turns: Arc<Mutex<HashSet<u64>>>,
    session: Option<String>,
    next_id: u64,
}

impl Engine {
    pub fn start(workspace: &Path) -> Result<Engine, String> {
        let mut cmd = Command::new(engine_binary());
        cmd.arg("acp")
            .current_dir(workspace)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|err| format!("could not start the opencode engine: {err}"))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "engine stdin unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "engine stdout unavailable".to_string())?;

        let (tx, rx) = channel::<EngineEvent>();
        // Resolved once so the file-read handler can jail every request to the
        // session's workspace even though the engine reports absolute paths.
        let workspace_root = workspace
            .canonicalize()
            .unwrap_or_else(|_| workspace.to_path_buf());
        let pending: Arc<Mutex<HashMap<u64, Sender<Frame>>>> = Arc::new(Mutex::new(HashMap::new()));
        let permissions: Arc<Mutex<HashMap<u64, serde_json::Value>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let turns: Arc<Mutex<HashSet<u64>>> = Arc::new(Mutex::new(HashSet::new()));
        let stdin = Arc::new(Mutex::new(stdin));

        {
            let pending = pending.clone();
            let permissions = permissions.clone();
            let turns = turns.clone();
            let replies = stdin.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    let Ok(line) = line else { break };
                    match parse_frame(&line) {
                        Frame::Request { id, method, params } => match method.as_str() {
                            "fs/read_text_file" => {
                                let reply = read_text_file(&params, &workspace_root);
                                write_reply(&replies, id, reply);
                            }
                            "session/request_permission" => {
                                permissions.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id, params.clone());
                                let title = permission_title(&params);
                                let kind = params
                                    .pointer("/toolCall/kind")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("other")
                                    .to_string();
                                let cmd = extract_command_from_input(params.pointer("/toolCall/rawInput"));
                                let loc = params
                                    .pointer("/toolCall/locations/0/path")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default();
                                let detail = if !cmd.is_empty() {
                                    cmd
                                } else {
                                    loc.to_string()
                                };
                                let (_, diffs) = extract_tool_content_and_diffs(
                                    params.get("toolCall").unwrap_or(&serde_json::Value::Null),
                                );
                                let diff_preview = diffs
                                    .into_iter()
                                    .map(|d| format!("{}:\n{}", d.path, d.preview))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                let options: Vec<PermissionOption> = params
                                    .get("options")
                                    .and_then(|o| o.as_array())
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|opt| {
                                                let option_id = opt
                                                    .get("optionId")
                                                    .and_then(|v| v.as_str())?
                                                    .to_string();
                                                let kind_s = opt
                                                    .get("kind")
                                                    .and_then(|v| v.as_str())
                                                    .unwrap_or("other")
                                                    .to_string();
                                                let label = opt
                                                    .get("name")
                                                    .or_else(|| opt.get("label"))
                                                    .and_then(|v| v.as_str())
                                                    .unwrap_or(&kind_s)
                                                    .to_string();
                                                Some(PermissionOption {
                                                    option_id,
                                                    label,
                                                    kind: kind_s,
                                                })
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                let has_always = options.iter().any(|o| o.kind == "allow_always");
                                let _ = tx.send(EngineEvent::Permission {
                                    request_id: id,
                                    session: request_session(&params),
                                    title,
                                    kind,
                                    detail,
                                    diff_preview,
                                    has_always,
                                    options,
                                });
                            }
                            other => write_reply(
                                &replies,
                                id,
                                Err((-32601, format!("{other} is not supported by this client"))),
                            ),
                        },
                        Frame::Response { id, result, error } => {
                            if turns.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&id) {
                                let stop_reason = result
                                    .as_ref()
                                    .and_then(|r| r.get("stopReason"))
                                    .and_then(|s| s.as_str())
                                    .unwrap_or_default()
                                    .to_string();
                                let detail = match (&error, &result) {
                                    (Some(err), _) => err.clone(),
                                    (None, _) => stop_reason.clone(),
                                };
                                let total_tokens = result
                                    .as_ref()
                                    .and_then(|r| r.pointer("/usage/totalTokens"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);
                                let input_tokens = result
                                    .as_ref()
                                    .and_then(|r| r.pointer("/usage/inputTokens"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);
                                let output_tokens = result
                                    .as_ref()
                                    .and_then(|r| r.pointer("/usage/outputTokens"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);
                                let cached_read_tokens = result
                                    .as_ref()
                                    .and_then(|r| r.pointer("/usage/cachedReadTokens"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);
                                let reasoning_tokens = result
                                    .as_ref()
                                    .and_then(|r| r.pointer("/usage/reasoningTokens"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0);
                                let cost_label = result
                                    .as_ref()
                                    .and_then(format_cost_value)
                                    .unwrap_or_default();
                                permissions.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
                                let _ = tx.send(EngineEvent::TurnDone {
                                    ok: error.is_none(),
                                    stop_reason,
                                    detail,
                                    total_tokens,
                                    input_tokens,
                                    output_tokens,
                                    cached_read_tokens,
                                    reasoning_tokens,
                                    cost_label,
                                });
                            } else if let Some(sender) = pending.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&id) {
                                let _ = sender.send(Frame::Response { id, result, error });
                            }
                        }
                        Frame::Notification { method, params } => {
                            if method == "session/update" {
                                route_session_update(&tx, &params);
                            }
                        }
                        Frame::Unknown(raw) => {
                            let text = diagnostic_text(&raw);
                            if !text.is_empty() {
                                let _ = tx.send(EngineEvent::Diagnostic(text));
                            }
                        }
                    }
                }
                let _ = tx.send(EngineEvent::Exited);
            });
        }

        let mut engine = Engine {
            child,
            stdin,
            events: rx,
            pending,
            permissions,
            turns,
            session: None,
            next_id: 1,
        };

        let init = engine.request(
            "initialize",
            serde_json::json!({
                "protocolVersion": 1,
                "clientCapabilities": { "fs": { "readTextFile": true, "writeTextFile": false } }
            }),
            Duration::from_secs(30),
        )?;
        let agent = init
            .pointer("/agentInfo/name")
            .and_then(|v| v.as_str())
            .unwrap_or("OpenCode")
            .to_string();
        let version = init
            .pointer("/agentInfo/version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let _ = tx.send(EngineEvent::Ready { agent, version });
        Ok(engine)
    }

    pub fn new_session(&mut self, workspace: &Path) -> Result<(String, SessionConfigState), String> {
        let result = self.request(
            "session/new",
            serde_json::json!({ "cwd": workspace.to_string_lossy(), "mcpServers": [] }),
            Duration::from_secs(30),
        )?;
        let id = result
            .get("sessionId")
            .or_else(|| result.pointer("/session/id"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("engine returned no session id: {result}"))?
            .to_string();
        let config = parse_config_options(&result);
        self.session = Some(id.clone());
        Ok((id, config))
    }

    pub fn load_session(
        &mut self,
        session_id: &str,
        workspace: &Path,
    ) -> Result<SessionConfigState, String> {
        let result = self.request(
            "session/load",
            serde_json::json!({
                "sessionId": session_id,
                "cwd": workspace.to_string_lossy(),
                "mcpServers": []
            }),
            Duration::from_secs(30),
        )?;
        self.session = Some(session_id.to_string());
        Ok(parse_config_options(&result))
    }

    pub fn delete_session(&mut self, session_id: &str) -> Result<(), String> {
        self.request(
            "session/delete",
            serde_json::json!({ "sessionId": session_id }),
            Duration::from_secs(15),
        )
        .map(|_| ())
    }

    pub fn fork_session(
        &mut self,
        session_id: &str,
        workspace: &Path,
    ) -> Result<(String, SessionConfigState), String> {
        let result = self.request(
            "session/fork",
            serde_json::json!({
                "sessionId": session_id,
                "cwd": workspace.to_string_lossy(),
                "mcpServers": []
            }),
            Duration::from_secs(20),
        )?;
        let id = result
            .get("sessionId")
            .or_else(|| result.pointer("/session/id"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("engine fork returned no session id: {result}"))?
            .to_string();
        let config = parse_config_options(&result);
        self.session = Some(id.clone());
        Ok((id, config))
    }

    pub fn list_sessions(&mut self, workspace: &Path) -> Result<Vec<OpenCodeSession>, String> {
        let result = self.request(
            "session/list",
            serde_json::json!({ "cwd": workspace.to_string_lossy() }),
            Duration::from_secs(15),
        )?;
        let sessions = result
            .get("sessions")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let session_id = item.get("sessionId").and_then(|v| v.as_str())?.to_string();
                        let cwd = item
                            .get("cwd")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let title = item
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("New chat")
                            .to_string();
                        let updated_at = item
                            .get("updatedAt")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        Some(OpenCodeSession {
                            session_id,
                            cwd,
                            title,
                            updated_at,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(sessions)
    }

    pub fn set_config_option(
        &mut self,
        config_id: &str,
        value: &str,
    ) -> Result<SessionConfigState, String> {
        let session = self
            .session
            .clone()
            .ok_or_else(|| "no session; call new_session first".to_string())?;
        let res = self.request(
            "session/set_config_option",
            config_params(&session, config_id, value),
            Duration::from_secs(30),
        )?;
        Ok(parse_config_options(&res))
    }

    pub fn set_model(&mut self, model: &str) -> Result<SessionConfigState, String> {
        self.set_config_option("model", model)
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 { TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[b2 & 0x3f] as char } else { '=' });
    }
    out
}

fn image_mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

fn format_cost_value(val: &serde_json::Value) -> Option<String> {
    let cost = val.get("cost")?;
    let amount = cost.get("amount").and_then(|v| v.as_f64())?;
    let currency = cost.get("currency").and_then(|v| v.as_str()).unwrap_or("USD");
    if amount <= 0.0 {
        return None;
    }
    if currency == "USD" {
        Some(format!("${amount:.4}"))
    } else {
        Some(format!("{amount:.4} {currency}"))
    }
}

fn prompt_attachment_block(path: &Path) -> serde_json::Value {
    const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
    if let Some(mime) = image_mime_for_path(path) {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() <= MAX_IMAGE_BYTES {
                return serde_json::json!({
                    "type": "image",
                    "mimeType": mime,
                    "data": encode_base64(&bytes)
                });
            }
        }
    }
    let uri = format!(
        "file:///{}",
        path.to_string_lossy().replace('\\', "/").trim_start_matches('/')
    );
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    if let Ok(content) = std::fs::read_to_string(path) {
        if content.len() <= 65_536 {
            return serde_json::json!({
                "type": "resource",
                "resource": {
                    "uri": uri,
                    "mimeType": "text/plain",
                    "text": content,
                }
            });
        }
    }
    serde_json::json!({
        "type": "resource_link",
        "uri": uri,
        "name": name,
    })
}

impl Engine {

    pub fn prompt_with_attachments(
        &mut self,
        text: &str,
        attachments: &[PathBuf],
    ) -> Result<(), String> {
        let session = self
            .session
            .clone()
            .ok_or_else(|| "no session; call new_session first".to_string())?;
        let id = self.next_id;
        self.next_id += 1;
        self.turns.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id);

        let mut blocks = vec![serde_json::json!({ "type": "text", "text": text })];
        for path in attachments {
            blocks.push(prompt_attachment_block(path));
        }

        let sent = self.send(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "session/prompt",
            "params": {
                "sessionId": session,
                "prompt": blocks
            }
        }));
        if sent.is_err() {
            self.turns.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&id);
        }
        sent
    }

    pub fn prompt(&mut self, text: &str) -> Result<(), String> {
        self.prompt_with_attachments(text, &[])
    }

    pub fn cancel(&mut self) -> Result<(), String> {
        let Some(session) = self.session.clone() else {
            return Ok(());
        };
        let waiting: Vec<u64> = self.permissions.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).keys().copied().collect();
        for id in waiting {
            let _ = self.reply(id, Ok(serde_json::json!({ "outcome": "cancelled" })));
        }
        self.send(serde_json::json!({
            "jsonrpc": "2.0",
            "method": "session/cancel",
            "params": { "sessionId": session }
        }))
    }

    pub fn answer_permission(
        &mut self,
        request_id: u64,
        choice: PermissionChoice,
    ) -> Result<(), String> {
        let params = self
            .permissions
            .lock()
            .unwrap()
            .remove(&request_id)
            .ok_or_else(|| format!("permission request {request_id} is no longer pending"))?;
        self.reply(request_id, Ok(permission_outcome(&params, choice)))
    }

    pub fn answer_permission_option(
        &mut self,
        request_id: u64,
        option_id: &str,
    ) -> Result<(), String> {
        let _params = self
            .permissions
            .lock()
            .unwrap()
            .remove(&request_id)
            .ok_or_else(|| format!("permission request {request_id} is no longer pending"))?;
        self.reply(
            request_id,
            Ok(serde_json::json!({ "outcome": "selected", "optionId": option_id })),
        )
    }

    fn reply(
        &mut self,
        id: u64,
        result: Result<serde_json::Value, (i64, String)>,
    ) -> Result<(), String> {
        let message = match result {
            Ok(result) => serde_json::json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            }),
        };
        self.send(message)
    }

    fn send(&mut self, mut message: serde_json::Value) -> Result<(), String> {
        if message.get("id").is_none() && message.get("method").and_then(|m| m.as_str()) != Some("session/cancel") {
            message["id"] = serde_json::json!(self.next_id);
            self.next_id += 1;
        }
        let line = serde_json::to_string(&message).map_err(|e| e.to_string())?;
        let mut stdin = self.stdin.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        stdin
            .write_all(line.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"))
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("engine write failed: {e}"))
    }

    fn request(
        &mut self,
        method: &str,
        params: serde_json::Value,
        timeout: Duration,
    ) -> Result<serde_json::Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let (tx, rx) = channel();
        self.pending.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id, tx);
        self.send(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }))?;

        match rx.recv_timeout(timeout) {
            Ok(Frame::Response { result, error, .. }) => match (result, error) {
                (_, Some(error)) => Err(error),
                (Some(result), None) => Ok(result),
                (None, None) => Ok(serde_json::Value::Null),
            },
            Ok(_) => Err(format!("{method}: unexpected frame")),
            Err(_) => Err(format!("{method}: the engine did not answer")),
        }
    }

    pub fn try_event(&self) -> Option<EngineEvent> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(EngineEvent::Exited),
        }
    }

    pub fn wait_event(&self, timeout: Duration) -> Option<EngineEvent> {
        self.events.recv_timeout(timeout).ok()
    }
}

fn route_session_update(tx: &Sender<EngineEvent>, params: &serde_json::Value) {
    let update = params.get("update").unwrap_or(&serde_json::Value::Null);
    let kind = update
        .get("sessionUpdate")
        .and_then(|k| k.as_str())
        .unwrap_or_default();

    let child_title = update
        .pointer("/_meta/opencode~1child-session/title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match kind {
        "user_message_chunk" => {
            let text = update_text(update);
            if !text.is_empty() {
                let _ = tx.send(EngineEvent::Update(StreamUpdate::UserMessageChunk(text)));
            }
        }
        "agent_message_chunk" => {
            let text = update_text(update);
            if !text.is_empty() {
                let _ = tx.send(EngineEvent::Update(StreamUpdate::AgentMessageChunk(text)));
            }
        }
        "agent_thought_chunk" => {
            let text = update_text(update);
            if !text.is_empty() {
                let _ = tx.send(EngineEvent::Update(StreamUpdate::AgentThoughtChunk(text)));
            }
        }
        "tool_call" => {
            let id = update
                .get("toolCallId")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let name = update
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("tool")
                .to_string();
            let title = update
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(&name)
                .to_string();
            let tool_kind = update
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("other")
                .to_string();
            let status = update
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("pending")
                .to_string();
            let command = extract_command_from_input(update.get("rawInput"));
            let locations = extract_locations(update);
            let _ = tx.send(EngineEvent::Update(StreamUpdate::ToolCall {
                id,
                name,
                title,
                kind: tool_kind,
                status,
                command,
                locations,
                child_title,
            }));
        }
        "tool_call_update" => {
            let id = update
                .get("toolCallId")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let status = update
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("in_progress")
                .to_string();
            let title = update
                .get("title")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let tool_kind = update
                .get("kind")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let cmd = extract_command_from_input(update.get("rawInput"));
            let command = if cmd.is_empty() { None } else { Some(cmd) };
            let (output, diffs) = extract_tool_content_and_diffs(update);
            let error = update
                .pointer("/rawOutput/error")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let locations = extract_locations(update);
            let _ = tx.send(EngineEvent::Update(StreamUpdate::ToolCallUpdate {
                id,
                status,
                title,
                kind: tool_kind,
                command,
                output,
                error,
                diffs,
                locations,
                child_title,
            }));
        }
        "available_commands_update" => {
            if let Some(arr) = update.get("availableCommands").and_then(|v| v.as_array()) {
                let cmds = arr
                    .iter()
                    .filter_map(|item| {
                        let name = item.get("name").and_then(|v| v.as_str())?.to_string();
                        let description = item
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        Some(SlashCommandInfo { name, description })
                    })
                    .collect();
                let _ = tx.send(EngineEvent::CommandsUpdated(cmds));
            }
        }
        "config_option_update" => {
            let state = parse_config_options(update);
            let _ = tx.send(EngineEvent::ConfigUpdated(state));
        }
        "session_info_update" => {
            let title = update
                .get("title")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let retry = update
                .pointer("/_meta/opencode~1retry/attempt")
                .and_then(|v| v.as_i64())
                .map(|attempt| format!("Retrying (attempt {attempt})…"));
            if title.is_some() || retry.is_some() {
                let _ = tx.send(EngineEvent::SessionInfoUpdate { title, retry });
            }
        }
        "plan" => {
            if let Some(entries) = update.get("entries").and_then(|v| v.as_array()) {
                let items = entries
                    .iter()
                    .filter_map(|item| {
                        let content = item.get("content").and_then(|v| v.as_str())?.trim().to_string();
                        if content.is_empty() {
                            return None;
                        }
                        let status = item
                            .get("status")
                            .and_then(|v| v.as_str())
                            .unwrap_or("pending")
                            .to_string();
                        Some(crate::core::usage::TodoItem { content, status })
                    })
                    .collect();
                let _ = tx.send(EngineEvent::PlanUpdated(items));
            }
        }
        "usage_update" => {
            let used = update.get("used").and_then(|v| v.as_u64()).unwrap_or(0);
            let size = update.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let cached_read = update.pointer("/usage/cachedReadTokens").and_then(|v| v.as_u64()).unwrap_or(0);
            let reasoning = update.pointer("/usage/reasoningTokens").and_then(|v| v.as_u64()).unwrap_or(0);
            let cost_label = format_cost_value(update).unwrap_or_default();
            if used > 0 || size > 0 || !cost_label.is_empty() {
                let _ = tx.send(EngineEvent::UsageUpdate {
                    used,
                    size,
                    cached_read,
                    reasoning,
                    cost_label,
                });
            }
        }
        _ => {}
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_engine_wins_over_the_machine_copy() {
        let dir = std::env::temp_dir().join(format!("wiggle-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("engine")).expect("mkdir");
        let bundled = dir.join("engine").join("opencode.exe");
        std::fs::write(&bundled, b"stub").expect("write bundled");

        let home = dir.join("home");
        std::fs::create_dir_all(home.join(".opencode").join("bin")).expect("mkdir home");
        std::fs::write(home.join(".opencode").join("bin").join("opencode.exe"), b"stub")
            .expect("write home copy");
        let home = home.to_str().map(|s| s.to_string());

        assert_eq!(
            resolve_engine(Some(&dir), Some(r"C:\elsewhere\opencode.exe"), home.as_deref()),
            bundled
        );

        let app = dir.join("app");
        std::fs::create_dir_all(&app).expect("mkdir app");
        assert_eq!(
            resolve_engine(Some(&app), Some(r"C:\elsewhere\opencode.exe"), home.as_deref()),
            PathBuf::from(r"C:\elsewhere\opencode.exe")
        );

        assert_eq!(
            resolve_engine(Some(&app), None, home.as_deref()),
            Path::new(home.as_deref().unwrap())
                .join(".opencode")
                .join("bin")
                .join("opencode.exe")
        );

        assert_eq!(resolve_engine(Some(&app), None, None), PathBuf::from("opencode"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_opencode_config_options() {
        let raw = serde_json::json!({
            "sessionId": "ses_1",
            "configOptions": [
                {
                    "id": "model",
                    "currentValue": "opencode/beam-free",
                    "options": [{ "value": "opencode/beam-free", "name": "opencode/Beam Free" }]
                },
                {
                    "id": "effort",
                    "currentValue": "default",
                    "options": [{ "value": "low", "name": "Low" }]
                },
                {
                    "id": "mode",
                    "currentValue": "build",
                    "options": [
                        { "value": "build", "name": "Build", "description": "Executes tools" },
                        { "value": "plan", "name": "Plan", "description": "Read-only" }
                    ]
                }
            ]
        });
        let cfg = parse_config_options(&raw);
        assert_eq!(cfg.current_model, "opencode/beam-free");
        assert_eq!(cfg.current_effort, "default");
        assert_eq!(cfg.current_mode, "build");
        assert_eq!(cfg.modes.len(), 2);
    }

    #[test]
    fn permission_outcomes_cover_once_always_reject() {
        let params = serde_json::json!({
            "options": [
                { "optionId": "once", "kind": "allow_once" },
                { "optionId": "always", "kind": "allow_always" },
                { "optionId": "reject", "kind": "reject_once" }
            ]
        });
        assert_eq!(permission_outcome(&params, PermissionChoice::AllowOnce)["optionId"], "once");
        assert_eq!(permission_outcome(&params, PermissionChoice::AllowAlways)["optionId"], "always");
        assert_eq!(permission_outcome(&params, PermissionChoice::Reject)["optionId"], "reject");
    }

    #[test]
    fn formats_diff_lines_cleanly() {
        let d = format_diff_preview("src/main.rs", Some("a\nb\nc"), "a\nx\nc");
        assert_eq!(d.added, 1);
        assert_eq!(d.removed, 1);
        assert!(d.preview.contains("- b"));
        assert!(d.preview.contains("+ x"));
    }

    #[test]
    fn encodes_base64_and_image_attachments() {
        assert_eq!(encode_base64(b"Man"), "TWFu");
        assert_eq!(encode_base64(b"Ma"), "TWE=");
        let dir = std::env::temp_dir().join(format!("wiggle-img-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let img = dir.join("shot.png");
        std::fs::write(&img, b"\x89PNG\r\n\x1a\n").expect("write");
        let block = prompt_attachment_block(&img);
        assert_eq!(block["type"], "image");
        assert_eq!(block["mimeType"], "image/png");
        assert_eq!(block["data"], encode_base64(b"\x89PNG\r\n\x1a\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
