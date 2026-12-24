//! The switch against a scripted tailnet: no real `tailscale` is called.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::super::web::file::{Passkey, Passkeys};
use super::super::web::tailscale::{Mapping, Status, Tailnet, Whois};
use super::access::{McpAccess, Reach, FILE};
use super::tests::{rig, Rig};
use worktrees_core::authz::Capability;
use worktrees_core::clientinbox;

#[derive(Default)]
struct Net {
    maps: Mutex<Vec<Mapping>>,
    /// The tailnet's policy lets this host use Funnel.
    no_funnel: bool,
    /// `funnel` maps, and then runs out of time.
    slow: bool,
}

impl Net {
    fn put(&self, https_port: u16, target: String, public: bool) {
        let mut m = self.maps.lock().unwrap();
        m.retain(|x| x.https_port != https_port);
        m.push(Mapping { https_port, proxy: Some(target), public, other: false });
    }
    fn at(&self, port: u16) -> Option<(String, bool)> {
        self.maps.lock().unwrap().iter().find(|m| m.https_port == port).map(|m| (m.proxy.clone().unwrap(), m.public))
    }
    fn unmap(&self, port: u16) {
        self.maps.lock().unwrap().retain(|m| m.https_port != port);
    }
}

impl Tailnet for Net {
    fn status(&self) -> Result<Status, String> {
        Ok(Status { backend: "Running".into(), dns_name: Some("host.tail0.ts.net".into()), ips: vec![], tagged: false, cert_domains: vec!["host.tail0.ts.net".into()], logins: vec![] })
    }
    fn whois(&self, _: std::net::IpAddr) -> Result<Whois, String> {
        Err("not asked".into())
    }
    fn serve_status(&self) -> Result<Vec<Mapping>, String> {
        Ok(self.maps.lock().unwrap().clone())
    }
    fn serve_on(&self, p: u16, t: u16) -> Result<(), String> {
        self.put(p, format!("http://127.0.0.1:{t}"), false);
        Ok(())
    }
    fn serve_off(&self, p: u16) -> Result<(), String> {
        self.unmap(p);
        Ok(())
    }
    fn funnel_on(&self, p: u16, t: u16) -> Result<(), String> {
        self.put(p, format!("http://127.0.0.1:{t}"), !self.no_funnel);
        if self.slow { Err("timed out".into()) } else { Ok(()) }
    }
    fn funnel_off(&self, p: u16) -> Result<(), String> {
        self.unmap(p);
        Ok(())
    }
}

struct Sw {
    g: Rig,
    net: Arc<Net>,
    a: Arc<McpAccess>,
}

fn switch(tag: &str, net: Net) -> Sw {
    let g = rig(tag);
    let net = Arc::new(net);
    let a = again(&g, &net);
    Sw { g, net, a }
}

/// Another serve over the same files.
fn again(g: &Rig, net: &Arc<Net>) -> Arc<McpAccess> {
    McpAccess::new(g.dir.join("cfg"), g.host.clone(), net.clone(), g.rt())
}

impl Sw {
    fn saved(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.g.dir.join("cfg").join(FILE)).unwrap()).unwrap()
    }
    fn port(&self) -> u64 {
        self.saved()["port"].as_u64().unwrap()
    }
    fn ours(&self) -> String {
        format!("http://127.0.0.1:{}", self.port())
    }
    fn answers(&self, port: u64) -> bool {
        std::net::TcpStream::connect(("127.0.0.1", port as u16)).is_ok()
    }
    fn passkey(&self) {
        let pk = Passkey { id: "pk1".into(), credential: "AQ".into(), public_key: "AQ".into(), alg: -7, sign_count: 0, rp_id: "host.tail0.ts.net".into(), name: "Phone".into(), created_at: 1, last_used: None };
        Passkeys::new(self.g.dir.join("cfg")).update(|f| { f.passkeys.push(pk); Ok(()) }).unwrap();
    }
}

#[test]
fn it_is_off_until_the_owner_says_how_far_it_reaches() {
    let s = switch("sw-off", Net::default());
    s.a.check();
    assert!(!s.g.dir.join("cfg").join(FILE).exists() && s.net.maps.lock().unwrap().is_empty());
    assert_eq!((&s.a.status_value()["on"], &s.a.status_value()["serving"]), (&json!(false), &json!(false)));
    let st = s.a.enable(Reach::Tailnet, None).unwrap();
    assert_eq!((&st["url"], &st["reach"]), (&json!("https://host.tail0.ts.net/mcp"), &json!("tailnet")));
    assert_eq!(s.net.at(443), Some((s.ours(), false)), "a tailnet address is not public");
    let st = s.a.enable(Reach::Public, Some(8443)).unwrap();
    assert_eq!((&st["url"], &st["reach"]), (&json!("https://host.tail0.ts.net:8443/mcp"), &json!("public")));
    assert_eq!((s.net.at(443), s.net.at(8443)), (None, Some((s.ours(), true))));
    let port = s.port();
    assert!(s.answers(port));
    let mut held = std::net::TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    held.write_all(b"GET /mcp HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    held.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    assert!(held.read(&mut [0; 4096]).unwrap() > 0);
    let st = s.a.disable().unwrap();
    assert_eq!(held.read(&mut [0; 16]).ok(), Some(0), "a connection that was open is closed");
    assert_eq!((&st["on"], &st["url"], s.net.at(8443)), (&json!(false), &Value::Null, None));
    assert_eq!((&s.saved()["on"], s.port()), (&json!(false), port));
    assert!(s.a.enable(Reach::Public, Some(8471)).unwrap_err().contains("443, 8443 or 10000"));
}

#[test]
fn a_port_that_is_something_elses_is_left_alone() {
    let s = switch("sw-taken", Net::default());
    s.net.put(443, "http://127.0.0.1:18791".into(), true);
    let e = s.a.enable(Reach::Public, Some(443)).unwrap_err();
    assert!(e.contains("18791"), "{e}");
    assert_eq!(s.net.at(443), Some(("http://127.0.0.1:18791".into(), true)));
    assert!(!s.g.dir.join("cfg").join(FILE).exists(), "nothing says on");
    // One that serves keeps serving when a change is refused.
    s.a.enable(Reach::Tailnet, Some(8443)).unwrap();
    assert!(s.a.enable(Reach::Public, Some(443)).is_err());
    assert_eq!(s.net.at(8443), Some((s.ours(), false)));
    assert!(s.answers(s.port()) && s.a.status_value()["reach"] == "tailnet");
    s.a.disable().unwrap();
    assert_eq!(s.net.at(443), Some(("http://127.0.0.1:18791".into(), true)));
}

#[test]
fn a_mapping_taken_away_or_changed_by_hand_turns_it_off() {
    let s = switch("sw-hand", Net::default());
    let changes: [(&str, fn(&Sw)); 3] = [
        ("gone", |s| s.net.unmap(443)),
        ("another target", |s| s.net.put(443, "http://127.0.0.1:9".into(), true)),
        ("no longer public", |s| s.net.put(443, s.ours(), false)),
    ];
    for (what, change) in changes {
        s.net.unmap(443);
        s.a.enable(Reach::Public, Some(443)).unwrap();
        s.a.check();
        assert_eq!(s.saved()["on"], true, "{what}: untouched, it stands");
        change(&s);
        s.a.check();
        assert_eq!((&s.saved()["on"], s.a.status_value()["serving"].as_bool()), (&json!(false), Some(false)), "{what}");
        assert!(s.a.status_value()["error"].as_str().unwrap().contains("turned off"), "{what}");
        assert_eq!(s.net.at(443).map(|m| m.0), (what == "another target").then(|| "http://127.0.0.1:9".into()), "{what}: ours goes, another's stays");
        s.a.check();
        assert_eq!(s.saved()["on"], false, "{what}: and it does not come back by itself");
    }
    // Made public by hand when the owner said the tailnet.
    s.net.unmap(443);
    s.a.enable(Reach::Tailnet, Some(443)).unwrap();
    s.net.put(443, s.ours(), true);
    s.a.check();
    assert_eq!((s.net.at(443), &s.saved()["on"]), (None, &json!(false)), "a door nobody asked for is shut");
}

#[test]
fn a_funnel_the_policy_forbids_is_not_left_half_open() {
    let s = switch("sw-policy", Net { no_funnel: true, ..Default::default() });
    assert!(s.a.enable(Reach::Public, Some(443)).unwrap_err().contains("policy"));
    assert_eq!(s.net.at(443), None);
    assert_eq!(s.a.status_value()["on"], false);
    let s = switch("sw-slow", Net { slow: true, ..Default::default() });
    assert!(s.a.enable(Reach::Public, Some(443)).unwrap_err().contains("timed out"));
    assert_eq!(s.net.at(443), None, "what it mapped before it failed is taken down");
}

#[test]
fn a_restart_serves_again_on_the_same_mapping_and_after_a_crash_too() {
    let s = switch("sw-boot", Net::default());
    s.a.enable(Reach::Public, Some(443)).unwrap();
    let port = s.port();
    s.a.shutdown();
    assert_eq!((s.net.at(443), &s.saved()["on"]), (None, &json!(true)));
    let b = again(&s.g, &s.net);
    b.check();
    assert_eq!((s.net.at(443), s.port()), (Some((s.ours(), true)), port));
    // A crash leaves the mapping, and somebody takes the loopback port.
    b.shutdown();
    let held = std::net::TcpListener::bind(("127.0.0.1", port as u16)).unwrap();
    s.net.put(443, format!("http://127.0.0.1:{port}"), true);
    let c = again(&s.g, &s.net);
    c.check();
    assert_ne!(s.port(), port);
    assert_eq!(s.net.at(443), Some((s.ours(), true)), "the public name no longer leads to whoever holds the old port");
    drop(held);
    c.shutdown();
}

#[test]
fn a_client_is_on_the_bus_while_the_endpoint_is_on() {
    let s = switch("sw-bus", Net::default());
    let id = s.g.saved_client();
    let addr = s.g.host.book.address(&id).unwrap();
    let ws = s.g.dir.join("ws");
    let reaches = || {
        let reg = worktrees_core::registry::read_lenient_at(&s.g.dir.join("projects.json"));
        clientinbox::reach_at(&ws, &reg, &addr, &s.g.alpha).is_ok()
    };
    s.a.enable(Reach::Tailnet, None).unwrap();
    assert!(reaches());
    s.a.disable().unwrap();
    assert!(!reaches(), "its lanes report to (main) now");
    s.a.enable(Reach::Tailnet, None).unwrap();
    assert!(reaches());
    s.a.shutdown();
    assert!(reaches(), "a restart of the app loses it no mail");
    let b = again(&s.g, &s.net);
    b.client_remove(id.as_str().into()).unwrap();
    assert!(!reaches() && b.client_remove(id.as_str().into()).is_err());
}

#[test]
fn the_door_opens_for_what_the_owner_named_and_no_more() {
    let s = switch("sw-door", Net::default());
    let see = || vec![Capability::Read];
    let open = |name: &str, can: Vec<Capability>, projects: Option<Vec<String>>| s.a.connect(Some(name.into()), None, can, projects, false);
    assert!(open("Duet", see(), None).unwrap_err().contains("not on"));
    s.a.enable(Reach::Tailnet, None).unwrap();
    assert!(open("Duet", see(), None).unwrap_err().contains("passkey"));
    s.passkey();
    for (name, can, projects) in [("", see(), None), ("a\u{202e}b", see(), None), ("Duet", vec![Capability::Read, Capability::Admin], None), ("Duet", vec![Capability::Read, Capability::Stream], None), ("Duet", vec![Capability::Write], None), ("Duet", see(), Some(vec![])), ("Duet", see(), Some(vec!["nope".into()]))] {
        assert!(open(name, can.clone(), projects.clone()).is_err(), "{name:?} {can:?} {projects:?}");
        assert!(s.a.status_value()["door"].is_null());
    }
    assert!(s.a.connect(None, Some("mcp-nobody".into()), see(), None, false).is_err());
    let st = open(" Duet ", see(), Some(vec!["alpha".into()])).unwrap();
    assert_eq!(st["door"]["name"], "Duet");
    assert_eq!(st["door"]["words"].as_array().unwrap().last().unwrap(), "In the one project you chose");
    let (offer, _) = s.g.host.desk.door(std::time::Instant::now()).unwrap();
    assert!(offer.grant.projects.covers_root(&s.g.alpha) && !offer.grant.projects.covers_root(&s.g.beta));
    assert!(s.a.connect_cancel()["door"].is_null());
    // Off shuts it as well.
    open("Duet", see(), None).unwrap();
    assert!(s.a.disable().unwrap()["door"].is_null());
}

#[test]
fn a_file_it_cannot_read_keeps_it_off_and_as_it_is() {
    let s = switch("sw-file", Net::default());
    let p = s.g.dir.join("cfg").join(FILE);
    for bad in ["{", r#"{"version":2,"on":true,"reach":"public","port":1,"https_port":443}"#, r#"{"version":1,"on":true,"reach":"public","port":1,"https_port":8471}"#, r#"{"version":1,"on":true,"reach":"public","port":1,"https_port":443,"x":1}"#] {
        std::fs::write(&p, bad).unwrap();
        s.a.check();
        assert!(s.a.status_value()["error"].is_string() && s.a.status_value()["serving"] == false, "{bad}");
        assert!(s.a.enable(Reach::Tailnet, None).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), bad);
    }
    assert!(s.net.maps.lock().unwrap().is_empty());
}
