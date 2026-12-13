//! Waiting on a place — the ONE derivation MCP `wait` and `worktrees wait`
//! share.
//!
//! **Idle** is [`activity`]'s answer for every harness, sampled until it
//! [`settled`]; **message** is the caller's unread mail in the message log
//! ([`messages`]), optionally from one sender. The MCP tool caps a call at two
//! minutes and holds its server's only stdio loop while it waits, because an
//! MCP client times tool calls out. The CLI has neither limit: with no
//! `--timeout` it waits until the condition holds, which is what a Claude
//! orchestrator runs in a background shell for a Codex, pi or kimi lane — the
//! shell exits when the lane reports or goes idle, and its exit wakes Claude.
//! Claude lanes have `notify_when_idle` instead.
//!
//! The CLI prints ONE line and never a word of a message: like the lane-notice
//! hook, it says the count and the senders, and `messages` is where the text is
//! read (and marked read). It marks nothing read.

use std::path::Path;

use crate::activity::{self, Activity, State};
use crate::messages::{self, Message};
use crate::project::Project;
use crate::reach::{self, Reach, Target};
use crate::registry::Registry;

/// How often a wait looks. A message check is one `read_dir`; an idle check is
/// a probe scan plus a `list-panes` (and a capture while codex is mid-turn).
pub const MSG_STEP_MS: u64 = 1000;
pub const IDLE_STEP_MS: u64 = 2000;

/// `worktrees wait`: the timeout passed first. EX_TEMPFAIL, as
/// `worktrees run --timeout` exits ("try again later").
pub const EXIT_TIMEOUT: i32 = crate::slots::EXIT_TIMEOUT;
/// `worktrees wait`: refused — a usage error, an unknown place, a place out of
/// reach, or the caller's own place.
pub const EXIT_REFUSED: i32 = 2;

pub const USAGE: &str = "usage: worktrees wait <slug> [--until idle|message] [--timeout <secs>]";

/// Poll `check` every `step_ms` until it answers or `timeout_ms` has passed —
/// a wait's loop, with the clock and the sleep injected so a test runs it on
/// virtual time. Always checks at least once, so a timeout of 0 is a look.
/// `stop` is asked after every sleep: a cancelled call gives up at the next
/// step rather than at its deadline.
pub fn poll_until<T>(
    timeout_ms: u64,
    step_ms: u64,
    now_ms: impl Fn() -> u64,
    mut sleep_ms: impl FnMut(u64),
    stop: impl Fn() -> bool,
    mut check: impl FnMut() -> Option<T>,
) -> Option<T> {
    let start = now_ms();
    loop {
        if let Some(v) = check() {
            return Some(v);
        }
        let elapsed = now_ms().saturating_sub(start);
        if elapsed >= timeout_ms {
            return None;
        }
        sleep_ms(step_ms.min(timeout_ms - elapsed).max(1));
        if stop() {
            return None;
        }
    }
}

/// Whether a wait for idle may answer on `cur`, given the sample before it.
/// Claude's and Codex's non-busy states are recorded facts and one sample is
/// enough. pi's can be a moment between writes: before the opener is
/// submitted a fresh lane's screen shows no status yet, and a steering message
/// lands as its own user entry ~2ms after the reply it follows — so a pi
/// reading counts only when the sample before it was non-busy pi as well.
/// Something nobody reports on (`unknown`) never ends a wait.
pub fn settled(prev: Option<&Activity>, cur: &Activity) -> bool {
    if cur.state == State::Busy || cur.state == State::Unknown {
        return false;
    }
    if cur.provider != Some(crate::provider::PI.id) {
        return true;
    }
    prev.is_some_and(|p| p.provider == cur.provider && p.state != State::Busy)
}

/// The rule half of an idle wait: each sample in turn, the one before it
/// remembered, answered once [`settled`] says so.
pub struct Settle {
    prev: Option<Activity>,
    last: Activity,
}

impl Default for Settle {
    fn default() -> Settle {
        Settle { prev: None, last: Activity::none() }
    }
}

impl Settle {
    /// Take one sample; its activity once it has settled.
    pub fn take(&mut self, cur: Activity) -> Option<Activity> {
        let done = settled(self.prev.as_ref(), &cur);
        self.prev = Some(cur.clone());
        self.last = cur;
        done.then(|| self.last.clone())
    }

    /// The newest sample (what a timeout reports).
    pub fn last(&self) -> &Activity {
        &self.last
    }
}

/// A wait for one place's agent to stop working: one sample of the activity
/// derivation per [`Idle::check`].
pub struct Idle<'a> {
    project: &'a Project,
    slug: String,
    path: String,
    settle: Settle,
}

impl<'a> Idle<'a> {
    pub fn new(project: &'a Project, slug: &str) -> Idle<'a> {
        Idle { project, slug: slug.to_string(), path: project.place_dir(slug), settle: Settle::default() }
    }

    /// Sample the place now; its activity once it has settled.
    pub fn check(&mut self) -> Option<Activity> {
        self.settle.take(activity::place_activity(self.project, &self.slug, &self.path))
    }

    /// The newest sample (what a timeout reports).
    pub fn last(&self) -> &Activity {
        self.settle.last()
    }
}

/// A wait for mail: `me`'s unread messages in the log at `dir`, from `from`
/// only when given; `None` while there are none. Marks nothing read.
pub fn mail(dir: &Path, me: &str, from: Option<&str>) -> Option<Vec<Message>> {
    let un = messages::unread(dir, me, from, messages::now_ms());
    (!un.is_empty()).then_some(un)
}

/// The sender a message wait filters on, from the `slug` the caller gave
/// (empty: any sender). It is what a message's `from` CARRIES: a bare slug for
/// a place of this project, `<name>:<slug>` for another project's. A FOREIGN
/// filter is matched literally, never resolved through reach: mail that has
/// already landed stays waitable even if reach was turned off since, and
/// reading one's own log needs no reach at all. A self-qualified
/// `<my name>:<slug>` is the bare slug.
pub fn sender_filter(here: &Project, reach: &Reach, registry: &Registry, raw: &str) -> Result<Option<String>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let places = here.place_index();
    let local = |s: &str| places.iter().any(|p| p.slug == s);
    match raw.split_once(':') {
        _ if local(raw) => Ok(Some(raw.to_string())),
        Some((n, s)) if Some(n) == reach.my_name() && local(s) => Ok(Some(s.to_string())),
        Some((n, s)) if !n.is_empty() && !s.is_empty() => crate::argv::safe_arg(raw, "slug").map(Some),
        _ => match reach::target(here, reach, registry, raw)? {
            Target::Local(s) => Ok(Some(s)),
            Target::Foreign { name, place, .. } => Err(format!("{name}:{} is in another project; this tool works on this project's places only", place.slug)),
        },
    }
}

// ── `worktrees wait` ────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    Idle,
    Message,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitArgs {
    /// The place to watch (idle), or the only sender to wait for (message).
    pub slug: Option<String>,
    pub until: Until,
    /// Seconds; `None` waits until the condition holds.
    pub timeout: Option<u64>,
}

/// `<slug> [--until idle|message] [--timeout <secs>]`, in any order, with `--`
/// ending the flags. `--until` defaults to idle, which needs a slug.
pub fn parse(args: &[String]) -> Result<WaitArgs, String> {
    let (opts, after) = crate::argv::split_options(args);
    let mut pos: Vec<String> = Vec::new();
    let mut until = Until::Idle;
    let mut timeout = None;
    let mut i = 0;
    while i < opts.len() {
        let a = opts[i].as_str();
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (a, None),
        };
        let take = |i: &mut usize| -> Result<String, String> {
            match &inline {
                Some(v) => Ok(v.clone()),
                None => {
                    *i += 1;
                    opts.get(*i).cloned().ok_or_else(|| format!("{flag} needs a value"))
                }
            }
        };
        match flag {
            "--until" => {
                until = match take(&mut i)?.as_str() {
                    "idle" => Until::Idle,
                    "message" => Until::Message,
                    v => return Err(format!("--until is idle or message, not {v:?}")),
                }
            }
            "--timeout" => {
                let v = take(&mut i)?;
                timeout = Some(v.parse::<u64>().map_err(|_| format!("--timeout takes whole seconds, not {v:?}"))?);
            }
            _ if a.starts_with('-') => return Err(format!("unknown flag {a}")),
            _ => pos.push(a.to_string()),
        }
        i += 1;
    }
    pos.extend(after.iter().cloned());
    if pos.len() > 1 {
        return Err(format!("one place at a time, not {}", pos.len()));
    }
    let slug = pos.pop().filter(|s| !s.trim().is_empty());
    if until == Until::Idle && slug.is_none() {
        return Err("which place? `--until idle` needs a <slug>".into());
    }
    Ok(WaitArgs { slug, until, timeout })
}

/// How a wait ended: the one line it prints, and its exit status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Met(String),
    Timeout(String),
    Refused(String),
}

impl Outcome {
    pub fn code(&self) -> i32 {
        match self {
            Outcome::Met(_) => 0,
            Outcome::Timeout(_) => EXIT_TIMEOUT,
            Outcome::Refused(_) => EXIT_REFUSED,
        }
    }
}

/// The line for an idle wait that ended on `act`.
pub fn idle_line(addr: &str, act: &Activity, waited: u64) -> String {
    let by = act.provider.map(|p| format!(" ({p})")).unwrap_or_default();
    match act.state {
        State::None => format!("{addr}: no agent running (after {waited}s)"),
        State::Waiting => format!(
            "{addr}: waiting{by} — stopped on an approval, a question or a trust prompt (after {waited}s); place_status {addr} says which"
        ),
        _ => match act.reason.as_deref().and_then(|r| r.strip_prefix("failed: ")) {
            Some(why) => format!("{addr}: idle{by}, but its last turn failed, so it did not do the work (after {waited}s): {why}"),
            None => format!("{addr}: idle{by} (after {waited}s)"),
        },
    }
}

/// The line for a message wait that found `msgs` for `me`. Counts and
/// senders only, never a word of a message.
pub fn mail_line(me: &str, msgs: &[Message], waited: u64) -> String {
    let n = msgs.len();
    let who = messages::senders_named(&msgs.iter().map(|m| m.from.clone()).collect::<Vec<_>>());
    let what = if n == 1 { "1 unread message".to_string() } else { format!("{n} unread messages") };
    let them = if n == 1 { "it" } else { "them" };
    format!("message: {what} for {me} from {who} (after {waited}s); call messages to read {them}")
}

/// The CLI's reach: the user's level, narrowed by the launch cap of the place
/// `here` lies in (a scoped device's lane reaches no other project). A
/// profile's `--cross-project` narrows its MCP server only; it has no CLI.
pub fn cli_reach(project: &Project, here: &Path, registry: Registry) -> Reach {
    let launch = project
        .place_containing(here)
        .ok()
        .and_then(|p| crate::store::read_lenient(&project.main_root).places.get(&p.slug)?.launched_by.clone())
        .and_then(|l| l.cap());
    Reach::new(reach::Inputs { main_root: &project.main_root, user: reach::user_level(), flag: None, launch, registry })
}

/// Run one wait from the place `here` lies in, on the real clock.
pub fn run(project: &Project, here: &Path, reach: &Reach, registry: &Registry, w: &WaitArgs) -> Outcome {
    let t0 = std::time::Instant::now();
    let now_ms = move || t0.elapsed().as_millis() as u64;
    let sleep = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
    let limit_ms = w.timeout.map_or(u64::MAX, |s| s.saturating_mul(1000));
    let slug = w.slug.as_deref().unwrap_or("");
    match w.until {
        Until::Idle => {
            let (target, foreign) = match reach::target(project, reach, registry, slug) {
                Ok(Target::Local(s)) => (s, None),
                Ok(Target::Foreign { project: fp, name, place }) => (place.slug.clone(), Some((fp, format!("{name}:{}", place.slug)))),
                Err(e) => return Outcome::Refused(e),
            };
            if foreign.is_none() && project.place_containing(here).is_ok_and(|me| me.slug == target) {
                return Outcome::Refused(format!(
                    "{target} is your own place: wait on another place's agent, or use --until message"
                ));
            }
            let (watched, addr) = match &foreign {
                Some((fp, a)) => (fp, a.clone()),
                None => (project, target.clone()),
            };
            let mut idle = Idle::new(watched, &target);
            let got = poll_until(limit_ms, IDLE_STEP_MS, now_ms, sleep, || false, || idle.check());
            let waited = t0.elapsed().as_secs();
            match got {
                Some(act) => Outcome::Met(idle_line(&addr, &act, waited)),
                None => Outcome::Timeout(format!("timeout: {addr} still {} after {waited}s", state_word(idle.last().state))),
            }
        }
        Until::Message => {
            let me = match project.place_containing(here) {
                Ok(p) => p.slug,
                Err(e) => return Outcome::Refused(e),
            };
            let from = match sender_filter(project, reach, registry, slug) {
                Ok(f) => f,
                Err(e) => return Outcome::Refused(e),
            };
            let dir = messages::dir(Path::new(&project.git_common));
            let got = poll_until(limit_ms, MSG_STEP_MS, now_ms, sleep, || false, || mail(&dir, &me, from.as_deref()));
            let waited = t0.elapsed().as_secs();
            match got {
                Some(msgs) => Outcome::Met(mail_line(&me, &msgs, waited)),
                None => {
                    let who = from.map(|f| format!(" from {}", messages::shown_sender(&f))).unwrap_or_default();
                    Outcome::Timeout(format!("timeout: no unread message for {me}{who} after {waited}s"))
                }
            }
        }
    }
}

fn state_word(s: State) -> &'static str {
    match s {
        State::Busy => "busy",
        State::Waiting => "waiting",
        State::Idle => "idle",
        State::None => "without an agent",
        State::Unknown => "running something no agent reports on",
    }
}

/// `worktrees wait`: one line on stdout for a met condition or a timeout, on
/// stderr for a refusal; exit 0, [`EXIT_TIMEOUT`] or [`EXIT_REFUSED`].
pub fn cmd_wait(project: &Project, args: &[String]) -> i32 {
    let w = match parse(args) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{}", crate::render::error_line(&format!("wait: {e}")));
            eprintln!("{USAGE}");
            return EXIT_REFUSED;
        }
    };
    let here = std::env::current_dir().unwrap_or_else(|_| Path::new(&project.main_root).to_path_buf());
    let registry = crate::registry::read_lenient();
    let reach = cli_reach(project, &here, registry.clone());
    let out = run(project, &here, &reach, &registry, &w);
    match &out {
        Outcome::Met(l) | Outcome::Timeout(l) => println!("{l}"),
        Outcome::Refused(e) => eprintln!("{}", crate::render::error_line(&format!("wait: {e}"))),
    }
    out.code()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn act(provider: &'static str, state: State) -> Activity {
        Activity { provider: Some(provider), state, last_done: None, session: None, reason: None }
    }

    #[test]
    fn settled_takes_one_sample_but_pis_needs_two() {
        assert!(settled(None, &act("claude", State::Idle)));
        assert!(settled(None, &act("codex", State::Waiting)));
        assert!(!settled(None, &act("claude", State::Busy)));
        assert!(!settled(None, &act("pi", State::Idle)), "one pi sample is not enough");
        assert!(!settled(Some(&act("pi", State::Busy)), &act("pi", State::Idle)));
        assert!(settled(Some(&act("pi", State::Idle)), &act("pi", State::Idle)));
        assert!(settled(Some(&act("pi", State::Idle)), &act("pi", State::Waiting)), "a trust modal twice is waiting");
        assert!(!settled(Some(&act("pi", State::Idle)), &act("pi", State::Busy)));
        assert!(settled(None, &Activity::none()), "nothing running ends the wait");
        assert!(!settled(None, &Activity::unknown("repo-feat", "node")), "something nobody reports on does not");
        assert!(!settled(Some(&Activity::unknown("repo-feat", "node")), &Activity::unknown("repo-feat", "node")));
    }

    /// The idle wait keeps its previous sample, so a pi lane needs two
    /// non-busy samples in a row and a busy one in between starts over.
    #[test]
    fn the_idle_wait_carries_the_sample_before() {
        let mut w = Settle::default();
        assert_eq!(w.last().state, State::None);
        assert_eq!(w.take(act("pi", State::Idle)), None);
        assert_eq!(w.take(act("pi", State::Busy)), None);
        assert_eq!(w.take(act("pi", State::Idle)), None, "the busy sample reset it");
        assert_eq!(w.take(act("pi", State::Idle)).map(|a| a.state), Some(State::Idle));
        assert_eq!(w.last().state, State::Idle);
        let mut c = Settle::default();
        assert_eq!(c.take(act("codex", State::Busy)), None);
        assert_eq!(c.last().state, State::Busy, "a timeout reports the newest sample");
        assert!(c.take(act("codex", State::Idle)).is_some());
    }

    #[test]
    fn a_zero_timeout_is_one_look_and_no_timeout_waits_until_the_condition() {
        let _: Option<()> = poll_until(0, 1000, || 0, |_| panic!("a zero timeout must not sleep"), || false, || None);
        let clock = std::cell::Cell::new(0u64);
        let mut looks = 0;
        let got = poll_until(u64::MAX, 2000, || clock.get(), |ms| clock.set(clock.get() + ms), || false, || {
            looks += 1;
            (clock.get() >= 3_600_000).then_some(())
        });
        assert_eq!(got, Some(()), "no timeout outlasts an hour");
        assert_eq!(looks, 1801);
        let clock = std::cell::Cell::new(0u64);
        let got: Option<()> = poll_until(5000, 2000, || clock.get(), |ms| clock.set(clock.get() + ms), || false, || None);
        assert_eq!((got, clock.get()), (None, 5000), "the last sleep is cut to the deadline");
    }

    #[test]
    fn the_mail_wait_answers_unread_mail_only_and_marks_nothing_read() {
        let dir = std::env::temp_dir().join(format!("wt-waitfor-mail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(mail(&dir, "(main)", None).is_none(), "no log is no mail");
        let now = messages::now_ms();
        let a = messages::post(&dir, "lane-a", "(main)", "done: green", None, None, now).unwrap();
        messages::post(&dir, "lane-b", "other", "not for main", None, None, now + 1).unwrap();
        assert_eq!(mail(&dir, "(main)", None).map(|m| m.len()), Some(1));
        assert!(mail(&dir, "(main)", Some("lane-b")).is_none(), "the sender filter");
        assert_eq!(mail(&dir, "(main)", Some("lane-a")).unwrap()[0].id, a.id);
        assert_eq!(mail(&dir, "(main)", None).map(|m| m.len()), Some(1), "a wait marks nothing read");
        messages::ack(&dir, "(main)", std::slice::from_ref(&a.id)).unwrap();
        assert!(mail(&dir, "(main)", None).is_none(), "read mail is no mail");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_args_parse_in_any_order_and_refuse_what_they_cannot_read() {
        assert_eq!(parse(&s(&["lane"])).unwrap(), WaitArgs { slug: Some("lane".into()), until: Until::Idle, timeout: None });
        assert_eq!(
            parse(&s(&["--until", "message", "lane", "--timeout=30"])).unwrap(),
            WaitArgs { slug: Some("lane".into()), until: Until::Message, timeout: Some(30) }
        );
        assert_eq!(parse(&s(&["--until=message"])).unwrap().slug, None, "any sender");
        assert_eq!(parse(&s(&["alpha:lane", "--timeout", "0"])).unwrap().slug.as_deref(), Some("alpha:lane"));
        assert_eq!(parse(&s(&["--", "-odd"])).unwrap().slug.as_deref(), Some("-odd"), "after -- a value is a value");
        for (bad, why) in [
            (&["--until", "idle"][..], "needs a <slug>"),
            (&[][..], "needs a <slug>"),
            (&["a", "b"][..], "one place at a time"),
            (&["lane", "--until", "soon"][..], "idle or message"),
            (&["lane", "--timeout", "-1"][..], "whole seconds"),
            (&["lane", "--timeout", "1.5"][..], "whole seconds"),
            (&["lane", "--timeout"][..], "needs a value"),
            (&["lane", "--follow"][..], "unknown flag"),
        ] {
            let e = parse(&s(bad)).unwrap_err();
            assert!(e.contains(why), "{bad:?}: {e}");
        }
    }

    #[test]
    fn the_lines_say_which_and_carry_no_message_text() {
        assert_eq!(idle_line("lane", &act("codex", State::Idle), 42), "lane: idle (codex) (after 42s)");
        assert_eq!(idle_line("lane", &Activity::none(), 0), "lane: no agent running (after 0s)");
        assert!(idle_line("alpha:lane", &act("pi", State::Waiting), 3).starts_with("alpha:lane: waiting (pi) — stopped on"));
        let failed = Activity { reason: Some("failed: Codex stopped with an error: no such model".into()), ..act("codex", State::Idle) };
        assert!(idle_line("lane", &failed, 2).ends_with("did not do the work (after 2s): Codex stopped with an error: no such model"));
        let m = |from: &str, text: &str| Message { id: "1".into(), from: from.into(), to: "(main)".into(), text: text.into(), created: 0, reply_to: None, via: None, routed: None };
        let one = mail_line("(main)", &[m("lane-a", "SECRET-WORDS")], 9);
        assert_eq!(one, "message: 1 unread message for (main) from lane-a (after 9s); call messages to read it");
        let two = mail_line("(main)", &[m("lane-a", "SECRET"), m("x\ny", "SECRET")], 0);
        assert!(two.contains("2 unread messages for (main) from lane-a, a place") && !two.contains("SECRET"), "{two}");
        assert_eq!((Outcome::Met(String::new()).code(), Outcome::Timeout(String::new()).code(), Outcome::Refused(String::new()).code()), (0, 75, 2));
    }
}
