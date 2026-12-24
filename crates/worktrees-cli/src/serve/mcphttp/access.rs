//! The endpoint's switch (`docs/proposals/remote-mcp.md` §4, §7): off unless
//! `serve-mcp.json` says on, which only a console act writes.
//!
//! - The listener is on 127.0.0.1; Tailscale answers for it on one HTTPS port:
//!   to the tailnet alone ([`Reach::Tailnet`]), or to the internet
//!   ([`Reach::Public`], Tailscale Funnel), which is said by name each time.
//! - **A port is one thing's.** One that maps anything else is refused and left
//!   alone, the web UI's own among them.
//! - **What the owner takes away by hand stays away.** While it serves, every
//!   [`CHECK`] the mapping must be ours and reach no further than was said;
//!   one that is gone or changed turns the endpoint off, and says so.
//! - Off keeps the clients, and takes their addresses off the message bus, so
//!   their lanes report to `(main)` until it is on again.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use worktrees_api::log::{info, warn};
use worktrees_core::authz::{Capability, Caps, DeviceId, Grant, Projects};
use worktrees_core::registry;

use super::super::web::tailscale::{self, Mapping, PortUse, Tailnet};
use super::door::{words, Front};
use super::oauth::Offer;
use super::{book, http, Host};

pub const FILE: &str = "serve-mcp.json";
const VERSION: u32 = 1;
const CHECK: Duration = Duration::from_secs(30);
/// The ports Tailscale Funnel can answer on.
pub const PUBLIC_PORTS: [u16; 3] = [443, 8443, 10000];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    Tailnet,
    Public,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    version: u32,
    on: bool,
    reach: Reach,
    /// The loopback port, kept so the mapping stays right over a restart.
    port: u16,
    https_port: u16,
}

impl Saved {
    fn off() -> Saved {
        Saved { version: VERSION, on: false, reach: Reach::Tailnet, port: 0, https_port: 443 }
    }
}

fn read(dir: &Path) -> Result<Saved, String> {
    let p = dir.join(FILE);
    let said = |e: String| format!("{}: {e}", p.display());
    match std::fs::symlink_metadata(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Saved::off()),
        Err(e) => return Err(said(e.to_string())),
        Ok(m) if !m.file_type().is_file() => return Err(said("not a regular file".into())),
        Ok(_) => {}
    }
    let s: Saved = serde_json::from_slice(&std::fs::read(&p).map_err(|e| said(e.to_string()))?).map_err(|e| said(e.to_string()))?;
    if s.version != VERSION {
        return Err(said(format!("version {} (this build reads {VERSION})", s.version)));
    }
    port_ok(s.reach, s.https_port).map_err(said)?;
    Ok(s)
}

fn write(dir: &Path, s: &Saved) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join(FILE);
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())? + "\n";
    worktrees_core::fsx::write_atomic(&p, json.as_bytes(), Some(std::fs::Permissions::from_mode(0o600))).map_err(|e| format!("{}: {e}", p.display()))
}

fn port_ok(reach: Reach, port: u16) -> Result<(), String> {
    if port == 0 || (reach == Reach::Public && !PUBLIC_PORTS.contains(&port)) {
        return Err(format!("HTTPS port {port}: a public address is on 443, 8443 or 10000"));
    }
    Ok(())
}

struct Live {
    bound: http::Bound,
    front: Front,
    reach: Reach,
}

pub struct McpAccess {
    dir: PathBuf,
    host: Arc<Host>,
    tailnet: Arc<dyn Tailnet>,
    rt: tokio::runtime::Handle,
    /// The console's acts and the watch, one at a time.
    act: Mutex<()>,
    live: Mutex<Option<Live>>,
    error: Mutex<Option<String>>,
}

/// Whose `port` is, for a listener on `target` that is to reach `reach`.
fn port_use(maps: &[Mapping], port: u16, target: u16, reach: Reach) -> PortUse {
    match tailscale::port_use(maps, port, target) {
        PortUse::Ours if maps.iter().any(|m| m.https_port == port && m.public != (reach == Reach::Public)) => PortUse::Taken(format!("HTTPS port {port} reaches further or less far than was asked")),
        u => u,
    }
}

impl McpAccess {
    pub fn new(dir: PathBuf, host: Arc<Host>, tailnet: Arc<dyn Tailnet>, rt: tokio::runtime::Handle) -> Arc<McpAccess> {
        Arc::new(McpAccess { dir, host, tailnet, rt, act: Mutex::new(()), live: Mutex::new(None), error: Mutex::new(None) })
    }

    /// Serve again if the file says on, and keep checking.
    pub fn boot(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        self.rt.spawn(async move {
            loop {
                let Some(a) = me.upgrade() else { return };
                let _ = tokio::task::spawn_blocking(move || a.check()).await;
                tokio::time::sleep(CHECK).await;
            }
        });
    }

    pub(super) fn check(self: &Arc<Self>) {
        let _act = self.act.lock().unwrap();
        let at = self.live.lock().unwrap().as_ref().map(|l| (l.front.port, l.bound.port, l.reach));
        let Some((port, target, reach)) = at else {
            match read(&self.dir) {
                Ok(s) if s.on => {
                    if let Err(e) = self.start(s.reach, s.https_port) {
                        self.say(e);
                    }
                }
                Ok(_) => {}
                Err(e) => self.say(e),
            }
            return;
        };
        // tailscale not answering is not an answer: what it mapped stands.
        let Ok(maps) = self.tailnet.serve_status() else { return };
        let why = match port_use(&maps, port, target, reach) {
            PortUse::Ours => return,
            PortUse::Free => format!("the mapping of HTTPS port {port} was taken away"),
            PortUse::Taken(why) => why,
        };
        if let Err(e) = self.stop(true) {
            warn(&format!("serve: remote MCP: {e}"));
        }
        self.host.audit.mcp("off", json!({ "why": why }));
        self.say(format!("turned off: {why}. Turn it on again if that was not you"));
    }

    fn say(&self, e: String) {
        let mut at = self.error.lock().unwrap();
        if at.as_deref() != Some(e.as_str()) {
            warn(&format!("serve: remote MCP is not serving: {e}"));
        }
        *at = Some(e);
    }

    fn start(self: &Arc<Self>, reach: Reach, https_port: u16) -> Result<(), String> {
        port_ok(reach, https_port)?;
        if let Some(e) = self.host.book.error() {
            return Err(e);
        }
        let saved = read(&self.dir)?;
        let st = self.tailnet.status()?;
        if !st.running() {
            return Err("Tailscale is not connected here".into());
        }
        let name = st.https_name().ok_or("this tailnet has no HTTPS certificates for this host (turn on MagicDNS and HTTPS in the tailnet's DNS settings)")?.to_string();
        // One listener at a time: a change is off, then on.
        self.stop(false)?;
        let bound = http::bind(self.host.clone(), saved.port, &self.rt).or_else(|e| if saved.port != 0 { http::bind(self.host.clone(), 0, &self.rt) } else { Err(e) })?;
        let maps = self.tailnet.serve_status()?;
        let mut free = port_use(&maps, https_port, bound.port, reach);
        // Left by an earlier serve of this file's, which could not clean up.
        if matches!(free, PortUse::Taken(_)) && saved.on && saved.port != 0 && saved.https_port == https_port && tailscale::port_use(&maps, https_port, saved.port) == PortUse::Ours {
            self.unmap(https_port, saved.reach)?;
            free = PortUse::Free;
        }
        match free {
            PortUse::Ours => {}
            PortUse::Taken(why) => return Err(format!("{why}. Nothing was changed; free the port, or choose another")),
            PortUse::Free => {
                let map = || if reach == Reach::Public { self.tailnet.funnel_on(https_port, bound.port) } else { self.tailnet.serve_on(https_port, bound.port) };
                let did = map();
                // Funnel may be refused by the tailnet's policy, or run out of
                // time, and still map.
                let now = self.tailnet.serve_status()?;
                if did.is_err() || port_use(&now, https_port, bound.port, reach) != PortUse::Ours {
                    if tailscale::port_use(&now, https_port, bound.port) == PortUse::Ours {
                        self.unmap(https_port, reach)?;
                    }
                    did?;
                    return Err("Tailscale did not map it as asked (is Funnel allowed for this computer in the tailnet's policy?)".into());
                }
            }
        }
        if let Err(e) = write(&self.dir, &Saved { version: VERSION, on: true, reach, port: bound.port, https_port }) {
            let _ = self.unmap(https_port, reach);
            return Err(e);
        }
        let front = Front { name, port: https_port };
        self.host.set_front(Some(front.clone()));
        self.host.on_the_bus(true);
        info(&format!("serve: remote MCP serving {}{} → 127.0.0.1:{} ({reach:?})", front.base(), http::PATH, bound.port));
        self.host.audit.mcp("serving", json!({ "url": format!("{}{}", front.base(), http::PATH), "reach": reach, "port": bound.port }));
        *self.live.lock().unwrap() = Some(Live { bound, front, reach });
        *self.error.lock().unwrap() = None;
        Ok(())
    }

    fn unmap(&self, port: u16, reach: Reach) -> Result<(), String> {
        if reach == Reach::Public { self.tailnet.funnel_off(port) } else { self.tailnet.serve_off(port) }
    }

    /// Stop serving, and take down the mapping if it is ours. `persist`: the
    /// file says off too.
    fn stop(&self, persist: bool) -> Result<(), String> {
        self.host.desk.shut();
        self.host.set_front(None);
        if let Some(l) = self.live.lock().unwrap().take() {
            let ours = self.tailnet.serve_status().map(|m| tailscale::port_use(&m, l.front.port, l.bound.port) == PortUse::Ours);
            if ours != Ok(false) {
                if let Err(e) = self.unmap(l.front.port, l.reach) {
                    warn(&format!("serve: remote MCP: removing Tailscale's mapping of port {}: {e}", l.front.port));
                }
            }
            l.bound.close();
        }
        if persist {
            let s = read(&self.dir).unwrap_or_else(|_| Saved::off());
            write(&self.dir, &Saved { on: false, ..s })?;
            self.host.on_the_bus(false);
        }
        Ok(())
    }

    /// At serve's exit: the address answers nothing until the next serve maps
    /// it again. Lanes still report to its clients, who read it then.
    pub fn shutdown(&self) {
        let _act = self.act.lock().unwrap();
        let _ = self.stop(false);
    }

    // ── console rows ─────────────────────────────────────────────────────────

    pub fn enable(self: &Arc<Self>, reach: Reach, https_port: Option<u16>) -> Result<Value, String> {
        {
            let _act = self.act.lock().unwrap();
            let port = https_port.unwrap_or(read(&self.dir)?.https_port);
            let was = self.live.lock().unwrap().as_ref().map(|l| (l.reach, l.front.port));
            if let Err(e) = self.start(reach, port) {
                // As it was: a refused change is no change.
                let stopped = self.live.lock().unwrap().is_none();
                if let (Some((r, p)), true) = (was, stopped) {
                    self.start(r, p).map_err(|b| format!("{e}; and it could not go back to how it was: {b}"))?;
                    return Err(e);
                }
                *self.error.lock().unwrap() = Some(e.clone());
                return Err(e);
            }
        }
        Ok(self.status_value())
    }

    pub fn disable(&self) -> Result<Value, String> {
        {
            let _act = self.act.lock().unwrap();
            self.stop(true)?;
            *self.error.lock().unwrap() = None;
            info("serve: remote MCP off");
            self.host.audit.mcp("off", json!({}));
        }
        Ok(self.status_value())
    }

    /// Open the door to one client: a new one, or `client` again.
    pub fn connect(&self, name: Option<String>, client: Option<String>, can: Vec<Capability>, projects: Option<Vec<String>>, removes: bool) -> Result<Value, String> {
        let front = self.live.lock().unwrap().as_ref().map(|l| l.front.clone()).ok_or("remote MCP is not on")?;
        if self.host.keys.credentials(&front.name)?.is_empty() {
            return Err("no passkey is enrolled for this computer yet: turn on web access and add one, for you to approve the client with".into());
        }
        let row = match &client {
            Some(id) => Some(self.host.book.list().into_iter().find(|r| r.id.as_str() == id).ok_or("no such client")?),
            None => None,
        };
        let name = name.or(row.as_ref().map(|r| r.name.clone())).unwrap_or_default();
        let name = name.trim().to_string();
        if name.is_empty() || name.len() > 60 || name.chars().any(|c| c.is_control() || worktrees_core::harness::invisible(c)) {
            return Err("a client needs a name of 1 to 60 characters".into());
        }
        if let Some(c) = can.iter().find(|c| !book::APPROVED.contains(c)) {
            return Err(format!("{c:?} is not something a client may be let do"));
        }
        if !can.contains(&Capability::Read) {
            return Err("a client must at least be let see".into());
        }
        let projects = match projects {
            None => Projects::All,
            Some(asked) => {
                let reg = registry::read_lenient_at(&self.host.registry_file);
                let roots = asked.iter().map(|p| reg.projects.iter().find(|e| e.root == *p || e.name == *p).map(|e| e.root.clone()).ok_or_else(|| format!("no project {p}"))).collect::<Result<Vec<String>, String>>()?;
                if roots.is_empty() {
                    return Err("choose at least one project".into());
                }
                Projects::only(roots)
            }
        };
        let offer = Offer { name, id: client.map(DeviceId::new), grant: Grant { capabilities: Caps::of(&can), projects }, removes };
        self.host.audit.mcp("door_open", json!({ "name": offer.name, "client": offer.id.as_ref().map(DeviceId::as_str), "grant": offer.grant, "removes": removes }));
        self.host.desk.open(offer, Instant::now());
        Ok(self.status_value())
    }

    pub fn connect_cancel(&self) -> Value {
        self.host.desk.shut();
        self.status_value()
    }

    pub fn client_remove(&self, id: String) -> Result<Value, String> {
        self.host.disconnect(&DeviceId::new(id))?;
        Ok(self.status_value())
    }

    pub fn status_value(&self) -> Value {
        let saved = read(&self.dir);
        let live = self.live.lock().unwrap();
        let door = self.host.desk.door(Instant::now()).map(|(o, left)| json!({ "name": o.name, "client": o.id.as_ref().map(DeviceId::as_str), "ends_in": left, "words": words(&o) }));
        let clients: Vec<Value> = self
            .host
            .book
            .list()
            .into_iter()
            .map(|r| {
                let o = Offer { name: r.name.clone(), id: None, grant: r.grant.clone(), removes: r.removes };
                json!({
                    "id": r.id.as_str(), "name": r.name, "address": r.address.text(), "can": r.grant.capabilities, "projects": r.grant.projects,
                    "removes": r.removes, "words": words(&o), "approved_at": r.approved_at, "last_used": r.last_used, "signed_in": r.signed_in,
                })
            })
            .collect();
        json!({
            "on": saved.as_ref().is_ok_and(|s| s.on),
            "serving": live.is_some(),
            "url": live.as_ref().map(|l| format!("{}{}", l.front.base(), http::PATH)),
            "reach": live.as_ref().map(|l| l.reach).or(saved.as_ref().ok().map(|s| s.reach)),
            "https_port": saved.as_ref().map(|s| s.https_port).unwrap_or(443),
            "error": saved.err().or_else(|| self.host.book.error()).or_else(|| self.error.lock().unwrap().clone()),
            "door": door,
            "clients": clients,
        })
    }
}
