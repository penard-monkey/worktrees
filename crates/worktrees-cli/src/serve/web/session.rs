//! What the web listener holds in memory between requests
//! (`docs/proposals/web-edition.md` §1.4, §1.5): challenges, enrollments,
//! sessions and their step-up window. Nothing here is written to disk, so a
//! restart signs every browser out and voids every link and challenge, which
//! is the right default for a host that just restarted under someone.
//!
//! Every function takes `now`, so the tests script the clock.
//!
//! **Secrets are looked up by their SHA-256**, never by the secret itself, so
//! a map lookup's timing says nothing about a secret anyone holds; and a
//! secret is 32 bytes from the OS CSPRNG, shown once.
//!
//! **Enrollment** (the owner's choice of 2026-12-21: the link alone is never
//! enough):
//!
//! 1. The console (`worktrees serve web enroll`, or Settings → Web access →
//!    Add a passkey) issues a link: `https://<host>/#enroll=<secret>`. The
//!    secret is in the FRAGMENT, which a browser never sends in a request,
//!    and is good for [`ENROLL_TTL`] and ONE attempt.
//! 2. The browser that opens it posts the secret ([`Web::claim`]); a wrong
//!    secret burns nothing but its own try, a right one claims the enrollment
//!    for that browser (a claim token, its own secret) and both sides are
//!    shown the same [`code`](Enrollment::code).
//! 3. The browser makes its passkey and posts it ([`Web::attest`]); serve
//!    verifies it and HOLDS it.
//! 4. The console sees "A browser is adding a passkey" with the code, and
//!    Allow or Deny ([`Web::decide`]). Only Allow writes the passkey. Until
//!    then the browser's polls answer `pending`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::webauthn::sha256;

/// How long an enrollment link is good for, from its issue to its claim, and
/// again from the claim to the console's decision.
pub const ENROLL_TTL: Duration = Duration::from_secs(120);
/// How long a sign-in or step-up challenge is good for.
pub const CHALLENGE_TTL: Duration = Duration::from_secs(120);
/// A session's absolute life (the owner's default, §0).
pub const SESSION_ABSOLUTE: Duration = Duration::from_secs(12 * 3600);
/// A session ends after this long with no request on it.
pub const SESSION_IDLE: Duration = Duration::from_secs(3600);
/// A passkey step-up holds this long, as a device's does (`stepup::VALID_FOR`).
pub const STEPUP_FOR: Duration = Duration::from_secs(300);

/// At most this many challenges outstanding: a sign-in page reloaded in a
/// loop cannot grow the map.
pub const CHALLENGES_MAX: usize = 32;
/// At most this many sessions: a few browsers' worth. A new sign-in past it
/// ends the session used longest ago.
pub const SESSIONS_MAX: usize = 16;
/// Failed sign-ins tolerated in [`FAIL_WINDOW`] before every sign-in is
/// refused until the window passes.
pub const FAILS_MAX: usize = 10;
pub const FAIL_WINDOW: Duration = Duration::from_secs(60);

/// 32 bytes from the OS CSPRNG.
pub fn random32() -> [u8; 32] {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the OS refused entropy");
    b
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// The key a secret is kept under.
pub(super) fn key_of(secret: &str) -> Option<[u8; 32]> {
    unhex32(secret).map(|b| sha256(&b))
}

/// A fresh secret, as hex, and the key it is kept under.
fn issue() -> (String, [u8; 32]) {
    let b = random32();
    (hex(&b), sha256(&b))
}

// ── challenges ───────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    SignIn,
    /// A step-up for the session kept under this key.
    StepUp([u8; 32]),
}

struct Challenge {
    bytes: [u8; 32],
    purpose: Purpose,
    until: Instant,
}

// ── enrollment ───────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Issued, nobody has opened the link.
    Issued,
    /// A browser holds it and is making its passkey.
    Claimed,
    /// The browser's passkey verified; the console has not decided.
    Pending,
    Allowed,
    Denied,
    Expired,
}

/// What an enrollment's browser sent once it verified, held for the console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub credential: Vec<u8>,
    pub cose: Vec<u8>,
    pub sign_count: u32,
    pub name: String,
}

pub struct Enrollment {
    /// The id the console and the browser both name it by (not a secret).
    pub id: String,
    secret: [u8; 32],
    claim: Option<[u8; 32]>,
    pub stage: Stage,
    /// Shown on both sides once claimed: six digits.
    pub code: Option<String>,
    pub challenge: Option<[u8; 32]>,
    pub held: Option<Held>,
    until: Instant,
}

fn six_digits() -> String {
    let b = random32();
    let n = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000;
    format!("{n:06}")
}

// ── sessions ─────────────────────────────────────────────────────────────────

pub struct Session {
    /// Shown in lists and audit lines (not a secret).
    pub id: String,
    /// The passkey it signed in with.
    pub passkey: String,
    /// The handshake v1 token of this session's sockets, kept as hex.
    token: String,
    started: Instant,
    seen: Instant,
    stepup_until: Option<Instant>,
}

impl Session {
    fn live(&self, now: Instant) -> bool {
        now < self.started + SESSION_ABSOLUTE && now < self.seen + SESSION_IDLE
    }
    /// When it ends if nothing touches it.
    pub fn ends(&self) -> Instant {
        (self.started + SESSION_ABSOLUTE).min(self.seen + SESSION_IDLE)
    }
    pub fn stepped_up(&self, now: Instant) -> bool {
        self.stepup_until.is_some_and(|u| now < u)
    }
    pub fn token(&self) -> &str {
        &self.token
    }
}

/// What a fresh sign-in gives the browser: the cookie value, and the token
/// its page authenticates its socket with.
#[derive(Debug)]
pub struct SignedIn {
    pub cookie: String,
    pub token: String,
    pub id: String,
}

#[derive(Default)]
pub struct Web {
    challenges: HashMap<[u8; 32], Challenge>,
    enrollment: Option<Enrollment>,
    sessions: HashMap<[u8; 32], Session>,
    fails: Vec<Instant>,
}

pub const ERR_NO_ENROLLMENT: &str = "no passkey is being added (the link was used, expired or never issued)";
pub const ERR_TOO_MANY_FAILS: &str = "too many failed sign-ins; wait a minute";

impl Web {
    fn sweep(&mut self, now: Instant) {
        self.challenges.retain(|_, c| now < c.until);
        self.sessions.retain(|_, s| s.live(now));
        self.fails.retain(|t| now < *t + FAIL_WINDOW);
        if let Some(e) = &mut self.enrollment {
            if now >= e.until && !matches!(e.stage, Stage::Allowed | Stage::Denied) {
                e.stage = Stage::Expired;
                e.held = None;
            }
        }
    }

    // ── challenges ──

    /// A challenge for a sign-in or a step-up: its id (hex) and its bytes.
    pub fn challenge(&mut self, purpose: Purpose, now: Instant) -> (String, [u8; 32]) {
        self.sweep(now);
        if self.challenges.len() >= CHALLENGES_MAX {
            let oldest = self.challenges.iter().min_by_key(|(_, c)| c.until).map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.challenges.remove(&k);
            }
        }
        let (id, key) = issue();
        let bytes = random32();
        self.challenges.insert(key, Challenge { bytes, purpose, until: now + CHALLENGE_TTL });
        (id, bytes)
    }

    /// Take a challenge for `purpose`: gone whatever the verification that
    /// follows decides, so no challenge is ever verified twice.
    pub fn take_challenge(&mut self, id: &str, purpose: &Purpose, now: Instant) -> Option<[u8; 32]> {
        self.sweep(now);
        let key = key_of(id)?;
        let c = self.challenges.remove(&key)?;
        (c.purpose == *purpose).then_some(c.bytes)
    }

    pub fn may_try(&mut self, now: Instant) -> Result<(), &'static str> {
        self.sweep(now);
        if self.fails.len() >= FAILS_MAX {
            return Err(ERR_TOO_MANY_FAILS);
        }
        Ok(())
    }

    pub fn failed(&mut self, now: Instant) {
        self.fails.push(now);
    }

    // ── enrollment ──

    /// A new enrollment link's secret; any earlier one is voided.
    pub fn enroll(&mut self, now: Instant) -> (String, String) {
        let (secret, key) = issue();
        let id = hex(&random32()[..8]);
        self.enrollment = Some(Enrollment { id: id.clone(), secret: key, claim: None, stage: Stage::Issued, code: None, challenge: None, held: None, until: now + ENROLL_TTL });
        (id, secret)
    }

    /// The enrollment, as the console sees it.
    pub fn enrollment(&mut self, now: Instant) -> Option<&Enrollment> {
        self.sweep(now);
        self.enrollment.as_ref()
    }

    /// A browser opened the link: on the right secret, the claim token, the
    /// comparison code and the registration challenge. A wrong secret
    /// changes nothing: guessing 256 bits is not an attack worth a lockout
    /// that a stranger could trigger.
    pub fn claim(&mut self, secret: &str, now: Instant) -> Result<(String, String, [u8; 32]), &'static str> {
        self.sweep(now);
        let e = self.enrollment.as_mut().filter(|e| e.stage == Stage::Issued).ok_or(ERR_NO_ENROLLMENT)?;
        if key_of(secret) != Some(e.secret) {
            return Err(ERR_NO_ENROLLMENT);
        }
        let (claim, key) = issue();
        let code = six_digits();
        let ch = random32();
        e.claim = Some(key);
        e.stage = Stage::Claimed;
        e.code = Some(code.clone());
        e.challenge = Some(ch);
        e.until = now + ENROLL_TTL;
        Ok((claim, code, ch))
    }

    fn claimed(&mut self, claim: &str, now: Instant) -> Result<&mut Enrollment, &'static str> {
        self.sweep(now);
        let key = key_of(claim).ok_or(ERR_NO_ENROLLMENT)?;
        self.enrollment.as_mut().filter(|e| e.claim == Some(key)).ok_or(ERR_NO_ENROLLMENT)
    }

    /// The registration challenge for the claim, taken: one attestation per
    /// enrollment, verified or not.
    pub fn take_enroll_challenge(&mut self, claim: &str, now: Instant) -> Result<[u8; 32], &'static str> {
        let e = self.claimed(claim, now)?;
        if e.stage != Stage::Claimed {
            return Err(ERR_NO_ENROLLMENT);
        }
        let ch = e.challenge.take().ok_or(ERR_NO_ENROLLMENT)?;
        Ok(ch)
    }

    /// The verified passkey, held until the console decides. An attestation
    /// that did not verify ends the enrollment ([`Web::spoil`]).
    pub fn hold(&mut self, claim: &str, held: Held, now: Instant) -> Result<(), &'static str> {
        let e = self.claimed(claim, now)?;
        if e.stage != Stage::Claimed {
            return Err(ERR_NO_ENROLLMENT);
        }
        e.held = Some(held);
        e.stage = Stage::Pending;
        Ok(())
    }

    pub fn spoil(&mut self, claim: &str, now: Instant) {
        if let Ok(e) = self.claimed(claim, now) {
            e.stage = Stage::Denied;
            e.held = None;
        }
    }

    /// The browser's poll: the stage its claim is at.
    pub fn stage(&mut self, claim: &str, now: Instant) -> Result<Stage, &'static str> {
        Ok(self.claimed(claim, now)?.stage.clone())
    }

    /// The console's Allow or Deny, for the enrollment it was shown (by id,
    /// so a decision cannot land on a newer enrollment it never saw). Allow
    /// hands back what to write.
    pub fn decide(&mut self, id: &str, allow: bool, now: Instant) -> Result<Option<Held>, &'static str> {
        self.sweep(now);
        let e = self.enrollment.as_mut().filter(|e| e.id == id && e.stage == Stage::Pending).ok_or(ERR_NO_ENROLLMENT)?;
        if allow {
            e.stage = Stage::Allowed;
            Ok(e.held.take())
        } else {
            e.stage = Stage::Denied;
            e.held = None;
            Ok(None)
        }
    }

    pub fn cancel_enrollment(&mut self) {
        self.enrollment = None;
    }

    // ── sessions ──

    pub fn sign_in(&mut self, passkey: &str, now: Instant) -> SignedIn {
        self.sweep(now);
        if self.sessions.len() >= SESSIONS_MAX {
            let oldest = self.sessions.iter().min_by_key(|(_, s)| s.seen).map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.sessions.remove(&k);
            }
        }
        let (cookie, key) = issue();
        let token = hex(&random32());
        let id = hex(&random32()[..8]);
        self.sessions.insert(key, Session { id: id.clone(), passkey: passkey.into(), token: token.clone(), started: now, seen: now, stepup_until: None });
        SignedIn { cookie, token, id }
    }

    /// The live session a cookie names, touched.
    pub fn session(&mut self, cookie: &str, now: Instant) -> Option<&Session> {
        self.sweep(now);
        let s = self.sessions.get_mut(&key_of(cookie)?)?;
        s.seen = now;
        Some(s)
    }

    /// A session's key, for a step-up challenge's purpose.
    pub fn session_key(&mut self, cookie: &str, now: Instant) -> Option<[u8; 32]> {
        let key = key_of(cookie)?;
        self.session(cookie, now)?;
        Some(key)
    }

    /// By the session's own id (what a socket keeps), touched: still live?
    pub fn touch_id(&mut self, id: &str, now: Instant) -> Option<&Session> {
        self.sweep(now);
        let s = self.sessions.values_mut().find(|s| s.id == id)?;
        s.seen = now;
        Some(s)
    }

    /// Without touching it: for the socket's periodic check.
    pub fn peek_id(&mut self, id: &str, now: Instant) -> Option<&Session> {
        self.sweep(now);
        self.sessions.values().find(|s| s.id == id)
    }

    pub fn step_up(&mut self, key: &[u8; 32], now: Instant) -> Option<Instant> {
        self.sweep(now);
        let s = self.sessions.get_mut(key)?;
        let until = now + STEPUP_FOR;
        s.stepup_until = Some(until);
        s.seen = now;
        Some(until)
    }

    pub fn sign_out(&mut self, cookie: &str) {
        if let Some(k) = key_of(cookie) {
            self.sessions.remove(&k);
        }
    }

    /// End every session of a removed passkey; all of them for `None`.
    pub fn end_sessions(&mut self, passkey: Option<&str>) -> usize {
        let before = self.sessions.len();
        self.sessions.retain(|_, s| passkey.is_some_and(|p| s.passkey != p));
        before - self.sessions.len()
    }

    pub fn sessions(&mut self, now: Instant) -> Vec<&Session> {
        self.sweep(now);
        let mut v: Vec<&Session> = self.sessions.values().collect();
        v.sort_by_key(|s| s.started);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held() -> Held {
        Held { credential: vec![1], cose: vec![2], sign_count: 0, name: "Mini".into() }
    }

    #[test]
    fn a_session_lives_twelve_hours_at_most_and_one_idle() {
        let mut w = Web::default();
        let t = Instant::now();
        let s = w.sign_in("pk1", t);
        assert!(w.session(&s.cookie, t + Duration::from_secs(3500)).is_some());
        assert!(w.session(&s.cookie, t + Duration::from_secs(7000)).is_some(), "touched, so still live");
        assert!(w.session(&s.cookie, t + Duration::from_secs(7000 + 3601)).is_none(), "an hour idle ends it");
        let s = w.sign_in("pk1", t);
        let mut at = t;
        while at < t + SESSION_ABSOLUTE - Duration::from_secs(1800) {
            at += Duration::from_secs(1800);
            assert!(w.session(&s.cookie, at).is_some());
        }
        assert!(w.session(&s.cookie, t + SESSION_ABSOLUTE).is_none(), "twelve hours end it however busy");
        assert!(w.session("00", t).is_none(), "not a cookie");
        assert!(w.session(&"0".repeat(64), t).is_none());
    }

    #[test]
    fn a_challenge_is_used_once_and_for_its_purpose() {
        let mut w = Web::default();
        let t = Instant::now();
        let (id, bytes) = w.challenge(Purpose::SignIn, t);
        assert_eq!(w.take_challenge(&id, &Purpose::SignIn, t), Some(bytes));
        assert_eq!(w.take_challenge(&id, &Purpose::SignIn, t), None, "once");
        let (id, _) = w.challenge(Purpose::StepUp([1; 32]), t);
        assert_eq!(w.take_challenge(&id, &Purpose::SignIn, t), None, "a step-up's is no sign-in's");
        assert_eq!(w.take_challenge(&id, &Purpose::StepUp([1; 32]), t), None, "and the wrong try spent it");
        let (id, _) = w.challenge(Purpose::SignIn, t);
        assert_eq!(w.take_challenge(&id, &Purpose::SignIn, t + CHALLENGE_TTL), None, "expired");
        for _ in 0..CHALLENGES_MAX * 3 {
            w.challenge(Purpose::SignIn, t);
        }
        assert!(w.challenges.len() <= CHALLENGES_MAX);
    }

    #[test]
    fn step_up_holds_five_minutes_on_its_own_session() {
        let mut w = Web::default();
        let t = Instant::now();
        let a = w.sign_in("pk1", t);
        let b = w.sign_in("pk1", t);
        let ka = w.session_key(&a.cookie, t).unwrap();
        w.step_up(&ka, t).unwrap();
        assert!(w.session(&a.cookie, t + Duration::from_secs(299)).unwrap().stepped_up(t + Duration::from_secs(299)));
        assert!(!w.session(&a.cookie, t + STEPUP_FOR).unwrap().stepped_up(t + STEPUP_FOR));
        assert!(!w.session(&b.cookie, t).unwrap().stepped_up(t), "the other session is not stepped up");
    }

    #[test]
    fn enrollment_needs_the_link_and_then_the_consoles_allow() {
        let mut w = Web::default();
        let t = Instant::now();
        let (id, secret) = w.enroll(t);
        assert!(w.claim(&"0".repeat(64), t).is_err(), "a wrong secret");
        let (claim, code, _) = w.claim(&secret, t).unwrap();
        assert_eq!(code.len(), 6);
        assert!(w.claim(&secret, t).is_err(), "one claim");
        assert_eq!(w.stage(&claim, t), Ok(Stage::Claimed));
        assert_eq!(w.enrollment(t).unwrap().code.as_deref(), Some(code.as_str()), "the console sees the same code");
        w.take_enroll_challenge(&claim, t).unwrap();
        assert!(w.take_enroll_challenge(&claim, t).is_err(), "one attestation");
        assert!(w.decide(&id, true, t).is_err(), "nothing to allow before it verified");
        w.hold(&claim, held(), t).unwrap();
        assert_eq!(w.stage(&claim, t), Ok(Stage::Pending));
        assert!(w.decide("other", true, t).is_err(), "a decision names the enrollment it saw");
        assert_eq!(w.decide(&id, true, t), Ok(Some(held())));
        assert_eq!(w.stage(&claim, t), Ok(Stage::Allowed));
        assert!(w.decide(&id, true, t).is_err(), "decided once");
    }

    #[test]
    fn enrollment_denied_expired_or_replaced_writes_nothing() {
        let mut w = Web::default();
        let t = Instant::now();
        let (id, secret) = w.enroll(t);
        let (claim, _, _) = w.claim(&secret, t).unwrap();
        w.take_enroll_challenge(&claim, t).unwrap();
        w.hold(&claim, held(), t).unwrap();
        assert_eq!(w.decide(&id, false, t), Ok(None));
        assert_eq!(w.stage(&claim, t), Ok(Stage::Denied));

        let (_, secret) = w.enroll(t);
        assert!(w.claim(&secret, t + ENROLL_TTL).is_err(), "a link unclaimed past its window");

        let (id, secret) = w.enroll(t);
        let (claim, _, _) = w.claim(&secret, t).unwrap();
        w.take_enroll_challenge(&claim, t).unwrap();
        w.hold(&claim, held(), t).unwrap();
        assert_eq!(w.stage(&claim, t + ENROLL_TTL), Ok(Stage::Expired), "an undecided one expires");
        assert!(w.decide(&id, true, t + ENROLL_TTL).is_err());

        let (_, old) = w.enroll(t);
        let _ = w.enroll(t);
        assert!(w.claim(&old, t).is_err(), "a new link voids the old one");
    }

    #[test]
    fn removing_a_passkey_ends_its_sessions_and_failures_lock_briefly() {
        let mut w = Web::default();
        let t = Instant::now();
        let a = w.sign_in("pk1", t);
        let b = w.sign_in("pk2", t);
        assert_eq!(w.end_sessions(Some("pk1")), 1);
        assert!(w.session(&a.cookie, t).is_none());
        assert!(w.session(&b.cookie, t).is_some());
        assert_eq!(w.end_sessions(None), 1);
        for _ in 0..FAILS_MAX {
            assert!(w.may_try(t).is_ok());
            w.failed(t);
        }
        assert_eq!(w.may_try(t), Err(ERR_TOO_MANY_FAILS));
        assert!(w.may_try(t + FAIL_WINDOW).is_ok());
        for _ in 0..SESSIONS_MAX + 4 {
            w.sign_in("pk", t);
        }
        assert_eq!(w.sessions(t).len(), SESSIONS_MAX);
    }
}
