use std::io::Write;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=web");
    emit_web_assets();
    embed_windows_icon();
}

fn emit_web_assets() {
    let web_dir = Path::new("web");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out_dir.join("web_assets.rs");

    let mut files = Vec::new();
    if web_dir.is_dir() {
        collect_files(web_dir, web_dir, &mut files);
    }
    files.sort();

    let mut out = std::fs::File::create(&dest).expect("create web_assets.rs");
    writeln!(out, "pub fn lookup_raw(path: &str) -> Option<(&'static [u8], &'static str)> {{").unwrap();
    writeln!(out, "    match path {{").unwrap();
    for (url_path, disk_path, mime) in &files {
        let abs = std::fs::canonicalize(disk_path).unwrap_or_else(|_| disk_path.clone());
        let escaped = abs.to_string_lossy().replace('\\', "/");
        writeln!(
            out,
            "        {:?} => Some((include_bytes!({:?}), {:?})),",
            url_path, escaped, mime
        )
        .unwrap();
    }
    writeln!(out, "        _ => None,").unwrap();
    writeln!(out, "    }}").unwrap();
    writeln!(out, "}}").unwrap();
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf, &'static str)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file() {
            if let Ok(rel) = path.strip_prefix(root) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                let url_path = format!("/{rel_str}");
                let mime = mime_for_ext(&rel_str);
                out.push((url_path, path, mime));
            }
        }
    }
}

fn mime_for_ext(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".ttf") {
        "font/ttf"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

fn embed_windows_icon() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=icon.ico");

    let rc = Path::new("app.rc");
    let ico = Path::new("icon.ico");
    if !rc.exists() || !ico.exists() {
        return;
    }

    let windres = find_windres().unwrap_or_else(|| "windres".to_string());

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let res_obj = out_dir.join("wiggle_app.res.o");
    let status = std::process::Command::new(&windres)
        .args(["-i", "app.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status();

    if matches!(status, Ok(exit) if exit.success()) && res_obj.exists() {
        println!("cargo:rustc-link-arg={}", res_obj.display());
    }
}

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
