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
//! 5. **Claude says a six-digit code** the owner reads in Settings
//!    (`confirm`), when the answer went to claude.ai: until then the tokens do
//!    nothing else.
//!
//! **Nothing a stranger sends is kept.** With the door open anyone on the
//! internet can ask and register, so an ask, a registration and a challenge
//! are each handed out sealed ([`seal`]) and read back, and there is no list
//! to fill or to push the owner's own ask out of. A refused passkey does not
//! shut the door either: a stranger would do that to the owner. The keys are
//! the door's and go with it.
//!
//! A client is named by a metadata document's address (CIMD) or by a
//! registration (DCR). A document is not fetched: only Claude's own hosts are
//! taken, and what one could say (where answers go) is a fixed list here.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use worktrees_core::authz::{DeviceId, Grant};

use super::super::web::webauthn::{b64url, unb64url};
use super::book::random_hex;
use super::clock::Moment;

pub const DOOR_FOR: Duration = Duration::from_secs(600);
const CHALLENGE_FOR: Duration = Duration::from_secs(120);
const CODE_FOR: Duration = Duration::from_secs(60);
/// How long a used code is remembered, to see it come back.
const USED_FOR: Duration = Duration::from_secs(3600);
/// Refused passkeys the audit log hears of, per door.
const REFUSALS_SAID: usize = 5;
const FIELD_MAX: usize = 2048;

/// Where claude.ai, its desktop and its phone apps take an answer.
pub const CLAUDE_CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";
const CLAUDE_HOSTS: [&str; 2] = ["https://claude.ai/", "https://claude.com/"];
const REGISTERED: &str = "wtreg_";

pub const ERR_SHUT: &str = "nobody is being let in now: on the computer, open Settings → Remote MCP → Connect a client, then try again";

const ERR_OVER: &str = "this request ended: start again in Claude";

/// Who the owner is letting in, said on the console.
#[derive(Clone, Debug)]
pub struct Offer {
    pub name: String,
    /// The client it is already, for one that signs in again.
    pub id: Option<DeviceId>,
    pub grant: Grant,
    pub removes: bool,
}

type Key = [u8; 32];

struct Door {
    offer: Offer,
    opened: Moment,
    /// Seals the asks of this offer and their challenges.
    key: Key,
    refused: usize,
}

/// What a client asked, sealed into the page.
#[derive(Clone, Serialize, Deserialize)]
struct Ask {
    client_id: String,
    redirect: String,
    state: Option<String>,
    pkce: String,
}

/// What a code is good for: everything the owner approved.
#[derive(Clone, Debug)]
pub struct Yes {
    pub offer: Offer,
    pub passkey: String,
    pub client_id: String,
    /// Its answer goes to a program on the device that approved: judged by
    /// the address alone, whatever the client calls itself.
    pub local: bool,
}

struct Code {
    yes: Yes,
    redirect: String,
    pkce: String,
    until: Moment,
    used: Used,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Used {
    No,
    /// Traded, and its client is on the way in ([`Desk::stands`]).
    Trading,
    /// Traded for this client, which is signed out if the code comes back.
    By(DeviceId),
    /// It came back, and its client was named for it once.
    Twice,
}

impl Code {
    /// Its client is in: what is done to it is done to the client.
    fn done(&self) -> bool {
        matches!(self.used, Used::By(_) | Used::Twice)
    }
}

#[derive(Default)]
struct State {
    door: Option<Door>,
    /// Seals the ids of those who register while a door is open, one after
    /// another's too: Claude registers once and may be let in at the next.
    registrar: Option<Key>,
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

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("the OS refused entropy");
    b
}

// ── what is handed out and read back ─────────────────────────────────────────

fn mac(key: &Key, what: &str, body: &[u8]) -> Hmac<Sha256> {
    let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
    m.update(what.as_bytes());
    m.update(&[0]);
    m.update(body);
    m
}

fn seal(key: &Key, what: &str, v: &impl Serialize) -> String {
    let body = serde_json::to_vec(v).expect("plain values");
    format!("{}.{}", b64url(&body), b64url(&mac(key, what, &body).finalize().into_bytes()))
}

fn unseal<T: DeserializeOwned>(key: &Key, what: &str, s: &str) -> Option<T> {
    let (body, tag) = s.split_once('.')?;
    let (body, tag) = (unb64url(body).ok()?, unb64url(tag).ok()?);
    mac(key, what, &body).verify_slice(&tag).ok()?;
    serde_json::from_slice(&body).ok()
}

impl Door {
    /// What the challenge stands for: this ask, and all that is given.
    fn meant(&self, ask: &str) -> Vec<u8> {
        let o = &self.offer;
        json!(["worktrees mcp approval v1", ask, o.name, o.id.as_ref().map(DeviceId::as_str), o.grant, o.removes]).to_string().into_bytes()
    }

    /// A nonce, the time, and a MAC over both and what is meant.
    fn challenge(&self, ask: &str, now: Moment) -> Vec<u8> {
        let mut c = random::<16>().to_vec();
        c.extend((now.saturating_duration_since(self.opened).as_millis() as u64).to_be_bytes());
        let tag = mac(&self.key, "challenge", &[&c[..], &self.meant(ask)].concat()).finalize().into_bytes();
        c.extend(tag);
        c
    }

    /// Whether `c` is one of ours for this ask: not, or not any more.
    fn issued(&self, ask: &str, c: &[u8], now: Moment) -> Result<(), &'static str> {
        let (head, tag) = c.split_at_checked(24).ok_or(ERR_OVER)?;
        mac(&self.key, "challenge", &[head, &self.meant(ask)].concat()).verify_slice(tag).map_err(|_| ERR_OVER)?;
        let at = self.opened + Duration::from_millis(u64::from_be_bytes(head[16..].try_into().expect("eight bytes")));
        if now >= at + CHALLENGE_FOR { Err("that took too long: try again") } else { Ok(()) }
    }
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
    fn state(&self, now: Moment) -> std::sync::MutexGuard<'_, State> {
        let mut st = self.0.lock().unwrap();
        if st.door.as_ref().is_some_and(|d| now >= d.opened + DOOR_FOR) {
            st.door = None;
        }
        if st.door.is_none() {
            st.registrar = None;
        }
        st.codes.retain(|_, c| now < if c.used == Used::No { c.until } else { c.until + USED_FOR });
        st
    }

    /// Let one client in for the next ten minutes. What was asked before is
    /// void: it was asked of another offer.
    pub fn open(&self, offer: Offer, now: Moment) {
        let mut st = self.state(now);
        st.registrar.get_or_insert_with(random);
        st.door = Some(Door { offer, opened: now, key: random(), refused: 0 });
    }

    pub fn shut(&self) {
        let mut st = self.0.lock().unwrap();
        st.door = None;
        st.codes.retain(|_, c| c.done());
    }

    /// Drop what would let `id` in as it was: the door that is open for it,
    /// and a code whose client is not in yet.
    pub fn forget(&self, id: &DeviceId) {
        let its = |o: &Offer| o.id.as_ref() == Some(id);
        let mut st = self.0.lock().unwrap();
        st.codes.retain(|_, c| c.done() || !its(&c.yes.offer));
        if st.door.as_ref().is_some_and(|d| its(&d.offer)) {
            st.door = None;
        }
    }

    /// Who is being let in, and for how many seconds more.
    pub fn door(&self, now: Moment) -> Option<(Offer, u64)> {
        self.state(now).door.as_ref().map(|d| (d.offer.clone(), (d.opened + DOOR_FOR).saturating_duration_since(now).as_secs()))
    }

    /// Dynamic registration (RFC 7591), for a client with no document.
    pub fn register(&self, body: &Value, now: Moment) -> Result<Value, (&'static str, &'static str)> {
        let Some(key) = self.state(now).registrar else { return Err(("access_denied", ERR_SHUT)) };
        let uris: Vec<&str> = body["redirect_uris"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if uris.is_empty() || uris.len() > 8 || !uris.iter().all(|u| redirect_ok(u)) {
            return Err(("invalid_redirect_uri", "answers go to Claude's own address or to localhost only"));
        }
        let name = clean(body["client_name"].as_str().unwrap_or(""));
        let id = format!("{REGISTERED}{}", seal(&key, "client", &(random_hex::<16>(), &name)));
        Ok(json!({
            "client_id": id, "client_name": name, "redirect_uris": uris, "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
        }))
    }

    /// `GET /oauth/authorize`: the ask, sealed, and whether its answer stays on
    /// the device that opens the page.
    /// `known`: whether a client that is in the book signed in as this id.
    pub fn ask(&self, q: &Form, base: &str, known: impl Fn(&str) -> bool, now: Moment) -> Result<(String, bool), No> {
        let st = self.state(now);
        let get = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
        let Some(door) = &st.door else { return Err(No::Page(ERR_SHUT)) };
        let (client_id, redirect) = (get("client_id").to_string(), get("redirect_uri").to_string());
        let registered = client_id.strip_prefix(REGISTERED).zip(st.registrar.as_ref()).and_then(|(id, key)| unseal::<(String, String)>(key, "client", id));
        if registered.is_none() && !is_claudes(&client_id) && !(client_id.starts_with(REGISTERED) && known(&client_id)) {
            return Err(No::Page("this computer does not know that client: remove the connector in Claude and add it again"));
        }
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
        let local = is_loopback(&redirect);
        let id = seal(&door.key, "ask", &Ask { client_id, redirect, state, pkce });
        Ok((id, local))
    }

    /// What the passkey must sign for this ask: new each time.
    pub fn begin(&self, ask: &str, now: Moment) -> Result<Vec<u8>, &'static str> {
        let st = self.state(now);
        let door = st.door.as_ref().ok_or(ERR_SHUT)?;
        unseal::<Ask>(&door.key, "ask", ask).ok_or(ERR_OVER)?;
        Ok(door.challenge(ask, now))
    }

    /// The passkey's answer for this ask, over `challenge` as the browser
    /// says it. `verify` checks that the passkey signed it, and says which
    /// passkey it was. The address to send the browser to, with the code; the
    /// door shuts behind it.
    pub fn finish(&self, ask: &str, challenge: &[u8], base: &str, now: Moment, verify: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
        let (key, a) = {
            let st = self.state(now);
            let door = st.door.as_ref().ok_or(ERR_SHUT)?;
            let a = unseal::<Ask>(&door.key, "ask", ask).ok_or(ERR_OVER)?;
            door.issued(ask, challenge, now)?;
            (door.key, a)
        };
        let passkey = verify()?;
        let mut st = self.state(now);
        // The offer that was signed, and not one opened since.
        let door = st.door.take_if(|d| d.key == key).ok_or(ERR_OVER)?;
        let code = random_hex::<32>();
        let to = answer(&a.redirect, &[("code", &code)], a.state.as_deref(), base);
        let yes = Yes { offer: door.offer, passkey, client_id: a.client_id, local: is_loopback(&a.redirect) };
        st.codes.insert(sha(code.as_bytes()), Code { yes, redirect: a.redirect, pkce: a.pkce, until: now + CODE_FOR, used: Used::No });
        Ok(to)
    }

    /// Whether the log hears of one more refused passkey at this door.
    pub fn refused(&self, now: Moment) -> bool {
        self.state(now).door.as_mut().is_some_and(|d| {
            d.refused += 1;
            d.refused <= REFUSALS_SAID
        })
    }

    /// The code, for what was approved. [`Desk::redeemed`] says who it became.
    pub fn redeem(&self, f: &Form, base: &str, now: Moment) -> Result<Yes, Denied> {
        let get = |k: &str| f.get(k).map(String::as_str).unwrap_or("");
        let mut st = self.state(now);
        let Some(c) = st.codes.get_mut(&sha(get("code").as_bytes())) else { return Err(denied("invalid_grant")) };
        if c.used != Used::No {
            // Two hold it (RFC 6749 §4.1.2). Its client is named once: one
            // that signed in again since is not this code's any more.
            let sign_out = match &c.used {
                Used::By(id) => Some(id.clone()),
                _ => None,
            };
            if sign_out.is_some() {
                c.used = Used::Twice;
            }
            return Err(Denied { error: "invalid_grant", sign_out });
        }
        let verifier = get("code_verifier");
        let proves = (43..=128).contains(&verifier.len()) && b64url(&sha(verifier.as_bytes())) == c.pkce;
        if !proves || get("client_id") != c.yes.client_id || get("redirect_uri") != c.redirect {
            return Err(denied("invalid_grant"));
        }
        if !resource_ok(f, base) {
            return Err(denied("invalid_target"));
        }
        c.used = Used::Trading;
        Ok(c.yes.clone())
    }

    /// Whether a code being traded still lets its client in: nothing it was
    /// approved for was taken back since.
    pub fn stands(&self, f: &Form) -> bool {
        let st = self.0.lock().unwrap();
        f.get("code").and_then(|c| st.codes.get(&sha(c.as_bytes()))).is_some_and(|c| c.used == Used::Trading)
    }

    pub fn redeemed(&self, f: &Form, id: &DeviceId) {
        let mut st = self.0.lock().unwrap();
        if let Some(c) = f.get("code").and_then(|c| st.codes.get_mut(&sha(c.as_bytes()))) {
            c.used = Used::By(id.clone());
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
    fn yes() -> Result<String, String> {
        Ok("pk".into())
    }
    fn approved(d: &Desk, now: Moment) -> String {
        d.open(offer(), now);
        let (ask, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let ch = d.begin(&ask, now).unwrap();
        code_of(&d.finish(&ask, &ch, BASE, now, yes).unwrap())
    }

    #[test]
    fn a_client_signs_in_once_through_an_open_door() {
        let (d, now) = (Desk::default(), Moment::now());
        assert_eq!(d.ask(&q(&[]), BASE, |_| false, now).unwrap_err(), No::Page(ERR_SHUT));
        let reg = json!({"redirect_uris": [CLAUDE_CALLBACK]});
        assert_eq!(d.register(&reg, now).unwrap_err().0, "access_denied");
        d.open(offer(), now);
        let (ask, page) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        assert!(!page, "claude.ai's answer leaves the device");
        let ch = d.begin(&ask, now).unwrap();
        let to = d.finish(&ask, &ch, BASE, now, yes).unwrap();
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
            let (d, now) = (Desk::default(), Moment::now());
            d.open(offer(), now);
            assert!(matches!(d.ask(&q(&[("redirect_uri", bad)]), BASE, |_| false, now), Err(No::Page(_))), "{bad} was answered");
            assert_eq!(d.register(&json!({"redirect_uris": [CLAUDE_CALLBACK, bad]}), now).unwrap_err().0, "invalid_redirect_uri");
        }
        let (d, now) = (Desk::default(), Moment::now());
        d.open(offer(), now);
        let (_, p) = d.ask(&q(&[("redirect_uri", "http://localhost:3118/callback")]), BASE, |_| false, now).unwrap();
        assert!(p, "the page warns");
    }

    #[test]
    fn a_client_is_claudes_or_one_that_registered() {
        let (d, now) = (Desk::default(), Moment::now());
        d.open(offer(), now);
        for bad in ["", "https://evil.example/c", "https://claude.ai", "https://claude.ai/", "https://claude.ai.evil.example/c", "https://claude.ai/../c", "https://claude.ai/a?b", "wtreg_00"] {
            assert!(matches!(d.ask(&q(&[("client_id", bad)]), BASE, |_| false, now), Err(No::Page(_))), "{bad}");
        }
        assert!(d.ask(&q(&[("client_id", "wtreg_00")]), BASE, |id| id == "wtreg_00", now).is_ok(), "one in the book signs in again");
        let r = d.register(&json!({"redirect_uris": [CLAUDE_CALLBACK], "client_name": "Cla\u{202e}ude\n"}), now).unwrap();
        let id = r["client_id"].as_str().unwrap();
        assert!(d.ask(&q(&[("client_id", id)]), BASE, |_| false, now).is_ok());
        d.open(offer(), now);
        assert!(d.ask(&q(&[("client_id", id)]), BASE, |_| false, now).is_ok(), "one offer after another");
        d.shut();
        d.open(offer(), now);
        assert!(d.ask(&q(&[("client_id", id)]), BASE, |_| false, now).is_err(), "a registration ends with its door");
    }

    #[test]
    fn pkce_and_the_endpoint_are_required_and_the_refusal_goes_back() {
        let (d, now) = (Desk::default(), Moment::now());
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
        let now = Moment::now();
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
        let (d, now) = (Desk::default(), Moment::now());
        let c = approved(&d, now);
        d.redeem(&trade(&c, &[]), BASE, now).unwrap();
        // Before the first is let in there is nobody to name, and no second.
        assert_eq!(d.redeem(&trade(&c, &[]), BASE, now).unwrap_err(), denied("invalid_grant"));
        let id = DeviceId::new("mcp-1".to_string());
        d.redeemed(&trade(&c, &[]), &id);
        assert_eq!(d.redeem(&trade(&c, &[]), BASE, now + CODE_FOR * 2).unwrap_err(), Denied { error: "invalid_grant", sign_out: Some(id) });
        assert_eq!(d.redeem(&trade(&c, &[]), BASE, now + CODE_FOR * 2).unwrap_err(), denied("invalid_grant"), "once");
    }

    #[test]
    fn a_passkey_signs_one_ask_of_one_offer() {
        let (d, now) = (Desk::default(), Moment::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let (b, _) = d.ask(&q(&[("state", "other")]), BASE, |_| false, now).unwrap();
        let (of_a, of_b) = (d.begin(&a, now).unwrap(), d.begin(&b, now).unwrap());
        assert_ne!(d.begin(&a, now).unwrap(), of_a);
        let never = || -> Result<String, String> { panic!("a passkey was looked up for it") };
        let mut bent = of_a.clone();
        bent[20] ^= 1;
        for not in [&of_b[..], &bent, &[7; 32], &[7; 56], b""] {
            assert_eq!(d.finish(&a, not, BASE, now, never).unwrap_err(), ERR_OVER);
        }
        assert!(d.finish(&a, &of_a, BASE, now + CHALLENGE_FOR, never).unwrap_err().contains("too long"));
        for not in ["", ".", "x", &a[1..], &format!("{a}A"), &format!("{}.{}", a.split_once('.').unwrap().0, b.split_once('.').unwrap().1)] {
            assert!(d.begin(not, now).is_err(), "{not}");
        }
        // Another offer, the same words or not: what was asked of the last
        // one is void.
        d.open(offer(), now);
        assert!(d.begin(&a, now).is_err() && d.finish(&a, &of_a, BASE, now, never).is_err());
        // And one that signed in is the one the door was for.
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let ch = d.begin(&a, now).unwrap();
        d.finish(&a, &ch, BASE, now, yes).unwrap();
        assert_eq!(d.finish(&a, &ch, BASE, now, never).unwrap_err(), ERR_SHUT);
    }

    #[test]
    fn an_offer_changed_while_the_passkey_was_checked_is_not_what_was_signed() {
        let (d, now) = (Desk::default(), Moment::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let ch = d.begin(&a, now).unwrap();
        let r = d.finish(&a, &ch, BASE, now, || {
            d.open(Offer { removes: true, ..offer() }, now);
            yes()
        });
        assert!(r.is_err() && d.door(now).is_some());
    }

    /// Anyone can reach an open door: none of it is the owner's loss.
    #[test]
    fn a_stranger_neither_crowds_the_owner_out_nor_shuts_the_door() {
        let (d, now) = (Desk::default(), Moment::now());
        d.open(offer(), now);
        let reg = |name: &str| d.register(&json!({"redirect_uris": [CLAUDE_CALLBACK], "client_name": name}), now).unwrap()["client_id"].as_str().unwrap().to_string();
        let mine = reg("Claude");
        let (a, _) = d.ask(&q(&[("client_id", &mine)]), BASE, |_| false, now).unwrap();
        let ch = d.begin(&a, now).unwrap();
        for _ in 0..100 {
            let id = reg("Other");
            let (x, _) = d.ask(&q(&[("client_id", &id)]), BASE, |_| false, now).unwrap();
            let c = d.begin(&x, now).unwrap();
            assert!(d.finish(&x, &c, BASE, now, || Err("an unknown passkey".into())).is_err());
            d.begin(&a, now).unwrap();
        }
        assert_eq!((0..100).filter(|_| d.refused(now)).count(), REFUSALS_SAID, "nor fills the log");
        assert!(d.ask(&q(&[("client_id", &mine)]), BASE, |_| false, now).is_ok());
        assert!(d.finish(&a, &ch, BASE, now, yes).is_ok());
    }

    #[test]
    fn a_door_shuts_by_itself() {
        let (d, now) = (Desk::default(), Moment::now());
        d.open(offer(), now);
        let (a, _) = d.ask(&q(&[]), BASE, |_| false, now).unwrap();
        let ch = d.begin(&a, now + (DOOR_FOR - Duration::from_secs(1))).unwrap();
        assert!(d.finish(&a, &ch, BASE, now + DOOR_FOR, yes).is_err());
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
