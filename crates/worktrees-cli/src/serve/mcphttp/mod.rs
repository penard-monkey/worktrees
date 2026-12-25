//! The MCP endpoint of serve: MCP over HTTP for a client that is not on this
//! machine's stdio (`docs/proposals/remote-mcp.md` §3). Off by default, and
//! turned on by the console alone. It listens on 127.0.0.1; Tailscale answers
//! for it, to the tailnet or to the internet, as the owner said.
//!
//! - `access`: the switch, Tailscale's mapping, and the console's acts.
//! - `oauth`, `door`: signing in, and the owner's passkey over it.
//! - `book`: the clients, their tokens (as hashes) and their grants. A client
//!   is a device to `authz`, read on every request, so a narrowed or revoked
//!   one is held to that on its next call.
//! - `http`: the listener. `POST /mcp`, one JSON answer, no session; and the
//!   sign-in paths.
//! - `tools`: the tools. An act and a file read go through
//!   `dispatch::call_seen` with the client as the caller, so the resolver, the
//!   budget and the audit log see it as they see a paired phone's. What no row
//!   answers (the overview, a place's status) is read here, over the projects
//!   the same grant covers ([`tools::Reach`], the one place that decides it).
//! - `desks`: what is no project's: workspaces and their chats, ideas, plans.
//!
//! - A client has an address of its own (`client:mcp/<name>`) and one inbox: it
//!   reads and marks read only what was sent to it. Its `report` is a message
//!   filed in a place's log, which types nothing and wakes nobody.
//! - What reads across projects answers for ONE workspace or project unless the
//!   call says `*` ([`tools`]' `Scope`); a grant still covers what it covers.
//!
//! What a client added with a token alone may hold is [`book::OFFERED`]:
//! `read` and `write`. One whose grant the owner approved with a passkey may
//! hold [`book::APPROVED`] too: it types to agents through a phone's rows,
//! answers their prompts and starts lanes and chats, and removes things if
//! that was approved ([`tools::REMOVALS`]). The console-only rows a client
//! runs are one list, `dispatch::CLIENT_ROWS`.

pub mod access;
pub mod book;
mod clock;
pub mod desks;
pub mod door;
pub mod http;
pub mod oauth;
#[cfg(test)]
mod signin_tests;
#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod tests;
pub mod tools;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use worktrees_api::Ctx;
use worktrees_core::authz::{Caller, DeviceId, PrincipalId};
use worktrees_core::clientinbox;

use super::audit::{Audit, ConnAudit};
use super::budget::Account;
use super::conn::{self, Clients};
use super::dispatch::Args;
use super::web::file::Passkeys;
use crate::mcp;

/// `wait`s running at once, host-wide: each holds a thread for as long as it
/// waits.
const WAITS_MAX: usize = 8;

/// One client's budget and its view of the audit log, kept for as long as the
/// client is: made per request, a limit's episode would end with each one.
pub struct Session {
    pub caller: Caller,
    pub id: DeviceId,
    account: Account,
    au: Arc<ConnAudit>,
}

pub struct Host {
    ctx: Ctx,
    clients: Arc<Clients>,
    audit: Arc<Audit>,
    pub book: Arc<book::Book>,
    /// Where a client signs in.
    pub desk: oauth::Desk,
    /// Held while a client is let in, and while the owner takes away.
    entry: Mutex<()>,
    keys: Arc<Passkeys>,
    /// The name it has on the internet; without one nobody can sign in.
    front: Mutex<Option<door::Front>>,
    /// `projects.json`: the names a place is addressed by.
    registry_file: PathBuf,
    sessions: Mutex<HashMap<DeviceId, Arc<Session>>>,
    waits: AtomicUsize,
    /// The conversations `read_agent` paged back through.
    paged: super::history::Indexes,
}

/// What a message is answered with.
#[derive(Debug)]
pub enum Reply {
    /// A notification: heard, and nothing to say.
    Accepted,
    Json(Value),
    /// Not a JSON-RPC message this endpoint takes.
    Bad(Value),
}

fn rpc_err(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// What a passkey approved here ends with it (`web::Approvals`).
impl super::web::Approvals for Host {
    fn by(&self, passkey: &str) -> Vec<String> {
        self.book.list().into_iter().filter(|r| r.signed_in && r.passkey == passkey).map(|r| r.name).collect()
    }

    fn end(&self, passkey: &str) -> Result<Vec<String>, String> {
        // A book that cannot be read lets nobody in: `end_orphans` sees to it
        // once it can be.
        if self.book.error().is_some() {
            return Ok(Vec::new());
        }
        let gone = self.book.sign_out_by(|p| p == passkey)?;
        self.ended(&gone);
        Ok(gone.into_iter().map(|(_, name)| name).collect())
    }
}

impl Host {
    pub fn new(ctx: Ctx, clients: Arc<Clients>, audit: Arc<Audit>, book: Arc<book::Book>, keys: Arc<Passkeys>, registry_file: PathBuf) -> Host {
        Host { ctx, clients, audit, book, desk: Default::default(), entry: Mutex::default(), keys, front: Mutex::default(), registry_file, sessions: Mutex::default(), waits: AtomicUsize::new(0), paged: Default::default() }
    }

    /// Open every client's address on the message bus, or close them all: while
    /// the endpoint is off nobody reads there.
    fn on_the_bus(&self, on: bool) {
        let root = self.ctx.workspaces_dir();
        for c in self.book.list() {
            if !on {
                clientinbox::close_at(root, &c.address, c.id.as_str());
            } else if clientinbox::open_at(root, c.address.name(), c.id.as_str()).ok().as_ref() != Some(&c.address) {
                worktrees_api::log::warn(&format!("serve: remote MCP: {} could not be opened; its lanes report to (main)", c.address.text()));
            }
        }
    }

    pub fn set_front(&self, f: Option<door::Front>) {
        *self.front.lock().unwrap() = f;
    }

    pub fn front(&self) -> Option<door::Front> {
        self.front.lock().unwrap().clone()
    }

    /// `POST /oauth/token`: a pair for a code or for a refresh token, or
    /// RFC 6749 §5.2's word for why not.
    fn token(&self, f: &oauth::Form, base: &str, now: clock::Moment) -> Result<book::Tokens, &'static str> {
        match f.get("grant_type").map(String::as_str) {
            Some("authorization_code") => {
                let yes = self.desk.redeem(f, base, now).map_err(|d| {
                    if let Some(id) = d.sign_out {
                        // Best effort: a file that cannot be written now
                        // still ends its access in an hour.
                        let _ = self.book.sign_out(&id);
                        self.audit.mcp("signed_out", json!({ "client": id.as_str(), "why": "its code was used twice" }));
                    }
                    d.error
                })?;
                self.admit(f, yes).map_err(|e| {
                    worktrees_api::log::warn(&format!("serve: remote MCP: a client could not be let in: {e}"));
                    // Whatever it was, this code is spent: asking again with
                    // it cannot work, and signing in anew can.
                    "invalid_grant"
                })
            }
            Some("refresh_token") => {
                if !oauth::resource_ok(f, base) {
                    return Err("invalid_target");
                }
                let get = |k: &str| f.get(k).map(String::as_str).unwrap_or("");
                self.book.refresh(get("refresh_token"), get("client_id")).map_err(|(why, id)| {
                    if let (book::Refused::Reused, Some(id)) = (why, id) {
                        self.audit.mcp("signed_out", json!({ "client": id.as_str(), "why": "a used refresh token came back" }));
                    }
                    if why == book::Refused::Disk { "temporarily_unavailable" } else { "invalid_grant" }
                })
            }
            _ => Err("unsupported_grant_type"),
        }
    }

    /// Let in the client the owner approved. It gets an address of its own on
    /// the message bus (`core::clientinbox`), so it is nobody's `(main)`; one
    /// that signs in again keeps its id, its address and its mail.
    ///
    /// Not while the owner takes something away, and not after it: `entry` is
    /// held here and there, and what was taken voids the code (`Desk::stands`).
    fn admit(&self, f: &oauth::Form, yes: oauth::Yes) -> Result<book::Tokens, String> {
        let _entry = self.entry.lock().unwrap();
        if !self.desk.stands(f) {
            return Err("what was approved was taken back".into());
        }
        let (id, t) = self.let_in(yes)?;
        self.desk.redeemed(f, &id);
        Ok(t)
    }

    fn let_in(&self, yes: oauth::Yes) -> Result<(DeviceId, book::Tokens), String> {
        let o = yes.offer;
        let again = o.id.is_some();
        let id = o.id.unwrap_or_else(book::new_id);
        let root = self.ctx.workspaces_dir();
        let had = self.book.address(&id);
        if again && had.is_none() {
            return Err("it was removed after it was approved".into());
        }
        let address = clientinbox::open_at(root, had.as_ref().map_or(o.name.as_str(), |a| a.name()), id.as_str())?;
        let a = book::Approved { name: o.name.clone(), grant: o.grant, removes: o.removes, passkey: yes.passkey.clone(), client_id: yes.client_id };
        match self.book.sign_in(&id, address.clone(), a) {
            Ok(t) => {
                // Asked once it is in the book: a passkey removed before this
                // is seen here, and one removed after it finds the client.
                if !self.keys.ids().is_ok_and(|k| k.contains(&yes.passkey)) {
                    if had.is_none() {
                        self.put_out(&id)?;
                    } else {
                        self.book.sign_out(&id)?;
                    }
                    return Err("the passkey that approved it is no longer enrolled".into());
                }
                let at = address.text();
                self.audit.mcp("signed_in", json!({ "client": id.as_str(), "name": o.name, "address": at, "passkey": yes.passkey, "again": had.is_some() }));
                Ok((id, t))
            }
            Err(e) => {
                if had.is_none() {
                    clientinbox::close_at(root, &address, id.as_str());
                }
                Err(e)
            }
        }
    }

    /// Let a client in with a token nobody approved: its id and its token.
    #[cfg(test)]
    pub fn connect(&self, name: &str, grant: worktrees_core::authz::Grant, approval: book::Approval) -> Result<(DeviceId, String), String> {
        let id = book::new_id();
        let address = clientinbox::open_at(self.ctx.workspaces_dir(), name, id.as_str())?;
        let token = self.book.add(id.clone(), name, address, grant, approval);
        Ok((id, token))
    }

    /// Put one out: its token is nothing, and no lane reaches its address.
    pub fn disconnect(&self, id: &DeviceId) -> Result<(), String> {
        let _entry = self.entry.lock().unwrap();
        self.put_out(id)
    }

    fn put_out(&self, id: &DeviceId) -> Result<(), String> {
        let a = self.book.revoke(id)?.ok_or("no such client")?;
        self.desk.forget(id);
        self.gone(id, &a);
        Ok(())
    }

    /// Put every one out, and whoever is on the way in.
    pub fn disconnect_all(&self) -> Result<(), String> {
        let _entry = self.entry.lock().unwrap();
        self.desk.shut();
        for (id, a) in self.book.revoke_all()? {
            self.gone(&id, &a);
        }
        Ok(())
    }

    /// Take from a client what `grant` and `removes` leave out, and void what
    /// it was approved for before. Whether anything went.
    pub fn narrow(&self, id: &DeviceId, grant: &worktrees_core::authz::Grant, removes: bool) -> Result<bool, String> {
        let _entry = self.entry.lock().unwrap();
        let took = self.book.narrow(id, grant, removes)?;
        if took {
            self.desk.forget(id);
            self.audit.mcp("narrowed", json!({ "client": id.as_str(), "grant": self.book.grant(id), "removes": self.book.removes(id) }));
        }
        Ok(took)
    }

    fn gone(&self, id: &DeviceId, a: &clientinbox::ClientAddress) {
        clientinbox::close_at(self.ctx.workspaces_dir(), a, id.as_str());
        self.audit.mcp("removed", json!({ "client": id.as_str() }));
    }

    /// Sign out every client whose passkey is not enrolled any more: one
    /// removed while a write failed.
    fn end_orphans(&self) -> Result<(), String> {
        let gone = self.keys.ids().and_then(|k| self.book.sign_out_by(|p| !k.contains(p))).map_err(|e| format!("which passkeys the clients were approved with could not be checked: {e}"))?;
        self.ended(&gone);
        Ok(())
    }

    fn ended(&self, gone: &[(DeviceId, String)]) {
        for (id, _) in gone {
            self.audit.mcp("signed_out", json!({ "client": id.as_str(), "why": "the passkey that approved it was removed" }));
        }
    }

    /// The client's session, and those of clients that are gone dropped.
    fn session(&self, id: &DeviceId) -> Option<Arc<Session>> {
        let mut all = self.sessions.lock().unwrap();
        all.retain(|k, _| self.book.live(k));
        if !self.book.live(id) {
            return None;
        }
        if let Some(s) = all.get(id) {
            return Some(s.clone());
        }
        let caller = Caller::paired(PrincipalId::owner(), id.clone());
        let conn = self.clients.next_id();
        let au = Arc::new(ConnAudit::new(self.audit.clone(), conn, None, caller.clone()));
        let account = self.clients.account(conn, &caller, au.clone())?;
        let s = Arc::new(Session { caller, id: id.clone(), account, au });
        all.insert(id.clone(), s.clone());
        Some(s)
    }

    /// One row, as this client: the resolver, the body and the audit record.
    /// What the log cannot record does not run, as for a paired device
    /// (`dispatch::audit_gate`, which sees no remote access behind this call).
    fn run(&self, s: &Session, cmd: &str, args: Value) -> Result<Value, Value> {
        let Value::Object(args) = args else { return Err(json!("arguments")) };
        let cap = |r: &super::dispatch::Row| r.cap.or(super::dispatch::client_cap(cmd));
        if super::dispatch::row(cmd).is_some_and(|r| cap(r) != Some(worktrees_core::authz::Capability::Read)) {
            self.recorded()?;
        }
        // A place it makes is its own to hear from.
        let ctx = match self.book.address(&s.id) {
            Some(a) => self.ctx.started_from(worktrees_core::ui::StartedFrom::Client { name: a.name().into(), address: a.text() }),
            None => self.ctx.clone(),
        };
        let call = self.clients.call_without_socket(&ctx, &s.caller, self.book.clone());
        conn::run(&call, &s.au, cmd, &Args(args))
    }

    /// Whether an act of a client's can be recorded now. Asked by `run`, and
    /// by each tool that acts through no row and makes its own record.
    pub(super) fn recorded(&self) -> Result<(), Value> {
        if self.audit.healthy() {
            return Ok(());
        }
        Err(json!("the host cannot write its audit log, so nothing but reading is allowed: tell the user"))
    }

    /// One message from client `id`, already proved to be it. Blocks for as
    /// long as its tool does.
    pub fn handle(&self, id: &DeviceId, msg: &Value) -> Reply {
        let Some(m) = msg.as_object() else {
            return Reply::Bad(rpc_err(Value::Null, -32600, "one JSON-RPC message, not a batch"));
        };
        let Some(method) = m.get("method").and_then(Value::as_str) else {
            // A client's own answer: this endpoint asks nothing.
            let answers = m.contains_key("result") || m.contains_key("error");
            return if answers { Reply::Accepted } else { Reply::Bad(rpc_err(Value::Null, -32600, "no method")) };
        };
        let rid = match m.get("id") {
            None => return Reply::Accepted,
            Some(v @ (Value::String(_) | Value::Number(_))) => v.clone(),
            Some(_) => return Reply::Bad(rpc_err(Value::Null, -32600, "id must be a string or a number")),
        };
        let params = m.get("params").cloned().unwrap_or_else(|| json!({}));
        let (grant, removes) = (self.book.grant(id), self.book.removes(id));
        let result = match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                json!({
                    "protocolVersion": mcp::negotiate(asked),
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "worktrees", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": tools::INSTRUCTIONS,
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools::offered(&grant, removes) }),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                // A tool the grant does not hold is not there: the list it was
                // sent does not have it either.
                if !tools::offered(&grant, removes).iter().any(|t| t["name"] == name) {
                    return Reply::Json(rpc_err(rid, -32602, "no such tool"));
                }
                let args = match params.get("arguments") {
                    None | Some(Value::Null) => json!({}),
                    Some(v) => v.clone(),
                };
                match self.session(id) {
                    Some(s) => tools::call(self, &s, name, &args),
                    None => mcp::text_err("this client is no longer connected"),
                }
            }
            _ => return Reply::Json(rpc_err(rid, -32601, "method not found")),
        };
        Reply::Json(json!({ "jsonrpc": "2.0", "id": rid, "result": result }))
    }

    /// Room for one more `wait`, given back when dropped.
    fn wait_slot(&self) -> Option<WaitSlot<'_>> {
        let took = self.waits.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < WAITS_MAX).then_some(n + 1));
        took.is_ok().then_some(WaitSlot(&self.waits))
    }
}

struct WaitSlot<'a>(&'a AtomicUsize);

impl Drop for WaitSlot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}
