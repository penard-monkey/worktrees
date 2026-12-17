//! The engine wakes a project's idle `(main)` Claude when a lane has news for
//! it (the owner's yes of 2026-12-15, `fix/wake-main-for-lanes`). The third
//! named exception beside `workspacewake` and `ideawake`, and as narrow:
//!
//! - ONE fixed line ([`line`]): a count and the senders' addresses, and the
//!   lanes that stopped by name with one word each (`went idle`, `failed`,
//!   `ended`), never a word of any message or of an error, which stay in the
//!   log for the `messages` tool and in `place_status`.
//! - Typed through `agents::send_at`'s own body (`agents::main_wake` →
//!   `agents::wake_at`): `(main)`'s lock, no prompt up, an empty composer, and
//!   on that same fresh capture the turn shown idle (`prompt::turn_shown`),
//!   into `(main)`'s Claude only (`agents::ERR_WAKE_NOT_CLAUDE`).
//! - Only while the poll sees nothing busy or waiting in `(main)`, with the
//!   setting on ([`setting_on`]: `wake_main` in `ui-state.json`, on unless it
//!   says `false`, read and never written).
//! - Two triggers, nothing else: (a) an unread message to `(main)` from a
//!   place of this project ([`wakes_for`]), whatever its harness; (b) the
//!   unreported finish of a Codex, pi or kimi lane whose reports route to
//!   `(main)` (`lanefinish`, the ONE derivation the lane-notice hook and
//!   `place_status` read, kept current by the poll's cache): done, failed or
//!   gone. A Claude lane's finish is left to Claude's own `notify_when_idle`.
//!   A message from `(main)` itself, another project, a chat, an idea
//!   conversation or the auto-clean engine waits in the count and wakes
//!   nothing.
//! - Once per batch: an item `(main)` was already woken for never wakes it
//!   again. At most one try per project per
//!   [`WAKE_GAP_MS`](crate::workspacewake::WAKE_GAP_MS), typed or not.
//! - The engine never wakes a lane: a place it wakes is a `(main)`, which
//!   cannot report to itself, so no chain of wakes runs through this.
//! - Each line typed is an audit record (serve's `Audit::main_wake`, kind
//!   `main`: the project, the count, the line's length and hash). Nothing
//!   reaches a paired device.
//! - It works only while serve runs: no serve, no poll, no wake.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use worktrees_core::lanefinish::Finish;
use worktrees_core::lineage::MAIN;
use worktrees_core::messages::{self, Message};
use worktrees_core::{provider, Project};

use crate::workspacewake::WAKE_GAP_MS;
use crate::Ctx;

/// The setting's key in `ui-state.json`.
pub const SETTING: &str = "wake_main";

/// What the poll remembers between ticks, by project root. Memory only: a
/// restart may wake a `(main)` once more for a batch it was woken for already.
#[derive(Default, Debug)]
pub struct MainWakes {
    by_root: HashMap<String, Seen>,
}

#[derive(Default, Debug)]
struct Seen {
    /// The items (message ids, finish ids) a typed line already counted.
    told: HashSet<String>,
    /// When the last try was made, in ms.
    tried: Option<i64>,
    /// The last refusal logged, so one that repeats every gap is said once.
    said: Option<String>,
}

/// One line the engine typed, for the host's audit log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainWakeNote {
    /// The project's root, `(main)`'s own folder.
    pub repo: String,
    /// `woke`, or `stopped` when the paste did not finish.
    pub event: &'static str,
    /// How many items the line counted: unread messages and stopped lanes.
    pub count: usize,
    /// The line itself; the audit keeps only its length and hash.
    pub line: String,
}

/// Whether the wake is on: `wake_main` in the app's `ui-state.json`, READ
/// only (the frontend owns that file whole). On unless it is `false`: the
/// owner wants it to work without anyone remembering to turn it on, so a
/// file with no key, or no file, is on.
pub fn setting_on(config_dir: &Path) -> bool {
    std::fs::read(config_dir.join("ui-state.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_none_or(|v| v.get(SETTING) != Some(&serde_json::Value::Bool(false)))
}

/// Whether a message from `from` in a project's own log may wake its `(main)`:
/// a place of this project, which signs with its bare slug. Not `(main)`, not
/// another project's place (`<project>:<slug>`), not a workspace chat or an
/// idea conversation (`workspace:…`, `idea:…`), not the auto-clean engine
/// (its sender has a space), nor anything the line could not name as it is.
pub fn wakes_for(from: &str) -> bool {
    from != MAIN && !from.contains(':') && messages::shown_sender(from) == from
}

/// Whether a lane's finish may wake `(main)`: one whose reports route to
/// `(main)`, run by a harness that has no messaging of its own to say so.
pub fn finish_wakes(f: &Finish) -> bool {
    f.reports_to == MAIN && f.provider != provider::CLAUDE.id
}

/// How a lane stopped, in the one word the line gives it.
fn stopped(f: &Finish) -> &'static str {
    if f.failed.is_some() {
        "failed"
    } else if f.ended {
        "ended without reporting"
    } else {
        "went idle without reporting"
    }
}

/// The one line. Messages only, [`workspacewake::line_for`]'s own words:
/// `[worktrees: 1 new message for this place, from feat-x. Read them with the
/// messages tool. The engine typed this line; it needs no reply.]` With lanes
/// that stopped, each kind in one clause, the lanes by name:
/// `[worktrees: 1 new message for this place, from feat-x; lane feat-y went
/// idle without reporting; lane feat-z failed. Read the messages with the
/// messages tool and check the lanes with place_status. …]`.
///
/// [`workspacewake::line_for`]: crate::workspacewake::line_for
pub fn line(count: usize, from: &[String], lanes: &[(String, &'static str)]) -> String {
    if lanes.is_empty() {
        return crate::workspacewake::line_for("place", count, from);
    }
    let mut said = Vec::new();
    if count > 0 {
        let what = if count == 1 { "1 new message".to_string() } else { format!("{count} new messages") };
        said.push(format!("{what} for this place, from {}", messages::senders_named(from)));
    }
    let mut kinds: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    for (lane, how) in lanes {
        kinds.entry(how).or_default().push(lane.clone());
    }
    // The order a reader acts in: what broke, what ended, what waits.
    for how in ["failed", "ended without reporting", "went idle without reporting"] {
        if let Some(names) = kinds.get(how) {
            let n = names.iter().map(|l| messages::shown_sender(l)).collect::<HashSet<_>>().len();
            let noun = if n == 1 { "worker" } else { "workers" };
            said.push(format!("{noun} {} {how}", messages::senders_named(names)));
        }
    }
    let read = if count > 0 { "Read the messages with the messages tool and check the workers with place_status." } else { "Check them with place_status." };
    format!("{} {}. {read} The engine typed this line; it needs no reply.]", worktrees_core::workspacechats::WAKE_PREFIX, said.join("; "))
}

/// The poll's part, after the lane cache has been refreshed this tick: for
/// each registered project in `roots` whose `(main)` is not in `active` (the
/// paths the poll saw busy or waiting), wake its `(main)` Claude when it has
/// news, and answer the lines typed.
pub fn tick(ctx: &Ctx, roots: &[String], active: &HashSet<&str>, w: &mut MainWakes, now_ms: i64) -> Vec<MainWakeNote> {
    let views: Vec<(Project, Vec<Finish>)> = roots.iter().filter_map(|r| ctx.watch.lane_view(r)).collect();
    tick_with(ctx, views, active, w, now_ms, &|p, line| crate::agents::main_wake(ctx, p, line))
}

type Typer<'a> = dyn Fn(Project, String) -> Result<serde_json::Value, String> + 'a;

fn tick_with(ctx: &Ctx, views: Vec<(Project, Vec<Finish>)>, active: &HashSet<&str>, w: &mut MainWakes, now_ms: i64, typer: &Typer) -> Vec<MainWakeNote> {
    w.by_root.retain(|r, _| views.iter().any(|(p, _)| &p.main_root == r));
    let mut on: Option<bool> = None;
    let mut notes = Vec::new();
    for (project, finishes) in views {
        let root = project.main_root.clone();
        let seen = w.by_root.entry(root.clone()).or_default();
        let log = messages::dir(Path::new(&project.git_common));
        let unread: Vec<Message> = messages::unread(&log, MAIN, None, now_ms);
        let lanes: Vec<&Finish> = finishes.iter().filter(|f| finish_wakes(f)).collect();
        // What `(main)` has read, and finishes since reported or superseded,
        // no longer count as told.
        seen.told.retain(|id| unread.iter().any(|m| &m.id == id) || lanes.iter().any(|f| &f.id() == id));
        let news = unread.iter().any(|m| wakes_for(&m.from) && !seen.told.contains(&m.id)) || lanes.iter().any(|f| !seen.told.contains(&f.id()));
        if !news {
            continue;
        }
        if !*on.get_or_insert_with(|| setting_on(&ctx.config_dir)) {
            return notes;
        }
        if active.contains(root.as_str()) {
            continue;
        }
        if seen.tried.is_some_and(|t| now_ms - t < WAKE_GAP_MS) {
            continue;
        }
        seen.tried = Some(now_ms);
        let from: Vec<String> = unread.iter().map(|m| m.from.clone()).collect();
        let stops: Vec<(String, &'static str)> = lanes.iter().map(|f| (f.lane.clone(), stopped(f))).collect();
        let text = line(unread.len(), &from, &stops);
        match typer(project, text.clone()) {
            Ok(v) => {
                let stopped = v.get("stopped") == Some(&serde_json::Value::Bool(true));
                // A stopped paste may have reached the composer: the batch is
                // told either way, so the line is never typed twice.
                seen.told.extend(unread.iter().map(|m| m.id.clone()).chain(lanes.iter().map(|f| f.id())));
                seen.said = None;
                notes.push(MainWakeNote { repo: root, event: if stopped { "stopped" } else { "woke" }, count: unread.len() + lanes.len(), line: text });
            }
            Err(e) => {
                if seen.said.as_deref() != Some(e.as_str()) {
                    crate::log::log("info", &format!("{root}: (main) not woken: {e}"));
                    seen.said = Some(e);
                }
            }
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

    /// `(main)`'s panes: a scripted screen, what was typed, and which harness
    /// runs there.
    struct Pane {
        harness: Mutex<&'static str>,
        screen: Mutex<String>,
        typed: Mutex<Vec<String>>,
        captures: Mutex<usize>,
    }

    impl agents::AgentIo for Pane {
        fn lanes(&self, at: &Locus) -> Vec<Lane> {
            let Locus::Place { slug, .. } = at else { panic!("a place's locus") };
            assert_eq!(slug, MAIN, "only (main) is ever woken");
            vec![Lane { harness: *self.harness.lock().unwrap(), session: "repo-(main)".into(), pane: "%1".into() }]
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
        project: Project,
        pane: Arc<Pane>,
        ctx: Ctx,
    }

    impl World {
        /// A scratch repository (its log in its git dir) and a `(main)` running
        /// Claude on `screen`; `setting` is `wake_main` in ui-state, if any.
        fn new(tag: &str, screen: &str, setting: Option<bool>) -> World {
            let top = std::env::temp_dir().join(format!("wt-mainwake-{tag}-{}", worktrees_core::ulid::new()));
            let repo = top.join("repo");
            std::fs::create_dir_all(&repo).unwrap();
            let ok = std::process::Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&repo).status().unwrap().success();
            assert!(ok, "git init");
            let project = Project::discover(&repo).unwrap();
            let pane = Arc::new(Pane { harness: Mutex::new("claude"), screen: Mutex::new(screen.into()), typed: Mutex::default(), captures: Mutex::default() });
            std::fs::create_dir_all(top.join("cfg")).unwrap();
            if let Some(on) = setting {
                std::fs::write(top.join("cfg/ui-state.json"), serde_json::json!({ SETTING: on }).to_string()).unwrap();
            }
            let ctx = Ctx::new(top.join("cfg"), Arc::new(crate::tests::Recorder::default())).with_agents(agents::Agents::new(pane.clone()));
            World { top, project, pane, ctx }
        }

        fn log(&self) -> std::path::PathBuf {
            messages::dir(Path::new(&self.project.git_common))
        }

        fn post(&self, from: &str, text: &str, at: i64) -> String {
            messages::post(&self.log(), from, MAIN, text, None, None, at).unwrap().id
        }

        fn read(&self, ids: &[String]) {
            messages::ack(&self.log(), MAIN, ids).unwrap();
        }

        fn tick(&self, w: &mut MainWakes, finishes: &[Finish], active: &[&str], now: i64) -> Vec<MainWakeNote> {
            let active: HashSet<&str> = active.iter().copied().collect();
            tick_with(&self.ctx, vec![(self.project.clone(), finishes.to_vec())], &active, w, now, &|p, l| agents::main_wake(&self.ctx, p, l))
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

    fn finish(lane: &str, provider: &'static str, at: i64) -> Finish {
        Finish { lane: lane.into(), finished: at, ended: false, ahead: 1, commits: vec!["b0342698".into()], reports_to: MAIN.into(), failed: None, never_started: false, provider }
    }

    /// The line carries counts and names, never a message's or an error's
    /// words, and stays in the frame every reader of a transcript knows as the
    /// engine's (`recap::is_wake_line`).
    #[test]
    fn the_line_is_counts_and_names_only() {
        assert_eq!(
            line(1, &["feat-x".into()], &[]),
            "[worktrees: 1 new message for this place, from feat-x. Read them with the messages tool. The engine typed this line; it needs no reply.]"
        );
        let l = line(1, &["feat-x".into()], &[("feat-y".into(), "went idle without reporting"), ("feat-z".into(), "failed"), ("feat-w".into(), "failed")]);
        assert_eq!(
            l,
            "[worktrees: 1 new message for this place, from feat-x; workers feat-z, feat-w failed; worker feat-y went idle without reporting. \
             Read the messages with the messages tool and check the workers with place_status. The engine typed this line; it needs no reply.]"
        );
        let only = line(0, &[], &[("feat-q".into(), "ended without reporting")]);
        assert_eq!(only, "[worktrees: worker feat-q ended without reporting. Check them with place_status. The engine typed this line; it needs no reply.]");
        for l in [&l, &only] {
            assert!(worktrees_core::harness::typed_line_ok(l).is_ok(), "the composer's own rule takes it: {l}");
            assert!(l.starts_with(worktrees_core::workspacechats::WAKE_PREFIX) && l.ends_with("it needs no reply.]"), "{l}");
        }
        // The longest it can be: three named per clause, the rest counted.
        let many: Vec<String> = (0..20).map(|i| format!("{}{i}", "k".repeat(78))).collect();
        let lanes: Vec<(String, &'static str)> = many.iter().flat_map(|n| [(n.clone(), "failed"), (n.clone(), "ended without reporting"), (n.clone(), "went idle without reporting")]).collect();
        let long = line(20, &many, &lanes);
        assert!(long.contains("and 17 more") && worktrees_core::harness::typed_line_ok(&long).is_ok(), "{long}");
    }

    /// The recap's "You asked" never takes the line for the person's: what it
    /// reads past is the frame every engine wake line shares.
    #[test]
    fn the_line_is_never_the_persons_prompt() {
        use worktrees_core::turns::Turn;
        let turn = |user: &str, at: i64| Turn { id: String::new(), at: Some(at), user: Some(user.into()), notice: None, engine: None, reply: "Ok.".into(), tools: vec![], truncated: false, steps: vec![] };
        for woke in [line(2, &["feat-x".into(), "feat-y".into()], &[]), line(1, &["feat-x".into()], &[("feat-c".into(), "failed")]), line(0, &[], &[("feat-c".into(), "ended without reporting")])] {
            let t = worktrees_core::recap::talk_of(&[turn("ship the fix", 10), turn(&woke, 20)]);
            assert_eq!(t.asked.map(|a| a.0).as_deref(), Some("ship the fix"), "{woke}");
        }
    }

    /// Who may wake (main): a place of this project, by its bare slug.
    #[test]
    fn only_a_place_of_this_project_wakes_main() {
        assert!(wakes_for("feat-x") && wakes_for("fix.y_z"));
        for not in [MAIN, "other-project:feat-x", worktrees_core::autoclean::SENDER, "workspace:01M975CG3RKSQ8A6DMW8S2J1F9/01M975CG3RKSQ8A6DMW8S2J1FA", "idea:a/b", "x\ny", ""] {
            assert!(!wakes_for(not), "{not:?}");
        }
        assert!(finish_wakes(&finish("feat-c", "codex", 1)) && finish_wakes(&finish("feat-p", "pi", 1)) && finish_wakes(&finish("feat-k", "kimi", 1)));
        assert!(!finish_wakes(&finish("feat-claude", "claude", 1)), "a Claude lane says so itself");
        assert!(!finish_wakes(&Finish { reports_to: "feat-parent".into(), ..finish("feat-c", "codex", 1) }), "a lane routed to another lane");
    }

    /// A lane's report to an idle (main) types the line once for that batch,
    /// with no word of the message; a new report after the gap is a new batch;
    /// read, nothing more.
    #[test]
    fn a_report_wakes_an_idle_main_once_per_batch() {
        let w = World::new("once", IDLE, None);
        let a = w.post("feat-codex", "SECRET-WORDS", T0);
        let mut wakes = MainWakes::default();
        let notes = w.tick(&mut wakes, &[], &[], T0 + 1_000);
        assert_eq!(w.typed().len(), 1, "one line");
        assert!(!w.typed()[0].contains("SECRET"), "{}", w.typed()[0]);
        assert_eq!(notes, vec![MainWakeNote { repo: w.project.main_root.clone(), event: "woke", count: 1, line: w.typed()[0].clone() }]);
        assert!(w.tick(&mut wakes, &[], &[], T0 + 120_000).is_empty(), "already told");
        w.post("feat-pi", "more", T0 + 121_000);
        let n = w.tick(&mut wakes, &[], &[], T0 + 122_000);
        assert_eq!((n.len(), n[0].count), (1, 2), "a new batch after the gap, counting both");
        assert!(w.typed()[1].contains("from feat-codex, feat-pi."), "{}", w.typed()[1]);
        w.read(&[a]);
        assert!(w.tick(&mut wakes, &[], &[], T0 + 400_000).is_empty(), "nothing new");
    }

    /// A Codex, pi or kimi lane that stopped without reporting wakes (main)
    /// once per finish; a Claude lane's finish, or one routed elsewhere, waits.
    #[test]
    fn a_non_claude_lanes_finish_wakes_main_and_a_claude_lanes_does_not() {
        let w = World::new("finish", IDLE, Some(true));
        let mut wakes = MainWakes::default();
        let claude = finish("feat-claude", "claude", 100);
        assert!(w.tick(&mut wakes, &[claude.clone()], &[], T0).is_empty() && w.typed().is_empty(), "Claude says so itself");
        let failed = Finish { failed: Some("Codex stopped with an error: SECRET-ERROR".into()), ..finish("feat-codex", "codex", 200) };
        let gone = Finish { ended: true, ..finish("feat-kimi", "kimi", 300) };
        let n = w.tick(&mut wakes, &[claude.clone(), failed.clone(), gone.clone()], &[], T0 + 1_000);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].count, 2, "the two lanes; the Claude lane is not counted");
        assert_eq!(
            n[0].line,
            "[worktrees: worker feat-codex failed; worker feat-kimi ended without reporting. Check them with place_status. The engine typed this line; it needs no reply.]"
        );
        assert!(!n[0].line.contains("SECRET"), "a failure says failed, never the error");
        assert!(w.tick(&mut wakes, &[claude.clone(), failed.clone(), gone.clone()], &[], T0 + 200_000).is_empty(), "once per finish");
        // The lane ran again and stopped again: a new finish, a new line.
        let again = finish("feat-codex", "codex", 900);
        assert_eq!(w.tick(&mut wakes, &[again, gone], &[], T0 + 300_000).len(), 1);
        assert!(w.typed()[1].contains("worker feat-codex went idle without reporting; ") || w.typed()[1].contains("worker feat-codex went idle without reporting."), "{}", w.typed()[1]);
    }

    /// A message from (main) itself, another project, a chat, an idea
    /// conversation or auto-clean wakes nothing; it rides along in the count
    /// with the next place's wake.
    #[test]
    fn a_message_not_from_a_place_of_this_project_wakes_nothing() {
        let w = World::new("senders", IDLE, None);
        let mut wakes = MainWakes::default();
        for from in [MAIN, "other-project:feat-x", worktrees_core::autoclean::SENDER, "workspace:01M975CG3RKSQ8A6DMW8S2J1F9/01M975CG3RKSQ8A6DMW8S2J1FA"] {
            w.post(from, "ping", T0);
        }
        assert!(w.tick(&mut wakes, &[], &[], T0 + 1_000).is_empty());
        assert!(w.typed().is_empty(), "{:?}", w.typed());
        w.post("feat-x", "done", T0 + 2_000);
        let n = w.tick(&mut wakes, &[], &[], T0 + 3_000);
        assert_eq!(n.len(), 1);
        assert!(n[0].line.starts_with("[worktrees: 5 new messages for this place, from (main), other-project:feat-x, a place and 2 more."), "{}", n[0].line);
    }

    /// Two batches inside the gap are one line; the second goes after it.
    #[test]
    fn a_second_batch_waits_for_the_gap() {
        let w = World::new("gap", IDLE, None);
        let mut wakes = MainWakes::default();
        w.post("feat-a", "x", T0);
        assert_eq!(w.tick(&mut wakes, &[], &[], T0 + 100).len(), 1);
        w.post("feat-b", "y", T0 + 1_000);
        assert!(w.tick(&mut wakes, &[], &[], T0 + 1_100).is_empty(), "inside the gap");
        assert!(w.tick(&mut wakes, &[], &[], T0 + WAKE_GAP_MS).is_empty(), "still inside it");
        assert_eq!(w.tick(&mut wakes, &[], &[], T0 + 100 + WAKE_GAP_MS).len(), 1, "after it");
        assert_eq!(w.typed().len(), 2);
    }

    /// Busy or waiting by the poll, or busy on the fresh capture, a draft, a
    /// prompt, or a (main) that is not running Claude: nothing is typed.
    #[test]
    fn a_main_that_is_not_an_idle_claude_gets_nothing() {
        let w = World::new("busy", IDLE, None);
        w.post("feat-x", "x", T0);
        let root = w.project.main_root.clone();
        let mut wakes = MainWakes::default();
        assert!(w.tick(&mut wakes, &[], &[root.as_str()], T0 + 1_000).is_empty());
        assert_eq!(*w.pane.captures.lock().unwrap(), 0, "the poll's own view decides first");
        for screen in [fx!("composer-busy-empty.e.txt"), fx!("composer-typed.e.txt"), fx!("trust.txt")] {
            *w.pane.screen.lock().unwrap() = screen.into();
            assert!(w.tick(&mut MainWakes::default(), &[], &[], T0 + 3_000).is_empty());
        }
        *w.pane.screen.lock().unwrap() = IDLE.into();
        for h in ["codex", "pi", "kimi"] {
            *w.pane.harness.lock().unwrap() = h;
            assert!(w.tick(&mut MainWakes::default(), &[], &[], T0 + 4_000).is_empty(), "{h}");
        }
        assert!(w.typed().is_empty(), "{:?}", w.typed());
        assert_eq!(agents::main_wake(&w.ctx, w.project.clone(), line(1, &["feat-x".into()], &[])).unwrap_err(), agents::ERR_NO_MAIN_CLAUDE);
        // And the wake's own body refuses any lane but a Claude, before it
        // looks at the screen: the guard every engine wake line shares.
        let at = Locus::Place { project: w.project.clone(), slug: MAIN.into() };
        let before = *w.pane.captures.lock().unwrap();
        assert_eq!(agents::wake_at(&w.ctx, &at, "repo-(main)".into(), line(1, &["feat-x".into()], &[])).unwrap_err(), agents::ERR_WAKE_NOT_CLAUDE);
        assert_eq!(*w.pane.captures.lock().unwrap(), before, "refused before any capture");
        *w.pane.harness.lock().unwrap() = "claude";
        assert_eq!(w.tick(&mut MainWakes::default(), &[], &[], T0 + 5_000).len(), 1, "an idle Claude");
    }

    /// With the setting off, nothing is typed; with no ui-state or no key it is
    /// on (the owner's default).
    #[test]
    fn the_setting_off_wakes_nothing_and_absent_is_on() {
        let w = World::new("off", IDLE, Some(false));
        w.post("feat-x", "x", T0);
        assert!(w.tick(&mut MainWakes::default(), &[], &[], T0 + 1_000).is_empty());
        assert!(w.typed().is_empty());
        std::fs::write(w.top.join("cfg/ui-state.json"), serde_json::json!({ "theme": "dark" }).to_string()).unwrap();
        assert!(setting_on(&w.top.join("cfg")), "no key is on");
        std::fs::remove_file(w.top.join("cfg/ui-state.json")).unwrap();
        assert!(setting_on(&w.top.join("cfg")), "no file is on");
        assert_eq!(w.tick(&mut MainWakes::default(), &[], &[], T0 + 2_000).len(), 1);
    }

    /// A refused try is not told: tried again after the gap, and its reason
    /// logged once.
    #[test]
    fn a_refused_try_is_tried_again_after_the_gap() {
        let w = World::new("refused", IDLE, None);
        w.post("feat-x", "x", T0);
        let mut wakes = MainWakes::default();
        let refuse: &Typer = &|_, _| Err(agents::ERR_NO_MAIN_CLAUDE.into());
        let none = HashSet::new();
        assert!(tick_with(&w.ctx, vec![(w.project.clone(), Vec::new())], &none, &mut wakes, T0 + 1_000, refuse).is_empty());
        assert!(w.tick(&mut wakes, &[], &[], T0 + 2_000).is_empty(), "the gap holds a refusal too");
        assert_eq!(w.tick(&mut wakes, &[], &[], T0 + 1_000 + WAKE_GAP_MS).len(), 1);
    }
}
