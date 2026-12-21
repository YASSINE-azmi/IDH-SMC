//! Serves a folder on <http://127.0.0.1:8088> for trying the demo locally:
//!
//! ```text
//! cargo run -p idh-wasm --example serve -- idh-wasm/web
//! ```
//!
//! Only files inside the folder are served, and only to this computer.

use std::path::{Component, Path, PathBuf};

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// Maps a request URL to a file under `root`, refusing anything that would
/// leave it.
fn resolve(root: &Path, url: &str) -> Option<PathBuf> {
    let path = url.split(['?', '#']).next()?.trim_start_matches('/');
    let rel = Path::new(if path.is_empty() { "index.html" } else { path });
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    // Windows device names (CON, NUL, COM1…) would open a device, not a file.
    let reserved = |s: &str| {
        let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
        matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")))
    };
    if rel
        .components()
        .any(|c| reserved(&c.as_os_str().to_string_lossy()))
    {
        return None;
    }
    let full = root.join(rel);
    if full.is_dir() {
        Some(full.join("index.html"))
    } else {
        Some(full)
    }
}

fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "idh-wasm/web".into()),
    );
    let server = tiny_http::Server::http("127.0.0.1:8088").expect("port 8088 is free");
    println!("Serving {} on http://127.0.0.1:8088", root.display());
    for req in server.incoming_requests() {
        let response =
            match resolve(&root, req.url()).and_then(|p| Some((std::fs::read(&p).ok()?, p))) {
                Some((body, path)) => tiny_http::Response::from_data(body).with_header(
                    tiny_http::Header::from_bytes("Content-Type", content_type(&path))
                        .expect("valid header"),
                ),
                None => tiny_http::Response::from_string("not found").with_status_code(404),
            };
        let _ = req.respond(response);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_paths_outside_the_root() {
        let root = Path::new("web");
        assert_eq!(resolve(root, "/app.js?v=1"), Some(root.join("app.js")));
        assert_eq!(resolve(root, "/../Cargo.toml"), None);
        assert_eq!(resolve(root, "/shared/../../x"), None);
        assert_eq!(resolve(root, "//etc/passwd"), Some(root.join("etc/passwd")));
        assert_eq!(
            resolve(root, "/%2e%2e/x"),
            Some(root.join("%2e%2e/x")),
            "never URL-decoded"
        );
        assert_eq!(resolve(root, "/CON"), None);
        assert_eq!(resolve(root, "/shared/nul.js"), None);
        assert_eq!(resolve(root, "/console.js"), Some(root.join("console.js")));
        #[cfg(windows)]
        assert_eq!(resolve(root, "/C:/x"), None);
    }
}
