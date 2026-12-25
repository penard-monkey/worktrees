//! The web edition's listener (`docs/proposals/web-edition.md`): the app
//! served to a browser over the tailnet, behind Tailscale Serve, a whois
//! FILTER and a passkey. Off by default; on only by a console act
//! (`riverpup serve web enable`, or Settings → Web access), which both drive
//! the same rows and the same `serve-web.json`.
//!
//! A web session is the console (`Caller::console()`): the web edition has no
//! other UI, so the owner's console rows must be reachable from it. What keeps
//! that honest is the passkey: required for every socket with no bypass, and
//! a fresh step-up ([`needs_stepup`]) for the console's host-administration
//! rows.

pub mod file;
pub mod gate;
pub mod listener;
pub mod session;
pub mod tailscale;
pub mod webauthn;

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hyper::header::{self, HeaderValue};
use hyper::{Response, StatusCode};
use serde_json::{json, Value};
use worktrees_api::log::{info, warn};
use worktrees_api::Ctx;

use super::audit::{Audit, ConnAudit};
use super::conn::{self, Clients, Ws};
use super::dispatch::{self, Exposure};
use super::policy;
use file::{Passkey, Saved};
use gate::{Expect, Peer};
use listener::{json as json_response, Body, Bound, COOKIE};
use session::{Purpose, Stage, Web};
use tailscale::{PortUse, Tailnet, Whois};
use webauthn::{b64url, unb64url};

/// How long a whois answer is reused: a page load is dozens of requests.
const WHOIS_FOR: Duration = Duration::from_secs(30);
const WHOIS_FAIL_FOR: Duration = Duration::from_secs(5);
/// While web access is on but not serving (tailscale down, Serve refused),
/// how often serve tries again.
const RETRY: Duration = Duration::from_secs(30);

/// The console rows a web session may run WITHOUT a fresh passkey step-up:
/// the owner's daily work (Ideas, workspaces and their chats, plans) and the
/// read-only statuses the app polls. Every other `HostConsole` row — host
/// policy, trust, the MCP installs, `update_cli`, pairing and devices, shares,
/// profiles, skills, remote and web access themselves — needs a passkey touch
/// within the last five minutes (`session::STEPUP_FOR`). A row added to the
/// table later is gated until it is listed here, on purpose. The owner's
/// default of 2026-12-21: "step-up for console rows only", read as the rows
/// that administer the host; drive-class Engine rows are not gated.
pub const STEPUP_EXEMPT_PREFIXES: &[&str] = &["idea_", "workspace_", "plan_"];
pub const STEPUP_EXEMPT: &[&str] = &[
    "ideas_list",
    "note_visit",
    "project_requests",
    "project_request_answer",
    "pair_status",
    "push_status",
    "remote_status",
    "remote_candidates",
    "share_requests_list",
    "shares_all",
    "share_check",
    "guests_list",
    "web_status",
    "remote_mcp_status",
];

/// Whether a web session needs a fresh step-up to run `cmd`.
pub fn needs_stepup(cmd: &str) -> bool {
    dispatch::exposure(cmd) == Some(Exposure::HostConsole) && !STEPUP_EXEMPT.contains(&cmd) && !STEPUP_EXEMPT_PREFIXES.iter().any(|p| cmd.starts_with(p))
}

/// The refusal a web socket answers a gated row with; the page runs a passkey
/// step-up and sends the request again.
pub const ERR_STEPUP: &str = "web-step-up";
/// The session behind the socket ended.
pub const ERR_SIGNED_OUT: &str = "web-signed-out";

/// What a passkey approved elsewhere (the MCP endpoint's clients), which goes
/// when the passkey does.
pub trait Approvals: Send + Sync {
    /// The names of what `passkey` approved and is still good.
    fn by(&self, passkey: &str) -> Vec<String>;
    /// End it all, or say why not. The names of what ended.
    fn end(&self, passkey: &str) -> Result<Vec<String>, String>;
}

/// What is serving right now.
struct Live {
    bound: Bound,
    name: String,
    https_port: u16,
    login: String,
    own_ips: Vec<IpAddr>,
    /// Held for the agents' link to their own chat ([`crate::weblink`]).
    link: Option<crate::weblink::Link>,
}

pub struct WebAccess {
    dir: PathBuf,
    ctx: Ctx,
    clients: Arc<Clients>,
    audit: Arc<Audit>,
    tailnet: Arc<dyn Tailnet>,
    web_root: Mutex<Option<PathBuf>>,
    rt: tokio::runtime::Handle,
    /// The console's acts, one at a time.
    act: Mutex<()>,
    live: Mutex<Option<Live>>,
    error: Mutex<Option<String>>,
    web: Mutex<Web>,
    keys: Arc<file::Passkeys>,
    approvals: std::sync::OnceLock<Arc<dyn Approvals>>,
    whois: Mutex<HashMap<IpAddr, (Instant, Result<Whois, String>)>>,
}

/// A socket's view of its session.
pub struct SockSession {
    id: String,
    token: String,
}

fn now() -> Instant {
    Instant::now()
}

impl WebAccess {
    pub fn new(dir: PathBuf, ctx: Ctx, clients: Arc<Clients>, audit: Arc<Audit>, tailnet: Arc<dyn Tailnet>, rt: tokio::runtime::Handle) -> Arc<WebAccess> {
        Arc::new(WebAccess {
            keys: Arc::new(file::Passkeys::new(dir.clone())),
            approvals: Default::default(),
            dir,
            ctx,
            clients,
            audit,
            tailnet,
            web_root: Mutex::new(None),
            rt,
            act: Mutex::new(()),
            live: Mutex::new(None),
            error: Mutex::new(None),
            web: Mutex::new(Web::default()),
            whois: Mutex::new(HashMap::new()),
        })
    }

    /// The enrolled passkeys, which the MCP endpoint's approvals use too.
    pub fn keys(&self) -> Arc<file::Passkeys> {
        self.keys.clone()
    }

    pub fn set_approvals(&self, a: Arc<dyn Approvals>) {
        let _ = self.approvals.set(a);
    }

    pub fn web_root(&self) -> Option<PathBuf> {
        self.web_root.lock().unwrap().clone()
    }

    /// The app's built frontend, which the listener serves (`web_root_from`).
    pub fn set_web_root(&self, root: Option<PathBuf>) {
        *self.web_root.lock().unwrap() = root;
    }

    fn saved(&self) -> Result<Saved, String> {
        Ok(file::read(&self.dir)?.unwrap_or_else(Saved::off))
    }

    /// At boot: serve again if the file says on, and keep trying while it
    /// says on and nothing serves (tailscale not up yet, a port taken).
    pub fn boot(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        self.rt.spawn(async move {
            loop {
                let Some(a) = me.upgrade() else { return };
                let _ = tokio::task::spawn_blocking(move || a.retry()).await;
                tokio::time::sleep(RETRY).await;
            }
        });
    }

    fn retry(self: &Arc<Self>) {
        let _act = self.act.lock().unwrap();
        if self.live.lock().unwrap().is_some() {
            return;
        }
        match self.saved() {
            Ok(s) if s.on => {
                let login = s.login.clone().unwrap_or_default();
                if let Err(e) = self.start_locked(&login, s.https_port) {
                    let first = self.error.lock().unwrap().as_deref() != Some(e.as_str());
                    if first {
                        warn(&format!("serve: web access is on but not serving: {e}"));
                    }
                    *self.error.lock().unwrap() = Some(e);
                }
            }
            Ok(_) => {}
            Err(e) => *self.error.lock().unwrap() = Some(e),
        }
    }

    /// Bind (or keep) the listener, map Serve to it, write the opt-in.
    fn start_locked(self: &Arc<Self>, login: &str, https_port: u16) -> Result<(), String> {
        file::login_ok(login)?;
        let st = self.tailnet.status()?;
        if !st.running() {
            return Err(format!("Tailscale is not connected here (state {})", if st.backend.is_empty() { "unknown" } else { &st.backend }));
        }
        let name = st.https_name().ok_or("this tailnet has no HTTPS certificates for this host (turn on MagicDNS and HTTPS in the tailnet's DNS settings)")?.to_string();
        if !st.logins.iter().any(|l| l == login) {
            return Err(format!("{login} owns no device on this tailnet that could open the page"));
        }
        let mut saved = self.saved()?;
        let maps = self.tailnet.serve_status()?;
        // The app is never put on the internet, whoever published the port.
        if maps.iter().any(|m| m.https_port == https_port && m.public) {
            return Err(format!("HTTPS port {https_port} is public (Tailscale Funnel); web access takes a port only the tailnet reaches"));
        }
        // Free of Tailscale's mappings, but maybe not of a listener: a
        // program's own (never ours), or Tailscale's, for a mapping that has
        // just gone. Asked before `live` is taken, since it may wait and the
        // status needs `live`; `act` keeps every other change out.
        let own = self.live.lock().unwrap().as_ref().map(|l| l.bound.port);
        if tailscale::port_use(&maps, https_port, 0) == PortUse::Free && own != Some(https_port) && tailscale::listening(https_port) {
            return Err(tailscale::in_use(https_port));
        }
        let mut live = self.live.lock().unwrap();
        // What serves now is left alone until the new mapping is in place. A
        // refused change (a port Serve gives to something else) used to drop
        // the running listener on its way out, leaving Serve mapped to a dead
        // port that `off` then no longer removed (2026-12-21).
        let kept = live.as_ref().map(|l| l.bound.port);
        let fresh = match kept {
            Some(_) => None,
            None => Some(listener::bind(self.clone(), saved.port, &self.rt).or_else(|e| {
                // A port someone else took while we were off: a new one, and
                // Serve's mapping follows it.
                if saved.port != 0 {
                    listener::bind(self.clone(), 0, &self.rt)
                } else {
                    Err(e)
                }
            })?),
        };
        let target = kept.or(fresh.as_ref().map(|b| b.port)).unwrap_or_default();
        match tailscale::port_use(&maps, https_port, target) {
            PortUse::Ours => {}
            PortUse::Free => self.tailnet.serve_on(https_port, target)?,
            PortUse::Taken(why) => {
                // Ours from an earlier port of this serve's? Only replace a
                // mapping to the port this file named, never anyone else's.
                let earlier = format!("http://127.0.0.1:{}", saved.port);
                let mine = maps.iter().any(|m| m.https_port == https_port && !m.other && m.proxy.as_deref() == Some(earlier.as_str()));
                if !mine || saved.port == 0 {
                    return Err(why);
                }
                self.tailnet.serve_off(https_port)?;
                self.tailnet.serve_on(https_port, target)?;
            }
        }
        // A move to another HTTPS port: the old one's mapping goes, when ours.
        if let Some(old) = live.as_ref().map(|l| l.https_port).filter(|p| *p != https_port) {
            if tailscale::port_use(&maps, old, target) == PortUse::Ours {
                if let Err(e) = self.tailnet.serve_off(old) {
                    warn(&format!("serve: web access: removing Tailscale Serve's mapping of port {old}: {e}"));
                }
            }
        }
        let changed_login = saved.login.as_deref() != Some(login);
        saved = Saved { version: file::VERSION, on: true, port: target, https_port, login: Some(login.to_string()) };
        file::write(&self.dir, &saved)?;
        if changed_login {
            self.web.lock().unwrap().end_sessions(None);
        }
        info(&format!("serve: web access serving https://{name}{} → 127.0.0.1:{target} for {login}", port_suffix(https_port)));
        self.audit.web("serving", json!({ "name": name, "https_port": https_port, "port": target, "login": login, "login_changed": changed_login }));
        let bound = match fresh {
            Some(b) => b,
            None => live.take().expect("a kept listener").bound,
        };
        // Where the agents' link to their own chat points, while this serves.
        let link = crate::weblink::publish(&self.dir, &format!("https://{name}{}/", port_suffix(https_port)))
            .map_err(|e| warn(&format!("serve: web access: agents get no chat link: {e}")))
            .ok();
        *live = Some(Live { bound, name, https_port, login: login.to_string(), own_ips: st.ips.clone(), link });
        *self.error.lock().unwrap() = None;
        Ok(())
    }

    // ── console rows ─────────────────────────────────────────────────────────

    pub fn enable(self: &Arc<Self>, login: String, https_port: Option<u16>) -> Result<Value, String> {
        {
            let _act = self.act.lock().unwrap();
            let https_port = https_port.unwrap_or(self.saved()?.https_port);
            if https_port == 0 {
                return Err("https_port 0".into());
            }
            self.start_locked(&login, https_port)?;
        }
        Ok(self.status_value())
    }

    pub fn disable(&self) -> Result<Value, String> {
        {
            let _act = self.act.lock().unwrap();
            self.stop_locked(true)?;
        }
        Ok(self.status_value())
    }

    /// Stop serving; `persist` writes off. Serve's mapping goes only when it
    /// is ours.
    fn stop_locked(&self, persist: bool) -> Result<(), String> {
        if let Some(l) = self.live.lock().unwrap().take() {
            drop(l.link);
            l.bound.stop();
            if let Ok(maps) = self.tailnet.serve_status() {
                if tailscale::port_use(&maps, l.https_port, l.bound.port) == PortUse::Ours {
                    if let Err(e) = self.tailnet.serve_off(l.https_port) {
                        warn(&format!("serve: web access: removing Tailscale Serve's mapping: {e}"));
                    }
                }
            }
        }
        let mut w = self.web.lock().unwrap();
        w.end_sessions(None);
        w.cancel_enrollment();
        drop(w);
        if persist {
            let saved = self.saved().unwrap_or_else(|_| Saved::off());
            file::write(&self.dir, &Saved { on: false, ..saved })?;
            info("serve: web access off");
            self.audit.web("off", json!({}));
        }
        Ok(())
    }

    /// At serve's exit: stop, and take Serve's mapping down with it, so the
    /// tailnet name answers nothing rather than whatever takes the port next.
    /// The file keeps saying on, so the next serve maps it again.
    pub fn shutdown(&self) {
        let _act = self.act.lock().unwrap();
        let _ = self.stop_locked(false);
    }

    pub fn status_value(&self) -> Value {
        let saved = self.saved();
        let ts = self.tailnet.status();
        let live = self.live.lock().unwrap();
        let mut w = self.web.lock().unwrap();
        let t = now();
        let enrollment = w.enrollment(t).map(|e| {
            json!({"id": e.id, "stage": stage_name(&e.stage), "code": e.code, "name": e.held.as_ref().map(|h| h.name.clone())})
        });
        let sessions: Vec<Value> = w
            .sessions(t)
            .iter()
            .map(|s| json!({"id": s.id, "passkey": s.passkey, "ends_in": s.ends().saturating_duration_since(t).as_secs(), "stepped_up": s.stepped_up(t)}))
            .collect();
        drop(w);
        let passkeys = file::read_passkeys(&self.dir);
        json!({
            "on": saved.as_ref().map(|s| s.on).unwrap_or(false),
            "serving": live.is_some(),
            "url": live.as_ref().map(|l| format!("https://{}{}/", l.name, port_suffix(l.https_port))),
            "port": live.as_ref().map(|l| l.bound.port),
            "https_port": saved.as_ref().map(|s| s.https_port).unwrap_or(file::DEFAULT_HTTPS_PORT),
            "login": saved.as_ref().ok().and_then(|s| s.login.clone()),
            "file_error": saved.err(),
            "error": *self.error.lock().unwrap(),
            "web_root": self.web_root().is_some(),
            "tailscale": match &ts {
                Ok(s) => json!({
                    "installed": true, "running": s.running(), "backend": s.backend, "name": s.dns_name,
                    "https": s.https_name().is_some(), "tagged": s.tagged, "logins": s.logins,
                }),
                Err(e) => json!({"installed": e != tailscale::ERR_NO_CLI, "running": false, "error": e}),
            },
            "passkeys": match &passkeys {
                Ok(f) => json!(f.passkeys.iter().map(|p| json!({"id": p.id, "name": p.name, "created_at": p.created_at, "last_used": p.last_used, "approved": self.approvals.get().map(|a| a.by(&p.id)).unwrap_or_default()})).collect::<Vec<_>>()),
                Err(_) => json!([]),
            },
            "passkeys_error": passkeys.err(),
            "enrollment": enrollment,
            "sessions": sessions,
        })
    }

    /// "Add a passkey": a one-use link, good for two minutes, that the
    /// console must still Allow once a browser has used it.
    pub fn enroll(&self) -> Result<Value, String> {
        let live = self.live.lock().unwrap();
        let l = live.as_ref().ok_or("web access is not serving")?;
        let url = format!("https://{}{}/", l.name, port_suffix(l.https_port));
        drop(live);
        let (id, secret) = self.web.lock().unwrap().enroll(now());
        info(&format!("serve: web access: passkey enrollment {id} issued"));
        self.audit.web("enroll_issued", json!({ "enrollment": id }));
        let link = format!("{url}#enroll={secret}");
        let qr = super::pairing::qr(&link)?;
        Ok(json!({"id": id, "link": link, "qr": qr, "expires_in": session::ENROLL_TTL.as_secs()}))
    }

    /// The console's Allow or Deny for the enrollment it was shown.
    pub fn enroll_decide(&self, id: String, allow: bool) -> Result<Value, String> {
        let held = self.web.lock().unwrap().decide(&id, allow, now())?;
        if let Some(h) = held {
            let rp_id = self.live.lock().unwrap().as_ref().map(|l| l.name.clone()).ok_or("web access is not serving")?;
            let pk = Passkey {
                id: hex8(),
                credential: b64url(&h.credential),
                public_key: b64url(&h.cose),
                alg: webauthn::ES256,
                sign_count: h.sign_count,
                rp_id,
                name: h.name.clone(),
                created_at: worktrees_core::sysclock::now_epoch(),
                last_used: None,
            };
            self.keys.update(|f| {
                if f.passkeys.len() >= file::PASSKEYS_MAX {
                    return Err(format!("serve keeps at most {} passkeys; remove one first", file::PASSKEYS_MAX));
                }
                if f.passkeys.iter().any(|p| p.credential == pk.credential) {
                    return Err("that passkey is enrolled already".into());
                }
                f.passkeys.push(pk.clone());
                Ok(())
            })?;
            info(&format!("serve: web access: passkey {} ({}) enrolled", pk.id, pk.name));
            self.audit.web("enrolled", json!({ "enrollment": id, "passkey": pk.id, "name": pk.name }));
        } else {
            info(&format!("serve: web access: enrollment {id} denied"));
            self.audit.web("enroll_denied", json!({ "enrollment": id }));
        }
        Ok(self.status_value())
    }

    pub fn enroll_cancel(&self) -> Value {
        self.web.lock().unwrap().cancel_enrollment();
        self.status_value()
    }

    pub fn passkey_remove(&self, id: String) -> Result<Value, String> {
        if !self.keys.ids()?.contains(&id) {
            return Err(format!("no passkey {id}"));
        }
        // First what it approved: if that cannot be ended the passkey stays,
        // and the owner is told, instead of its clients staying unseen.
        let mut apps = match self.approvals.get() {
            Some(a) => a.end(&id).map_err(|e| format!("nothing was removed: the apps this passkey approved could not be signed out: {e}"))?,
            None => Vec::new(),
        };
        self.keys.update(|f| {
            f.passkeys.retain(|p| p.id != id);
            Ok(())
        })?;
        // One it let in between the two.
        let late = self.approvals.get().map_or(Ok(Vec::new()), |a| a.end(&id));
        let left = late.map(|more| apps.extend(more)).err();
        let ended = self.web.lock().unwrap().end_sessions(Some(&id));
        info(&format!("serve: web access: passkey {id} removed, {ended} session(s) and {} app(s) ended", apps.len()));
        self.audit.web("passkey_removed", json!({ "passkey": id, "sessions_ended": ended, "apps_ended": apps.len() }));
        if let Some(e) = left {
            return Err(format!("the passkey was removed, but an app it approved may still be signed in: turn Remote MCP off until this is mended: {e}"));
        }
        let mut st = self.status_value();
        st["signed_out"] = json!(apps);
        Ok(st)
    }

    pub fn sign_out_all(&self) -> Value {
        let n = self.web.lock().unwrap().end_sessions(None);
        info(&format!("serve: web access: {n} session(s) signed out"));
        self.audit.web("signed_out_all", json!({ "sessions": n }));
        self.status_value()
    }

    // ── the gate ─────────────────────────────────────────────────────────────

    pub async fn gate(self: &Arc<Self>, host: Option<&str>, origin: Option<&str>, xff: Option<&str>, ident: Option<&str>, need_origin: bool) -> Result<Peer, &'static str> {
        let (name, https_port, login, own_ips) = {
            let live = self.live.lock().unwrap();
            let l = live.as_ref().ok_or("web access is off")?;
            (l.name.clone(), l.https_port, l.login.clone(), l.own_ips.clone())
        };
        let e = Expect { name: &name, https_port, login: &login, own_ips: &own_ips };
        let addr = gate::forwarded(host, origin, xff, need_origin, &e)?;
        let me = self.clone();
        let who = tokio::task::spawn_blocking(move || me.whois(addr)).await.map_err(|_| "whois")?.map_err(|_| "whois could not name the peer")?;
        gate::identity(addr, &who, ident, &e)
    }

    fn whois(&self, addr: IpAddr) -> Result<Whois, String> {
        let t = now();
        if let Some((at, r)) = self.whois.lock().unwrap().get(&addr) {
            let fresh = if r.is_ok() { WHOIS_FOR } else { WHOIS_FAIL_FOR };
            if t < *at + fresh {
                return r.clone();
            }
        }
        let r = self.tailnet.whois(addr);
        let mut cache = self.whois.lock().unwrap();
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(addr, (t, r.clone()));
        r
    }

    fn expect_origin(&self) -> Option<(String, String, String)> {
        let live = self.live.lock().unwrap();
        live.as_ref().map(|l| (format!("https://{}{}", l.name, port_suffix(l.https_port)), l.name.clone(), l.login.clone()))
    }

    // ── the page's JSON ops ──────────────────────────────────────────────────

    pub fn api(&self, op: &str, a: &Value, cookie: Option<&str>, peer: &Peer) -> Response<Body> {
        let Some((origin, rp_id, login)) = self.expect_origin() else {
            return json_response(StatusCode::SERVICE_UNAVAILABLE, &json!({"err": "web access is off"}));
        };
        let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let b = |k: &str| unb64url(&s(k));
        let t = now();
        let fail = |status: StatusCode, e: &str| json_response(status, &json!({"err": e}));
        match op {
            "state" => {
                let has = file::read_passkeys(&self.dir).map(|f| !f.passkeys.is_empty()).unwrap_or(false);
                let mut w = self.web.lock().unwrap();
                let sess = cookie.and_then(|c| w.session(c, t)).map(|s| json!({"id": s.id, "ends_in": s.ends().saturating_duration_since(t).as_secs(), "stepped_up": s.stepped_up(t)}));
                json_response(StatusCode::OK, &json!({"passkeys": has, "session": sess, "login": login, "peer": peer.login}))
            }
            "signin_begin" | "stepup_begin" => {
                let purpose = if op == "signin_begin" {
                    Purpose::SignIn
                } else {
                    match cookie.and_then(|c| self.web.lock().unwrap().session_key(c, t)) {
                        Some(k) => Purpose::StepUp(k),
                        None => return fail(StatusCode::UNAUTHORIZED, ERR_SIGNED_OUT),
                    }
                };
                if let Err(e) = self.web.lock().unwrap().may_try(t) {
                    return fail(StatusCode::TOO_MANY_REQUESTS, e);
                }
                let keys = match file::read_passkeys(&self.dir) {
                    Ok(f) => f.passkeys,
                    Err(e) => return fail(StatusCode::SERVICE_UNAVAILABLE, &e),
                };
                if keys.is_empty() {
                    return fail(StatusCode::CONFLICT, "no passkey is enrolled yet: add one from the host's Settings → Web access");
                }
                let (id, ch) = self.web.lock().unwrap().challenge(purpose, t);
                let allow: Vec<String> = keys.iter().filter(|k| k.rp_id == rp_id).map(|k| k.credential.clone()).collect();
                json_response(StatusCode::OK, &json!({"challenge_id": id, "challenge": b64url(&ch), "rp_id": rp_id, "allow": allow, "timeout_ms": session::CHALLENGE_TTL.as_millis() as u64}))
            }
            "signin_finish" | "stepup_finish" => {
                let purpose = if op == "signin_finish" {
                    Purpose::SignIn
                } else {
                    match cookie.and_then(|c| self.web.lock().unwrap().session_key(c, t)) {
                        Some(k) => Purpose::StepUp(k),
                        None => return fail(StatusCode::UNAUTHORIZED, ERR_SIGNED_OUT),
                    }
                };
                let Some(ch) = self.web.lock().unwrap().take_challenge(&s("challenge_id"), &purpose, t) else {
                    return fail(StatusCode::BAD_REQUEST, "that sign-in expired; try again");
                };
                let (Ok(cred), Ok(cd), Ok(ad), Ok(sig)) = (b("credential"), b("client_data_json"), b("authenticator_data"), b("signature")) else {
                    return fail(StatusCode::BAD_REQUEST, "not a passkey answer");
                };
                match self.keys.check(&file::Assertion { credential: cred, client_data: cd, auth_data: ad, signature: sig }, &ch, &origin, &rp_id) {
                    Ok(pk) => {
                        if let Purpose::StepUp(k) = purpose {
                            self.web.lock().unwrap().step_up(&k, t);
                            info(&format!("serve: web access: a session stepped up with passkey {pk}"));
                            self.audit.web("stepped_up", json!({ "passkey": pk, "peer": peer.addr.to_string(), "login": peer.login }));
                            return json_response(StatusCode::OK, &json!({"ok": true, "for": session::STEPUP_FOR.as_secs()}));
                        }
                        let si = self.web.lock().unwrap().sign_in(&pk, t);
                        info(&format!("serve: web access: session {} signed in with passkey {pk} from {} ({})", si.id, peer.addr, peer.login));
                        self.audit.web("signed_in", json!({ "session": si.id, "passkey": pk, "peer": peer.addr.to_string(), "login": peer.login }));
                        let mut r = json_response(StatusCode::OK, &json!({"ok": true, "session": si.id}));
                        let c = format!("{COOKIE}={}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age={}", si.cookie, session::SESSION_ABSOLUTE.as_secs());
                        r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&c).expect("hex cookie"));
                        r
                    }
                    Err(e) => {
                        self.web.lock().unwrap().failed(t);
                        info(&format!("serve: web access: a sign-in from {} failed: {e}", peer.addr));
                        let event = if matches!(purpose, Purpose::StepUp(_)) { "step_up_failed" } else { "sign_in_failed" };
                        self.audit.web(event, json!({ "peer": peer.addr.to_string(), "login": peer.login, "why": e }));
                        fail(StatusCode::UNAUTHORIZED, "the passkey was not accepted")
                    }
                }
            }
            "session" => {
                let mut w = self.web.lock().unwrap();
                match cookie.and_then(|c| w.session(c, t)) {
                    Some(s) => json_response(StatusCode::OK, &json!({"id": s.id, "token": s.token(), "ends_in": s.ends().saturating_duration_since(t).as_secs(), "stepped_up": s.stepped_up(t)})),
                    None => fail(StatusCode::UNAUTHORIZED, ERR_SIGNED_OUT),
                }
            }
            "signout" => {
                if let Some(c) = cookie {
                    self.web.lock().unwrap().sign_out(c);
                    self.audit.web("signed_out", json!({ "peer": peer.addr.to_string(), "login": peer.login }));
                }
                let mut r = json_response(StatusCode::OK, &json!({"ok": true}));
                let c = format!("{COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0");
                r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&c).expect("fixed cookie"));
                r
            }
            "enroll_claim" => match self.web.lock().unwrap().claim(&s("secret"), t) {
                Ok((claim, code, ch)) => {
                    let exclude: Vec<String> = file::read_passkeys(&self.dir).map(|f| f.passkeys.into_iter().map(|p| p.credential).collect()).unwrap_or_default();
                    info(&format!("serve: web access: an enrollment link was opened from {} ({})", peer.addr, peer.login));
                    self.audit.web("enroll_claimed", json!({ "peer": peer.addr.to_string(), "login": peer.login }));
                    json_response(
                        StatusCode::OK,
                        &json!({"claim": claim, "code": code, "challenge": b64url(&ch), "rp_id": rp_id, "user_id": b64url(&user_handle(&rp_id)), "user_name": login, "exclude": exclude, "timeout_ms": session::ENROLL_TTL.as_millis() as u64}),
                    )
                }
                Err(e) => fail(StatusCode::GONE, e),
            },
            "enroll_attest" => {
                let claim = s("claim");
                let name = file::passkey_name(&s("name"));
                let ch = match self.web.lock().unwrap().take_enroll_challenge(&claim, t) {
                    Ok(c) => c,
                    Err(e) => return fail(StatusCode::GONE, e),
                };
                let (Ok(cd), Ok(att)) = (b("client_data_json"), b("attestation_object")) else {
                    self.web.lock().unwrap().spoil(&claim, t);
                    return fail(StatusCode::BAD_REQUEST, "not a passkey answer");
                };
                match webauthn::register(&cd, &att, &ch, &origin, &rp_id) {
                    Ok(reg) => match self.web.lock().unwrap().hold(&claim, session::Held { credential: reg.credential, cose: reg.cose, sign_count: reg.sign_count, name }, t) {
                        Ok(()) => json_response(StatusCode::OK, &json!({"stage": "pending"})),
                        Err(e) => fail(StatusCode::GONE, e),
                    },
                    Err(e) => {
                        self.web.lock().unwrap().spoil(&claim, t);
                        info(&format!("serve: web access: an enrollment's passkey was refused: {e}"));
                        self.audit.web("enroll_refused", json!({ "peer": peer.addr.to_string(), "login": peer.login, "why": e }));
                        fail(StatusCode::BAD_REQUEST, &format!("the passkey was refused: {e}"))
                    }
                }
            }
            "enroll_status" => match self.web.lock().unwrap().stage(&s("claim"), t) {
                Ok(st) => json_response(StatusCode::OK, &json!({"stage": stage_name(&st)})),
                Err(e) => fail(StatusCode::GONE, e),
            },
            _ => fail(StatusCode::NOT_FOUND, "no such op"),
        }
    }

    // ── the socket ───────────────────────────────────────────────────────────

    pub fn session_for_socket(&self, cookie: &str) -> Option<SockSession> {
        let mut w = self.web.lock().unwrap();
        let s = w.session(cookie, now())?;
        Some(SockSession { id: s.id.clone(), token: s.token().to_string() })
    }

    pub(in crate::serve) async fn socket(self: Arc<Self>, mut ws: Ws, sess: SockSession, budget: Arc<AtomicUsize>, addr: IpAddr) {
        let id = self.clients.next_id();
        let peer = Some(format!("web {addr} session {}", sess.id));
        let hs = tokio::time::timeout(policy::AUTH_DEADLINE, conn::handshake_v1(&mut ws, &sess.token, None, &())).await;
        if !matches!(hs, Ok(Some(()))) {
            info(&format!("serve: web client {id} did not authenticate"));
            self.audit.auth_failed(if hs.is_err() { "deadline" } else { "handshake" }, id, peer);
            return;
        }
        budget.store(usize::MAX, Ordering::SeqCst);
        info(&format!("serve: web client {id} connected (session {}, {addr})", sess.id));
        let caller = worktrees_core::authz::Caller::console();
        let au = Arc::new(ConnAudit::new(self.audit.clone(), id, peer, caller.clone()));
        let gate: Arc<dyn conn::WebConn> = Arc::new(WebSock { access: Arc::downgrade(&self), session: sess.id });
        conn::serve_caller(ws, self.ctx.clone(), self.clients.clone(), id, caller, None, au, None, Some(gate)).await;
    }
}

/// A web socket's per-request gate.
struct WebSock {
    access: std::sync::Weak<WebAccess>,
    session: String,
}

impl conn::WebConn for WebSock {
    fn admit(&self, cmd: &str) -> Result<(), Value> {
        let a = self.access.upgrade().ok_or(Value::from(ERR_SIGNED_OUT))?;
        let t = now();
        let mut w = a.web.lock().unwrap();
        let s = w.touch_id(&self.session, t).ok_or(Value::from(ERR_SIGNED_OUT))?;
        if needs_stepup(cmd) && !s.stepped_up(t) {
            return Err(Value::from(ERR_STEPUP));
        }
        Ok(())
    }
    fn fresh(&self) -> bool {
        let t = now();
        self.access.upgrade().is_some_and(|a| a.web.lock().unwrap().peek_id(&self.session, t).is_some_and(|s| s.stepped_up(t)))
    }
    fn gone(&self) -> Option<&'static str> {
        let a = self.access.upgrade()?;
        if a.live.lock().unwrap().is_none() {
            return Some("web access went off");
        }
        let ended = a.web.lock().unwrap().peek_id(&self.session, now()).is_none();
        ended.then_some("the session ended; sign in again")
    }
}

fn port_suffix(p: u16) -> String {
    if p == 443 {
        String::new()
    } else {
        format!(":{p}")
    }
}

fn stage_name(s: &Stage) -> &'static str {
    match s {
        Stage::Issued => "issued",
        Stage::Claimed => "claimed",
        Stage::Pending => "pending",
        Stage::Allowed => "allowed",
        Stage::Denied => "denied",
        Stage::Expired => "expired",
    }
}

fn hex8() -> String {
    session::random32()[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// The WebAuthn user handle: one owner per host, so an authenticator keeps
/// one passkey for it and a new enrollment from the same one replaces it.
fn user_handle(rp_id: &str) -> Vec<u8> {
    webauthn::sha256(format!("worktrees web owner\n{rp_id}").as_bytes())[..16].to_vec()
}

/// Where the app's built frontend is: `--web-root`, else
/// `RIVERPUP_WEB_ROOT`, else none (the listener then says so).
pub fn web_root_from(flag: Option<&Path>) -> Option<PathBuf> {
    flag.map(Path::to_path_buf).or_else(|| worktrees_core::envname::var_os("RIVERPUP_WEB_ROOT").map(PathBuf::from)).filter(|p| p.join("index.html").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_administration_needs_a_step_up_and_daily_work_does_not() {
        for gated in ["set_codex_permissions", "update_cli", "mcp_install", "pair_begin", "device_set_scope", "remote_enable", "share_create", "set_pi_trust", "web_enroll", "web_disable", "web_passkey_remove"] {
            assert!(needs_stepup(gated), "{gated}");
        }
        for free in ["idea_send", "workspace_send", "workspace_turns", "ideas_list", "plan_read", "web_status", "remote_status", "list_workspace", "agent_send"] {
            assert!(!needs_stepup(free), "{free}");
        }
        // Every exempt name is a real console row, so the list cannot rot
        // into names that gate nothing.
        for name in STEPUP_EXEMPT {
            assert_eq!(dispatch::exposure(name), Some(Exposure::HostConsole), "{name}");
        }
    }

    /// A tailnet whose Serve mappings live in memory.
    struct Scripted {
        maps: Mutex<Vec<tailscale::Mapping>>,
    }

    impl Tailnet for Scripted {
        fn status(&self) -> Result<tailscale::Status, String> {
            Ok(tailscale::Status {
                backend: "Running".into(),
                dns_name: Some("host.tail0.ts.net".into()),
                ips: vec!["100.64.0.1".parse().unwrap()],
                tagged: true,
                cert_domains: vec!["host.tail0.ts.net".into()],
                logins: vec!["owner@example.com".into()],
            })
        }
        fn whois(&self, _: IpAddr) -> Result<Whois, String> {
            Ok(Whois { login: "owner@example.com".into(), node: "phone.tail0.ts.net".into(), tagged: false })
        }
        fn serve_status(&self) -> Result<Vec<tailscale::Mapping>, String> {
            Ok(self.maps.lock().unwrap().clone())
        }
        fn serve_on(&self, https_port: u16, target_port: u16) -> Result<(), String> {
            let mut m = self.maps.lock().unwrap();
            m.retain(|x| x.https_port != https_port);
            m.push(tailscale::Mapping { https_port, proxy: Some(format!("http://127.0.0.1:{target_port}")), public: false, other: false });
            Ok(())
        }
        fn serve_off(&self, https_port: u16) -> Result<(), String> {
            self.maps.lock().unwrap().retain(|x| x.https_port != https_port);
            Ok(())
        }
        fn funnel_on(&self, _: u16, _: u16) -> Result<(), String> {
            Err("web access never asks for this".into())
        }
        fn funnel_off(&self, _: u16) -> Result<(), String> {
            Err("web access never asks for this".into())
        }
    }

    fn mapped(t: &Scripted, https_port: u16) -> Option<String> {
        t.maps.lock().unwrap().iter().find(|m| m.https_port == https_port).and_then(|m| m.proxy.clone())
    }

    fn owner() -> String {
        "owner@example.com".into()
    }

    /// Web access over a scripted tailnet, in a config dir of its own.
    fn scratch(tag: &str) -> (PathBuf, tokio::runtime::Runtime, Arc<Scripted>, Arc<WebAccess>) {
        struct Quiet;
        impl worktrees_api::Host for Quiet {
            fn emit(&self, _: &str, _: Value) {}
        }
        let dir = std::env::temp_dir().join(format!("wt-web-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let ctx = Ctx::new(dir.clone(), Arc::new(Quiet));
        let (audit, _) = Audit::open(&dir, None, super::super::audit::Fleet::none());
        let t = Arc::new(Scripted { maps: Mutex::new(vec![]) });
        let w = WebAccess::new(dir.clone(), ctx, Arc::new(Clients::default()), audit, t.clone(), rt.handle().clone());
        (dir, rt, t, w)
    }

    /// One request to the listener as Serve proxies it: (the stream, its head).
    fn ask(port: u16, request: &str, headers: &str, body: &str) -> (std::net::TcpStream, String) {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        write!(
            s,
            "{request} HTTP/1.1\r\nHost: host.tail0.ts.net:8475\r\nOrigin: https://host.tail0.ts.net:8475\r\nX-Forwarded-For: 100.64.0.9\r\nContent-Length: {}\r\n{headers}\r\n{body}",
            body.len()
        )
        .unwrap();
        let (mut head, mut b) = (Vec::new(), [0u8; 1]);
        while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap() == 1 {
            head.push(b[0]);
        }
        (s, String::from_utf8(head).unwrap())
    }

    /// A page op with this session's cookie: (status, answer).
    fn op(port: u16, name: &str, cookie: &str) -> (u16, Value) {
        use std::io::Read;
        let (mut s, head) = ask(port, &format!("POST {}{name}", listener::API_PREFIX), &format!("Content-Type: application/json\r\nConnection: close\r\nCookie: {COOKIE}={cookie}\r\n"), "{}");
        let mut body = String::new();
        s.read_to_string(&mut body).unwrap();
        (head.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_str(&body).unwrap())
    }

    const UPGRADE: &str = "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n";

    #[test]
    fn sign_out_ends_the_session_on_the_host_and_its_open_socket() {
        use super::super::tests::{hello, prove, rpc};
        use tokio_tungstenite::tungstenite::protocol::{Role, WebSocket};
        let (dir, rt, _t, w) = scratch("signout");
        w.enable(owner(), Some(8475)).unwrap();
        let port = w.live.lock().unwrap().as_ref().unwrap().bound.port;
        let me = w.web.lock().unwrap().sign_in("pk1", now());
        let other = w.web.lock().unwrap().sign_in("pk1", now());
        let socket = |cookie: &str| ask(port, &format!("GET {}", listener::WS_PATH), &format!("{UPGRADE}Cookie: {COOKIE}={cookie}\r\n"), "");

        // Its passkey opens it for a while, and no other session.
        let fresh = |s: &session::SignedIn| conn::WebConn::fresh(&WebSock { access: Arc::downgrade(&w), session: s.id.clone() });
        assert!(!fresh(&me));
        w.web.lock().unwrap().step_up(&session::key_of(&me.cookie).unwrap(), now()).unwrap();
        assert!(fresh(&me) && !fresh(&other));

        // Signed in: the session answers, and its socket is served.
        let (code, s) = op(port, "session", &me.cookie);
        assert_eq!((code, s["id"].as_str()), (200, Some(me.id.as_str())), "{s}");
        let (stream, head) = socket(&me.cookie);
        assert!(head.starts_with("HTTP/1.1 101 "), "{head}");
        let mut ws = WebSocket::from_raw_socket(stream, Role::Client, None);
        let (cn, sn) = hello(&mut ws);
        prove(&mut ws, &me.token, &cn, &sn);
        let r = rpc(&mut ws, json!(1), "get_settings", json!({}));
        assert!(r.get("ok").is_some(), "{r}");

        assert_eq!(op(port, "signout", &me.cookie).0, 200);

        // The browser that kept its cookie, or its socket, has nothing left.
        assert_eq!(op(port, "session", &me.cookie), (401, json!({ "err": ERR_SIGNED_OUT })));
        let r = rpc(&mut ws, json!(2), "get_settings", json!({}));
        assert_eq!(r, json!({ "id": 2, "err": ERR_SIGNED_OUT }));
        let gate = WebSock { access: Arc::downgrade(&w), session: me.id.clone() };
        assert!(!conn::WebConn::fresh(&gate));
        assert!(conn::WebConn::gone(&gate).is_some(), "the socket's timer would leave it open");
        assert!(socket(&me.cookie).1.starts_with("HTTP/1.1 401 "), "a new socket was let in");
        assert_eq!(op(port, "session", &other.cookie).0, 200, "another browser was signed out too");
        w.disable().unwrap();
        drop(rt);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_port_another_program_listens_on_is_refused_and_ours_is_not() {
        let (dir, rt, t, w) = scratch("listening");
        // Tailscale maps nothing there, but a program has it.
        let stranger = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let taken = stranger.local_addr().unwrap().port();
        let e = w.enable(owner(), Some(taken)).unwrap_err();
        assert_eq!(e, tailscale::in_use(taken));
        assert!(e.contains("Tailscale itself") && e.contains("choose another port"), "{e}");
        assert_eq!(mapped(&t, taken), None);
        assert!(!w.saved().unwrap().on, "a refusal turned it on");

        // Nor is the status kept waiting while the port is asked about.
        let other = w.clone();
        let asking = std::thread::spawn(move || other.enable(owner(), Some(taken)).is_err());
        std::thread::sleep(Duration::from_millis(300));
        w.status_value();
        assert!(!asking.is_finished(), "the status waited for it");
        assert!(asking.join().unwrap());

        // Nor does a move there drop what serves.
        w.enable(owner(), Some(8476)).unwrap();
        let port = w.live.lock().unwrap().as_ref().unwrap().bound.port;
        assert!(w.enable(owner(), Some(taken)).is_err());
        assert_eq!(mapped(&t, 8476), Some(format!("http://127.0.0.1:{port}")));

        // A mapping that is ours stands, whoever answers on its port: with
        // Serve up, that is tailscaled.
        t.serve_on(taken, port).unwrap();
        w.enable(owner(), Some(taken)).unwrap();
        // So does the port our own listener holds, on loopback alone.
        w.enable(owner(), Some(port)).unwrap();
        assert_eq!(mapped(&t, port), Some(format!("http://127.0.0.1:{port}")));
        w.disable().unwrap();
        drop(rt);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_port_change_keeps_what_serves_and_off_still_unmaps_it() {
        let (dir, rt, t, w) = scratch("ports");

        w.enable(owner(), Some(8471)).unwrap();
        let port = w.live.lock().unwrap().as_ref().unwrap().bound.port;
        let ours = format!("http://127.0.0.1:{port}");
        assert_eq!(mapped(&t, 8471).as_deref(), Some(ours.as_str()));

        // 8472 belongs to someone else: refused, and nothing that served moved.
        t.maps.lock().unwrap().push(tailscale::Mapping { https_port: 8472, proxy: Some("http://127.0.0.1:9".into()), public: false, other: false });
        let e = w.enable(owner(), Some(8472)).unwrap_err();
        assert!(e.contains("8472"), "{e}");
        assert_eq!(w.live.lock().unwrap().as_ref().map(|l| (l.bound.port, l.https_port)), Some((port, 8471)), "the running listener was dropped");
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "the listener stopped accepting");
        assert_eq!(mapped(&t, 8471).as_deref(), Some(ours.as_str()));
        assert_eq!(mapped(&t, 8472).as_deref(), Some("http://127.0.0.1:9"), "someone else's mapping was touched");
        assert_eq!(file::read(&dir).unwrap().unwrap().https_port, 8471);

        // Nor a port the internet reaches, though it maps to us.
        t.maps.lock().unwrap().push(tailscale::Mapping { https_port: 8474, proxy: Some(ours.clone()), public: true, other: false });
        assert!(w.enable(owner(), Some(8474)).unwrap_err().contains("public"));
        assert_eq!(file::read(&dir).unwrap().unwrap().https_port, 8471);

        // Off removes our mapping, and only ours.
        w.disable().unwrap();
        assert_eq!(mapped(&t, 8471), None, "off left Serve mapped to a dead port");
        assert_eq!(mapped(&t, 8472).as_deref(), Some("http://127.0.0.1:9"));

        // A move to a free port takes the old port's mapping with it.
        w.enable(owner(), Some(8471)).unwrap();
        w.enable(owner(), Some(8473)).unwrap();
        let port = w.live.lock().unwrap().as_ref().unwrap().bound.port;
        assert_eq!(mapped(&t, 8473), Some(format!("http://127.0.0.1:{port}")));
        assert_eq!(mapped(&t, 8471), None, "the old port's mapping stayed");
        // The agents' chat link follows it, and goes when web access does.
        assert_eq!(crate::weblink::base(&dir).as_deref(), Some("https://host.tail0.ts.net:8473/"));
        w.disable().unwrap();
        assert_eq!(crate::weblink::base(&dir), None, "a link to a page nobody serves");
        drop(rt);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
