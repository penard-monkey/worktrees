//! The engine wakes an idle idea conversation that a place has reported to
//! (`feat/idea-lane-reports`, the owner's yes of 2026-12-07). The second
//! named exception beside `workspacewake`, and as narrow:
//!
//! - ONE fixed line ([`line`]): a count and the senders' addresses, never a
//!   word of any message, which stays in the inbox (`ideainbox`) for the
//!   conversation's `messages` tool.
//! - Typed through `agents::send_at`'s own body (`agents::wake_at`): the
//!   conversation's lock, no prompt up, an empty composer, and on that same
//!   fresh capture the turn shown idle (`prompt::turn_shown`).
//! - Only for a live conversation the poll sees idle (not busy, no prompt),
//!   with the Ideas beta on ([`beta_on`]).
//! - Once per batch: a message the conversation was already woken for never
//!   wakes it again. At most one try per conversation per
//!   [`WAKE_GAP_MS`](crate::workspacewake::WAKE_GAP_MS), typed or not.
//! - Only a PLACE's message wakes it ([`wakes_for`]). One from a workspace
//!   chat or another idea conversation waits in the count and rides along
//!   with the next place's wake. The engine never wakes a place, so a chain
//!   of wakes always ends.
//! - Each line typed is an audit record (serve's `Audit::idea_wake`): kind
//!   `idea`, the ids, the count, the line's length and hash. Nothing reaches
//!   a paired device.

use std::collections::{BTreeMap, HashMap, HashSet};

use worktrees_core::ideainbox::{self, IdeaAddress};
use worktrees_core::ideasessions as sessions;
use worktrees_core::messages::{self, Message};
use worktrees_core::workspacechats::Address;

use crate::watch::IdeaSessions;
use crate::workspacewake::WAKE_GAP_MS;
use crate::Ctx;

/// What the poll remembers between ticks, by conversation id. Memory only.
#[derive(Default, Debug)]
pub struct IdeaWakes {
    by_conv: HashMap<String, Seen>,
}

#[derive(Default, Debug)]
struct Seen {
    told: HashSet<String>,
    tried: Option<i64>,
}

/// One line the engine typed, for the host's audit log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdeaWakeNote {
    pub idea: String,
    pub conv: String,
    /// `woke`, or `stopped` when the paste did not finish.
    pub event: &'static str,
    pub count: usize,
    /// The line itself; the audit keeps only its length and hash.
    pub line: String,
}

/// Whether the Ideas beta is on: `beta_ideas` in the app's `ui-state.json`,
/// READ only (the frontend owns that file whole).
pub fn beta_on(config_dir: &std::path::Path) -> bool {
    std::fs::read(config_dir.join("ui-state.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|v| v.get("beta_ideas") == Some(&serde_json::Value::Bool(true)))
}

/// Whether a message from `from` may wake an idea conversation: a place's
/// only. Not a workspace chat's, not an idea conversation's.
pub fn wakes_for(from: &str) -> bool {
    !Address::claims(from) && !IdeaAddress::claims(from) && !crate::workspacewake::idea_sender(from)
}

/// The one line: `[worktrees: 1 new message for this conversation, from
/// jf-site:add-family-md. Read them with the messages tool. The engine typed
/// this line; it needs no reply.]`
pub fn line(count: usize, from: &[String]) -> String {
    crate::workspacewake::line_for("conversation", count, from)
}

/// The poll's part, after the tick has filled `now`: wake each conversation
/// that may be woken, and answer the lines typed.
pub fn tick(ctx: &Ctx, now: &IdeaSessions, w: &mut IdeaWakes, now_ms: i64) -> Vec<IdeaWakeNote> {
    if now.live.is_empty() {
        w.by_conv.clear();
        return Vec::new();
    }
    if !beta_on(&ctx.config_dir) {
        return Vec::new();
    }
    tick_with(ctx, now, w, now_ms, &|idea, conv, line| crate::ideasessions::idea_wake(ctx, idea, conv, line))
}

type Typer<'a> = dyn Fn(&str, &str, String) -> Result<serde_json::Value, String> + 'a;

fn tick_with(ctx: &Ctx, now: &IdeaSessions, w: &mut IdeaWakes, now_ms: i64, typer: &Typer) -> Vec<IdeaWakeNote> {
    let convs: BTreeMap<&String, &str> = now.live.iter().filter_map(|s| Some((s, sessions::conv_of_session(s)?))).collect();
    w.by_conv.retain(|c, _| convs.values().any(|v| v == c));
    let inbox = ideainbox::inbox_path(ctx.workspaces_dir());
    let mut notes = Vec::new();
    for (session, conv) in convs {
        let Some(idea) = now.idea_of.get(session) else { continue };
        let seen = w.by_conv.entry(conv.to_string()).or_default();
        let unread: Vec<Message> = messages::unread(&inbox, conv, None, now_ms);
        seen.told.retain(|id| unread.iter().any(|m| &m.id == id));
        if !unread.iter().any(|m| wakes_for(&m.from) && !seen.told.contains(&m.id)) {
            continue;
        }
        if now.busy.contains(session) || now.waiting.contains(session) {
            continue;
        }
        if seen.tried.is_some_and(|t| now_ms - t < WAKE_GAP_MS) {
            continue;
        }
        seen.tried = Some(now_ms);
        let from: Vec<String> = unread.iter().map(|m| m.from.clone()).collect();
        let text = line(unread.len(), &from);
        match typer(idea, conv, text.clone()) {
            Ok(v) => {
                let stopped = v.get("stopped") == Some(&serde_json::Value::Bool(true));
                seen.told.extend(unread.iter().map(|m| m.id.clone()));

                notes.push(IdeaWakeNote { idea: idea.clone(), conv: conv.to_string(), event: if stopped { "stopped" } else { "woke" }, count: unread.len(), line: text });
            }
            Err(e) => crate::log::log("info", &format!("idea conversation {conv} not woken: {e}")),
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{self, Lane, Locus};
    use std::sync::{Arc, Mutex};
    use worktrees_core::harness::SendOutcome;
    use worktrees_core::{activity, tmux};

    macro_rules! fx {
        ($name:literal) => {
            include_str!(concat!("../../worktrees-core/tests/fixtures/claude-screen/2.1.309/", $name))
        };
    }

    struct Pane {
        session: String,
        screen: Mutex<String>,
        typed: Mutex<Vec<String>>,
        captures: Mutex<usize>,
    }

    impl agents::AgentIo for Pane {
        fn lanes(&self, at: &Locus) -> Vec<Lane> {
            assert!(matches!(at, Locus::Idea { .. }), "a conversation's own locus");
            vec![Lane { harness: "claude", session: self.session.clone(), pane: "%1".into() }]
        }
        fn activity(&self, _: &Locus) -> activity::Activity {
            activity::Activity::none()
        }
        fn capture(&self, _: &Lane) -> Option<String> {
            *self.captures.lock().unwrap() += 1;
            Some(self.screen.lock().unwrap().clone())
        }
        fn press(&self, _: &Lane, k: tmux::Key) -> Result<(), String> {
            panic!("the wake presses no key: {k:?}")
        }
        fn paste(&self, _: &Lane, _: &str) -> Result<(), String> {
            panic!("the wake types through deliver only")
        }
        fn deliver(&self, _: &Locus, _: &Lane, text: &str) -> Result<SendOutcome, String> {
            self.typed.lock().unwrap().push(text.to_string());
            Ok(SendOutcome::Submitted)
        }
        fn transcript(&self, _: &Locus, _: &Lane) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn asked(&self, _: &Lane) -> Vec<worktrees_core::pending::Asked> {
            Vec::new()
        }
        fn forget(&self, _: &Lane, _: worktrees_core::pending::Forget) {}
        fn plan_file(&self, _: &str) -> Option<(String, String)> {
            None
        }
        fn codex_models(&self) -> Vec<(String, usize)> {
            Vec::new()
        }
        fn commands_of(&self, _: &Locus, _: &Lane) -> (Option<String>, Vec<worktrees_core::slash::Command>) {
            (None, Vec::new())
        }
        fn command(&self, _: &Lane, _: &str, _: &str) -> Result<SendOutcome, String> {
            panic!("no commands")
        }
        fn terminal_activity(&self, _: &Lane) -> Result<u64, String> {
            Err("none".into())
        }
        fn sleep(&self, _: u64) {}
        fn session_up(&self, _: &str) -> bool {
            true
        }
    }

    struct World {
        top: std::path::PathBuf,
        ws_root: std::path::PathBuf,
        idea: String,
        conv: String,
        session: String,
        pane: Arc<Pane>,
        ctx: Ctx,
    }

    impl World {
        fn new(tag: &str, screen: &str, beta: bool) -> World {
            let top = std::env::temp_dir().join(format!("wt-ideawake-{tag}-{}", worktrees_core::ulid::new()));
            let ideas = top.join("ideas");
            let ws_root = top.join("workspaces");
            let idea = worktrees_core::ideas::create_at(&ideas, "Jellyfin").unwrap().idea.id.unwrap();
            let c = sessions::prepare_at(&ideas, &idea).unwrap();
            let session = sessions::session_name(&c.id);
            let pane = Arc::new(Pane { session: session.clone(), screen: Mutex::new(screen.into()), typed: Mutex::default(), captures: Mutex::default() });
            std::fs::create_dir_all(top.join("cfg")).unwrap();
            std::fs::write(top.join("cfg/ui-state.json"), serde_json::json!({ "beta_ideas": beta }).to_string()).unwrap();
            let ctx = Ctx::new(top.join("cfg"), Arc::new(crate::tests::Recorder::default()))
                .with_agents(agents::Agents::new(pane.clone()))
                .with_workspaces_dir(ws_root.clone())
                .with_ideas_dir(ideas);
            World { top, ws_root, idea, conv: c.id, session, pane, ctx }
        }

        fn post(&self, from: &str, text: &str, at: i64) -> String {
            messages::post(&ideainbox::inbox_at(&self.ws_root).unwrap(), from, &self.conv, text, None, None, at).unwrap().id
        }

        fn read(&self, ids: &[String]) {
            messages::ack(&ideainbox::inbox_path(&self.ws_root), &self.conv, ids).unwrap();
        }

        /// The poll's view: the conversation live and idle.
        fn sessions(&self) -> IdeaSessions {
            IdeaSessions { live: vec![self.session.clone()], idea_of: [(self.session.clone(), self.idea.clone())].into(), ..IdeaSessions::default() }
        }

        fn typed(&self) -> Vec<String> {
            self.pane.typed.lock().unwrap().clone()
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.top);
        }
    }

    const T0: i64 = 1_900_000_000_000;
    const IDLE: &str = fx!("composer-after-turn.e.txt");

    #[test]
    fn the_line_is_a_count_and_the_senders_only() {
        let l = line(1, &["jf-site:add-family-md".into()]);
        assert_eq!(l, "[worktrees: 1 new message for this conversation, from jf-site:add-family-md. Read them with the messages tool. The engine typed this line; it needs no reply.]");
        assert!(worktrees_core::harness::typed_line_ok(&l).is_ok(), "the composer's own rule takes it");
    }

    /// A place's report to an idle conversation types the line once for that
    /// batch, with no word of the message; read, nothing more.
    #[test]
    fn a_places_report_wakes_an_idle_conversation_once_per_batch() {
        let w = World::new("once", IDLE, true);
        let a = w.post("jf-site:add-family-md", "SECRET-WORDS", T0);
        let mut wakes = IdeaWakes::default();
        let notes = tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 1_000);
        assert_eq!(w.typed().len(), 1, "one line");
        assert!(!w.typed()[0].contains("SECRET"), "{}", w.typed()[0]);
        assert_eq!(notes, vec![IdeaWakeNote { idea: w.idea.clone(), conv: w.conv.clone(), event: "woke", count: 1, line: w.typed()[0].clone() }]);
        assert!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 120_000).is_empty(), "already told");
        w.read(&[a]);
        w.post("jf-site:other", "more", T0 + 121_000);
        let n = tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 122_000);
        assert_eq!((n.len(), n[0].count), (1, 1), "a new batch after the gap");
    }

    /// A workspace chat's message, or another idea conversation's, wakes
    /// nothing: it waits in the count and rides with the next place's wake.
    #[test]
    fn a_chats_or_a_conversations_message_wakes_nothing() {
        let w = World::new("senders", IDLE, true);
        let chat = Address::of(&worktrees_core::ulid::new(), &worktrees_core::ulid::new()).text();
        let other = IdeaAddress::of(&worktrees_core::ulid::new(), &worktrees_core::ulid::new()).text();
        assert!(!wakes_for(&chat) && !wakes_for(&other) && !wakes_for("idea:x/y") && wakes_for("jf-site:kid"));
        w.post(&chat, "ping", T0);
        w.post(&other, "ping", T0 + 1);
        let mut wakes = IdeaWakes::default();
        assert!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 1_000).is_empty());
        assert!(w.typed().is_empty(), "{:?}", w.typed());
        w.post("jf-site:kid", "done", T0 + 2_000);
        let n = tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 3_000);
        assert_eq!(n.len(), 1);
        assert!(n[0].line.starts_with("[worktrees: 3 new messages for this conversation"), "{}", n[0].line);
    }

    /// Two batches inside the gap are one line; the second goes after it.
    #[test]
    fn a_second_batch_waits_for_the_gap() {
        let w = World::new("gap", IDLE, true);
        let mut wakes = IdeaWakes::default();
        w.post("jf-site:a", "x", T0);
        assert_eq!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 100).len(), 1);
        w.post("jf-site:b", "y", T0 + 1_000);
        assert!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 1_100).is_empty(), "inside the gap");
        assert!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + WAKE_GAP_MS).is_empty(), "still inside it");
        assert_eq!(w.typed().len(), 1);
        assert_eq!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 100 + WAKE_GAP_MS).len(), 1, "after it");
        assert_eq!(w.typed().len(), 2);
    }

    /// Busy or waiting by the poll, or busy on the fresh capture, or a
    /// draft: nothing is typed.
    #[test]
    fn a_conversation_that_is_not_idle_gets_nothing() {
        let w = World::new("busy", IDLE, true);
        w.post("jf-site:kid", "x", T0);
        let mut wakes = IdeaWakes::default();
        let mut s = w.sessions();
        s.busy.push(w.session.clone());
        assert!(tick(&w.ctx, &s, &mut wakes, T0 + 1_000).is_empty());
        let mut s = w.sessions();
        s.waiting.push(w.session.clone());
        assert!(tick(&w.ctx, &s, &mut wakes, T0 + 2_000).is_empty());
        assert_eq!(*w.pane.captures.lock().unwrap(), 0, "the poll's own view decides first");
        for screen in [fx!("composer-busy-empty.e.txt"), fx!("composer-typed.e.txt"), fx!("trust.txt")] {
            *w.pane.screen.lock().unwrap() = screen.into();
            assert!(tick(&w.ctx, &w.sessions(), &mut IdeaWakes::default(), T0 + 3_000).is_empty());
        }
        assert!(w.typed().is_empty(), "{:?}", w.typed());
    }

    /// With the Ideas beta off, or no ui-state, nothing is typed; a
    /// workspace-chats beta alone does not count.
    #[test]
    fn the_ideas_beta_off_wakes_nothing() {
        let w = World::new("beta", IDLE, false);
        w.post("jf-site:kid", "x", T0);
        assert!(tick(&w.ctx, &w.sessions(), &mut IdeaWakes::default(), T0 + 1_000).is_empty());
        std::fs::write(w.top.join("cfg/ui-state.json"), serde_json::json!({ "beta_workspace_chats": true }).to_string()).unwrap();
        assert!(tick(&w.ctx, &w.sessions(), &mut IdeaWakes::default(), T0 + 1_000).is_empty());
        std::fs::remove_file(w.top.join("cfg/ui-state.json")).unwrap();
        assert!(tick(&w.ctx, &w.sessions(), &mut IdeaWakes::default(), T0 + 1_000).is_empty());
        assert!(w.typed().is_empty());
    }

    /// A refused try is not told: tried again after the gap.
    #[test]
    fn a_refused_try_is_tried_again_after_the_gap() {
        let w = World::new("refused", IDLE, true);
        w.post("jf-site:kid", "x", T0);
        let mut wakes = IdeaWakes::default();
        assert!(tick_with(&w.ctx, &w.sessions(), &mut wakes, T0 + 1_000, &|_, _, _| Err(agents::ERR_NOT_STARTED.into())).is_empty());
        assert!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 2_000).is_empty(), "the gap holds a refusal too");
        assert_eq!(tick(&w.ctx, &w.sessions(), &mut wakes, T0 + 1_000 + WAKE_GAP_MS).len(), 1);
    }
}
