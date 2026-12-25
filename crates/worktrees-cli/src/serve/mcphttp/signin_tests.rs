//! Signing in over real HTTP on 127.0.0.1, as the public name, with a
//! software passkey.

use serde_json::{json, Value};
use worktrees_core::authz::{Capability, Caps, DeviceId, Grant, Projects};

use super::super::web::file::{Passkey, Passkeys};
use super::super::web::webauthn::tests::Authenticator;
use super::super::web::webauthn::{b64url, sha256, unb64url, ES256};
use super::door::Front;
use super::oauth::{form, Offer, CLAUDE_CALLBACK};
use super::tests::{rig, Rig};

const NAME: &str = "host.tail0.ts.net";
const BASE: &str = "https://host.tail0.ts.net";
const CLIENT: &str = "https://claude.ai/oauth/client";
const VERIFIER: &str = "0123456789012345678901234567890123456789abc";
/// User present and verified.
const HERE: u8 = 0x05;

struct Door {
    g: Rig,
    key: std::cell::RefCell<Authenticator>,
}

fn door(tag: &str) -> Door {
    let g = rig(tag);
    let key = Authenticator::p256();
    let pk = Passkey {
        id: "pk1".into(),
        credential: b64url(&key.credential),
        public_key: b64url(&key.cose()),
        alg: ES256,
        sign_count: 0,
        rp_id: NAME.into(),
        name: "Phone".into(),
        created_at: 1,
        last_used: None,
    };
    Passkeys::new(g.dir.join("cfg")).update(|f| {
        f.passkeys.push(pk);
        Ok(())
    })
    .unwrap();
    g.host.set_front(Some(Front { name: NAME.into(), port: 443 }));
    Door { g, key: key.into() }
}

fn offer(id: Option<DeviceId>) -> Offer {
    Offer { name: "Claude Duet".into(), id, grant: Grant { capabilities: Caps::of(&[Capability::Read, Capability::Write]), projects: Projects::All }, removes: false }
}

impl Door {
    fn get(&self, path: &str) -> (u16, String, String) {
        self.g.raw(&format!("GET {path} HTTP/1.1\r\nHost: {NAME}\r\nConnection: close\r\n\r\n"))
    }
    fn post(&self, path: &str, ctype: &str, extra: &str, body: &str) -> (u16, String, String) {
        self.g.raw(&format!("POST {path} HTTP/1.1\r\nHost: {NAME}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}", body.len()))
    }
    fn page(&self, op: &str, body: Value) -> (u16, Value) {
        let (code, _, b) = self.post(&format!("/oauth/approve/{op}"), "application/json", &format!("Origin: {BASE}\r\n"), &body.to_string());
        (code, serde_json::from_str(&b).unwrap())
    }
    fn token(&self, f: &[(&str, &str)]) -> (u16, Value) {
        let body: Vec<String> = f.iter().map(|(k, v)| format!("{k}={}", v.replace(':', "%3A").replace('/', "%2F"))).collect();
        let (code, _, b) = self.post("/oauth/token", "application/x-www-form-urlencoded", "", &body.join("&"));
        (code, serde_json::from_str(&b).unwrap())
    }
    /// Open the door, ask, and give the ask's id out of the page.
    fn ask(&self, o: Offer) -> String {
        self.g.host.desk.open(o, super::clock::Moment::now());
        let (code, _, html) = self.get(&authorize());
        assert_eq!(code, 200, "{html}");
        html.split_once("data-ask=\"").unwrap().1.split_once('"').unwrap().0.to_string()
    }
    /// The whole way in, the six digits too: the access and refresh tokens.
    fn sign_in(&self, o: Offer) -> (String, String, String) {
        let t = self.sign_in_waiting(o);
        let code = self.g.host.waiting().pop().unwrap().code;
        self.say(&t.0, &code).unwrap();
        t
    }
    fn say(&self, token: &str, code: &str) -> Result<Value, String> {
        self.g.tool(token, "confirm_connection", json!({ "code": code }))
    }
    /// Approved by the passkey and holding tokens, the code not said yet.
    fn sign_in_waiting(&self, o: Offer) -> (String, String, String) {
        let ask = self.ask(o);
        let (code, b) = self.page("begin", json!({ "ask": ask }));
        assert_eq!(code, 200, "{b}");
        assert_eq!((&b["rp_id"], &b["allow"]), (&json!(NAME), &json!([])));
        let ch = unb64url(b["challenge"].as_str().unwrap()).unwrap();
        let (code, b) = self.page("finish", self.signed(&ask, &ch, BASE));
        assert_eq!(code, 200, "{b}");
        let to = b["to"].as_str().unwrap();
        assert!(to.starts_with(CLAUDE_CALLBACK));
        let q = form(to.split_once('?').unwrap().1).unwrap();
        assert_eq!((q["state"].as_str(), q["iss"].as_str()), ("s1", BASE));
        let (code, t) = self.token(&trade(&q["code"]));
        assert_eq!((code, &t["token_type"], &t["expires_in"]), (200, &json!("Bearer"), &json!(3600)), "{t}");
        (t["access_token"].as_str().unwrap().into(), t["refresh_token"].as_str().unwrap().into(), q["code"].clone())
    }
    fn signed(&self, ask: &str, challenge: &[u8], origin: &str) -> Value {
        // A counter that never moves, as a synced passkey's.
        let mut k = self.key.borrow_mut();
        let (cd, ad, sig) = k.get(challenge, origin, NAME, HERE, false);
        json!({ "ask": ask, "credential": b64url(&k.credential), "client_data_json": b64url(&cd), "authenticator_data": b64url(&ad), "signature": b64url(&sig) })
    }
    /// Web access over the same files, whose row removes a passkey.
    fn web(&self) -> std::sync::Arc<super::super::web::WebAccess> {
        let h = &self.g.host;
        let w = super::super::web::WebAccess::new(self.g.dir.join("cfg"), h.ctx.clone(), h.clients.clone(), h.audit.clone(), std::sync::Arc::new(super::access_tests::Net::default()), self.g.rt());
        w.set_approvals(h.clone());
        w
    }
    fn events(&self) -> Vec<Value> {
        let log = std::fs::read_to_string(self.g.dir.join("cfg/audit.jsonl")).unwrap();
        log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["kind"] == "mcp").map(|v| v["detail"].clone()).collect()
    }
}

fn authorize() -> String {
    format!(
        "/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state=s1&resource={}",
        CLIENT.replace(':', "%3A"),
        CLAUDE_CALLBACK.replace(':', "%3A"),
        b64url(&sha256(VERIFIER.as_bytes())),
        format!("{BASE}/mcp").replace(':', "%3A"),
    )
}

fn trade(code: &str) -> Vec<(&str, &str)> {
    vec![("grant_type", "authorization_code"), ("code", code), ("client_id", CLIENT), ("redirect_uri", CLAUDE_CALLBACK), ("code_verifier", VERIFIER), ("resource", "https://host.tail0.ts.net/mcp")]
}

#[test]
fn a_client_finds_its_way_in_and_keeps_its_address_when_it_comes_back() {
    let d = door("signin");
    // What a client is told with no token leads it to the documents.
    let (code, head, _) = d.g.raw(&format!("POST /mcp HTTP/1.1\r\nHost: {NAME}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"));
    assert_eq!(code, 401);
    assert!(head.contains(&format!("www-authenticate: bearer resource_metadata=\"{BASE}/.well-known/oauth-protected-resource/mcp\"")), "{head}");
    let doc = |p: &str| -> Value { serde_json::from_str(&d.get(p).2).unwrap() };
    let r = doc("/.well-known/oauth-protected-resource/mcp");
    assert_eq!((&r["resource"], &r["authorization_servers"]), (&json!(format!("{BASE}/mcp")), &json!([BASE])));
    let s = doc("/.well-known/oauth-authorization-server");
    assert_eq!((&s["issuer"], &s["code_challenge_methods_supported"], &s["token_endpoint_auth_methods_supported"], &s["client_id_metadata_document_supported"]), (&json!(BASE), &json!(["S256"]), &json!(["none"]), &json!(true)));

    let (access, refresh, _) = d.sign_in(offer(None));
    assert!(d.g.tool(&access, "overview", json!({ "project": "alpha" })).is_ok());
    let row = d.g.host.book.list().remove(0);
    assert_eq!(row.address.text(), "client:mcp/claude-duet");
    let (code, t) = d.token(&[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", CLIENT)]);
    assert_eq!(code, 200, "{t}");
    assert!(d.g.tool(t["access_token"].as_str().unwrap(), "overview", json!({ "project": "alpha" })).is_ok());

    // For another endpoint, a refresh is nothing.
    let next = t["refresh_token"].as_str().unwrap();
    assert_eq!(d.token(&[("grant_type", "refresh_token"), ("refresh_token", next), ("client_id", CLIENT), ("resource", "https://other.example/mcp")]).1, json!({ "error": "invalid_target" }));

    // Again, as itself: one client, the same address, and the old pair ends,
    // under a new name.
    let (again, _, _) = d.sign_in(Offer { name: "Phone".into(), ..offer(Some(row.id.clone())) });
    let rows = d.g.host.book.list();
    assert_eq!((rows.len(), &rows[0].id, rows[0].address.text()), (1, &row.id, row.address.text()));
    assert!(d.g.host.book.who(&access).is_none() && d.g.host.book.who(&again).is_some());
    // Another client of the same name is another address.
    d.sign_in(offer(None));
    assert!(d.g.host.book.list().iter().any(|r| r.address.text() == "client:mcp/claude-duet-2"));

    let ev = d.events();
    let signed: Vec<&Value> = ev.iter().filter(|e| e["event"] == "signed_in").collect();
    assert_eq!(signed.iter().map(|e| e["again"].as_bool().unwrap()).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!((&signed[0]["passkey"], &signed[0]["client"]), (&json!("pk1"), &json!(row.id.as_str())));
    let log = std::fs::read_to_string(d.g.dir.join("cfg/audit.jsonl")).unwrap();
    assert!(![&access, &refresh, &again].iter().any(|t| log.contains(t.as_str())), "a token in the audit log");
}

#[test]
fn only_a_passkey_enrolled_here_that_signed_this_ask_on_this_page_lets_in() {
    let d = door("passkey");
    let ask = d.ask(offer(None));
    let begin = |ask: &str| unb64url(d.page("begin", json!({ "ask": ask })).1["challenge"].as_str().unwrap()).unwrap();
    let ch = begin(&ask);
    // Another key under the same credential, another page, another challenge.
    let mut thief = d.signed(&ask, &ch, BASE);
    let (cd, ad, sig) = Authenticator::p256().get(&ch, BASE, NAME, HERE, false);
    for (k, v) in [("client_data_json", cd), ("authenticator_data", ad), ("signature", sig)] {
        thief[k] = json!(b64url(&v));
    }
    assert_eq!(d.page("finish", thief).0, 401);
    let ch = begin(&ask);
    assert_eq!(d.page("finish", d.signed(&ask, &ch, "https://host.tail0.ts.net:8443")).0, 401);
    // A challenge that was never given out is not even looked at.
    assert_eq!(d.page("finish", d.signed(&ask, &[7; 32], BASE)).0, 410);
    assert!(d.g.host.book.list().is_empty());
    assert_eq!(d.events().iter().filter(|e| e["event"] == "approve_refused").count(), 2);
    // One enrolled for another name of this computer's is unknown here.
    let keys = &d.g.host.keys;
    let on = |name: &str| keys.update(|f| { f.passkeys[0].rp_id = name.into(); Ok(()) }).unwrap();
    let ch = begin(&ask);
    on("other.tail0.ts.net");
    assert_eq!(d.page("finish", d.signed(&ask, &ch, BASE)).0, 401);
    on(NAME);
    // A counter that does not move on is a copy of the key.
    d.key.borrow_mut().get(&ch, BASE, NAME, HERE, true);
    let ch = begin(&ask);
    assert_eq!(d.page("finish", d.signed(&ask, &ch, BASE)).0, 200);
    let ask = d.ask(offer(None));
    let ch = begin(&ask);
    assert_eq!(d.page("finish", d.signed(&ask, &ch, BASE)).0, 401);
}

#[test]
fn a_stranger_finds_a_shut_door() {
    let d = door("stranger");
    let (code, _, html) = d.get(&authorize());
    assert!(code == 403 && html.contains("Settings → Remote MCP") && !html.contains("alpha"), "{code} {html}");
    assert_eq!(d.post("/oauth/register", "application/json", "", &json!({ "redirect_uris": [CLAUDE_CALLBACK] }).to_string()).0, 403);
    assert_eq!(d.page("begin", json!({ "ask": "x" })).0, 410);
    assert_eq!(d.token(&trade("00")), (400, json!({ "error": "invalid_grant" })));
    assert_eq!(d.token(&[("grant_type", "refresh_token"), ("refresh_token", "x"), ("client_id", CLIENT)]), (400, json!({ "error": "invalid_grant" })));
    assert_eq!(d.token(&[("grant_type", "password")]), (400, json!({ "error": "unsupported_grant_type" })));
    assert!(d.events().is_empty(), "a stranger writes no audit line");
    // The page's own acts come from the page; the rest from no page.
    let ask = json!({ "ask": "x" }).to_string();
    assert_eq!(d.post("/oauth/approve/begin", "application/json", "", &ask).0, 403);
    assert_eq!(d.post("/oauth/approve/begin", "application/json", "Origin: https://evil.example\r\n", &ask).0, 403);
    assert_eq!(d.post("/oauth/token", "application/x-www-form-urlencoded", "Origin: https://evil.example\r\n", "").0, 403);
    assert_eq!(d.post("/oauth/token", "application/json", "", "{}").0, 415);
    assert_eq!(d.post("/oauth/token", "application/x-www-form-urlencoded", "", &"x".repeat(17 * 1024)).0, 413);
    assert_eq!(d.get("/oauth/token").0, 405);
    assert_eq!(d.get("/").0, 404);
    // On this computer's own name, and with no public name, there is no door.
    let local = |path: &str| d.g.raw(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", d.g.port())).0;
    assert_eq!(local("/.well-known/oauth-authorization-server"), 404);
    d.g.host.set_front(None);
    assert_eq!(d.get("/.well-known/oauth-authorization-server").0, 403);
}

#[test]
fn the_page_names_nothing_and_runs_nothing_it_was_sent() {
    let d = door("page");
    let caps = [Capability::Read, Capability::Instruct, Capability::Answer];
    d.g.host.desk.open(Offer { name: "<b>Duet</b>".into(), id: None, grant: Grant { capabilities: Caps::of(&caps), projects: Projects::only(["/secret/alpha"]) }, removes: true }, super::clock::Moment::now());
    let body = json!({ "redirect_uris": ["http://localhost:3118/callback"], "client_name": "<script>x</script>" }).to_string();
    let (code, _, b) = d.post("/oauth/register", "application/json", "", &body);
    assert_eq!(code, 201);
    let id = serde_json::from_str::<Value>(&b).unwrap()["client_id"].as_str().unwrap().to_string();
    let path = authorize().replace(&CLIENT.replace(':', "%3A"), &id).replace(&CLAUDE_CALLBACK.replace(':', "%3A"), "http%3A//localhost%3A3118/callback");
    let (code, head, html) = d.get(&path);
    assert_eq!(code, 200, "{html}");
    // Neither the app nor what it may do: Settings shows them.
    for no in ["Duet", "<b>", "<script>", "script&gt;x", "shell", "prompts", "Remove", "project", "/secret"] {
        assert!(!html.contains(no), "{no}: {html}");
    }
    assert!(html.contains("not to claude.ai") && !html.contains("six-digit"), "{html}");
    let html = d.get(&authorize()).2;
    assert!(html.contains("six-digit") && html.contains("Settings → Remote → Remote MCP") && !html.contains("Duet"), "{html}");
    assert!(head.contains("content-security-policy: default-src 'none'; script-src 'self'") && head.contains("x-frame-options: deny") && head.contains("referrer-policy: no-referrer"), "{head}");
    assert!(d.get("/oauth/approve.js").1.contains("text/javascript") && d.get("/oauth/approve.css").1.contains("text/css"));
}

#[test]
fn a_stolen_code_or_refresh_token_signs_the_client_out() {
    let d = door("stolen");
    let (access, _, code) = d.sign_in(offer(None));
    let (status, e) = d.token(&trade(&code));
    assert_eq!((status, &e["error"]), (400, &json!("invalid_grant")));
    assert!(d.g.host.book.who(&access).is_none());
    let row = d.g.host.book.list().remove(0);
    assert!(!row.signed_in);
    let (_, refresh, _) = d.sign_in(offer(Some(row.id.clone())));
    let with = |t: &str| d.token(&[("grant_type", "refresh_token"), ("refresh_token", t), ("client_id", CLIENT)]);
    let (_, t) = with(&refresh);
    d.g.rpc(t["access_token"].as_str().unwrap(), "ping", json!({}));
    assert_eq!(with(&refresh).0, 400);
    assert_eq!(with(t["refresh_token"].as_str().unwrap()).0, 400);
    assert_eq!(d.events().iter().filter(|e| e["event"] == "signed_out").count(), 2);
    // Removed: gone from the list, and its address with it.
    d.g.host.disconnect(&row.id).unwrap();
    assert!(d.g.host.book.list().is_empty() && d.g.host.disconnect(&row.id).is_err());
}

/// The passkey is what let them in: without it they are out, and one that was
/// approved with another stays.
#[test]
fn a_removed_passkey_ends_the_apps_it_approved() {
    let d = door("unkey");
    let (access, refresh, _) = d.sign_in(offer(None));
    let id = d.g.host.book.list()[0].id.clone();
    let other = d.g.saved_client();
    let web = d.web();
    assert_eq!(web.status_value()["passkeys"][0]["approved"], json!(["Claude Duet"]));
    assert!(web.passkey_remove("pk9".into()).is_err() && d.g.host.book.live(&id));

    let st = web.passkey_remove("pk1".into()).unwrap();
    assert_eq!((&st["signed_out"], &st["passkeys"]), (&json!(["Claude Duet"]), &json!([])));
    assert!(d.g.host.book.who(&access).is_none() && !d.g.host.book.live(&id) && d.g.host.book.live(&other));
    assert_eq!(d.token(&[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", CLIENT)]).0, 400);
    assert_eq!(d.events().iter().filter(|e| e["event"] == "signed_out" && e["client"] == id.as_str()).count(), 1);
    // Its record stays, to be approved again; so does its address.
    assert!(d.g.host.book.address(&id).is_some());
}

/// A code is good for a minute after the approval: not past its passkey.
#[test]
fn a_code_dies_with_the_passkey_that_approved_it() {
    let d = door("unkey-code");
    let ask = d.ask(offer(None));
    let ch = unb64url(d.page("begin", json!({ "ask": ask })).1["challenge"].as_str().unwrap()).unwrap();
    let (_, b) = d.page("finish", d.signed(&ask, &ch, BASE));
    let q = form(b["to"].as_str().unwrap().split_once('?').unwrap().1).unwrap();
    d.web().passkey_remove("pk1".into()).unwrap();
    let (code, t) = d.token(&trade(&q["code"]));
    assert!(code != 200 && t["access_token"].is_null(), "{t}");
    assert!(d.g.host.book.list().is_empty(), "nobody was let in");
}

/// If they cannot be signed out the passkey stays too, and the owner is told.
#[test]
fn a_passkey_stays_while_what_it_approved_cannot_be_ended() {
    let d = door("unkey-disk");
    d.sign_in(offer(None));
    let p = d.g.dir.join("cfg").join(super::book::FILE);
    std::fs::remove_file(&p).unwrap();
    std::fs::create_dir(&p).unwrap();
    let e = d.web().passkey_remove("pk1".into()).unwrap_err();
    assert!(e.starts_with("nothing was removed"), "{e}");
    assert_eq!(d.g.host.keys.ids().unwrap().len(), 1);
}

/// Nor does an approval of before it come in with what was taken since.
#[test]
fn a_code_does_not_bring_back_what_was_taken() {
    let d = door("narrow-code");
    let (access, _, _) = d.sign_in(offer(None));
    let id = d.g.host.book.list()[0].id.clone();
    let ask = d.ask(offer(Some(id.clone())));
    let ch = unb64url(d.page("begin", json!({ "ask": ask })).1["challenge"].as_str().unwrap()).unwrap();
    let (_, b) = d.page("finish", d.signed(&ask, &ch, BASE));
    let q = form(b["to"].as_str().unwrap().split_once('?').unwrap().1).unwrap();
    let a = super::access::McpAccess::new(d.g.dir.join("cfg"), d.g.host.clone(), std::sync::Arc::new(super::access_tests::Net::default()), d.g.rt());
    let st = a.connect(None, Some(id.as_str().into()), vec![Capability::Read], None, false).unwrap();
    assert_eq!(st["clients"][0]["can"], json!(["read"]));
    assert_eq!(d.token(&trade(&q["code"])).0, 400);
    assert!(d.g.host.book.who(&access).is_some() && !d.g.host.book.grant(&id).allows(Capability::Write));
    assert_eq!(d.events().iter().filter(|e| e["event"] == "narrowed").count(), 1);
}

#[test]
fn a_code_does_not_bring_back_a_client_that_was_removed() {
    let d = door("removed-code");
    d.sign_in(offer(None));
    let id = d.g.host.book.list()[0].id.clone();
    let code = || {
        let ask = d.ask(offer(Some(id.clone())));
        let ch = unb64url(d.page("begin", json!({ "ask": ask })).1["challenge"].as_str().unwrap()).unwrap();
        let (_, b) = d.page("finish", d.signed(&ask, &ch, BASE));
        form(b["to"].as_str().unwrap().split_once('?').unwrap().1).unwrap()["code"].clone()
    };
    let (first, second) = (code(), code());
    d.g.host.disconnect(&id).unwrap();
    assert_eq!(d.token(&trade(&first)).0, 400);
    d.g.host.disconnect_all().unwrap();
    assert_ne!(d.token(&trade(&second)).0, 200);
    assert!(d.g.host.book.list().is_empty());
    // Nor one approved while it was being removed.
    let late = code();
    assert_ne!(d.token(&trade(&late)).0, 200);
    assert!(d.g.host.book.list().is_empty());
}

impl Door {
    fn code(&self, o: Offer) -> String {
        let ask = self.ask(o);
        let ch = unb64url(self.page("begin", json!({ "ask": ask })).1["challenge"].as_str().unwrap()).unwrap();
        let (_, b) = self.page("finish", self.signed(&ask, &ch, BASE));
        form(b["to"].as_str().unwrap().split_once('?').unwrap().1).unwrap()["code"].clone()
    }
    fn trading(&self, code: &str) -> (super::oauth::Form, super::oauth::Yes) {
        let f: super::oauth::Form = trade(code).into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let yes = self.g.host.desk.redeem(&f, BASE, super::clock::Moment::now()).unwrap_or_else(|d| panic!("{}", d.error));
        (f, yes)
    }
}

/// What the owner takes away while a code is being traded stays away.
#[test]
fn nobody_is_let_in_past_what_was_taken_meanwhile() {
    let d = door("trading");
    let h = &d.g.host;
    let (f, yes) = d.trading(&d.code(offer(None)));
    h.disconnect_all().unwrap();
    assert!(h.admit(&f, yes).is_err() && h.book.list().is_empty());

    d.sign_in(offer(None));
    let id = h.book.list()[0].id.clone();
    let (f, yes) = d.trading(&d.code(offer(Some(id.clone()))));
    let less = Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All };
    assert!(h.narrow(&id, &less, false).unwrap());
    assert!(h.admit(&f, yes).is_err() && !h.book.grant(&id).allows(Capability::Write));

    // Another's is not touched.
    let (f, yes) = d.trading(&d.code(offer(None)));
    h.disconnect(&id).unwrap();
    assert!(h.admit(&f, yes).is_ok() && h.waiting().len() == 1);
}

/// A code that comes back signs its client out once: it costs no more after.
#[test]
fn a_code_that_comes_back_again_and_again_does_nothing_more() {
    let d = door("replay");
    let (_, _, code) = d.sign_in(offer(None));
    assert_eq!(d.token(&trade(&code)).0, 400);
    let id = d.g.host.book.list()[0].id.clone();
    let (access, _, _) = d.sign_in(offer(Some(id)));
    let file = d.g.dir.join("cfg").join(super::book::FILE);
    let (was, said) = (std::fs::read(&file).unwrap(), d.events().len());
    for _ in 0..5 {
        assert_eq!(d.token(&trade(&code)).0, 400);
    }
    assert!(d.g.host.book.who(&access).is_some(), "who signed in since stays");
    assert_eq!((std::fs::read(&file).unwrap(), d.events().len()), (was, said));
}

/// The second look at what a passkey approved is not passed over in silence,
/// and the rest of the removal is done all the same.
#[test]
fn a_passkey_removal_says_what_it_could_not_end() {
    struct Once(std::sync::atomic::AtomicBool);
    impl super::super::web::Approvals for Once {
        fn by(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn end(&self, _: &str) -> Result<Vec<String>, String> {
            if self.0.swap(true, std::sync::atomic::Ordering::SeqCst) { Err("disk".into()) } else { Ok(Vec::new()) }
        }
    }
    let d = door("unkey-late");
    let h = &d.g.host;
    let w = super::super::web::WebAccess::new(d.g.dir.join("cfg"), h.ctx.clone(), h.clients.clone(), h.audit.clone(), std::sync::Arc::new(super::access_tests::Net::default()), d.g.rt());
    w.set_approvals(std::sync::Arc::new(Once(false.into())));
    let e = w.passkey_remove("pk1".into()).unwrap_err();
    assert!(e.contains("was removed, but"), "{e}");
    assert!(h.keys.ids().unwrap().is_empty());
    assert!(std::fs::read_to_string(d.g.dir.join("cfg/audit.jsonl")).unwrap().contains("passkey_removed"));
}

/// Past the most there may be, one more is closed unanswered; room that comes
/// free is given to the next.
#[test]
fn there_are_only_so_many_connections_at_once() {
    use std::io::{Read, Write};
    let d = door("cap");
    let open = || std::net::TcpStream::connect(("127.0.0.1", d.g.port())).unwrap();
    let answered = |mut c: std::net::TcpStream| {
        c.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let _ = write!(c, "GET /none HTTP/1.1\r\nHost: {NAME}\r\nConnection: close\r\n\r\n");
        let mut b = Vec::new();
        let _ = c.read_to_end(&mut b);
        b.starts_with(b"HTTP/1.1 ")
    };
    let mut held: Vec<_> = (0..super::http::CONNECTIONS_MAX).map(|_| open()).collect();
    assert!(!answered(open()), "one more than there may be");
    // All the others are held, not closed.
    assert!(answered(held.pop().unwrap()));
    let t = std::time::Instant::now();
    while !answered(open()) {
        assert!(t.elapsed() < std::time::Duration::from_secs(5), "room that is free is not given");
    }
}

/// The page says the same whatever is enrolled here, and of a passkey it does
/// not know as of one it refuses.
#[test]
fn which_passkeys_there_are_is_not_told() {
    let d = door("probe");
    let ask = d.ask(offer(None));
    let begin = || d.page("begin", json!({ "ask": ask })).1;
    let finish = |edit: &dyn Fn(&mut Value)| {
        let ch = unb64url(begin()["challenge"].as_str().unwrap()).unwrap();
        let mut b = d.signed(&ask, &ch, BASE);
        edit(&mut b);
        let (code, head, body) = d.post("/oauth/approve/finish", "application/json", &format!("Origin: {BASE}\r\n"), &b.to_string());
        let head: Vec<String> = head.lines().filter(|l| !l.starts_with("date:")).map(String::from).collect();
        (code, head, body)
    };
    // One enrolled here with a bad signature, and one nobody enrolled.
    let refused = finish(&|b| b["signature"] = json!(b64url(b"no")));
    assert_eq!(refused.0, 401);
    assert_eq!(finish(&|b| b["credential"] = json!(b64url(b"another"))), refused);
    let first = |mut b: Value| { b["challenge"] = json!(null); b };
    let known = first(begin());
    // Nobody is enrolled, and who is cannot be read.
    d.g.host.keys.update(|f| { f.passkeys.clear(); Ok(()) }).unwrap();
    assert_eq!((finish(&|_| ()), first(begin())), (refused.clone(), known.clone()));
    std::fs::write(d.g.dir.join("cfg").join(super::super::web::file::PASSKEYS), "{").unwrap();
    assert_eq!((finish(&|_| ()), first(begin())), (refused, known));
}

/// A code is spent once it is traded, also when the disk then refuses the
/// client: it is told so, and a new sign-in works.
#[test]
fn a_client_the_disk_refused_is_told_to_sign_in_again() {
    let d = door("disk");
    let (f, mut yes) = d.trading(&d.code(offer(None)));
    yes.local = true;
    let p = d.g.dir.join("cfg").join(super::book::FILE);
    let _ = std::fs::remove_file(&p);
    std::fs::create_dir(&p).unwrap();
    assert!(d.g.host.admit(&f, yes).is_err());
    let (status, e) = d.token(&trade(&f["code"]));
    assert_eq!((status, &e["error"]), (400, &json!("invalid_grant")));
    std::fs::remove_dir(&p).unwrap();
    d.sign_in(offer(None));
    assert_eq!(d.g.host.book.list().len(), 1);
}

/// Everything the host may have written, and what a test must not find there.
fn written(d: &Door) -> String {
    std::fs::read_to_string(d.g.dir.join("cfg/audit.jsonl")).unwrap()
}

fn wrong(code: &str) -> &'static str {
    if code == "000001" { "000002" } else { "000001" }
}

#[test]
fn an_approved_app_does_nothing_until_it_says_the_code() {
    let d = door("code");
    let (access, refresh, _) = d.sign_in_waiting(offer(None));
    let shown = d.g.host.waiting().remove(0);
    assert_eq!((shown.yes.offer.name.as_str(), shown.code.len(), shown.tries_left), ("Claude Duet", 6, 5));
    let init = d.g.rpc(&access, "initialize", json!({}));
    assert!(init["result"]["instructions"].as_str().unwrap().contains("six-digit code"), "{init}");
    let tools = d.g.rpc(&access, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().clone();
    assert!(tools[0]["name"] == "confirm_connection" && tools.iter().any(|t| t["name"] == "overview"));
    assert!(!json!(tools).to_string().contains("alpha"));
    for (tool, a) in [("overview", json!({ "project": "alpha" })), ("list_projects", json!({})), ("messages", json!({}))] {
        assert!(d.g.tool(&access, tool, a).unwrap_err().contains("six-digit code"), "{tool}");
    }
    // It is nobody yet: no client, no address, no refresh.
    assert!(d.g.host.book.list().is_empty() && !d.g.dir.join("cfg").join(super::book::FILE).exists());
    assert_eq!(d.token(&[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", CLIENT)]).0, 400);
    let e = d.say(&access, wrong(&shown.code)).unwrap_err();
    assert!(e.contains("4 more tries") && !e.contains(&shown.code), "{e}");
    assert!(d.say(&access, "12").unwrap_err().contains("six digits"));
    assert_eq!(d.g.host.waiting()[0].tries_left, 4, "what is no code is no try");

    d.say(&access, &shown.code).unwrap();
    assert!(d.g.tool(&access, "overview", json!({ "project": "alpha" })).is_ok());
    assert!(d.g.host.waiting().is_empty());
    // A list it kept from before still names the tool.
    assert!(d.say(&access, &shown.code).is_ok());
    assert!(!d.g.rpc(&access, "tools/list", json!({})).to_string().contains("confirm_connection"));
    // It is in the file, so a restart keeps it.
    assert_eq!(super::book::Book::open(&d.g.dir.join("cfg")).list().len(), 1);
    assert_eq!(d.token(&[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", CLIENT)]).0, 200);

    let ev: Vec<String> = d.events().iter().map(|e| e["event"].as_str().unwrap().to_string()).collect();
    assert_eq!(ev.iter().filter(|e| e.starts_with("confirm") || *e == "signed_in").collect::<Vec<_>>(), ["confirm_wait", "confirm_refused", "signed_in"]);
    let names: Vec<Value> = d.events().into_iter().filter(|e| e["event"] == "confirm_refused").collect();
    assert_eq!(names[0]["name"], "Claude Duet");
    for e in d.events() {
        let e = e.to_string();
        assert!(!e.contains(&shown.code) && !e.contains(wrong(&shown.code)), "{e}");
    }
    assert!(!written(&d).contains(&access));
}

/// Wrong codes cost the sign-in that says them and no other.
#[test]
fn five_wrong_codes_end_one_sign_in_and_no_other() {
    let d = door("wrong");
    let (theirs, _, _) = d.sign_in_waiting(offer(None));
    let (mine, _, _) = d.sign_in_waiting(Offer { name: "Mine".into(), ..offer(None) });
    let code = |n: &str| d.g.host.waiting().into_iter().find(|w| w.yes.offer.name == n).unwrap().code;
    let (hers, my) = (code("Claude Duet"), code("Mine"));
    for _ in 0..4 {
        d.say(&theirs, wrong(&hers)).unwrap_err();
    }
    assert!(d.say(&theirs, wrong(&hers)).unwrap_err().contains("last try"));
    assert_eq!(d.g.rpc_status(&theirs), 401, "its token is nothing now");
    assert!(d.g.tool(&mine, "overview", json!({})).unwrap_err().contains("six-digit"));
    d.say(&mine, &my).unwrap();
    assert_eq!(d.g.host.book.list().len(), 1);
}

/// Where the answer goes decides it, and not what the app calls itself.
#[test]
fn only_an_answer_that_stays_on_the_device_needs_no_code() {
    let d = door("local");
    let register = |uri: &str| {
        let body = json!({ "redirect_uris": [uri], "client_name": "Claude Code" }).to_string();
        let (status, _, b) = d.post("/oauth/register", "application/json", "", &body);
        (status, serde_json::from_str::<Value>(&b).unwrap()["client_id"].as_str().unwrap_or_default().to_string())
    };
    let come_in = |uri: &str| {
        d.g.host.desk.open(offer(None), super::clock::Moment::now());
        let (status, id) = register(uri);
        assert_eq!(status, 201);
        let path = authorize().replace(&CLIENT.replace(':', "%3A"), &id).replace(&CLAUDE_CALLBACK.replace(':', "%3A"), &uri.replace(':', "%3A"));
        let html = d.get(&path).2;
        let ask = html.split_once("data-ask=\"").unwrap().1.split_once('"').unwrap().0.to_string();
        let ch = unb64url(d.page("begin", json!({ "ask": ask })).1["challenge"].as_str().unwrap()).unwrap();
        let (_, b) = d.page("finish", d.signed(&ask, &ch, BASE));
        let code = form(b["to"].as_str().unwrap().split_once('?').unwrap().1).unwrap()["code"].clone();
        let mut t = trade(&code);
        t.retain(|(k, _)| *k != "client_id" && *k != "redirect_uri");
        t.extend([("client_id", id.as_str()), ("redirect_uri", uri)]);
        d.token(&t).1["access_token"].as_str().unwrap().to_string()
    };
    let here = come_in("http://localhost:3118/callback");
    assert!(d.g.host.waiting().is_empty() && d.g.tool(&here, "overview", json!({ "project": "alpha" })).is_ok());
    // So the owner is told it is in, until they say they saw it, a restart
    // between or not.
    let unseen = |b: &super::book::Book| b.list().iter().map(|r| (r.id.clone(), r.unseen)).collect::<Vec<_>>();
    let id = d.g.host.book.list()[0].id.clone();
    assert_eq!(unseen(&d.g.host.book), [(id.clone(), true)]);
    assert!(unseen(&super::book::Book::open(&d.g.dir.join("cfg")))[0].1);
    d.g.host.book.seen(&id).unwrap();
    assert_eq!(unseen(&d.g.host.book), [(id, false)]);
    // It says it is Claude Code, and its answer goes to claude.ai.
    let away = come_in(CLAUDE_CALLBACK);
    assert_eq!(d.g.host.waiting().len(), 1);
    assert!(d.g.host.book.list().iter().all(|r| !r.unseen), "its code tells the owner");
    assert!(d.g.tool(&away, "overview", json!({ "project": "alpha" })).unwrap_err().contains("six-digit"));
    d.g.host.desk.open(offer(None), super::clock::Moment::now());
    for no in ["https://evil.example/callback", "http://localhost.evil.example:80/callback", "http://127.0.0.1.evil.example:80/callback", "http://192.0.2.1:3118/callback", "http://localhost:80@evil.example:80/callback"] {
        assert_eq!(register(no).0, 400, "{no}");
    }
}

/// One that signs in again keeps its old way in until the new one is proved,
/// and a sign-in that waits goes with whatever it was approved by.
#[test]
fn a_sign_in_that_waits_goes_with_what_it_rests_on() {
    let d = door("rests");
    let h = &d.g.host;
    let (old, _, _) = d.sign_in(offer(None));
    let id = h.book.list()[0].id.clone();
    let again = || d.sign_in_waiting(offer(Some(id.clone()))).0;
    let first = again();
    let new = again();
    assert_eq!((h.waiting().len(), d.g.rpc_status(&first)), (1, 401), "the newest counts");
    assert!(d.g.tool(&old, "overview", json!({ "project": "alpha" })).is_ok());
    d.say(&new, &h.waiting()[0].code).unwrap();
    assert!(h.book.who(&old).is_none() && h.book.who(&new).is_some() && h.book.list().len() == 1);

    let less = Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All };
    again();
    assert!(h.narrow(&id, &less, false).unwrap() && h.waiting().is_empty());
    again();
    h.shut("off");
    assert!(h.waiting().is_empty());
    let (_, _, code) = d.sign_in_waiting(offer(Some(id.clone())));
    assert_eq!((d.token(&trade(&code)).0, h.waiting().len()), (400, 0));
    again();
    h.disconnect(&id).unwrap();
    assert!(h.waiting().is_empty());
    let late = d.sign_in_waiting(offer(None)).0;
    let web = d.web();
    assert_eq!(web.status_value()["passkeys"][0]["approved"], json!(["Claude Duet"]));
    assert_eq!(web.passkey_remove("pk1".into()).unwrap()["signed_out"], json!(["Claude Duet"]));
    assert!(h.waiting().is_empty() && d.g.rpc_status(&late) == 401 && h.book.list().is_empty());
    assert_eq!(d.events().iter().filter(|e| e["event"] == "confirm_dropped").count(), 5);
}

#[test]
fn a_code_ends_after_ten_minutes_and_the_log_hears_it() {
    let d = door("over");
    let (f, yes) = d.trading(&d.code(offer(None)));
    d.g.host.admit(&f, yes).unwrap();
    let w = d.g.host.waiting().remove(0);
    assert!((590..=600).contains(&w.ends_in));
    d.g.host.room.age(super::confirm::CODE_FOR);
    assert!(d.g.host.waiting().is_empty());
    let e = d.events().pop().unwrap();
    assert_eq!((&e["event"], &e["name"]), (&json!("confirm_expired"), &json!("Claude Duet")));
}

/// If the disk refuses the client it is not in, and the same code works later.
#[test]
fn a_right_code_survives_a_full_disk() {
    let d = door("code-disk");
    let (access, _, _) = d.sign_in_waiting(offer(None));
    let code = d.g.host.waiting().remove(0).code;
    let p = d.g.dir.join("cfg").join(super::book::FILE);
    std::fs::create_dir(&p).unwrap();
    assert!(d.say(&access, &code).unwrap_err().contains("the code is right"));
    assert!(d.g.host.book.list().is_empty() && d.g.host.waiting()[0].tries_left == 5);
    std::fs::remove_dir(&p).unwrap();
    d.say(&access, &code).unwrap();
}

/// Strangers who send half a message and wait hold a few connections, the
/// oldest given up for the newest, and never a signed-in client's.
#[test]
fn slow_strangers_do_not_keep_a_signed_in_client_out() {
    use std::io::{Read, Write};
    let d = door("slow");
    let (access, _, _) = d.sign_in(offer(None));
    let slow: Vec<_> = (0..40)
        .map(|_| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", d.g.port())).unwrap();
            write!(s, "POST /oauth/token HTTP/1.1\r\nHost: {NAME}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 9\r\n\r\na=").unwrap();
            s
        })
        .collect();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let t = std::time::Instant::now();
    assert!(d.g.tool(&access, "overview", json!({ "project": "alpha" })).is_ok());
    assert_eq!(d.token(&trade("00")).0, 400, "and one more finds its way in");
    assert!(t.elapsed() < std::time::Duration::from_secs(5), "it waited for them: {:?}", t.elapsed());
    let mut said = [0; 12];
    let mut first = &slow[0];
    first.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    first.read_exact(&mut said).unwrap();
    assert_eq!(&said, b"HTTP/1.1 503");
}
