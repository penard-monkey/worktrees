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
//! - **What a crash left is cleaned up**, on or off: `serve-mcp-mapping.json`
//!   says which mapping is this serve's own, written before Tailscale is asked
//!   for it and cleared once it is gone. One that no longer is that mapping,
//!   to the port, is somebody else's and is left alone.
//! - Off keeps the clients, and takes their addresses off the message bus, so
//!   their lanes report to `(main)` until it is on again.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::ops::RangeInclusive;
use std::time::Duration;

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
/// Beside it and not in it: an earlier build refuses a file with a new key.
pub const MAPPING: &str = "serve-mcp-mapping.json";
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

/// The mapping Tailscale was asked for and has not been seen without since.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Mapped {
    https_port: u16,
    port: u16,
}

#[derive(Serialize, Deserialize)]
struct MappingFile {
    version: u32,
    mapped: Option<Mapped>,
}

fn note(dir: &Path, mapped: Option<Mapped>) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join(MAPPING);
    let json = serde_json::to_string(&MappingFile { version: VERSION, mapped }).map_err(|e| e.to_string())? + "\n";
    worktrees_core::fsx::write_atomic(&p, json.as_bytes(), Some(std::fs::Permissions::from_mode(0o600))).map_err(|e| format!("{}: {e}", p.display()))
}

/// What `note` said last. Where that cannot be read, where an earlier build
/// served since, or before there was a record, what the switch says while it is
/// on: it holds its ports only once they were mapped. Either way only a
/// mapping that leads from the one port to the other is ever taken for ours.
fn mapped(dir: &Path) -> Option<Mapped> {
    let switch = || read(dir).ok().filter(|s| s.on && s.port != 0).map(|s| Mapped { https_port: s.https_port, port: s.port });
    let p = dir.join(MAPPING);
    match std::fs::symlink_metadata(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => switch(),
        Ok(m) if m.file_type().is_file() => {
            let f = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<MappingFile>(&b).ok()).filter(|f| f.version == VERSION);
            let Some(f) = f else { return switch() };
            // This build never writes the switch as on after it clears the
            // record.
            let since = || std::fs::metadata(dir.join(FILE)).and_then(|s| s.modified()).ok() > m.modified().ok();
            f.mapped.or_else(|| since().then(switch).flatten())
        }
        _ => switch(),
    }
}

fn port_ok(reach: Reach, port: u16) -> Result<(), String> {
    if port == 0 || (reach == Reach::Public && !PUBLIC_PORTS.contains(&port)) {
        return Err(format!("HTTPS port {port}: a public address is on 443, 8443 or 10000"));
    }
    Ok(())
}

/// Where the listener is on loopback: below the ranges macOS and Linux hand
/// ports out of by default, so no program lands there by chance.
pub const PORTS: RangeInclusive<u16> = 18800..=18899;
/// At serve's exit, how long a mapping that did not go at once is asked for
/// again, and how often.
const UNMAP_FOR: Duration = Duration::from_secs(2);
const UNMAP_WAIT: Duration = Duration::from_millis(400);

struct Live {
    bound: http::Bound,
    front: Front,
    reach: Reach,
}

/// A mapping that is not seen gone yet, and its listener: bound, answering
/// nobody. `None` where the port could not be had again.
struct Owed {
    m: Mapped,
    bound: Option<http::Bound>,
}

pub struct McpAccess {
    dir: PathBuf,
    host: Arc<Host>,
    tailnet: Arc<dyn Tailnet>,
    rt: tokio::runtime::Handle,
    /// The console's acts and the watch, one at a time.
    act: Mutex<()>,
    live: Mutex<Option<Live>>,
    owed: Mutex<Option<Owed>>,
    ports: RangeInclusive<u16>,
    error: Mutex<Option<String>>,
}

fn taken(why: String) -> String {
    format!("{why}. Nothing was changed; free the port, or choose another")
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
        Self::on_ports(dir, host, tailnet, rt, PORTS)
    }

    /// `new`, listening on one of `ports`: two tests share none.
    pub(super) fn on_ports(dir: PathBuf, host: Arc<Host>, tailnet: Arc<dyn Tailnet>, rt: tokio::runtime::Handle, ports: RangeInclusive<u16>) -> Arc<McpAccess> {
        Arc::new(McpAccess { dir, host, tailnet, rt, act: Mutex::new(()), live: Mutex::new(None), owed: Mutex::new(None), ports, error: Mutex::new(None) })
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
        // The log hears of a sign-in that ran out, with Settings shut too.
        self.host.waiting();
        self.host.prune_removals();
        self.host.waiting();
        let at = self.live.lock().unwrap().as_ref().map(|l| (l.front.port, l.bound.port, l.reach));
        let Some((port, target, reach)) = at else {
            match read(&self.dir) {
                Ok(s) if s.on => {
                    if let Err(e) = self.start(s.reach, s.https_port) {
                        self.say(e);
                    }
                }
                Ok(_) => match self.sweep() {
                    // It was what the owner was told was left.
                    Ok(true) => *self.error.lock().unwrap() = None,
                    Ok(false) => {}
                    Err(e) => self.say(e),
                },
                Err(e) => {
                    self.say(e);
                    if let Err(e) = self.sweep() {
                        warn(&format!("serve: remote MCP: {e}"));
                    }
                }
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
        let r = self.start_or_leave(reach, https_port);
        // Whatever it got as far as, and whatever an earlier serve left:
        // nothing of ours stays mapped with nobody behind it.
        if r.is_err() {
            if let Err(e) = self.sweep() {
                warn(&format!("serve: remote MCP: {e}"));
            }
        }
        r
    }

    /// Take down the mapping that is owed, or that an earlier serve left, if
    /// it still is that one. Whether there was one.
    ///
    /// Until it is seen gone its loopback port is held and answers nobody, so
    /// no other program can come to stand behind the address.
    fn sweep(&self) -> Result<bool, String> {
        if self.live.lock().unwrap().is_some() {
            return Ok(false);
        }
        let mut owed = self.owed.lock().unwrap();
        // What this serve knows it made, before what the record says.
        let Some(m) = owed.as_ref().map(|o| o.m).or_else(|| mapped(&self.dir)) else { return Ok(false) };
        let bound = owed.take().and_then(|o| o.bound).or_else(|| http::bind(self.host.clone(), m.port, true, &self.rt).ok());
        if let Some(b) = &bound {
            b.refuse();
        }
        *owed = Some(Owed { m, bound });
        // For the next serve, if this one does not get to it. The switch, which
        // may be the only record there was, may say off next.
        if let Err(e) = note(&self.dir, Some(m)) {
            warn(&format!("serve: remote MCP: {e}"));
        }
        self.take_down(m)?;
        note(&self.dir, None)?;
        if let Some(b) = owed.take().and_then(|o| o.bound) {
            b.close();
        }
        Ok(true)
    }

    /// `m` is not there any more: gone already, another's by now, or taken
    /// down here and seen gone.
    fn take_down(&self, m: Mapped) -> Result<(), String> {
        let ours = |maps: &[Mapping]| tailscale::port_use(maps, m.https_port, m.port) == PortUse::Ours;
        let at = m.https_port;
        let look = || self.tailnet.serve_status().map_err(|e| format!("could not check whether HTTPS port {at} still leads here: {e}"));
        let maps = look()?;
        if !ours(&maps) {
            return Ok(());
        }
        self.unmap(&maps, at).map_err(|e| format!("HTTPS port {at} still leads here, and could not be taken down: {e}"))?;
        if ours(&look()?) {
            return Err(format!("HTTPS port {at} still leads here: Tailscale said it was removed and still lists it"));
        }
        info(&format!("serve: remote MCP: removed its mapping of HTTPS port {}", m.https_port));
        self.host.audit.mcp("mapping_removed", json!({ "https_port": m.https_port, "port": m.port }));
        Ok(())
    }

    fn start_or_leave(self: &Arc<Self>, reach: Reach, https_port: u16) -> Result<(), String> {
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
        self.host.end_orphans()?;
        self.free_for_us(https_port)?;
        // One listener at a time: a change is off, then on.
        self.stop(false)?;
        self.sweep()?;
        let bound = self.bind(saved.port)?;
        let port = bound.port;
        match self.map(reach, https_port, &bound, name) {
            Ok(front) => {
                *self.live.lock().unwrap() = Some(Live { bound, front, reach });
                *self.error.lock().unwrap() = None;
                Ok(())
            }
            Err(e) => {
                // `start` sweeps: held until what it mapped is gone.
                bound.refuse();
                *self.owed.lock().unwrap() = Some(Owed { m: Mapped { https_port, port }, bound: Some(bound) });
                Err(e)
            }
        }
    }

    /// Nobody but us has `https_port`. Asked while what serves still serves,
    /// so a port that is refused changes nothing.
    fn free_for_us(&self, https_port: u16) -> Result<(), String> {
        let maps = self.tailnet.serve_status()?;
        let live = self.live.lock().unwrap().as_ref().map(|l| Mapped { https_port: l.front.port, port: l.bound.port });
        let own = live.or_else(|| self.owed.lock().unwrap().as_ref().map(|o| o.m)).or_else(|| mapped(&self.dir));
        if own.is_some_and(|m| m.https_port == https_port && tailscale::port_use(&maps, https_port, m.port) == PortUse::Ours) {
            return Ok(());
        }
        match tailscale::port_use(&maps, https_port, 0) {
            PortUse::Taken(why) => Err(taken(why)),
            // As web access asks it; our own listener is no stranger.
            _ if own.is_none_or(|m| m.port != https_port) && self.tailnet.listening(https_port) => Err(tailscale::in_use(https_port)),
            _ => Ok(()),
        }
    }

    /// The loopback port: the one it had, or the first free of our own. Never
    /// one the OS hands out to whoever asks, which could be somebody else's
    /// by the time a mapping is made to it again.
    fn bind(&self, had: u16) -> Result<http::Bound, String> {
        let first = Some(had).filter(|p| self.ports.contains(p));
        first
            .into_iter()
            .chain(self.ports.clone().filter(|p| Some(*p) != first))
            .find_map(|p| http::bind(self.host.clone(), p, Some(p) == first, &self.rt).ok())
            .ok_or_else(|| format!("every port of 127.0.0.1 from {} to {} is in use", self.ports.start(), self.ports.end()))
    }

    /// Map the address to `bound`, and remember it.
    fn map(&self, reach: Reach, https_port: u16, bound: &http::Bound, name: String) -> Result<Front, String> {
        let maps = self.tailnet.serve_status()?;
        let ours = Mapped { https_port, port: bound.port };
        match port_use(&maps, https_port, bound.port, reach) {
            PortUse::Ours => note(&self.dir, Some(ours))?,
            PortUse::Taken(why) => return Err(taken(why)),
            PortUse::Free => {
                note(&self.dir, Some(ours))?;
                let map = || if reach == Reach::Public { self.tailnet.funnel_on(https_port, bound.port) } else { self.tailnet.serve_on(https_port, bound.port) };
                let did = map();
                // Funnel may be refused by the tailnet's policy, or run out of
                // time, and still map.
                let now = self.tailnet.serve_status()?;
                if did.is_err() || port_use(&now, https_port, bound.port, reach) != PortUse::Ours {
                    did?;
                    return Err("Tailscale did not map it as asked (is Funnel allowed for this computer in the tailnet's policy?)".into());
                }
            }
        }
        write(&self.dir, &Saved { version: VERSION, on: true, reach, port: bound.port, https_port })?;
        let front = Front { name, port: https_port };
        self.host.set_front(Some(front.clone()));
        self.host.on_the_bus(true);
        self.host.shut_removals(false);
        info(&format!("serve: remote MCP serving {}{} → 127.0.0.1:{} ({reach:?})", front.base(), http::PATH, bound.port));
        self.host.audit.mcp("serving", json!({ "url": format!("{}{}", front.base(), http::PATH), "reach": reach, "port": bound.port }));
        Ok(front)
    }

    /// Take `port`'s mapping down, as it is in `maps`.
    fn unmap(&self, maps: &[Mapping], port: u16) -> Result<(), String> {
        if maps.iter().any(|m| m.https_port == port && m.public) { self.tailnet.funnel_off(port) } else { self.tailnet.serve_off(port) }
    }

    /// Stop serving, and take down the mapping if it is ours. `persist`: the
    /// file says off too.
    fn stop(&self, persist: bool) -> Result<(), String> {
        self.host.shut("Remote MCP was turned off");
        self.host.drop_removals("Remote MCP was turned off");
        self.host.set_front(None);
        if let Some(l) = self.live.lock().unwrap().take() {
            l.bound.refuse();
            let m = Mapped { https_port: l.front.port, port: l.bound.port };
            *self.owed.lock().unwrap() = Some(Owed { m, bound: Some(l.bound) });
        }
        // One that cannot be taken down now stays in the record, and is tried
        // again while this is off (`check`) or at the next start.
        if let Err(e) = self.sweep() {
            self.say(e);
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
        // The port goes with this process, so it is worth asking again. What
        // is left then is in the record, for the next serve.
        let from = std::time::Instant::now();
        while self.owed.lock().unwrap().is_some() && from.elapsed() < UNMAP_FOR {
            std::thread::sleep(UNMAP_WAIT);
            if let Err(e) = self.sweep() {
                self.say(e);
            }
        }
    }

    // ── console rows ─────────────────────────────────────────────────────────

    pub fn enable(self: &Arc<Self>, reach: Reach, https_port: Option<u16>) -> Result<Value, String> {
        {
            let _act = self.act.lock().unwrap();
            let port = https_port.unwrap_or(read(&self.dir)?.https_port);
            let was = self.live.lock().unwrap().as_ref().map(|l| (l.reach, l.front.port));
            if let Err(e) = self.start(reach, port) {
                // As it was: a refused change is no change.
                if self.live.lock().unwrap().is_none() {
                    match was {
                        Some((r, p)) => self.start(r, p).map_err(|b| format!("{e}; and it could not go back to how it was: {b}"))?,
                        None => *self.error.lock().unwrap() = Some(e.clone()),
                    }
                }
                return Err(e);
            }
        }
        Ok(self.status_value())
    }

    pub fn disable(&self) -> Result<Value, String> {
        {
            let _act = self.act.lock().unwrap();
            *self.error.lock().unwrap() = None;
            self.stop(true)?;
            info("serve: remote MCP off");
            self.host.audit.mcp("off", json!({}));
        }
        Ok(self.status_value())
    }

    /// Open the door to one client: a new one, or `client` again.
    ///
    /// What is taken from a client goes now, on or off, with no passkey; the
    /// door opens for what it is given more, or to sign it in again.
    pub fn connect(&self, name: Option<String>, client: Option<String>, can: Vec<Capability>, projects: Option<Vec<String>>, removes: bool) -> Result<Value, String> {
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
                // One it has that is a project no longer: no reason to refuse
                // taking something else away.
                let had = |p: &String| row.as_ref().filter(|r| matches!(&r.grant.projects, Projects::Only(set) if set.contains(p))).map(|_| p.clone());
                let roots = asked.iter().map(|p| reg.projects.iter().find(|e| e.root == *p || e.name == *p).map(|e| e.root.clone()).or_else(|| had(p)).ok_or_else(|| format!("no project {p}"))).collect::<Result<Vec<String>, String>>()?;
                if roots.is_empty() {
                    return Err("choose at least one project".into());
                }
                Projects::only(roots)
            }
        };
        let grant = Grant { capabilities: Caps::of(&can), projects };
        if let Some(r) = &row {
            let less = r.grant.intersect(&grant) != r.grant || (r.removes && !removes);
            let more = !grant.capabilities.within(r.grant.capabilities) || !grant.projects.within(&r.grant.projects) || (removes && !r.removes);
            // An error is no change at all, so it is known first whether the
            // door this needs can open. One that only takes needs none.
            let only_less = less && !more && name == r.name;
            let front = self.door_can_open();
            if front.is_err() && !only_less {
                return Err(front.unwrap_err());
            }
            self.host.narrow(&r.id, &grant, removes)?;
            if only_less && (r.signed_in || front.is_err()) {
                return Ok(self.status_value());
            }
        } else {
            self.door_can_open()?;
        }
        let offer = Offer { name, id: client.map(DeviceId::new), grant, removes };
        self.host.audit.mcp("door_open", json!({ "name": offer.name, "client": offer.id.as_ref().map(DeviceId::as_str), "grant": offer.grant, "removes": removes }));
        self.host.desk.open(offer, super::clock::Moment::now());
        Ok(self.status_value())
    }

    fn door_can_open(&self) -> Result<(), String> {
        let name = self.live.lock().unwrap().as_ref().map(|l| l.front.name.clone()).ok_or("remote MCP is not on")?;
        if self.host.keys.credentials(&name)?.is_empty() {
            return Err("no passkey is enrolled for this computer yet: turn on web access and add one, for you to approve the client with".into());
        }
        Ok(())
    }

    pub fn connect_cancel(&self) -> Value {
        self.host.shut("it was cancelled in Settings");
        self.status_value()
    }

    /// The owner's answer to a removal an app asked for. No tool and no
    /// command calls it.
    pub fn removal_decide(&self, id: String, seen: String, yes: bool) -> Result<Value, String> {
        self.host.removal_decide(&id, &seen, yes)?;
        Ok(self.status_value())
    }

    pub fn client_remove(&self, id: String) -> Result<Value, String> {
        self.host.disconnect(&DeviceId::new(id))?;
        Ok(self.status_value())
    }

    /// The owner lets an app ask again about what they kept.
    pub fn removal_unkeep(&self, id: String) -> Result<Value, String> {
        self.host.removal_unkeep(&id)?;
        Ok(self.status_value())
    }

    /// The owner saw that it is in.
    pub fn client_seen(&self, id: String) -> Result<Value, String> {
        self.host.book.seen(&DeviceId::new(id))?;
        self.host.ctx.emit(super::removals::EVENT, Value::Null);
        Ok(self.status_value())
    }

    pub fn clients_remove_all(&self) -> Result<Value, String> {
        self.host.disconnect_all()?;
        Ok(self.status_value())
    }

    /// The state, for who may not be told a code now: a browser whose passkey
    /// was not used in the last minutes. Each says only that it waits.
    pub fn status_without_codes(&self) -> Value {
        let mut v = self.status_value();
        for w in v["waiting"].as_array_mut().into_iter().flatten() {
            w["code"] = Value::Null;
        }
        v
    }

    pub fn status_value(&self) -> Value {
        let saved = read(&self.dir);
        let live = self.live.lock().unwrap();
        let door = self.host.desk.door(super::clock::Moment::now()).map(|(o, left)| json!({ "name": o.name, "client": o.id.as_ref().map(DeviceId::as_str), "ends_in": left, "words": words(&o) }));
        let clients: Vec<Value> = self
            .host
            .book
            .list()
            .into_iter()
            .map(|r| {
                let o = Offer { name: r.name.clone(), id: None, grant: r.grant.clone(), removes: r.removes };
                json!({
                    "id": r.id.as_str(), "name": r.name, "address": r.address.text(), "can": r.grant.capabilities, "projects": r.grant.projects,
                    "removes": r.removes, "words": words(&o), "approved_at": r.approved_at, "last_used": r.last_used, "signed_in": r.signed_in, "unseen": r.unseen,
                })
            })
            .collect();
        let removals = self.host.removals_waiting();
        let kept = self.host.removals_kept();
        let waiting: Vec<Value> = self
            .host
            .waiting()
            .into_iter()
            .map(|w| json!({ "id": w.id.as_str(), "name": w.yes.offer.name, "code": w.code, "ends_in": w.ends_in, "tries_left": w.tries_left, "again": w.yes.offer.id.is_some(), "words": words(&w.yes.offer) }))
            .collect();
        json!({
            "on": saved.as_ref().is_ok_and(|s| s.on),
            "serving": live.is_some(),
            "url": live.as_ref().map(|l| format!("{}{}", l.front.base(), http::PATH)),
            "reach": live.as_ref().map(|l| l.reach).or(saved.as_ref().ok().map(|s| s.reach)),
            "https_port": saved.as_ref().map(|s| s.https_port).unwrap_or(443),
            "error": saved.err().or_else(|| self.host.book.error()).or_else(|| self.error.lock().unwrap().clone()),
            "door": door,
            "waiting": waiting,
            "removals": removals,
            "kept": kept,
            "clients": clients,
        })
    }
}
