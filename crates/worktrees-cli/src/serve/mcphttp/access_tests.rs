//! The switch against a scripted tailnet: no real `tailscale` is called.

use std::io::{Read, Write};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::super::web::file::{Passkey, Passkeys};
use super::super::web::tailscale::{self, Mapping, Status, Tailnet, Whois};
use super::access::{McpAccess, Reach, FILE, MAPPING};
use super::tests::{rig, Rig};
use worktrees_core::authz::Capability;
use worktrees_core::clientinbox;

#[derive(Default)]
pub(super) struct Net {
    maps: Mutex<Vec<Mapping>>,
    /// The tailnet's policy does not let this host use Funnel.
    no_funnel: bool,
    /// `funnel` maps, and then runs out of time.
    slow: bool,
    /// It says a mapping was removed and keeps it.
    deaf: std::sync::atomic::AtomicBool,
    /// It does not answer now.
    away: std::sync::atomic::AtomicBool,
    /// It answers this many more times and then not; 0: it always does.
    away_from: std::sync::atomic::AtomicUsize,
    /// The first of the loopback ports of the switch it is for.
    base: std::sync::atomic::AtomicU16,
    /// It has no HTTPS name for this host any more.
    nameless: std::sync::atomic::AtomicBool,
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
        if !self.deaf.load(SeqCst) {
            self.maps.lock().unwrap().retain(|m| m.https_port != port);
        }
    }
}

impl Tailnet for Net {
    fn status(&self) -> Result<Status, String> {
        Ok(Status { backend: "Running".into(), dns_name: Some("host.tail0.ts.net".into()), ips: vec![], tagged: false, cert_domains: if self.nameless.load(SeqCst) { vec![] } else { vec!["host.tail0.ts.net".into()] }, logins: vec![] })
    }
    fn whois(&self, _: std::net::IpAddr) -> Result<Whois, String> {
        Err("not asked".into())
    }
    fn serve_status(&self) -> Result<Vec<Mapping>, String> {
        if self.away_from.load(SeqCst) > 0 && self.away_from.fetch_sub(1, SeqCst) == 1 {
            self.away.store(true, SeqCst);
        }
        if self.away.load(SeqCst) { Err("no answer".into()) } else { Ok(self.maps.lock().unwrap().clone()) }
    }
    fn serve_on(&self, p: u16, t: u16) -> Result<(), String> {
        self.put(p, format!("http://127.0.0.1:{t}"), false);
        Ok(())
    }
    fn serve_off(&self, p: u16) -> Result<(), String> {
        // Its own command takes a public one down.
        if self.maps.lock().unwrap().iter().any(|m| m.https_port == p && m.public) {
            return Err("funnel is on for this port".into());
        }
        self.unmap(p);
        Ok(())
    }
    fn funnel_on(&self, p: u16, t: u16) -> Result<(), String> {
        self.put(p, format!("http://127.0.0.1:{t}"), !self.no_funnel);
        if self.slow { Err("timed out".into()) } else { Ok(()) }
    }
    /// The ports a public address may have are not this machine's to ask.
    fn listening(&self, p: u16) -> bool {
        ![443, 8443, 10000].contains(&p) && tailscale::listening(p)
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
    // Eight ports of its own, none the OS hands out, and another run's apart.
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let base = 20000 + (std::process::id() % 25) as u16 * 400 + (NEXT.fetch_add(1, SeqCst) % 50) * 8;
    let g = rig(tag);
    net.base.store(base, SeqCst);
    let net = Arc::new(net);
    let a = again(&g, &net);
    Sw { g, net, a }
}

/// Another serve over the same files.
fn again(g: &Rig, net: &Arc<Net>) -> Arc<McpAccess> {
    let base = net.base.load(SeqCst);
    McpAccess::on_ports(g.dir.join("cfg"), g.host.clone(), net.clone(), g.rt(), base..=base + 7)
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
        self.passkey_as("pk1");
    }
    fn passkey_as(&self, id: &str) {
        let pk = Passkey { id: id.into(), credential: id.into(), public_key: "AQ".into(), alg: -7, sign_count: 0, rp_id: "host.tail0.ts.net".into(), name: "Phone".into(), created_at: 1, last_used: None };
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
    // A port that is the OS's to give to anybody is not kept.
    std::fs::write(s.g.dir.join("cfg").join(FILE), json!({ "version": 1, "on": false, "reach": "tailnet", "port": 60123, "https_port": 443 }).to_string()).unwrap();
    s.a.enable(Reach::Public, Some(443)).unwrap();
    let port = s.port();
    let base = s.net.base.load(SeqCst) as u64;
    assert!((base..base + 8).contains(&port), "{port}");
    s.a.shutdown();
    assert_eq!((s.net.at(443), &s.saved()["on"]), (None, &json!(true)));
    let b = again(&s.g, &s.net);
    b.check();
    assert_eq!((s.net.at(443), s.port()), (Some((s.ours(), true)), port));
    // A crash leaves the mapping, and somebody takes the loopback port.
    let record = s.g.dir.join("cfg").join(MAPPING);
    let said = std::fs::read(&record).unwrap();
    b.shutdown();
    std::fs::write(&record, said).unwrap();
    // (Another test's child may hold it until its exec, as in `http::bind`.)
    let held = (0..200)
        .find_map(|_| std::net::TcpListener::bind(("127.0.0.1", port as u16)).map_err(|_| std::thread::sleep(std::time::Duration::from_millis(10))).ok())
        .unwrap();
    s.net.put(443, format!("http://127.0.0.1:{port}"), true);
    let c = again(&s.g, &s.net);
    c.check();
    assert_ne!(s.port(), port);
    assert_eq!(s.net.at(443), Some((s.ours(), true)), "the public name no longer leads to whoever holds the old port");
    drop(held);
    c.shutdown();
}

/// One whose passkey went while a write failed is out at the
/// next start.
#[test]
fn a_client_whose_passkey_is_gone_is_signed_out_at_the_start() {
    let s = switch("sw-orphan", Net::default());
    let id = s.g.saved_client();
    assert!(s.g.host.book.live(&id));
    s.a.enable(Reach::Tailnet, None).unwrap();
    assert!(!s.g.host.book.live(&id));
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
    let (offer, _) = s.g.host.desk.door(super::clock::Moment::now()).unwrap();
    assert!(offer.grant.projects.covers_root(&s.g.alpha) && !offer.grant.projects.covers_root(&s.g.beta));
    assert!(s.a.connect_cancel()["door"].is_null());
    // Off shuts it as well.
    open("Duet", see(), None).unwrap();
    assert!(s.a.disable().unwrap()["door"].is_null());
}

/// What the owner takes away is gone at the next call of the same token; what
/// is given waits for the passkey.
#[test]
fn what_is_taken_from_a_client_goes_at_its_next_call() {
    use worktrees_core::authz::Projects;
    let s = switch("sw-narrow", Net::default());
    s.passkey_as("test");
    s.a.enable(Reach::Tailnet, None).unwrap();
    let all = vec![Capability::Read, Capability::Write, Capability::Instruct, Capability::Answer];
    let (id, t) = s.g.host.connect("Duet", super::tests::grant(&all, Projects::All), super::book::Approval::Passkey { removes: true }).unwrap();
    let change = |a: &McpAccess, can: &[Capability], projects: Option<Vec<&str>>, removes| a.connect(None, Some(id.as_str().into()), can.to_vec(), projects.map(|p| p.into_iter().map(String::from).collect()), removes);
    let tools = || s.g.rpc(&t, "tools/list", json!({})).to_string();
    let note = |p: &str| s.g.tool(&t, "set_note", json!({ "place": p, "note": "x" }));
    assert!(tools().contains("message_agent") && tools().contains("remove_worktree") && note("beta:lane").is_ok());

    // Less, with nothing more: no door, no passkey, the same token.
    let st = change(&s.a, &all[..2], Some(vec!["alpha"]), false).unwrap();
    assert!(st["door"].is_null(), "{st}");
    assert_eq!((&st["clients"][0]["can"], &st["clients"][0]["removes"], &st["clients"][0]["signed_in"]), (&json!(["read", "write"]), &json!(false), &json!(true)));
    assert!(!tools().contains("message_agent") && !tools().contains("remove_worktree") && note("beta:lane").is_err() && note("alpha:lane").is_ok());
    let kept = super::book::Book::open(&s.g.dir.join("cfg")).list().remove(0);
    assert!(!kept.removes && !kept.grant.projects.covers_root(&s.g.beta), "and after a restart");

    // Some less and some more: the less now, the more at the door.
    let st = change(&s.a, &[Capability::Read, Capability::Instruct], Some(vec!["alpha", "beta"]), false).unwrap();
    assert_eq!(st["door"]["client"], id.as_str());
    assert!(note("alpha:lane").is_err() && !tools().contains("message_agent") && s.g.tool(&t, "overview", json!({ "project": "beta" })).is_err());
    // The same again takes nothing: it is for signing in anew.
    s.a.connect_cancel();
    assert_eq!(change(&s.a, &[Capability::Read], Some(vec!["alpha"]), false).unwrap()["door"]["client"], id.as_str());
    // Off, and with a project that is gone, taking away still works.
    s.a.disable().unwrap();
    let (id2, _) = s.g.approve(&[Capability::Read, Capability::Write], Projects::only([s.g.alpha.clone(), "/gone".to_string()]));
    s.a.connect(None, Some(id2.as_str().into()), vec![Capability::Read], Some(vec!["/gone".into()]), false).unwrap();
    assert!(!s.g.host.book.grant(&id2).projects.covers_root(&s.g.alpha));
}

#[test]
fn every_client_goes_at_once_and_so_does_one_on_the_way_in() {
    let s = switch("sw-all", Net::default());
    s.passkey_as("test");
    s.a.enable(Reach::Tailnet, None).unwrap();
    let (one, t) = s.g.approve(&[Capability::Read], worktrees_core::authz::Projects::All);
    let two = s.g.saved_client();
    let at = s.g.host.book.address(&two).unwrap();
    s.a.connect(Some("Three".into()), None, vec![Capability::Read], None, false).unwrap();
    let st = s.a.clients_remove_all().unwrap();
    assert_eq!((&st["clients"], &st["door"], &st["serving"]), (&json!([]), &Value::Null, &json!(true)));
    assert!(s.g.host.book.who(&t).is_none() && !s.g.host.book.live(&one));
    assert!(super::book::Book::open(&s.g.dir.join("cfg")).list().is_empty(), "and after a restart");
    let reg = worktrees_core::registry::read_lenient_at(&s.g.dir.join("projects.json"));
    assert!(clientinbox::reach_at(&s.g.dir.join("ws"), &reg, &at, &s.g.alpha).is_err(), "its address is closed");
    assert_eq!(s.a.clients_remove_all().unwrap()["clients"], json!([]), "none is no error");
}

impl Sw {
    /// As a killed serve leaves it: the files and the mapping, and nobody
    /// listening. The next serve.
    fn crash(&self) -> Arc<McpAccess> {
        let (maps, dir) = (self.net.maps.lock().unwrap().clone(), self.g.dir.join("cfg"));
        let files = [FILE, MAPPING].map(|f| (dir.join(f), std::fs::read(dir.join(f)).ok()));
        self.a.shutdown();
        *self.net.maps.lock().unwrap() = maps;
        for (p, b) in files {
            match b {
                Some(b) => std::fs::write(p, b).unwrap(),
                None => drop(std::fs::remove_file(p)),
            }
        }
        again(&self.g, &self.net)
    }
}

/// Whatever the next serve is told, nothing of ours stays on the internet
/// with nobody of ours behind it.
#[test]
fn a_mapping_a_crash_left_is_taken_down() {
    let on = |tag: &str| {
        let s = switch(tag, Net::default());
        s.a.enable(Reach::Public, Some(443)).unwrap();
        s
    };
    // Turned off before it serves again.
    let s = on("sw-crash-off");
    let b = s.crash();
    assert!(s.net.at(443).is_some_and(|m| m.1), "what a crash leaves");
    b.disable().unwrap();
    assert_eq!(s.net.at(443), None);
    // Off in the file already, as when off was said and the unmapping failed.
    let s = on("sw-crash-away");
    s.net.away.store(true, SeqCst);
    let st = s.a.disable().unwrap();
    assert!(st["on"] == false && st["error"].as_str().unwrap().contains("could not check whether"), "the owner is told: {st}");
    let b = again(&s.g, &s.net);
    b.check();
    s.net.away.store(false, SeqCst);
    assert!(s.net.at(443).is_some());
    b.check();
    assert_eq!((s.net.at(443), &b.status_value()["error"]), (None, &Value::Null));
    // On, and it cannot serve now.
    let s = on("sw-crash-name");
    let b = s.crash();
    s.net.nameless.store(true, SeqCst);
    b.check();
    assert_eq!((s.net.at(443), &b.status_value()["serving"]), (None, &json!(false)));
    // On again, on another port.
    let s = on("sw-crash-port");
    let b = s.crash();
    b.enable(Reach::Public, Some(8443)).unwrap();
    assert_eq!((s.net.at(443), s.net.at(8443)), (None, Some((s.ours(), true))));
    // With no record, the switch is one while it is on.
    let s = on("sw-crash-old");
    let b = s.crash();
    std::fs::remove_file(s.g.dir.join("cfg").join(MAPPING)).unwrap();
    b.disable().unwrap();
    assert_eq!(s.net.at(443), None);
    // So it is where a build that keeps no record served after this one.
    let s = on("sw-crash-back");
    s.a.shutdown();
    let old = "http://127.0.0.1:60123";
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(s.g.dir.join("cfg").join(FILE), json!({ "version": 1, "on": true, "reach": "public", "port": 60123, "https_port": 443 }).to_string()).unwrap();
    s.net.put(443, old.into(), true);
    let b = again(&s.g, &s.net);
    b.check();
    assert_eq!((s.net.at(443), &b.status_value()["serving"]), (Some((s.ours(), true)), &json!(true)));
    assert_ne!(s.ours(), old);
    // A switch from before the record was cleared says nothing of what is
    // there now.
    let s = on("sw-crash-older");
    s.a.shutdown();
    std::fs::write(s.g.dir.join("cfg").join(FILE), json!({ "version": 1, "on": true, "reach": "public", "port": 60123, "https_port": 443 }).to_string()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(s.g.dir.join("cfg").join(MAPPING), json!({ "version": 1, "mapped": null }).to_string()).unwrap();
    s.net.put(443, old.into(), true);
    let b = again(&s.g, &s.net);
    b.check();
    assert_eq!((s.net.at(443), &b.status_value()["serving"]), (Some((old.into(), true)), &json!(false)));
}

/// A serve that starts after a crash knows its mapping by the switch when the
/// record says nothing it can read, and still only that very one.
#[test]
fn a_serve_that_starts_with_a_damaged_record_takes_its_address_back() {
    for (n, bad) in ["{", r#"{"version":2,"mapped":null}"#].into_iter().enumerate() {
        let s = switch(&format!("sw-boot-damaged-{n}"), Net::default());
        s.a.enable(Reach::Public, Some(443)).unwrap();
        let b = s.crash();
        std::fs::write(s.g.dir.join("cfg").join(MAPPING), bad).unwrap();
        b.check();
        let st = b.status_value();
        assert_eq!((&st["serving"], &st["error"]), (&json!(true), &Value::Null), "{bad}: {st}");
        assert_eq!(s.net.at(443), Some((s.ours(), true)));
        assert!(s.answers(s.port()));

        // One that cannot start again takes the address down all the same.
        let b = {
            b.shutdown();
            s.net.put(443, s.ours(), true);
            std::fs::write(s.g.dir.join("cfg").join(MAPPING), bad).unwrap();
            again(&s.g, &s.net)
        };
        s.net.nameless.store(true, SeqCst);
        b.check();
        assert_eq!((s.net.at(443), &b.status_value()["serving"]), (None, &json!(false)), "{bad}");
        s.net.nameless.store(false, SeqCst);

        // Somebody else's stays.
        std::fs::write(s.g.dir.join("cfg").join(MAPPING), bad).unwrap();
        s.net.put(443, "http://127.0.0.1:18791".into(), true);
        let b = again(&s.g, &s.net);
        b.check();
        assert_eq!((s.net.at(443), &b.status_value()["serving"]), (Some(("http://127.0.0.1:18791".into(), true)), &json!(false)));
    }
}

/// The owner is not told of a mapping that nobody asked for.
#[test]
fn what_could_not_be_checked_is_said_to_be_unknown() {
    let s = switch("sw-unknown", Net::default());
    s.net.away_from.store(2, SeqCst);
    let e = s.a.enable(Reach::Public, Some(443)).unwrap_err();
    assert!(e.contains("no answer"), "{e}");
    assert_eq!(s.net.at(443), None);
    s.a.check();
    let st = s.a.status_value();
    let said = st["error"].as_str().unwrap();
    assert!(said.contains("could not check whether") && !said.contains("made earlier"), "{said}");
}

/// The live listener knows its own mapping, whatever became of the record.
#[test]
fn a_damaged_record_does_not_leave_what_serves_mapped() {
    let s = switch("sw-damaged", Net::default());
    s.a.enable(Reach::Public, Some(443)).unwrap();
    std::fs::write(s.g.dir.join("cfg").join(MAPPING), "{").unwrap();
    // Not at once either, and the next check still knows.
    s.net.away.store(true, SeqCst);
    s.a.disable().unwrap();
    s.net.away.store(false, SeqCst);
    assert!(s.net.at(443).is_some());
    s.a.check();
    assert_eq!(s.net.at(443), None);
}

/// "Removed" is believed once the mapping is seen gone.
#[test]
fn the_port_is_kept_while_tailscale_still_lists_the_mapping() {
    let s = switch("sw-deaf", Net::default());
    s.a.enable(Reach::Public, Some(443)).unwrap();
    let port = s.port() as u16;
    s.net.deaf.store(true, SeqCst);
    let st = s.a.disable().unwrap();
    assert!(st["error"].as_str().unwrap().contains("still lists it"), "{st}");
    let record = || std::fs::read_to_string(s.g.dir.join("cfg").join(MAPPING)).unwrap();
    assert!(record().contains(&port.to_string()) && std::net::TcpListener::bind(("127.0.0.1", port)).is_err());
    s.net.deaf.store(false, SeqCst);
    s.a.check();
    assert_eq!((s.net.at(443), &s.a.status_value()["error"]), (None, &Value::Null));
    assert!(!record().contains(&port.to_string()));
}

/// Who is connected does not notice a change that was refused.
#[test]
fn a_port_that_is_refused_stops_nothing() {
    let s = switch("sw-undisturbed", Net::default());
    s.net.put(443, "http://127.0.0.1:18791".into(), true);
    let stranger = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    s.a.enable(Reach::Public, Some(8443)).unwrap();
    let mut c = std::net::TcpStream::connect(("127.0.0.1", s.port() as u16)).unwrap();
    c.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    assert!(s.a.enable(Reach::Public, Some(443)).is_err());
    assert!(s.a.enable(Reach::Tailnet, Some(stranger.local_addr().unwrap().port())).is_err());
    c.write_all(b"GET /none HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert!(c.read(&mut [0; 64]).unwrap() > 0, "it was cut off");
    let st = s.a.status_value();
    assert_eq!((&st["serving"], &st["error"], &st["https_port"]), (&json!(true), &Value::Null, &json!(8443)));
}

/// Until the mapping is gone its loopback port is nobody else's, and says
/// nothing to who comes.
#[test]
fn the_port_is_held_and_silent_until_the_mapping_is_gone() {
    let free = |p: u64| (0..100).any(|_| std::net::TcpListener::bind(("127.0.0.1", p as u16)).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(5)); false });
    let silent = |p: u64| {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", p as u16)).unwrap();
        c.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let _ = c.write_all(b"GET /mcp HTTP/1.1\r\nHost: x\r\n\r\n");
        let mut b = Vec::new();
        assert!(!c.read_to_end(&mut b).is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock));
        b.is_empty()
    };
    let s = switch("sw-held", Net::default());
    s.a.enable(Reach::Public, Some(443)).unwrap();
    let port = s.port();
    s.net.away.store(true, SeqCst);
    s.a.disable().unwrap();
    assert!(s.net.at(443).is_some() && !free(port) && silent(port));
    s.net.away.store(false, SeqCst);
    s.a.check();
    assert!(s.net.at(443).is_none() && free(port));

    // A serve that starts after a crash holds it as well.
    s.a.enable(Reach::Public, Some(443)).unwrap();
    let port = s.port();
    let b = s.crash();
    s.net.away.store(true, SeqCst);
    b.check();
    assert!(s.net.at(443).is_some() && !free(port) && silent(port));

    // One that exits asks again for a moment.
    let net = s.net.clone();
    let back = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        net.away.store(false, SeqCst);
    });
    b.shutdown();
    back.join().unwrap();
    assert!(s.net.at(443).is_none() && free(port));
}

/// Who approved a client that cannot be told is no reason to serve it.
#[test]
fn it_does_not_serve_while_the_passkeys_cannot_be_read() {
    let s = switch("sw-keys", Net::default());
    let id = s.g.saved_client();
    let p = s.g.dir.join("cfg").join(super::super::web::file::PASSKEYS);
    std::fs::write(&p, "{").unwrap();
    let e = s.a.enable(Reach::Tailnet, None).unwrap_err();
    assert!(e.contains("could not be checked"), "{e}");
    assert!(s.net.at(443).is_none() && s.a.status_value()["serving"] == false);
    std::fs::remove_file(&p).unwrap();
    s.a.enable(Reach::Tailnet, None).unwrap();
    assert!(!s.g.host.book.live(&id));
}

/// An error is no change: what was asked happened whole, or not at all.
#[test]
fn a_change_that_is_refused_took_nothing() {
    use worktrees_core::authz::Projects;
    let s = switch("sw-whole", Net::default());
    let (id, _) = s.g.approve(&[Capability::Read, Capability::Write], Projects::All);
    let change = |name: Option<&str>, can: &[Capability]| s.a.connect(name.map(String::from), Some(id.as_str().into()), can.to_vec(), None, false);
    let can = || s.g.host.book.grant(&id).capabilities;
    let had = can();
    // Off, so no door can open for the more, or for the new name.
    assert!(change(None, &[Capability::Read, Capability::Instruct]).unwrap_err().contains("not on"));
    assert!(change(Some("Other"), &[Capability::Read]).is_err());
    assert_eq!(can(), had);
    // Only less needs none, also of one that is signed out.
    s.g.host.book.sign_out(&id).unwrap();
    change(None, &[Capability::Read]).unwrap();
    assert_ne!(can(), had);
}

/// A port Tailscale does not map may still be another program's.
#[test]
fn a_port_another_program_listens_on_is_refused_and_what_serves_stays() {
    let s = switch("sw-listening", Net::default());
    let stranger = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let taken = stranger.local_addr().unwrap().port();
    let e = s.a.enable(Reach::Tailnet, Some(taken)).unwrap_err();
    assert_eq!(e, tailscale::in_use(taken));
    assert!(s.net.at(taken).is_none() && s.a.status_value()["on"] == false);
    // A move there puts back what served.
    s.a.enable(Reach::Tailnet, Some(8443)).unwrap();
    assert!(s.a.enable(Reach::Tailnet, Some(taken)).is_err());
    assert_eq!((s.net.at(8443), s.net.at(taken)), (Some((s.ours(), false)), None));
    // Our own listener's port is no stranger's.
    let own = s.port() as u16;
    s.a.enable(Reach::Tailnet, Some(own)).unwrap();
    assert_eq!(s.net.at(own), Some((s.ours(), false)));
}

/// Only what is proved ours: the same HTTPS port, to the loopback port this
/// serve's record names, and nothing once it was seen gone.
#[test]
fn another_programs_mapping_is_never_taken_down() {
    let theirs = || Some(("http://127.0.0.1:18791".to_string(), true));
    let s = switch("sw-theirs", Net::default());
    s.a.enable(Reach::Public, Some(443)).unwrap();
    let old = s.ours();
    let b = s.crash();
    // Another program took the port over after the crash.
    s.net.put(443, theirs().unwrap().0, true);
    b.check();
    assert_eq!((s.net.at(443), &b.status_value()["serving"]), (theirs(), &json!(false)));
    b.disable().unwrap();
    b.check();
    assert_eq!(s.net.at(443), theirs());
    // Its record is cleared by that: the old port may be anybody's by now.
    s.net.put(443, old.clone(), true);
    b.check();
    assert_eq!(s.net.at(443), Some((old, true)));
    // Never on, there is no record and nothing to clean.
    let s = switch("sw-never", Net::default());
    s.net.put(443, theirs().unwrap().0, true);
    s.a.check();
    s.a.disable().unwrap();
    assert_eq!(s.net.at(443), theirs());
    // A damaged record proves nothing.
    std::fs::write(s.g.dir.join("cfg").join(MAPPING), "{").unwrap();
    s.a.check();
    assert_eq!(s.net.at(443), theirs());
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

/// Off, nothing waits for the owner, and it does not come back with on.
#[test]
fn turning_it_off_drops_what_waited_for_the_owner() {
    use worktrees_core::authz::Projects;
    let s = switch("sw-off-removals", Net::default());
    s.a.enable(Reach::Tailnet, None).unwrap();
    let grant = super::tests::grant(&[Capability::Read, Capability::Write], Projects::All);
    let (_, t) = s.g.host.connect("Duet", grant, super::book::Approval::Passkey { removes: true }).unwrap();
    s.g.tool(&t, "remove_worktree", json!({ "place": "alpha:lane" })).unwrap();
    assert_eq!(s.a.status_value()["removals"].as_array().unwrap().len(), 1);
    s.a.disable().unwrap();
    assert_eq!(s.a.status_value()["removals"], json!([]));
    // Nor when it goes off in the last moment before it is filed.
    s.g.host.shut_removals(false);
    *s.g.host.removals.meanwhile.lock().unwrap() = Some(Box::new(|h| h.drop_removals("Remote MCP was turned off")));
    assert!(s.g.tool(&t, "remove_worktree", json!({ "place": "alpha:lane" })).unwrap_err().contains("turned off"));
    // A call that was on its way when it went off files nothing.
    assert!(s.g.tool(&t, "remove_worktree", json!({ "place": "alpha:lane" })).is_err());
    assert_eq!(s.a.status_value()["removals"], json!([]));
    s.a.enable(Reach::Tailnet, None).unwrap();
    assert_eq!(s.a.status_value()["removals"], json!([]));
    // Its passkey was never enrolled here, so that start signed the app out.
    let grant = super::tests::grant(&[Capability::Read, Capability::Write], Projects::All);
    let (_, t) = s.g.host.connect("Phone", grant, super::book::Approval::Passkey { removes: true }).unwrap();
    s.g.tool(&t, "remove_worktree", json!({ "place": "alpha:lane" })).unwrap();
    assert_eq!(s.a.status_value()["removals"].as_array().unwrap().len(), 1);
}

/// A browser is told that an app waits, and its code only once its passkey was
/// used just now. This computer's own window is told both.
#[test]
fn a_browser_reads_a_code_only_after_its_passkey() {
    use super::super::{dispatch, resolve};
    struct Browser(bool);
    impl super::super::conn::WebConn for Browser {
        fn admit(&self, _: &str) -> Result<(), Value> {
            Ok(())
        }
        fn gone(&self) -> Option<&'static str> {
            None
        }
        fn fresh(&self) -> bool {
            self.0
        }
    }
    let s = switch("sw-web-code", Net::default());
    let offer = super::oauth::Offer { name: "Phone".into(), id: None, grant: super::tests::grant(&[Capability::Read], worktrees_core::authz::Projects::All), removes: false };
    let yes = super::oauth::Yes { offer, passkey: "pk1".into(), client_id: "test".into(), local: false };
    s.g.host.room.hold(worktrees_core::authz::DeviceId::new("mcp-t"), yes, super::book::fresh(1).1, super::clock::Moment::now());
    let code = s.g.host.waiting().remove(0).code;
    let ask = |gate: Option<bool>, cmd: &str| {
        let mut c = resolve::fixture::call_as(worktrees_core::authz::Caller::console(), Arc::new(worktrees_core::authz::NoDevices));
        c.mcp = Some(s.a.clone());
        c.gate = gate.map(|f| Arc::new(Browser(f)) as Arc<dyn super::super::conn::WebConn>);
        dispatch::call(&c, cmd, &dispatch::Args(Default::default())).unwrap()["waiting"][0].clone()
    };
    let locked = ask(Some(false), "remote_mcp_status");
    assert_eq!((&locked["code"], &locked["name"]), (&Value::Null, &json!("Phone")), "{locked}");
    assert!(!locked.to_string().contains(&code));
    for (gate, cmd) in [(None, "remote_mcp_status"), (Some(true), "remote_mcp_status"), (Some(false), "remote_mcp_codes")] {
        assert_eq!(ask(gate, cmd)["code"], json!(code), "{cmd}");
    }
    // The row that shows it is one a browser needs its passkey for.
    assert!(super::super::web::needs_stepup("remote_mcp_codes") && !super::super::web::needs_stepup("remote_mcp_status"));
}
