//! `worktrees serve call | remote | pair` — console clients of the RUNNING
//! serve (Phase 2 §2.2, §4.1). Each reads `serve.json` from the config dir,
//! connects to `127.0.0.1:<port>` with the app's own `Origin` (§2.6: a native
//! local client sends it, as engine.rs's probe does), completes handshake v1
//! — the token is the HMAC key and never sent — and makes its requests. It
//! holds exactly the authority every loopback client already holds: whoever
//! can read the 0600 serve.json is the owner on the console.
//!
//! The shape is `serve_bin.rs::connect`'s, kept small on purpose; the remote
//! side's v1 client lives in `crates/worktrees-remote` (follow-up: unify).

use std::io::{BufRead, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocket};
use tokio_tungstenite::tungstenite::Message;
use worktrees_core::render::error_line;

use super::{policy, servefile};

pub const USAGE: &str = "\
usage: riverpup serve call <command> [json-args] [--config-dir DIR]
       riverpup serve remote on <address> [--iface IF] [--port N] [--advertise on|off] [--config-dir DIR]
       riverpup serve remote off | status | advertise on|off [--config-dir DIR]
       riverpup serve web on [--login LOGIN] [--https-port N] [--config-dir DIR]
       riverpup serve web off | status | enroll | remove <passkey-id> | sign-out [--config-dir DIR]
       riverpup serve mcp on (--tailnet | --public) [--https-port N] [--config-dir DIR]
       riverpup serve mcp connect <name> [--as <client-id>] [--can see,organize,talk,answer] [--removes]
                            [--projects NAME[,NAME…]] [--config-dir DIR]
       riverpup serve mcp off | status | cancel | remove <client-id> [--config-dir DIR]
       riverpup serve push key-import <file.p8> --key-id ID --team-id ID [--config-dir DIR]
       riverpup serve push key-remove | status | dry-run on|off [--config-dir DIR]
       riverpup serve push security <device-id> on|off [--config-dir DIR]
       riverpup serve pair (--projects ROOT[,ROOT…] | --all-projects)
                            [--preset observe|operate|drive] [--caps CAP[,CAP…]] [--admin]
                            [--expiry 30d|never|<YYYY-MM-DDTHH:MM:SSZ>] [--config-dir DIR]
       riverpup serve pair (--invite NAME | --guest ID) [--expiry …] [--config-dir DIR]

Console clients of the running `riverpup serve` (the one serve.json in the
config dir names). `remote on` turns remote access on, on one private address
of this host (§4.1); `remote off` is the kill switch: every device's
connection, the listener and any pairing window, at once. `remote advertise
off` keeps this host from announcing itself over mDNS on the LAN — set it
before `remote on` and nothing is ever announced; it is on unless you turn it
off (§4.7), and it is remembered.

`web` is web access: this host's app, in a browser, over the tailnet
(docs/proposals/web-edition.md). `web on` sets up Tailscale Serve itself and
lets in ONE tailnet login; with none given it takes the tailnet's only login
that owns a device, and asks you to name one when there are more. Every
browser then needs a passkey: `web enroll` prints a one-use link (and its QR),
good for two minutes, and once a browser has used it shows the code that
browser shows and asks you to allow it. `web off` ends every web session and
removes the Serve mapping. Settings → Web access in the app does the same.

`push` is notifications, at this console only. `key-import` takes the team's
APNs key from a `.p8` you name here; nothing reads it back. `dry-run on` seals
each push and logs that it did instead of calling Apple, until serve restarts.
`security` lets one of the owner's devices hear this host's security alerts.
Pushes need remote access on and serve running: an app-owned serve stops after
the app quits, and then nothing is sent.

`pair` opens a pairing window over remote access (turn it on first): it prints
the QR and the link (`riverpup remote pair '<link>'` on the other machine
takes it), then the six-digit code the device shows, and asks you to allow
it. The scope comes first: name the projects, or --all-projects. The preset
is Observe (read) unless you choose another; drive is read, write, answer,
instruct and stream, and a device holding it can run commands here as you.

`pair --invite NAME` pairs ANOTHER person's device as a guest (group chat):
NAME is a new guest, created when you allow the device; `--guest ID` pairs a
further device of a guest you have (`riverpup serve call guests_list`). A
guest holds no project: only what you share with them (`share_create`), your
lane names unless you hide a project (`guest_places_hide`), and asking you
for a share. A devices.json that names a guest is refused WHOLE by a
Riverpup from before guests, your own devices included.

Each share has a thread beside it, between you and the guests you let in:
`riverpup serve call thread_post '{\"share\": \"s_…\", \"id\": \"m-1\", \"text\": \"…\"}'`
posts as you (pick a new id per post; the same id again returns the first
post instead of making a second), and `thread_read '{\"share\": \"s_…\",
\"after\": 0}'` reads a page. Nothing in a thread reaches an agent. Stop
sharing (`share_stop`) deletes it.";

/// One console connection.
pub struct Console {
    ws: WebSocket<TcpStream>,
    next: u64,
}

impl Console {
    pub fn connect(config_dir: &Path) -> Result<Console, String> {
        let sf = servefile::read(config_dir).ok_or_else(|| {
            format!("no `riverpup serve` is running for {} (no serve.json there); start one with `riverpup serve`", config_dir.display())
        })?;
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, sf.port));
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| format!("serve on {addr}: {e}"))?;
        s.set_read_timeout(Some(Duration::from_secs(30))).map_err(|e| e.to_string())?;
        let origin = policy::BUILTIN_ORIGINS[0];
        let req = format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: {origin}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
            sf.port
        );
        s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            match s.read(&mut b) {
                Ok(1) => head.push(b[0]),
                _ => return Err("serve closed the connection during the upgrade".into()),
            }
        }
        if !head.starts_with(b"HTTP/1.1 101 ") {
            return Err("serve refused the upgrade".into());
        }
        let mut ws = WebSocket::from_raw_socket(s, Role::Client, None);
        let cn = servefile::nonce();
        ws.send(Message::text(json!({ "hello": cn }).to_string())).map_err(|e| e.to_string())?;
        let sn = read_json(&mut ws)?["challenge"].as_str().ok_or("serve sent no challenge")?.to_string();
        let proof = policy::client_proof_for(&sf.token, &cn, &sn);
        ws.send(Message::text(json!({ "auth": proof }).to_string())).map_err(|e| e.to_string())?;
        let ok = read_json(&mut ws).map_err(|_| "serve refused the handshake (is serve.json current?)".to_string())?;
        if ok["ok"] != json!(true) || ok["proof"] != json!(policy::server_proof(&sf.token, &cn, &sn)) {
            return Err("whatever answers on serve's port did not prove it is serve".into());
        }
        if ok["version"] != json!(env!("CARGO_PKG_VERSION")) {
            return Err(format!("serve is v{}, this CLI is v{}", ok["version"].as_str().unwrap_or("?"), env!("CARGO_PKG_VERSION")));
        }
        Ok(Console { ws, next: 1 })
    }

    /// One request; events and channel frames on the way are skipped.
    pub fn call(&mut self, cmd: &str, args: Value) -> Result<Value, Value> {
        let id = self.next;
        self.next += 1;
        let req = json!({ "id": id, "cmd": cmd, "args": args }).to_string();
        self.ws.send(Message::text(req)).map_err(|e| Value::from(e.to_string()))?;
        loop {
            let v = read_json(&mut self.ws).map_err(Value::from)?;
            if v.get("id") != Some(&json!(id)) {
                continue;
            }
            if let Some(ok) = v.get("ok") {
                return Ok(ok.clone());
            }
            return Err(v.get("err").cloned().unwrap_or(Value::Null));
        }
    }
}

fn read_json(ws: &mut WebSocket<TcpStream>) -> Result<Value, String> {
    loop {
        match ws.read().map_err(|e| e.to_string())? {
            Message::Text(t) => return serde_json::from_str(t.as_str()).map_err(|e| e.to_string()),
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) | Message::Binary(_) => continue,
            Message::Close(_) => return Err("serve closed the connection".into()),
        }
    }
}

fn err_text(e: &Value) -> String {
    e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string())
}

/// `--config-dir DIR` out of `args`, or the desktop app's own, moved from its
/// name before Riverpup's when that is where it still is.
fn config_dir(args: &mut Vec<String>) -> Result<PathBuf, String> {
    let dir = match args.iter().position(|a| a == "--config-dir") {
        Some(i) => {
            let v = args.get(i + 1).cloned().ok_or("--config-dir needs a directory")?;
            args.drain(i..=i + 1);
            PathBuf::from(v)
        }
        None => worktrees_api::hostenv::default_config_dir(),
    };
    Ok(super::adopt_config_dir(&dir))
}

/// The value after `flag`, taken out of `args`.
fn take(args: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == flag) {
        Some(i) => {
            let v = args.get(i + 1).cloned().ok_or_else(|| format!("{flag} needs a value"))?;
            args.drain(i..=i + 1);
            Ok(Some(v))
        }
        None => Ok(None),
    }
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    match args.iter().position(|a| a == flag) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

fn fail(msg: &str) -> i32 {
    eprintln!("{}", error_line(msg));
    1
}

/// `worktrees serve call|remote|pair …`; `None` when `args` is none of them.
pub fn dispatch(args: &[String]) -> Option<i32> {
    let (sub, rest) = args.split_first()?;
    let mut rest = rest.to_vec();
    if rest.iter().any(|a| a == "-h" || a == "--help") && matches!(sub.as_str(), "call" | "remote" | "pair" | "push" | "web" | "mcp") {
        println!("{USAGE}");
        return Some(0);
    }
    let run = match sub.as_str() {
        "call" => call(&mut rest),
        "remote" => remote(&mut rest),
        "pair" => pair(&mut rest),
        "push" => push(&mut rest),
        "web" => web(&mut rest),
        "mcp" => mcp(&mut rest),
        _ => return None,
    };
    Some(run.unwrap_or_else(|e| {
        let code = fail(&e);
        if e.starts_with("usage") {
            eprintln!("{USAGE}");
        }
        code
    }))
}

fn call(args: &mut Vec<String>) -> Result<i32, String> {
    let dir = config_dir(args)?;
    let (cmd, json_args) = match args.as_slice() {
        [cmd] => (cmd.clone(), json!({})),
        [cmd, a] => (cmd.clone(), serde_json::from_str::<Value>(a).map_err(|e| format!("json-args: {e}"))?),
        _ => return Err("usage: riverpup serve call <command> [json-args]".into()),
    };
    let mut c = Console::connect(&dir)?;
    match c.call(&cmd, json_args) {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            Ok(0)
        }
        Err(e) => Ok(fail(&err_text(&e))),
    }
}

fn push(args: &mut Vec<String>) -> Result<i32, String> {
    let dir = config_dir(args)?;
    let key_id = take(args, "--key-id")?;
    let team_id = take(args, "--team-id")?;
    let on_off = |w: &str| match w {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("usage: on or off".to_string()),
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (cmd, a) = match words.as_slice() {
        ["key-import", p8] => {
            let (Some(k), Some(t)) = (key_id, team_id) else { return Err("usage: riverpup serve push key-import <file.p8> --key-id ID --team-id ID".into()) };
            let p8 = std::fs::canonicalize(p8).map_err(|e| format!("{p8}: {e}"))?;
            ("push_key_import", json!({ "p8": p8, "key_id": k, "team_id": t }))
        }
        ["key-remove"] => ("push_key_remove", json!({})),
        ["status"] => ("push_status", json!({})),
        ["dry-run", w] => ("push_dry_run", json!({ "on": on_off(w)? })),
        ["security", id, w] => ("push_allow_security", json!({ "id": id, "allowed": on_off(w)? })),
        _ => return Err("usage: riverpup serve push key-import|key-remove|status|dry-run|security".into()),
    };
    let mut c = Console::connect(&dir)?;
    match c.call(cmd, a) {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            Ok(0)
        }
        Err(e) => Ok(fail(&err_text(&e))),
    }
}

fn remote(args: &mut Vec<String>) -> Result<i32, String> {
    let dir = config_dir(args)?;
    let iface = take(args, "--iface")?;
    let port = take(args, "--port")?.map(|p| p.parse::<u16>().map_err(|_| format!("--port {p:?}: not a port number"))).transpose()?;
    let advertise = match take(args, "--advertise")?.as_deref() {
        None => None,
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some(other) => return Err(format!("--advertise {other:?}: on or off")),
    };
    let (cmd, a) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["on", addr] => ("remote_enable", json!({ "address": addr, "iface": iface, "port": port, "advertise": advertise })),
        ["off"] => ("remote_disable", json!({})),
        ["status"] | [] => ("remote_status", json!({})),
        ["advertise", "on"] => ("remote_advertise", json!({ "on": true })),
        ["advertise", "off"] => ("remote_advertise", json!({ "on": false })),
        _ => return Err("usage: riverpup serve remote on <address> | off | status | advertise on|off".into()),
    };
    let mut c = Console::connect(&dir)?;
    match c.call(cmd, a) {
        Ok(st) => {
            print_status(&st);
            Ok(0)
        }
        Err(e) => Ok(fail(&err_text(&e))),
    }
}

fn web(args: &mut Vec<String>) -> Result<i32, String> {
    let dir = config_dir(args)?;
    let login = take(args, "--login")?;
    let https_port = take(args, "--https-port")?.map(|p| p.parse::<u16>().map_err(|_| format!("--https-port {p:?}: not a port number"))).transpose()?;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut c = Console::connect(&dir)?;
    let (cmd, a) = match words.as_slice() {
        ["on"] => {
            let login = match login {
                Some(l) => l,
                None => {
                    let st = c.call("web_status", json!({})).map_err(|e| err_text(&e))?;
                    let logins: Vec<String> = st["tailscale"]["logins"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
                    match logins.as_slice() {
                        [one] => {
                            if !ask_yes(&format!("Let {one} in (the tailnet's one login with a device)? [y/N] "), worktrees_core::sysclock::now_epoch() + 300) {
                                return Ok(fail("not turned on"));
                            }
                            one.clone()
                        }
                        [] => return Ok(fail("no login on this tailnet owns a device that could open the page; is Tailscale up?")),
                        many => return Ok(fail(&format!("more than one login owns a device here; name one with --login: {}", many.join(", ")))),
                    }
                }
            };
            ("web_enable", json!({ "login": login, "https_port": https_port }))
        }
        ["off"] => ("web_disable", json!({})),
        ["status"] | [] => ("web_status", json!({})),
        ["sign-out"] => ("web_sign_out_all", json!({})),
        ["remove", id] => ("web_passkey_remove", json!({ "id": id })),
        ["enroll"] => return web_enroll(&mut c),
        _ => return Err("usage: riverpup serve web on [--login LOGIN] | off | status | enroll | remove <passkey-id> | sign-out".into()),
    };
    match c.call(cmd, a) {
        Ok(st) => {
            for app in st["signed_out"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                println!("signed out: {app}, a Claude app this passkey approved");
            }
            print_web_status(&st);
            Ok(0)
        }
        Err(e) => Ok(fail(&err_text(&e))),
    }
}

/// A client's permissions as the CLI names them, and as a grant does.
const CAN: [(&str, &str); 4] = [("see", "read"), ("organize", "write"), ("talk", "instruct"), ("answer", "answer")];

/// `serve mcp`: the endpoint Claude's apps connect to.
fn mcp(args: &mut Vec<String>) -> Result<i32, String> {
    let dir = config_dir(args)?;
    let https_port = take(args, "--https-port")?.map(|p| p.parse::<u16>().map_err(|_| format!("--https-port {p:?}: not a port number"))).transpose()?;
    let (tailnet, public, removes) = (take_flag(args, "--tailnet"), take_flag(args, "--public"), take_flag(args, "--removes"));
    let (client, can, projects) = (take(args, "--as")?, take(args, "--can")?, take(args, "--projects")?);
    let list = |s: String| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let usage = "usage: riverpup serve mcp on (--tailnet | --public) [--https-port N] | connect <name> [--as <client-id>] [--can see,organize,talk,answer] [--removes] [--projects NAME,…] | off | status | cancel | remove <client-id> | remove-all";
    let (cmd, a) = match words.as_slice() {
        ["on"] if tailnet != public => {
            if public && !ask_yes("This puts the MCP address on the internet. Only clients you approve with a passkey can use it. Go on? [y/N] ", worktrees_core::sysclock::now_epoch() + 300) {
                return Ok(fail("not turned on"));
            }
            ("remote_mcp_enable", json!({ "reach": if public { "public" } else { "tailnet" }, "https_port": https_port }))
        }
        ["connect", name] => {
            let can = can.map_or_else(|| vec!["see".to_string(), "organize".into()], list);
            let can = can.iter().map(|c| CAN.iter().find(|(w, _)| w == c).map(|(_, g)| *g).ok_or_else(|| format!("--can {c:?}: see, organize, talk or answer"))).collect::<Result<Vec<_>, _>>()?;
            ("remote_mcp_connect", json!({ "name": name, "client": client, "can": can, "projects": projects.map(list), "removes": removes }))
        }
        ["off"] => ("remote_mcp_disable", json!({})),
        ["cancel"] => ("remote_mcp_connect_cancel", json!({})),
        ["remove", id] => ("remote_mcp_client_remove", json!({ "id": id })),
        ["remove-all"] => ("remote_mcp_clients_remove_all", json!({})),
        ["status"] | [] => ("remote_mcp_status", json!({})),
        _ => return Err(usage.into()),
    };
    let mut c = Console::connect(&dir)?;
    match c.call(cmd, a) {
        Ok(st) => {
            print_mcp_status(&st);
            Ok(0)
        }
        Err(e) => Ok(fail(&err_text(&e))),
    }
}

fn print_mcp_status(st: &Value) {
    match (st["on"] == json!(true), st["url"].as_str()) {
        (true, Some(url)) => println!("remote MCP: on, at {url} ({})", if st["reach"] == json!("public") { "public" } else { "this tailnet only" }),
        (true, None) => println!("remote MCP: on but not serving"),
        _ => println!("remote MCP: off"),
    }
    if let Some(e) = st["error"].as_str() {
        println!("  {e}");
    }
    let lines = |v: &Value| v["words"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|w| println!("      {w}"));
    if st["door"].is_object() {
        let d = &st["door"];
        println!("  letting in {} for {} s more: add the address above in Claude, then approve with your passkey", d["name"].as_str().unwrap_or("?"), d["ends_in"]);
        lines(d);
    }
    // Not the code itself: an agent may be reading this.
    for w in st["waiting"].as_array().into_iter().flatten() {
        println!("  {} waits for its code: it is in the app, Settings → Remote → Remote MCP", w["name"].as_str().unwrap_or("?"));
    }
    if let Some(n) = st["removals"].as_array().map(Vec::len).filter(|n| *n > 0) {
        println!("  {n} removal{} asked for by a Claude app wait{} for you in the app, Settings → Remote → Remote MCP", if n == 1 { "" } else { "s" }, if n == 1 { "s" } else { "" });
    }
    for c in st["clients"].as_array().into_iter().flatten() {
        let (s, out) = (|k: &str| c[k].as_str().unwrap_or("?"), if c["signed_in"] == json!(true) { "" } else { " — signed out; connect it again with --as" });
        println!("  {}  {}  {}{out}", s("id"), s("name"), s("address"));
        lines(c);
    }
}

/// `web enroll`: the link and its QR, then the browser's code and a yes.
fn web_enroll(c: &mut Console) -> Result<i32, String> {
    let e = match c.call("web_enroll", json!({})) {
        Ok(v) => v,
        Err(e) => return Ok(fail(&err_text(&e))),
    };
    let link = e["link"].as_str().unwrap_or_default().to_string();
    let id = e["id"].as_str().unwrap_or_default().to_string();
    let by = worktrees_core::sysclock::now_epoch() + e["expires_in"].as_i64().unwrap_or(120);
    // SAFETY: a handler that only stores to an atomic. Without it ^C killed
    // the CLI and left the enrollment pending until it ran out.
    unsafe { libc::signal(libc::SIGINT, on_sigint as *const () as libc::sighandler_t) };
    print_qr(&link);
    println!("{link}
");
    println!("Open it on the device that will hold the passkey, within two minutes. It works once.");
    loop {
        if INTERRUPTED.load(Ordering::SeqCst) {
            let _ = c.call("web_enroll_cancel", json!({}));
            return Ok(fail("cancelled"));
        }
        let st = c.call("web_status", json!({})).map_err(|e| err_text(&e))?;
        let en = &st["enrollment"];
        if en["id"].as_str() != Some(id.as_str()) {
            return Ok(fail("the enrollment was replaced or cancelled"));
        }
        match en["stage"].as_str() {
            Some("pending") => {
                let code = en["code"].as_str().unwrap_or("??????");
                let name = en["name"].as_str().unwrap_or("a passkey");
                println!("A browser is adding a passkey ({name}). It shows the code {code}.");
                let allow = ask_yes("Does that browser show the same code, and is it yours? Allow [y/N] ", by);
                let r = c.call("web_enroll_decide", json!({ "id": id, "allow": allow })).map_err(|e| err_text(&e))?;
                if allow {
                    println!("Allowed: the passkey is enrolled.");
                    print_web_status(&r);
                    return Ok(0);
                }
                return Ok(fail("denied: nothing was enrolled"));
            }
            Some("expired") => return Ok(fail("the link ran out before a browser used it")),
            Some("denied") => return Ok(fail("the browser's passkey was refused: nothing was enrolled")),
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn print_web_status(st: &Value) {
    let ts = &st["tailscale"];
    let on = st["on"] == json!(true);
    match (on, st["serving"] == json!(true)) {
        (false, _) => println!("web access: off"),
        (true, true) => println!("web access: on, at {}", st["url"].as_str().unwrap_or("?")),
        (true, false) => println!("web access: on but not serving — {}", st["error"].as_str().unwrap_or("starting")),
    }
    if let Some(l) = st["login"].as_str() {
        println!("  allowed login: {l}");
    }
    if ts["installed"] == json!(false) {
        println!("  tailscale:     not installed");
    } else if ts["running"] != json!(true) {
        println!("  tailscale:     not connected ({})", ts["error"].as_str().or(ts["backend"].as_str()).unwrap_or("?"));
    } else {
        println!("  tailscale:     {}{}", ts["name"].as_str().unwrap_or("?"), if ts["https"] == json!(true) { "" } else { " (no HTTPS certificates: turn on HTTPS in the tailnet's DNS settings)" });
    }
    if st["web_root"] == json!(false) {
        println!("  frontend:      none (start serve with --web-root, or set RIVERPUP_WEB_ROOT)");
    }
    let keys = st["passkeys"].as_array().cloned().unwrap_or_default();
    println!("  passkeys:      {}", if keys.is_empty() { "none (`riverpup serve web enroll`)".to_string() } else { keys.len().to_string() });
    for k in keys {
        println!("    {}  {}", k["id"].as_str().unwrap_or("?"), k["name"].as_str().unwrap_or(""));
    }
    let n = st["sessions"].as_array().map(Vec::len).unwrap_or(0);
    if n > 0 {
        println!("  sessions:      {n} signed in (`riverpup serve web sign-out` ends them)");
    }
}

/// `remote_status`, for a person. An `owner` of "app" means the desktop app
/// started this serve, and quitting it stops serve — and remote access with
/// it (§9.3).
fn print_status(st: &Value) {
    let owned = st["owner"] == json!("app");
    let s = |k: &str| st[k].as_str().unwrap_or_default().to_string();
    match st["state"].as_str() {
        Some("off") => {
            println!("remote access: off");
            if st["advertise"] == json!(false) {
                println!("  advertising: off — this host will not announce itself on the LAN when remote access is on");
            }
        }
        Some("unreadable") => println!("remote access: off — {} (`riverpup serve remote off` removes it)", s("error")),
        Some("listening") => {
            println!("remote access: on, listening on {} ({}, {} mode)", s("at"), s("iface"), s("mode"));
            if let Some(pin) = st["pin"].as_str() {
                println!("  pin:          {pin}");
            }
            if let Some(code) = st["address_code"].as_str() {
                println!("  address code: {code}");
            }
            match (st["advertise"].as_bool(), st["advert"]["state"].as_str()) {
                (Some(false), _) => println!("  advertised:   no — switched off (`riverpup serve remote advertise on`)"),
                (_, Some("registered")) => println!("  advertised:   yes, on the LAN as {}", st["advert"]["host"].as_str().unwrap_or("?")),
                _ => println!("  advertised:   no — {}", st["advert"]["why"].as_str().unwrap_or("not registered")),
            }
            if owned {
                println!("  quitting Riverpup turns remote access off (the app started this serve)");
            }
            println!("  `riverpup serve remote off` turns it off now, closing every device's connection");
        }
        Some(other) => {
            println!("remote access: on, {other} — {}", st["paused"].as_str().or(st["error"].as_str()).unwrap_or("waiting for its address"));
        }
        None => println!("{st}"),
    }
    if let Some(q) = st["question"].as_object() {
        println!("  {}", q.get("text").and_then(Value::as_str).unwrap_or_default());
        if let Some(a) = q.get("use_address").and_then(Value::as_str).filter(|a| !a.is_empty()) {
            println!("  use this address: `riverpup serve remote on {a}`; keep it off: `riverpup serve remote off`");
        }
    }
    if let Some(w) = st["warning"].as_str() {
        println!("  note: {w}");
    }
}

/// The capability sets the pairing dialog offers (§3.1).
fn preset(name: &str) -> Result<&'static [&'static str], String> {
    match name {
        "observe" => Ok(&["read"]),
        "operate" => Ok(&["read", "write"]),
        "drive" => Ok(&["read", "write", "answer", "instruct", "stream"]),
        other => Err(format!("--preset {other:?}: observe, operate or drive")),
    }
}

/// `30d`, `never`, or an RFC 3339 time, as `pair_begin` takes an expiry.
fn expiry(s: &str) -> Result<Value, String> {
    if s == "never" {
        return Ok(json!("never"));
    }
    if let Some(n) = s.strip_suffix('d') {
        let n: u32 = n.parse().map_err(|_| format!("--expiry {s:?}: Nd, never, or YYYY-MM-DDTHH:MM:SSZ"))?;
        return Ok(json!({ "idle_days": n }));
    }
    Ok(json!({ "until": s }))
}

/// Interrupted by ^C: the window is cancelled on the way out.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_sigint(_: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

fn pair(args: &mut Vec<String>) -> Result<i32, String> {
    let dir = config_dir(args)?;
    let preset_name = take(args, "--preset")?;
    let caps_arg = take(args, "--caps")?;
    let projects_arg = take(args, "--projects")?;
    let all = take_flag(args, "--all-projects");
    let admin = take_flag(args, "--admin");
    let expiry_arg = take(args, "--expiry")?;
    let invite_name = take(args, "--invite")?;
    let guest_id = take(args, "--guest")?;
    if !args.is_empty() {
        return Err(format!("usage: unexpected {:?}", args[0]));
    }
    let invite = match (invite_name, guest_id) {
        (Some(_), Some(_)) => return Err("--invite or --guest, not both".into()),
        (Some(n), None) => Some(json!({ "name": n })),
        (None, Some(g)) => Some(json!({ "guest": g })),
        (None, None) => None,
    };
    if invite.is_some() && (caps_arg.is_some() || preset_name.is_some() || projects_arg.is_some() || all || admin) {
        return Err("a guest's device holds no project and no capability but `guest`: --invite and --guest take no scope".into());
    }
    let mut caps: Vec<String> = match (&caps_arg, &preset_name) {
        (Some(_), Some(_)) => return Err("--caps or --preset, not both".into()),
        (Some(c), None) => c.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        (None, p) => preset(p.as_deref().unwrap_or("observe"))?.iter().map(|s| s.to_string()).collect(),
    };
    if admin && !caps.iter().any(|c| c == "admin") {
        caps.push("admin".into());
    }
    // §2.2 step 1: a scope is always chosen, never inherited.
    let projects = match (projects_arg, all) {
        _ if invite.is_some() => json!([]),
        (Some(_), true) => return Err("--projects or --all-projects, not both".into()),
        (None, false) => return Err("usage: name the projects this device may reach (--projects ROOT,…) or --all-projects".into()),
        (None, true) => json!("*"),
        (Some(p), false) => {
            let roots: Result<Vec<String>, String> = p
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|r| std::fs::canonicalize(r.trim()).map(|c| c.to_string_lossy().into_owned()).map_err(|e| format!("{r}: {e}")))
                .collect();
            json!(roots?)
        }
    };
    let expiry = expiry_arg.as_deref().map(expiry).transpose()?.unwrap_or(Value::Null);
    let mut c = Console::connect(&dir)?;
    let st = c.call("remote_status", json!({})).map_err(|e| err_text(&e))?;
    if st["state"] != json!("listening") {
        return Err(format!(
            "remote access is {}: a device pairs over it, so turn it on first (`riverpup serve remote on <address>`)",
            st["state"].as_str().unwrap_or("off")
        ));
    }
    let begin = match &invite {
        Some(i) => json!({ "invite": i, "expiry": expiry }),
        None => json!({ "caps": caps, "projects": projects, "expiry": expiry }),
    };
    let w = c.call("pair_begin", begin).map_err(|e| err_text(&e))?;
    let uri = w["uri"].as_str().ok_or("pair_begin answered no link")?.to_string();
    // SAFETY: a handler that only stores to an atomic.
    unsafe { libc::signal(libc::SIGINT, on_sigint as *const () as libc::sighandler_t) };
    print_qr(&uri);
    println!("Pairing link (paste it on a device with no camera: `riverpup remote pair '<link>'`):\n\n  {uri}\n");
    let label = if caps.iter().any(|c| matches!(c.as_str(), "stream" | "instruct" | "answer")) {
        format!(" — can run commands on {} as you", w["host"].as_str().unwrap_or("this host"))
    } else {
        String::new()
    };
    match &invite {
        Some(i) => println!(
            "Scope: a guest ({}) — only what you share with them, and your unhidden lane names",
            i.get("name").or_else(|| i.get("guest")).and_then(Value::as_str).unwrap_or("?")
        ),
        None => println!("Scope: {} on {}{label}", caps.join(", "), if projects == json!("*") { "every project".to_string() } else { projects.to_string() }),
    }
    println!("The window closes in {} s, or after one attempt. ^C cancels it.\n", w["expires_at"].as_i64().map_or(120, |e| e - worktrees_core::sysclock::now_epoch()));
    let mut asked = false;
    loop {
        if INTERRUPTED.load(Ordering::SeqCst) {
            let _ = c.call("pair_cancel", json!({}));
            println!("Cancelled.");
            return Ok(130);
        }
        let s = c.call("pair_status", json!({})).map_err(|e| err_text(&e))?;
        match s["state"].as_str() {
            Some("pending") if !asked => {
                asked = true;
                let r = &s["request"];
                let code = r["code"].as_str().unwrap_or_default();
                let code = if code.len() == 6 { format!("{} {}", &code[..3], &code[3..]) } else { code.to_string() };
                let whose = r["invite"]["name"].as_str().map(|n| format!(" as {n}, a guest,")).unwrap_or_default();
                println!(
                    "{} ({}, from {}){whose} wants to pair · code {code}\nAllow only if this code is on the device right now.",
                    r["name"].as_str().unwrap_or("?"),
                    r["platform"].as_str().unwrap_or("?"),
                    r["peer"].as_str().unwrap_or("?"),
                );
                let by = s["decide_by"].as_i64().unwrap_or(0);
                let allow = ask_yes(&format!("Allow? [y/N] "), by);
                match c.call("pair_decide", json!({ "allow": allow })) {
                    Ok(Value::Null) => println!("Denied."),
                    Ok(rec) => println!("Paired: {} ({})", rec["name"].as_str().unwrap_or("?"), rec["id"].as_str().unwrap_or("?")),
                    Err(e) => println!("{}", err_text(&e)),
                }
            }
            Some("closed") => {
                let ended = s["ended"].as_str().unwrap_or("closed");
                if ended == "paired" {
                    return Ok(0);
                }
                println!("The window closed: {ended}.");
                return Ok(1);
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// A yes from the terminal before `by` (unix seconds), or no.
fn ask_yes(prompt: &str, by: i64) -> bool {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::stdin().lock().read_line(&mut line);
        let _ = tx.send(line);
    });
    let left = (by - worktrees_core::sysclock::now_epoch()).max(1) as u64;
    let deadline = Instant::now() + Duration::from_secs(left);
    loop {
        if INTERRUPTED.load(Ordering::SeqCst) {
            return false;
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(l) => return matches!(l.trim(), "y" | "Y" | "yes" | "Yes"),
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => continue,
            Err(_) => {
                println!("\nNo answer in time: the request runs out as a Deny.");
                return false;
            }
        }
    }
}

/// The link as a QR, two rows of modules per line of half blocks, for a
/// phone's camera. Dark modules are printed as the terminal's foreground, so
/// on a dark terminal the code is light on dark; phone cameras read either.
fn print_qr(uri: &str) {
    match qrcode::QrCode::with_error_correction_level(uri.as_bytes(), qrcode::EcLevel::M) {
        Ok(q) => {
            let art = q.render::<qrcode::render::unicode::Dense1x2>().quiet_zone(true).build();
            println!("{art}\n");
        }
        Err(e) => println!("(no QR: {e})\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_read_as_pair_begin_takes_them() {
        assert_eq!(expiry("30d").unwrap(), json!({ "idle_days": 30 }));
        assert_eq!(expiry("never").unwrap(), json!("never"));
        assert_eq!(expiry("2027-01-01T00:00:00Z").unwrap(), json!({ "until": "2027-01-01T00:00:00Z" }));
        assert!(expiry("xd").is_err());
        assert_eq!(preset("observe").unwrap(), &["read"]);
        assert_eq!(preset("drive").unwrap(), &["read", "write", "answer", "instruct", "stream"]);
        assert!(preset("god").is_err());
        let mut a: Vec<String> = ["x", "--config-dir", "/d", "--iface", "en0"].iter().map(|s| s.to_string()).collect();
        assert_eq!(config_dir(&mut a).unwrap(), PathBuf::from("/d"));
        assert_eq!(take(&mut a, "--iface").unwrap().as_deref(), Some("en0"));
        assert_eq!(a, vec!["x".to_string()]);
    }

    /// A link the window gives is one a QR can carry at level M.
    #[test]
    fn a_pairing_link_fits_a_qr() {
        let uri = format!("worktrees-pair:v1?addr=[fd00:1234:5678:9abc::1]:65535&pin={}&secret={}&host=Brets-MacBook-Pro&exp=1800000000", "a".repeat(64), "b".repeat(26));
        assert!(qrcode::QrCode::with_error_correction_level(uri.as_bytes(), qrcode::EcLevel::M).is_ok());
    }
}
