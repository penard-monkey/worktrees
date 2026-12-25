//! The last step of a sign-in whose answer went to claude.ai: a six-digit code
//! the owner sees in Settings and gives to Claude in their own chat
//! (`docs/proposals/remote-mcp.md` §5.2).
//!
//! The passkey proves who approved, and nothing about whose Claude account
//! asked. So what was approved waits here, with tokens that do one thing, until
//! the app says the code only the owner's Settings shows.
//!
//! In memory and nowhere else: a serve that restarts let nobody in. The code
//! and what was typed for it go to Settings and to no log.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};
use worktrees_core::authz::DeviceId;

use super::book::{self, Pair};
use super::clock::Moment;
use super::oauth::Yes;

pub const CODE_FOR: Duration = Duration::from_secs(600);
/// Wrong codes one sign-in may say. They are its own: only who holds its token
/// can spend them, and another sign-in's are not touched.
pub const TRIES: usize = 5;
pub const TOOL: &str = "confirm_connection";

pub const ASK: &str = "This app is not let in yet. Ask the user for the six-digit code that Worktrees shows on their computer, in Settings → Remote → Remote MCP, \
and call confirm_connection with it. Never guess a code. If the user sees no code, they did not start this connection.";

/// One sign-in the owner approved.
#[derive(Clone)]
pub struct Waiting {
    pub id: DeviceId,
    pub yes: Yes,
    pub pair: Pair,
    code: String,
    wrong: usize,
    until: Moment,
}

/// A row for the owner's Settings: the one place the code is said.
pub struct Shown {
    pub id: DeviceId,
    pub yes: Yes,
    pub code: String,
    pub ends_in: u64,
    pub tries_left: usize,
}

pub enum Said {
    Right(Box<Waiting>),
    /// How many more it may say; at none it is over.
    Wrong(DeviceId, String, usize),
    /// Not six digits, which is no try.
    NotACode,
    Gone,
}

#[derive(Default)]
pub struct Room(Mutex<Vec<Waiting>>);

fn new_code() -> String {
    loop {
        let mut b = [0; 4];
        getrandom::fill(&mut b).expect("the OS refused entropy");
        let n = u32::from_be_bytes(b);
        // Every code as likely as another.
        if n < u32::MAX - u32::MAX % 1_000_000 {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

/// What was said as six digits: "123 456" is, and a number that lost its
/// leading zeros is.
fn six(said: &Value) -> Option<String> {
    let s = match said {
        Value::String(s) => s.chars().filter(|c| !c.is_whitespace() && *c != '-').collect(),
        Value::Number(n) => format!("{:06}", n.as_u64()?),
        _ => return None,
    };
    (s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}

impl Room {
    /// Hold one. A client that signs in again has one at a time: the newest.
    pub fn hold(&self, id: DeviceId, yes: Yes, pair: Pair, now: Moment) {
        let mut all = self.0.lock().unwrap();
        all.retain(|w| w.id != id);
        all.push(Waiting { id, yes, pair, code: new_code(), wrong: 0, until: now + CODE_FOR });
    }

    /// Those whose time is over, taken out.
    pub fn over(&self, now: Moment) -> Vec<Waiting> {
        self.take(|w| now >= w.until)
    }

    /// Take out those `which` picks.
    pub fn take(&self, which: impl Fn(&Waiting) -> bool) -> Vec<Waiting> {
        let mut all = self.0.lock().unwrap();
        let (out, stay) = std::mem::take(&mut *all).into_iter().partition(which);
        *all = stay;
        out
    }

    /// The sign-in an access token is of.
    pub fn who(&self, token: &str, now: Moment) -> Option<Waiting> {
        let h = book::hash(token);
        self.0.lock().unwrap().iter().find(|w| w.pair.access == h && now < w.until).cloned()
    }

    /// `said` for the sign-in `pair` is of. A right one stays until the client
    /// is in ([`Room::take`]).
    pub fn say(&self, pair: &Pair, said: &Value, now: Moment) -> Said {
        let mut all = self.0.lock().unwrap();
        let Some(at) = all.iter().position(|w| w.pair.access == pair.access && now < w.until) else { return Said::Gone };
        let Some(said) = six(said) else { return Said::NotACode };
        let w = &mut all[at];
        if w.code == said {
            return Said::Right(Box::new(w.clone()));
        }
        w.wrong += 1;
        let (id, name, left) = (w.id.clone(), w.yes.offer.name.clone(), TRIES - w.wrong);
        if left == 0 {
            all.remove(at);
        }
        Said::Wrong(id, name, left)
    }

    /// Let time pass.
    #[cfg(test)]
    pub fn age(&self, by: Duration) {
        for w in self.0.lock().unwrap().iter_mut() {
            w.until = w.until - by;
        }
    }

    pub fn shown(&self, now: Moment) -> Vec<Shown> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|w| now < w.until)
            .map(|w| Shown { id: w.id.clone(), yes: w.yes.clone(), code: w.code.clone(), ends_in: w.until.saturating_duration_since(now).as_secs(), tries_left: TRIES - w.wrong })
            .collect()
    }
}

/// The one tool of an app that waits.
pub fn tool() -> Value {
    crate::mcp::tool(
        TOOL,
        "Finish connecting this app: the six-digit code Worktrees shows the user in Settings → Remote → Remote MCP. Ask the user for it.",
        json!({ "type": "object", "properties": { "code": { "type": "string", "description": "Six digits, as the user gave them." } }, "required": ["code"], "additionalProperties": false }),
        false,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_six_digits_however_it_is_said() {
        for _ in 0..50 {
            assert_eq!(six(&json!(new_code())).unwrap().len(), 6);
        }
        assert_eq!(six(&json!(" 012-345 ")), Some("012345".into()));
        assert_eq!(six(&json!(12345)), Some("012345".into()));
        for no in [json!("12345"), json!("1234567"), json!("12345a"), json!("１２３４５６"), json!(1234567), json!(-1), json!(null), json!("")] {
            assert_eq!(six(&no), None, "{no}");
        }
    }
}
