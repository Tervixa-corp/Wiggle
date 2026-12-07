//! Embedded Wiggle UI assets (CSS, Google Sans Flex/DM Mono fonts, and ESM shell).

use std::borrow::Cow;
use wry::http::{header::CONTENT_TYPE, Request, Response, StatusCode};

mod generated {
    include!(concat!(env!("OUT_DIR"), "/web_assets.rs"));
}

pub fn lookup(path: &str) -> Option<(&'static [u8], &'static str)> {
    let clean = path.split(['?', '#']).next().unwrap_or("/");
    let normalized = if clean.is_empty() || clean == "/" {
        "/index.html"
    } else if clean.starts_with('/') {
        clean
    } else {
        return None;
    };
    generated::lookup_raw(normalized)
}

pub fn handle_protocol_request(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path();
    if let Some((bytes, mime)) = lookup(path) {
        return Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, mime)
            .body(Cow::Borrowed(bytes))
            .unwrap_or_else(|_| {
                Response::builder()
                    .status(StatusCode::INTERNAL_SERVER_ERROR)
                    .body(Cow::Borrowed(b"" as &[u8]))
                    .expect("fallback")
            });
    }
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Borrowed(b"Not found" as &[u8]))
        .expect("404 response")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_workbench_css_and_fonts_with_mimes() {
        let (css, mime) = lookup("/assets/workbench.css").expect("workbench.css");
        assert!(mime.starts_with("text/css"));
        assert!(css.len() > 250_000);

        let (sans, smime) =
            lookup("/fonts/google-sans-flex/google-sans-flex-latin-normal.woff2")
                .expect("Google Sans Flex");
        assert_eq!(smime, "font/woff2");
        assert!(!sans.is_empty());

        let (mono, mmime) = lookup("/fonts/dm-mono/DMMono-Regular.ttf").expect("DM Mono");
        assert_eq!(mmime, "font/ttf");
        assert!(!mono.is_empty());

        let (emoji, emime) =
            lookup("/fonts/samsung-emoji/SamsungColorEmoji.ttf").expect("Samsung Color Emoji");
        assert_eq!(emime, "font/ttf");
        assert!(!emoji.is_empty());

        let (html, hmime) = lookup("/").expect("root index.html");
        assert!(hmime.starts_with("text/html"));
        assert!(!html.is_empty());

        for (p, expected) in [
            ("/assets/splash.css", "text/css"),
            ("/assets/studio.css", "text/css"),
            ("/assets/wiggle-icon.png", "image/png"),
            ("/assets/wiggle_overrides.css", "text/css"),
            ("/assets/redesign.css", "text/css"),
            ("/brand.js", "application/javascript"),
            ("/splash.js", "application/javascript"),
            ("/motion.js", "application/javascript"),
            ("/app.js", "application/javascript"),
            ("/icons.js", "application/javascript"),
            ("/markdown.js", "application/javascript"),
            ("/explorer.js", "application/javascript"),
            ("/overlays.js", "application/javascript"),
            ("/fonts/manrope/manrope-latin-500-normal.woff2", "font/woff2"),
            ("/fonts/manrope/manrope-latin-700-normal.woff2", "font/woff2"),
            ("/fonts/jetbrains-mono/jetbrains-mono-latin-400-normal.woff2", "font/woff2"),
            ("/fonts/jetbrains-mono/jetbrains-mono-latin-500-normal.woff2", "font/woff2"),
        ] {
            let (bytes, mime) = lookup(p).unwrap_or_else(|| panic!("missing asset {p}"));
            assert!(mime.contains(expected), "{p} got {mime}");
            assert!(!bytes.is_empty(), "empty asset {p}");
        }
    }
}
