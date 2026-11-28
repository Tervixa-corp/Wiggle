fn main() {
    slint_build::compile("ui/app.slint").expect("compile ui/app.slint");
    println!("cargo:rerun-if-changed=ui");
    embed_windows_icon();
}

fn embed_windows_icon() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=icon.ico");

    let rc = std::path::Path::new("app.rc");
    let ico = std::path::Path::new("icon.ico");
    if !rc.exists() || !ico.exists() {
        return;
    }

    let windres = find_windres().unwrap_or_else(|| "windres".to_string());

    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let res_obj = out_dir.join("wiggle_app.res.o");
    let status = std::process::Command::new(&windres)
        .args(["-i", "app.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status();

    if matches!(status, Ok(exit) if exit.success()) && res_obj.exists() {
        println!("cargo:rustc-link-arg={}", res_obj.display());
    }
}

/// Locate a resource compiler without assuming one developer's install path.
///
/// Order: `WINDRES`, `windres` on `PATH`, then a w64devkit checkout inside the
/// user profile (the layout `scripts/build-installer.ps1` documents).
fn find_windres() -> Option<String> {
    let mut candidates: Vec<String> = Vec::new();
    if let Ok(value) = std::env::var("WINDRES") {
        if !value.trim().is_empty() {
            candidates.push(value);
        }
    }
    candidates.push("windres".to_string());
    candidates.push("x86_64-w64-mingw32-windres".to_string());
    for base in ["USERPROFILE", "HOME", "ProgramFiles"] {
        if let Ok(home) = std::env::var(base) {
            if !home.trim().is_empty() {
                for layout in ["w64devkit/bin/windres.exe", "w64devkit\\bin\\windres.exe"] {
                    candidates.push(format!("{home}/{layout}"));
                }
            }
        }
    }
    for candidate in candidates {
        let works = std::process::Command::new(&candidate)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if works {
            return Some(candidate);
        }
    }
    None
}
