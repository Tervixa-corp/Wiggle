//! Workspace filesystem, git status/diff, native pickers, and local shell execution.

use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

/// Resolve `rel_path` against `root`, refusing anything that could escape it.
///
/// Every path handed to this module comes from the UI or from the engine, so a
/// plain `root.join(rel)` is not enough: an absolute component, a `..` segment
/// or a drive prefix would silently replace the workspace root.
pub fn safe_join(root: &Path, rel_path: &str) -> Option<PathBuf> {
    let trimmed = rel_path.trim();
    if trimmed.contains('\0') {
        return None;
    }
    let rel = Path::new(trimmed);
    if rel.is_absolute() {
        return None;
    }
    let mut full = root.to_path_buf();
    for component in rel.components() {
        match component {
            Component::Normal(part) => full.push(part),
            Component::CurDir => {}
            // `..`, a second root, or a Windows prefix is always a refusal.
            _ => return None,
        }
    }
    if !full.starts_with(root) {
        return None;
    }
    Some(full)
}

#[derive(Debug, Clone)]
pub struct DirEntryItem {
    pub name: String,
    pub rel_path: String,
    pub is_dir: bool,
    pub size_label: String,
}

#[derive(Debug, Clone)]
pub struct ChangedFileItem {
    pub path: String,
    pub status: String,
    pub diff: String,
}

/// Detect the current git branch for `root`, or return `""` when not inside a git repo.
pub fn git_branch(root: &Path) -> String {
    let mut cmd = Command::new("git");
    cmd.args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(output) = cmd.output() else {
        return String::new();
    };
    if !output.status.success() {
        return String::new();
    }
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// List entries in `root / rel_dir`, directories first, hiding heavy build dirs.
pub fn list_dir(root: &Path, rel_dir: &str) -> Vec<DirEntryItem> {
    let target = if rel_dir.trim().is_empty() {
        root.to_path_buf()
    } else {
        match safe_join(root, rel_dir) {
            Some(path) => path,
            None => return Vec::new(),
        }
    };
    let Ok(read) = std::fs::read_dir(&target) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(
            name.as_str(),
            ".git" | "node_modules" | "target" | ".next" | ".scratch"
        ) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let rel_path = if rel_dir.is_empty() {
            name.clone()
        } else {
            format!("{rel_dir}/{name}")
        };
        if meta.is_dir() {
            dirs.push(DirEntryItem {
                name,
                rel_path,
                is_dir: true,
                size_label: "dir".to_string(),
            });
        } else {
            let bytes = meta.len();
            let size_label = if bytes >= 1024 * 1024 {
                format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
            } else if bytes >= 1024 {
                format!("{:.1} KB", bytes as f64 / 1024.0)
            } else {
                format!("{bytes} B")
            };
            files.push(DirEntryItem {
                name,
                rel_path,
                is_dir: false,
                size_label,
            });
        }
    }
    dirs.sort_by_key(|d| d.name.to_lowercase());
    files.sort_by_key(|f| f.name.to_lowercase());
    dirs.into_iter().chain(files).take(120).collect()
}

/// Walk up to 250 workspace files matching `needle` (for `@` mention autocomplete).
pub fn search_files(root: &Path, needle: &str, limit: usize) -> Vec<String> {
    let q = needle.trim().to_lowercase();
    let mut out = Vec::new();
    collect_files(root, root, &q, limit, 0, &mut out);
    out
}

fn collect_files(
    root: &Path,
    dir: &Path,
    needle: &str,
    limit: usize,
    depth: usize,
    out: &mut Vec<String>,
) {
    if depth > 4 || out.len() >= limit {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for entry in entries {
        if out.len() >= limit {
            return;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || matches!(
                name.as_str(),
                "node_modules" | "target" | "dist" | "build" | ".scratch"
            )
        {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, needle, limit, depth + 1, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if needle.is_empty() || rel_str.to_lowercase().contains(needle) {
                out.push(rel_str);
            }
        }
    }
}

/// Read a safe, truncated preview of `rel_path` inside `root`.
///
/// Only the first 512 KiB are read: a preview never needs more, and a
/// multi-gigabyte log should not be pulled into memory on a click.
pub fn read_file_preview(root: &Path, rel_path: &str) -> String {
    const PREVIEW_BYTES: u64 = 512 * 1024;
    let Some(candidate) = safe_join(root, rel_path) else {
        return "Invalid file path".to_string();
    };
    let Ok(file) = std::fs::File::open(&candidate) else {
        return format!("Unable to read {rel_path}");
    };
    let total_bytes = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut bytes = Vec::new();
    if file.take(PREVIEW_BYTES).read_to_end(&mut bytes).is_err() {
        return format!("Unable to read {rel_path}");
    }
    if bytes.iter().take(512).any(|&b| b == 0) {
        return format!("[binary file · {total_bytes} bytes]");
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut out = String::new();
    for (idx, line) in text.lines().take(220).enumerate() {
        out.push_str(&format!("{:>4}  {}\n", idx + 1, line));
    }
    if text.lines().count() > 220 {
        out.push_str("\n… (preview truncated at 220 lines)");
    }
    out
}

/// Collect git status + unified diff previews for modified/untracked files.
pub fn git_changes(root: &Path) -> Vec<ChangedFileItem> {
    let mut cmd = Command::new("git");
    cmd.args(["status", "--porcelain"]).current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(status_out) = cmd.output() else {
        return Vec::new();
    };
    if !status_out.status.success() {
        return Vec::new();
    }
    let raw = String::from_utf8_lossy(&status_out.stdout);
    let mut items = Vec::new();
    for line in raw.lines().take(100) {
        if line.len() < 4 {
            continue;
        }
        let code = line[..2].trim().to_string();
        let path = line[3..].trim().trim_matches('"').to_string();
        if path.starts_with(".scratch") || path.starts_with("target") {
            continue;
        }
        let diff = if code == "??" {
            let content = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
            content
                .lines()
                .take(300)
                .map(|l| format!("+{l}"))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            let run_diff = |args: &[&str]| -> String {
                let mut dcmd = Command::new("git");
                dcmd.args(args).current_dir(root);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    dcmd.creation_flags(0x0800_0000);
                }
                dcmd.output()
                    .ok()
                    .map(|o| {
                        String::from_utf8_lossy(&o.stdout)
                            .lines()
                            .take(300)
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default()
            };
            let staged = run_diff(&["diff", "--cached", "--", &path]);
            let unstaged = run_diff(&["diff", "--", &path]);
            match (staged.is_empty(), unstaged.is_empty()) {
                (false, false) => format!("# staged\n{staged}\n\n# working tree\n{unstaged}"),
                (false, true) => staged,
                (true, false) => unstaged,
                (true, true) => run_diff(&["diff", "HEAD", "--", &path]),
            }
        };
        items.push(ChangedFileItem {
            path,
            status: if code.is_empty() { "M".to_string() } else { code },
            diff,
        });
    }
    items
}

const CWD_MARKER: &str = "__WIGGLE_CWD__=";

/// Strip ANSI CSI / OSC escape sequences so terminal output reads crisply in Slint.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    for ch in chars.by_ref() {
                        if ch == '\x07' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn extract_cwd_marker(line: &str) -> Option<PathBuf> {
    let rest = line.trim().strip_prefix(CWD_MARKER)?.trim();
    if rest.is_empty() {
        None
    } else {
        Some(PathBuf::from(rest))
    }
}

/// Kill an active background shell child process by PID (Stop button / Ctrl+C equivalent).
pub fn kill_shell_pid(pid_slot: &Arc<Mutex<Option<u32>>>) {
    let pid = pid_slot.lock().ok().and_then(|mut g| g.take());
    if let Some(pid) = pid {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .creation_flags(0x0800_0000)
                .status();
        }
        #[cfg(not(windows))]
        {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
    }
}

/// Execute a command inside `cwd`, preserving updated `cd`/`Set-Location` directory
/// via marker output and streaming cleaned chunks back to the UI incrementally.
pub fn run_shell_streaming<F>(
    cwd: &Path,
    command: &str,
    pid_slot: Arc<Mutex<Option<u32>>>,
    mut on_chunk: F,
) -> (bool, String, Option<PathBuf>)
where
    F: FnMut(&str),
{
    #[cfg(windows)]
    let wrapped = format!(
        "{command}; $__w_code = $LASTEXITCODE; Write-Output \"{CWD_MARKER}$((Get-Location).Path)\"; if ($__w_code -ne $null -and $__w_code -ne 0) {{ exit $__w_code }}"
    );
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-Command", &wrapped])
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(0x0800_0000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let wrapped = format!("{command}; __w_rc=$?; echo \"{CWD_MARKER}$(pwd)\"; exit $__w_rc");
        let mut c = Command::new("sh");
        c.args(["-lc", &wrapped])
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    };

    let Ok(mut child) = cmd.spawn() else {
        return (false, "Failed to spawn shell process".to_string(), None);
    };
    if let Ok(mut slot) = pid_slot.lock() {
        *slot = Some(child.id());
    }

    let stderr = child.stderr.take();
    let err_handle = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut s) = stderr {
            let _ = s.read_to_string(&mut buf);
        }
        buf
    });

    let mut out_lines = Vec::new();
    let mut next_cwd: Option<PathBuf> = None;
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line_res in reader.lines() {
            let Ok(raw_line) = line_res else {
                break;
            };
            let cleaned = strip_ansi(&raw_line);
            if let Some(dir) = extract_cwd_marker(&cleaned) {
                next_cwd = Some(dir);
                continue;
            }
            if out_lines.len() < 300 {
                on_chunk(&cleaned);
                out_lines.push(cleaned);
            }
        }
    }

    let status = child.wait();
    if let Ok(mut slot) = pid_slot.lock() {
        *slot = None;
    }
    let err_text = strip_ansi(&err_handle.join().unwrap_or_default());
    let trimmed_err = err_text.trim();
    if !trimmed_err.is_empty() && out_lines.len() < 300 {
        out_lines.push(trimmed_err.to_string());
    }
    let combined = out_lines.join("\n").trim_end().to_string();
    let clipped = if combined.chars().count() > 12_000 {
        let mut s: String = combined.chars().take(12_000).collect();
        s.push_str("\n… (truncated)");
        s
    } else {
        combined
    };
    let ok = status.map(|s| s.success()).unwrap_or(false);
    (ok, clipped, next_cwd)
}

/// Run a shell command synchronously inside `root` (called from a worker thread).
#[allow(dead_code)]
pub fn run_shell_command(root: &Path, command: &str) -> (bool, String) {
    let slot = Arc::new(Mutex::new(None));
    let (ok, out, _) = run_shell_streaming(root, command, slot, |_| {});
    (ok, out)
}

/// Detect local git branches in `root`.
pub fn git_branches(root: &Path) -> Vec<String> {
    let mut cmd = Command::new("git");
    cmd.args(["branch", "--format=%(refname:short)"]).current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(output) = cmd.output() else {
        return vec![git_branch(root)];
    };
    if !output.status.success() {
        return vec![git_branch(root)];
    }
    let list: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if list.is_empty() {
        vec![git_branch(root)]
    } else {
        list
    }
}

/// Switch git branch cleanly when no conflicts block checkout.
pub fn git_checkout(root: &Path, branch: &str) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(["checkout", branch]).current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(branch.to_string())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() { "Checkout failed".into() } else { msg })
    }
}

/// Create an isolated git worktree under `<root>/.wiggle-worktrees/<slug>` for branch-isolated chats.
pub fn git_create_worktree(root: &Path, name_hint: &str) -> Result<PathBuf, String> {
    if git_branch(root).is_empty() {
        return Err("Current workspace is not a git repository".into());
    }
    let slug: String = name_hint
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() % 100_000)
        .unwrap_or(1);
    let clean = if slug.is_empty() {
        format!("wt-{stamp}")
    } else {
        format!("{slug}-{stamp}")
    };
    let wt_dir = root.join(".wiggle-worktrees").join(&clean);
    if let Some(parent) = wt_dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let branch_name = format!("wiggle/{clean}");
    let mut cmd = Command::new("git");
    cmd.args(["worktree", "add", "-b", &branch_name])
        .arg(&wt_dir)
        .current_dir(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(wt_dir)
}

/// Create a new empty file at `rel_path` inside `root` (and parent dirs).
pub fn create_workspace_file(root: &Path, rel_path: &str) -> Result<String, String> {
    let clean = rel_path.trim();
    if clean.is_empty() {
        return Err("Invalid relative file path".into());
    }
    let Some(full) = safe_join(root, clean) else {
        return Err("Invalid relative file path".into());
    };
    if full.exists() {
        return Ok(clean.replace('\\', "/"));
    }
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&full, "").map_err(|e| e.to_string())?;
    Ok(clean.replace('\\', "/"))
}

/// Open a folder or reveal a file in Windows Explorer.
pub fn open_in_explorer(target: &Path) {
    #[cfg(windows)]
    {
        if target.is_file() {
            let _ = Command::new("explorer.exe")
                .args(["/select,", &target.to_string_lossy()])
                .spawn();
        } else {
            let _ = Command::new("explorer.exe").arg(target).spawn();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = target;
    }
}

/// Open an external Windows PowerShell window rooted in `root`.
pub fn open_external_terminal(root: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        let _ = Command::new("powershell")
            .arg("-NoExit")
            .current_dir(root)
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = root;
    }
}

/// Open an HTML preview or a localhost URL in the user's default browser.
///
/// The target list is scraped from terminal and agent output, so it is
/// untrusted input: `cmd /c start <target>` would have executed anything after
/// an `&`. Only http(s) URLs and local `.html`/`.htm` files are accepted, and
/// the request goes straight to the shell API with no command line to parse.
pub fn open_external_target(target: &str) -> Result<(), String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("Nothing to open".into());
    }
    if target.chars().any(char::is_control) {
        return Err("Refusing to open a target with control characters".into());
    }

    let path = match target.find("://") {
        Some(index) => {
            let scheme = target[..index].to_ascii_lowercase();
            if !matches!(scheme.as_str(), "http" | "https") {
                return Err(format!("Refusing to open a {scheme} link"));
            }
            if target[index + 3..].is_empty() || !target[index + 3..].contains('.') && !target[index + 3..].contains("localhost") {
                return Err("That link does not point anywhere".into());
            }
            PathBuf::from(target)
        }
        None => {
            let candidate = Path::new(target);
            if !candidate.exists() {
                return Err(format!("Cannot open {target}"));
            }
            let extension = candidate
                .extension()
                .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(extension.as_str(), "html" | "htm") {
                return Err("Only HTML files and web links can be opened here".into());
            }
            candidate.to_path_buf()
        }
    };

    shell_open(&path)
}

#[cfg(windows)]
fn shell_open(target: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();

    // SAFETY: both strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            HWND(std::ptr::null_mut()),
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR(std::ptr::null()),
            PCWSTR(std::ptr::null()),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("Windows could not open that target".into())
    }
}

#[cfg(not(windows))]
fn shell_open(_target: &Path) -> Result<(), String> {
    Err("Opening links is only implemented on Windows".into())
}

/// Capture one spoken phrase using Windows built-in `System.Speech` recognizer.
pub fn dictate_once() -> Result<String, String> {
    #[cfg(windows)]
    {
        let script = r#"
Add-Type -AssemblyName System.Speech
$rec = New-Object System.Speech.Recognition.SpeechRecognitionEngine
try {
  $rec.SetInputToDefaultAudioDevice()
  $rec.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
  $res = $rec.Recognize([TimeSpan]::FromSeconds(7))
  if ($res -and $res.Text) { Write-Output $res.Text }
} finally {
  $rec.Dispose()
}
"#;
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-Command", script]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let out = cmd.output().map_err(|e| format!("Dictation unavailable: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                "No microphone or Windows Speech input available".to_string()
            } else {
                err
            });
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            Err("No speech heard — try again closer to mic".to_string())
        } else {
            Ok(text)
        }
    }
    #[cfg(not(windows))]
    {
        Err("Dictation is only available on Windows".into())
    }
}

/// List previewable local web/HTML artifacts or localhost URLs mentioned in terminal logs.
pub fn find_preview_targets(root: &Path, terminal_texts: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for t in terminal_texts {
        for word in t.split_whitespace() {
            let clean = word.trim_matches(|c: char| matches!(c, ',' | ')' | '"' | '\'' | ';'));
            if (clean.starts_with("http://localhost:")
                || clean.starts_with("http://127.0.0.1:"))
                && !out.iter().any(|(_, u)| u == clean)
            {
                out.push(("Local Dev Server".to_string(), clean.to_string()));
            }
        }
    }
    for rel in ["index.html", "preview/wiggle-ui.html", "dist/index.html"] {
        let p = root.join(rel);
        if p.is_file() {
            out.push((rel.to_string(), p.display().to_string()));
        }
    }
    out.into_iter().take(6).collect()
}

/// Open a native Windows folder picker dialog (runs on a background thread).
pub fn pick_folder(initial: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let escaped = initial.to_string_lossy().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = 'Select project workspace folder'; \
             $d.SelectedPath = '{escaped}'; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &script])
            .output()
            .ok()?;
        let selected = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if selected.is_empty() {
            None
        } else {
            let p = PathBuf::from(selected);
            p.is_dir().then_some(p)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = initial;
        None
    }
}

/// Open a native Windows file picker dialog to attach a file (runs on a background thread).
pub fn pick_file(initial: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let escaped = initial.to_string_lossy().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.InitialDirectory = '{escaped}'; \
             $d.Title = 'Attach file to prompt'; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.FileName }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &script])
            .output()
            .ok()?;
        let selected = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if selected.is_empty() {
            None
        } else {
            let p = PathBuf::from(selected);
            p.is_file().then_some(p)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = initial;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_accepts_paths_inside_the_workspace() {
        let root = Path::new("C:/work/project");
        assert_eq!(
            safe_join(root, "src/main.rs"),
            Some(root.join("src").join("main.rs"))
        );
        assert_eq!(
            safe_join(root, "./src/./main.rs"),
            Some(root.join("src").join("main.rs"))
        );
    }

    #[test]
    fn safe_join_refuses_escapes() {
        let root = Path::new("C:/work/project");
        assert_eq!(safe_join(root, ""), Some(root.to_path_buf()));
        assert_eq!(safe_join(root, ".."), None);
        assert_eq!(safe_join(root, "../secrets.txt"), None);
        assert_eq!(safe_join(root, "src/../../secrets.txt"), None);
        assert_eq!(safe_join(root, "C:/Windows/system32"), None);
        assert_eq!(safe_join(root, "/etc/passwd"), None);
        assert_eq!(safe_join(root, "bad\0name"), None);
    }

    #[test]
    fn strips_ansi_and_extracts_cwd_marker() {
        let colored = "\x1b[32mPASS\x1b[0m all tests";
        assert_eq!(strip_ansi(colored), "PASS all tests");
        assert_eq!(
            extract_cwd_marker("__WIGGLE_CWD__=C:\\work\\sub"),
            Some(PathBuf::from("C:\\work\\sub"))
        );
    }
}
