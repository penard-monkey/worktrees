//! What the web listener asks of the tailnet, through the `tailscale` CLI —
//! shelled out, as git and tmux are (AGENTS.md: "faithful port; keeps the
//! harness intercepting"), so there is no LocalAPI client here and nothing
//! that depends on where tailscaled keeps its socket on this OS.
//!
//! Four questions and two acts:
//!
//! - [`Tailnet::status`]: is this host on a tailnet, under which ts.net name
//!   and addresses, tagged or not, and which logins own its untagged peers
//!   (the console's suggestion for the allowed login).
//! - [`Tailnet::whois`]: who owns a tailnet address — the identity check
//!   (`docs/proposals/web-edition.md` §1.3).
//! - [`Tailnet::serve_status`]: what Tailscale Serve maps on this host.
//! - [`Tailnet::serve_on`] / [`Tailnet::serve_off`]: map one HTTPS port to
//!   the web listener's loopback port, in the background, and remove it.
//!
//! Measured on Tailscale 1.106.5, macOS, 2026-12-21 (`.planning` S2): Serve
//! proxies `https://<host>:<port>/` to the loopback port, carries a WebSocket
//! upgrade, sets `X-Forwarded-For` to the peer's tailnet address (REPLACING
//! one the client sent) and strips client-sent `Tailscale-User-*` headers. A
//! request from a TAGGED node carries no user identity at all, and its
//! `whois` login is the node's own pseudo-login.
//!
//! The parsers are pure functions over the CLI's JSON, so the tests feed them
//! the shapes measured that day, trimmed.

use std::net::IpAddr;
use std::path::PathBuf;

use serde_json::Value;

/// How long one `tailscale` call may take. `whois` runs on every upgrade and
/// sign-in, so it must not hold a request for long; tailscaled answers in
/// milliseconds when it is up.
pub const CALL_SECS: u64 = 5;

/// What `tailscale status --json` says about this host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `BackendState`: `Running` when the host is on its tailnet.
    pub backend: String,
    /// The host's ts.net name, without the trailing dot. `None` with MagicDNS
    /// off, which also means no HTTPS certificate.
    pub dns_name: Option<String>,
    /// The host's own tailnet addresses.
    pub ips: Vec<IpAddr>,
    /// The host's own node is tagged (it then carries no user identity).
    pub tagged: bool,
    /// The names this host may hold an HTTPS certificate for (`CertDomains`):
    /// empty when the tailnet's HTTPS feature is off.
    pub cert_domains: Vec<String>,
    /// The tailnet's OWN logins that own an untagged peer of this host (a
    /// node shared in from another tailnet, `ShareeNode`, counts for nobody),
    /// most nodes first. The Web access setting preselects the one when there
    /// is exactly one and the owner confirms it; with more, the owner picks.
    /// Never chosen silently: web access stays off until a login is confirmed.
    pub logins: Vec<String>,
}

impl Status {
    pub fn running(&self) -> bool {
        self.backend == "Running"
    }

    /// The name Serve's certificate is for, when HTTPS can be had at all.
    pub fn https_name(&self) -> Option<&str> {
        let n = self.dns_name.as_deref()?;
        self.cert_domains.iter().any(|d| d == n).then_some(n)
    }
}

/// What `tailscale whois --json <addr>` says about a peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whois {
    /// `UserProfile.LoginName`.
    pub login: String,
    /// `Node.Name`, without the trailing dot.
    pub node: String,
    /// `Node.Tags` is non-empty.
    pub tagged: bool,
}

/// One HTTPS port's mapping in `tailscale serve status --json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapping {
    pub https_port: u16,
    /// The proxy target of its `/` handler, if that is what it has.
    pub proxy: Option<String>,
    /// Tailscale Funnel answers for it: the internet reaches it.
    pub public: bool,
    /// It has handlers other than one `/` proxy (a path, a static dir, text).
    pub other: bool,
}

/// The tailnet, as the web listener asks it. [`Cli`] is the real one; the
/// tests script one.
pub trait Tailnet: Send + Sync {
    fn status(&self) -> Result<Status, String>;
    fn whois(&self, addr: IpAddr) -> Result<Whois, String>;
    fn serve_status(&self) -> Result<Vec<Mapping>, String>;
    fn serve_on(&self, https_port: u16, target_port: u16) -> Result<(), String>;
    fn serve_off(&self, https_port: u16) -> Result<(), String>;
    /// `serve_on`, answering to the internet as well (Tailscale Funnel).
    fn funnel_on(&self, https_port: u16, target_port: u16) -> Result<(), String>;
    fn funnel_off(&self, https_port: u16) -> Result<(), String>;
    /// [`listening`], for a test to script the well-known ports with.
    fn listening(&self, port: u16) -> bool {
        listening(port)
    }
}

/// The `tailscale` CLI.
pub struct Cli {
    bin: Option<PathBuf>,
}

/// Where the macOS app keeps its CLI when it has not been installed onto
/// PATH (Tailscale.app's Settings offers that install, and not every user
/// takes it).
const MAC_APP_CLI: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";

impl Cli {
    pub fn find() -> Cli {
        let bin = worktrees_core::profile::bin_on_path("tailscale").or_else(|| {
            let p = PathBuf::from(MAC_APP_CLI);
            (cfg!(target_os = "macos") && p.is_file()).then_some(p)
        });
        Cli { bin }
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        let bin = self.bin.as_ref().ok_or(ERR_NO_CLI)?;
        let mut cmd = worktrees_core::childenv::command(bin);
        cmd.args(args);
        let out = worktrees_core::proc::run_deadline(cmd, CALL_SECS).map_err(|e| format!("tailscale {}: {e}", args.join(" ")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no message");
            return Err(format!("tailscale {}: {}", args.first().copied().unwrap_or(""), clip(first)));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

/// Said when there is no `tailscale` to run.
pub const ERR_NO_CLI: &str = "Tailscale is not installed here (no `tailscale` command on PATH)";

fn clip(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(200).collect()
}

impl Tailnet for Cli {
    fn status(&self) -> Result<Status, String> {
        parse_status(&self.run(&["status", "--json"])?)
    }
    fn whois(&self, addr: IpAddr) -> Result<Whois, String> {
        parse_whois(&self.run(&["whois", "--json", &addr.to_string()])?)
    }
    fn serve_status(&self) -> Result<Vec<Mapping>, String> {
        parse_serve_status(&self.run(&["serve", "status", "--json"])?)
    }
    fn serve_on(&self, https_port: u16, target_port: u16) -> Result<(), String> {
        let https = format!("--https={https_port}");
        let target = format!("http://127.0.0.1:{target_port}");
        self.run(&["serve", "--bg", &https, &target]).map(|_| ())
    }
    fn serve_off(&self, https_port: u16) -> Result<(), String> {
        let https = format!("--https={https_port}");
        self.run(&["serve", &https, "off"]).map(|_| ())
    }
    fn funnel_on(&self, https_port: u16, target_port: u16) -> Result<(), String> {
        let https = format!("--https={https_port}");
        let target = format!("http://127.0.0.1:{target_port}");
        self.run(&["funnel", "--bg", &https, &target]).map(|_| ())
    }
    fn funnel_off(&self, https_port: u16) -> Result<(), String> {
        let https = format!("--https={https_port}");
        self.run(&["funnel", &https, "off"]).map(|_| ())
    }
}

fn json(text: &str, what: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| format!("tailscale {what}: not the JSON this build reads"))
}

fn strip_dot(s: &str) -> String {
    s.strip_suffix('.').unwrap_or(s).to_ascii_lowercase()
}

pub fn parse_status(text: &str) -> Result<Status, String> {
    let v = json(text, "status")?;
    let backend = v["BackendState"].as_str().unwrap_or("").to_string();
    let me = &v["Self"];
    let dns_name = me["DNSName"].as_str().filter(|s| !s.is_empty()).map(strip_dot);
    let ips = me["TailscaleIPs"].as_array().into_iter().flatten().filter_map(|i| i.as_str()?.parse().ok()).collect();
    let tagged = me["Tags"].as_array().is_some_and(|t| !t.is_empty());
    let cert_domains = v["CertDomains"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(strip_dot)).collect();
    // Count each untagged peer under its owner's login.
    let users = v["User"].as_object();
    let login_of = |uid: &Value| -> Option<String> {
        let key = match uid {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => return None,
        };
        users?.get(&key)?["LoginName"].as_str().map(String::from)
    };
    let mut counts: Vec<(String, usize)> = Vec::new();
    for p in v["Peer"].as_object().into_iter().flat_map(|m| m.values()) {
        if p["Tags"].as_array().is_some_and(|t| !t.is_empty()) || p["ShareeNode"].as_bool() == Some(true) {
            continue;
        }
        let Some(login) = login_of(&p["UserID"]) else { continue };
        match counts.iter_mut().find(|(l, _)| *l == login) {
            Some((_, n)) => *n += 1,
            None => counts.push((login, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(Status { backend, dns_name, ips, tagged, cert_domains, logins: counts.into_iter().map(|(l, _)| l).collect() })
}

pub fn parse_whois(text: &str) -> Result<Whois, String> {
    let v = json(text, "whois")?;
    let login = v["UserProfile"]["LoginName"].as_str().filter(|s| !s.is_empty()).ok_or("tailscale whois: no login")?.to_string();
    let node = v["Node"]["Name"].as_str().map(strip_dot).unwrap_or_default();
    let tagged = v["Node"]["Tags"].as_array().is_some_and(|t| !t.is_empty());
    Ok(Whois { login, node, tagged })
}

pub fn parse_serve_status(text: &str) -> Result<Vec<Mapping>, String> {
    let v = json(text, "serve status")?;
    let mut out = Vec::new();
    read_config(&v, &mut out);
    // One a terminal holds open (`tailscale serve` or `funnel` without
    // `--bg`) is under its session, and takes its port just the same.
    for held in v["Foreground"].as_object().into_iter().flat_map(|m| m.values()) {
        read_config(held, &mut out);
    }
    out.sort_by_key(|m| m.https_port);
    Ok(out)
}

fn read_config(v: &Value, out: &mut Vec<Mapping>) {
    let public = |port: u16| v["AllowFunnel"].as_object().into_iter().flatten().any(|(k, on)| on.as_bool() == Some(true) && k.rsplit_once(':').is_some_and(|(_, p)| p.parse() == Ok(port)));
    for (hostport, site) in v["Web"].as_object().into_iter().flatten() {
        let Some(port) = hostport.rsplit_once(':').and_then(|(_, p)| p.parse::<u16>().ok()) else { continue };
        let handlers = site["Handlers"].as_object();
        let root = handlers.and_then(|h| h.get("/"));
        let proxy = root.and_then(|r| r["Proxy"].as_str()).map(String::from);
        let other = handlers.is_some_and(|h| h.len() != 1) || (root.is_some() && proxy.is_none());
        out.push(Mapping { https_port: port, proxy, public: public(port), other });
    }
    // A TCP forward on a port, with no web handler on it, is still taken.
    for (port, t) in v["TCP"].as_object().into_iter().flatten() {
        let Ok(p) = port.parse::<u16>() else { continue };
        if out.iter().any(|m| m.https_port == p) {
            continue;
        }
        let _ = t;
        out.push(Mapping { https_port: p, proxy: None, public: public(p), other: true });
    }
}

/// Is `https_port` free for us, ours already, or someone else's?
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortUse {
    Free,
    Ours,
    Taken(String),
}

pub fn port_use(maps: &[Mapping], https_port: u16, target_port: u16) -> PortUse {
    let ours = format!("http://127.0.0.1:{target_port}");
    match maps.iter().find(|m| m.https_port == https_port) {
        None => PortUse::Free,
        Some(m) if !m.other && m.proxy.as_deref() == Some(ours.as_str()) => PortUse::Ours,
        Some(m) => PortUse::Taken(match &m.proxy {
            Some(p) if !m.other => format!("Tailscale Serve already maps HTTPS port {https_port} to {p}"),
            _ => format!("Tailscale Serve already uses HTTPS port {https_port} for something else"),
        }),
    }
}

/// Is `port` listened on by something `port_use` does not see? That sees
/// only Tailscale's own mappings, and Serve maps a port over a program that
/// listens on every address, taking the tailnet traffic it had.
///
/// Asked by CONNECTING to loopback, which answers alike on macOS and Linux
/// where a bind does not. A program bound to loopback alone counts too,
/// though Serve would take nothing from it; one bound to a tailnet address
/// alone is not seen.
///
/// Who it is cannot be told: Tailscale may be the one. For a tailnet-only
/// mapping it listens on the tailnet addresses, but on 443 with Funnel on it
/// listens on every address (macOS, 1.106, seen 2026-12-24). How soon that
/// ends with the mapping is not measured, so a port just unmapped is asked
/// again for [`LET_GO`] before it counts as taken ([`in_use`]).
pub fn listening(port: u16) -> bool {
    let from = std::time::Instant::now();
    still_listening(|left| answers(port, left), || from.elapsed(), std::thread::sleep)
}

/// How long whoever has the port is given to let go of it.
const LET_GO: std::time::Duration = std::time::Duration::from_secs(2);
const ASK_AGAIN: std::time::Duration = std::time::Duration::from_millis(200);

/// Whether `answers`, told how long it may take, is still so after
/// [`LET_GO`] by the clock `elapsed`: however slow each answer, no longer.
fn still_listening(mut answers: impl FnMut(std::time::Duration) -> bool, elapsed: impl Fn() -> std::time::Duration, sleep: impl Fn(std::time::Duration)) -> bool {
    while answers(LET_GO.saturating_sub(elapsed())) {
        let left = LET_GO.saturating_sub(elapsed());
        if left.is_zero() {
            return true;
        }
        sleep(ASK_AGAIN.min(left));
    }
    false
}

/// The refusal of a port that is [`listening`].
pub fn in_use(https_port: u16) -> String {
    format!("HTTPS port {https_port} is already in use by another program on this computer or by Tailscale itself: wait a moment and try again, or choose another port")
}

fn answers(port: u16, left: std::time::Duration) -> bool {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
    [IpAddr::from(Ipv4Addr::LOCALHOST), IpAddr::from(Ipv6Addr::LOCALHOST)].into_iter().any(|ip| {
        match TcpStream::connect_timeout(&SocketAddr::new(ip, port), left.clamp(LISTENING_LEAST, LISTENING_WAIT)) {
            Ok(_) => true,
            // Loopback refuses a free port at once: silence is a listener
            // whose queue is full.
            Err(e) => e.kind() == std::io::ErrorKind::TimedOut,
        }
    })
}

const LISTENING_WAIT: std::time::Duration = std::time::Duration::from_millis(500);
/// A free port has said so by then, on a busy computer too.
const LISTENING_LEAST: std::time::Duration = std::time::Duration::from_millis(50);

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A listener that closes late is waited for, and one that does not is
    /// still there at the end. On a clock of its own.
    #[test]
    fn a_port_is_given_a_moment_to_be_let_go_of() {
        use std::{cell::Cell, time::Duration};
        let closes = |at: Option<Duration>| {
            let t = Cell::new(Duration::ZERO);
            let r = still_listening(|_| at.is_none_or(|at| t.get() < at), || t.get(), |d| t.set(t.get() + d));
            (r, t.get())
        };
        assert_eq!(closes(Some(Duration::ZERO)), (false, Duration::ZERO), "a free port costs no wait");
        assert!(!closes(Some(Duration::from_millis(1500))).0);
        let (held, waited) = closes(None);
        assert!(held && waited == LET_GO, "{waited:?}");
        // One that never accepts takes all the time it is given.
        let t = Cell::new(Duration::ZERO);
        assert!(still_listening(|left| { t.set(t.get() + left.clamp(LISTENING_LEAST, LISTENING_WAIT)); true }, || t.get(), |d| t.set(t.get() + d)));
        assert!(t.get() >= LET_GO && t.get() <= LET_GO + LISTENING_LEAST, "{:?}", t.get());
    }

    #[test]
    fn a_program_on_the_port_is_seen_however_it_is_bound() {
        for addr in ["127.0.0.1:0", "0.0.0.0:0", "[::1]:0", "[::]:0"] {
            let Ok(l) = std::net::TcpListener::bind(addr) else {
                assert!(addr.starts_with('['), "{addr}: only IPv6 may be missing here");
                continue;
            };
            let port = l.local_addr().unwrap().port();
            assert!(answers(port, LET_GO), "{addr}");
        }
        // Not one just closed: a parallel test may have been given it.
        assert!(!answers(8477, LET_GO), "nothing listens there");
    }

    /// `tailscale status --json`, 1.106.5, trimmed to what is read.
    pub const STATUS: &str = r#"{
      "BackendState": "Running",
      "CertDomains": ["host.tail0.ts.net"],
      "Self": {"DNSName": "host.tail0.ts.net.", "TailscaleIPs": ["100.101.102.104", "fd7a:115c:a1e0::4"], "Tags": ["tag:worktrees"], "UserID": 1000000000000003},
      "User": {
        "1000000000000002": {"ID": 1000000000000002, "LoginName": "guest@example.com"},
        "1000000000000001": {"ID": 1000000000000001, "LoginName": "owner@example.com"}
      },
      "Peer": {
        "a": {"Tags": null, "UserID": 1000000000000001},
        "b": {"Tags": null, "UserID": 1000000000000001},
        "c": {"Tags": null, "UserID": 1000000000000002},
        "e": {"Tags": null, "UserID": 1000000000000002, "ShareeNode": true},
        "f": {"Tags": null, "UserID": 1000000000000002, "ShareeNode": true},
        "d": {"Tags": ["tag:server"], "UserID": 1000000000000002}
      }
    }"#;

    pub const WHOIS_OWNER: &str = r#"{"Node": {"Name": "mini.tail0.ts.net.", "Tags": null}, "UserProfile": {"LoginName": "owner@example.com", "DisplayName": "Owner"}}"#;
    pub const WHOIS_TAGGED: &str = r#"{"Node": {"Name": "host.tail0.ts.net.", "Tags": ["tag:worktrees"]}, "UserProfile": {"LoginName": "host.tail0.ts.net", "DisplayName": "host"}}"#;

    #[test]
    fn status_reads_the_host_and_its_owners() {
        let s = parse_status(STATUS).unwrap();
        assert!(s.running());
        assert_eq!(s.dns_name.as_deref(), Some("host.tail0.ts.net"));
        assert_eq!(s.https_name(), Some("host.tail0.ts.net"));
        assert!(s.tagged);
        assert_eq!(s.ips.len(), 2);
        assert_eq!(s.logins, ["owner@example.com", "guest@example.com"], "most untagged nodes first; a tagged or shared-in one counts for nobody");
        let no_https = parse_status(&STATUS.replace(r#"["host.tail0.ts.net"]"#, "[]")).unwrap();
        assert_eq!(no_https.https_name(), None, "no certificate without the tailnet's HTTPS feature");
        let stopped = parse_status(r#"{"BackendState":"Stopped","Self":{}}"#).unwrap();
        assert!(!stopped.running());
        assert!(parse_status("not json").is_err());
    }

    #[test]
    fn whois_reads_the_login_and_the_tags() {
        assert_eq!(parse_whois(WHOIS_OWNER).unwrap(), Whois { login: "owner@example.com".into(), node: "mini.tail0.ts.net".into(), tagged: false });
        assert!(parse_whois(WHOIS_TAGGED).unwrap().tagged);
        assert!(parse_whois(r#"{"Node":{}}"#).is_err(), "no login is no answer");
    }

    #[test]
    fn serve_status_reads_each_port_and_says_whose_it_is() {
        // Measured: one mapping, and none.
        let one = r#"{"TCP":{"8471":{"HTTPS":true}},"Web":{"host.tail0.ts.net:8471":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18471"}}}}}"#;
        let maps = parse_serve_status(one).unwrap();
        assert_eq!(maps, [Mapping { https_port: 8471, proxy: Some("http://127.0.0.1:18471".into()), public: false, other: false }]);
        assert_eq!(parse_serve_status("{}").unwrap(), []);
        assert_eq!(port_use(&maps, 8471, 18471), PortUse::Ours);
        assert_eq!(port_use(&maps, 443, 18471), PortUse::Free);
        assert!(matches!(port_use(&maps, 8471, 9999), PortUse::Taken(_)), "another target on our port is not ours to replace");
        let paths = r#"{"Web":{"h:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:1"},"/x":{"Path":"/tmp"}}}}}"#;
        assert!(matches!(port_use(&parse_serve_status(paths).unwrap(), 443, 1), PortUse::Taken(_)), "a mapping with more than ours is someone else's");
        let tcp = r#"{"TCP":{"443":{"TCPForward":"127.0.0.1:22"}}}"#;
        assert!(matches!(port_use(&parse_serve_status(tcp).unwrap(), 443, 1), PortUse::Taken(_)), "a TCP forward takes the port");
        let web = r#""Web":{"h:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:1"}}}}"#;
        let funnel = parse_serve_status(&format!(r#"{{{web},"AllowFunnel":{{"h:443":true,"h:8443":true}}}}"#)).unwrap();
        assert!(funnel[0].public && !parse_serve_status(&format!(r#"{{{web},"AllowFunnel":{{"h:443":false,"h:8443":true}}}}"#)).unwrap()[0].public);
        let held = parse_serve_status(&format!(r#"{{"Foreground":{{"s1":{{{web},"AllowFunnel":{{"h:443":true}}}}}}}}"#)).unwrap();
        assert_eq!(held, funnel, "one a terminal holds takes the port too");
    }
}
