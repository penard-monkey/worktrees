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
        self.g.host.desk.open(o, std::time::Instant::now());
        let (code, _, html) = self.get(&authorize());
        assert_eq!(code, 200, "{html}");
        html.split_once("data-ask=\"").unwrap().1.split_once('"').unwrap().0.to_string()
    }
    /// The whole way in: the access and refresh tokens.
    fn sign_in(&self, o: Offer) -> (String, String, String) {
        let ask = self.ask(o);
        let (code, b) = self.page("begin", json!({ "ask": ask }));
        assert_eq!(code, 200, "{b}");
        assert_eq!((&b["rp_id"], b["allow"].as_array().unwrap().len()), (&json!(NAME), 1));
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
    begin(&ask);
    assert_eq!(d.page("finish", d.signed(&ask, &[7; 32], BASE)).0, 401);
    // The right one, without a new challenge.
    assert_eq!(d.page("finish", d.signed(&ask, &ch, BASE)).0, 410);
    assert!(d.g.host.book.list().is_empty());
    assert_eq!(d.events().iter().filter(|e| e["event"] == "approve_refused").count(), 3);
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
fn the_page_says_what_is_signed_and_runs_nothing_it_was_sent() {
    let d = door("page");
    let caps = [Capability::Read, Capability::Instruct, Capability::Answer];
    d.g.host.desk.open(Offer { name: "<b>Duet</b>".into(), id: None, grant: Grant { capabilities: Caps::of(&caps), projects: Projects::only(["/secret/alpha"]) }, removes: true }, std::time::Instant::now());
    let body = json!({ "redirect_uris": ["http://localhost:3118/callback"], "client_name": "<script>x</script>" }).to_string();
    let (code, _, b) = d.post("/oauth/register", "application/json", "", &body);
    assert_eq!(code, 201);
    let id = serde_json::from_str::<Value>(&b).unwrap()["client_id"].as_str().unwrap().to_string();
    let path = authorize().replace(&CLIENT.replace(':', "%3A"), &id).replace(&CLAUDE_CALLBACK.replace(':', "%3A"), "http%3A//localhost%3A3118/callback");
    let (code, head, html) = d.get(&path);
    assert_eq!(code, 200, "{html}");
    assert!(html.contains("&lt;b&gt;Duet") && html.contains("&lt;script&gt;x") && !html.contains("<b>") && !html.contains("<script>"));
    assert!(html.contains("close to giving it a shell") && html.contains("permission prompts") && html.contains("Remove worktrees") && html.contains("one project you chose") && html.contains("not to claude.ai"));
    assert!(!html.contains("Organize them") && !html.contains("/secret"), "{html}");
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
