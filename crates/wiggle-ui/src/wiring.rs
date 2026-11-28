//! Callback wiring for the workbench window.
//!
//! Every `ui.on_*` registration lives here, grouped by the part of the window it
//! serves. `main` keeps process setup, the background task pump and the event
//! loop; the handlers borrow `App` through the shared `Rc<RefCell<App>>` they are
//! given and upgrade a weak window handle, so they stay independent of each other.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn wire_navigation(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Navigation, Tabs & Code/Chat Mode ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_go_home(move || {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_settings_open(false);
        let reuse_idx = {
            let state = app.borrow();
            if state.blocks.is_empty() && !state.turns.active {
                Some(state.active)
            } else {
                let ws_str = state.settings.workspace().display().to_string();
                state.store.sessions.iter().position(|s| {
                    !s.archived
                        && s.cwd.eq_ignore_ascii_case(&ws_str)
                        && s.name.trim() == "New chat"
                        && s.messages.is_empty()
                })
            }
        };
        if let Some(idx) = reuse_idx {
            let mut state = app.borrow_mut();
            if idx != state.active {
                switch_to_session(&mut state, &ui, idx, true);
            }
            drop(state);
            ui.set_composer_focus_tick(ui.get_composer_focus_tick() + 1);
            ui.set_status("Home".into());
            refresh(&ui, &app.borrow());
        } else {
            ui.invoke_new_session();
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_nav_back(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        if state.nav_cursor > 0 {
            state.nav_cursor -= 1;
            if let Some(sid) = state.nav_history.get(state.nav_cursor).cloned() {
                if let Some(idx) = state.store.sessions.iter().position(|s| s.id == sid) {
                    switch_to_session(&mut state, &ui, idx, false);
                }
            }
        }
        drop(state);
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_nav_forward(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        if state.nav_cursor + 1 < state.nav_history.len() {
            state.nav_cursor += 1;
            if let Some(sid) = state.nav_history.get(state.nav_cursor).cloned() {
                if let Some(idx) = state.store.sessions.iter().position(|s| s.id == sid) {
                    switch_to_session(&mut state, &ui, idx, false);
                }
            }
        }
        drop(state);
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_code_chat_mode(move |mode| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.aux_open = mode == 0;
        ui.set_aux_open(state.aux_open);
        ui.set_status(if mode == 1 { "Chat focus mode" } else { "Code workbench mode" }.into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_tab(move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        switch_to_session(&mut state, &ui, id as usize, true);
        drop(state);
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_close_tab(move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        let idx = id as usize;
        if let Some(sid) = state.store.sessions.get(idx).map(|s| s.id.clone()) {
            state.open_tab_ids.retain(|t| t != &sid);
        }
        if state.open_tab_ids.is_empty() {
            drop(state);
            ui.invoke_new_session();
            return;
        }
        if idx == state.active {
            if let Some(next_sid) = state.open_tab_ids.last().cloned() {
                if let Some(next_idx) = state.store.sessions.iter().position(|s| s.id == next_sid) {
                    switch_to_session(&mut state, &ui, next_idx, true);
                }
            }
        }
        drop(state);
        refresh(&ui, &app.borrow());
    });
}

{
    let weak = ui.as_weak();
    ui.on_new_tab(move || {
        if let Some(ui) = weak.upgrade() {
            ui.invoke_new_session();
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_close_active_tab(move || {
        let Some(ui) = weak.upgrade() else { return };
        let active_idx = app.borrow().active as i32;
        ui.invoke_close_tab(active_idx);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_switch_right_tab(move |tab| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.right_tab = tab;
        state.aux_open = true;
        if tab == 3 {
            spawn_changes_refresh(state.bg_tx.clone(), state.settings.workspace());
        } else if tab == 4 {
            sync_usage_telemetry_to_ui(&ui, state.active_session_id.as_deref());
        } else if tab == 5 {
            spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
        }
        refresh(&ui, &state);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_aux_panel(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.aux_open = ui.get_aux_open();
        refresh(&ui, &state);
    });
}
}

pub fn wire_sessions(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Sessions & Multi-Project Tree ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_new_session(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.blocks.clear();
        state.compacted_block_offset = 0;
        state.collapsed_turns.clear();
        state.active_working_id = None;
        state.turn_started_at = None;
        state.turns.failed();
        state.compacting_turn = false;
        state.compacted_since_turn = -1;
        state.session_stopped_banner = false;
        state.block_feedback.clear();
        state.diff_comments.clear();
        state.expanded_tool_groups.clear();
        state.permissions.clear();
        state.last_error.clear();
        state.save_active_local_blocks();
        state.snapshots.clear();
        state.expanded_diff_files.clear();
        let ws_str = state.settings.workspace().display().to_string();
        let idx = state.store.create_in_workspace(&ws_str);
        state.active = idx;
        let sid = state.store.sessions.get(idx).map(|s| s.id.clone()).unwrap_or_default();
        state.pending_local_session_id = Some(sid.clone());
        state.ensure_tab_open(&sid);
        state.record_history(&sid);
        state.persist_sessions();
        let ws = state.settings.workspace();
        let model = engine_model(&state.settings);
        if let Some(engine) = state.engine.as_ref() {
            engine.new_session(ws, model);
        }
        drop(state);
        ui.set_status("New session ready".into());
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_new_chat_in_project(move |path| {
        let Some(ui) = weak.upgrade() else { return };
        let folder = PathBuf::from(path.to_string());
        if folder.is_dir() {
            let mut state = app.borrow_mut();
            let idx = state.store.create_in_workspace(&folder.display().to_string());
            state.active = idx;
            let sid = state.store.sessions.get(idx).map(|s| s.id.clone()).unwrap_or_default();
            state.pending_local_session_id = Some(sid.clone());
            state.ensure_tab_open(&sid);
            state.record_history(&sid);
            state.persist_sessions();
            activate_workspace_folder(&mut state, &ui, folder, true);
            drop(state);
            ui.set_status("New project session ready".into());
            refresh(&ui, &app.borrow());
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_project_expand(move |path| {
        let Some(ui) = weak.upgrade() else { return };
        let key = path.to_string();
        let mut state = app.borrow_mut();
        if !state.collapsed_projects.remove(&key) {
            state.collapsed_projects.insert(key);
        }
        refresh(&ui, &state);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_project(move |path| {
        let Some(ui) = weak.upgrade() else { return };
        let folder = PathBuf::from(path.to_string());
        if folder.is_dir() {
            let mut state = app.borrow_mut();
            let idx = state.store.create_in_workspace(&folder.display().to_string());
            state.active = idx;
            let sid = state.store.sessions.get(idx).map(|s| s.id.clone()).unwrap_or_default();
            state.pending_local_session_id = Some(sid.clone());
            state.ensure_tab_open(&sid);
            state.record_history(&sid);
            state.persist_sessions();
            activate_workspace_folder(&mut state, &ui, folder, true);
            drop(state);
            ui.set_status("Switched workspace".into());
            refresh(&ui, &app.borrow());
        }
    });
}

{
    let app = app.clone();
    ui.on_pick_project(move || {
        let (tx, ws) = {
            let s = app.borrow();
            (s.bg_tx.clone(), s.settings.workspace())
        };
        std::thread::spawn(move || {
            if let Some(folder) = core::workspace::pick_folder(&ws) {
                let _ = tx.send(BgTaskEvent::PickedFolder(folder));
            }
        });
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_session(move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        switch_to_session(&mut state, &ui, id as usize, true);
        sync_workspace_views(&ui, &state);
        drop(state);
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_query_changed(move |text| {
        app.borrow_mut().query = text.to_string();
        if let Some(ui) = weak.upgrade() {
            refresh(&ui, &app.borrow());
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_begin_rename(move |id| {
        app.borrow_mut().renaming = id;
        if let Some(ui) = weak.upgrade() {
            refresh(&ui, &app.borrow());
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_commit_rename(move |id, name| {
        let mut state = app.borrow_mut();
        state.store.rename(id as usize, &name);
        state.renaming = -1;
        state.persist_sessions();
        drop(state);
        if let Some(ui) = weak.upgrade() {
            refresh(&ui, &app.borrow());
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_delete_session(move |id| {
        let mut state = app.borrow_mut();
        let idx = id as usize;
        if let Some(sess) = state.store.sessions.get(idx).cloned() {
            state.open_tab_ids.retain(|t| t != &sess.id);
            if sess.is_opencode {
                if let Some(engine) = state.engine.as_ref() {
                    engine.delete_session(sess.id);
                }
            }
        }
        state.store.delete(idx);
        state.renaming = -1;
        if state.active >= state.store.sessions.len() {
            state.active = state.store.sessions.len().saturating_sub(1);
        }
        state.persist_sessions();
        drop(state);
        if let Some(ui) = weak.upgrade() {
            refresh(&ui, &app.borrow());
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_archive_session(move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let archived = {
            let mut state = app.borrow_mut();
            let idx = id as usize;
            let res = state.store.toggle_archive(idx);
            if res && state.active == idx {
                if let Some(next_idx) = state.store.sessions.iter().position(|s| !s.archived) {
                    state.active = next_idx;
                }
            }
            state.persist_sessions();
            res
        };
        ui.set_status(
            if archived {
                "Archived session"
            } else {
                "Restored session"
            }
            .into(),
        );
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_create_worktree(move |hint| {
        let Some(ui) = weak.upgrade() else { return };
        let ws = app.borrow().settings.workspace();
        match core::workspace::git_create_worktree(&ws, hint.as_str()) {
            Ok(wt_path) => {
                let wt_str = wt_path.display().to_string();
                let mut state = app.borrow_mut();
                let idx = state.store.create_in_workspace(&wt_str);
                state.active = idx;
                let sid = state
                    .store
                    .sessions
                    .get(idx)
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
                state.ensure_tab_open(&sid);
                state.record_history(&sid);
                state.persist_sessions();
                activate_workspace_folder(&mut state, &ui, wt_path.clone(), true);
                drop(state);
                ui.set_status(format!("Worktree created: {}", wt_path.display()).into());
                refresh(&ui, &app.borrow());
            }
            Err(err) => {
                show_notice(&ui, &err, true);
                ui.set_status("Could not create worktree".into());
            }
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_fork_session(move || {
        let Some(ui) = weak.upgrade() else { return };
        let (parent_sid, has_engine, ws, model, snapshot_blocks, summary) = {
            let state = app.borrow();
            let tail: Vec<String> = state
                .blocks
                .iter()
                .filter(|b| b.kind == 0 || b.kind == 3)
                .rev()
                .take(6)
                .map(|b| {
                    let role = if b.kind == 0 { "User" } else { "Assistant" };
                    format!("{role}: {}", b.body.chars().take(360).collect::<String>())
                })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            (
                state.active_session_id.clone(),
                state.engine.is_some(),
                state.settings.workspace(),
                engine_model(&state.settings),
                state.blocks.clone(),
                tail.join("\n\n"),
            )
        };

        if let (Some(sid), true) = (parent_sid, has_engine) {
            let mut state = app.borrow_mut();
            state.collapsed_turns.clear();
            state.active_working_id = None;
            state.turn_started_at = None;
            state.turns.failed();
            state.compacting_turn = false;
            state.compacted_since_turn = -1;
            state.session_stopped_banner = false;
            state.diff_comments.clear();
            state.expanded_tool_groups.clear();
            state.permissions.clear();
            state.last_error.clear();
            state.blocks = snapshot_blocks;
            state.work_seq += 1;
            let id = format!("fork_{}", state.work_seq);
            push_block(
                &mut state,
                TranscriptBlock {
                    id,
                    kind: 7,
                    title: String::new(),
                    subtitle: String::new(),
                    body: "Branched session via OpenCode ACP fork".to_string(),
                    expanded: false,
                    running: false,
                    failed: false,
                    diff_added: 0,
                    diff_removed: 0,
                    turn_id: 0,
                },
            );
            let ws_str = ws.display().to_string();
            let idx = state.store.create_in_workspace(&ws_str);
            state.active = idx;
            let new_id = state
                .store
                .sessions
                .get(idx)
                .map(|s| s.id.clone())
                .unwrap_or_default();
            state.ensure_tab_open(&new_id);
            state.record_history(&new_id);
            state.pending_local_session_id = Some(new_id);
            state.persist_sessions();
            if let Some(engine) = state.engine.as_ref() {
                engine.fork_session(sid, ws, model);
            }
            drop(state);
            ui.set_status("Forked conversation branch".into());
            refresh(&ui, &app.borrow());
            return;
        }

        ui.invoke_new_session();
        if !summary.is_empty() {
            let mut state = app.borrow_mut();
            state.work_seq += 1;
            let id = format!("fork_{}", state.work_seq);
            push_block(
                &mut state,
                TranscriptBlock {
                    id,
                    kind: 7,
                    title: String::new(),
                    subtitle: String::new(),
                    body: format!("Forked context seed ready ({} chars)", summary.len()),
                    expanded: false,
                    running: false,
                    failed: false,
                    diff_added: 0,
                    diff_removed: 0,
                    turn_id: 0,
                },
            );
            drop(state);
            ui.set_composer(format!("Continue from previous session context:\n{summary}\n\nNext: ").into());
            refresh(&ui, &app.borrow());
        }
    });
}
}

pub fn wire_composer(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Composer, Queue, Dictation & Blocks ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_composer_edited(move |text| {
        let Some(ui) = weak.upgrade() else { return };
        let raw = text.to_string();
        let state = app.borrow();
        if raw.starts_with('/') && !raw.contains(' ') {
            let cmds = build_slash_commands(&state, &raw);
            ui.set_slash_commands(ModelRc::new(VecModel::from(cmds)));
            ui.set_slash_menu_open(true);
            ui.set_mention_menu_open(false);
        } else if let Some(at_pos) = raw.rfind('@') {
            let token = &raw[at_pos + 1..];
            if !token.contains(' ') {
                let root = state.settings.workspace();
                let matches: Vec<crate::OptionItem> =
                    core::workspace::search_files(&root, token, 14)
                        .into_iter()
                        .map(|f| crate::OptionItem {
                            value: f.clone().into(),
                            label: f.into(),
                            description: "".into(),
                            selected: false,
                        })
                        .collect();
                ui.set_mention_files(ModelRc::new(VecModel::from(matches)));
                ui.set_mention_menu_open(true);
                ui.set_slash_menu_open(false);
                return;
            }
            ui.set_mention_menu_open(false);
            ui.set_slash_menu_open(false);
        } else {
            ui.set_slash_menu_open(false);
            ui.set_mention_menu_open(false);
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_send_composer(move |text| {
        let Some(ui) = weak.upgrade() else { return };
        start_prompt_turn(&app, &ui, &text);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_send_prompt(move |text| {
        let Some(ui) = weak.upgrade() else { return };
        start_prompt_turn(&app, &ui, &text);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_prompt_history(move |dir| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        if state.prompt_history.is_empty() {
            return;
        }
        if dir < 0 {
            if state.prompt_hist_idx > 0 {
                state.prompt_hist_idx -= 1;
            }
        } else if state.prompt_hist_idx < state.prompt_history.len() {
            state.prompt_hist_idx += 1;
        }
        let next_text = state
            .prompt_history
            .get(state.prompt_hist_idx)
            .cloned()
            .unwrap_or_default();
        drop(state);
        ui.set_composer(next_text.into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_cancel_turn(move || {
        let Some(ui) = weak.upgrade() else { return };
        {
            let mut state = app.borrow_mut();
            state.session_stopped_banner = !state.last_user_prompt.is_empty();
            state.turns.failed();
            state.permissions.clear();
            if let Some(engine) = state.engine.as_ref() {
                engine.cancel();
            }
        }
        ui.set_session_stopped_banner(app.borrow().session_stopped_banner);
        ui.set_status("Cancelling…".into());
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_resume_last_turn(move || {
        let Some(ui) = weak.upgrade() else { return };
        let prompt = {
            let mut state = app.borrow_mut();
            state.session_stopped_banner = false;
            state.last_user_prompt.clone()
        };
        ui.set_session_stopped_banner(false);
        if !prompt.is_empty() {
            start_prompt_turn(&app, &ui, &format!("Continue: {prompt}"));
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_dismiss_stopped_banner(move || {
        let Some(ui) = weak.upgrade() else { return };
        app.borrow_mut().session_stopped_banner = false;
        ui.set_session_stopped_banner(false);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_thumbs_feedback(move |block_id, vote| {
        let Some(ui) = weak.upgrade() else { return };
        let key = block_id.to_string();
        let next = {
            let mut state = app.borrow_mut();
            let prev = state.block_feedback.get(&key).copied().unwrap_or(0);
            let chosen = if prev == vote { 0 } else { vote };
            if chosen == 0 {
                state.block_feedback.remove(&key);
            } else {
                state.block_feedback.insert(key, chosen);
            }
            chosen
        };
        ui.set_status(
            match next {
                1 => "Feedback saved (helpful)",
                -1 => "Feedback saved (needs improvement)",
                _ => "Feedback cleared",
            }
            .into(),
        );
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_fork_from_turn(move |turn_id| {
        let Some(ui) = weak.upgrade() else { return };
        let (can_acp_fork, summary) = {
            let state = app.borrow();
            let excerpt: Vec<String> = state
                .blocks
                .iter()
                .filter(|b| b.turn_id <= turn_id && matches!(b.kind, 0 | 3))
                .rev()
                .take(4)
                .map(|b| {
                    let role = if b.kind == 0 { "User" } else { "Assistant" };
                    format!("{role}: {}", b.body.chars().take(360).collect::<String>())
                })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            (
                state.active_session_id.is_some() && state.engine.is_some(),
                excerpt.join("\n\n"),
            )
        };
        if can_acp_fork {
            ui.invoke_fork_session();
            ui.set_status(format!("Forked ACP branch at turn {turn_id}").into());
        } else {
            ui.invoke_new_session();
            if !summary.is_empty() {
                ui.set_composer(format!("Continue branched from earlier turn:\n{summary}\n\nNext: ").into());
                ui.set_status("Forked into new chat".into());
            }
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_remove_queued_turn(move |index| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        let idx = index as usize;
        if let Some((removed_prompt, _)) = state.turns.waiting.remove(idx) {
            if let Some(bpos) = state
                .blocks
                .iter()
                .rposition(|b| b.kind == 0 && (b.body == removed_prompt || b.body.contains(&removed_prompt)))
            {
                state.blocks.remove(bpos);
            }
        }
        refresh(&ui, &state);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_promote_queued_turn(move |index| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        let idx = index as usize;
        if let Some(item) = state.turns.waiting.remove(idx) {
            state.turns.waiting.push_front(item);
            if let Some(engine) = state.engine.as_ref() {
                engine.cancel();
            }
        }
        refresh(&ui, &state);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_dictate(move || {
        let Some(ui) = weak.upgrade() else { return };
        let tx = {
            let mut state = app.borrow_mut();
            if state.is_dictating {
                return;
            }
            state.is_dictating = true;
            ui.set_is_dictating(true);
            ui.set_status("Listening (7s)… speak into microphone".into());
            state.bg_tx.clone()
        };
        std::thread::spawn(move || {
            let res = core::workspace::dictate_once();
            let _ = tx.send(BgTaskEvent::DictationDone(res));
        });
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_block(move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let target = id.to_string();
        {
            let mut state = app.borrow_mut();
            if target.starts_with("grp_") {
                if !state.expanded_tool_groups.remove(&target) {
                    state.expanded_tool_groups.insert(target);
                }
            } else if let Some(block) = state.blocks.iter_mut().find(|b| b.id == target) {
                block.expanded = !block.expanded;
            }
        }
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_edit_user_message(move |body| {
        let Some(ui) = weak.upgrade() else { return };
        let text = body.to_string();
        ui.set_composer(text.clone().into());
        let mut state = app.borrow_mut();
        if let Some(pos) = state.blocks.iter().rposition(|b| b.kind == 0 && b.body == text) {
            let turn = state.blocks[pos].turn_id;
            if turn > 0 && state.current_turn_id == turn && !state.turns.active {
                state.blocks.retain(|b| b.turn_id < turn);
                ui.set_status("Editing last prompt — modify and resend".into());
                drop(state);
                refresh(&ui, &app.borrow());
                return;
            }
        }
        drop(state);
        ui.set_status("Loaded message into composer to edit & resend".into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_revert_turn(move |turn_id| {
        let Some(ui) = weak.upgrade() else { return };
        if turn_id <= 0 {
            return;
        }
        let (prompt_restore, restored_files, ws) = {
            let mut state = app.borrow_mut();
            if state.turns.active {
                if let Some(engine) = state.engine.as_ref() {
                    engine.cancel();
                }
                state.turns.failed();
                state.turn_started_at = None;
                state.active_working_id = None;
            }
            let ws = state.settings.workspace();
            let restored_files = state.snapshots.revert_to_turn(&ws, turn_id);
            let restored = state
                .blocks
                .iter()
                .find(|b| b.kind == 0 && b.turn_id == turn_id)
                .map(|b| b.body.clone())
                .unwrap_or_default();
            state.blocks.retain(|b| b.turn_id == 0 || b.turn_id < turn_id);
            state.work_seq += 1;
            let id = format!("rev_{}", state.work_seq);
            let rev_msg = if restored_files > 0 {
                format!("Reverted turn {turn_id} and restored {restored_files} file(s) from snapshots")
            } else {
                format!("Reverted transcript before turn {turn_id}")
            };
            push_block(
                &mut state,
                TranscriptBlock {
                    id,
                    kind: 7,
                    title: String::new(),
                    subtitle: String::new(),
                    body: rev_msg,
                    expanded: false,
                    running: false,
                    failed: false,
                    diff_added: 0,
                    diff_removed: 0,
                    turn_id: 0,
                },
            );
            state.save_active_local_blocks();
            state.persist_sessions();
            (restored, restored_files, ws)
        };
        if restored_files > 0 {
            spawn_changes_refresh(app.borrow().bg_tx.clone(), ws);
        }
        if !prompt_restore.is_empty() {
            ui.set_composer(prompt_restore.into());
        }
        ui.set_status(if restored_files > 0 {
            format!("Reverted turn {turn_id} ({restored_files} file(s) restored)")
        } else {
            format!("Reverted turn {turn_id}")
        }.into());
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_add_diff_comment(move |target, comment| {
        let Some(ui) = weak.upgrade() else { return };
        let t = target.trim().to_string();
        let c = comment.trim().to_string();
        if t.is_empty() || c.is_empty() {
            return;
        }
        {
            let mut state = app.borrow_mut();
            if let Some(existing) = state.diff_comments.iter_mut().find(|(k, _)| k == &t) {
                existing.1 = c;
            } else {
                state.diff_comments.push((t, c));
            }
        }
        ui.set_diff_comment_target("".into());
        ui.set_diff_comment_draft("".into());
        ui.set_status("Attached inline diff review comment".into());
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_remove_diff_comment(move |target| {
        let Some(ui) = weak.upgrade() else { return };
        let t = target.to_string();
        {
            let mut state = app.borrow_mut();
            state.diff_comments.retain(|(k, _)| k != &t);
        }
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_turn_group(move |turn_id| {
        let Some(ui) = weak.upgrade() else { return };
        {
            let mut state = app.borrow_mut();
            if !state.collapsed_turns.remove(&turn_id) {
                state.collapsed_turns.insert(turn_id);
            }
        }
        refresh(&ui, &app.borrow());
    });
}

{
    let weak = ui.as_weak();
    ui.on_copy_text(move |text| {
        let content = text.to_string();
        std::thread::spawn(move || {
            #[cfg(windows)]
            {
                use std::io::Write;
                use std::process::{Command, Stdio};
                if let Ok(mut child) = Command::new("clip")
                    .stdin(Stdio::piped())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(content.as_bytes());
                    }
                    let _ = child.wait();
                }
            }
        });
        if let Some(ui) = weak.upgrade() {
            ui.set_status("Copied to clipboard".into());
        }
    });
}
}

pub fn wire_mentions(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Slash, Mentions, Attachments, Skills ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_pick_slash_command(move |cmd| {
        let Some(ui) = weak.upgrade() else { return };
        let name = cmd.to_string();
        ui.set_slash_menu_open(false);
        match name.as_str() {
            "new" => ui.invoke_new_session(),
            "clear" => {
                ui.set_composer("".into());
                clear_transcript(&app, &ui);
            }
            "model" => {
                ui.set_composer("".into());
                ui.set_model_picker_open(true);
            }
            "help" => {
                ui.set_composer("".into());
                ui.set_help_modal_open(true);
            }
            "review" => {
                ui.set_composer("".into());
                ui.invoke_run_review();
            }
            "compact" => {
                ui.set_composer("".into());
                ui.invoke_compact_context();
            }
            _ => ui.set_composer(format!("/{name} ").into()),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_pick_mention_file(move |rel| {
        let Some(ui) = weak.upgrade() else { return };
        let rel_str = rel.to_string();
        let current = ui.get_composer().to_string();
        let cleaned = if let Some(at_pos) = current.rfind('@') {
            current[..at_pos].trim_end().to_string()
        } else {
            current
        };
        ui.set_composer(cleaned.into());
        ui.set_mention_menu_open(false);
        {
            let mut state = app.borrow_mut();
            let full = state.settings.workspace().join(&rel_str);
            if !state.attachments.contains(&full) {
                state.attachments.push(full);
            }
        }
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    ui.on_pick_attachment(move || {
        let (tx, ws) = {
            let s = app.borrow();
            (s.bg_tx.clone(), s.settings.workspace())
        };
        std::thread::spawn(move || {
            if let Some(file) = core::workspace::pick_file(&ws) {
                let _ = tx.send(BgTaskEvent::PickedFile(file));
            }
        });
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_remove_attachment(move |path| {
        let Some(ui) = weak.upgrade() else { return };
        let target = PathBuf::from(path.to_string());
        app.borrow_mut().attachments.retain(|p| p != &target);
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_insert_skill(move |name| {
        let Some(ui) = weak.upgrade() else { return };
        let sk_name = name.to_string();
        let snippet = {
            let state = app.borrow();
            state
                .skills
                .iter()
                .find(|s| s.name == sk_name)
                .map(|s| {
                    let body = s.prompt_body.trim();
                    if !body.is_empty() && body.chars().count() <= 400 {
                        format!("[Skill: {}]\n{body}\n\n", s.name)
                    } else {
                        format!("Use the `{}` skill ({}):\n", s.name, s.description)
                    }
                })
                .unwrap_or_else(|| format!("Use skill `{sk_name}`: "))
        };
        let current = ui.get_composer().to_string();
        ui.set_composer(format!("{current}{snippet}").into());
        ui.set_status(format!("Inserted skill {sk_name}").into());
    });
}
}

pub fn wire_model(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Model, Free Toggle, Effort, Mode, Approval Policy, Branch, Compact, Review ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_model_query_changed(move |q| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.model_query = q.to_string();
        ui.set_models(ModelRc::new(VecModel::from(filtered_models(&state))));
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_free_only(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.free_only = ui.get_free_only();
        ui.set_models(ModelRc::new(VecModel::from(filtered_models(&state))));
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_model(move |val| {
        let Some(ui) = weak.upgrade() else { return };
        let value = val.to_string();
        let mut state = app.borrow_mut();
        state.config.current_model = value.clone();
        state.settings.model = value.clone();
        state.persist_settings();
        if let Some(engine) = state.engine.as_ref() {
            engine.set_config("model", value);
        }
        sync_config_to_ui(&ui, &state);
        ui.set_status("Model updated".into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_effort(move |val| {
        let Some(ui) = weak.upgrade() else { return };
        let value = val.to_string();
        let mut state = app.borrow_mut();
        state.config.current_effort = value.clone();
        if let Some(engine) = state.engine.as_ref() {
            engine.set_config("effort", value);
        }
        sync_config_to_ui(&ui, &state);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_mode(move |val| {
        let Some(ui) = weak.upgrade() else { return };
        let value = val.to_string();
        let mut state = app.borrow_mut();
        state.config.current_mode = value.clone();
        if let Some(engine) = state.engine.as_ref() {
            engine.set_config("mode", value.clone());
        }
        sync_config_to_ui(&ui, &state);
        ui.set_status(format!("Mode · {value}").into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_set_approval_mode(move |mode| {
        let Some(ui) = weak.upgrade() else { return };
        let m = mode.to_string();
        let mut state = app.borrow_mut();
        state.settings.approval_mode = m.clone();
        state.persist_settings();
        ui.set_approval_mode(m.clone().into());
        ui.set_status(
            if m == "auto" {
                "Mission mode: auto-approving workspace tools"
            } else {
                "Approval policy: Ask per policy"
            }
            .into(),
        );
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_checkout_branch(move |branch| {
        let Some(ui) = weak.upgrade() else { return };
        let root = app.borrow().settings.workspace();
        match core::workspace::git_checkout(&root, branch.as_str()) {
            Ok(b) => {
                sync_workspace_views(&ui, &app.borrow());
                spawn_changes_refresh(app.borrow().bg_tx.clone(), root);
                ui.set_status(format!("Checked out branch {b}").into());
            }
            Err(err) => {
                show_notice(&ui, &err, true);
            }
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_set_auto_compact(move |enabled| {
        let Some(ui) = weak.upgrade() else { return };
        let threshold = {
            let mut state = app.borrow_mut();
            state.settings.auto_compact = enabled;
            state.persist_settings();
            state.settings.auto_compact_threshold
        };
        let sync_err = core::opencode_info::sync_opencode_compaction_config(enabled, threshold)
            .err();
        ui.set_auto_compact(enabled);
        let feedback = match sync_err {
            Some(err) => format!("Local setting saved, but opencode.jsonc was not updated: {err}"),
            None if enabled => {
                format!("Early auto-compaction enabled (triggers at {threshold}%)")
            }
            None => "Auto-compaction disabled (use /compact anytime)".to_string(),
        };
        ui.set_settings_feedback(feedback.into());
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_set_auto_compact_threshold(move |pct| {
        let Some(ui) = weak.upgrade() else { return };
        let clamped = (pct as i64).clamp(50, 95);
        let enabled = {
            let mut state = app.borrow_mut();
            state.settings.auto_compact_threshold = clamped;
            state.settings.auto_compact = true;
            state.persist_settings();
            state.settings.auto_compact
        };
        let sync_err = core::opencode_info::sync_opencode_compaction_config(enabled, clamped)
            .err();
        ui.set_auto_compact(true);
        ui.set_auto_compact_threshold(clamped as i32);
        let feedback = match sync_err {
            Some(err) => format!("Local setting saved, but opencode.jsonc was not updated: {err}"),
            None => format!(
                "Auto-compact threshold set to {clamped}% (OpenCode buffer {}%)",
                100 - clamped
            ),
        };
        ui.set_settings_feedback(feedback.into());
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_session_pause(move || {
        let Some(ui) = weak.upgrade() else { return };
        let paused = {
            let mut state = app.borrow_mut();
            state.session_paused = !state.session_paused;
            state.session_paused
        };
        ui.set_session_paused(paused);
        ui.set_session_timer_label(if paused { "Paused" } else { "Active" }.into());
        ui.set_status(if paused { "Session timer paused" } else { "Session timer resumed" }.into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_compact_context(move || {
        let Some(ui) = weak.upgrade() else { return };
        start_compaction_turn(&app, &ui, false);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_run_review(move || {
        let Some(ui) = weak.upgrade() else { return };
        start_prompt_turn(
            &app,
            &ui,
            "Review the current uncommitted git diff and recent changes in this workspace. Identify any bugs, security issues, edge cases, or missing tests concisely.",
        );
    });
}
}

pub fn wire_files(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Files, Terminal, Changes, External Windows ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_open_dir_entry(move |rel, is_dir| {
        let Some(ui) = weak.upgrade() else { return };
        let rel_str = rel.to_string();
        let mut state = app.borrow_mut();
        if is_dir {
            state.current_rel_dir = rel_str;
            state.file_filter.clear();
            ui.set_file_filter("".into());
            sync_workspace_views(&ui, &state);
        } else {
            let root = state.settings.workspace();
            let preview = core::workspace::read_file_preview(&root, &rel_str);
            state.selected_file_path = rel_str.clone();
            state.selected_file_preview = preview.clone();
            ui.set_selected_file_path(rel_str.into());
            ui.set_selected_file_preview(preview.into());
            sync_workspace_views(&ui, &state);
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_navigate_dir_up(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        if let Some(pos) = state.current_rel_dir.rfind('/') {
            state.current_rel_dir.truncate(pos);
        } else {
            state.current_rel_dir.clear();
        }
        sync_workspace_views(&ui, &state);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_file_filter_changed(move |filter| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.file_filter = filter.to_string();
        let query = state.file_filter.trim().to_string();
        if query.is_empty() {
            // Cancel any in-flight walk and go back to the directory listing.
            FILE_SEARCH_GEN.fetch_add(1, Ordering::SeqCst);
            sync_workspace_views(&ui, &state);
        } else {
            spawn_file_search(state.bg_tx.clone(), state.settings.workspace(), query);
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_create_file(move |name| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        let root = state.settings.workspace();
        let target = if state.current_rel_dir.is_empty() {
            name.to_string()
        } else {
            format!("{}/{}", state.current_rel_dir, name)
        };
        match core::workspace::create_workspace_file(&root, &target) {
            Ok(created_rel) => {
                state.selected_file_path = created_rel.clone();
                state.selected_file_preview = String::new();
                ui.set_selected_file_path(created_rel.into());
                ui.set_selected_file_preview("".into());
                sync_workspace_views(&ui, &state);
                ui.set_status("Created workspace file".into());
            }
            Err(e) => show_notice(&ui, &e, true),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_attach_preview_file(move || {
        let Some(ui) = weak.upgrade() else { return };
        {
            let mut state = app.borrow_mut();
            if !state.selected_file_path.is_empty() {
                let p = state.settings.workspace().join(&state.selected_file_path);
                if !state.attachments.contains(&p) {
                    state.attachments.push(p);
                }
            }
        }
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_close_file_preview(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.selected_file_path.clear();
        state.selected_file_preview.clear();
        ui.set_selected_file_path("".into());
        ui.set_selected_file_preview("".into());
    });
}

{
    let app = app.clone();
    ui.on_open_in_explorer(move |target| {
        let state = app.borrow();
        let root = state.settings.workspace();
        let p = if target.trim().is_empty() {
            root
        } else {
            let candidate = PathBuf::from(target.as_str());
            if candidate.is_absolute() {
                candidate
            } else {
                root.join(target.as_str())
            }
        };
        core::workspace::open_in_explorer(&p);
    });
}

{
    let weak = ui.as_weak();
    ui.on_open_external(move |url| {
        let Some(ui) = weak.upgrade() else { return };
        match core::workspace::open_external_target(url.as_str()) {
            Ok(()) => {}
            Err(err) => show_notice(&ui, &err, true),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_run_shell(move |cmd| {
        let Some(ui) = weak.upgrade() else { return };
        let command = cmd.trim().to_string();
        if command.is_empty() {
            return;
        }
        let (id, tx, root, pid_slot) = {
            let mut state = app.borrow_mut();
            if state.shell_history.last() != Some(&command) {
                state.shell_history.push(command.clone());
                if state.shell_history.len() > 80 {
                    let extra = state.shell_history.len() - 80;
                    state.shell_history.drain(0..extra);
                }
            }
            state.shell_hist_idx = state.shell_history.len();
            state.work_seq += 1;
            let id = format!("sh_{}", state.work_seq);
            state.terminal_entries.push(TerminalEntry {
                id: id.clone(),
                command: command.clone(),
                output: String::new(),
                status: "running".to_string(),
                running: true,
                failed: false,
            });
            (
                id,
                state.bg_tx.clone(),
                state.shell_cwd.clone(),
                state.shell_pid.clone(),
            )
        };
        ui.set_shell_input("".into());
        ui.set_shell_running(true);
        refresh(&ui, &app.borrow());
        let stream_id = id.clone();
        let stream_tx = tx.clone();
        std::thread::spawn(move || {
            let (ok, output, next_cwd) = core::workspace::run_shell_streaming(
                &root,
                &command,
                pid_slot,
                move |line| {
                    let _ = stream_tx.send(BgTaskEvent::ShellChunk {
                        id: stream_id.clone(),
                        line: line.to_string(),
                    });
                },
            );
            let _ = tx.send(BgTaskEvent::ShellDone {
                id,
                ok,
                output,
                next_cwd,
            });
        });
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_stop_shell(move || {
        let Some(ui) = weak.upgrade() else { return };
        let pid_slot = app.borrow().shell_pid.clone();
        core::workspace::kill_shell_pid(&pid_slot);
        ui.set_shell_running(false);
        ui.set_status("Stopped shell command".into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_shell_history(move |dir| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        if state.shell_history.is_empty() {
            return;
        }
        if dir < 0 {
            if state.shell_hist_idx > 0 {
                state.shell_hist_idx -= 1;
            }
        } else if state.shell_hist_idx < state.shell_history.len() {
            state.shell_hist_idx += 1;
        }
        let next_cmd = state
            .shell_history
            .get(state.shell_hist_idx)
            .cloned()
            .unwrap_or_default();
        drop(state);
        ui.set_shell_input(next_cmd.into());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_clear_terminal(move || {
        let Some(ui) = weak.upgrade() else { return };
        app.borrow_mut().terminal_entries.clear();
        refresh(&ui, &app.borrow());
    });
}

{
    let app = app.clone();
    ui.on_open_external_terminal(move || {
        let root = app.borrow().settings.workspace();
        core::workspace::open_external_terminal(&root);
    });
}

{
    let app = app.clone();
    ui.on_refresh_changes(move || {
        let state = app.borrow();
        spawn_changes_refresh(state.bg_tx.clone(), state.settings.workspace());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_changed_file(move |path| {
        let Some(ui) = weak.upgrade() else { return };
        let key = path.to_string();
        let (items_snapshot, expanded_now, diff) = {
            let mut state = app.borrow_mut();
            if !state.expanded_diff_files.remove(&key) {
                state.expanded_diff_files.insert(key.clone());
            }
            let diff = state
                .changed_files
                .iter()
                .find(|c| c.path == key)
                .map(|c| c.diff.clone())
                .unwrap_or_default();
            let expanded_now = state.expanded_diff_files.contains(&key);
            state.selected_diff_path = key.clone();
            state.selected_diff_text = diff.clone();
            (state.changed_files.clone(), expanded_now, diff)
        };
        apply_changes_to_ui(&ui, &mut app.borrow_mut(), items_snapshot);
        if expanded_now {
            ui.set_selected_diff_path(path);
            ui.set_selected_diff_lines(ModelRc::new(VecModel::from(split_diff_rows(&diff))));
            ui.set_selected_diff_text(diff.into());
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_changed_file(move |path| {
        let Some(ui) = weak.upgrade() else { return };
        let target = path.to_string();
        let mut state = app.borrow_mut();
        let diff = state
            .changed_files
            .iter()
            .find(|c| c.path == target)
            .map(|c| c.diff.clone())
            .unwrap_or_default();
        state.selected_diff_path = target.clone();
        state.selected_diff_text = diff.clone();
        ui.set_selected_diff_path(target.into());
        ui.set_selected_diff_lines(ModelRc::new(VecModel::from(split_diff_rows(&diff))));
        ui.set_selected_diff_text(diff.into());
    });
}
}

pub fn wire_settings(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Settings, Appearance, Providers, MCP, Skills, Engine Restart ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_select_palette(move |val| {
        let Some(ui) = weak.upgrade() else { return };
        let pal = val.to_string();
        let mut state = app.borrow_mut();
        if pal == "freebuff-light" {
            state.settings.theme = "light".to_string();
            state.settings.ui_palette = "freebuff".to_string();
        } else if matches!(pal.as_str(), "catppuccin-latte" | "solarized-light") {
            state.settings.theme = "light".to_string();
            state.settings.ui_palette = pal.clone();
        } else {
            state.settings.theme = "graphite".to_string();
            state.settings.ui_palette = pal;
        }
        state.persist_settings();
        core::palette::apply(&ui, &state.settings);
        sync_appearance_to_ui(&ui, &state.settings);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_light_theme(move |light| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.settings.theme = if light { "light" } else { "graphite" }.to_string();
        if light {
            if !matches!(
                state.settings.ui_palette.as_str(),
                "freebuff" | "catppuccin-latte" | "solarized-light"
            ) {
                state.settings.ui_palette = "freebuff".to_string();
            }
        } else if matches!(
            state.settings.ui_palette.as_str(),
            "catppuccin-latte" | "solarized-light" | "freebuff-light"
        ) {
            state.settings.ui_palette = "freebuff".to_string();
        }
        state.persist_settings();
        core::palette::apply(&ui, &state.settings);
        sync_appearance_to_ui(&ui, &state.settings);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_set_density_compact(move |compact| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.settings.density = if compact { "compact" } else { "comfortable" }.to_string();
        state.persist_settings();
        core::palette::apply(&ui, &state.settings);
        sync_appearance_to_ui(&ui, &state.settings);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_set_high_contrast(move |strong| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = app.borrow_mut();
        state.settings.contrast = if strong { "strong" } else { "default" }.to_string();
        state.persist_settings();
        core::palette::apply(&ui, &state.settings);
        sync_appearance_to_ui(&ui, &state.settings);
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_save_api_key(move |prov, key| {
        let Some(ui) = weak.upgrade() else { return };
        let bin = engine::acp::engine_binary();
        match core::opencode_info::save_provider_api_key(&bin, prov.as_str(), key.as_str()) {
            Ok(msg) => {
                ui.set_api_key_value("".into());
                ui.set_settings_feedback(msg.into());
                let state = app.borrow();
                spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
            }
            Err(err) => ui.set_settings_feedback(err.into()),
        }
    });
}

ui.on_launch_auth_login(|| {
    let bin = engine::acp::engine_binary();
    core::opencode_info::launch_auth_login_terminal(&bin);
});

{
    let app = app.clone();
    ui.on_refresh_providers(move || {
        let state = app.borrow();
        spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_add_mcp_server(move |name, url| {
        let Some(ui) = weak.upgrade() else { return };
        match core::opencode_info::add_remote_mcp_server(name.as_str(), url.as_str()) {
            Ok(msg) => {
                ui.set_new_mcp_name("".into());
                ui.set_new_mcp_url("".into());
                ui.set_settings_feedback(format!("{msg} — restart engine to activate tools").into());
                let state = app.borrow();
                spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
            }
            Err(err) => ui.set_settings_feedback(err.into()),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_add_mcp_server_typed(move |name, transport, target| {
        let Some(ui) = weak.upgrade() else { return };
        match core::opencode_info::add_mcp_server_entry(name.as_str(), transport.as_str(), target.as_str()) {
            Ok(msg) => {
                ui.set_new_mcp_name("".into());
                ui.set_new_mcp_url("".into());
                ui.set_settings_feedback(format!("{msg} — restart engine to activate tools").into());
                let state = app.borrow();
                spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
            }
            Err(err) => ui.set_settings_feedback(err.into()),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_toggle_mcp_server(move |name, enabled| {
        let Some(ui) = weak.upgrade() else { return };
        match core::opencode_info::toggle_mcp_server(name.as_str(), enabled) {
            Ok(msg) => {
                ui.set_settings_feedback(format!("{msg} — restart engine to apply").into());
                let state = app.borrow();
                spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
            }
            Err(err) => ui.set_settings_feedback(err.into()),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_remove_mcp_server(move |name| {
        let Some(ui) = weak.upgrade() else { return };
        match core::opencode_info::remove_mcp_server(name.as_str()) {
            Ok(msg) => {
                ui.set_settings_feedback(format!("{msg} — restart engine to apply").into());
                let state = app.borrow();
                spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
            }
            Err(err) => ui.set_settings_feedback(err.into()),
        }
    });
}

{
    let weak = ui.as_weak();
    ui.on_search_settings(move |query| {
        let Some(ui) = weak.upgrade() else { return };
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return;
        }
        let sec = if q.contains("theme") || q.contains("appear") || q.contains("dark") || q.contains("light") || q.contains("palette") || q.contains("contrast") || q.contains("font") {
            1
        } else if q.contains("key") || q.contains("api") || q.contains("provider") || q.contains("auth") || q.contains("oauth") {
            2
        } else if q.contains("mcp") || q.contains("server") || q.contains("stdio") || q.contains("tool") {
            3
        } else if q.contains("skill") {
            4
        } else if q.contains("usage") || q.contains("limit") || q.contains("quota") || q.contains("token") || q.contains("streak") {
            5
        } else if q.contains("short") || q.contains("keybind") || q.contains("engine") || q.contains("acp") || q.contains("restart") {
            6
        } else {
            0
        };
        ui.set_settings_section(sec);
    });
}

{
    let app = app.clone();
    ui.on_refresh_mcp(move || {
        let state = app.borrow();
        spawn_env_info_refresh(state.bg_tx.clone(), state.settings.workspace());
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_create_skill(move |name, desc, body| {
        let Some(ui) = weak.upgrade() else { return };
        let ws = app.borrow().settings.workspace();
        match core::opencode_info::create_workspace_skill(&ws, name.as_str(), desc.as_str(), body.as_str()) {
            Ok(path) => {
                ui.set_new_skill_name("".into());
                ui.set_new_skill_desc("".into());
                ui.set_new_skill_body("".into());
                ui.set_settings_feedback(format!("Created skill {}", path.display()).into());
                spawn_env_info_refresh(app.borrow().bg_tx.clone(), ws);
            }
            Err(err) => ui.set_settings_feedback(err.into()),
        }
    });
}

{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_restart_engine(move || {
        let Some(ui) = weak.upgrade() else { return };
        let (ws, model) = {
            let mut state = app.borrow_mut();
            state.engine = None;
            state.turns.failed();
            state.turn_started_at = None;
            state.active_working_id = None;
            state.permissions.clear();
            (state.settings.workspace(), engine_model(&state.settings))
        };
        let worker = engine::worker::EngineWorker::start(ws.clone(), model);
        app.borrow_mut().engine = Some(worker);
        ui.set_status("Restarting OpenCode ACP…".into());
        ui.set_settings_feedback("OpenCode ACP worker restarted.".into());
        spawn_env_info_refresh(app.borrow().bg_tx.clone(), ws);
        refresh(&ui, &app.borrow());
    });
}
}

pub fn wire_permissions(ui: &AppWindow, app: &Rc<RefCell<App>>) {
// --- Permissions ---
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_allow_permission(move || {
        if let Some(ui) = weak.upgrade() {
            answer_permission(&app, &ui, PermissionChoice::AllowOnce);
        }
    });
}
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_allow_always_permission(move || {
        if let Some(ui) = weak.upgrade() {
            answer_permission(&app, &ui, PermissionChoice::AllowAlways);
        }
    });
}
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_reject_permission(move || {
        if let Some(ui) = weak.upgrade() {
            answer_permission(&app, &ui, PermissionChoice::Reject);
        }
    });
}
{
    let app = app.clone();
    let weak = ui.as_weak();
    ui.on_answer_permission_option(move |option_id| {
        let Some(ui) = weak.upgrade() else { return };
        let opt = option_id.to_string();
        {
            let mut state = app.borrow_mut();
            let Some(pending) = state.permissions.pop_front() else {
                return;
            };
            let label = pending
                .options
                .iter()
                .find(|o| o.option_id == opt)
                .map(|o| o.label.clone())
                .unwrap_or_else(|| opt.clone());
            if let Some(engine) = state.engine.as_ref() {
                engine.answer_permission_option(pending.request_id, opt);
            }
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
                    body: format!("Answered ({}): {label}", pending.title),
                    expanded: false,
                    running: false,
                    failed: false,
                    diff_added: 0,
                    diff_removed: 0,
                    turn_id: tid,
                },
            );
        }
        ui.set_status("Working…".into());
        refresh(&ui, &app.borrow());
    });
}
}
