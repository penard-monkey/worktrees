//! The web listener (`docs/proposals/web-edition.md` §1.2, §1.7): HTTP/1.1
//! on `127.0.0.1`, reached only through Tailscale Serve, which terminates
//! HTTPS for `https://<host>.ts.net` and proxies here.
//!
//! Every request, first: the gate (`gate.rs`) — our name, our origin, one
//! tailnet peer that Serve named, and that peer's whois. That is a FILTER: any
//! process on this host can reach this port and say anything in
//! `X-Forwarded-For`, so nothing past the gate trusts it. What admits is the
//! passkey session, on every route but the page's own files and the
//! sign-in/enrollment steps, with no bypass for loopback or this host's node.
//!
//! Routes:
//!
//! - `GET /…` — the app's built frontend from the web root, the same files
//!   the desktop app loads; any path with no extension is `index.html`.
//! - `POST /__worktrees/web/<op>` — JSON: sign-in, enrollment, the session,
//!   step-up, sign-out (`WebAccess::api`).
//! - `GET /__worktrees/ws` — the WebSocket: a live session's cookie, then
//!   handshake v1 keyed by that session's token, then the console's request
//!   loop (`conn::serve_caller`) with the session's own gate on each request.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener as StdListener};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{self, HeaderValue, CONNECTION, HOST, ORIGIN, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tokio_tungstenite::WebSocketStream;
use worktrees_api::log::{info, warn};

use super::super::conn::{self, one_header, Budget};
use super::super::policy;
use super::WebAccess;

pub const WS_PATH: &str = "/__worktrees/ws";
pub const API_PREFIX: &str = "/__worktrees/web/";
pub const COOKIE: &str = "__Host-wt";

/// The most a POST body may be: an attestation is under a kilobyte.
const BODY_MAX: usize = 64 * 1024;
/// How long a request's headers may take to arrive.
const HEADER_DEADLINE: Duration = Duration::from_secs(10);
/// Connections at once, every kind. A few browser tabs hold a handful each.
const CONNECTIONS_MAX: usize = 64;
/// The longest static file served (the app's biggest chunk is a few MB).
const FILE_MAX: u64 = 32 << 20;

/// The page's own rules (§1.7): its scripts and styles from itself only,
/// nothing framed, no form or base elsewhere. `'unsafe-inline'` styles,
/// because React's `style=` props are inline styles.
pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
font-src 'self' data:; connect-src 'self'; media-src 'self' blob:; worker-src 'self' blob:; object-src 'none'; \
base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

pub type Body = Full<Bytes>;

/// A bound listener: its port and the accept task.
pub struct Bound {
    pub port: u16,
    task: tokio::task::JoinHandle<()>,
}

impl Bound {
    pub fn stop(&self) {
        self.task.abort();
    }
}

impl Drop for Bound {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Bind `127.0.0.1:port` (0: the OS picks) and accept until stopped.
pub fn bind(access: Arc<WebAccess>, port: u16, rt: &tokio::runtime::Handle) -> Result<Bound, String> {
    let std_listener = StdListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).map_err(|e| format!("could not bind 127.0.0.1:{port}: {e}"))?;
    let port = std_listener.local_addr().map_err(|e| e.to_string())?.port();
    std_listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let _guard = rt.enter();
    let listener = tokio::net::TcpListener::from_std(std_listener).map_err(|e| e.to_string())?;
    let open = Arc::new(AtomicUsize::new(0));
    let task = rt.spawn(async move {
        loop {
            let Ok((stream, peer)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            if !peer.ip().is_loopback() || open.load(Ordering::SeqCst) >= CONNECTIONS_MAX {
                continue;
            }
            open.fetch_add(1, Ordering::SeqCst);
            let (access, open) = (access.clone(), open.clone());
            tokio::spawn(async move {
                connection(stream, access).await;
                open.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok(Bound { port, task })
}

async fn connection(stream: tokio::net::TcpStream, access: Arc<WebAccess>) {
    let io = TokioIo::new(stream);
    let svc = hyper::service::service_fn(move |req: Request<Incoming>| {
        let access = access.clone();
        async move { Ok::<_, std::convert::Infallible>(route(req, access).await) }
    });
    let mut http = hyper::server::conn::http1::Builder::new();
    http.max_buf_size(conn::MAX_HTTP_BUF).timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(HEADER_DEADLINE);
    let _ = http.serve_connection(io, svc).with_upgrades().await;
}

/// A response with the page's headers on it.
pub fn respond(status: StatusCode, ctype: &str, body: impl Into<Bytes>) -> Response<Body> {
    let mut r = Response::new(Full::new(body.into()));
    *r.status_mut() = status;
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(ctype).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(HeaderName::from_static("cross-origin-opener-policy"), HeaderValue::from_static("same-origin"));
    h.insert(HeaderName::from_static("cross-origin-resource-policy"), HeaderValue::from_static("same-origin"));
    r
}

use hyper::header::HeaderName;

fn refused(why: &'static str) -> Response<Body> {
    let mut r = respond(StatusCode::FORBIDDEN, "text/plain; charset=utf-8", format!("worktrees: refused ({why})\n"));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub fn json(status: StatusCode, v: &serde_json::Value) -> Response<Body> {
    let mut r = respond(status, "application/json", v.to_string());
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// The session cookie's value, when the request carries exactly one.
pub fn cookie_of(h: &hyper::HeaderMap) -> Option<String> {
    let mut found = None;
    for v in h.get_all(header::COOKIE) {
        for part in v.to_str().ok()?.split(';') {
            if let Some(val) = part.trim().strip_prefix(&format!("{COOKIE}=")) {
                if found.is_some() {
                    return None;
                }
                found = Some(val.to_string());
            }
        }
    }
    found
}

async fn route(mut req: Request<Incoming>, access: Arc<WebAccess>) -> Response<Body> {
    let h = req.headers();
    let (Ok(host), Ok(origin), Ok(xff), Ok(ident)) = (
        one_header(h, HOST),
        one_header(h, ORIGIN),
        one_header(h, HeaderName::from_static("x-forwarded-for")),
        one_header(h, HeaderName::from_static("tailscale-user-login")),
    ) else {
        return refused("a header given twice");
    };
    let path = req.uri().path().to_string();
    let ws = path == WS_PATH;
    let post = req.method() == Method::POST;
    // The gate: name, origin, Serve's peer, whois. A filter, never a sign-in.
    let peer = match access.gate(host.as_deref(), origin.as_deref(), xff.as_deref(), ident.as_deref(), ws || post).await {
        Ok(p) => p,
        Err(why) => {
            info(&format!("serve: web: refused a request: {why}"));
            return refused(why);
        }
    };
    let cookie = cookie_of(req.headers());
    if ws {
        return upgrade(&mut req, access, cookie, peer.addr);
    }
    if let Some(op) = path.strip_prefix(API_PREFIX) {
        if !post {
            return refused("method");
        }
        let ctype = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
        if !ctype.split(';').next().is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json")) {
            return refused("content type");
        }
        let op = op.to_string();
        let body = match Limited::new(req.into_body(), BODY_MAX).collect().await {
            Ok(b) => b.to_bytes(),
            Err(_) => return refused("body"),
        };
        let Ok(args) = serde_json::from_slice::<serde_json::Value>(&body) else { return refused("body") };
        let a = access.clone();
        return tokio::task::spawn_blocking(move || a.api(&op, &args, cookie.as_deref(), &peer)).await.unwrap_or_else(|_| refused("internal"));
    }
    if req.method() != Method::GET && req.method() != Method::HEAD {
        return refused("method");
    }
    let root = access.web_root();
    tokio::task::spawn_blocking(move || static_file(root.as_deref(), &path)).await.unwrap_or_else(|_| refused("internal"))
}

/// A file of the web root, or `index.html` for a path with no extension.
pub fn static_file(root: Option<&Path>, path: &str) -> Response<Body> {
    let Some(root) = root else {
        return respond(StatusCode::SERVICE_UNAVAILABLE, "text/plain; charset=utf-8", "worktrees: this serve has no web frontend (start it with --web-root or WORKTREES_WEB_ROOT)\n");
    };
    let Some(rel) = safe_rel(path) else { return refused("path") };
    let rel = if rel.as_os_str().is_empty() || rel.extension().is_none() { PathBuf::from("index.html") } else { rel };
    let file = root.join(&rel);
    // No link anywhere on the way: lstat each component, as docs::walk does.
    let mut at = root.to_path_buf();
    for c in rel.components() {
        at.push(c);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => return refused("path"),
            Ok(_) => {}
            Err(_) => return respond(StatusCode::NOT_FOUND, "text/plain; charset=utf-8", "not found\n"),
        }
    }
    match std::fs::metadata(&file) {
        Ok(m) if m.is_file() && m.len() <= FILE_MAX => {}
        _ => return respond(StatusCode::NOT_FOUND, "text/plain; charset=utf-8", "not found\n"),
    }
    let Ok(bytes) = std::fs::read(&file) else { return respond(StatusCode::NOT_FOUND, "text/plain; charset=utf-8", "not found\n") };
    let mut r = respond(StatusCode::OK, content_type(&rel), bytes);
    // Vite's assets carry a content hash in their names; the page does not.
    let cache = if rel.starts_with("assets") { "public, max-age=31536000, immutable" } else { "no-cache" };
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    r
}

/// A URL path as a relative path of plain components: no `..`, no `.`
/// segment, no NUL or backslash, nothing percent-encoded (the app's built
/// files need none).
pub fn safe_rel(path: &str) -> Option<PathBuf> {
    let p = path.strip_prefix('/')?;
    if p.contains(['%', '\\', '\0']) || p.split('/').any(|s| s == "." || s == "..") || (!p.is_empty() && p.split('/').any(str::is_empty)) {
        return None;
    }
    let rel = PathBuf::from(p);
    rel.components().all(|c| matches!(c, Component::Normal(_))).then_some(rel).or_else(|| p.is_empty().then(PathBuf::new))
}

fn content_type(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The WebSocket: a live session's cookie first, then the 101; handshake v1
/// with the session's token runs on the socket (`WebAccess::socket`).
fn upgrade(req: &mut Request<Incoming>, access: Arc<WebAccess>, cookie: Option<String>, addr: IpAddr) -> Response<Body> {
    let Some(session) = cookie.as_deref().and_then(|c| access.session_for_socket(c)) else {
        return json(StatusCode::UNAUTHORIZED, &serde_json::json!({"err": "signed-out"}));
    };
    let h = req.headers();
    let (Ok(upg), Ok(conn), Ok(version), Ok(key)) =
        (one_header(h, UPGRADE), one_header(h, CONNECTION), one_header(h, SEC_WEBSOCKET_VERSION), one_header(h, SEC_WEBSOCKET_KEY))
    else {
        return refused("a header given twice");
    };
    let hs = policy::Handshake {
        method: req.method().as_str(),
        path: "/",
        query: req.uri().query(),
        upgrade: upg.as_deref(),
        connection: conn.as_deref(),
        version: version.as_deref(),
        key: key.as_deref(),
    };
    if !policy::upgrade_ok(&hs) {
        return refused("not a websocket upgrade");
    }
    let accept = derive_accept_key(key.as_deref().unwrap_or_default().trim().as_bytes());
    let on_upgrade = hyper::upgrade::on(req);
    tokio::spawn(async move {
        match on_upgrade.await {
            Ok(upgraded) => {
                let budget = Arc::new(AtomicUsize::new(conn::PREAUTH_BYTES));
                let io = Budget { inner: TokioIo::new(upgraded), left: budget.clone() };
                let config = WebSocketConfig::default()
                    .max_message_size(Some(conn::MAX_MESSAGE))
                    .max_frame_size(Some(conn::MAX_MESSAGE))
                    .read_buffer_size(conn::READ_BUFFER);
                let ws = WebSocketStream::from_raw_socket(io, Role::Server, Some(config)).await;
                access.socket(ws, session, budget, addr).await;
            }
            Err(e) => warn(&format!("serve: web: upgrade failed after 101: {e}")),
        }
    });
    let mut r = Response::new(Full::new(Bytes::new()));
    *r.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
    let h = r.headers_mut();
    h.insert(UPGRADE, HeaderValue::from_static("websocket"));
    h.insert(CONNECTION, HeaderValue::from_static("Upgrade"));
    h.insert(SEC_WEBSOCKET_ACCEPT, HeaderValue::from_str(&accept).expect("an accept key is base64"));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_plain_components_or_nothing() {
        assert_eq!(safe_rel("/"), Some(PathBuf::new()));
        assert_eq!(safe_rel("/assets/index-abc.js"), Some(PathBuf::from("assets/index-abc.js")));
        for bad in ["/../x", "/a/../b", "/./a", "/a/%2e%2e/b", "/a\\b", "x", "//etc/passwd", "/a//b"] {
            assert_eq!(safe_rel(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_page_is_served_and_nothing_outside_it() {
        let d = std::env::temp_dir().join(format!("wt-web-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("root/assets")).unwrap();
        std::fs::write(d.join("root/index.html"), "<!doctype html>").unwrap();
        std::fs::write(d.join("root/assets/a.js"), "x").unwrap();
        std::fs::write(d.join("secret.txt"), "s").unwrap();
        std::os::unix::fs::symlink(d.join("secret.txt"), d.join("root/leak.txt")).unwrap();
        std::os::unix::fs::symlink(&d, d.join("root/up")).unwrap();
        let root = d.join("root");
        let get = |p: &str| static_file(Some(&root), p);
        assert_eq!(get("/").status(), StatusCode::OK);
        assert_eq!(get("/place/x").status(), StatusCode::OK, "an app route is the page");
        let js = get("/assets/a.js");
        assert_eq!(js.headers()[header::CONTENT_TYPE], "text/javascript; charset=utf-8");
        assert!(js.headers()[header::CACHE_CONTROL].to_str().unwrap().contains("immutable"));
        assert_eq!(get("/leak.txt").status(), StatusCode::FORBIDDEN, "a link to a file outside");
        assert_eq!(get("/up/secret.txt").status(), StatusCode::FORBIDDEN, "a link to a folder outside");
        assert_eq!(get("/nope.js").status(), StatusCode::NOT_FOUND);
        assert_eq!(get("/../secret.txt").status(), StatusCode::FORBIDDEN);
        assert!(get("/").headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("frame-ancestors 'none'"));
        // A page that opened this one (a chat link) keeps no handle on it.
        for p in ["/", "/place/x", "/nope.js", "/leak.txt"] {
            assert_eq!(get(p).headers()["cross-origin-opener-policy"], "same-origin", "{p}");
        }
        assert_eq!(static_file(None, "/").status(), StatusCode::SERVICE_UNAVAILABLE);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn one_session_cookie_or_none() {
        let mut h = hyper::HeaderMap::new();
        assert_eq!(cookie_of(&h), None);
        h.insert(header::COOKIE, HeaderValue::from_static("a=1; __Host-wt=abc; b=2"));
        assert_eq!(cookie_of(&h).as_deref(), Some("abc"));
        h.insert(header::COOKIE, HeaderValue::from_static("__Host-wt=abc; __Host-wt=def"));
        assert_eq!(cookie_of(&h), None, "two is none");
    }
}
