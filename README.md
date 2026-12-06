# Tervixa Wiggle (v1.0.0)

Local-first AI software engineering workbench developed by **Tervixa Corporation** (`tervixa.in`).

The app is a native desktop window: a Rust binary hosting an Edge WebView2 shell (`tao` + `wry` custom
protocol `wiggle://` / `http://wiggle.localhost`) in `crates/wiggle-ui`. There is **no local HTTP listener**
— UI events go over WebView2 IPC (`window.ipc.postMessage`), and the backend drives the OpenCode engine
over `stdio` JSON-RPC (ACP) and interactive shells over Windows ConPTY (`CreatePseudoConsole`), so
nothing is exposed on a network port and model traffic goes straight from your machine to the provider you
configure with your own key.

## Build and run

Requirements: Rust stable, Windows 10/11 (the window chrome, native file dialogs and installer are
Windows-only).

```sh
cargo run --release --manifest-path crates/wiggle-ui/Cargo.toml
```

or double-click `build-wiggle-ui.bat`, which builds the same release binary. The executable lands in
`crates/wiggle-ui/target/release/wiggle-ui.exe`.

`windres` is only needed for the embedded window icon: the build uses `WINDRES` if set, otherwise
`windres` from `PATH`, otherwise a `w64devkit` install in your user profile. Without any of them the app
still builds, just without the icon resource.

### Engine

The app drives the `opencode` CLI. It looks for it in this order: `engine/opencode.exe` next to the
executable, `opencode.exe` beside it, `%USERPROFILE%\.opencode\bin\opencode.exe`, then `opencode` on
`PATH`. `scripts/build-installer.ps1` stages the engine and builds the NSIS installer
(`releases/Tervixa-Wiggle-<version>-Setup.exe`) from the same tree.

### Tests

```sh
cd crates/wiggle-ui
cargo test
cargo clippy --all-targets
```

The suite covers engine resolution, ACP permission outcomes, stream-to-transcript mapping (tool blocks,
diffs, tables, compaction), the turn queue, session persistence and timestamp parsing, and workspace path
safety.

## What the app does

- **Sessions.** Projects and their sessions in a sidebar, multi-tab chatting, archived sessions, back and
  forward history, per-session model and reasoning-effort choice, renaming and deletion.
- **Transcript.** Streamed assistant text, tool calls grouped per turn, unified diff blocks, permission
  prompts with allow-once / allow-always / reject, per-message feedback, turn revert and copy.
- **Composer.** Enter submits (Shift+Enter adds a newline), `! <cmd>` sends directly to interactive shell,
  `/compact`, `/review`, `/undo`, `/redo`, `/` slash & `@` mention keyboard navigation, clipboard image paste
  (`Ctrl+V`), queued prompts & mid-turn steering (`_session/steering`), dictation and attachments.
- **Workspace.** File tree with `Ctrl+F` filtering, read-only file preview, git branch & worktree switching,
  stage/unstage/discard/commit workflow, Unified vs Split inline diffs with line comments, and external link
  opening restricted to `http(s)` URLs and local `.html` files.
- **Right panel.** Overview, persistent ConPTY interactive Terminal (with `Ctrl+C`, Restart, Quote, Clear),
  Files, Changes, Usage & Streak, and Skills tabs, collapsible with `Ctrl+\`.
- **Settings.** All 13 sections wired: General (workspace, approval policy, auto-compact thresholds),
  Notifications history & Bell feed, Account & Git identity, Appearance (Matte Dark / Porcelain Light +
  wallpapers), Usage limits, Billing & Zen tiers, Provider Keys/OAuth, Developer API (MCP stdio/remote),
  Project settings (branches, worktrees, `WIGGLE.md` / `AGENTS.md`), Skills, Shortcuts, Apps & Engine
  stderr diagnostics, and Archived sessions.

Config lives in `~/.wiggle/` (`settings.json`, `sessions.json`); set `WIGGLE_CONFIG_DIR` to move it. The
OpenCode compaction threshold is written into your existing
`~/.config/opencode/opencode.json(c)` and left untouched when the toggle is off.

## Keyboard

`Ctrl+T` new tab · `Ctrl+W` close tab · `Ctrl+N` new session · `Ctrl+O` open workspace · `Ctrl+F` filter
sessions · `Ctrl+K` focus composer · `Ctrl+B` sidebar · `Ctrl+J` terminal · `Ctrl+\` right panel ·
`Ctrl+,` settings · `Esc` close overlays · `Enter` submit · `Shift+Enter` newline.
`Tab` / `Shift+Tab` move keyboard focus through the rail, sidebar, transcript, composer and panel
controls, with a ring on the focused control; arrows / page keys / home / end scroll the transcript.

## Repository

```
crates/wiggle-ui/      Native desktop workbench (Rust + WebView2 / ConPTY)
crates/wiggle-core/    Shared engine types and provider catalog handling
crates/wiggle-memory/  Local memory store
crates/wiggle-browser/ Readable page extraction
crates/wiggle-cli/     Terminal client
bundled-skills/        SKILL.md files shipped with the app
packaging/             NSIS installer script and app icon
scripts/               Installer build helper
```

`crates/wiggle-ui` is deliberately its own Cargo workspace so desktop dependencies (`tao`, `wry`, `rusqlite 0.43`)
and CLI dependencies (`ratatui`, `rusqlite 0.32`) stay isolated without native SQLite symbol collisions.

## Security boundaries

No listener, no browser origin to defend. Workspace file access goes through one path jail that rejects
absolute paths, `..`, drive prefixes and NUL bytes, and preview reads stop at 512 KiB; the engine's
`fs/read_text_file` is jailed the same way. External targets open through `ShellExecuteW` and must be
`http(s)` or an existing `.html` file. Tool calls stay behind explicit permission prompts.

## Known limits (explicit)

- Windows only. The window chrome, native pickers and installer are Windows-specific.
- The app is a client: without an `opencode` engine binary it reports the missing engine and cannot run
  turns.
- File editing happens through the engine's tool calls; the file pane is a preview, not an editor.
- Verified on Windows 10/11. macOS and Linux are untested.

## Design reference

- Desktop UI layout inspired by Freebuff.

## License

MIT. Developed by Tervixa Corporation.
