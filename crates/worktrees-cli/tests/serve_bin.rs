//! `worktrees serve`, the binary, driven as a client would drive it.
//!
//! The in-process tests (`src/serve/tests.rs`) cover the socket; this covers
//! the PROCESS: the subcommand parses, writes `serve.json` where and how it
//! says, runs the host wiring, answers `list_workspace`, stamps its version on
//! the log's first line, and takes the file with it on SIGTERM. Hermetic by
//! environment: `HOME` and `XDG_CONFIG_HOME` point into the sandbox, so the
//! registry it lists is empty and nothing of the real machine is read or
//! written. The same position `tests/headless.rs` takes for the api crate —
//! only the public seam, which for a binary is its command line.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocket};
use tokio_tungstenite::tungstenite::Message;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_worktrees")
}

struct Sandbox {
    root: PathBuf,
    child: Option<Child>,
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("wt-serve-bin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["home", "xdg", "cfg"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        Sandbox { root, child: None }
    }
    fn cfg(&self) -> PathBuf {
        self.root.join("cfg")
    }
    fn serve_json(&self) -> PathBuf {
        self.cfg().join("serve.json")
    }
    fn log(&self) -> PathBuf {
        self.root.join("home/.cache/worktrees/serve.log")
    }

    /// Launch `serve` and wait for its serve.json. `SHELL=/bin/sh` keeps the
    /// login-shell PATH probe in `host::boot` quick; everything else of the
    /// environment is inherited, PATH included, so `git` still resolves.
    fn launch(&mut self, extra: &[&str]) -> Value {
        self.launch_with(extra, None)
    }

    /// `launch`, with variables of the test's own added to serve's environment.
    fn launch_env(&mut self, extra: &[&str], env: &[(&str, &str)]) -> Value {
        self.launch_full(extra, None, env)
    }

    /// `launch`, optionally with the child's SOFT open-file limit lowered
    /// first (the hard limit left as it is, the way launchd leaves it).
    fn launch_with(&mut self, extra: &[&str], soft_nofile: Option<libc::rlim_t>) -> Value {
        self.launch_full(extra, soft_nofile, &[])
    }

    fn launch_full(&mut self, extra: &[&str], soft_nofile: Option<libc::rlim_t>, env: &[(&str, &str)]) -> Value {
        let mut cmd = Command::new(bin());
        cmd.envs(env.iter().copied());
        if let Some(n) = soft_nofile {
            use std::os::unix::process::CommandExt;
            // SAFETY: getrlimit/setrlimit are async-signal-safe, and the
            // closure touches nothing else between fork and exec.
            unsafe {
                cmd.pre_exec(move || {
                    let mut rl = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                    if libc::getrlimit(libc::RLIMIT_NOFILE, &mut rl) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    rl.rlim_cur = n;
                    if libc::setrlimit(libc::RLIMIT_NOFILE, &rl) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        let child = cmd
            .arg("serve")
            .arg("--config-dir")
            .arg(self.cfg())
            .args(extra)
            .env("HOME", self.root.join("home"))
            .env("XDG_CONFIG_HOME", self.root.join("xdg"))
            .env("SHELL", "/bin/sh")
            // Host policy's env tier would outrank a test's file; hermetic.
            .env_remove("WORKTREES_CODEX_PERMISSIONS")
            .env_remove("WORKTREES_PI_PROJECT_TRUST")
            .env_remove("WORKTREES_AGENT_GUIDANCE")
            // `worktrees_bin()` honours this first, and a sandbox shell
            // exports it: a chat's server would name that binary, not ours.
            .env_remove("WORKTREES_CLI_BIN")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn worktrees serve");
        self.child = Some(child);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Ok(b) = std::fs::read(self.serve_json()) {
                if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                    if v["pid"].as_u64() == Some(self.pid() as u64) {
                        return v;
                    }
                }
            }
            if let Some(st) = self.child.as_mut().unwrap().try_wait().unwrap() {
                let mut err = String::new();
                let _ = self.child.as_mut().unwrap().stderr.take().unwrap().read_to_string(&mut err);
                panic!("serve exited early ({st}): {err}");
            }
            assert!(Instant::now() < deadline, "serve.json never appeared at {}", self.serve_json().display());
            // Tight, so a test that stops serve the moment it is up does so
            // within a few ms of the file appearing, not up to 50 ms later.
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn pid(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// A git repository under the sandbox, registered in the sandbox's OWN
    /// registry (`XDG_CONFIG_HOME` is the sandbox's): the canonical root.
    fn project(&self, name: &str) -> String {
        let dir = self.root.join("projects").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let ok = Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success();
        assert!(ok, "git init {}", dir.display());
        let root = std::fs::canonicalize(&dir).unwrap().to_string_lossy().into_owned();
        self.register(&root, name);
        root
    }

    /// `root` added to the sandbox's registry as `name`, by writing the file:
    /// no `add_project`, so nothing is adopted.
    fn register(&self, root: &str, name: &str) {
        let reg_dir = self.root.join("xdg/worktrees");
        std::fs::create_dir_all(&reg_dir).unwrap();
        let reg = reg_dir.join("projects.json");
        let mut v: Value = std::fs::read(&reg).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({ "version": 1, "projects": [] }));
        v["projects"].as_array_mut().unwrap().push(json!({ "root": root, "name": name }));
        std::fs::write(&reg, serde_json::to_vec(&v).unwrap()).unwrap();
    }

    /// SIGKILL: it cleans nothing up.
    fn kill(&mut self) {
        let mut child = self.child.take().unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
    }

    /// SIGTERM, then the exit status, within a bound.
    fn terminate(&mut self) -> std::process::ExitStatus {
        let pid = self.pid() as libc::pid_t;
        // SAFETY: our own child, by the pid `spawn` returned.
        assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
        let child = self.child.as_mut().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(st) = child.try_wait().unwrap() {
                return st;
            }
            assert!(Instant::now() < deadline, "serve did not exit on SIGTERM");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Connect, upgrade, authenticate. The handshake is written by hand so the
/// test states what it sends; the frames are tungstenite's sync codec.
fn connect(sf: &Value, origin: &str) -> WebSocket<TcpStream> {
    let port = sf["port"].as_u64().unwrap() as u16;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(
        format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {origin}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        .as_bytes(),
    )
    .unwrap();
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        let n = s.read(&mut b).unwrap();
        assert!(n > 0, "closed during the handshake: {:?}", String::from_utf8_lossy(&head));
        head.push(b[0]);
    }
    assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 101 "), "{}", String::from_utf8_lossy(&head));
    let mut ws = WebSocket::from_raw_socket(s, Role::Client, None);
    // Handshake v1, from the spec: the token is the HMAC key and never sent.
    let token = sf["token"].as_str().unwrap();
    let cn = fresh_hex32();
    ws.send(Message::text(json!({ "hello": cn }).to_string())).unwrap();
    let challenge: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
    let sn = challenge["challenge"].as_str().unwrap_or_else(|| panic!("no challenge: {challenge}")).to_string();
    let proof = |label: &str| spec_hmac(token.as_bytes(), format!("{label}{cn}\n{sn}").as_bytes());
    ws.send(Message::text(json!({ "auth": proof("worktrees-serve/v1/client\n") }).to_string())).unwrap();
    let reply: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert_eq!(reply["proof"], json!(proof("worktrees-serve/v1/server\n")), "the server's proof: {reply}");
    assert_eq!(reply["version"], json!(env!("CARGO_PKG_VERSION")));
    ws
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn fresh_hex32() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).unwrap();
    hex(&b)
}

/// HMAC-SHA256 by RFC 2104 over bare SHA-256 — the same independence from
/// the server's code as the in-process tests (keys here are 64 bytes, so
/// never longer than the block).
fn spec_hmac(key: &[u8], msg: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    assert!(key.len() <= 64);
    let mut k = [0u8; 64];
    k[..key.len()].copy_from_slice(key);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let inner = Sha256::new().chain_update(&ipad).chain_update(msg).finalize();
    hex(&Sha256::new().chain_update(&opad).chain_update(&inner[..]).finalize()[..])
}

fn rpc(ws: &mut WebSocket<TcpStream>, id: u64, cmd: &str, args: Value) -> Value {
    ws.send(Message::text(json!({ "id": id, "cmd": cmd, "args": args }).to_string())).unwrap();
    // Events may arrive between replies (the poll emits `places:changed`
    // within seconds of starting), and so may the frames of a terminal this
    // test attached; skip both for the reply with our id.
    loop {
        let v: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        if v["id"] == json!(id) {
            return v;
        }
        assert!(v.get("event").is_some() || v.get("channel").is_some(), "an unexpected frame: {v}");
    }
}

fn mode(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

/// OWASP M1: a launchd-started process begins at a SOFT limit of 256 open
/// files on macOS (hard unlimited), and 300 idle sockets were enough to deny
/// the user's own client. serve raises its soft limit at boot and says so.
#[test]
fn serve_raises_a_low_soft_open_file_limit_at_boot() {
    let mut sb = Sandbox::new("nofile");
    sb.launch_with(&[], Some(256));
    let log = std::fs::read_to_string(sb.log()).expect("serve.log");
    let line = log.lines().find(|l| l.contains("serve: open-file limit")).unwrap_or_else(|| panic!("no open-file limit line in:\n{log}"));
    let tail = line.split("serve: open-file limit ").nth(1).unwrap();
    let (old, new) = tail.split_once(" → ").unwrap_or_else(|| panic!("{line}"));
    assert_eq!(old, "256", "{line}");
    let new: u64 = new.trim().parse().unwrap_or_else(|_| panic!("{line}"));
    assert!(new > 256, "{line}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// serve.json is how a client, or whatever supervises serve, learns that it
/// is up, so from the moment the file exists a SIGTERM must be a clean stop:
/// exit 0, the file removed. The handler used to be installed only after the
/// file was written and the engine started, and a SIGTERM inside that window
/// took the default action — killed by the signal, serve.json left behind.
/// Two tests that stop serve straight after launching it lost that race on a
/// machine with no tmux.
#[test]
fn a_sigterm_as_soon_as_serve_json_exists_is_a_clean_stop() {
    let mut sb = Sandbox::new("earlyterm");
    for round in 0..10 {
        sb.launch(&[]);
        let st = sb.terminate();
        assert_eq!(st.code(), Some(0), "round {round}: {st}");
        assert!(!sb.serve_json().exists(), "round {round}: serve.json was left behind");
    }
}

/// Host policy is the ENGINE's (`worktrees_api::hostpolicy`: "only the engine
/// reads it; `boot` loads it at startup"), and `serve` is the engine. A host
/// that chose `ask` for Codex in Settings and then restarted serve must launch
/// lanes under `ask`, not under the default the file is there to override
/// (`auto-review`) — and the same for the auto-fetch cadence and the two
/// dock-shell switches.
///
/// The same boot carries the one-time migration from the app's ui-state.json:
/// a key the host lacks and the old file CHOSE (scrollback off) is copied; a
/// key the host holds is not (the cadence stays 60, not the stale 15); a
/// default there (per-tab history on) is not copied at all. And a set over
/// the socket persists before it answers, then takes effect.
#[test]
fn serve_loads_host_policy_at_boot() {
    let mut sb = Sandbox::new("hostpolicy");
    let policy = sb.cfg().join("host-policy.json");
    std::fs::write(&policy, r#"{"codex_permissions": "ask", "fetch_interval_min": 60}"#).unwrap();
    std::fs::write(
        sb.cfg().join("ui-state.json"),
        r#"{"fetch_interval_min": 15, "term_persist_scrollback": false, "term_per_tab_history": true}"#,
    )
    .unwrap();
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let r = rpc(&mut ws, 1, "get_codex_permissions", json!({}));
    assert_eq!(r["ok"], json!("ask"), "host-policy.json was not loaded at boot: {r}");
    let r = rpc(&mut ws, 2, "get_fetch_interval", json!({}));
    assert_eq!(r["ok"], json!(60), "the host's cadence, not ui-state.json's: {r}");
    let r = rpc(&mut ws, 3, "get_term_history_opts", json!({}));
    assert_eq!(r["ok"], json!({"persist_scrollback": false, "per_tab_history": true}), "{r}");
    let on_disk = || serde_json::from_slice::<Value>(&std::fs::read(&policy).unwrap()).unwrap();
    let v = on_disk();
    assert_eq!((v["fetch_interval_min"].clone(), v["term_persist_scrollback"].clone()), (json!(60), json!(false)), "{v}");
    assert!(v.get("term_per_tab_history").is_none(), "a default was copied: {v}");

    let r = rpc(&mut ws, 4, "set_term_history_opts", json!({"perTabHistory": false}));
    assert_eq!(r["ok"], Value::Null, "{r}");
    assert_eq!(on_disk()["term_per_tab_history"], json!(false));
    let r = rpc(&mut ws, 5, "get_term_history_opts", json!({}));
    assert_eq!(r["ok"], json!({"persist_scrollback": false, "per_tab_history": false}), "{r}");
    let r = rpc(&mut ws, 6, "set_fetch_interval", json!({"mins": 7}));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("unknown auto-fetch interval 7")), "{r}");
    assert_eq!(on_disk()["fetch_interval_min"], json!(60), "a refused cadence was written");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// Settings → Agent policy → Preset and Limits (docs/proposals/
/// settings-reorg.md §5, §6 item 1), end to end over the socket, in this
/// sandbox's own HOME and XDG_CONFIG_HOME: a fresh host reads as Balanced
/// (the shipped defaults); applying Cautious sends each value to its own home
/// through its own setter and records the name; a hand change is "modified"
/// and a one-key "back to preset" clears it; an unknown name or key is
/// refused before anything is set; the limits setter refuses what the guard
/// would ignore; and Balanced puts every value back.
#[test]
fn a_policy_preset_applies_through_each_setter_and_says_what_moved() {
    let mut sb = Sandbox::new("presets");
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let st = rpc(&mut ws, 1, "policy_preset_status", json!({}));
    assert_eq!((st["ok"]["name"].clone(), st["ok"]["modified"].clone()), (json!("balanced"), json!([])), "a fresh host is Balanced: {st}");

    let r = rpc(&mut ws, 2, "apply_policy_preset", json!({"name": "cautious"}));
    assert_eq!((r["ok"]["name"].clone(), r["ok"]["applied"]["name"].clone()), (json!("cautious"), json!("cautious")), "{r}");
    let policy: Value = serde_json::from_slice(&std::fs::read(sb.cfg().join("host-policy.json")).unwrap()).unwrap();
    assert_eq!((policy["codex_permissions"].clone(), policy["policy_preset"]["name"].clone()), (json!("ask"), json!("cautious")), "{policy}");
    assert_eq!(policy["kimi_permissions"], json!("ask"), "Cautious keeps Kimi asking: {policy}");
    let r = rpc(&mut ws, 100, "get_kimi_permissions", json!({}));
    assert_eq!((r["ok"]["value"].clone(), r["ok"]["source"].clone()), (json!("ask"), json!("host")), "{r}");
    let toml = std::fs::read_to_string(sb.root.join("xdg/worktrees/config.toml")).unwrap();
    assert!(toml.contains("weekly_warn_pct = 80") && toml.contains("max_live_agents = 2"), "{toml}");
    let guidance: Value = serde_json::from_slice(&std::fs::read(sb.root.join("xdg/worktrees/agent-guidance.json")).unwrap()).unwrap();
    assert_eq!(guidance["guard"], json!(true), "Cautious turns the guard on: {guidance}");
    let r = rpc(&mut ws, 3, "get_codex_permissions", json!({"detail": true}));
    assert_eq!((r["ok"]["value"].clone(), r["ok"]["source"].clone()), (json!("ask"), json!("host")), "{r}");
    let r = rpc(&mut ws, 4, "get_codex_permissions", json!({}));
    assert_eq!(r["ok"], json!("ask"), "without `detail`, the plain string older clients read: {r}");

    let r = rpc(&mut ws, 5, "set_codex_permissions", json!({"mode": "full"}));
    assert_eq!(r["ok"], Value::Null, "{r}");
    let st = rpc(&mut ws, 6, "policy_preset_status", json!({}));
    assert_eq!((st["ok"]["name"].clone(), st["ok"]["modified"].clone()), (json!("cautious"), json!(["codex_access"])), "{st}");
    let r = rpc(&mut ws, 7, "apply_policy_preset", json!({"name": "cautious", "keys": ["codex_access"]}));
    assert_eq!((r["ok"]["modified"].clone(), r["ok"]["current"]["codex_access"].clone()), (json!([]), json!("ask")), "{r}");

    let r = rpc(&mut ws, 8, "apply_policy_preset", json!({"name": "cautious", "keys": ["theme"]}));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("sets no 'theme'")), "{r}");
    let r = rpc(&mut ws, 9, "apply_policy_preset", json!({"name": "yolo"}));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("unknown policy preset")), "{r}");
    let r = rpc(&mut ws, 10, "policy_preset_status", json!({}));
    assert_eq!(r["ok"]["name"], json!("cautious"), "a refused apply set nothing: {r}");

    let r = rpc(&mut ws, 11, "set_limits", json!({"key": "max_live_agents", "value": 1001}));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("from 0 to 1000")), "{r}");
    let r = rpc(&mut ws, 12, "set_limits", json!({"key": "max_live.nobody", "value": 3}));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("no such provider")), "{r}");
    let r = rpc(&mut ws, 13, "set_limits", json!({"key": "max_live.claude", "value": 3}));
    assert_eq!((r["ok"]["explicit"]["max_live"]["claude"].clone(), r["ok"]["problems"].clone()), (json!(3), json!([])), "{r}");
    let r = rpc(&mut ws, 14, "limits_settings", json!({}));
    assert_eq!(r["ok"]["explicit"]["max_live_agents"], json!(2), "{r}");

    let r = rpc(&mut ws, 15, "apply_policy_preset", json!({"name": "balanced"}));
    let cur = &r["ok"]["current"];
    assert_eq!((cur["codex_access"].clone(), cur["main_guard"].clone(), cur["max_live_agents"].clone()), (json!("auto-review"), json!(false), Value::Null), "{r}");
    assert_eq!(cur["kimi_access"], json!("ask-when-needed"), "Balanced is the shipped default: {r}");
    let r = rpc(&mut ws, 16, "apply_policy_preset", json!({"name": "custom"}));
    assert_eq!((r["ok"]["applied"].clone(), r["ok"]["name"].clone()), (Value::Null, json!("balanced")), "Keep as custom forgets the name; the values still read as Balanced: {r}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// The crash-restart case (#525's reconnect). Before host policy the page
/// pushed the auto-fetch cadence and the terminal switches from effects keyed
/// on hydration and settings, and the app stays mounted across a reconnect, so
/// a serve started again after a crash ran on its boot defaults: auto-fetch
/// off, and scrollback persistence back ON, until the user next changed a
/// setting. Now a set persists before it answers, and boot loads it, so the
/// new serve holds what was set with no client pushing anything — and a stale
/// client copy in ui-state.json does not get a say either.
#[test]
fn a_serve_started_again_after_a_crash_holds_the_engine_policies_it_was_set() {
    let mut sb = Sandbox::new("hostpolicy-restart");
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let r = rpc(&mut ws, 1, "set_fetch_interval", json!({"mins": 15}));
    assert_eq!(r["ok"], Value::Null, "{r}");
    let r = rpc(&mut ws, 2, "set_term_history_opts", json!({"persistScrollback": false}));
    assert_eq!(r["ok"], Value::Null, "{r}");
    drop(ws);

    // A crash: SIGKILL, so nothing of serve's own exit path runs.
    let mut dead = sb.child.take().unwrap();
    dead.kill().unwrap();
    dead.wait().unwrap();
    std::fs::write(
        sb.cfg().join("ui-state.json"),
        r#"{"fetch_interval_min": 60, "term_persist_scrollback": true, "term_per_tab_history": true}"#,
    )
    .unwrap();

    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let r = rpc(&mut ws, 1, "get_fetch_interval", json!({}));
    assert_eq!(r["ok"], json!(15), "the restarted serve lost the cadence it was set: {r}");
    let r = rpc(&mut ws, 2, "get_term_history_opts", json!({}));
    assert_eq!(r["ok"], json!({"persist_scrollback": false, "per_tab_history": true}), "{r}");
    // Every set is a record in the audit log, which both serves append to
    // (§5.1): the two before the crash, and nothing since.
    let audit = std::fs::read_to_string(sb.cfg().join("audit.jsonl")).unwrap();
    let sets = audit
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|r| r["kind"] == "call" && r["cmd"].as_str().is_some_and(|c| c.starts_with("set_")))
        .count();
    assert_eq!(sets, 2, "only the two sets before the crash may set host policy:\n{audit}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// Keep awake on a Mac, through the binary and read back from the system: the
/// power assertion is this serve's, under its own name; a client that only
/// listens hears the change; OFF and a clean stop drop it; a SIGKILL drops it
/// too, and the next serve holds it again from host-policy.json.
#[cfg(target_os = "macos")]
#[test]
fn keep_awake_is_this_serves_own_assertion_and_ends_with_it() {
    fn asserted(pid: u32) -> bool {
        let out = Command::new("/usr/bin/pmset").args(["-g", "assertions"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(text.contains("Listed by owning process"), "{text}");
        text.lines().any(|l| l.contains(&format!("pid {pid}(")) && l.contains("PreventUserIdleSystemSleep") && l.contains("worktrees: Keep awake is on"))
    }
    let until = |pid: u32, want: bool| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while asserted(pid) != want {
            assert!(Instant::now() < deadline, "pid {pid}: the assertion never became {want}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let mut sb = Sandbox::new("keepawake");
    let policy = sb.cfg().join("host-policy.json");
    let on_disk = || serde_json::from_slice::<Value>(&std::fs::read(&policy).unwrap()).unwrap()["keep_awake"].clone();
    let args = ["--allow-origin", "http://localhost:1420"];
    let sf = sb.launch(&args);
    let first = sb.pid();
    let mut ws = connect(&sf, "http://localhost:1420");
    let r = rpc(&mut ws, 1, "get_keep_awake", json!({}));
    assert_eq!((r["ok"]["supported"].clone(), r["ok"]["on"].clone()), (json!(true), json!(false)), "{r}");
    assert!(!asserted(first), "off by default");
    let r = rpc(&mut ws, 2, "set_keep_awake", json!({"on": true}));
    assert_eq!((r["ok"]["held"].clone(), r["ok"]["mechanism"].clone()), (json!(true), json!("iokit")), "{r}");
    assert_eq!(on_disk(), json!(true));
    until(first, true);
    let r = rpc(&mut ws, 3, "set_keep_awake", json!({"on": false}));
    assert_eq!(r["ok"]["held"], json!(false), "{r}");
    until(first, false);
    rpc(&mut ws, 4, "set_keep_awake", json!({"on": true}));
    until(first, true);
    drop(ws);

    let mut dead = sb.child.take().unwrap();
    dead.kill().unwrap();
    dead.wait().unwrap();
    until(first, false);
    sb.launch(&args);
    let second = sb.pid();
    until(second, true);
    assert_eq!(sb.terminate().code(), Some(0));
    until(second, false);
    assert_eq!(on_disk(), json!(true), "a stop is not a set");
    let log = std::fs::read_to_string(sb.log()).unwrap();
    assert!(log.contains("keep-awake: released") && !log.contains("[panic]"), "{log}");
}

/// OWASP L1, through the binary: `log_event` is an Engine command, so any
/// authenticated client reaches it, and the review used it to write a whole
/// forged `serve: host-admin` line, timestamp and all, into serve.log. It
/// must land as ONE `ui:` line, with no byte in the file a terminal or a
/// line reader would act on.
#[test]
fn a_client_cannot_write_a_line_of_its_own_into_serve_log() {
    let mut sb = Sandbox::new("forge");
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let forged = "boom\n2026-01-01T00:00:00Z [info] [1] serve: host-admin forged_entry\r\x1b[2K\0tail";
    let r = rpc(&mut ws, 1, "log_event", json!({ "level": "info", "msg": forged }));
    assert_eq!(r["ok"], Value::Null, "{r}");
    let log = std::fs::read(sb.log()).expect("serve.log");
    let bad: Vec<u8> = log.iter().copied().filter(|b| (*b < 0x20 && *b != b'\n') || *b == 0x7f).collect();
    assert!(bad.is_empty(), "control bytes {bad:?} in:\n{}", String::from_utf8_lossy(&log));
    let log = String::from_utf8(log).unwrap();
    let hits: Vec<&str> = log.lines().filter(|l| l.contains("forged_entry")).collect();
    assert_eq!(hits.len(), 1, "{log}");
    assert!(hits[0].contains("] ui: boom") && hits[0].ends_with("tail"), "{}", hits[0]);
    assert!(!log.lines().any(|l| l.starts_with("2026-01-01")), "{log}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// OWASP L1, through the binary: serve.log is owner-only like serve.json,
/// whether this launch made it or found one a wider-moded writer left.
#[test]
fn serve_log_is_owner_only_new_or_inherited() {
    let mut sb = Sandbox::new("logmode");
    sb.launch(&[]);
    assert_eq!(mode(&sb.log()), 0o600, "a new serve.log is {:o}", mode(&sb.log()));
    assert_eq!(sb.terminate().code(), Some(0));

    std::fs::set_permissions(sb.log(), std::fs::Permissions::from_mode(0o644)).unwrap();
    sb.launch(&[]);
    assert_eq!(mode(&sb.log()), 0o600, "an inherited 0644 serve.log is {:o}", mode(&sb.log()));
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A private tmux server for one test, on a socket of its own that serve is
/// pointed at through `TMUX` — which is where a tmux client looks when it is
/// given no `-L`/`-S`, so every tmux call serve makes lands here and none on
/// the server of whoever runs the tests. This side passes `-S` on every call,
/// `kill-server` included. In the temp dir itself: a unix socket path has a
/// ~104-byte limit on macOS.
struct PrivateTmux {
    sock: PathBuf,
}

impl PrivateTmux {
    fn new(tag: &str) -> Self {
        PrivateTmux { sock: std::env::temp_dir().join(format!("wtsb-{tag}-{}.sock", std::process::id())) }
    }
    /// The value serve's `TMUX` gets: socket, server pid, session index —
    /// tmux reads only the first field.
    fn env(&self) -> String {
        format!("{},0,0", self.sock.display())
    }
    fn run(&self, args: &[&str]) -> std::process::Output {
        self.try_run(args).expect("tmux")
    }
    /// `run` for cleanup, which must not panic when there is no tmux at all:
    /// the macOS `rust` CI job has none, and a test that needs no tmux (the
    /// refusal below) failed in its Drop.
    fn try_run(&self, args: &[&str]) -> std::io::Result<std::process::Output> {
        Command::new("tmux").arg("-S").arg(&self.sock).args(args).env_remove("TMUX").output()
    }
    fn available() -> bool {
        Command::new("tmux").arg("-V").output().is_ok_and(|o| o.status.success())
    }
    /// The sessions with a client attached, as tmux lists them.
    fn attached(&self) -> Vec<String> {
        let o = self.run(&["list-clients", "-F", "#{session_name}"]);
        String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect()
    }
    /// A config for the server's first `new-session -f`: a pane whose program
    /// exits stays, dead, so a failing test can still read what ran there.
    fn keep_dead_panes(&self) -> String {
        let conf = self.sock.with_extension("conf");
        std::fs::write(&conf, "set -g remain-on-exit on\n").unwrap();
        conf.to_string_lossy().into_owned()
    }
    /// Where a fake Claude's stderr goes (`fake_claude_cmd`). Beside the
    /// socket, not in the `Sandbox`.
    fn err_file(&self) -> PathBuf {
        self.sock.with_extension("err")
    }
    /// Waits until `target`'s pane is in `dir`. `new-session -c` returns
    /// before the pane is there: tmux's forked child makes the `chdir`, and
    /// one that fails, because the folder has moved since, puts the pane in
    /// `$HOME` without a word. Ubuntu's tmux has that child ask the user's
    /// systemd for a cgroup first, a D-Bus round trip, so on the ubuntu-latest
    /// runner the moved test's rename came first (#580).
    fn wait_for_cwd(&self, target: &str, dir: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let o = self.run(&["display-message", "-p", "-t", target, "#{pane_current_path}"]);
            let now = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if now == dir {
                return;
            }
            assert!(Instant::now() < deadline, "{target}'s pane never reached {dir}: it is in {now:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for PrivateTmux {
    fn drop(&mut self) {
        // A failing test says what its server held: every pane (a dead one
        // too, under `keep_dead_panes`) and what the fakes wrote to stderr.
        if std::thread::panicking() {
            let fmt = "#{session_name} #{pane_id} dead=#{pane_dead} status=#{pane_dead_status} cmd=#{pane_current_command} path=#{pane_current_path}";
            match self.try_run(&["list-panes", "-a", "-F", fmt]) {
                Ok(o) => eprintln!("private tmux panes:\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
                Err(e) => eprintln!("private tmux panes: {e}"),
            }
            let err = std::fs::read_to_string(self.err_file()).unwrap_or_else(|e| format!("({e})"));
            eprintln!("fake Claude stderr ({}):\n{err}", self.err_file().display());
        }
        let _ = self.try_run(&["kill-server"]);
        for f in [self.sock.clone(), self.sock.with_extension("conf"), self.err_file()] {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// `term_open` names a tmux session, and a client's name for one is either a
/// session that exists or an error that says which. It answered ok for a
/// session that did not exist — the tmux client inside the pty then printed
/// tmux's complaint and quit, so the client held an id for nothing.
#[test]
fn term_open_refuses_a_session_that_does_not_exist() {
    let tmux = PrivateTmux::new("missing");
    let mut sb = Sandbox::new("termmissing");
    let sf = sb.launch_env(&["--allow-origin", "http://localhost:1420"], &[("TMUX", &tmux.env())]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let r = rpc(&mut ws, 1, "term_open", json!({ "session": "wtsb-missing", "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:1" }));
    let err = r["err"].as_str().unwrap_or_else(|| panic!("term_open answered for a missing session: {r}"));
    assert!(err.contains("wtsb-missing"), "{err}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// ...and the session named EXACTLY. A tmux target is a prefix match, so a
/// `term_open` for a session that had gone attached whichever session's name
/// began with it — another place's agent, typed into from this one's pane.
/// The positive control is in the same server: the real name attaches. And
/// only a PLACE's session (Server Edition Phase 2, gap 3): one with a pane
/// in a registered project. A live session that is no place's — the user's
/// own tmux — is refused, the console included.
#[test]
fn term_open_attaches_only_the_session_named_exactly() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH (the refusal test above still runs)");
        return;
    }
    let tmux = PrivateTmux::new("exact");
    let mut sb = Sandbox::new("termexact");
    let project = sb.project("lane");
    let made = tmux.run(&["-f", "/dev/null", "new-session", "-d", "-s", "wtsb-lane", "-c", &project, "-x", "80", "-y", "24", "sleep 600"]);
    assert!(made.status.success(), "private tmux: {}", String::from_utf8_lossy(&made.stderr));
    let made = tmux.run(&["new-session", "-d", "-s", "wtsb-stranger", "-c", "/", "-x", "80", "-y", "24", "sleep 600"]);
    assert!(made.status.success(), "private tmux: {}", String::from_utf8_lossy(&made.stderr));
    let sf = sb.launch_env(&["--allow-origin", "http://localhost:1420"], &[("TMUX", &tmux.env())]);
    let mut ws = connect(&sf, "http://localhost:1420");

    let r = rpc(&mut ws, 1, "term_open", json!({ "session": "wtsb", "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:1" }));
    std::thread::sleep(Duration::from_millis(500));
    assert!(r["err"].is_string(), "a prefix of a session's name was attached: {r}, clients on {:?}", tmux.attached());
    assert!(tmux.attached().is_empty(), "{:?}", tmux.attached());

    let r = rpc(&mut ws, 4, "term_open", json!({ "session": "wtsb-stranger", "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:4" }));
    std::thread::sleep(Duration::from_millis(500));
    assert!(r["err"].is_string(), "a session that is no place's was attached: {r}");
    assert!(tmux.attached().is_empty(), "{:?}", tmux.attached());

    let r = rpc(&mut ws, 2, "term_open", json!({ "session": "wtsb-lane", "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:2" }));
    let id = r["ok"].as_u64().unwrap_or_else(|| panic!("the real session was refused: {r}"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while tmux.attached().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(tmux.attached(), vec!["wtsb-lane".to_string()]);
    let r = rpc(&mut ws, 3, "term_close", json!({ "id": id }));
    assert_eq!(r["ok"], Value::Null, "{r}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// The companion's terminal pane attaches an idea conversation's own session,
/// which no project owns and `term_open` therefore refuses. The client names
/// the idea and the conversation, never a session: a conversation of ANOTHER
/// idea, and one that is not running, attach nothing. Typing into the attach
/// reaches the pane, and a close detaches without ending the session.
#[test]
fn idea_term_open_attaches_the_conversations_own_session() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let tmux = PrivateTmux::new("ideaterm");
    let mut sb = Sandbox::new("ideaterm");
    let folder = sb.root.join("ideas");
    let idea = |t: &str| worktrees_core::ideas::create_at(&folder, t).unwrap().idea.id.unwrap();
    let (a, b) = (idea("Talk"), idea("Other"));
    let conv = worktrees_core::ideasessions::prepare_at(&folder, &a).unwrap().id;
    let session = worktrees_core::ideasessions::session_name(&conv);
    let made = tmux.run(&["-f", "/dev/null", "new-session", "-d", "-s", &session, "-c", folder.to_str().unwrap(), "-x", "80", "-y", "24", "cat"]);
    assert!(made.status.success(), "private tmux: {}", String::from_utf8_lossy(&made.stderr));
    let sf = sb.launch_env(
        &["--allow-origin", "http://localhost:1420"],
        &[("TMUX", &tmux.env()), ("WORKTREES_IDEAS_DIR", folder.to_str().unwrap())],
    );
    let mut ws = connect(&sf, "http://localhost:1420");
    let open = |id: &str, conv: &str, ch: u32| json!({ "id": id, "conv": conv, "cols": 80, "rows": 24, "onBytes": format!("__CHANNEL__:{ch}") });

    let r = rpc(&mut ws, 1, "term_open", json!({ "session": session, "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:1" }));
    assert!(r["err"].is_string(), "term_open attached an idea's session: {r}");
    let r = rpc(&mut ws, 2, "idea_term_open", open(&b, &conv, 2));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("no conversation")), "another idea's id opened it: {r}");
    let ended = worktrees_core::ideasessions::prepare_at(&folder, &a).unwrap().id;
    let r = rpc(&mut ws, 3, "idea_term_open", open(&a, &ended, 3));
    assert!(r["err"].as_str().is_some_and(|e| e.contains("no tmux session named")), "an ended conversation attached: {r}");
    std::thread::sleep(Duration::from_millis(300));
    assert!(tmux.attached().is_empty(), "{:?}", tmux.attached());

    let r = rpc(&mut ws, 4, "idea_term_open", open(&a, &conv, 4));
    let id = r["ok"].as_u64().unwrap_or_else(|| panic!("the conversation's session was refused: {r}"));
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    wait("nothing attached", &|| tmux.attached() == vec![session.clone()]);
    let r = rpc(&mut ws, 5, "term_write", json!({ "id": id, "data": "hello-idea\r".bytes().collect::<Vec<u8>>() }));
    assert!(r.get("err").is_none(), "{r}");
    wait("the keys did not reach the pane", &|| {
        String::from_utf8_lossy(&tmux.run(&["capture-pane", "-p", "-t", &format!("={session}:")]).stdout).contains("hello-idea")
    });
    let r = rpc(&mut ws, 6, "term_close", json!({ "id": id }));
    assert_eq!(r["ok"], Value::Null, "{r}");
    wait("the close left a client attached", &|| tmux.attached().is_empty());
    assert!(tmux.run(&["has-session", "-t", &format!("={session}")]).status.success(), "the close ended the session");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// An executable `claude` in `dir` that answers `--help` (with `--session-id`
/// unless `dir/nofloor` exists), keeps its folder and arguments in `dir/argv`
/// and then waits. Written by a child, never by this process (ETXTBSY:
/// `fsx::exec_fixture`'s reason).
fn fake_chat_claude(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let d = dir.display();
    let body = format!(
        "#!/bin/sh\nif [ \"$1\" = --help ]; then [ -e '{d}/nofloor' ] || echo '  --session-id <uuid>'; exit 0; fi\n\
         cat memory/MEMORY.md > '{d}/index' 2>/dev/null\n\
         {{ pwd -P; for a in \"$@\"; do printf '%s\\n' \"$a\"; done; }} > '{d}/argv.tmp'\nmv '{d}/argv.tmp' '{d}/argv'\n\
         if [ -e '{d}/works' ]; then\n\
         mkdir -p \"$HOME/.claude/sessions\"; s=; id=; p=\n\
         for a; do case \"$p\" in --name) s=$a;; --session-id|--resume) id=$a;; esac; p=$a; done\n\
         printf '{{\"pid\":%s,\"cwd\":\"%s\",\"status\":\"idle\",\"kind\":\"interactive\",\"entrypoint\":\"cli\",\"tmux\":\"%s:@1.%s\"}}' $$ \"$(pwd -P)\" \"$s\" \"$TMUX_PANE\" > \"$HOME/.claude/sessions/$$.json\"\n\
         for last; do :; done; case \"$last\" in *'This is fold '*)\n\
         t=\"$HOME/.claude/projects/$(pwd -P | sed 's/[^A-Za-z0-9]/-/g')\"; mkdir -p \"$t\"\n\
         printf '%s\\n%s\\n' \"{{\\\"type\\\":\\\"user\\\",\\\"uuid\\\":\\\"u1\\\",\\\"timestamp\\\":\\\"2027-01-15T08:00:00Z\\\",\\\"message\\\":{{\\\"role\\\":\\\"user\\\",\\\"content\\\":\\\"$last\\\"}}}}\" '{{\"type\":\"assistant\",\"uuid\":\"a1\",\"timestamp\":\"2027-01-15T08:00:01Z\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"text\",\"text\":\"I wrote the note.\"}}]}}}}' > \"$t/$id.jsonl\";; esac; fi\n\
         exec cat\n"
    );
    let mut c = Command::new("sh").arg("-c").arg("cat > \"$1\" && chmod 755 \"$1\"").arg("sh").arg(dir.join("claude")).stdin(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(body.as_bytes()).unwrap();
    assert!(c.wait().unwrap().success());
}

/// Tidy… through the binary, with a fake Claude: the row takes the
/// workspace's id alone, and the chat opens on the same fixed opener as any
/// chat, its `start.md` the engine's tidy file. A second is refused while the
/// first runs, the record says which chat it is, and the audit names it.
#[test]
fn a_tidy_chat_opens_on_the_engines_file_and_one_runs_at_a_time() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("wstidy");
    let tmux = PrivateTmux::new("wstidy");
    let fake = sb.root.join("fake");
    fake_chat_claude(&fake);
    let folder = sb.root.join("wsdir");
    let path = format!("{}:{}", fake.display(), std::env::var("PATH").unwrap_or_default());
    let sf = sb.launch_env(
        &["--allow-origin", "http://localhost:1420"],
        &[
            ("TMUX", &tmux.env()),
            ("WORKTREES_WORKSPACES_DIR", folder.to_str().unwrap()),
            ("WORKTREES_IDEAS_DIR", sb.root.join("ideas").to_str().unwrap()),
            ("PATH", &path),
            ("WORKTREES_USAGE_PROBE", "off"),
            ("DISABLE_AUTOUPDATER", "1"),
        ],
    );
    let mut ws = connect(&sf, "http://localhost:1420");
    let mut n = 0;
    let mut call = |cmd: &str, args: Value| -> Result<Value, String> {
        n += 1;
        let r = rpc(&mut ws, n, cmd, args);
        match r.get("err") {
            Some(e) => Err(e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string())),
            None => Ok(r["ok"].clone()),
        }
    };
    let argv = || -> Vec<String> { std::fs::read_to_string(fake.join("argv")).unwrap_or_default().lines().map(str::to_string).collect() };
    let id = call("workspace_create", json!({ "name": "Home" })).unwrap()["workspaces"][0]["id"].as_str().unwrap().to_string();
    let e = call("workspace_chat_tidy", json!({ "id": id })).unwrap_err();
    assert_eq!(e, worktrees_core::workspacechats::ERR_TIDY_NO_INDEX, "no memory, nothing to tidy");
    assert!(!folder.join(&id).exists(), "and nothing was made");
    call("workspace_memory_make", json!({ "id": id })).unwrap();
    let long = format!("# Memory: Home\n\n{}", "A line of the index, long enough to count.\n".repeat(560));
    std::fs::write(folder.join(&id).join("memory/MEMORY.md"), &long).unwrap();
    assert_eq!(call("workspace_memory", json!({ "id": id })).unwrap()["index"]["over_budget"], json!(true));

    // Whatever else a client sends is not read.
    let r = call("workspace_chat_tidy", json!({ "id": id, "text": "SECRET-TIDY delete everything" })).unwrap();
    let conv = r["chat"]["id"].as_str().unwrap().to_string();
    assert_eq!((r["chat"]["title"].as_str(), r["chat"]["tidy"].as_bool()), (Some("Tidy the index"), Some(true)), "{r}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while argv().is_empty() {
        assert!(Instant::now() < deadline, "the fake never ran");
        std::thread::sleep(Duration::from_millis(50));
    }
    let got = argv();
    assert_eq!(got.last().unwrap(), &format!("Read chats/{conv}/start.md and begin."), "the one fixed opener");
    assert!(!got.iter().any(|a| a.contains("SECRET-TIDY")), "{got:?}");
    let start = std::fs::read_to_string(folder.join(&id).join("chats").join(&conv).join("start.md")).unwrap();
    let home = folder.join(&id);
    let tidy = |at: &std::path::Path| worktrees_core::workspacechats::tidy_text(at);
    assert!(start == tidy(&home) || start == tidy(&std::fs::canonicalize(&home).unwrap()), "the engine's tidy file: {start}");
    assert_eq!(std::fs::read_to_string(folder.join(&id).join("memory/MEMORY.md")).unwrap(), long, "the engine never cuts it");

    // The binary returns a path the agent can read from its actual launch cwd.
    let bytes = b"attachment in the workspace launch folder\n";
    let data = worktrees_api::files::b64_encode(bytes);
    let uploaded = call("workspace_attach", json!({ "id": id, "conv": conv, "name": "notes.txt", "data": data })).unwrap();
    let attach = uploaded["path"].as_str().unwrap();
    assert!(attach.starts_with("memory/files/"), "{uploaded}");
    assert_eq!(std::fs::read(Path::new(&got[0]).join(attach)).unwrap(), bytes);

    let e = call("workspace_chat_tidy", json!({ "id": id })).unwrap_err();
    assert_eq!(e, worktrees_core::workspacechats::ERR_TIDY_RUNNING);
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!(l["chats"].as_array().unwrap().len(), 1, "a refused tidy left nothing: {l}");
    // A plain chat beside it is a chat as ever.
    let plain = call("workspace_chat_start", json!({ "id": id })).unwrap();
    assert_eq!((plain["chat"]["title"].as_str(), plain["chat"].get("tidy")), (Some("Chat 1"), None), "{plain}");
    call("workspace_chat_close", json!({ "id": id, "conv": conv })).unwrap();
    let audit = std::fs::read_to_string(sb.cfg().join("audit.jsonl")).unwrap();
    assert!(!audit.contains("SECRET-TIDY"), "{audit}");
    let recs: Vec<Value> = audit.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(recs.iter().any(|r| r["cmd"] == json!("workspace_chat_tidy") && r["detail"]["conv"] == json!(conv)), "the start names its chat");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// What a chat may read is the registry's to say. One that cannot be read
/// launches nothing, fresh, resumed or folding, rather than a chat with no
/// rules; and a chat that is live under rules a launch would no longer get
/// says so, with what changed.
#[test]
fn a_chat_is_not_launched_on_a_registry_that_cannot_be_read_and_stale_access_is_said() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("wsaccess");
    let tmux = PrivateTmux::new("wsaccess");
    let fake = sb.root.join("fake");
    fake_chat_claude(&fake);
    let folder = sb.root.join("wsdir");
    let ideas = sb.root.join("ideas");
    let idea = worktrees_core::ideas::create_at(&ideas, "Jellyfin sharing").unwrap().idea;
    let (a, b) = (sb.project("alpha"), sb.project("beta"));
    let reg = sb.root.join("xdg/worktrees/projects.json");
    let path = format!("{}:{}", fake.display(), std::env::var("PATH").unwrap_or_default());
    let sf = sb.launch_env(
        &["--allow-origin", "http://localhost:1420"],
        &[
            ("TMUX", &tmux.env()),
            ("WORKTREES_WORKSPACES_DIR", folder.to_str().unwrap()),
            ("WORKTREES_IDEAS_DIR", ideas.to_str().unwrap()),
            ("PATH", &path),
            ("WORKTREES_USAGE_PROBE", "off"),
            ("DISABLE_AUTOUPDATER", "1"),
        ],
    );
    let mut ws = connect(&sf, "http://localhost:1420");
    let mut n = 0;
    let mut call = |cmd: &str, args: Value| -> Result<Value, String> {
        n += 1;
        let r = rpc(&mut ws, n, cmd, args);
        match r.get("err") {
            Some(e) => Err(e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string())),
            None => Ok(r["ok"].clone()),
        }
    };
    let id = call("workspace_create", json!({ "name": "Home" })).unwrap()["workspaces"][0]["id"].as_str().unwrap().to_string();
    call("workspace_set_projects", json!({ "id": id, "roots": [a, b] })).unwrap();
    call("workspace_link_idea", json!({ "id": id, "idea": idea.id })).unwrap();
    let conv = call("workspace_chat_start", json!({ "id": id })).unwrap()["chat"]["id"].as_str().unwrap().to_string();
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!((&l["chats"][0]["access"], &l["chats"][0]["access_changes"]), (&json!("current"), &json!([])), "{l}");
    assert!(l["limits"].as_str().is_some_and(|s| s.contains("file tools") && s.contains("not every program")), "{l}");

    // Private, taken out, and a document unlinked: said of the LIVE chat, one
    // by one, and it is not ended.
    call("set_project_private", json!({ "root": b, "private": true })).unwrap();
    call("workspace_unlink_idea", json!({ "id": id, "idea": idea.id })).unwrap();
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!((l["chats"][0]["access"].as_str(), l["chats"][0]["state"].as_str()), (Some("stale"), Some("running")), "{l}");
    let what: Vec<(&str, &str, &str)> = l["chats"][0]["access_changes"].as_array().unwrap().iter().map(|c| (c["kind"].as_str().unwrap(), c["name"].as_str().unwrap(), c["change"].as_str().unwrap())).collect();
    assert_eq!(what, [("project", "beta", "private"), ("document", "Jellyfin sharing", "unlinked")]);
    // A relaunch takes the rules of now.
    call("workspace_chat_close", json!({ "id": id, "conv": conv })).unwrap();
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!(l["chats"][0]["access"], Value::Null, "an ended chat has none: {l}");
    call("workspace_chat_resume", json!({ "id": id, "conv": conv })).unwrap();
    assert_eq!(call("workspace_chats", json!({ "id": id })).unwrap()["chats"][0]["access"], json!("current"));
    call("workspace_set_projects", json!({ "id": id, "roots": [b] })).unwrap();
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!(l["chats"][0]["access_changes"], json!([{ "kind": "project", "name": "alpha", "path": a, "change": "removed" }]), "{l}");
    call("workspace_chat_close", json!({ "id": id, "conv": conv })).unwrap();

    // The registry lost, three ways: nothing is launched, and it is said.
    let good = std::fs::read(&reg).unwrap();
    let told = folder.join(&id).join("chats").join(&conv).join("context.md");
    std::fs::write(&told, "as it was").unwrap();
    for (how, text) in [("broken", Some(&b"{ not json"[..])), ("empty", Some(&b""[..])), ("gone", None)] {
        match text {
            Some(t) => std::fs::write(&reg, t).unwrap(),
            None => std::fs::remove_file(&reg).unwrap(),
        }
        for (cmd, args) in [
            ("workspace_chat_start", json!({ "id": id })),
            ("workspace_chat_resume", json!({ "id": id, "conv": conv })),
            ("workspace_chat_fold", json!({ "id": id, "conv": conv })),
        ] {
            let e = call(cmd, args).err().unwrap_or_else(|| panic!("{how}: {cmd} launched a chat with no rules"));
            assert!(e.contains("list of projects"), "{how}: {cmd}: {e}");
        }
        let l = call("workspace_chats", json!({ "id": id })).unwrap();
        assert_eq!(l["chats"].as_array().unwrap().len(), 1, "{how}: a refused start left its chat: {l}");
        // Asked before anything is done: a live chat would not have been ended.
        assert_eq!(l["chats"][0].get("fold"), None, "{how}: {l}");
        assert_eq!(std::fs::read_to_string(&told).unwrap(), "as it was", "{how}");
        assert_eq!((l["projects"][0]["reads"].as_str(), l["projects"][0]["why"].as_str()), (Some("no"), Some("the list of projects could not be read")), "{how}: {l}");
        let live = tmux.try_run(&["list-sessions", "-F", "#{session_name}"]).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        assert!(!live.contains("~ws~"), "{how}: {live}");
        std::fs::write(&reg, &good).unwrap();
    }
    call("workspace_chat_resume", json!({ "id": id, "conv": conv })).unwrap();
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A workspace chat's whole life through the binary, with a fake Claude and a
/// tmux server of its own: the launch (folder, argv, files), the list and the
/// event, the terminal, close and resume, a refused start that leaves nothing,
/// and the workspace's removal, which ends its chats and moves its folder.
/// Nothing of it is a project's: no place's session changes, and nothing under
/// the workspaces folder can be registered.
#[test]
fn a_workspace_chat_from_start_to_the_workspaces_removal() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("wschat");
    let tmux = PrivateTmux::new("wschat");
    let fake = sb.root.join("fake");
    fake_chat_claude(&fake);
    let folder = sb.root.join("wsdir");
    let ideas = sb.root.join("ideas");
    let linked = worktrees_core::ideas::create_at(&ideas, "Jellyfin sharing").unwrap().idea;
    worktrees_core::ideas::create_at(&ideas, "Nobody linked it").unwrap();
    let ideas = std::fs::canonicalize(ideas).unwrap();
    let a = sb.project("alpha");
    let private = sb.project("priv");
    let reg = sb.root.join("xdg/worktrees/projects.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&reg).unwrap()).unwrap();
    for p in v["projects"].as_array_mut().unwrap() {
        if p["root"] == json!(private) {
            p["private"] = json!(true);
        }
    }
    std::fs::write(&reg, v.to_string()).unwrap();
    let path = format!("{}:{}", fake.display(), std::env::var("PATH").unwrap_or_default());
    let sf = sb.launch_env(
        &["--allow-origin", "http://localhost:1420"],
        &[
            ("TMUX", &tmux.env()),
            ("WORKTREES_WORKSPACES_DIR", folder.to_str().unwrap()),
            ("WORKTREES_IDEAS_DIR", ideas.to_str().unwrap()),
            ("PATH", &path),
            ("WORKTREES_USAGE_PROBE", "off"),
            ("DISABLE_AUTOUPDATER", "1"),
        ],
    );
    let mut ws = connect(&sf, "http://localhost:1420");
    let mut n = 0;
    let mut call = |cmd: &str, args: Value| -> Result<Value, String> {
        n += 1;
        let r = rpc(&mut ws, n, cmd, args);
        match r.get("err") {
            Some(e) => Err(e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string())),
            None => Ok(r["ok"].clone()),
        }
    };
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let up = |s: &str| tmux.try_run(&["has-session", "-t", &format!("={s}")]).is_ok_and(|o| o.status.success());
    let argv = || -> Vec<String> { std::fs::read_to_string(fake.join("argv")).unwrap_or_default().lines().map(str::to_string).collect() };

    let id = call("workspace_create", json!({ "name": "Home" })).unwrap()["workspaces"][0]["id"].as_str().unwrap().to_string();
    call("workspace_set_projects", json!({ "id": id, "roots": [a, private] })).unwrap();
    call("workspace_link_idea", json!({ "id": id, "idea": linked.id })).unwrap();
    let doc = ideas.join(&linked.file);

    // Nothing under the workspaces folder is ever a project.
    let mem = folder.join(&id).join("memory");
    std::fs::create_dir_all(&mem).unwrap();
    git_in(&mem, &["init", "-q"]);
    for (cmd, args) in [
        ("add_project", json!({ "dir": mem })),
        ("init_repo", json!({ "dir": mem })),
        ("create_project", json!({ "location": folder, "name": "new" })),
    ] {
        let e = call(cmd, args).unwrap_err();
        assert!(e.contains("never a project"), "{cmd}: {e}");
    }
    let e = call("clone_project", json!({ "id": "c1", "url": "https://example.invalid/x.git", "parent": folder, "name": "cl", "onProgress": "__CHANNEL__:9" })).unwrap_err();
    assert!(e.contains("never a project"), "{e}");
    let cli = |args: &[&str]| Command::new(bin()).args(args).env("HOME", sb.root.join("home")).env("XDG_CONFIG_HOME", sb.root.join("xdg")).env("WORKTREES_WORKSPACES_DIR", &folder).output().unwrap();
    let o = cli(&["projects", "add", mem.to_str().unwrap()]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("never a project"), "{o:?}");
    assert!(!mem.join(".git/refs/heads/main").exists() && std::fs::read_dir(mem.join(".git/refs/heads")).unwrap().count() == 0, "init_repo committed before it refused");
    std::fs::remove_dir_all(folder.join(&id)).unwrap();

    // A refused start (no `--session-id`) leaves nothing of the chat. The
    // memory it made, before the launch, stays.
    std::fs::write(fake.join("nofloor"), "").unwrap();
    let e = call("workspace_chat_start", json!({ "id": id })).unwrap_err();
    assert!(e.contains("--session-id") && e.contains("a workspace chat"), "{e}");
    assert_eq!(call("workspace_chats", json!({ "id": id })).unwrap()["chats"], json!([]));
    assert_eq!(std::fs::read_dir(folder.join(&id).join("chats")).map(|d| d.count()).unwrap_or(0), 0, "a refused start left its chat");
    let log = |v: Value| -> Vec<String> { v["changes"].as_array().unwrap().iter().map(|c| c["subject"].as_str().unwrap().to_string()).collect() };
    assert_eq!(log(call("workspace_memory_log", json!({ "id": id })).unwrap()), ["Memory made"]);
    assert!(std::fs::read_to_string(mem.join("MEMORY.md")).unwrap().starts_with("# Memory: Home\n"));
    // Both halves: the folder and the engine's, which has the memory's history.
    std::fs::remove_dir_all(folder.join(&id)).unwrap();
    std::fs::remove_dir_all(folder.join(".engine").join(&id)).unwrap();
    std::fs::remove_file(fake.join("nofloor")).unwrap();

    // The start.
    let r = call("workspace_chat_start", json!({ "id": id })).unwrap();
    let conv = r["chat"]["id"].as_str().unwrap().to_string();
    let session = format!("worktrees~ws~{conv}");
    assert_eq!((r["session"].as_str(), r["chat"]["title"].as_str()), (Some(session.as_str()), Some("Chat 1")), "{r}");
    wait("the fake never ran", &|| !argv().is_empty());
    let sid = r["chat"]["session_id"].as_str().unwrap();
    let got = argv();
    let home = std::fs::canonicalize(folder.join(&id)).unwrap();
    assert_eq!(got[0], home.to_string_lossy(), "the cwd is the workspace's folder");
    assert_eq!(std::fs::read_to_string(fake.join("index")).unwrap().lines().next(), Some("# Memory: Home"), "the memory is there when Claude starts");
    // Its own worktrees server, this serve's own CLI, whatever Claude's config
    // holds (this HOME has none), just before `--name`: the flag is variadic.
    assert_eq!(got[1], "--mcp-config", "{got:?}");
    let mcp: Value = serde_json::from_str(&got[2]).unwrap();
    assert_eq!(mcp, json!({"mcpServers": {"worktrees": {"type": "stdio", "command": bin(), "args": ["mcp", "--mutations"]}}}));
    assert_eq!(&got[3..7], ["--name", &session, "--session-id", sid]);
    assert_eq!(got.last().unwrap(), &format!("Read chats/{conv}/start.md and begin."));
    let rules = format!(r#"{{"autoMemoryEnabled":false,"permissions":{{"allow":["Read(/{a}/**)","Read(/{})"],"deny":["Edit(/{a}/**)","Edit(/{}/**)","Edit(/{}/.claude/**)","Edit(/{}/.engine/**)","Read(/{private}/**)"]}}}}"#, doc.display(), ideas.display(), home.display(), std::fs::canonicalize(&folder).unwrap().display());
    assert!(got.windows(2).any(|w| w == ["--settings", rules.as_str()]), "{got:?}");
    // The rules Claude reloads live are the engine's file, written before the
    // launch with the workspace's reads (workspace-chat-powers.md §11.2).
    let live: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(home.join(".claude/settings.json")).unwrap()).unwrap();
    assert!(live["permissions"]["allow"].as_array().unwrap().iter().any(|r| r.as_str() == Some(&format!("Read(/{a}/**)"))), "{live}");
    assert!(!got.iter().any(|w| w.starts_with("--add-dir")), "{got:?}");
    let own = folder.join(&id).join("chats").join(&conv);
    assert!(std::fs::read_to_string(own.join("start.md")).unwrap().contains("memory/MEMORY.md"));
    let ctx = std::fs::read_to_string(own.join("context.md")).unwrap();
    assert!(ctx.contains(&format!("- `alpha`: `{a}` — registered, read\n  - place `(main)`")), "{ctx}");
    assert!(ctx.contains(&format!("- `priv`: `{private}` — registered, NOT READ (private)\n\n")), "{ctx}");

    assert!(ctx.contains(&format!("## Linked ideas\n\n- `{}`: `Jellyfin sharing` in `{}`\n", linked.id.as_deref().unwrap(), doc.display())), "{ctx}");

    // The list, from the record and tmux.
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!((l["name"].as_str(), l["folder"].as_str()), (Some("Home"), folder.join(&id).to_str()), "{l}");
    assert_eq!((l["chats"][0]["state"].as_str(), l["chats"][0]["note_exists"].as_bool()), (Some("running"), Some(false)), "{l}");
    assert_eq!((l["projects"][0]["reads"].as_str(), l["projects"][1]["reads"].as_str(), l["projects"][1]["why"].as_str()), (Some("yes"), Some("no"), Some("private")), "{l}");
    let d = &l["documents"][0];
    assert_eq!((d["kind"].as_str(), d["title"].as_str(), d["path"].as_str(), d["reads"].as_str(), l["documents"].as_array().unwrap().len()), (Some("idea"), Some("Jellyfin sharing"), doc.to_str(), Some("yes"), 1), "{l}");
    let places = call("list_places", json!({ "repo": a })).unwrap();
    assert_eq!(places["places"][0]["tmux_session"]["up"], json!(false), "a chat is no place's session: {places}");

    // The terminal: by the chat, never by a session.
    let term = |id: &str, conv: &str| json!({ "id": id, "conv": conv, "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:4" });
    let e = call("term_open", json!({ "session": session, "cols": 80, "rows": 24, "onBytes": "__CHANNEL__:3" })).unwrap_err();
    assert!(!e.is_empty());
    let other = call("workspace_create", json!({ "name": "Other" })).unwrap()["workspaces"][1]["id"].as_str().unwrap().to_string();
    let e = call("workspace_term_open", term(&other, &conv)).unwrap_err();
    assert!(e.contains("has no chat"), "{e}");
    let t = call("workspace_term_open", term(&id, &conv)).unwrap();
    wait("nothing attached", &|| tmux.attached() == vec![session.clone()]);
    call("term_close", json!({ "id": t })).unwrap();
    wait("the close left a client attached", &|| tmux.attached().is_empty());

    // A resume of a running one is refused; a close ends it and keeps it.
    let e = call("workspace_chat_resume", json!({ "id": id, "conv": conv })).unwrap_err();
    assert!(e.contains("already running"), "{e}");
    assert_eq!(call("workspace_chat_close", json!({ "id": id, "conv": conv })).unwrap()["closed"], json!(true));
    assert!(!up(&session));
    let l = call("workspace_chats", json!({ "id": id })).unwrap();
    assert_eq!(l["chats"][0]["state"], json!("ended"), "{l}");
    // A resume: a new context.md, the same conversation, no opener.
    std::fs::remove_file(fake.join("argv")).unwrap();
    std::fs::write(own.join("context.md"), "stale").unwrap();
    call("workspace_rename", json!({ "id": id, "name": "Homelab" })).unwrap();
    // A hand's edit is committed before the resume, so the chat's are its own.
    std::fs::write(mem.join("MEMORY.md"), "by hand\n").unwrap();
    call("workspace_chat_resume", json!({ "id": id, "conv": conv })).unwrap();
    assert_eq!(log(call("workspace_memory_log", json!({ "id": id })).unwrap()), ["Edited: MEMORY.md", "Memory made"]);
    wait("the fake never ran again", &|| !argv().is_empty());
    assert!(argv().windows(2).any(|w| w == ["--resume", sid]) && !argv().iter().any(|w| w.contains("start.md") || w == "--session-id"), "{:?}", argv());
    assert!(std::fs::read_to_string(own.join("context.md")).unwrap().contains("Workspace: `Homelab`"));

    // The event, whole, to a connection that declares it.
    let mut ev = connect(&sf, "http://localhost:1420");
    listen(&mut ev, &["workspaces:sessions"]);
    let deadline = Instant::now() + Duration::from_secs(20);
    let payload = loop {
        assert!(Instant::now() < deadline, "no workspaces:sessions with the chat in it");
        let f: Value = serde_json::from_str(ev.read().unwrap().to_text().unwrap()).unwrap();
        if f["event"] == json!("workspaces:sessions") && f["payload"]["live"] == json!([session]) {
            break f["payload"].clone();
        }
    };
    assert_eq!(payload["chat_of"][&session], json!({ "workspace": id, "chat": conv }), "{payload}");
    assert_eq!(payload["fold"], json!({}), "{payload}");
    drop(ev);

    // The fold. Its Claude says nothing of itself (the fake has no probe), so a
    // running one is refused; ended, it is launched again on the fold's opener
    // with the same rules, and stopping it commits what it left.
    let e = call("workspace_chat_fold", json!({ "id": id, "conv": conv })).unwrap_err();
    assert!(e.contains("has not started yet"), "{e}");
    let mem_file = |p: &str, t: &str| std::fs::write(folder.join(&id).join("memory").join(p), t).unwrap();
    call("workspace_chat_close", json!({ "id": id, "conv": conv })).unwrap();
    std::fs::remove_file(fake.join("argv")).unwrap();
    let r = call("workspace_chat_fold", json!({ "id": id, "conv": conv })).unwrap();
    assert_eq!((&r["reattach"], &r["fold"]["state"]), (&json!(false), &json!("folding")), "{r}");
    wait("the fold never launched", &|| !argv().is_empty());
    let got = argv();
    let abs = folder.join(&id).join("chats").join(&conv).join("fold.md");
    assert_eq!(got.last().unwrap(), &format!("Read {} and do what it says. This is fold {}.", abs.display(), r["fold"]["attempt"].as_str().unwrap()));
    assert!(got.windows(2).any(|w| w == ["--resume", sid]) && got.windows(2).any(|w| w == ["--settings", rules.as_str()]), "{got:?}");
    mem_file("topics/half.md", "half\n");
    let e = call("workspace_memory_revert", json!({ "id": id, "commit": "a".repeat(40) })).unwrap_err();
    assert!(e.contains("folding"), "{e}");
    let r = call("workspace_chat_close", json!({ "id": id, "conv": conv })).unwrap();
    assert_eq!((&r["closed"], &r["stopped_fold"], r["commit"].as_str().map(str::len)), (&json!(true), &json!(true), Some(40)), "{r}");
    let top = call("workspace_memory_log", json!({ "id": id, "n": 1 })).unwrap();
    assert_eq!(top["changes"][0]["subject"], json!("Fold stopped: Chat 1"), "{top}");
    // Again: its note written, and its Claude gone, is a fold that landed.
    let r = call("workspace_chat_fold", json!({ "id": id, "conv": conv })).unwrap();
    assert_eq!(r["conv"], json!(conv));
    let note = folder.join(&id).join(call("workspace_chats", json!({ "id": id })).unwrap()["chats"][0]["note"].as_str().unwrap());
    std::fs::write(&note, "# Chat 1\n\n## Asked\n").unwrap();
    // A note is not an end: its Claude gone before its last words is a failed
    // fold, and what it wrote is there to keep or to fold again.
    // Another session keeps the server up: with none left tmux could not say
    // that this one is gone, only that it found nobody.
    assert!(tmux.run(&["new-session", "-d", "-s", "keep", "cat"]).status.success());
    assert!(tmux.run(&["kill-session", "-t", &format!("={session}")]).status.success());
    let state = |call: &mut dyn FnMut(&str, Value) -> Result<Value, String>, want: &str| {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let l = call("workspace_chats", json!({ "id": id })).unwrap();
            if l["chats"][0]["fold"]["state"] == json!(want) {
                return l["chats"][0].clone();
            }
            assert!(Instant::now() < deadline, "the fold was never {want}: {l}");
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    let failed = state(&mut call, "failed");
    assert!(failed["fold"]["why"].as_str().unwrap().starts_with("its Claude exited after it wrote its note"), "{failed}");
    // Tried again, with a Claude that says it is done.
    std::fs::write(fake.join("works"), "").unwrap();
    call("workspace_chat_fold", json!({ "id": id, "conv": conv })).unwrap();
    std::fs::write(&note, "# Chat 1\n\n## Asked\n\n## Decided\n").unwrap();
    let landed = state(&mut call, "done");
    assert_eq!((&landed["fold"]["files"], &landed["state"], &landed["fold_now"]), (&json!(1), &json!("ended"), &Value::Null), "{landed}");
    let commit = landed["fold"]["commit"].as_str().unwrap().to_string();
    // Undone, and redone, by the memory's own row.
    let undo = call("workspace_memory_revert", json!({ "id": id, "commit": commit })).unwrap()["change"]["commit"].as_str().unwrap().to_string();
    assert_eq!(call("workspace_chats", json!({ "id": id })).unwrap()["chats"][0]["fold"]["reverted"], json!(true));
    call("workspace_memory_revert", json!({ "id": id, "commit": undo })).unwrap();
    assert_eq!(call("workspace_chats", json!({ "id": id })).unwrap()["chats"][0]["fold"]["reverted"], json!(false));
    let audit = std::fs::read_to_string(sb.cfg().join("audit.jsonl")).unwrap();
    let recs: Vec<Value> = audit.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(recs.iter().any(|r| r["kind"] == json!("fold") && r["detail"] == json!({ "event": "landed", "workspace": id, "chat": conv, "commit": commit })), "the poll's landing is a record");
    assert!(recs.iter().any(|r| r["cmd"] == json!("workspace_chat_close") && r["detail"]["stopped_fold"] == json!(true)), "and so is a stop");
    call("workspace_chat_resume", json!({ "id": id, "conv": conv })).unwrap();

    // A second chat, and one deleted: its session, its entry, its folder.
    std::fs::write(mem.join("topics/t.md"), "by hand\n").unwrap();
    let c2 = call("workspace_chat_start", json!({ "id": id })).unwrap()["chat"]["id"].as_str().unwrap().to_string();
    call("workspace_chat_remove", json!({ "id": id, "conv": c2 })).unwrap();
    assert!(!up(&format!("worktrees~ws~{c2}")) && !folder.join(&id).join("chats").join(&c2).exists());

    assert_eq!(log(call("workspace_memory_log", json!({ "id": id, "n": 1 })).unwrap()), ["Edited: topics/t.md"]);

    // Removing the workspace ends its live chat and MOVES its folder, its
    // memory and the memory's history with it.
    std::fs::write(mem.join("MEMORY.md"), "kept").unwrap();
    let r = call("workspace_remove", json!({ "id": id })).unwrap();
    let to = folder.join(".removed").join(&id);
    assert_eq!(r["moved_to"].as_str(), to.to_str(), "{r}");
    assert_eq!(r["workspaces"].as_array().unwrap().len(), 1, "{r}");
    assert!(!up(&session) && !folder.join(&id).exists());
    assert_eq!(std::fs::read_to_string(to.join("memory/MEMORY.md")).unwrap(), "kept");
    assert!(to.join("chats").join(&conv).join("start.md").exists());
    assert!(!folder.join(".engine").join(&id).exists(), "its engine half went too");
    let o = Command::new("git").arg("--git-dir").arg(to.join(".engine/memory.git")).env_remove("GIT_WORK_TREE").args(["log", "--format=%s"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout).lines().count(), 8, "its history went with it: {o:?}");
    let e = call("workspace_chats", json!({ "id": id })).unwrap_err();
    assert!(e.contains("no workspace"), "{e}");
    assert_eq!(call("workspace_remove", json!({ "id": other })).unwrap()["moved_to"], Value::Null);
    assert_eq!(sb.terminate().code(), Some(0));
}

/// The whole life of a `serve`, end to end through the binary.
#[test]
fn serve_writes_its_file_answers_the_workspace_and_cleans_up_on_sigterm() {
    let mut sb = Sandbox::new("life");
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);

    // serve.json: the four fields, 0600, this child's pid, this version.
    // Measured on macOS 27.0 (Darwin 27) and on Linux 6.12 (Alpine 3.24 and
    // Debian 12 containers), under umask 022, 077 and 000: `mode & 0o777`
    // reads 0o600 on all of them for a file created with mode 0600.
    assert_eq!(mode(&sb.serve_json()), 0o600, "serve.json is {:o}", mode(&sb.serve_json()));
    assert_eq!(sf["pid"].as_u64(), Some(sb.pid() as u64));
    assert_eq!(sf["version"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(sf["token"].as_str().map(str::len), Some(64), "256 bits as hex");
    assert!(sf["port"].as_u64().is_some_and(|p| p > 0));

    // The log's FIRST line stamps the version: a long-lived server outlives
    // the binary that replaced it, and this is how a reader tells which one
    // wrote what.
    let log = std::fs::read_to_string(sb.log()).expect("serve.log under the sandbox HOME");
    let first = log.lines().next().unwrap_or_default();
    assert!(first.contains(&format!("startup v{}", env!("CARGO_PKG_VERSION"))), "first log line: {first:?}");

    // The dev origin the flag allowed is served; a request round-trips; the
    // workspace is the sandbox's empty registry, not this machine's.
    let mut ws = connect(&sf, "http://localhost:1420");
    let r = rpc(&mut ws, 1, "list_workspace", json!({}));
    assert_eq!(r["ok"]["projects"], json!([]), "{r}");
    let r = rpc(&mut ws, 2, "settings_info", json!({}));
    assert!(r["ok"]["file"].as_str().unwrap().starts_with(sb.cfg().to_str().unwrap()), "{r}");
    drop(ws);

    // A second serve on the same config dir is refused while this one lives.
    //
    // Bounded, not `.output()`: a second serve that FAILED to refuse would
    // serve forever, and a test that waits on it hangs rather than fails —
    // which is exactly what the first fail-first run of this test did under
    // that mutation. So: spawn, give it a few seconds to exit, and if it is
    // still alive it is a running second engine, which is the failure.
    let mut second = Command::new(bin())
        .args(["serve", "--config-dir"])
        .arg(sb.cfg())
        .env("HOME", sb.root.join("home"))
        .env("XDG_CONFIG_HOME", sb.root.join("xdg"))
        .env("SHELL", "/bin/sh")
        .env_remove("WORKTREES_CLI_BIN")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(st) = second.try_wait().unwrap() {
            break Some(st);
        }
        if Instant::now() > deadline {
            let _ = second.kill();
            let _ = second.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut err = String::new();
    let _ = second.stderr.take().unwrap().read_to_string(&mut err);
    let status = status.expect("a second serve started beside a live one and kept running");
    assert!(!status.success(), "a second serve exited 0 beside a live one: {err}");
    assert!(err.contains("already serving"), "{err}");
    assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(sb.serve_json()).unwrap()).unwrap()["pid"], sf["pid"], "the live file was overwritten by the refused second");

    // SIGTERM: a clean exit, and the file goes with it.
    let st = sb.terminate();
    assert!(st.success(), "exit on SIGTERM: {st}");
    assert!(!sb.serve_json().exists(), "serve.json survived the server");
    let log = std::fs::read_to_string(sb.log()).unwrap();
    assert!(log.contains("serve: stopped"), "{log}");
}

/// A registered repo with two documents in it, and its canonical path: what a
/// `worktrees show` names, through the app's list that serve merges at start,
/// so a request is one serve accepts and names a place.
fn shown_repo(sb: &Sandbox) -> PathBuf {
    let repo = sb.root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let init = Command::new("git").args(["init", "-q"]).current_dir(&repo).env("HOME", sb.root.join("home")).output().unwrap();
    assert!(init.status.success(), "git init: {}", String::from_utf8_lossy(&init.stderr));
    std::fs::write(repo.join("README.md"), "# shown\n").unwrap();
    std::fs::write(repo.join("NOTES.md"), "# also shown\n").unwrap();
    let repo = std::fs::canonicalize(&repo).unwrap();
    std::fs::write(sb.cfg().join("projects.json"), json!([repo.to_string_lossy()]).to_string()).unwrap();
    repo
}

/// `worktrees show <file>` in `repo`, as a session runs it: into the inbox.
fn show(sb: &Sandbox, repo: &Path, file: &str) {
    let out = Command::new(bin())
        .args(["show", file])
        .current_dir(repo)
        .env("HOME", sb.root.join("home"))
        .env("XDG_CONFIG_HOME", sb.root.join("xdg"))
        .output()
        .unwrap();
    assert!(out.status.success(), "worktrees show: {}", String::from_utf8_lossy(&out.stderr));
}

/// How many requests wait in the inbox.
fn pending(sb: &Sandbox) -> usize {
    std::fs::read_dir(sb.root.join("home/.cache/worktrees/inbox"))
        .map(|rd| rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count())
        .unwrap_or(0)
}

/// How far serve.log has got: `until_held` reads only what comes after.
fn log_mark(sb: &Sandbox) -> usize {
    std::fs::read(sb.log()).map(|b| b.len()).unwrap_or(0)
}

/// Until a tick SAYS, after `mark`, that it holds `n` requests, with every one
/// still in the inbox at each look. serve logs the held count when it moves,
/// so no sleep decides it: code that takes a request fails on the other
/// branch of the same wait.
fn until_held(sb: &Sandbox, n: usize, mark: usize, why: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        assert_eq!(pending(sb), n, "{why}");
        let log = std::fs::read(sb.log()).unwrap_or_default();
        if String::from_utf8_lossy(log.get(mark..).unwrap_or_default()).contains(&format!("inbox: {n} request(s) held")) {
            return;
        }
        assert!(Instant::now() < deadline, "no tick said it held {n} request(s)");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Say which events this connection listens for: `{"listen": [...]}` (§9.3),
/// a full replacement, never answered.
fn listen(ws: &mut WebSocket<TcpStream>, names: &[&str]) {
    ws.send(Message::text(json!({ "listen": names }).to_string())).unwrap();
}

/// Read until `n` `app:open-doc` events have come; their paths, sorted. Any
/// `err` on the way fails — a listen frame serve could not read is one.
fn docs(ws: &mut WebSocket<TcpStream>, n: usize) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut got = Vec::new();
    while got.len() < n {
        let v: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert!(v.get("err").is_none(), "serve refused a frame: {v}");
        if v["event"] == json!("app:open-doc") {
            assert_eq!(v["payload"]["slug"], json!("(main)"), "{v}");
            got.push(v["payload"]["path"].as_str().unwrap().to_string());
        }
        assert!(Instant::now() < deadline, "only {} of {n} app:open-doc arrived", got.len());
    }
    got.sort();
    got
}

/// One round trip, and every `app:open-doc` that arrived before its reply.
/// The read loop takes a connection's frames in order, so a frame sent before
/// this request has been read by the time it is answered.
fn docs_before_reply(ws: &mut WebSocket<TcpStream>, id: u64) -> usize {
    ws.send(Message::text(json!({ "id": id, "cmd": "get_changelog", "args": {} }).to_string())).unwrap();
    let mut docs = 0;
    loop {
        let v: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        if v["id"] == json!(id) {
            assert!(v.get("ok").is_some(), "{v}");
            return docs;
        }
        assert!(v.get("err").is_none(), "serve refused a frame: {v}");
        docs += usize::from(v["event"] == json!("app:open-doc"));
    }
}

/// A `worktrees show` that lands while NO client is connected waits for the
/// next one, rather than being taken off the inbox and emitted to nobody. After
/// an app crash the app's serve lives on client-less, and it used to consume
/// every request within a tick, lost — where v0.42.0, with the app down, left
/// it for the next launch, inside the inbox's 30 s life (rehearsal D2).
///
/// No sleep decides it: serve SAYS when a tick holds a request, and the old
/// code fails on the other branch of the same wait, the request gone.
#[test]
fn a_show_with_no_client_connected_waits_for_the_next_client() {
    let mut sb = Sandbox::new("inbox");
    let repo = shown_repo(&sb);
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);

    let mark = log_mark(&sb);
    show(&sb, &repo, "README.md");
    assert_eq!(pending(&sb), 1, "the ask must reach the inbox");
    until_held(&sb, 1, mark, "the request was taken off the inbox with no client connected to show it to");

    // The next client that listens for it is shown it, and that consumes it.
    let mut ws = connect(&sf, "http://localhost:1420");
    listen(&mut ws, &["app:open-doc"]);
    assert_eq!(docs(&mut ws, 1), vec![repo.join("README.md").to_string_lossy().to_string()]);
    assert_eq!(pending(&sb), 0, "a request shown to a client is consumed");
    drop(ws);
    assert!(sb.terminate().success());
}

/// **A held show goes to a connection that LISTENS for it, not to any socket**
/// (§9.3, slice 1b). The app's verification probe completes handshake v1, so
/// serve counted it as an audience and could release a held show into a
/// socket about to close (ROADMAP's probe-drain item). Now:
///
/// - a connection that declares nothing — the probe's shape — drains nothing
///   and is sent no `app:open-doc`, however long it stays;
/// - one that declares `app:open-doc` is shown every held request;
/// - a declaration REPLACES the last, so declaring nothing makes it no
///   audience again;
/// - a new connection (a reconnect) that declares again is shown the next.
#[test]
fn a_held_show_goes_only_to_a_connection_that_declared_it_listens() {
    let mut sb = Sandbox::new("listen");
    let repo = shown_repo(&sb);
    let sf = sb.launch(&["--allow-origin", "http://localhost:1420"]);
    let (readme, notes) = (repo.join("README.md").to_string_lossy().to_string(), repo.join("NOTES.md").to_string_lossy().to_string());

    let mark = log_mark(&sb);
    show(&sb, &repo, "README.md");
    until_held(&sb, 1, mark, "taken with no client connected");
    // The probe's shape: proven, and declaring nothing. A second ask while it
    // is connected makes a tick SAY it held both, which proves a tick ran
    // with this connection in.
    let mut probe = connect(&sf, "http://localhost:1420");
    let mark = log_mark(&sb);
    show(&sb, &repo, "NOTES.md");
    until_held(&sb, 2, mark, "a connection that declared nothing took a held show");
    assert_eq!(docs_before_reply(&mut probe, 1), 0, "a connection that declared nothing was sent an app:open-doc");
    drop(probe);

    // A connection that declares it is shown both, and that consumes them.
    let mut app = connect(&sf, "http://localhost:1420");
    listen(&mut app, &["places:changed", "app:open-doc", "no:such-event"]);
    assert_eq!(docs(&mut app, 2), vec![notes.clone(), readme.clone()]);
    assert_eq!(pending(&sb), 0, "a request shown to a client is consumed");

    // Each frame replaces the last: declaring nothing, it is no audience.
    listen(&mut app, &[]);
    assert_eq!(docs_before_reply(&mut app, 2), 0);
    let mark = log_mark(&sb);
    show(&sb, &repo, "README.md");
    until_held(&sb, 1, mark, "a connection whose last declaration was empty took a held show");
    drop(app);

    // A reconnect: the new connection declares again, and is shown it.
    let mut again = connect(&sf, "http://localhost:1420");
    listen(&mut again, &["app:open-doc"]);
    assert_eq!(docs(&mut again, 1), vec![readme]);
    assert_eq!(pending(&sb), 0);
    drop(again);
    assert!(sb.terminate().success());
}

/// Every launch rotates the token, and the file is rewritten rather than
/// appended or merged.
#[test]
fn each_launch_rewrites_serve_json_with_a_new_token() {
    let mut sb = Sandbox::new("rotate");
    let a = sb.launch(&[]);
    sb.terminate();
    let b = sb.launch(&[]);
    assert_ne!(a["token"], b["token"], "the token must change every launch");
    assert_ne!(a["port"], json!(0));
    assert_eq!(mode(&sb.serve_json()), 0o600);
    // A WebView origin needs no flag.
    let mut ws = connect(&b, "tauri://localhost");
    assert_eq!(rpc(&mut ws, 1, "get_changelog", json!({}))["ok"]["version"], json!(env!("CARGO_PKG_VERSION")));
    sb.terminate();
}

/// This machine's own non-loopback IPv4 address, or `None` if it has only
/// `lo`: the docs server's `own_lan_addr`, which a test crate cannot import. A
/// UDP socket "connected" to a TEST-NET address sends nothing, but the kernel
/// picks the route's source address and `local_addr` reads it back.
fn own_lan_addr() -> Option<Ipv4Addr> {
    let s = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Reachable on loopback and from nowhere else. The witness is a CONNECT to
/// this machine's own LAN address on serve's port, never a bind: no bind
/// answers the same on macOS and Linux (the table on the docs server's
/// `the_server_is_bound_to_loopback_and_its_token_is_fresh_each_time`), while
/// a connect does — measured on macOS 27.0 and Linux 6.12, refused against a
/// `127.0.0.1` listener and accepted against `0.0.0.0` on both. `conn.rs`'s
/// after-accept peer check does not hide a wider bind from this: the kernel
/// completes the handshake before `accept` returns, so the connect succeeds
/// and only then is the stream dropped.
///
/// The loopback connect comes FIRST because without it a dead server passes.
/// And on a CI runner, which always has a LAN address, a missing one fails
/// rather than skipping — a witness that quietly did not run is not one.
#[test]
fn serve_can_be_reached_on_loopback_and_not_off_it() {
    let mut sb = Sandbox::new("lan");
    let sf = sb.launch(&[]);
    let port = sf["port"].as_u64().unwrap() as u16;
    let wait = Duration::from_secs(5);

    let via_lo = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    assert!(
        TcpStream::connect_timeout(&via_lo, wait).is_ok(),
        "serve did not answer on loopback, so the refusal below would prove nothing"
    );

    match own_lan_addr() {
        // A firewall that DROPs rather than refuses is a timeout, also an
        // `Err` — the fail-safe direction.
        Some(ip) => {
            let via_lan = SocketAddr::from((ip, port));
            assert!(
                TcpStream::connect_timeout(&via_lan, wait).is_err(),
                "{via_lan} answered, so serve is reachable off loopback"
            );
        }
        None => {
            assert!(std::env::var_os("CI").is_none(), "no non-loopback IPv4 on a CI runner: the LAN half did not run");
            eprintln!("no non-loopback IPv4 on this host; the LAN half did not run");
        }
    }
    sb.terminate();
}

/// A bad flag is an error at launch, not a server with a silently empty
/// allow-list; `--help` is help.
#[test]
fn the_flags_are_checked_at_launch() {
    let out = Command::new(bin()).args(["serve", "--allow-origin", "localhost:1420"]).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--allow-origin"), "{}", String::from_utf8_lossy(&out.stderr));
    let out = Command::new(bin()).args(["serve", "--port", "nope"]).output().unwrap();
    assert!(!out.status.success());
    let out = Command::new(bin()).args(["serve", "--help"]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("--config-dir"));
}

/// A fixture's git, with an identity of its own and no signing: a runner has no
/// global identity (ubuntu-latest: "Author identity unknown"), and a
/// developer's `commit.gpgsign` would make the fixture need a key agent.
fn git_in(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(["-c", "user.name=fixture", "-c", "user.email=fixture@localhost", "-c", "commit.gpgsign=false"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// A stand-in Claude: a copy of `bash` named `claude`, so tmux reports
/// `claude` as the pane's command on both OSes. Not a copy of `sleep`: since
/// 25.10, Ubuntu's coreutils is uutils, ONE binary that picks its program by
/// argv[0], so a copy named `claude` prints "coreutils: unknown program
/// 'claude'" and exits, taking its pane, its session and the tmux server
/// with it (the ubuntu-26.04 runner; measured in ubuntu:26.04). bash is its
/// own binary everywhere. Copied by `cp`, so this process never holds the
/// file open for writing (the ETXTBSY trap, AGENTS.md), and ad-hoc signed on
/// macOS, which kills an unsigned copy of a system binary.
fn fake_claude(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let bin = dir.join("claude");
    assert!(Command::new("cp").arg("/bin/bash").arg(&bin).status().unwrap().success(), "cp /bin/bash");
    if cfg!(target_os = "macos") {
        let _ = Command::new("codesign").args(["-s", "-", "-f"]).arg(&bin).output();
    }
    bin
}

/// The pane command that runs the fake Claude AS the pane's foreground
/// process, as a real launch's Claude is. tmux hands a command string to
/// `$SHELL -c` (or `/bin/sh -c`): bash and macOS's `sh` exec its one command,
/// but Debian's and Ubuntu's `sh` is dash, which forks it and stays in front,
/// so tmux reports the pane as `sh` and no Claude is seen. `exec` makes every
/// shell replace itself. Measured on ubuntu:24.04 (dash 0.5.12, tmux 3.4).
/// The fake then waits on its tty with `read`, a builtin, so no other program
/// runs under it; its stderr goes to `err`, which a failing test prints.
fn fake_claude_cmd(claude: &Path, err: &Path) -> String {
    format!("exec {} -c 'read -t 600 _' 2>>{}", claude.display(), err.display())
}

/// `keep_agent` on real panes, through serve: it closes the agent the person
/// was shown beside the kept one, and closes and starts nothing where the kept
/// one has exited or another has started since. `open_place` with `closes`
/// refuses the same unseen agent.
#[test]
fn keep_agent_closes_only_the_agents_it_was_told_of_and_starts_none() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("keep");
    let tmux = PrivateTmux::new("keep");
    let repo = sb.root.join("alpha");
    std::fs::create_dir_all(&repo).unwrap();
    git_in(&repo, &["init", "-q"]);
    git_in(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git_in(&repo, &["worktree", "add", "-q", ".worktrees/lane", "-b", "lane"]);
    let root = std::fs::canonicalize(&repo).unwrap().to_string_lossy().into_owned();
    let lane = format!("{root}/.worktrees/lane");
    let claude = fake_claude(&sb.root.join("fake"));
    let named = |program: &str| {
        let bin = claude.with_file_name(program);
        assert!(Command::new("cp").arg("-p").arg(&claude).arg(&bin).status().unwrap().success());
        bin
    };
    let (codex, pi) = (named("codex"), named("pi"));
    let start = |name: &str| {
        let bin = if name.ends_with("codex") { &codex } else if name.ends_with("pi") { &pi } else { &claude };
        let made = tmux.run(&["new-session", "-d", "-s", name, "-c", &lane, "-x", "80", "-y", "24", &fake_claude_cmd(bin, &tmux.err_file())]);
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        tmux.wait_for_cwd(&format!("={name}:"), &lane);
    };
    let live = || {
        let o = tmux.run(&["list-sessions", "-F", "#{session_name}"]);
        let mut v: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect();
        v.sort();
        v
    };
    let (c, x, p) = ("alpha-lane", "alpha-lane~agent~codex", "alpha-lane~agent~pi");
    start(c);
    start(x);
    sb.register(&root, "alpha");
    let sf = sb.launch_env(&["--allow-origin", "http://localhost:1420"], &[("TMUX", &tmux.env())]);
    let mut ws = connect(&sf, "http://localhost:1420");
    let mut id = 0;
    let mut row = |name: &str, provider: &str, closes: &[&str]| {
        id += 1;
        rpc(&mut ws, id, name, json!({ "repo": root, "slug": "lane", "provider": provider, "closes": closes }))["ok"].clone()
    };
    // Pi was never on screen.
    start(p);
    for name in ["keep_agent", "open_place"] {
        let r = row(name, "claude", &["codex"]);
        assert!(r["ok"] == json!(false) && r["output"].as_str().unwrap().contains("which was not on screen"), "{name}: {r}");
        assert_eq!(live(), [c, x, p], "{name}");
    }
    tmux.run(&["kill-session", "-t", &format!("={p}")]);
    let r = row("keep_agent", "claude", &["codex"]);
    assert_eq!((&r["ok"], live()), (&json!(true), vec![c.to_string()]), "{r}");
    // An agent in a session of the person's own is on no screen of ours, so
    // "look again" would send them nowhere: it is named, to be closed there.
    start("mine-codex");
    for name in ["keep_agent", "open_place"] {
        let r = row(name, "claude", &[]);
        assert!(r["ok"] == json!(false) && r["output"].as_str().unwrap().contains("'mine-codex'"), "{name}: {r}");
    }
    tmux.run(&["kill-session", "-t", "=mine-codex"]);
    // The kept one exited meanwhile: Codex, still working, is left alone.
    start(x);
    tmux.run(&["kill-session", "-t", &format!("={c}")]);
    let r = row("keep_agent", "claude", &["codex"]);
    assert!(r["ok"] == json!(false) && r["output"].as_str().unwrap().contains("not running here any more"), "{r}");
    assert_eq!(live(), [x]);
    // The audit log says which agent each one kept and which it closed.
    let log = std::fs::read_to_string(sb.cfg().join("audit.jsonl")).unwrap();
    let kept: Vec<Value> = log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|r| r["cmd"] == json!("keep_agent")).map(|r| r["detail"].clone()).collect();
    let none = json!({ "keep": "claude", "closed": [] });
    assert_eq!(kept, [none.clone(), json!({ "keep": "claude", "closed": ["codex"] }), none.clone(), none]);
}

/// The reported bug, end to end through the binary. A project's folder is
/// renamed with Claude running in its (main) and in a lane; the user removes
/// the old root and adds the new one. `agent_turns` must read the live
/// Claude's turns both BEFORE adoption — its session still `old-(main)`, found
/// by pane cwd, by the snapshot's rule — and AFTER `add_project` renamed it to
/// `new-(main)`, while its probe still names `old-(main)` and only the pane id
/// ties the two. Before the fix the first read answered "no agent is running
/// in this place".
#[test]
fn a_moved_projects_agent_is_read_before_and_after_it_is_adopted() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("moved");
    // After `sb`, so it drops first: a failing test's dump shows the panes'
    // folders before the sandbox removes them.
    let tmux = PrivateTmux::new("moved");
    let projects = sb.root.join("projects");
    let old = projects.join("old");
    std::fs::create_dir_all(&old).unwrap();
    git_in(&old, &["init", "-q"]);
    git_in(&old, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "init"]);
    git_in(&old, &["worktree", "add", "-q", ".worktrees/lane", "-b", "lane"]);
    let old_root = std::fs::canonicalize(&old).unwrap().to_string_lossy().into_owned();
    let claude = fake_claude(&sb.root.join("fake"));
    let conf = tmux.keep_dead_panes();
    for (session, dir) in [("old-(main)", old_root.clone()), ("old-lane", format!("{old_root}/.worktrees/lane"))] {
        let made = tmux.run(&["-f", &conf, "new-session", "-d", "-s", session, "-c", &dir, "-x", "80", "-y", "24", &fake_claude_cmd(&claude, &tmux.err_file())]);
        assert!(made.status.success(), "private tmux: {}", String::from_utf8_lossy(&made.stderr));
        tmux.wait_for_cwd(&format!("={session}:"), &dir);
    }
    // Claude's own files for the (main) one, as Claude writes them: its probe
    // names the session and pane it started in, its transcript is filed under
    // the folder it started in.
    // `|`, not a tab: tmux 3.3a's `display-message -p` does not hand a tab back.
    let shown = tmux.run(&["display-message", "-p", "-t", "=old-(main):", "#{pane_pid}|#{window_id}|#{pane_id}"]);
    let shown = String::from_utf8_lossy(&shown.stdout).trim().to_string();
    let mut it = shown.split('|');
    let (pid, window, pane) = (it.next().unwrap().to_string(), it.next().unwrap().to_string(), it.next().unwrap().to_string());
    let claude_home = sb.root.join("home/.claude");
    std::fs::create_dir_all(claude_home.join("sessions")).unwrap();
    std::fs::write(
        claude_home.join(format!("sessions/{pid}.json")),
        json!({ "pid": pid.parse::<i64>().unwrap(), "cwd": old_root, "status": "busy", "kind": "interactive",
                "tmux": format!("old-(main):{window}.{pane}"), "sessionId": "sid-main" }).to_string(),
    )
    .unwrap();
    let mangled: String = old_root.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let tdir = claude_home.join("projects").join(mangled);
    std::fs::create_dir_all(&tdir).unwrap();
    std::fs::write(tdir.join("sid-main.jsonl"), include_str!("../../worktrees-core/tests/fixtures/transcripts/claude-2.1.309.jsonl")).unwrap();

    // The rename, outside worktrees. Both registrations, as the user had them.
    let new = projects.join("new");
    std::fs::rename(&old, &new).unwrap();
    let new_root = std::fs::canonicalize(&new).unwrap().to_string_lossy().into_owned();
    sb.register(&old_root, "old");
    sb.register(&new_root, "new");
    let sf = sb.launch_env(&["--allow-origin", "http://localhost:1420"], &[("TMUX", &tmux.env())]);
    let mut ws = connect(&sf, "http://localhost:1420");
    listen(&mut ws, &["sessions:busy"]);

    // Removing the old root: its folder is gone, so nothing of it runs there.
    let r = rpc(&mut ws, 1, "remove_project", json!({ "root": old_root }));
    assert!(r["ok"]["projects"].is_array() && r["ok"].get("left_running").is_none(), "{r}");

    // A + B, no rename: the session found by pane cwd, the probe by name and pane.
    let r = rpc(&mut ws, 2, "agent_turns", json!({ "repo": new_root, "slug": "(main)" }));
    let before = &r["ok"];
    assert_eq!(before["session"], json!("old-(main)"), "{r}");
    assert_eq!(before["harness"], json!("claude"), "{r}");
    let turns = before["turns"].as_array().unwrap_or_else(|| panic!("{r}")).clone();
    assert!(!turns.is_empty(), "{r}");

    // D: adding the new root adopts it — the lane's git links repaired, both
    // sessions renamed, nothing closed.
    let r = rpc(&mut ws, 3, "add_project", json!({ "dir": new_root }));
    let adopted = &r["ok"]["adopted"];
    assert_eq!(adopted["repaired"], json!([format!("{new_root}/.worktrees/lane")]), "{r}");
    let renamed: Vec<(String, String)> = adopted["renamed"]
        .as_array()
        .unwrap_or_else(|| panic!("{r}"))
        .iter()
        .map(|x| (x["from"].as_str().unwrap().to_string(), x["to"].as_str().unwrap().to_string()))
        .collect();
    assert!(renamed.contains(&("old-(main)".into(), "new-(main)".into())) && renamed.contains(&("old-lane".into(), "new-lane".into())), "{r}");
    let live = String::from_utf8_lossy(&tmux.run(&["list-sessions", "-F", "#{session_name}"]).stdout).into_owned();
    let mut live: Vec<&str> = live.lines().collect();
    live.sort_unstable();
    assert_eq!(live, ["new-(main)", "new-lane"]);
    git_in(&new.join(".worktrees/lane"), &["status", "-s"]);

    // B, after the rename: the probe still says `old-(main)`; its pane is the lane's.
    let r = rpc(&mut ws, 4, "agent_turns", json!({ "repo": new_root, "slug": "(main)" }));
    assert_eq!(r["ok"]["session"], json!("new-(main)"), "{r}");
    assert_eq!(r["ok"]["turns"], json!(turns), "the same conversation: {r}");

    // Adding it again finds nothing more to do.
    let r = rpc(&mut ws, 5, "add_project", json!({ "dir": new_root }));
    assert!(r["ok"]["projects"].is_array() && r["ok"].get("adopted").is_none(), "{r}");

    // The nav follows the pane too: the model label (found by the session the
    // Claude runs in now) and the busy dot (keyed by the place it is in now,
    // never the folder it started in, which is gone).
    let r = rpc(&mut ws, 6, "list_places", json!({ "repo": new_root }));
    let main = r["ok"]["places"].as_array().and_then(|ps| ps.iter().find(|p| p["slug"] == json!("(main)"))).unwrap_or_else(|| panic!("{r}"));
    assert_eq!(main["agent_sessions"]["claude"]["name"], json!("new-(main)"), "{main}");
    assert!(main["agent_sessions"]["claude"]["model"].is_string(), "the model label after the rename: {main}");
    // `sessions:busy` is change-gated, and every `rpc` above skipped the
    // events that came while it waited: on a slow runner the poll's push of
    // this state (its first tick, or the adopt) landed inside one of them,
    // was dropped, and no further push was ever due (CI, macOS, #635). Ask for
    // the CURRENT state instead: a listen frame that ADDS a snapshot event is
    // sent its last push at once (`conn::Clients::declare`), and before the
    // first push there is nothing to miss.
    listen(&mut ws, &[]);
    listen(&mut ws, &["sessions:busy"]);
    let busy = busy_until(&mut ws, &json!([new_root]), Duration::from_secs(15));
    assert_eq!(busy, json!([new_root]), "the busy dot names the new folder");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// Read `sessions:busy` events until one's `busy` is `want`, or `within` has
/// passed; the last `busy` seen either way.
fn busy_until(ws: &mut WebSocket<TcpStream>, want: &Value, within: Duration) -> Value {
    ws.get_mut().set_read_timeout(Some(Duration::from_millis(300))).unwrap();
    let deadline = Instant::now() + within;
    let mut last = Value::Null;
    while Instant::now() < deadline && last != *want {
        match ws.read() {
            Ok(m) => {
                let v: Value = serde_json::from_str(m.to_text().unwrap()).unwrap();
                if v["event"] == json!("sessions:busy") {
                    last = v["payload"]["busy"].clone();
                }
            }
            Err(tokio_tungstenite::tungstenite::Error::Io(e))
                if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => panic!("reading events: {e}"),
        }
    }
    ws.get_mut().set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    last
}

/// C, through the binary: `project_sessions` lists a project's live sessions
/// with the agent in each, and `remove_project` names what it leaves running
/// — and adds nothing to its answer when nothing is.
#[test]
fn remove_project_names_the_sessions_it_leaves_running() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("rmproj");
    let tmux = PrivateTmux::new("rmproj"); // after `sb`: see the moved test
    let busy = sb.project("busy");
    let quiet = sb.project("quiet");
    let claude = fake_claude(&sb.root.join("fake"));
    let conf = tmux.keep_dead_panes();
    let made = tmux.run(&["-f", &conf, "new-session", "-d", "-s", "busy-(main)", "-c", &busy, "-x", "80", "-y", "24", &fake_claude_cmd(&claude, &tmux.err_file())]);
    assert!(made.status.success(), "private tmux: {}", String::from_utf8_lossy(&made.stderr));
    let sf = sb.launch_env(&["--allow-origin", "http://localhost:1420"], &[("TMUX", &tmux.env())]);
    let mut ws = connect(&sf, "http://localhost:1420");

    let want = json!([{ "slug": "(main)", "session": "busy-(main)", "agent": "claude" }]);
    let r = rpc(&mut ws, 1, "project_sessions", json!({ "root": busy }));
    assert_eq!(r["ok"]["sessions"], want, "{r}");
    let r = rpc(&mut ws, 2, "project_sessions", json!({ "root": quiet }));
    assert_eq!(r["ok"]["sessions"], json!([]), "{r}");

    let r = rpc(&mut ws, 3, "remove_project", json!({ "root": quiet }));
    assert!(r["ok"]["projects"].is_array() && r["ok"].get("left_running").is_none(), "nothing new without sessions: {r}");
    let r = rpc(&mut ws, 4, "remove_project", json!({ "root": busy }));
    assert_eq!(r["ok"]["left_running"], want, "{r}");
    assert_eq!(r["ok"]["projects"], json!([]), "removed all the same: {r}");
    // Nothing was closed: removing a project only unregisters it.
    assert!(tmux.run(&["has-session", "-t", "=busy-(main)"]).status.success());
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A memory of the earlier layout, with its repository in the folder a chat
/// writes, in a SPAWNED serve: the first thing asked moves it, its history
/// reads, undoes and takes a save, and nothing that was planted in the old
/// repository comes along or runs.
#[test]
fn a_spawned_serve_moves_an_earlier_memory_and_reads_its_history() {
    let mut sb = Sandbox::new("wsmig");
    let folder = sb.root.join("ws-here");
    let env = [("WORKTREES_WORKSPACES_DIR", folder.to_str().unwrap())];
    let sf = sb.launch_env(&[], &env);
    let mut ws = connect(&sf, "tauri://localhost");
    let made = rpc(&mut ws, 1, "workspace_create", json!({ "name": "Personal" }))["ok"].clone();
    let id = made["workspaces"][0]["id"].as_str().unwrap_or_else(|| panic!("{made}")).to_string();
    drop(ws);
    assert_eq!(sb.terminate().code(), Some(0));

    // As the earlier engine made it, then edited by hand.
    let mem = folder.join(&id).join("memory");
    std::fs::create_dir_all(mem.join("topics")).unwrap();
    std::fs::write(mem.join("MEMORY.md"), "# Memory: Personal\n").unwrap();
    git_in(&mem, &["init", "-q", "--template=", "-b", "main"]);
    git_in(&mem, &["add", "-A"]);
    git_in(&mem, &["commit", "-q", "-m", "Memory made"]);
    std::fs::write(mem.join("topics/nas.md"), "# NAS\n").unwrap();
    git_in(&mem, &["add", "-A"]);
    git_in(&mem, &["commit", "-q", "-m", "fold: Storage"]);
    let ran = sb.root.join("ran");
    let config = std::fs::read_to_string(mem.join(".git/config")).unwrap();
    std::fs::write(mem.join(".git/config"), format!("{config}[hook \"x\"]\n\tevent = pre-commit\n\tcommand = \"touch {}\"\n[core]\n\tfsmonitor = \"touch {}\"\n", ran.display(), ran.display())).unwrap();

    let sf = sb.launch_env(&[], &env);
    let mut ws = connect(&sf, "tauri://localhost");
    let m = rpc(&mut ws, 1, "workspace_memory", json!({ "id": id }))["ok"].clone();
    assert_eq!((&m["made"], &m["last"]["subject"], &m["count"], &m["commit_error"]), (&json!(true), &json!("fold: Storage"), &json!(2), &Value::Null), "{m}");
    let git = folder.join(".engine").join(&id).join("memory.git");
    assert!(git.join("objects").is_dir() && !mem.join(".git").exists());
    let config = std::fs::read_to_string(git.join("config")).unwrap();
    assert!(!config.contains("hook") && !config.contains("fsmonitor"), "{config}");
    let l = rpc(&mut ws, 2, "workspace_memory_log", json!({ "id": id }))["ok"].clone();
    let fold = l["changes"][0]["commit"].clone();
    let d = rpc(&mut ws, 3, "workspace_memory_diff", json!({ "id": id, "commit": fold, "path": "topics/nas.md" }))["ok"].clone();
    assert!(d["file"]["diff"]["patch"].as_str().is_some_and(|p| p.contains("+# NAS")), "{d}");
    let f = rpc(&mut ws, 4, "workspace_memory_file", json!({ "id": id, "path": "MEMORY.md" }))["ok"].clone();
    let w = rpc(&mut ws, 5, "workspace_memory_write", json!({ "id": id, "path": "MEMORY.md", "content": "# Memory: mine\n", "expectedRev": f["rev"], "keepHistory": true }));
    assert!(w["ok"]["rev"].is_string(), "{w}");
    let r = rpc(&mut ws, 6, "workspace_memory_revert", json!({ "id": id, "commit": fold }))["ok"].clone();
    assert_eq!(r["change"]["subject"], json!("Undo: fold: Storage"), "{r}");
    assert!(!mem.join("topics/nas.md").exists() && std::fs::read_to_string(mem.join("MEMORY.md")).unwrap() == "# Memory: mine\n");
    drop(ws);
    assert_eq!(sb.terminate().code(), Some(0));

    // Once more: it is where it was put, and nothing is moved again.
    let sf = sb.launch_env(&[], &env);
    let mut ws = connect(&sf, "tauri://localhost");
    let l = rpc(&mut ws, 1, "workspace_memory_log", json!({ "id": id }))["ok"].clone();
    let subjects: Vec<&str> = l["changes"].as_array().unwrap().iter().map(|c| c["subject"].as_str().unwrap()).collect();
    assert_eq!(subjects, ["Undo: fold: Storage", "Edited: MEMORY.md", "fold: Storage", "Memory made"]);
    assert!(!ran.exists(), "something planted ran");
    // Removing the workspace takes both halves, history and all.
    let gone = rpc(&mut ws, 2, "workspace_remove", json!({ "id": id }))["ok"].clone();
    let to = std::path::PathBuf::from(gone["moved_to"].as_str().unwrap_or_else(|| panic!("{gone}")));
    assert!(to.join("memory/MEMORY.md").is_file() && to.join(".engine/memory.git/objects").is_dir() && !git.exists());
    drop(ws);
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A workspace's memory over the wire, in a SPAWNED serve: made under the
/// folder `WORKTREES_WORKSPACES_DIR` names and never `$HOME`'s, a save the next
/// tick names by the rev the row answered with, an edit made outside at one no
/// row did, a commit and its event, its diff, an undo. The audit log has the workspace,
/// the change and a save's hash, never its text; the reads are no records.
#[test]
fn a_spawned_serves_workspace_memory_end_to_end() {
    let mut sb = Sandbox::new("wsmem");
    let folder = sb.root.join("ws-here");
    let sf = sb.launch_env(&[], &[("WORKTREES_WORKSPACES_DIR", folder.to_str().unwrap()), ("GIT_DIR", "/nonexistent"), ("GIT_AUTHOR_NAME", "Somebody")]);
    let mut ws = connect(&sf, "tauri://localhost");
    listen(&mut ws, &["workspaces:memory", "workspaces:history"]);
    let mut n = 0;
    let mut call = |ws: &mut WebSocket<TcpStream>, cmd: &str, args: Value| {
        n += 1;
        rpc(ws, n, cmd, args)
    };
    let made = call(&mut ws, "workspace_create", json!({ "name": "Personal" }))["ok"].clone();
    let id = made["workspaces"][0]["id"].as_str().unwrap_or_else(|| panic!("{made}")).to_string();
    assert_eq!(call(&mut ws, "workspace_memory", json!({ "id": id }))["ok"]["made"], json!(false));
    assert!(!folder.exists(), "asking makes nothing");
    let m = call(&mut ws, "workspace_memory_make", json!({ "id": id }))["ok"].clone();
    assert!(m["index"]["content"].as_str().is_some_and(|t| t.starts_with("# Memory: Personal")), "{m}");
    let mem = folder.join(&id).join("memory");
    let git = folder.join(".engine").join(&id).join("memory.git");
    assert!(git.is_dir() && !mem.join(".git").exists(), "the engine's half holds the history");
    assert!(!sb.root.join("home/.local/share/worktrees/workspaces").exists(), "not under HOME");
    // What the next event of `name` that answers says.
    let until = |ws: &mut WebSocket<TcpStream>, name: &str, want: &dyn Fn(&Value) -> Option<Value>| -> Value {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            assert!(Instant::now() < deadline, "no {name}");
            let v: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            if v["event"] == json!(name) {
                assert_eq!(v["payload"]["id"], json!(id));
                if let Some(x) = want(&v["payload"]) {
                    return x;
                }
            }
        }
    };
    let wait = |ws: &mut WebSocket<TcpStream>, path: &str, want: &dyn Fn(&Value) -> bool| -> Value {
        let of = |p: &Value| p["changed"].as_array().unwrap().iter().find(|c| c["path"] == json!(path) && want(c)).cloned();
        until(ws, "workspaces:memory", &of)
    };
    // The memory's first sight is a baseline, so the poll must have had one:
    // a file made now, and again until it is seen to move.
    let probe = mem.join("topics/probe.md");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut i = 0;
    loop {
        assert!(Instant::now() < deadline, "the poll never saw the memory");
        i += 1;
        std::fs::write(&probe, "x".repeat(i)).unwrap();
        ws.get_mut().set_read_timeout(Some(Duration::from_secs(4))).unwrap();
        let Ok(msg) = ws.read() else { continue };
        let v: Value = serde_json::from_str(msg.to_text().unwrap()).unwrap_or(Value::Null);
        if v["event"] == json!("workspaces:memory") {
            break;
        }
    }
    ws.get_mut().set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let secret = "# NAS\nSECRET-MEMORY\n";
    let w = call(&mut ws, "workspace_memory_write", json!({ "id": id, "path": "topics/nas.md", "content": secret }))["ok"].clone();
    let saved = w["rev"].as_str().unwrap_or_else(|| panic!("{w}")).to_string();
    let seen = wait(&mut ws, "topics/nas.md", &|c| c["rev"] == json!(saved));
    assert_eq!((&seen["mtime_ms"], &seen["size"]), (&w["mtime_ms"], &json!(secret.len())), "its own save");
    std::fs::write(mem.join("topics/nas.md"), "# NAS\nan agent's\n").unwrap();
    let theirs = wait(&mut ws, "topics/nas.md", &|c| c["rev"] != json!(saved))["rev"].clone();
    let e = call(&mut ws, "workspace_memory_write", json!({ "id": id, "path": "topics/nas.md", "content": secret, "expectedRev": saved }));
    assert!(e["err"].as_str().is_some_and(|e| e.contains("changed on disk")), "{e}");
    let k = call(&mut ws, "workspace_memory_write", json!({ "id": id, "path": "topics/nas.md", "content": secret, "expectedRev": theirs, "keepHistory": true }));
    assert!(k["ok"]["mtime_ms"].is_u64(), "{k}");
    let told = until(&mut ws, "workspaces:history", &|p| Some(p["commit"].clone()));
    let l = call(&mut ws, "workspace_memory_log", json!({ "id": id }))["ok"].clone();
    let kept = l["changes"][0].clone();
    assert!(kept["subject"].as_str().is_some_and(|s| s.starts_with("Before keeping your text")), "{l}");
    let commit = kept["commit"].as_str().unwrap();
    assert_eq!(told, json!(commit), "the commit that landed");
    let d = call(&mut ws, "workspace_memory_diff", json!({ "id": id, "commit": commit, "path": "topics/nas.md" }))["ok"].clone();
    assert!(d["file"]["diff"]["patch"].as_str().is_some_and(|p| p.contains("+an agent's")), "{d}");
    let old = call(&mut ws, "workspace_memory_file", json!({ "id": id, "path": "topics/nas.md", "commit": commit }))["ok"].clone();
    assert_eq!(old["content"], json!("# NAS\nan agent's\n"));
    let r = call(&mut ws, "workspace_memory_revert", json!({ "id": id, "commit": commit }))["ok"].clone();
    assert_eq!((r["change"].is_null(), &r["conflicts"]), (true, &json!(["topics/nas.md"])), "the file was saved over since: {r}");
    let l = call(&mut ws, "workspace_memory_log", json!({ "id": id, "n": 1 }))["ok"].clone();
    let edit = l["changes"][0]["commit"].as_str().unwrap().to_string();
    assert_eq!(l["changes"][0]["kind"], json!("edit"), "the dirty tree was committed first: {l}");
    let r = call(&mut ws, "workspace_memory_revert", json!({ "id": id, "commit": edit }))["ok"].clone();
    assert_eq!(r["change"]["kind"], json!("undo"), "{r}");
    assert_eq!(std::fs::read_to_string(mem.join("topics/nas.md")).unwrap(), "# NAS\nan agent's\n");
    let p = call(&mut ws, "workspace_memory_file", json!({ "id": id, "path": "../chats.json" }));
    assert!(p["err"].is_string(), "{p}");
    drop(ws);
    assert_eq!(sb.terminate().code(), Some(0));
    let log = std::fs::read_to_string(sb.cfg().join("audit.jsonl")).unwrap();
    assert!(!log.contains("SECRET-MEMORY"), "the memory's text reached the log");
    let recs: Vec<Value> = log.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let of = |row: &str| recs.iter().filter(|r| r["cmd"] == json!(row)).cloned().collect::<Vec<_>>();
    assert_eq!((of("workspace_memory_make").len(), of("workspace_memory_write").len(), of("workspace_memory_revert").len()), (1, 3, 2));
    assert_eq!((&of("workspace_memory_revert")[1]["detail"]["commit"], &of("workspace_memory_revert")[1]["detail"]["workspace"]), (&json!(edit), &json!(id)));
    assert!(of("workspace_memory_write")[0]["detail"]["sha256"].is_string());
    for r in ["workspace_memory", "workspace_memory_file", "workspace_memory_log", "workspace_memory_diff"] {
        assert!(of(r).is_empty(), "{r} is a read");
    }
}

/// The ideas folder of a SPAWNED serve is the one `WORKTREES_IDEAS_DIR`
/// names, never `$HOME`'s, and an edit made outside the app reaches a client
/// as `ideas:changed` carrying an mtime no row answered with — which is how a
/// client tells it from its own save, whose mtime the row DID answer with.
#[test]
fn a_spawned_serves_ideas_live_where_the_override_says_and_an_outside_edit_is_an_event() {
    let mut sb = Sandbox::new("ideas");
    let folder = sb.root.join("ideas-here");
    let sf = sb.launch_env(&[], &[("WORKTREES_IDEAS_DIR", folder.to_str().unwrap())]);
    let mut ws = connect(&sf, "tauri://localhost");
    // The poll's first tick takes the folder's baseline, and the same tick
    // always pushes `sessions:busy` (after the ideas beat): act only after
    // it, or the create and the save are the baseline and no event is due.
    listen(&mut ws, &["ideas:changed", "sessions:busy"]);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        assert!(Instant::now() < deadline, "the poll never ticked");
        let v: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        if v["event"] == json!("sessions:busy") {
            break;
        }
    }
    let r = rpc(&mut ws, 1, "ideas_list", json!({}));
    assert_eq!(r["ok"]["ideas"], json!([]), "{r}");
    assert!(!folder.exists(), "a listing creates nothing");
    let d = rpc(&mut ws, 2, "idea_create", json!({ "title": "From the test" }))["ok"].clone();
    let id = d["id"].as_str().unwrap_or_else(|| panic!("{d}")).to_string();
    let file = folder.join("from-the-test.md");
    assert!(file.is_file(), "under the override");
    assert!(!sb.root.join("home/.local/share/worktrees/ideas").exists(), "and not under HOME");
    let saved = rpc(&mut ws, 3, "idea_write", json!({ "id": id, "content": format!("{}\nmine\n", d["content"].as_str().unwrap()), "expectedMtime": d["mtime_ms"] }))["ok"]["mtime_ms"]
        .as_u64()
        .unwrap();
    // The poll's next tick names the app's own save, at the mtime it answered.
    // A tick may have caught the create first; read until the save's turn.
    let wait = |ws: &mut WebSocket<TcpStream>, want: &dyn Fn(u64) -> bool| -> u64 {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut heard = Vec::new();
        loop {
            assert!(Instant::now() < deadline, "no ideas:changed for {id}; heard {heard:?}");
            let v: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            heard.push(v.get("event").cloned().unwrap_or(Value::Null).to_string() + &v.get("payload").map(|p| p.to_string()).unwrap_or_default().chars().take(200).collect::<String>());
            if v["event"] != json!("ideas:changed") {
                continue;
            }
            for c in v["payload"]["changed"].as_array().unwrap() {
                let m = c["mtime_ms"].as_u64().unwrap();
                if c["id"] == json!(id) && want(m) {
                    return m;
                }
            }
        }
    };
    assert_eq!(wait(&mut ws, &|m| m == saved), saved, "its own save");
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&file, format!("{}\nfrom another editor\n", d["content"].as_str().unwrap())).unwrap();
    let outside = wait(&mut ws, &|m| m != saved);
    assert_ne!(outside, saved, "an outside edit carries an mtime no row answered with");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A Claude session resumed from another folder (`claude --resume <id>`):
/// its probe names the resume's cwd, while Claude keeps appending to the
/// transcript in the project folder of the cwd it was BORN in. The chat and
/// the nav's model label read it there (`agent::transcript_path`); before the
/// fix the chat said "No messages" under "Claude is working" (2026-11-14,
/// Claude Code 2.1.325). A session in no folder keeps today's empty answer.
#[test]
fn a_resumed_sessions_transcript_is_read_from_the_folder_it_was_born_in() {
    if !PrivateTmux::available() {
        eprintln!("skipped: no tmux on PATH");
        return;
    }
    let mut sb = Sandbox::new("resumed");
    let tmux = PrivateTmux::new("resumed");
    let repo = sb.root.join("projects/repo");
    std::fs::create_dir_all(&repo).unwrap();
    git_in(&repo, &["init", "-q"]);
    git_in(&repo, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "init"]);
    let root = std::fs::canonicalize(&repo).unwrap().to_string_lossy().into_owned();
    let claude = fake_claude(&sb.root.join("fake"));
    let conf = tmux.keep_dead_panes();
    let session = "repo-(main)";
    let made = tmux.run(&["-f", &conf, "new-session", "-d", "-s", session, "-c", &root, "-x", "80", "-y", "24", &fake_claude_cmd(&claude, &tmux.err_file())]);
    assert!(made.status.success(), "private tmux: {}", String::from_utf8_lossy(&made.stderr));
    tmux.wait_for_cwd(&format!("={session}:"), &root);
    let shown = tmux.run(&["display-message", "-p", "-t", &format!("={session}:"), "#{pane_pid}|#{window_id}|#{pane_id}"]);
    let shown = String::from_utf8_lossy(&shown.stdout).trim().to_string();
    let mut it = shown.split('|');
    let (pid, window, pane) = (it.next().unwrap().to_string(), it.next().unwrap().to_string(), it.next().unwrap().to_string());
    let claude_home = sb.root.join("home/.claude");
    std::fs::create_dir_all(claude_home.join("sessions")).unwrap();
    let probe = |sid: &str| {
        std::fs::write(
            claude_home.join(format!("sessions/{pid}.json")),
            json!({ "pid": pid.parse::<i64>().unwrap(), "cwd": root, "status": "busy", "kind": "interactive",
                    "tmux": format!("{session}:{window}.{pane}"), "sessionId": sid }).to_string(),
        )
        .unwrap();
    };
    let sid = "6a94c3da-1111-4111-8111-111111111111";
    probe(sid);
    // Born in another place's folder; the resume's folder exists and holds
    // another session, as (main)'s does.
    let mangle = |d: &str| -> String { d.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect() };
    let born = claude_home.join("projects").join(mangle(&format!("{root}/.worktrees/elsewhere")));
    std::fs::create_dir_all(&born).unwrap();
    std::fs::write(born.join(format!("{sid}.jsonl")), include_str!("../../worktrees-core/tests/fixtures/transcripts/claude-2.1.309.jsonl")).unwrap();
    let here = claude_home.join("projects").join(mangle(&root));
    std::fs::create_dir_all(&here).unwrap();
    std::fs::write(here.join("6a94c3da-2222-4222-8222-222222222222.jsonl"), "{}\n").unwrap();
    sb.register(&root, "repo");
    let sf = sb.launch_env(&["--allow-origin", "http://localhost:1420"], &[("TMUX", &tmux.env())]);
    let mut ws = connect(&sf, "http://localhost:1420");

    let r = rpc(&mut ws, 1, "agent_turns", json!({ "repo": root, "slug": "(main)" }));
    assert_eq!(r["ok"]["harness"], json!("claude"), "{r}");
    assert!(!r["ok"]["turns"].as_array().unwrap_or_else(|| panic!("{r}")).is_empty(), "{r}");
    let r = rpc(&mut ws, 2, "list_places", json!({ "repo": root }));
    let main = r["ok"]["places"].as_array().and_then(|ps| ps.iter().find(|p| p["slug"] == json!("(main)"))).unwrap_or_else(|| panic!("{r}"));
    assert!(main["agent_sessions"]["claude"]["model"].is_string(), "the model label reads the same file: {main}");

    // A session in no folder: the answer it always had, an empty conversation.
    probe("6a94c3da-3333-4333-8333-333333333333");
    let r = rpc(&mut ws, 3, "agent_turns", json!({ "repo": root, "slug": "(main)" }));
    assert_eq!(r["ok"]["turns"], json!([]), "{r}");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A new project's first commit is by the identity the CLIENT names, never
/// the global one (the owner's rule, 2026-12-11), through the rows the app
/// calls, in a spawned serve whose git has a global config of the test's own
/// that HAS an identity:
/// - `create_project` with none, half of one, or a `-`-led or control-
///   character value is refused, and nothing is made;
/// - with one, the new repository's own config holds it, its first commit's
///   author and committer are it, and the global config is not written;
/// - `commit_identities` offers that project's identity and the global one,
///   and says a repository's own;
/// - `create_initial_commit` asks nothing of an unborn repository with its
///   own email, refuses one without, and takes the identity it is given;
/// - `init_repo` of a plain folder refuses none and takes one.
#[test]
fn a_new_projects_first_commit_is_by_the_identity_the_client_names() {
    let mut sb = Sandbox::new("ident");
    let home = sb.root.join("home");
    let global = home.join("gitconfig");
    std::fs::write(&global, "[user]\n\tname = G Global\n\temail = g@g\n[commit]\n\tgpgsign = false\n").unwrap();
    let before = std::fs::read(&global).unwrap();
    let genv: [(&str, &str); 3] = [("GIT_CONFIG_GLOBAL", global.to_str().unwrap()), ("GIT_CONFIG_NOSYSTEM", "1"), ("HOME", home.to_str().unwrap())];
    // This test's own git: the sandbox's HOME and global config, never the
    // developer's, and no identity variables from the shell.
    let xdg = sb.root.join("xdg");
    let g = |dir: &Path, args: &[&str]| -> String {
        let mut c = Command::new("git");
        c.arg("-C").arg(dir).args(args).envs(genv).env("XDG_CONFIG_HOME", &xdg);
        for k in ["GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL", "EMAIL", "GIT_DIR"] {
            c.env_remove(k);
        }
        let o = c.output().unwrap();
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    };
    let unborn = |sb: &Sandbox, name: &str| -> String {
        let dir = sb.root.join("projects").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        g(&dir, &["init", "-q"]);
        let root = std::fs::canonicalize(&dir).unwrap().to_string_lossy().into_owned();
        sb.register(&root, name);
        root
    };
    let kept = unborn(&sb, "kept");
    g(Path::new(&kept), &["config", "--local", "user.name", "K Kept"]);
    g(Path::new(&kept), &["config", "--local", "user.email", "k@k"]);
    let bare = unborn(&sb, "bare");
    let code = sb.root.join("code");
    std::fs::create_dir_all(&code).unwrap();
    let code = std::fs::canonicalize(&code).unwrap();
    let plain = code.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    // The TMUX of the shell running the test is never serve's: a socket that
    // is not there, so nothing here can reach the developer's server.
    let tmux = format!("{},1,0", sb.root.join("no-tmux").display());
    let mut env: Vec<(&str, &str)> = genv.to_vec();
    env.push(("TMUX", &tmux));
    let sf = sb.launch_env(&[], &env);
    let mut ws = connect(&sf, "tauri://localhost");
    let mut n = 0;
    let mut call = |ws: &mut WebSocket<TcpStream>, cmd: &str, args: Value| {
        n += 1;
        rpc(ws, n, cmd, args)
    };
    let err = |r: Value| r["err"].as_str().unwrap_or_else(|| panic!("refused: {r}")).to_string();

    // Refused, and nothing is made.
    let p = code.join("p");
    for (who, words) in [
        (json!({}), "give a name and an email"),
        (json!({ "author_name": "T Tester" }), "email too"),
        (json!({ "author_name": "-c", "author_email": "t@t" }), "may not begin with '-'"),
        (json!({ "author_name": "T Tester", "author_email": "--global" }), "may not begin with '-'"),
        (json!({ "author_name": "T\u{1b}[2J", "author_email": "t@t" }), "control"),
        (json!({ "author_name": "T Tester", "author_email": "nobody" }), "not an address"),
    ] {
        let mut args = json!({ "location": code, "name": "p" });
        args.as_object_mut().unwrap().extend(who.as_object().unwrap().clone());
        let e = err(call(&mut ws, "create_project", args.clone()));
        assert!(e.contains(words), "{args}: {e}");
        assert!(!p.exists(), "{args}: nothing made");
    }
    // Made, by the identity given.
    // The app's spelling (`identArgs`): the row takes camelCase as well.
    let r = call(&mut ws, "create_project", json!({ "location": code, "name": "p", "authorName": "T Tester", "authorEmail": "t@t" }));
    assert!(r["ok"]["projects"].is_array(), "{r}");
    assert_eq!(g(&p, &["config", "--local", "user.name"]), "T Tester");
    assert_eq!(g(&p, &["config", "--local", "user.email"]), "t@t");
    assert_eq!(g(&p, &["log", "-1", "--format=%an|%ae|%cn|%ce|%s"]), "T Tester|t@t|T Tester|t@t|Initial commit");

    // The choices: the new project's identity and the global one (the two
    // unborn ones: `kept` has its own, `bare` none).
    let r = call(&mut ws, "commit_identities", json!({}));
    let choices = r["ok"]["choices"].as_array().unwrap_or_else(|| panic!("{r}")).clone();
    let by = |email: &str| choices.iter().find(|c| c["email"] == json!(email)).cloned().unwrap_or_else(|| panic!("{email} in {choices:?}"));
    assert_eq!((by("t@t")["name"].clone(), by("t@t")["projects"].clone(), by("t@t")["global"].clone()), (json!("T Tester"), json!(["p"]), json!(false)));
    assert_eq!((by("g@g")["name"].clone(), by("g@g")["global"].clone()), (json!("G Global"), json!(true)));
    assert_eq!(by("k@k")["projects"], json!(["kept"]));
    assert!(r["ok"].get("local").is_none(), "{r}");
    let r = call(&mut ws, "commit_identities", json!({ "repo": kept }));
    assert_eq!(r["ok"]["local"], json!({ "name": "K Kept", "email": "k@k" }), "{r}");
    let r = call(&mut ws, "commit_identities", json!({ "repo": bare }));
    assert_eq!(r["ok"]["local"], json!({}), "{r}");

    // An unborn repository with its own email: nothing asked, its own kept.
    let r = call(&mut ws, "create_initial_commit", json!({ "repo": kept }));
    assert!(r["ok"].is_object(), "{r}");
    assert_eq!(g(Path::new(&kept), &["log", "-1", "--format=%an|%ae"]), "K Kept|k@k");
    // Without one: refused until it is given.
    let e = err(call(&mut ws, "create_initial_commit", json!({ "repo": bare })));
    assert!(e.contains("give a name and an email") && e.contains("Nothing was committed"), "{e}");
    assert_eq!(g(Path::new(&bare), &["rev-parse", "--verify", "-q", "HEAD"]), "", "no commit");
    let r = call(&mut ws, "create_initial_commit", json!({ "repo": bare, "author_name": "B Bare", "author_email": "b@b" }));
    assert!(r["ok"].is_object(), "{r}");
    assert_eq!(g(Path::new(&bare), &["log", "-1", "--format=%an|%ae"]), "B Bare|b@b");

    // A plain folder.
    let e = err(call(&mut ws, "init_repo", json!({ "dir": plain })));
    assert!(e.contains("give a name and an email"), "{e}");
    assert!(!plain.join(".git").exists(), "nothing made");
    let r = call(&mut ws, "init_repo", json!({ "dir": plain, "author_name": "T Tester", "author_email": "t@t" }));
    assert!(r["ok"].is_object(), "{r}");
    assert_eq!(g(&plain, &["log", "-1", "--format=%an|%ae"]), "T Tester|t@t");

    assert_eq!(std::fs::read(&global).unwrap(), before, "the global config is never written");
    assert_eq!(sb.terminate().code(), Some(0));
}

/// A `tailscale` in `dir` that keeps its one mapping in `dir/map`. Written by
/// a child, as [`fake_chat_claude`] is.
fn fake_tailscale(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let d = dir.display();
    let body = format!(
        "#!/bin/sh\ncase \"$*\" in\n\
         'status --json') echo '{{\"BackendState\":\"Running\",\"CertDomains\":[\"fake.tail0.ts.net\"],\"Self\":{{\"DNSName\":\"fake.tail0.ts.net.\",\"TailscaleIPs\":[]}},\"Peer\":{{\"k\":{{\"UserID\":1}}}},\"User\":{{\"1\":{{\"LoginName\":\"owner@example.com\"}}}}}}';;\n\
         'serve status --json') cat '{d}/map' 2>/dev/null || echo '{{}}';;\n\
         *' off') rm -f '{d}/map';;\n\
         'serve --bg --https='*) p=${{3#--https=}}; printf '{{\"Web\":{{\"fake.tail0.ts.net:%s\":{{\"Handlers\":{{\"/\":{{\"Proxy\":\"%s\"}}}}}}}}}}' \"$p\" \"$4\" > '{d}/map';;\n\
         *) echo \"no such: $*\" >&2; exit 1;;\nesac\n"
    );
    let mut c = Command::new("sh").arg("-c").arg("cat > \"$1\" && chmod 755 \"$1\"").arg("sh").arg(dir.join("tailscale")).stdin(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(body.as_bytes()).unwrap();
    assert!(c.wait().unwrap().success());
}

/// The link to an agent's own chat, from the serve that knows the address to
/// the agents' server that hands it out, each finding the other as it does for
/// a user: neither is told where the other's files are.
#[test]
fn the_agents_server_hands_out_the_address_serve_answers_on() {
    let mut sb = Sandbox::new("chatlink");
    let fake = sb.root.join("fake");
    fake_tailscale(&fake);
    std::fs::write(sb.root.join("home/.profile"), format!("PATH=\"{}:$PATH\"; export PATH\n", fake.display())).unwrap();
    let repo = sb.root.join("proj");
    std::fs::create_dir_all(&repo).unwrap();
    assert!(Command::new("git").arg("-C").arg(&repo).args(["init", "-q", "-b", "main"]).status().unwrap().success());
    let c = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "x"];
    assert!(Command::new("git").arg("-C").arg(&repo).args(c).status().unwrap().success());
    let sockets = sb.root.join("tmux");
    let run = |args: &[&str], tmux: &Path| {
        let mut c = Command::new(bin());
        c.args(args).current_dir(&repo).env("HOME", sb.root.join("home")).env("XDG_CONFIG_HOME", sb.root.join("xdg"));
        // Claude Code gives it to every command it runs, and `mcp` goes by it
        // before the folder it is started in.
        c.env_remove("CLAUDE_PROJECT_DIR");
        c.env("SHELL", "/bin/sh").env_remove("TMUX").env("TMUX_TMPDIR", tmux).stdin(Stdio::null());
        c
    };
    std::fs::create_dir_all(&sockets).unwrap();
    let cli = |args: &[&str]| {
        let o = run(args, &sockets).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
    };
    // What an agent's server under the tmux server at `tmux` says of (main).
    let link = |tmux: &Path| {
        let mut m = run(&["mcp"], tmux).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let ask = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "place_status", "arguments": { "slug": "(main)" } } });
        m.stdin.take().unwrap().write_all(format!("{ask}\n").as_bytes()).unwrap();
        let out = String::from_utf8(m.wait_with_output().unwrap().stdout).unwrap();
        let r = out.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["id"] == 1).unwrap_or_else(|| panic!("no answer: {out}"));
        let st: Value = serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(st["branch"] == "main", "{st}");
        st.get("chat_link").map(|l| l.as_str().unwrap().to_string())
    };
    assert!(cli(&["projects", "add", repo.to_str().unwrap()]).contains("proj"));
    // The default config dir, as the app's serve and the user's own have it.
    let start = || run(&["serve"], &sockets).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let up = || {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let st = cli(&["serve", "web", "status"]);
            if st.contains("fake.tail0.ts.net") {
                return st;
            }
            assert!(Instant::now() < end, "serve is not up, or found another tailscale: {st}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    sb.child = Some(start());
    up();
    assert_eq!(link(&sockets), None, "web access is off");
    let on = cli(&["serve", "web", "on", "--login", "owner@example.com", "--https-port", "8473"]);
    let want = Some("https://fake.tail0.ts.net:8473/#chat=proj/%28main%29".to_string());
    assert_eq!(link(&sockets), want, "{on}");
    // An agent of another serve's tmux server is not on this page.
    let other = sb.root.join("tmux2");
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(link(&other), None, "another serve's agent was given this one's link");
    // A crash takes nothing back; the address must not outlive the serve.
    let mut c = sb.child.take().unwrap();
    c.kill().unwrap();
    c.wait().unwrap();
    assert_eq!(link(&sockets), None, "a dead serve's address was handed out");
}

/// Remote MCP through the binary: `worktrees serve mcp` turns it on in the
/// running serve, a stop takes its mapping down, and the next start, with
/// nobody asking, maps it again on the same port.
#[test]
fn remote_mcp_is_turned_on_by_the_cli_and_comes_back_with_serve() {
    let mut sb = Sandbox::new("mcp");
    let fake = sb.root.join("fake");
    fake_tailscale(&fake);
    // serve puts the login shell's PATH first (`fixup_gui_path`).
    std::fs::write(sb.root.join("home/.profile"), format!("PATH=\"{}:$PATH\"; export PATH\n", fake.display())).unwrap();
    sb.launch(&[]);
    let cfg = sb.cfg();
    let cli = |args: &[&str]| {
        let o = Command::new(bin()).args(["serve"]).args(args).arg("--config-dir").arg(&cfg).stdin(Stdio::null()).output().unwrap();
        (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
    };
    // Never this machine's own Tailscale: nothing is turned on unless the
    // fake is the one that answers.
    let (_, st) = cli(&["web", "status"]);
    assert!(st.contains("fake.tail0.ts.net"), "serve found another tailscale: {st}");
    // Whether this machine's 443 is free is not the question here.
    let https = (21000..21100).find(|p| TcpStream::connect(("127.0.0.1", *p)).is_err() && TcpStream::connect(("::1", *p)).is_err()).unwrap().to_string();
    let name = format!("fake.tail0.ts.net:{https}");
    let map = || std::fs::read_to_string(fake.join("map")).unwrap_or_default();

    assert!(cli(&["mcp"]).1.contains("remote MCP: off") && map().is_empty());
    assert!(!cli(&["mcp", "on"]).0, "how far it reaches must be said");
    assert!(cli(&["mcp", "connect", "Duet"]).1.contains("not on"));
    let (ok, out) = cli(&["mcp", "on", "--tailnet", "--https-port", &https]);
    assert!(ok && out.contains(&format!("https://{name}/mcp (this tailnet only)")), "{out}");
    let on = map();
    let port: u16 = on.split("127.0.0.1:").nth(1).and_then(|s| s.split('"').next()).unwrap().parse().unwrap();
    assert!((18800..=18899).contains(&port), "{port}: not one the OS gives to anybody");
    let get = |path: &str| {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(format!("GET {path} HTTP/1.1\r\nHost: {name}\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
        let mut b = String::new();
        s.read_to_string(&mut b).unwrap();
        b
    };
    assert!(get("/.well-known/oauth-protected-resource/mcp").contains(&format!("\"resource\":\"https://{name}/mcp\"")));
    assert!(get("/").starts_with("HTTP/1.1 404"), "nothing of the app is there");
    let (ok, out) = cli(&["mcp", "connect", "Duet"]);
    assert!(!ok && out.contains("passkey"), "{out}");

    assert!(sb.terminate().success());
    assert!(map().is_empty(), "a stopped serve left its mapping: {}", map());
    sb.launch(&[]);
    let deadline = Instant::now() + Duration::from_secs(20);
    while map() != on {
        assert!(Instant::now() < deadline, "it did not come back: {:?}", map());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(cli(&["mcp", "off"]).1.contains("remote MCP: off") && map().is_empty());

    // Killed while it was on, and off by the time it is started again: what
    // it left mapped is taken down, and another program's never is.
    assert!(cli(&["mcp", "on", "--tailnet", "--https-port", &https]).0);
    let left = map();
    assert!(!left.is_empty());
    let switch = cfg.join("serve-mcp.json");
    let off = std::fs::read_to_string(&switch).unwrap().replace("\"on\": true", "\"on\": false");
    sb.kill();
    std::fs::write(&switch, &off).unwrap();
    assert_eq!(map(), left, "a killed serve cannot clean up");
    let theirs = left.replace(&format!("127.0.0.1:{port}"), "127.0.0.1:18791");
    assert_ne!(left, theirs);
    let gone = |what: &str| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while std::fs::read_to_string(cfg.join("serve-mcp-mapping.json")).unwrap().contains("https_port") {
            assert!(Instant::now() < deadline, "{what}: never looked at");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let record = std::fs::read(cfg.join("serve-mcp-mapping.json")).unwrap();
    sb.launch(&[]);
    gone("ours");
    assert!(map().is_empty(), "left: {}", map());
    sb.kill();
    std::fs::write(cfg.join("serve-mcp-mapping.json"), record).unwrap();
    std::fs::write(fake.join("map"), &theirs).unwrap();
    sb.launch(&[]);
    gone("theirs");
    assert_eq!(map(), theirs);
}
