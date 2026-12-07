//! A small synchronous client for Codex's app-server protocol, over the unix
//! socket a lane's private `codex app-server --listen unix://…` makes.
//!
//! The transport is WebSocket (HTTP 101 upgrade, JSON-RPC text frames,
//! `initialize` then `initialized`), measured on 0.174.0
//! (`docs/proposals/codex-lane-launch-errors.md`, Revision 3). This module only
//! speaks it: what to ask is `codexlane` and its callers' business, and the
//! messages relied on are pinned in `codexproto`.
//!
//! One client is one connection and is NOT shared across threads: requests are
//! answered in order on it, and the notifications and server requests that
//! arrive while one waits are kept (`take_events`) for the caller to read.

use serde_json::{json, Value};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};
use tungstenite::{protocol::WebSocket, Message};

pub struct Rpc {
    ws: WebSocket<UnixStream>,
    next: u64,
    events: Vec<Value>,
}

fn io_timeout(e: &tungstenite::Error) -> bool {
    matches!(e, tungstenite::Error::Io(i) if matches!(i.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

impl Rpc {
    /// Connect to `sock`, upgrade, and complete the `initialize` handshake.
    /// Fails (never hangs) within about `timeout`.
    pub fn connect(sock: &Path, timeout: Duration) -> Result<Rpc, String> {
        let stream = UnixStream::connect(sock).map_err(|e| format!("{}: {e}", sock.display()))?;
        stream.set_read_timeout(Some(timeout)).ok();
        stream.set_write_timeout(Some(timeout)).ok();
        let (ws, _resp) = tungstenite::client("ws://localhost/", stream).map_err(|e| format!("websocket upgrade: {e}"))?;
        let mut rpc = Rpc { ws, next: 1, events: Vec::new() };
        rpc.call(
            "initialize",
            json!({"clientInfo": {"name": "worktrees", "title": "worktrees", "version": env!("CARGO_PKG_VERSION")}}),
            timeout,
        )?;
        rpc.notify("initialized", json!({}))?;
        Ok(rpc)
    }

    fn send(&mut self, v: &Value) -> Result<(), String> {
        self.ws.send(Message::text(v.to_string())).map_err(|e| format!("send: {e}"))
    }

    /// A notification (no id, no answer).
    pub fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.send(&json!({"method": method, "params": params}))
    }

    /// Answer a server request by its id (`result` is the method's response).
    pub fn respond(&mut self, id: &Value, result: Value) -> Result<(), String> {
        self.send(&json!({"id": id, "result": result}))
    }

    /// One request and its answer. Anything else that arrives first is kept.
    /// An error answer is `Err("<code>: <message>")`.
    pub fn call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"id": id, "method": method, "params": params}))?;
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("{method}: no answer in {} ms", timeout.as_millis()));
            }
            let Some(m) = self.read(left)? else { continue };
            if m.get("id") == Some(&json!(id)) && m.get("method").is_none() {
                return match m.get("error") {
                    Some(e) => Err(format!("{}: {}", e["code"], e["message"].as_str().unwrap_or("error"))),
                    None => Ok(m.get("result").cloned().unwrap_or(Value::Null)),
                };
            }
            self.events.push(m);
        }
    }

    /// The next message, waiting up to `wait`; `Ok(None)` when none came.
    pub fn read(&mut self, wait: Duration) -> Result<Option<Value>, String> {
        self.ws.get_ref().set_read_timeout(Some(wait.max(Duration::from_millis(1)))).ok();
        loop {
            match self.ws.read() {
                Ok(Message::Text(t)) => return serde_json::from_str(t.as_str()).map(Some).map_err(|e| format!("bad frame: {e}")),
                Ok(Message::Close(_)) => return Err("the server closed the connection".into()),
                Ok(_) => continue,
                Err(e) if io_timeout(&e) => return Ok(None),
                Err(e) => return Err(format!("read: {e}")),
            }
        }
    }

    /// Wait up to `wait` for a message `pick` accepts (anything else is kept).
    pub fn wait_for(&mut self, wait: Duration, mut pick: impl FnMut(&Value) -> bool) -> Result<Option<Value>, String> {
        if let Some(i) = self.events.iter().position(|m| pick(m)) {
            return Ok(Some(self.events.remove(i)));
        }
        let end = Instant::now() + wait;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            if let Some(m) = self.read(left)? {
                if pick(&m) {
                    return Ok(Some(m));
                }
                self.events.push(m);
            }
        }
    }

    /// Messages that arrived while a call waited, oldest first.
    pub fn take_events(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.events)
    }
}

/// Whether `sock` answers the WebSocket upgrade and `initialize` — the
/// readiness test for a server just started (the socket file can exist before
/// it accepts).
pub fn answers(sock: &Path, timeout: Duration) -> bool {
    Rpc::connect(sock, timeout).is_ok()
}
