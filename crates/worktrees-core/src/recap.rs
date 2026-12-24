//! "Where you left off" as a recap: for the few things the person was doing
//! in the [`WINDOW_SECS`] before they left (places, workspace chats, idea
//! conversations), two or three short reminders, built by template from what
//! is already on disk — the owner's "agent context, but for humans"
//! (2026-12-09).
//!
//! **Nothing here depends on an agent following instructions** (the owner:
//! "if one day I'm using pi with a bad model, it can't just ignore what we
//! were working on"). What the person was in comes from the visit log
//! (`visits`, written by serve) and from their own prompts in each harness's
//! log; what they asked and where the agent got to come from those logs
//! through `turns` (person and assistant text only); the state from the one
//! activity derivation. The plan line is the only agent-written input, and a
//! place without one simply has no plan line. No model writes a word of it.
//!
//! Readers by harness: Claude, Codex and Kimi have a log `turns` reads, so
//! their entries say what was asked and the reply's first line. pi has none
//! here (`turns` does not read its session file), so a pi place gets its
//! state only ([`Talk::read`] false).
//!
//! The clock and every reader are parameters ([`build`]): tests script them.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::activity::State;
use crate::digest::{self, Card};
use crate::turns::Turn;
use crate::visits::{self, Event, Target};

/// How far before the person left the recap looks.
pub const WINDOW_SECS: i64 = 24 * 3600;
/// Entries a recap carries at most.
pub const LIMIT: usize = 6;
/// Candidates whose logs are read at most, newest first: bounds the reads
/// when a day touched many places.
pub const READ_MAX: usize = 20;

/// Where the agent got to.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Waiting,
    Failed,
    Busy,
    /// Finished work the person has not looked at.
    Finished,
    Idle,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LineKind {
    /// The person's last prompt; the client labels it "You asked".
    Asked,
    /// Where the agent got to, a whole sentence.
    Agent,
    /// The plan's phase or goal; the client labels it "Plan".
    Plan,
    /// Something waiting on the person, a whole sentence.
    Needs,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub kind: LineKind,
    pub text: String,
}

/// One recap entry: the shape `app/src/leftoff.ts` reads as `RecapEntry`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Entry {
    #[serde(flatten)]
    pub target: Target,
    /// The project's name, `Workspace <name>` or `Idea`.
    #[serde(rename = "where")]
    pub where_: String,
    pub title: String,
    /// When the person was last there, inside the window.
    pub here: i64,
    pub state: Mood,
    pub lines: Vec<Line>,
}

/// What happened in places the recap does not show, after `since`.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Away {
    pub finished: usize,
    pub waiting: usize,
    pub pr: usize,
}

/// One thing the person may have been doing, before its log is read.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub target: Target,
    pub where_: String,
    pub title: String,
    pub mood: Mood,
    /// The harness's label (`Claude`, `pi`, …), when one is known.
    pub who: Option<&'static str>,
    /// The person's own mark on it that is not a prompt: a place's seen or
    /// entered stamp.
    pub person: Option<i64>,
    /// When anything last happened there, to choose which logs to read.
    pub hint: Option<i64>,
    /// The failure in the harness's own words (`Mood::Failed`).
    pub failure: Option<String>,
    /// One thing waiting on the person, a whole sentence.
    pub needs: Option<String>,
}

/// What the harness's log says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// The person's newest prompt, and when it was written.
    pub asked: Option<(String, Option<i64>)>,
    /// The first line of the newest reply.
    pub reply: Option<String>,
    /// A log was found and read. False for a harness with no reader (pi), or
    /// a place whose log is not there: the entry then says the state only.
    pub read: bool,
}

/// [`Talk`] from turns, oldest first. Engine-launched lines, injected notices
/// and the brief's opener are not the person's prompts.
pub fn talk_of(turns: &[Turn]) -> Talk {
    let asked = turns
        .iter()
        .rev()
        .find(|t| t.notice.is_none() && t.engine.is_none() && t.user.as_deref().is_some_and(|u| is_persons(u)))
        .map(|t| (t.user.clone().unwrap_or_default(), t.at));
    let reply = turns.iter().rev().find_map(|t| first_line(&t.reply));
    Talk { asked, reply, read: true }
}

/// Whether a transcript's user line is the person's own: not the brief's
/// opener, a wake line of the engine's, or another place's `send`.
pub fn is_persons(u: &str) -> bool {
    let u = u.trim();
    !u.is_empty() && u != crate::ops::BRIEF_OPENER.trim() && !is_wake_line(u) && !crate::messages::is_send_label(u)
}

/// The engine's wake line, typed into an idle workspace chat or idea
/// conversation when messages arrive (`worktrees_api::workspacewake`), or into
/// a project's `(main)` Claude when a lane has news (`mainwake`): its own
/// frame, start and end, so a person's line that merely mentions it still
/// counts as theirs.
fn is_wake_line(u: &str) -> bool {
    u.starts_with(crate::workspacechats::WAKE_PREFIX) && u.ends_with("it needs no reply.]")
}

/// The first line of a reply that says something: blank lines, code fences
/// and markdown's leading marks (`#`, `-`, `*`, `>`) skipped.
pub fn first_line(reply: &str) -> Option<String> {
    let mut fenced = false;
    for l in reply.lines() {
        let t = l.trim();
        if t.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let t = t.trim_start_matches(['#', '>', '-', '*', ' ']).replace("**", "").replace('`', "");
        if t.chars().any(char::is_alphanumeric) {
            return Some(digest::cut(&t));
        }
    }
    None
}

/// A place's [`Talk`], from its Claude transcript, Codex rollout or Kimi
/// wire log — whichever has the newest prompt. pi's session file is not read
/// (`turns` has no reader for it).
pub fn place_talk(c: &Card) -> Talk {
    let mut best: Option<Talk> = None;
    let mut consider = |path: &Path, harness: &str| {
        let Ok(lines) = crate::turns::window(path, harness) else { return };
        if lines.is_empty() {
            return;
        }
        let openers = [crate::turns::Opener { engine: crate::turns::Engine::Start, text: crate::ops::BRIEF_OPENER.to_string() }];
        let (turns, _) = crate::turns::latest(harness, &lines, crate::turns::MAX_TURNS, &openers);
        let t = talk_of(&turns);
        let at = |t: &Talk| t.asked.as_ref().and_then(|a| a.1).unwrap_or(0);
        if best.as_ref().is_none_or(|b| at(&t) > at(b) || !b.read) {
            best = Some(t);
        }
    };
    if let Some(f) = c.claude_dir.as_deref().and_then(digest::newest_transcript) {
        consider(&f, crate::provider::CLAUDE.id);
    }
    if let Some(f) = crate::codex::latest_rollout(&c.path) {
        consider(&f, crate::provider::CODEX.id);
    }
    if let Some(s) = crate::kimi::current_session(&c.path) {
        consider(&s.wire(), crate::provider::KIMI.id);
    }
    best.unwrap_or_default()
}


/// The plan line: `Phase 2 of 4: <name>` when the plan counts phases, else
/// its current step or goal. Agent-written, so `None` drops the line quietly.
pub fn plan_line(place: &Path) -> Option<String> {
    let s = crate::plan::summarize_place(place);
    let text = if !s.phases.is_empty() {
        let n = s.phases.len();
        let i = s.phases.iter().position(|p| p.status != crate::plan::PhaseStatus::Complete).unwrap_or(n - 1);
        let name = s.phases[i].name.trim();
        if name.is_empty() { None } else { Some(format!("Phase {} of {n}: {name}", i + 1)) }
    } else {
        None
    };
    text.or(s.current).or(s.goal).map(|t| digest::cut(&t)).filter(|t| !t.is_empty())
}

/// A place's card as a candidate.
pub fn of_card(c: &Card, now: i64) -> Candidate {
    let failure = c.note.as_deref().and_then(|n| n.strip_prefix("failed: ")).map(str::to_string);
    let mood = if c.state == Some(State::Waiting) {
        Mood::Waiting
    } else if failure.is_some() {
        Mood::Failed
    } else if c.state == Some(State::Busy) {
        Mood::Busy
    } else if c.unseen_work() {
        Mood::Finished
    } else {
        Mood::Idle
    };
    let needs = if let Some(p) = c.pr.as_ref().filter(|p| p.needs_you) {
        Some(format!("Pull request #{}: {}", p.number, p.label))
    } else if c.draft {
        Some("A message sits unsent at the prompt".to_string())
    } else if c.verdict == "at-risk" {
        let at = c.last_active.unwrap_or(now);
        Some(digest::line(c, digest::Reason::AtRisk, at, now, None, None))
    } else {
        None
    };
    let who = crate::provider::PROVIDERS.iter().find(|p| Some(p.id) == c.provider).map(|p| p.label);
    Candidate {
        target: Target::Place { repo: c.repo.clone(), slug: c.slug.clone() },
        where_: c.project.clone(),
        title: c.title.clone().unwrap_or_else(|| c.slug.clone()),
        mood,
        who,
        person: c.seen,
        hint: [c.last_active, c.worked].into_iter().flatten().max(),
        failure,
        needs,
    }
}

/// The recap and the away counts. `since` is when the person left (the
/// window is the [`WINDOW_SECS`] before it); `talk` reads a candidate's log
/// and `plan` its plan line, each asked only for what is used.
pub fn build(
    cands: &[Candidate],
    cards: &[Card],
    events: &[Event],
    since: i64,
    talk: impl Fn(&Candidate) -> Talk,
    plan: impl Fn(&Candidate) -> Option<String>,
) -> (Vec<Entry>, Away) {
    let (from, to) = (since - WINDOW_SECS, since);
    let inside = |t: i64| (from..=to).contains(&t);
    let visited: HashMap<Target, i64> = visits::last_in(events, from, to).into_iter().collect();
    // Which logs to read: what the person visited, or touched, or where
    // anything happened in the window, newest first.
    let mut pool: Vec<(&Candidate, i64)> = cands
        .iter()
        .filter_map(|c| {
            let v = visited.get(&c.target).copied();
            let touched = [v, c.person.filter(|t| inside(*t)), c.hint.filter(|t| inside(*t))].into_iter().flatten().max();
            touched.map(|t| (c, t))
        })
        .collect();
    pool.sort_by(|a, b| b.1.cmp(&a.1));
    let mut entries: Vec<Entry> = pool
        .into_iter()
        .take(READ_MAX)
        .filter_map(|(c, _)| {
            let t = talk(c);
            // The person's own witness: a visit, a seen/entered stamp, or a
            // prompt they wrote, inside the window. Agent activity alone is
            // not "what you were doing".
            let asked_at = t.asked.as_ref().and_then(|a| a.1).filter(|a| inside(*a));
            let here = [visited.get(&c.target).copied(), c.person.filter(|t| inside(*t)), asked_at].into_iter().flatten().max()?;
            Some((c, t, here))
        })
        .map(|(c, t, here)| Entry { target: c.target.clone(), where_: c.where_.clone(), title: c.title.clone(), here, state: c.mood, lines: lines(c, &t, || plan(c)) })
        .collect();
    entries.sort_by(|a, b| b.here.cmp(&a.here).then_with(|| a.target.cmp(&b.target)));
    entries.truncate(LIMIT);
    let shown: std::collections::HashSet<&Target> = entries.iter().map(|e| &e.target).collect();
    let mut away = Away::default();
    for c in cards {
        if shown.contains(&Target::Place { repo: c.repo.clone(), slug: c.slug.clone() }) {
            continue;
        }
        if c.state == Some(State::Waiting) {
            away.waiting += 1;
        } else if c.unseen_work() && c.worked.is_some_and(|w| w > since - WINDOW_SECS) {
            away.finished += 1;
        }
        if c.pr.as_ref().is_some_and(|p| p.needs_you) {
            away.pr += 1;
        }
    }
    (entries, away)
}

/// At most three lines: what was asked, where the agent got to, then one of
/// what waits on the person or the plan.
fn lines(c: &Candidate, t: &Talk, plan: impl FnOnce() -> Option<String>) -> Vec<Line> {
    let mut out = Vec::new();
    if let Some((a, _)) = &t.asked {
        let a = digest::cut(a);
        if !a.is_empty() {
            out.push(Line { kind: LineKind::Asked, text: a });
        }
    }
    let who = c.who.unwrap_or("The agent");
    let quoted = |s: &str| format!("\u{201c}{s}\u{201d}");
    let agent = match c.mood {
        Mood::Waiting => Some(format!("{who} is waiting on your answer")),
        Mood::Failed => Some(c.failure.as_deref().map_or_else(|| format!("{who}'s last turn failed"), |f| format!("Failed: {}", digest::cut(f)))),
        Mood::Busy => Some(format!("{who} is still working")),
        Mood::Finished => Some(match &t.reply {
            Some(r) => format!("{who} finished: {}", quoted(r)),
            None => format!("{who} finished, not seen yet"),
        }),
        Mood::Idle => match &t.reply {
            Some(r) => Some(format!("{who} answered: {}", quoted(r))),
            // A harness with no reader still says where it stands.
            None if !t.read && c.who.is_some() => Some(format!("{who} is between turns")),
            None => None,
        },
    };
    out.extend(agent.map(|text| Line { kind: LineKind::Agent, text }));
    if out.len() < 3 {
        if let Some(n) = &c.needs {
            out.push(Line { kind: LineKind::Needs, text: n.clone() });
        }
    }
    if out.len() < 3 {
        if let Some(p) = plan() {
            out.push(Line { kind: LineKind::Plan, text: p });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINCE: i64 = 1_796_800_000;

    fn place(slug: &str) -> Target {
        Target::Place { repo: "/r".into(), slug: slug.into() }
    }

    fn cand(slug: &str) -> Candidate {
        Candidate { target: place(slug), where_: "proj".into(), title: slug.into(), mood: Mood::Idle, who: Some("Claude"), person: None, hint: None, failure: None, needs: None }
    }

    fn visit(slug: &str, until: i64) -> Event {
        Event { at: until - 60, until, kind: "visit".into(), target: place(slug) }
    }

    fn talk(asked: &str, at: i64, reply: &str) -> Talk {
        Talk { asked: Some((asked.into(), Some(at))), reply: Some(reply.into()), read: true }
    }

    #[test]
    fn the_recap_is_what_the_person_did_in_the_day_before_leaving_newest_first() {
        let cands: Vec<Candidate> = ["visited", "typed", "old", "agent-only", "seen"].iter().map(|s| cand(s)).collect();
        let cands = [
            cands[0].clone(),
            // Its agent worked after the prompt: that is how a place the
            // person only typed into is found to read.
            Candidate { hint: Some(SINCE - 3500), ..cands[1].clone() },
            cands[2].clone(),
            Candidate { hint: Some(SINCE - 600), ..cands[3].clone() },
            Candidate { person: Some(SINCE - 9000), ..cands[4].clone() },
        ];
        let events = [visit("visited", SINCE - 300), visit("old", SINCE - WINDOW_SECS - 600)];
        let (e, _) = build(&cands, &[], &events, SINCE, |c| match &c.target {
            Target::Place { slug, .. } if slug == "typed" => talk("fix it", SINCE - 3600, "Fixed."),
            // A prompt the agent wrote itself is not the person's: no witness.
            _ => Talk::default(),
        }, |_| None);
        let slugs: Vec<_> = e.iter().map(|x| x.title.as_str()).collect();
        assert_eq!(slugs, ["visited", "typed", "seen"], "agent activity alone, and a visit before the window, are not what the person was doing");
        assert_eq!(e[0].here, SINCE - 300);
        assert_eq!(e[1].lines, vec![Line { kind: LineKind::Asked, text: "fix it".into() }, Line { kind: LineKind::Agent, text: "Claude answered: \u{201c}Fixed.\u{201d}".into() }]);
    }

    #[test]
    fn at_most_six_entries_and_three_lines_each() {
        let cands: Vec<Candidate> = (0..9).map(|i| Candidate { needs: Some("Pull request #1: CI failing".into()), ..cand(&format!("p{i}")) }).collect();
        let events: Vec<Event> = (0..9).map(|i| visit(&format!("p{i}"), SINCE - i * 60)).collect();
        let (e, _) = build(&cands, &[], &events, SINCE, |_| talk("go", SINCE - 10, "Done."), |_| Some("Phase 1 of 2: build".into()));
        assert_eq!(e.len(), LIMIT);
        assert!(e.iter().all(|x| x.lines.len() == 3));
        assert_eq!(e[0].lines[2].kind, LineKind::Needs, "what waits on you outranks the plan");
    }

    #[test]
    fn a_missing_plan_drops_its_line_quietly() {
        let (e, _) = build(&[cand("a")], &[], &[visit("a", SINCE)], SINCE, |_| talk("go", SINCE - 10, "Done."), |_| None);
        assert_eq!(e[0].lines.len(), 2);
        let (e, _) = build(&[cand("a")], &[], &[visit("a", SINCE)], SINCE, |_| talk("go", SINCE - 10, "Done."), |_| Some("Phase 2 of 3: check".into()));
        assert_eq!(e[0].lines[2], Line { kind: LineKind::Plan, text: "Phase 2 of 3: check".into() });
    }

    /// The owner's rule: an agent that wrote nothing readable (pi, which no
    /// reader here understands; or a bad model) still gets its place on the
    /// recap, with its state.
    #[test]
    fn a_harness_with_no_readable_log_still_gets_a_state_only_entry() {
        for (mood, want) in [
            (Mood::Idle, "pi is between turns"),
            (Mood::Busy, "pi is still working"),
            (Mood::Waiting, "pi is waiting on your answer"),
            (Mood::Finished, "pi finished, not seen yet"),
        ] {
            let c = Candidate { who: Some("pi"), mood, ..cand("pi-lane") };
            let (e, _) = build(&[c], &[], &[visit("pi-lane", SINCE - 60)], SINCE, |_| Talk::default(), |_| None);
            assert_eq!(e.len(), 1, "{mood:?}: the visit alone puts it on the recap");
            assert_eq!(e[0].lines, vec![Line { kind: LineKind::Agent, text: want.into() }]);
        }
    }

    #[test]
    fn a_failed_turn_says_the_harness_own_words() {
        let c = Candidate { who: Some("Codex"), mood: Mood::Failed, failure: Some("Codex stopped with an error: model not found".into()), ..cand("cx") };
        let (e, _) = build(&[c], &[], &[visit("cx", SINCE)], SINCE, |_| Talk::default(), |_| None);
        assert_eq!(e[0].lines[0].text, "Failed: Codex stopped with an error: model not found");
        assert_eq!(e[0].state, Mood::Failed);
    }

    #[test]
    fn away_counts_only_what_the_recap_does_not_show() {
        let card = |slug: &str| Card { repo: "/r".into(), slug: slug.into(), ..Default::default() };
        let cards = [
            Card { worked: Some(SINCE + 100), seen: Some(SINCE - 10), ..card("shown") },
            Card { worked: Some(SINCE + 100), seen: Some(SINCE - 10), ..card("done-1") },
            Card { worked: Some(SINCE - 3600), ..card("done-2") },
            Card { worked: Some(SINCE - 40 * 86_400), ..card("long-ago") },
            Card { state: Some(State::Waiting), ..card("asks") },
            Card { pr: Some(digest::PrFact { number: 3, label: "CI failing", needs_you: true, updated: None }), ..card("pr") },
        ];
        let (_, away) = build(&[cand("shown")], &cards, &[visit("shown", SINCE)], SINCE, |_| Talk::default(), |_| None);
        assert_eq!(away, Away { finished: 2, waiting: 1, pr: 1 });
    }

    #[test]
    fn a_reply_first_line_skips_markup_and_code() {
        assert_eq!(first_line("\n```rust\nfn x() {}\n```\n## Done\n\nmore").as_deref(), Some("Done"));
        assert_eq!(first_line("- **Built** the row").as_deref(), Some("Built the row"));
        assert_eq!(first_line("---\n\n").as_deref(), None);
    }

    #[test]
    fn the_brief_opener_and_engine_lines_are_not_the_persons_prompts() {
        let turn = |user: &str, at: i64, reply: &str| Turn { id: String::new(), at: Some(at), user: Some(user.into()), notice: None, engine: None, reply: reply.into(), tools: vec![], truncated: false, steps: vec![] };
        // The engine's wake line (`workspacewake::line`, and the idea
        // conversation's): seen as "You asked" in the VM, 2026-12-09.
        let wake = format!("{} 1 new message for this conversation, from jf-site:idea-report-check. Read them with the messages tool. The engine typed this line; it needs no reply.]", crate::workspacechats::WAKE_PREFIX);
        let t = talk_of(&[turn("make it a recap", 10, "Ok."), turn(crate::ops::BRIEF_OPENER, 20, "Reading the brief."), turn(&wake, 30, "")]);
        assert_eq!(t.asked, Some(("make it a recap".into(), Some(10))));
        assert_eq!(t.reply.as_deref(), Some("Reading the brief."));
    }
    fn user_turn(user: &str, at: i64, reply: &str) -> Turn {
        Turn { id: String::new(), at: Some(at), user: Some(user.into()), notice: None, engine: None, reply: reply.into(), tools: vec![], truncated: false, steps: vec![] }
    }

    /// The review's item 1: MCP `send` types this label into a Codex, pi or
    /// kimi pane, and the harness records it as a user turn.
    #[test]
    fn an_mcp_send_line_is_not_the_persons_prompt() {
        let sent = "[worktrees: message from place \"(main)\", not from the user] Please rebase on main and rerun the gates.";
        assert_eq!(sent, crate::messages::send_label("(main)", "Please rebase on main and rerun the gates."), "the frame is mcp.rs's");
        let t = talk_of(&[user_turn("make it a recap", 10, "Ok."), user_turn(sent, 20, "Rebasing.")]);
        assert_eq!(t.asked, Some(("make it a recap".into(), Some(10))));
        // A person's line that quotes the label later on is still theirs.
        let quoting = format!("why did you get {sent}");
        assert_eq!(talk_of(&[user_turn(&quoting, 30, "")]).asked.map(|a| a.0), Some(quoting));
    }

    /// ... and such a line is no witness: a lane the person never touched
    /// does not enter the recap because another place messaged it.
    #[test]
    fn a_lane_only_messaged_by_another_place_adds_no_entry() {
        let sent = crate::messages::send_label("(main)", "Run the gates.");
        let c = Candidate { hint: Some(SINCE - 500), ..cand("messaged") };
        let (e, _) = build(&[c], &[], &[], SINCE, |_| talk_of(&[user_turn(&sent, SINCE - 600, "Running.")]), |_| None);
        assert!(e.is_empty(), "{e:?}");
    }

    /// The review's item 2: a turn the transcript injected (a notice) or the
    /// engine launched (an opener) is no person's prompt, whatever it says.
    #[test]
    fn notices_and_engine_openers_are_not_the_persons_prompts() {
        let notice = Turn { notice: Some(crate::turns::Notice::Interrupt), ..user_turn("[Request interrupted by user]", 20, "") };
        let start = Turn { engine: Some(crate::turns::Engine::Start), ..user_turn("Begin the chat.", 30, "Hello.") };
        let fold = Turn { engine: Some(crate::turns::Engine::Fold), ..user_turn("Fold this chat into memory.", 40, "Folded.") };
        let t = talk_of(&[user_turn("mine", 10, "Ok."), notice, start, fold]);
        assert_eq!(t.asked, Some(("mine".into(), Some(10))));
        assert_eq!(t.reply.as_deref(), Some("Folded."));
    }
    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wt-recap-core-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The review's item 2: a real Claude 2.1.316 transcript with a task
    /// notification, shell input, a peer message, an interrupt, `/compact`
    /// and its summary. None of them is "You asked", and no wrapper or
    /// system reminder reaches either line.
    #[test]
    fn a_claude_transcripts_injected_entries_reach_neither_line() {
        let dir = scratch("injected");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/transcripts/claude-2.1.316-injected.jsonl"), dir.join("s.jsonl")).unwrap();
        let card = Card { claude_dir: Some(dir.to_string_lossy().into_owned()), path: dir.join("no-place").to_string_lossy().into_owned(), ..Default::default() };
        let t = place_talk(&card);
        let (asked, _) = t.asked.clone().expect("the person's prompt");
        assert!(asked.starts_with("Use Bash to run `sleep 20; echo interrupt-probe`"), "{asked}");
        for line in [Some(asked), t.reply.clone()].into_iter().flatten() {
            for bad in ["<", "system-reminder", "continued from a previous conversation", "Compacted", "Request interrupted", "Another Claude session"] {
                assert!(!line.contains(bad), "{bad:?} in {line:?}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The review's item 3: a `claude -p` child (`entrypoint: sdk-cli`) or a
    /// Python SDK review (`sdk-py`) writes its own transcript in the same
    /// folder, often the newest. It is not the place's Claude.
    #[test]
    fn an_sdk_child_transcript_is_not_the_places() {
        let dir = scratch("sdk");
        let entry = |ep: &str, text: &str| format!("{{\"type\":\"user\",\"entrypoint\":\"{ep}\",\"timestamp\":\"2026-12-09T10:00:00Z\",\"uuid\":\"u-{ep}\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n");
        std::fs::write(dir.join("cli.jsonl"), entry("cli", "the person's own prompt")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("child.jsonl"), entry("sdk-cli", "review this diff as a security reviewer")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("py.jsonl"), entry("sdk-py", "classify the finding")).unwrap();
        let d = dir.to_string_lossy();
        assert_eq!(digest::newest_transcript(&d), Some(dir.join("cli.jsonl")));
        let card = Card { claude_dir: Some(d.into_owned()), path: dir.join("no-place").to_string_lossy().into_owned(), ..Default::default() };
        assert_eq!(place_talk(&card).asked.map(|a| a.0).as_deref(), Some("the person's own prompt"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}


