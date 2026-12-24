//! Signing in (`docs/proposals/remote-mcp.md` §5): OAuth 2.1 for a public
//! client, with PKCE and the owner's passkey. Rules only: no socket, no file.
//!
//! 1. **The owner opens the door** on the console ([`Desk::open`]) and says
//!    there who is to come in: its name, what it may do, which projects. For
//!    [`DOOR_FOR`], and for one client. Shut, nobody can register or ask.
//! 2. **A client asks** ([`Desk::ask`]). Its answer goes to Claude's own
//!    address or to this computer's loopback, whatever it registered.
//! 3. **The owner approves with a passkey** ([`Desk::begin`], [`Desk::finish`]).
//!    What the passkey signs is a digest of this ask and of all that is given.
//! 4. **The client trades its code** ([`Desk::redeem`]) for tokens, once, with
//!    the verifier only it has. The tokens are `book`'s.
//!
//! A client is named by a metadata document's address (CIMD) or by a
//! registration (DCR). A document is not fetched: only Claude's own hosts are
//! taken, and what one could say (where answers go) is a fixed list here.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use worktrees_core::authz::{DeviceId, Grant};

use super::super::web::webauthn::b64url;
use super::book::random_hex;

pub const DOOR_FOR: Duration = Duration::from_secs(600);
const ASK_FOR: Duration = Duration::from_secs(600);
const CHALLENGE_FOR: Duration = Duration::from_secs(120);
const CODE_FOR: Duration = Duration::from_secs(60);
/// How long a used code is remembered, to see it come back.
const USED_FOR: Duration = Duration::from_secs(3600);
const ASKS_MAX: usize = 16;
const REGISTRATIONS_MAX: usize = 16;
/// Refused passkeys before the door shuts.
const FAILS_MAX: usize = 5;
const FIELD_MAX: usize = 2048;

/// Where claude.ai, its desktop and its phone apps take an answer.
pub const CLAUDE_CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";
const CLAUDE_HOSTS: [&str; 2] = ["https://claude.ai/", "https://claude.com/"];
const REGISTERED: &str = "wtreg_";

pub const ERR_SHUT: &str = "nobody is being let in now: on the computer, open Settings → Remote MCP → Connect a client, then try again";

/// Who the owner is letting in, said on the console.
#[derive(Clone, Debug)]
pub struct Offer {
    pub name: String,
    /// The client it is already, for one that signs in again.
    pub id: Option<DeviceId>,
    pub grant: Grant,
    pub removes: bool,
}

struct Door {
    offer: Offer,
    until: Instant,
    fails: usize,
}

struct Ask {
    client_id: String,
    redirect: String,
    state: Option<String>,
    pkce: String,
    until: Instant,
    /// The digest a passkey was asked to sign, and until when.
    challenge: Option<([u8; 32], Instant)>,
}

/// What a code is good for: everything the owner approved.
#[derive(Clone, Debug)]
pub struct Yes {
    pub offer: Offer,
    pub passkey: String,
    pub client_id: String,
}

struct Code {
    yes: Yes,
    redirect: String,
    pkce: String,
    until: Instant,
    /// Traded already, and for which client once that is known.
    used: Option<Option<DeviceId>>,
}

#[derive(Default)]
struct State {
    door: Option<Door>,
    /// Registered client ids and the names they gave.
    registered: Vec<(String, String)>,
    asks: HashMap<String, Ask>,
    /// By the code's SHA-256.
    codes: HashMap<[u8; 32], Code>,
}

#[derive(Default)]
pub struct Desk(Mutex<State>);

/// Why an ask was refused: the client may be told at its own address, or its
/// address is not one to answer and only the page says so.
#[derive(Debug, PartialEq, Eq)]
pub enum No {
    Page(&'static str),
    Back(String),
}

/// A refusal of the token endpoint: RFC 6749 §5.2's code.
#[derive(Debug, PartialEq, Eq)]
pub struct Denied {
    pub error: &'static str,
    /// The client whose code came back a second time: it is to be signed out.
    pub sign_out: Option<DeviceId>,
}

fn denied(error: &'static str) -> Denied {
    Denied { error, sign_out: None }
}

fn sha(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

// ── forms and addresses ──────────────────────────────────────────────────────

pub type Form = HashMap<String, String>;

/// A query string or a form body, `None` when it is not one: a bad escape, a
/// name given twice (which one counts is a guess), a control character.
pub fn form(s: &str) -> Option<Form> {
    let mut out = Form::new();
    for pair in s.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let (k, v) = (unescape(k)?, unescape(v)?);
        if v.len() > FIELD_MAX || out.insert(k, v).is_some() {
            return None;
        }
    }
    Some(out)
}

fn unescape(s: &str) -> Option<String> {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = b.get(i + 1..i + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit))?;
                out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok().filter(|s| !s.chars().any(char::is_control))
}

fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A program's own loopback address, any port (RFC 8252 §7.3): Claude Code's.
pub fn is_loopback(uri: &str) -> bool {
    ["http://localhost:", "http://127.0.0.1:"].iter().filter_map(|h| uri.strip_prefix(h)).any(|rest| {
        rest.strip_suffix("/callback").is_some_and(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|p| p > 0))
    })
}

pub fn redirect_ok(uri: &str) -> bool {
    uri == CLAUDE_CALLBACK || is_loopback(uri)
}

/// A metadata document's address at one of Claude's own hosts.
fn is_claudes(id: &str) -> bool {
    CLAUDE_HOSTS.iter().filter_map(|h| id.strip_prefix(h)).any(|p| !p.is_empty() && !p.contains("..") && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_.".contains(&b)))
}

fn clean(name: &str) -> String {
    let s: String = name.chars().filter(|c| !c.is_control() && !worktrees_core::harness::invisible(*c)).take(60).collect();
    s.trim().to_string()
}

// ── the documents ────────────────────────────────────────────────────────────

/// `/.well-known/oauth-protected-resource[/mcp]`; `base` is `https://<name>`.
pub fn resource_doc(base: &str) -> Value {
    json!({
        "resource": format!("{base}{}", super::http::PATH),
        "authorization_servers": [base],
        "bearer_methods_supported": ["header"],
        "resource_name": "worktrees",
    })
}

/// `/.well-known/oauth-authorization-server`.
pub fn server_doc(base: &str) -> Value {
    json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "registration_endpoint": format!("{base}/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
    })
}

// ── the desk ─────────────────────────────────────────────────────────────────

impl Desk {
    fn state(&self, now: Instant) -> std::sync::MutexGuard<'_, State> {
        let mut st = self.0.lock().unwrap();
        if st.door.as_ref().is_some_and(|d| now >= d.until) {
            st.door = None;
        }
        if st.door.is_none() {
            st.asks.clear();
            st.registered.clear();
        }
        st.asks.retain(|_, a| now < a.until);
        st.codes.retain(|_, c| now < if c.used.is_some() { c.until + USED_FOR } else { c.until });
        st
    }

    /// Let one client in for the next ten minutes. What was asked before is
    /// dropped: it was asked of another offer.
    pub fn open(&self, offer: Offer, now: Instant) {
        let mut st = self.state(now);
        st.asks.clear();
        st.door = Some(Door { offer, until: now + DOOR_FOR, fails: 0 });
    }

    pub fn shut(&self) {
        let mut st = self.0.lock().unwrap();
        st.door = None;
        st.asks.clear();
        st.registered.clear();
        st.codes.retain(|_, c| c.used.is_some());
    }

    /// Who is being let in, and for how many seconds more.
    pub fn door(&self, now: Instant) -> Option<(Offer, u64)> {
        self.state(now).door.as_ref().map(|d| (d.offer.clone(), d.until.saturating_duration_since(now).as_secs()))
    }

    /// Dynamic registration (RFC 7591), for a client with no document.
    pub fn register(&self, body: &Value, now: Instant) -> Result<Value, (&'static str, &'static str)> {
        let mut st = self.state(now);
        if st.door.is_none() {
            return Err(("access_denied", ERR_SHUT));
        }
        let uris: Vec<&str> = body["redirect_uris"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if uris.is_empty() || uris.len() > 8 || !uris.iter().all(|u| redirect_ok(u)) {
            return Err(("invalid_redirect_uri", "answers go to Claude's own address or to localhost only"));
        }
        if st.registered.len() >= REGISTRATIONS_MAX {
            st.registered.remove(0);
        }
        let id = format!("{REGISTERED}{}", random_hex::<16>());
        let name = clean(body["client_name"].as_str().unwrap_or(""));
        st.registered.push((id.clone(), name.clone()));
        Ok(json!({
            "client_id": id, "client_name": name, "redirect_uris": uris, "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
        }))
    }

    /// `GET /oauth/authorize`: the ask's id, and what the page says of it.
    /// `known`: whether a client that is in the book signed in as this id.
    pub fn ask(&self, q: &Form, base: &str, known: impl Fn(&str) -> bool, now: Instant) -> Result<(String, Value), No> {
        let mut st = self.state(now);
        let get = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
        let Some(offer) = st.door.as_ref().map(|d| d.offer.clone()) else { return Err(No::Page(ERR_SHUT)) };
        let (client_id, redirect) = (get("client_id").to_string(), get("redirect_uri").to_string());
        let said = match st.registered.iter().find(|(id, _)| *id == client_id) {
            Some((_, name)) => name.clone(),
            None if is_claudes(&client_id) => "Claude".into(),
            None if client_id.starts_with(REGISTERED) && known(&client_id) => String::new(),
            None => return Err(No::Page("this computer does not know that client: remove the connector in Claude and add it again")),
        };
        if !redirect_ok(&redirect) {
            return Err(No::Page("that client wants its answer sent somewhere this computer does not send one"));
        }
        let state = q.get("state").cloned();
        let back = |e: &str| No::Back(answer(&redirect, &[("error", e)], state.as_deref(), base));
        if get("response_type") != "code" {
            return Err(back("unsupported_response_type"));
        }
        let pkce = get("code_challenge").to_string();
        if get("code_challenge_method") != "S256" || pkce.len() != 43 || !pkce.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
            return Err(back("invalid_request"));
        }
        if !resource_ok(q, base) {
            return Err(back("invalid_target"));
        }
        if st.asks.len() >= ASKS_MAX {
            if let Some(k) = st.asks.iter().min_by_key(|(_, a)| a.until).map(|(k, _)| k.clone()) {
                st.asks.remove(&k);
            }
        }
        let id = random_hex::<16>();
        let page = json!({ "ask": id, "said": said, "local": is_loopback(&redirect), "name": offer.name });
        st.asks.insert(id.clone(), Ask { client_id, redirect, state, pkce, until: now + ASK_FOR, challenge: None });
        Ok((id, page))
    }

    /// What the passkey must sign for this ask: new each time.
    pub fn begin(&self, ask: &str, now: Instant) -> Result<[u8; 32], &'static str> {
        let mut st = self.state(now);
        let st = &mut *st;
        let door = st.door.as_ref().ok_or(ERR_SHUT)?;
        let a = st.asks.get_mut(ask).ok_or("this request ended: start again in Claude")?;
        let o = &door.offer;
        let what = json!([
            "worktrees mcp approval v1", random_hex::<32>(), ask, a.client_id, a.redirect, a.pkce, o.name,
            o.id.as_ref().map(DeviceId::as_str), o.grant, o.removes,
        ]);
        let digest = sha(what.to_string().as_bytes());
        a.challenge = Some((digest, now + CHALLENGE_FOR));
        Ok(digest)
    }

    /// The passkey's answer for this ask. `verify` checks it against the
    /// digest and says which passkey it was. The address to send the browser
    /// to, with the code; the door shuts behind it.
    pub fn finish(&self, ask: &str, base: &str, now: Instant, verify: impl FnOnce(&[u8; 32]) -> Result<String, String>) -> Result<String, String> {
        // Taken first, so no digest is ever checked twice. The door's offer
        // is read again below: `open` drops every ask, so it is the same one.
        let digest = {
            let mut st = self.state(now);
            let a = st.asks.get_mut(ask).ok_or("this request ended: start again in Claude")?;
            a.challenge.take().filter(|(_, until)| now < *until).ok_or("that took too long: try again")?.0
        };
        let passkey = verify(&digest);
        let mut st = self.state(now);
        let passkey = match passkey {
            Ok(p) => p,
            Err(e) => {
                let shut = st.door.as_mut().is_some_and(|d| {
                    d.fails += 1;
                    d.fails >= FAILS_MAX
                });
                if shut {
                    st.door = None;
                    st.asks.clear();
                }
                return Err(e);
            }
        };
        let a = st.asks.remove(ask).ok_or("this request ended: start again in Claude")?;
        let door = st.door.take().ok_or(ERR_SHUT)?;
        st.asks.clear();
        st.registered.clear();
        let code = random_hex::<32>();
        let to = answer(&a.redirect, &[("code", &code)], a.state.as_deref(), base);
        let yes = Yes { offer: door.offer, passkey, client_id: a.client_id };
        st.codes.insert(sha(code.as_bytes()), Code { yes, redirect: a.redirect, pkce: a.pkce, until: now + CODE_FOR, used: None });
        Ok(to)
    }

    /// The code, for what was approved. [`Desk::redeemed`] says who it became.
    pub fn redeem(&self, f: &Form, base: &str, now: Instant) -> Result<Yes, Denied> {
        let get = |k: &str| f.get(k).map(String::as_str).unwrap_or("");
        let mut st = self.state(now);
        let Some(c) = st.codes.get_mut(&sha(get("code").as_bytes())) else { return Err(denied("invalid_grant")) };
        if let Some(who) = &c.used {
            // Two hold it (RFC 6749 §4.1.2).
            return Err(Denied { error: "invalid_grant", sign_out: who.clone() });
        }
        let verifier = get("code_verifier");
        let proves = (43..=128).contains(&verifier.len()) && b64url(&sha(verifier.as_bytes())) == c.pkce;
        if !proves || get("client_id") != c.yes.client_id || get("redirect_uri") != c.redirect {
            return Err(denied("invalid_grant"));
        }
        if !resource_ok(f, base) {
            return Err(denied("invalid_target"));
        }
        c.used = Some(None);
        Ok(c.yes.clone())
    }

    pub fn redeemed(&self, f: &Form, id: &DeviceId) {
        let mut st = self.0.lock().unwrap();
        if let Some(c) = f.get("code").and_then(|c| st.codes.get_mut(&sha(c.as_bytes()))) {
            c.used = Some(Some(id.clone()));
        }
    }
}

/// The endpoint a token is asked for is this one (RFC 8707). A client that
/// names none means the only one there is.
pub fn resource_ok(f: &Form, base: &str) -> bool {
    f.get("resource").is_none_or(|r| *r == format!("{base}{}", super::http::PATH))
}

fn answer(redirect: &str, what: &[(&str, &str)], state: Option<&str>, base: &str) -> String {
    let mut q: Vec<String> = what.iter().map(|(k, v)| format!("{k}={}", escape(v))).collect();
    q.extend(state.map(|s| format!("state={}", escape(s))));
    q.push(format!("iss={}", escape(base)));
    format!("{redirect}?{}", q.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use worktrees_core::authz::{Capability, Caps, Projects};

    const BASE: &str = "https://host.tail0.ts.net";
    const ID: &str = "https://claude.ai/oauth/client";
    const VERIFIER: &str = "0123456789012345678901234567890123456789abc";

    fn offer() -> Offer {
        Offer { name: "Claude Duet".into(), id: None, grant: Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All }, removes: false }
    }
    fn q(over: &[(&str, &str)]) -> Form {
        let pkce = b64url(&sha(VERIFIER.as_bytes()));
        let resource = format!("{BASE}/mcp");
        let mut f: Form = [("response_type", "code"), ("client_id", ID), ("redirect_uri", CLAUDE_CALLBACK), ("code_challenge", &pkce), ("code_challenge_method", "S256"), ("state", "a b&c"), ("resource", &resource)]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        for (k, v) in over {
            match *v {
                "-" => f.remove(*k),
                v => f.insert(k.to_string(), v.into()),
            };
        }
        f
    }
    fn trade(code: &str, over: &[(&str, &str)]) -> Form {
        let mut f = q(&[("response_type", "-"), ("code_challenge", "-"), ("code_verifier", VERIFIER), ("code", code)]);
        f.extend(over.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        f
    }
    fn code_of(url: &str) -> String {
        form(url.split_once('?').unwrap().1).unwrap()["code"].clone()
    }
    fn approved(d: &Desk, now: Instant) -> String {
        d.open(offer(), now);
        let (ask, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let want = d.begin(&ask, now).unwrap();
        code_of(&d.finish(&ask, BASE, now, |got| if *got == want { Ok("pk".into()) } else { Err("digest".into()) }).unwrap())
    }

    #[test]
    fn a_client_signs_in_once_through_an_open_door() {
        let (d, now) = (Desk::default(), Instant::now());
        assert_eq!(d.ask(&q(&[]), BASE, |_| false, now).unwrap_err(), No::Page(ERR_SHUT));
        let reg = json!({"redirect_uris": [CLAUDE_CALLBACK]});
        assert_eq!(d.register(&reg, now).unwrap_err().0, "access_denied");
        d.open(offer(), now);
        let (ask, page) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        assert_eq!((&page["name"], &page["local"]), (&json!("Claude Duet"), &json!(false)));
        d.begin(&ask, now).unwrap();
        let to = d.finish(&ask, BASE, now, |_| Ok("pk".into())).unwrap();
        assert!(to.starts_with(&format!("{CLAUDE_CALLBACK}?code=")));
        assert!(to.ends_with("&state=a%20b%26c&iss=https%3A%2F%2Fhost.tail0.ts.net"), "{to}");
        assert!(d.door(now).is_none(), "one client per opening");
        assert_eq!(d.ask(&q(&[]), BASE, |_| false, now).unwrap_err(), No::Page(ERR_SHUT));
        let y = d.redeem(&trade(&code_of(&to), &[]), BASE, now).unwrap();
        assert_eq!((y.passkey.as_str(), y.client_id.as_str(), y.offer.name.as_str()), ("pk", ID, "Claude Duet"));
    }

    #[test]
    fn an_answer_goes_to_claude_or_to_this_computer_only() {
        for good in [CLAUDE_CALLBACK, "http://localhost:3118/callback", "http://127.0.0.1:65535/callback"] {
            assert!(redirect_ok(good), "{good}");
        }
        for bad in [
            "https://claude.ai/api/mcp/auth_callback/", "https://claude.ai/api/mcp/auth_callback?x=1", "http://claude.ai/api/mcp/auth_callback", "https://claude.ai.evil.example/api/mcp/auth_callback",
            "http://localhost:80@evil.example/callback", "http://localhost.evil.example:1/callback", "http://localhost:1/x/callback", "http://localhost:0/callback", "http://localhost:/callback",
            "http://localhost:99999/callback", "http://localhost:1/callback#x", "https://localhost:1/callback", "",
        ] {
            assert!(!redirect_ok(bad), "{bad}");
            let (d, now) = (Desk::default(), Instant::now());
            d.open(offer(), now);
            assert!(matches!(d.ask(&q(&[("redirect_uri", bad)]), BASE, |_| false, now), Err(No::Page(_))), "{bad} was answered");
            assert_eq!(d.register(&json!({"redirect_uris": [CLAUDE_CALLBACK, bad]}), now).unwrap_err().0, "invalid_redirect_uri");
        }
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        let (_, p) = d.ask(&q(&[("redirect_uri", "http://localhost:3118/callback")]), BASE, |_| false, now).unwrap();
        assert_eq!(p["local"], true, "the page warns");
    }

    #[test]
    fn a_client_is_claudes_or_one_that_registered() {
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        for bad in ["", "https://evil.example/c", "https://claude.ai", "https://claude.ai/", "https://claude.ai.evil.example/c", "https://claude.ai/../c", "https://claude.ai/a?b", "wtreg_00"] {
            assert!(matches!(d.ask(&q(&[("client_id", bad)]), BASE, |_| false, now), Err(No::Page(_))), "{bad}");
        }
        assert!(d.ask(&q(&[("client_id", "wtreg_00")]), BASE, |id| id == "wtreg_00", now).is_ok(), "one in the book signs in again");
        let r = d.register(&json!({"redirect_uris": [CLAUDE_CALLBACK], "client_name": "Cla\u{202e}ude\n"}), now).unwrap();
        let id = r["client_id"].as_str().unwrap();
        assert_eq!(d.ask(&q(&[("client_id", id)]), BASE, |_| false, now).unwrap().1["said"], "Claude");
        d.shut();
        d.open(offer(), now);
        assert!(d.ask(&q(&[("client_id", id)]), BASE, |_| false, now).is_err(), "a registration ends with its door");
    }

    #[test]
    fn pkce_and_the_endpoint_are_required_and_the_refusal_goes_back() {
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        for (over, e) in [
            (("response_type", "token"), "unsupported_response_type"),
            (("code_challenge", "-"), "invalid_request"),
            (("code_challenge_method", "plain"), "invalid_request"),
            (("code_challenge_method", "-"), "invalid_request"),
            (("resource", "https://other.example/mcp"), "invalid_target"),
        ] {
            let Err(No::Back(to)) = d.ask(&q(&[over]), BASE, |_| false, now) else { panic!("{over:?}") };
            assert!(to.starts_with(&format!("{CLAUDE_CALLBACK}?error={e}&state=")), "{to}");
        }
    }

    #[test]
    fn a_code_is_the_clients_that_asked_and_lasts_a_minute() {
        let now = Instant::now();
        for (over, e) in [
            (("code_verifier", "0123456789012345678901234567890123456789abd"), "invalid_grant"),
            (("client_id", "https://claude.ai/other"), "invalid_grant"),
            (("redirect_uri", "http://localhost:1/callback"), "invalid_grant"),
            (("resource", "https://other.example/mcp"), "invalid_target"),
            (("code", "00"), "invalid_grant"),
        ] {
            let d = Desk::default();
            let c = approved(&d, now);
            assert_eq!(d.redeem(&trade(&c, &[over]), BASE, now).unwrap_err().error, e, "{over:?}");
            assert!(d.redeem(&trade(&c, &[]), BASE, now).is_ok(), "a wrong try takes nothing from the right one");
        }
        let d = Desk::default();
        let c = approved(&d, now);
        assert!(d.redeem(&trade(&c, &[]), BASE, now + CODE_FOR).is_err());
    }

    #[test]
    fn a_code_that_comes_back_names_the_client_to_sign_out() {
        let (d, now) = (Desk::default(), Instant::now());
        let c = approved(&d, now);
        d.redeem(&trade(&c, &[]), BASE, now).unwrap();
        // Before the first is let in there is nobody to name, and no second.
        assert_eq!(d.redeem(&trade(&c, &[]), BASE, now).unwrap_err(), denied("invalid_grant"));
        let id = DeviceId::new("mcp-1".to_string());
        d.redeemed(&trade(&c, &[]), &id);
        assert_eq!(d.redeem(&trade(&c, &[]), BASE, now + CODE_FOR * 2).unwrap_err(), Denied { error: "invalid_grant", sign_out: Some(id) });
    }

    #[test]
    fn a_passkey_signs_one_ask_of_one_offer_once() {
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let (b, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        assert_ne!(d.begin(&a, now).unwrap(), d.begin(&b, now).unwrap());
        assert!(d.finish(&a, BASE, now + CHALLENGE_FOR, |_| Ok("pk".into())).is_err(), "too late");
        d.begin(&a, now).unwrap();
        assert!(d.finish(&a, BASE, now, |_| Err("no".into())).is_err());
        assert!(d.finish(&a, BASE, now, |_| Ok("pk".into())).is_err(), "a digest is checked once");
        // Another offer: what was asked of the last one is gone.
        d.begin(&a, now).unwrap();
        d.open(Offer { removes: true, ..offer() }, now);
        assert!(d.finish(&a, BASE, now, |_| Ok("pk".into())).is_err());
    }

    #[test]
    fn an_offer_changed_while_the_passkey_was_checked_is_not_what_was_signed() {
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        d.begin(&a, now).unwrap();
        let r = d.finish(&a, BASE, now, |_| {
            d.open(Offer { removes: true, ..offer() }, now);
            Ok("pk".into())
        });
        assert!(r.is_err());
    }

    #[test]
    fn five_refused_passkeys_shut_the_door() {
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        for n in 1..=FAILS_MAX {
            assert!(d.door(now).is_some(), "{n}");
            d.begin(&a, now).unwrap();
            assert!(d.finish(&a, BASE, now, |_| Err("no".into())).is_err());
        }
        assert!(d.door(now).is_none());
    }

    #[test]
    fn a_door_shuts_by_itself() {
        let (d, now) = (Desk::default(), Instant::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        d.begin(&a, now + DOOR_FOR - Duration::from_secs(1)).unwrap();
        assert!(d.finish(&a, BASE, now + DOOR_FOR, |_| Ok("pk".into())).is_err());
        assert!(d.door(now + DOOR_FOR).is_none());
    }

    #[test]
    fn a_form_is_read_one_way() {
        assert_eq!(form("a=1%20+2&b").unwrap(), Form::from([("a".into(), "1  2".into()), ("b".into(), String::new())]));
        for bad in ["a=1&a=2", "a=%2", "a=%zz", "a=%ff", "a=%00", "a=%+1"] {
            assert!(form(bad).is_none(), "{bad}");
        }
        assert!(form(&format!("a={}", "x".repeat(FIELD_MAX + 1))).is_none());
    }
}
