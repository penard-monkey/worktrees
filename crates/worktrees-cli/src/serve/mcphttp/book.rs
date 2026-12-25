//! Who may call: each client's name, address, grant and tokens, in
//! `mcp-clients.json` (`0600`, read strictly, written only by serve).
//!
//! - A client is one the owner approved with a passkey ([`Book::sign_in`]). Its
//!   record outlives its tokens: signing in again as the same client keeps its
//!   id and its address, so its mail and its lanes' reports stay its own.
//! - **Tokens** leave this module once, when made, and are kept as SHA-256
//!   alone. An access token lasts [`ACCESS_FOR`] and is in memory, so a restart
//!   makes a client refresh. A refresh token is replaced at every use.
//! - **A spent refresh token that comes back** means two hold it: the client is
//!   signed out. The one exception is an answer the client never got: until
//!   something of the new pair is used, the token before it may be used again.
//! - **Idle for [`IDLE_FOR`]**, a client is signed out. Its record stays, for
//!   the owner to approve again or remove.
//! - A file that cannot be read lets nobody in and is not rewritten.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use worktrees_core::authz::{Capability, Caps, DeviceId, Grant, PrincipalId, Registry};
use worktrees_core::clientinbox::ClientAddress;

/// The most a client may be given that holds nothing but a token.
pub const OFFERED: &[Capability] = &[Capability::Read, Capability::Write];
/// The most one may be given whose grant the owner approved with a passkey:
/// with these a client drives agents, and a stolen token is a shell here.
pub const APPROVED: &[Capability] = &[Capability::Read, Capability::Write, Capability::Instruct, Capability::Answer];

pub const FILE: &str = "mcp-clients.json";
pub const VERSION: u32 = 1;
/// Seconds an access token lasts.
pub const ACCESS_FOR: i64 = 3600;
/// Seconds without a call after which a client must be approved again (D7).
pub const IDLE_FOR: i64 = 30 * 24 * 3600;
/// Access tokens one client may hold: a refresh does not end the last one,
/// which calls in flight still carry.
const ACCESS_MAX: usize = 4;
/// Spent refresh tokens remembered per client: a month of hourly refreshes.
const SPENT_MAX: usize = 800;
pub const CLIENTS_MAX: usize = 32;

/// How a client's grant came to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    /// A token was made, and nobody was asked: a test's client.
    #[cfg_attr(not(test), allow(dead_code))]
    Token,
    /// The owner approved this client and this grant with a passkey, and
    /// said whether it may remove what is theirs.
    Passkey { removes: bool },
}

/// One client as the file holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    id: DeviceId,
    name: String,
    /// `client:mcp/<name>`: where its mail comes, and what it signs with.
    address: String,
    grant: Grant,
    removes: bool,
    /// The passkey that approved it (`web-passkeys.json`'s id).
    passkey: String,
    /// The OAuth client it signed in as; its refreshes must name the same.
    client_id: String,
    created_at: i64,
    approved_at: i64,
    last_used: i64,
    /// SHA-256 of its refresh token, hex; `None` when it is signed out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh: Option<String>,
    /// Those it used, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spent: Vec<String>,
    /// It came in with no code, and the owner has not said they saw it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unseen: bool,
    /// The workspaces it gave another name, by id: the name before it did, and
    /// the one it gave last.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    renamed: BTreeMap<String, (String, String)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    clients: Vec<Saved>,
}

struct Access {
    hash: String,
    until: i64,
}

struct Client {
    saved: Saved,
    address: ClientAddress,
    approval: Approval,
    access: Vec<Access>,
    /// Nothing of the newest pair has been used yet.
    unproved: bool,
}

impl Client {
    fn signed_in(&self, now: i64) -> bool {
        match self.approval {
            Approval::Token => true,
            Approval::Passkey { .. } => self.saved.refresh.is_some() && now - self.saved.last_used < IDLE_FOR,
        }
    }
    fn sign_out(&mut self) {
        self.saved.refresh = None;
        self.saved.spent.clear();
        self.access.clear();
        self.unproved = false;
    }
}

/// What the owner approved, for [`Book::sign_in`].
#[derive(Clone, Debug)]
pub struct Approved {
    pub name: String,
    pub grant: Grant,
    pub removes: bool,
    pub passkey: String,
    pub client_id: String,
    /// It needed no code, so the owner is told that it is in.
    pub unseen: bool,
}

/// A new pair, said once.
#[derive(Clone, Debug)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
}

/// What is kept of a pair: its hashes, and when it was made.
#[derive(Clone)]
pub struct Pair {
    pub access: String,
    refresh: String,
    made: i64,
}

/// Why a refresh was refused. The client is told `invalid_grant` for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Unknown,
    Idle,
    /// A spent token came back; the client was signed out.
    Reused,
    /// The file could not be written, so nothing changed.
    Disk,
}

#[derive(Default)]
struct State {
    clients: Vec<Client>,
    /// Why the file cannot be used; nobody is let in while it is set.
    error: Option<String>,
}

#[derive(Default)]
pub struct Book {
    /// `None`: a test's, kept in memory.
    path: Option<PathBuf>,
    state: Mutex<State>,
    generation: AtomicU64,
}

pub(super) fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|x| format!("{x:02x}")).collect()
}

pub fn random_hex<const N: usize>() -> String {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the OS refused entropy");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// An id for a new client. Its own prefix: a paired device's id can never be
/// a client's.
pub fn new_id() -> DeviceId {
    DeviceId::new(format!("mcp-{}", random_hex::<8>()))
}

fn now() -> i64 {
    worktrees_core::sysclock::now_epoch()
}

fn load(p: &Path) -> Result<Vec<Client>, String> {
    let said = |e: String| format!("{}: {e}", p.display());
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(said(e.to_string())),
        Ok(m) if !m.file_type().is_file() => return Err(said("not a regular file".into())),
        Ok(_) => {}
    }
    let bytes = std::fs::read(p).map_err(|e| said(e.to_string()))?;
    let f: File = serde_json::from_slice(&bytes).map_err(|e| said(e.to_string()))?;
    if f.version != VERSION {
        return Err(said(format!("version {} (this build reads {VERSION})", f.version)));
    }
    let (mut ids, mut addresses) = (BTreeSet::new(), BTreeSet::new());
    let mut out = Vec::new();
    for s in f.clients {
        let address = ClientAddress::parse(&s.address).ok_or_else(|| said(format!("{:?} is not a client's address", s.address)))?;
        if !s.id.as_str().starts_with("mcp-") || !ids.insert(s.id.as_str().to_string()) || !addresses.insert(s.address.clone()) {
            return Err(said(format!("client {:?}: its id or address", s.id.as_str())));
        }
        if s.grant.capabilities.intersect(Caps::of(APPROVED)) != s.grant.capabilities {
            return Err(said(format!("client {}: more than a client may hold", s.id.as_str())));
        }
        out.push(Client { address, approval: Approval::Passkey { removes: s.removes }, access: Vec::new(), unproved: false, saved: s });
    }
    Ok(out)
}

impl Book {
    /// The clients `dir` holds.
    pub fn open(dir: &Path) -> Book {
        let path = dir.join(FILE);
        let state = match load(&path) {
            Ok(clients) => State { clients, error: None },
            Err(e) => State { clients: Vec::new(), error: Some(e) },
        };
        Book { path: Some(path), state: Mutex::new(state), generation: AtomicU64::new(0) }
    }

    pub fn error(&self) -> Option<String> {
        self.state.lock().unwrap().error.clone()
    }

    /// Change the clients and write them, or change nothing.
    fn change<T>(&self, f: impl FnOnce(&mut Vec<Client>) -> Result<T, String>) -> Result<T, String> {
        let mut st = self.state.lock().unwrap();
        if let Some(e) = &st.error {
            return Err(e.clone());
        }
        let before: Vec<Saved> = st.clients.iter().map(|c| c.saved.clone()).collect();
        let out = f(&mut st.clients)?;
        if let Err(e) = self.write(&st.clients) {
            // As the file still has it: a token nobody could prove after a
            // restart is not handed out.
            let mut old = Vec::new();
            for s in before {
                let Some(address) = ClientAddress::parse(&s.address) else { continue };
                old.push(Client { address, approval: Approval::Passkey { removes: s.removes }, access: Vec::new(), unproved: false, saved: s });
            }
            st.clients = old;
            self.generation.fetch_add(1, Ordering::SeqCst);
            return Err(e);
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(out)
    }

    fn write(&self, all: &[Client]) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let Some(p) = &self.path else { return Ok(()) };
        let f = File { version: VERSION, clients: all.iter().filter(|c| c.approval != Approval::Token).map(|c| c.saved.clone()).collect() };
        let json = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())? + "\n";
        worktrees_core::fsx::write_atomic(p, json.as_bytes(), Some(std::fs::Permissions::from_mode(0o600))).map_err(|e| format!("{}: {e}", p.display()))
    }

    #[cfg(test)]
    fn sign_in_at(&self, id: &DeviceId, address: ClientAddress, a: Approved, now: i64) -> Result<Tokens, String> {
        let (t, pair) = fresh(now);
        self.sign_in(id, address, a, &pair)?;
        Ok(t)
    }

    /// Let in a client the owner approved, at `address`, with the pair that
    /// was made for it. `id` is a new one, or the client's it signs in again
    /// as: that one's earlier tokens end.
    pub fn sign_in(&self, id: &DeviceId, address: ClientAddress, a: Approved, pair: &Pair) -> Result<(), String> {
        let now = pair.made;
        self.change(|all| {
            let at = all.iter().position(|c| &c.saved.id == id);
            if at.is_none() && all.len() >= CLIENTS_MAX {
                return Err(format!("at most {CLIENTS_MAX} clients; remove one first"));
            }
            let created_at = at.map_or(now, |i| all[i].saved.created_at);
            let renamed = at.map_or_else(BTreeMap::new, |i| all[i].saved.renamed.clone());
            let grant = Grant { capabilities: a.grant.capabilities.intersect(Caps::of(APPROVED)), projects: a.grant.projects };
            let saved = Saved {
                id: id.clone(),
                name: a.name,
                address: address.text(),
                grant,
                removes: a.removes,
                passkey: a.passkey,
                client_id: a.client_id,
                created_at,
                approved_at: now,
                last_used: now,
                refresh: Some(pair.refresh.clone()),
                spent: Vec::new(),
                unseen: a.unseen,
                renamed,
            };
            let c = Client {
                address,
                approval: Approval::Passkey { removes: a.removes },
                access: vec![Access { hash: pair.access.clone(), until: now + ACCESS_FOR }],
                unproved: false,
                saved,
            };
            match at {
                Some(i) => all[i] = c,
                None => all.push(c),
            }
            Ok(())
        })
    }

    /// A new pair for a refresh token.
    pub fn refresh(&self, token: &str, client_id: &str) -> Result<Tokens, (Refused, Option<DeviceId>)> {
        self.refresh_at(token, client_id, now())
    }

    fn refresh_at(&self, token: &str, client_id: &str, now: i64) -> Result<Tokens, (Refused, Option<DeviceId>)> {
        let h = hash(token);
        let (t, _) = fresh(now);
        let mut why = (Refused::Disk, None);
        let done = self.change(|all| {
            let Some(c) = all.iter_mut().find(|c| c.saved.client_id == client_id && (c.saved.refresh.as_ref() == Some(&h) || c.saved.spent.contains(&h))) else {
                why = (Refused::Unknown, None);
                return Err(String::new());
            };
            why.1 = Some(c.saved.id.clone());
            if !c.signed_in(now) {
                why.0 = Refused::Idle;
                return Err(String::new());
            }
            if c.saved.refresh.as_ref() != Some(&h) {
                // The answer to its last refresh was lost, if nobody used it.
                if !(c.unproved && c.saved.spent.last() == Some(&h)) {
                    c.sign_out();
                    why.0 = Refused::Reused;
                    return Ok(false);
                }
                c.access.pop();
                // Whoever did get that answer is the other of two holders.
                let (gone, last) = (c.saved.refresh.take().unwrap_or_default(), c.saved.spent.len() - 1);
                c.saved.spent.insert(last, gone);
            } else {
                c.saved.spent.push(h);
            }
            let over = c.saved.spent.len().saturating_sub(SPENT_MAX);
            c.saved.spent.drain(..over);
            c.saved.refresh = Some(hash(&t.refresh));
            c.saved.last_used = now;
            c.access.retain(|a| a.until > now);
            let over = (c.access.len() + 1).saturating_sub(ACCESS_MAX);
            c.access.drain(..over);
            c.access.push(Access { hash: hash(&t.access), until: now + ACCESS_FOR });
            c.unproved = true;
            Ok(true)
        });
        match done {
            Ok(true) => Ok(t),
            _ => Err(why),
        }
    }

    /// The client an access token is. Compared by hash, so what the time of a
    /// compare tells is about a hash and not the token.
    pub fn who(&self, token: &str) -> Option<DeviceId> {
        self.who_at(token, now())
    }

    fn who_at(&self, token: &str, now: i64) -> Option<DeviceId> {
        let h = hash(token);
        let mut st = self.state.lock().unwrap();
        let c = st.clients.iter_mut().find(|c| c.access.iter().any(|a| a.hash == h && now < a.until))?;
        if !c.signed_in(now) {
            return None;
        }
        if c.access.last().is_some_and(|a| a.hash == h) {
            c.unproved = false;
        }
        c.saved.last_used = c.saved.last_used.max(now);
        // In memory: the next refresh, within the hour, writes it.
        Some(c.saved.id.clone())
    }

    /// Whether a client that is in the list signed in as this OAuth client.
    pub fn signed_in_as(&self, client_id: &str) -> bool {
        self.state.lock().unwrap().clients.iter().any(|c| c.saved.client_id == client_id)
    }

    /// End the tokens of every client `which` picks, by the passkey that
    /// approved it, and keep their records. Who was signed out.
    pub fn sign_out_by(&self, which: impl Fn(&str) -> bool) -> Result<Vec<(DeviceId, String)>, String> {
        let gone = |c: &Client| c.approval != Approval::Token && c.saved.refresh.is_some() && which(&c.saved.passkey);
        if !self.state.lock().unwrap().clients.iter().any(gone) {
            return Ok(Vec::new());
        }
        self.change(|all| {
            Ok(all.iter_mut().filter(|c| gone(c)).map(|c| {
                c.sign_out();
                (c.saved.id.clone(), c.saved.name.clone())
            }).collect())
        })
    }

    /// Take from a client whatever `grant` and `removes` leave out. It never
    /// gives: what they have more is for the owner's passkey to approve.
    /// Whether anything went.
    pub fn narrow(&self, id: &DeviceId, grant: &Grant, removes: bool) -> Result<bool, String> {
        let less = |s: &Saved| (s.grant.intersect(grant), s.removes && removes);
        let Some(went) = self.find(id, |c| less(&c.saved) != (c.saved.grant.clone(), c.saved.removes)) else { return Err("no such client".into()) };
        if !went {
            return Ok(false);
        }
        self.change(|all| {
            let c = all.iter_mut().find(|c| &c.saved.id == id).ok_or("no such client")?;
            (c.saved.grant, c.saved.removes) = less(&c.saved);
            if let Approval::Passkey { removes } = &mut c.approval {
                *removes = c.saved.removes;
            }
            Ok(true)
        })
    }

    /// The owner saw that it is in.
    pub fn seen(&self, id: &DeviceId) -> Result<(), String> {
        self.change(|all| {
            all.iter_mut().find(|c| &c.saved.id == id).ok_or("no such client")?.saved.unseen = false;
            Ok(())
        })
    }

    /// `id` gave workspace `ws`, named `from`, the name `to`.
    pub fn renamed(&self, id: &DeviceId, ws: &str, from: &str, to: &str) -> Result<(), String> {
        let first = self.renamed_from(ws, from).unwrap_or_else(|| from.to_string());
        self.change(|all| {
            for c in all.iter_mut() {
                c.saved.renamed.remove(ws);
            }
            if first != to {
                let c = all.iter_mut().find(|c| &c.saved.id == id).ok_or("no such client")?;
                c.saved.renamed.insert(ws.into(), (first, to.into()));
            }
            Ok(())
        })
    }

    /// The name workspace `ws` had before a client gave it `now`, the one it
    /// has. `None` for a name the owner gave.
    pub fn renamed_from(&self, ws: &str, now: &str) -> Option<String> {
        let st = self.state.lock().unwrap();
        st.clients.iter().filter_map(|c| c.saved.renamed.get(ws)).find(|(_, to)| to == now).map(|(from, _)| from.clone())
    }

    /// End its tokens and keep its record.
    pub fn sign_out(&self, id: &DeviceId) -> Result<(), String> {
        self.change(|all| {
            if let Some(c) = all.iter_mut().find(|c| &c.saved.id == id) {
                c.sign_out();
            }
            Ok(())
        })
    }

    /// Forget one. Its address is given back, for `Host::disconnect` to close.
    pub fn revoke(&self, id: &DeviceId) -> Result<Option<ClientAddress>, String> {
        self.change(|all| Ok(all.iter().position(|c| &c.saved.id == id).map(|at| all.remove(at).address)))
    }

    /// Forget every one, or none of them. Their addresses are given back.
    pub fn revoke_all(&self) -> Result<Vec<(DeviceId, ClientAddress)>, String> {
        self.change(|all| Ok(all.drain(..).map(|c| (c.saved.id, c.address)).collect()))
    }

    pub fn address(&self, id: &DeviceId) -> Option<ClientAddress> {
        self.find(id, |c| c.address.clone())
    }

    fn find<T>(&self, id: &DeviceId, f: impl FnOnce(&Client) -> T) -> Option<T> {
        self.state.lock().unwrap().clients.iter().find(|c| &c.saved.id == id).map(f)
    }

    pub fn live(&self, id: &DeviceId) -> bool {
        self.live_at(id, now())
    }

    fn live_at(&self, id: &DeviceId, now: i64) -> bool {
        self.find(id, |c| c.signed_in(now)).unwrap_or(false)
    }

    /// Whether the owner let this client remove places, ideas and workspaces.
    pub fn removes(&self, id: &DeviceId) -> bool {
        self.find(id, |c| c.approval == Approval::Passkey { removes: true }).unwrap_or(false)
    }

    /// What it may do now: nothing, once it is gone or signed out.
    pub fn grant(&self, id: &DeviceId) -> Grant {
        let now = now();
        self.find(id, |c| c.signed_in(now).then(|| c.saved.grant.clone())).flatten().unwrap_or_else(Grant::nothing)
    }

    /// Every client, for the owner's list: never a token or its hash.
    pub fn list(&self) -> Vec<Row> {
        let now = now();
        let st = self.state.lock().unwrap();
        st.clients
            .iter()
            .map(|c| Row {
                id: c.saved.id.clone(),
                name: c.saved.name.clone(),
                address: c.address.clone(),
                grant: c.saved.grant.clone(),
                removes: c.saved.removes,
                passkey: c.saved.passkey.clone(),
                approved_at: c.saved.approved_at,
                last_used: c.saved.last_used,
                signed_in: c.signed_in(now),
                unseen: c.saved.unseen,
            })
            .collect()
    }

    /// A client with a token that does not expire, which nobody approved.
    #[cfg(test)]
    pub fn add(&self, id: DeviceId, name: &str, address: ClientAddress, grant: Grant, approval: Approval) -> String {
        let token = format!("wtmcp_{}", random_hex::<32>());
        let grant = Grant { capabilities: grant.capabilities.intersect(Caps::of(if approval != Approval::Token { APPROVED } else { OFFERED })), projects: grant.projects };
        let removes = approval == Approval::Passkey { removes: true };
        let saved = Saved {
            id,
            name: name.into(),
            address: address.text(),
            grant,
            removes,
            passkey: "test".into(),
            client_id: "test".into(),
            created_at: now(),
            approved_at: now(),
            last_used: now(),
            refresh: Some(hash(&random_hex::<32>())),
            spent: Vec::new(),
            unseen: false,
            renamed: BTreeMap::new(),
        };
        let access = vec![Access { hash: hash(&token), until: i64::MAX }];
        self.state.lock().unwrap().clients.push(Client { address, approval, access, unproved: false, saved });
        self.generation.fetch_add(1, Ordering::SeqCst);
        token
    }
}

pub(super) fn fresh(now: i64) -> (Tokens, Pair) {
    let t = Tokens { access: format!("wtmcp_{}", random_hex::<32>()), refresh: format!("wtmcr_{}", random_hex::<32>()) };
    let p = Pair { access: hash(&t.access), refresh: hash(&t.refresh), made: now };
    (t, p)
}

/// One client in the owner's list.
#[derive(Clone, Debug)]
pub struct Row {
    pub id: DeviceId,
    pub name: String,
    pub address: ClientAddress,
    pub grant: Grant,
    pub removes: bool,
    /// The passkey that approved it.
    pub passkey: String,
    pub approved_at: i64,
    pub last_used: i64,
    pub signed_in: bool,
    /// It came in with no code, and the owner has not said they saw it.
    pub unseen: bool,
}

impl Registry for Book {
    /// Every client is the owner's.
    fn principal_grant(&self, _: &PrincipalId) -> Option<Grant> {
        None
    }
    fn device_grant(&self, p: &PrincipalId, d: &DeviceId) -> Option<Grant> {
        (p.is_owner() && self.live(d)).then(|| self.grant(d))
    }
    fn device_principal(&self, d: &DeviceId) -> Option<PrincipalId> {
        self.live(d).then(PrincipalId::owner)
    }
    /// The owner's passkey over the grant is a client's second factor: a chat
    /// has none to show per act. Without it, an act that needs one is refused.
    fn stepup_required(&self, _: &PrincipalId, d: &DeviceId) -> bool {
        self.find(d, |c| c.approval == Approval::Token).unwrap_or(true)
    }
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }
    fn device_name(&self, p: &PrincipalId, d: &DeviceId) -> Option<String> {
        p.is_owner().then(|| self.find(d, |c| c.saved.name.clone())).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use worktrees_core::authz::Projects;

    const T: i64 = 1_800_000_000;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("wt-mcpbook-{tag}-{}", random_hex::<8>()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn duet() -> Approved {
        Approved {
            name: "Claude Duet".into(),
            grant: Grant { capabilities: Caps::ALL, projects: Projects::All },
            removes: true,
            passkey: "pk1".into(),
            client_id: "https://claude.ai/c".into(),
            unseen: false,
        }
    }
    fn addr() -> ClientAddress {
        ClientAddress::parse("client:mcp/claude-duet").unwrap()
    }
    fn signed(d: &Dir) -> (Book, DeviceId, Tokens) {
        let (b, id) = (Book::open(&d.0), new_id());
        let t = b.sign_in_at(&id, addr(), duet(), T).unwrap();
        (b, id, t)
    }
    const C: &str = "https://claude.ai/c";

    #[test]
    fn a_client_outlives_a_restart_and_its_secrets_are_not_on_disk() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("restart");
        let (b, id, t) = signed(&d);
        assert_eq!(b.who_at(&t.access, T), Some(id.clone()));
        let p = d.0.join(FILE);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(!text.contains(&t.access) && !text.contains(&t.refresh), "a token on disk");
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);

        let b = Book::open(&d.0);
        assert_eq!(b.error(), None);
        assert_eq!(b.who_at(&t.access, T), None, "an access token is memory's");
        let t2 = b.refresh_at(&t.refresh, C, T + 10).unwrap();
        assert_eq!(b.who_at(&t2.access, T + 10), Some(id.clone()));
        assert_eq!(b.address(&id), Some(addr()));
        // More than a client may hold was asked for and is not given.
        assert_eq!(b.list()[0].grant.capabilities, Caps::of(APPROVED));
    }

    #[test]
    fn an_access_token_lasts_an_hour_and_a_client_a_month_without_use() {
        let d = dir("idle");
        let (b, id, t) = signed(&d);
        assert!(b.who_at(&t.access, T + ACCESS_FOR - 1).is_some());
        assert!(b.who_at(&t.access, T + ACCESS_FOR).is_none());
        let used = T + ACCESS_FOR - 1;
        assert!(b.live_at(&id, used + IDLE_FOR - 1));
        assert!(!b.live_at(&id, used + IDLE_FOR));
        assert_eq!(b.refresh_at(&t.refresh, C, used + IDLE_FOR).unwrap_err().0, Refused::Idle);
        assert_eq!(b.list().len(), 1, "its record stays");
        // Approved again as itself: the same id, the same address.
        let t2 = b.sign_in_at(&id, addr(), duet(), used + IDLE_FOR).unwrap();
        assert_eq!(b.who_at(&t2.access, used + IDLE_FOR), Some(id));
        assert_eq!(b.list().len(), 1);
    }

    #[test]
    fn a_spent_refresh_token_signs_the_client_out() {
        let d = dir("reuse");
        let (b, id, t) = signed(&d);
        let t2 = b.refresh_at(&t.refresh, C, T + 1).unwrap();
        assert!(b.who_at(&t2.access, T + 2).is_some(), "the new pair is in use");
        assert_eq!(b.refresh_at(&t.refresh, C, T + 3).unwrap_err(), (Refused::Reused, Some(id.clone())));
        assert!(b.who_at(&t2.access, T + 4).is_none());
        assert_eq!(b.refresh_at(&t2.refresh, C, T + 4).unwrap_err().0, Refused::Unknown);
        assert!(!Book::open(&d.0).live_at(&id, T + 5), "written too");
    }

    #[test]
    fn a_refresh_whose_answer_was_lost_can_be_asked_again() {
        let d = dir("lost");
        let (b, id, t) = signed(&d);
        let lost = b.refresh_at(&t.refresh, C, T + 1).unwrap();
        let t2 = b.refresh_at(&t.refresh, C, T + 2).unwrap();
        assert!(b.who_at(&lost.access, T + 3).is_none(), "the pair nobody got is nothing");
        assert_eq!(b.who_at(&t2.access, T + 3), Some(id.clone()));
        // The lost pair turns up after all: two hold it, so neither does.
        assert_eq!(b.refresh_at(&lost.refresh, C, T + 3).unwrap_err().0, Refused::Reused);
        let t = b.sign_in_at(&id, addr(), duet(), T + 3).unwrap();
        let t2 = b.refresh_at(&t.refresh, C, T + 3).unwrap();
        b.who_at(&t2.access, T + 3).unwrap();
        // Now the new pair is used, so the old token is a thief's or a bug's.
        assert_eq!(b.refresh_at(&t.refresh, C, T + 4).unwrap_err().0, Refused::Reused);
    }

    #[test]
    fn a_refresh_token_is_one_oauth_clients() {
        let d = dir("client");
        let (b, _, t) = signed(&d);
        assert_eq!(b.refresh_at(&t.refresh, "https://evil.example/c", T + 1).unwrap_err().0, Refused::Unknown);
        assert!(b.refresh_at(&t.refresh, C, T + 1).is_ok(), "and asking so costs its owner nothing");
    }

    #[test]
    fn a_file_it_cannot_read_lets_nobody_in_and_is_left_alone() {
        let d = dir("bad");
        let (_, id, t) = signed(&d);
        let p = d.0.join(FILE);
        let good = std::fs::read_to_string(&p).unwrap();
        for bad in ["{".to_string(), good.replace("\"version\": 1", "\"version\": 2"), good.replace("\"removes\"", "\"extra\": 1, \"removes\""), good.replace("\"answer\"", "\"admin\"")] {
            assert_ne!(bad, good);
            std::fs::write(&p, &bad).unwrap();
            let b = Book::open(&d.0);
            assert!(b.error().is_some(), "{bad}");
            assert!(!b.live_at(&id, T));
            assert!(b.refresh_at(&t.refresh, C, T).is_err());
            assert!(b.sign_in_at(&new_id(), addr(), duet(), T).is_err());
            assert_eq!(std::fs::read_to_string(&p).unwrap(), bad);
        }
    }

    #[test]
    fn a_change_the_disk_refuses_is_no_change() {
        let d = dir("disk");
        let (b, id, t) = signed(&d);
        std::fs::remove_dir_all(&d.0).unwrap();
        std::fs::write(&d.0, "not a folder").unwrap();
        assert_eq!(b.refresh_at(&t.refresh, C, T + 1).unwrap_err().0, Refused::Disk);
        assert!(b.revoke(&id).is_err());
        assert!(b.live_at(&id, T + 1));
        let _ = std::fs::remove_file(&d.0);
        std::fs::create_dir_all(&d.0).unwrap();
        assert!(b.refresh_at(&t.refresh, C, T + 2).is_ok(), "the token it holds still works");
    }
}
