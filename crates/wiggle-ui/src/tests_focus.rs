//! Keyboard-focus traversal proof.
//!
//! This drives the *real* `AppWindow` on Slint's software renderer (no OS
//! window, no display), presses Tab / Shift+Tab, and asserts that focus walks
//! the interactive controls in layout order. Every control reports itself to
//! the `FocusState` global when it gains focus, and `focus-seq` counts those
//! reports, so a Tab that lands on something that does not report is caught
//! rather than silently producing a stale id.

use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, Platform, PlatformError, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, ModelRc, PhysicalSize, VecModel};

use crate::{AppWindow, DiffLineRow, TableRowItem, TranscriptItem};

/// The order a full Tab cycle must produce: window chrome, primary rail,
/// sidebar, transcript, composer, then the right panel.
const EXPECTED_ORDER: &[&str] = &[
    "icon:Toggle sidebar",
    "icon:New tab",
    "icon:Toggle right panel",
    "rail:Home",
    "rail:Open workspace",
    "rail:Files",
    "rail:Plugins",
    "rail:Rewards",
    "rail:Notifications",
    "rail:Keyboard shortcuts",
    "rail:Settings",
    "rail:Account",
    "icon:Pick workspace",
    "icon:New session",
    "sidebar-search",
    "transcript",
    "composer-input",
    "composer-attach",
    "composer-dictate",
    "composer-send",
    "button:Compact",
    "button:Run review",
];

struct TestPlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for TestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
}

fn item(kind: i32, title: &str, body: &str) -> TranscriptItem {
    TranscriptItem {
        id: format!("probe-{kind}").into(),
        kind,
        title: title.into(),
        subtitle: String::new().into(),
        body: body.into(),
        code_lang: String::new().into(),
        code_body: String::new().into(),
        diff_lines: ModelRc::new(VecModel::<DiffLineRow>::from(Vec::new())),
        table_rows: ModelRc::new(VecModel::<TableRowItem>::from(Vec::new())),
        is_heading: false,
        heading_level: 0,
        lead_code: String::new().into(),
        link_url: String::new().into(),
        expanded: false,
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

/// Presses `key` and returns the id + focus generation afterwards.
fn step(ui: &AppWindow, key: Key) -> (String, i32) {
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    (ui.get_focused_control().to_string(), ui.get_focus_seq())
}

#[test]
fn tab_traversal_walks_the_shell_in_layout_order() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    // The platform lives in a thread-local Slint context, so a test thread can
    // install its own headless platform without disturbing other tests.
    if slint::platform::set_platform(Box::new(TestPlatform { window: window.clone() })).is_err() {
        eprintln!("focus traversal: platform already installed on this thread, reusing it");
    }

    let ui = AppWindow::new().expect("AppWindow::new");
    ui.window().set_size(PhysicalSize::new(1440, 900));
    // One finished turn so the transcript pane (and its focus stop) is visible.
    ui.set_items(ModelRc::new(VecModel::from(vec![
        item(0, "user", "hello"),
        item(2, "assistant", "hi"),
    ])));
    ui.show().expect("show");

    // --- forward: two complete Tab cycles must repeat the expected order ----
    let forward: Vec<(String, i32)> = (0..EXPECTED_ORDER.len() * 2)
        .map(|_| step(&ui, Key::Tab))
        .collect();

    let mut previous = 0;
    for (index, (id, seq)) in forward.iter().enumerate() {
        let expected = EXPECTED_ORDER[index % EXPECTED_ORDER.len()];
        assert_eq!(
            id, expected,
            "Tab #{index} should focus {expected:?}, got {id:?}"
        );
        assert_eq!(
            *seq,
            previous + 1,
            "Tab #{index} must move focus to a control that reports itself (id {id:?})"
        );
        previous = *seq;
    }

    // --- backward: Shift+Tab (Backtab) is the exact reverse -----------------
    let mut backward = Vec::new();
    for _ in 0..EXPECTED_ORDER.len() {
        let (id, seq) = step(&ui, Key::Backtab);
        assert_eq!(seq, previous + 1, "Shift+Tab must land on a reporting control");
        previous = seq;
        backward.push(id);
    }
    // Starting at the last control, walking back visits the order reversed and
    // wraps around to the last one again.
    let mut expected_backward: Vec<String> = EXPECTED_ORDER[..EXPECTED_ORDER.len() - 1]
        .iter()
        .rev()
        .map(|id| id.to_string())
        .collect();
    expected_backward.push(EXPECTED_ORDER[EXPECTED_ORDER.len() - 1].to_string());
    assert_eq!(backward, expected_backward, "Shift+Tab must reverse the Tab order");

    // --- the visible focus state follows the same property ------------------
    assert_eq!(
        ui.get_focused_control(),
        EXPECTED_ORDER[EXPECTED_ORDER.len() - 1],
        "the shell must report the control that owns focus"
    );

    println!("tab order ({} distinct controls):", EXPECTED_ORDER.len());
    for (index, id) in EXPECTED_ORDER.iter().enumerate() {
        println!("  {index:02} {id}");
    }
    println!("focus reports observed: {}", ui.get_focus_seq());
}

/// The settings view is a separate surface from the shell and shows one section
/// at a time, so it gets its own traversal: in each section every Tab must land
/// on a control that reports itself, and the inputs the mission names must be
/// among the stops.
#[test]
fn tab_traversal_reaches_the_settings_controls() {
    // (section index, inputs that section must expose to the keyboard)
    const SECTIONS: &[(i32, &[&str])] = &[
        (2, &["settings-provider-id", "settings-api-key"]),
        (3, &["settings-mcp-name", "settings-mcp-url"]),
        (4, &["settings-skill-name", "settings-skill-desc", "settings-skill-body"]),
    ];
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    if slint::platform::set_platform(Box::new(TestPlatform { window: window.clone() })).is_err() {
        eprintln!("focus traversal: platform already installed on this thread, reusing it");
    }

    let ui = AppWindow::new().expect("AppWindow::new");
    ui.window().set_size(PhysicalSize::new(1440, 900));
    ui.set_settings_open(true);
    ui.show().expect("show");

    for (section, required) in SECTIONS {
        ui.set_settings_section(*section);

        let mut seen: Vec<String> = Vec::new();
        let mut previous = ui.get_focus_seq();
        for _ in 0..60 {
            let (id, seq) = step(&ui, Key::Tab);
            assert!(
                seq > previous,
                "section {section}: Tab landed on {id:?} without the control reporting itself"
            );
            previous = seq;
            if seen.last() != Some(&id) {
                seen.push(id);
            }
        }

        for name in *required {
            assert!(
                seen.iter().any(|id| id == name),
                "section {section}: Tab never reached {name:?}; stops seen: {seen:?}"
            );
        }

        println!("settings section {section}: {} Tab stops observed:", seen.len());
        for (index, id) in seen.iter().enumerate() {
            println!("  {index:02} {id}");
        }
    }

    println!("focus reports observed: {}", ui.get_focus_seq());
}
