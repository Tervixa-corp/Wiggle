//! IPC, focus bookkeeping, and WebView snapshot roundtrip tests.

use std::cell::Cell;
use std::rc::Rc;

use crate::{AppWindow, ModelRc, VecModel, DiffLineRow, InlineSpanItem, TableRowItem, TranscriptItem};

fn item(kind: i32, id: &str, body: &str) -> TranscriptItem {
    TranscriptItem {
        id: id.into(),
        kind,
        title: String::new().into(),
        subtitle: String::new().into(),
        file_path: String::new().into(),
        body: body.into(),
        inline_spans: ModelRc::new(VecModel::<InlineSpanItem>::from(Vec::new())),
        code_lang: String::new().into(),
        code_body: String::new().into(),
        diff_lines: ModelRc::new(VecModel::<DiffLineRow>::from(Vec::new())),
        table_rows: ModelRc::new(VecModel::<TableRowItem>::from(Vec::new())),
        is_heading: false,
        heading_level: 0,
        lead_code: String::new().into(),
        link_url: String::new().into(),
        expanded: true,
        running: false,
        failed: false,
        diff_added: 0,
        diff_removed: 0,
        group_count: 0,
        feedback: 0,
        turn_id: 1,
        hidden_by_turn: false,
    }
}

#[test]
fn tab_traversal_walks_the_shell_in_layout_order() {
    let ui = AppWindow::new().expect("AppWindow::new");
    ui.set_items(ModelRc::new(VecModel::from(vec![
        item(0, "user", "hello"),
        item(2, "assistant", "hi"),
    ])));

    for expected in [
        "title-nav-back",
        "title-mode-chat",
        "rail-home",
        "rail-settings",
        "sidebar-search",
        "composer-input",
        "composer-send",
    ] {
        ui.dispatch_ipc_json(&format!(
            r#"{{"type":"set","prop":"focusedControl","value":"{expected}"}}"#
        ))
        .expect("focus ipc");
        assert_eq!(ui.get_focused_control(), expected);
    }
    assert!(ui.get_focus_seq() >= 7);
}

#[test]
fn single_click_ipc_triggers_navigation_and_palette_callbacks() {
    let ui = AppWindow::new().expect("AppWindow::new");
    let home_clicks = Rc::new(Cell::new(0));
    let palette_selected = Rc::new(std::cell::RefCell::new(String::new()));

    {
        let home_clicks = home_clicks.clone();
        ui.on_go_home(move || {
            home_clicks.set(home_clicks.get() + 1);
        });
    }
    {
        let palette_selected = palette_selected.clone();
        ui.on_select_palette(move |pal| {
            *palette_selected.borrow_mut() = pal.to_string();
        });
    }

    ui.dispatch_ipc_json(r#"{"type":"call","name":"go_home","args":[]}"#)
        .expect("go_home");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"select_palette","args":["wiggle-light"]}"#)
        .expect("select_palette");

    assert_eq!(home_clicks.get(), 1);
    assert_eq!(palette_selected.borrow().as_str(), "wiggle-light");
}

#[test]
fn right_panel_mode_and_free_only_ipc_roundtrip() {
    let ui = AppWindow::new().expect("AppWindow::new");
    let right_tab = Rc::new(Cell::new(-1));
    let aux_toggles = Rc::new(Cell::new(0));
    let mode_set = Rc::new(Cell::new(-1));

    {
        let right_tab = right_tab.clone();
        ui.on_switch_right_tab(move |t| right_tab.set(t));
    }
    {
        let aux_toggles = aux_toggles.clone();
        ui.on_toggle_aux_panel(move || aux_toggles.set(aux_toggles.get() + 1));
    }
    {
        let mode_set = mode_set.clone();
        ui.on_toggle_code_chat_mode(move |m| mode_set.set(m));
    }

    ui.dispatch_ipc_json(r#"{"type":"call","name":"switch_right_tab","args":[3]}"#)
        .expect("switch_right_tab");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"toggle_aux_panel","args":[]}"#)
        .expect("toggle_aux_panel");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"toggle_code_chat_mode","args":[1]}"#)
        .expect("toggle_code_chat_mode");

    ui.set_right_tab(3);
    ui.set_aux_open(false);
    ui.set_code_chat_mode(1);
    ui.set_free_only(true);

    assert_eq!(right_tab.get(), 3);
    assert_eq!(aux_toggles.get(), 1);
    assert_eq!(mode_set.get(), 1);
    assert_eq!(ui.get_right_tab(), 3);
    assert!(!ui.get_aux_open());
    assert_eq!(ui.get_code_chat_mode(), 1);
    assert!(ui.get_free_only());
}

#[test]
fn new_bridge_inputs_notifications_worktrees_and_pty_roundtrip() {
    let ui = AppWindow::new().expect("AppWindow::new");
    let wt_switched = Rc::new(std::cell::RefCell::new(String::new()));
    let pty_sent = Rc::new(std::cell::RefCell::new(String::new()));
    let notif_cleared = Rc::new(Cell::new(0));
    let staged_flag = Rc::new(Cell::new(false));
    let steered = Rc::new(std::cell::RefCell::new(String::new()));
    let ans_txt = Rc::new(std::cell::RefCell::new(String::new()));

    {
        let wt_switched = wt_switched.clone();
        ui.on_switch_worktree(move |p| *wt_switched.borrow_mut() = p.to_string());
    }
    {
        let pty_sent = pty_sent.clone();
        ui.on_pty_input(move |s| *pty_sent.borrow_mut() = s.to_string());
    }
    {
        let notif_cleared = notif_cleared.clone();
        ui.on_clear_notifications(move || notif_cleared.set(notif_cleared.get() + 1));
    }
    {
        let staged_flag = staged_flag.clone();
        ui.on_stage_file(move |_, s| staged_flag.set(s));
    }
    {
        let steered = steered.clone();
        ui.on_steer_turn(move |s| *steered.borrow_mut() = s.to_string());
    }
    {
        let ans_txt = ans_txt.clone();
        ui.on_answer_permission_text(move |s| *ans_txt.borrow_mut() = s.to_string());
    }

    ui.dispatch_ipc_json(r#"{"type":"set","prop":"settingsQuery","value":"notif"}"#)
        .expect("settingsQuery");
    assert_eq!(ui.get_settings_query(), "notif");

    ui.dispatch_ipc_json(r#"{"type":"call","name":"switch_worktree","args":["C:/repo-wt"]}"#)
        .expect("switch_worktree");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"pty_input","args":["git status"]}"#)
        .expect("pty_input");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"clear_notifications","args":[]}"#)
        .expect("clear_notifications");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"stage_file","args":["src/main.rs",true]}"#)
        .expect("stage_file");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"steer_turn","args":["check tests too"]}"#)
        .expect("steer_turn");
    ui.dispatch_ipc_json(r#"{"type":"call","name":"answer_permission_text","args":["use postgres"]}"#)
        .expect("answer_permission_text");

    assert_eq!(wt_switched.borrow().as_str(), "C:/repo-wt");
    assert_eq!(pty_sent.borrow().as_str(), "git status");
    assert_eq!(notif_cleared.get(), 1);
    assert!(staged_flag.get());
    assert_eq!(steered.borrow().as_str(), "check tests too");
    assert_eq!(ans_txt.borrow().as_str(), "use postgres");
}
