//! The listener: HTTP/1.1 on `127.0.0.1`, and `POST /mcp` alone. In order:
//! our name in `Host`, no `Origin` (a browser page is never a client here),
//! the path, the method, the token. The body is not read before the token is
//! known, and what a stranger is told does not depend on what exists.

use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, TcpListener as StdListener};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::{select, Either};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{self, HeaderName, HeaderValue, AUTHORIZATION, HOST, ORIGIN};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::Value;
use tokio::sync::{Notify, Semaphore};

use super::super::conn;
use super::door::{self, Front};
use super::{Host, Reply};
use crate::mcp;

pub const PATH: &str = "/mcp";
/// The most a message may be: the longest argument is a note.
pub const BODY_MAX: usize = 64 * 1024;
/// The most a sign-in message may be: a passkey's answer is about 1 KB.
const SIGN_IN_BODY_MAX: usize = 16 * 1024;
const HEADER_DEADLINE: Duration = Duration::from_secs(10);
const BODY_DEADLINE: Duration = Duration::from_secs(10);
/// Connections at once, a waiting call's included. Apart from the app's own.
/// Well past what strangers can hold (below), so what is left is the clients'.
pub(super) const CONNECTIONS_MAX: usize = 128;
/// Sign-in requests that are still sending or wait for their turn. They need
/// no token, so anyone can make them: past this the one that has waited
/// longest is given up. Counted by the request, because Tailscale's proxy
/// carries a stranger's and a client's over one connection.
const STRANGERS_MAX: usize = 16;
/// Sign-in requests answered at once.
const SIGN_INS_MAX: usize = 4;

struct Strangers {
    waiting: Mutex<VecDeque<Arc<Notify>>>,
    turns: Arc<Semaphore>,
}

impl Strangers {
    /// `f`, or `None` when a newer request needed the room.
    async fn wait<T>(&self, f: impl std::future::Future<Output = T>) -> Option<T> {
        struct Place<'a>(&'a Strangers, Arc<Notify>);
        impl Drop for Place<'_> {
            fn drop(&mut self) {
                self.0.waiting.lock().unwrap().retain(|n| !Arc::ptr_eq(n, &self.1));
            }
        }
        let mine = Arc::new(Notify::new());
        {
            let mut q = self.waiting.lock().unwrap();
            if q.len() >= STRANGERS_MAX {
                if let Some(oldest) = q.pop_front() {
                    oldest.notify_one();
                }
            }
            q.push_back(mine.clone());
        }
        let _place = Place(self, mine.clone());
        let (f, given_up) = (std::pin::pin!(f), std::pin::pin!(mine.notified()));
        match select(f, given_up).await {
            Either::Left((r, _)) => Some(r),
            Either::Right(_) => None,
        }
    }
}

/// A bound listener, closed when dropped, and its connections with it.
pub struct Bound {
    pub port: u16,
    refusing: Arc<Refusing>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Default)]
struct Refusing {
    on: AtomicBool,
    told: Notify,
}

impl Bound {
    /// Answer nobody from here on, and end every connection there is, but
    /// keep the port.
    pub fn refuse(&self) {
        self.refusing.on.store(true, Ordering::SeqCst);
        self.refusing.told.notify_one();
    }

    /// Close it, and come back once the port is free. Not from async code.
    pub fn close(self) {
        self.task.abort();
        for _ in 0..200 {
            if self.task.is_finished() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Bound {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Open(Arc<AtomicUsize>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Bind `127.0.0.1:port` (0: the OS picks) and answer until dropped. `ours`:
/// one we just closed, which a child that was forked with it may hold a
/// moment longer, until its exec.
pub fn bind(host: Arc<Host>, port: u16, ours: bool, rt: &tokio::runtime::Handle) -> Result<Bound, String> {
    let mut tries = 0;
    let l = loop {
        match StdListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))) {
            Err(e) if ours && e.kind() == std::io::ErrorKind::AddrInUse && tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            r => break r,
        }
    }
    .map_err(|e| format!("could not bind 127.0.0.1:{port}: {e}"))?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let _in = rt.enter();
    let listener = tokio::net::TcpListener::from_std(l).map_err(|e| e.to_string())?;
    let open = Arc::new(AtomicUsize::new(0));
    let strangers = Arc::new(Strangers { waiting: Mutex::default(), turns: Arc::new(Semaphore::new(SIGN_INS_MAX)) });
    let refusing = Arc::new(Refusing::default());
    let no = refusing.clone();
    let task = rt.spawn(async move {
        let mut held = tokio::task::JoinSet::new();
        loop {
            while held.try_join_next().is_some() {}
            let next = match select(std::pin::pin!(listener.accept()), std::pin::pin!(no.told.notified())).await {
                Either::Left((next, _)) => next,
                Either::Right(_) => {
                    held.abort_all();
                    continue;
                }
            };
            let Ok((stream, peer)) = next else {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            if no.on.load(Ordering::SeqCst) || !peer.ip().is_loopback() || open.load(Ordering::SeqCst) >= CONNECTIONS_MAX {
                continue;
            }
            open.fetch_add(1, Ordering::SeqCst);
            let (host, strangers, counted) = (host.clone(), strangers.clone(), Open(open.clone()));
            held.spawn(async move {
                let _counted = counted;
                let svc = hyper::service::service_fn(move |req: Request<Incoming>| {
                    let (host, strangers) = (host.clone(), strangers.clone());
                    async move { Ok::<_, std::convert::Infallible>(route(req, host, strangers, port).await) }
                });
                let mut http = hyper::server::conn::http1::Builder::new();
                http.max_buf_size(conn::MAX_HTTP_BUF).timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(HEADER_DEADLINE);
                let _ = http.serve_connection(TokioIo::new(stream), svc).await;
            });
        }
    });
    Ok(Bound { port, refusing, task })
}

pub type Answer = Response<Full<Bytes>>;

pub fn respond(status: StatusCode, body: String) -> Answer {
    let mut r = Response::new(Full::new(Bytes::from(body)));
    *r.status_mut() = status;
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    r
}

pub fn refuse(status: StatusCode, why: &str) -> Answer {
    respond(status, serde_json::json!({ "error": why }).to_string())
}

fn unauthorized(front: Option<&Front>) -> Answer {
    let mut r = refuse(StatusCode::UNAUTHORIZED, "unauthorized");
    r.headers_mut().insert(header::WWW_AUTHENTICATE, 
        front
            .and_then(|f| HeaderValue::from_str(&format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource{PATH}\"", f.base())).ok())
            .unwrap_or(HeaderValue::from_static("Bearer")));
    r
}

fn is_type(got: Option<&str>, want: &str) -> bool {
    got.and_then(|c| c.split(';').next()).is_some_and(|t| t.trim().eq_ignore_ascii_case(want))
}

async fn body_of(req: Request<Incoming>, max: usize) -> Result<Bytes, Box<Answer>> {
    match tokio::time::timeout(BODY_DEADLINE, Limited::new(req.into_body(), max).collect()).await {
        Ok(Ok(b)) => Ok(b.to_bytes()),
        Ok(Err(e)) if e.is::<LengthLimitError>() => Err(Box::new(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large"))),
        _ => Err(Box::new(refuse(StatusCode::BAD_REQUEST, "body"))),
    }
}

/// A sign-in path (`door`), whose origin is checked: it needs no token, so
/// its body is smaller.
async fn sign_in(req: Request<Incoming>, host: Arc<Host>, strangers: &Strangers, f: Front, r: door::Route, ctype: Option<String>) -> Answer {
    let want = if r.posts() { Method::POST } else { Method::GET };
    if req.method() != want {
        let mut a = refuse(StatusCode::METHOD_NOT_ALLOWED, "another method");
        a.headers_mut().insert(header::ALLOW, HeaderValue::from_static(if r.posts() { "POST" } else { "GET" }));
        return a;
    }
    if r.posts() && !is_type(ctype.as_deref(), r.content_type()) {
        return refuse(StatusCode::UNSUPPORTED_MEDIA_TYPE, r.content_type());
    }
    let query = req.uri().query().unwrap_or("").to_string();
    let turn = strangers
        .wait(async {
            let body = body_of(req, SIGN_IN_BODY_MAX).await?;
            Ok::<_, Box<Answer>>((body, strangers.turns.clone().acquire_owned().await))
        })
        .await;
    let (body, turn) = match turn {
        Some(Ok(b)) => b,
        Some(Err(r)) => return *r,
        None => return refuse(StatusCode::SERVICE_UNAVAILABLE, "busy: try again"),
    };
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        door::answer(&host, &f, r, &query, &body)
    }).await.unwrap_or_else(|_| refuse(StatusCode::INTERNAL_SERVER_ERROR, "internal"))
}

async fn route(req: Request<Incoming>, host: Arc<Host>, strangers: Arc<Strangers>, port: u16) -> Answer {
    let h = req.headers();
    let one = |n: HeaderName| conn::one_header(h, n);
    let (Ok(name), Ok(origin), Ok(auth), Ok(version), Ok(ctype)) =
        (one(HOST), one(ORIGIN), one(AUTHORIZATION), one(HeaderName::from_static("mcp-protocol-version")), one(header::CONTENT_TYPE))
    else {
        return refuse(StatusCode::BAD_REQUEST, "a header given twice");
    };
    let ours = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let name = name.unwrap_or_default().to_ascii_lowercase();
    let front = host.front();
    let public = front.as_ref().filter(|f| f.host() == name);
    if let Some((f, r)) = public.zip(door::route(req.uri().path())) {
        let page = r.from_page().then(|| f.base());
        if origin != page {
            return refuse(StatusCode::FORBIDDEN, "refused");
        }
        let f = f.clone();
        return sign_in(req, host, &strangers, f, r, ctype).await;
    }
    if (public.is_none() && !ours.contains(&name)) || origin.is_some() {
        return refuse(StatusCode::FORBIDDEN, "refused");
    }
    if req.uri().path() != PATH {
        return refuse(StatusCode::NOT_FOUND, "not found");
    }
    // No stream to open and no session to end (§3.3).
    if req.method() != Method::POST {
        let mut r = refuse(StatusCode::METHOD_NOT_ALLOWED, "POST only");
        r.headers_mut().insert(header::ALLOW, HeaderValue::from_static("POST"));
        return r;
    }
    let token = auth.as_deref().and_then(|a| a.split_once(' ')).filter(|(k, _)| k.eq_ignore_ascii_case("bearer")).map(|(_, t)| t.trim());
    let Some(id) = token.and_then(|t| host.book.who(t)) else { return unauthorized(front.as_ref()) };
    if version.is_some_and(|v| !mcp::SUPPORTED.contains(&v.as_str())) {
        return refuse(StatusCode::BAD_REQUEST, "unsupported MCP-Protocol-Version");
    }
    if !is_type(ctype.as_deref(), "application/json") {
        return refuse(StatusCode::UNSUPPORTED_MEDIA_TYPE, "application/json only");
    }
    let body = match body_of(req, BODY_MAX).await {
        Ok(b) => b,
        Err(r) => return *r,
    };
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return respond(StatusCode::BAD_REQUEST, super::rpc_err(Value::Null, -32700, "not JSON").to_string());
    };
    match tokio::task::spawn_blocking(move || host.handle(&id, &msg)).await {
        Ok(Reply::Accepted) => respond(StatusCode::ACCEPTED, String::new()),
        Ok(Reply::Json(v)) => respond(StatusCode::OK, v.to_string()),
        Ok(Reply::Bad(v)) => respond(StatusCode::BAD_REQUEST, v.to_string()),
        Err(_) => refuse(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}
