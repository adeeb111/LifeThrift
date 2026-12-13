//! Ask's own origin (`ask://`, http://ask.localhost on Windows). Ask is MindBot, a separate project built into
//! public/ask: on its own origin it can't touch the app's page, its IPC or its storage. It gets only what the Ask
//! page answers by message (money questions, what it learned, the theme). Its CSP allows no connections at all.

use std::borrow::Cow;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Runtime, UriSchemeContext};

/// Only the app's own page may show Ask (dev server, Windows, macOS/Linux).
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self' data:; \
connect-src 'none'; base-uri 'none'; form-action 'none'; \
frame-ancestors http://localhost:5173 http://tauri.localhost https://tauri.localhost tauri://localhost";

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        _ => "text/plain; charset=utf-8",
    }
}

/// A path inside public/ask: plain names only, no way out of the folder.
fn clean(path: &str) -> Option<String> {
    let p = path.trim_start_matches('/');
    let p = if p.is_empty() { "index.html" } else { p };
    let ok = p.len() < 200
        && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
        && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
    ok.then(|| p.to_string())
}

fn read<R: Runtime>(ctx: &UriSchemeContext<'_, R>, path: &str) -> Option<Vec<u8>> {
    // Release: the files built into the app. Dev: the folder on disk (the dev server's files aren't built in).
    if let Some(a) = ctx.app_handle().asset_resolver().get(format!("/ask/{path}")) {
        return Some(a.bytes);
    }
    if cfg!(debug_assertions) {
        return std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../public/ask").join(path)).ok();
    }
    None
}

pub fn serve<R: Runtime>(ctx: UriSchemeContext<'_, R>, req: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let found = (req.method() == "GET").then(|| clean(req.uri().path())).flatten().and_then(|p| read(&ctx, &p).map(|b| (p, b)));
    let b = Response::builder()
        .header("Content-Security-Policy", CSP)
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer")
        .header(header::CACHE_CONTROL, "no-store");
    match found {
        Some((p, bytes)) => b.header(header::CONTENT_TYPE, mime(&p)).body(Cow::Owned(bytes)),
        None => b.status(StatusCode::NOT_FOUND).header(header::CONTENT_TYPE, "text/plain").body(Cow::Borrowed(&b"not found"[..])),
    }
    .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_paths_inside_the_folder() {
        use super::clean;
        assert_eq!(clean("/").as_deref(), Some("index.html"));
        assert_eq!(clean("/mindbot/c/chunk-AB12.js").as_deref(), Some("mindbot/c/chunk-AB12.js"));
        for bad in ["/../index.html", "/a/../../x", "/a//b", "/%2e%2e/x", "/a\\b", "/C:/x", "/./x"] {
            assert_eq!(clean(bad), None, "{bad}");
        }
    }
}