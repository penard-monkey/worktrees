//! serve's `digest` row and `worktrees digest`: the "where you left off"
//! list (`worktrees_core::digest`), with the two facts that live in this
//! crate handed down to it: the pull-request cache (`project::PR_CACHE`,
//! never a fetch from here) and the unsent drafts (`ops::scan_drafts`, one
//! `tmux` call). It reads and never writes, and starts nothing.

use std::collections::HashMap;

use worktrees_core::digest::{self, Answer, Extras, PrSource};
use worktrees_core::visits::{self, Target};
use worktrees_core::{activity, recap, registry, sysclock, tmux};

use crate::Ctx;

/// What a caller other than the host's console is told. The digest names
/// every registered project's places, and the first version is the console's
/// alone (plan, "Contract: the row").
pub const ERR_DIGEST_CONSOLE: &str = "not on this device: the digest lists every project's places, and only the host's own console may ask for it";

/// The row: `since` (epoch seconds), `limit` (default 5), `offset`.
pub fn digest(ctx: &Ctx, since: Option<i64>, limit: Option<u32>, offset: Option<u32>) -> Result<Answer, String> {
    if !ctx.is_console() {
        return Err(ERR_DIGEST_CONSOLE.to_string());
    }
    let now = sysclock::now_epoch();
    let (reg, panes, extras) = inputs()?;
    let limit = limit.map_or(digest::LIMIT_DEFAULT, |n| n as usize);
    let offset = offset.unwrap_or(0) as usize;
    let (cards, left) = digest::gather_in(&reg, now, panes.as_ref(), &extras);
    let mut a = digest::answer_in(&cards, left, now, since, limit, offset, digest::last_prompt, digest::plan_current);
    if offset == 0 {
        let (entries, away) = recap_in(ctx, &cards, now, since.unwrap_or(now));
        a.recap = Some(entries);
        a.away = Some(away);
    }
    Ok(a)
}

/// The recap (`worktrees_core::recap`) over `cards`, the visit log in the
/// engine's config directory, every workspace chat and the idea
/// conversations the person visited. Reads only; starts nothing.
pub fn recap_in(ctx: &Ctx, cards: &[digest::Card], now: i64, since: i64) -> (Vec<recap::Entry>, recap::Away) {
    let events = visits::read_at(&visits::path_in(&ctx.config_dir));
    let mut cands: Vec<recap::Candidate> = cards.iter().map(|c| recap::of_card(c, now)).collect();
    let by_place: HashMap<Target, &digest::Card> = cards.iter().map(|c| (Target::Place { repo: c.repo.clone(), slug: c.slug.clone() }, c)).collect();
    cands.extend(desk_candidates(ctx, &events, since));
    recap::build(
        &cands,
        cards,
        &events,
        since,
        |c| match &c.target {
            t @ Target::Place { .. } => by_place.get(t).map(|card| recap::place_talk(card)).unwrap_or_default(),
            Target::Chat { workspace, conv } => desk_talk(crate::workspacechats::workspace_turns(ctx, workspace.clone(), conv.clone(), Some(DESK_TURNS))),
            Target::Idea { idea, conv } => desk_talk(crate::ideasessions::idea_turns(ctx, idea.clone(), conv.clone(), Some(DESK_TURNS))),
        },
        |c| match &c.target {
            t @ Target::Place { .. } => by_place.get(t).and_then(|card| recap::plan_line(std::path::Path::new(&card.path))),
            _ => None,
        },
    )
}

/// Turns read from a workspace chat or an idea conversation.
const DESK_TURNS: u32 = 5;

/// Workspace chats (all of them; there are few) and the idea conversations
/// the person visited in the window, as candidates with their state.
fn desk_candidates(ctx: &Ctx, events: &[visits::Event], since: i64) -> Vec<recap::Candidate> {
    use worktrees_core::{ideasessions as sessions, workspacechats as chats};
    let live: std::collections::HashSet<String> = tmux::session_names().into_iter().collect();
    let io = ctx.agents.io();
    let mood = |session: &str, locus: Option<crate::agents::Locus>| -> recap::Mood {
        if !live.contains(session) {
            return recap::Mood::Idle;
        }
        match locus.map(|l| io.activity(&l).state) {
            Some(activity::State::Busy) => recap::Mood::Busy,
            Some(activity::State::Waiting) => recap::Mood::Waiting,
            _ => recap::Mood::Idle,
        }
    };
    let mut out = Vec::new();
    let wss = worktrees_core::workspaces::read_at(ctx.workspaces_file()).map(|f| f.workspaces).unwrap_or_default();
    for w in &wss {
        for c in chats::list_at(ctx.workspaces_dir(), &w.id).unwrap_or_default() {
            let session = chats::session_name(&c.id);
            let locus = crate::workspacechats::locus_of(ctx, &w.id, &c).ok();
            out.push(recap::Candidate {
                target: Target::Chat { workspace: w.id.clone(), conv: c.id.clone() },
                where_: format!("Workspace {}", w.name),
                title: c.title.clone(),
                mood: mood(&session, locus),
                who: Some(worktrees_core::provider::CLAUDE.label),
                person: None,
                hint: sysclock::parse_iso8601(&c.last_activity),
                failure: None,
                needs: None,
            });
        }
    }
    let ideas: std::collections::BTreeSet<(String, String)> = visits::last_in(events, since - recap::WINDOW_SECS, since)
        .into_iter()
        .filter_map(|(t, _)| match t {
            Target::Idea { idea, conv } => Some((idea, conv)),
            _ => None,
        })
        .collect();
    for (idea, conv) in ideas {
        let Ok((d, owned)) = crate::ideasessions::owned_at(ctx.ideas_dir(), &idea) else { continue };
        let Some((_, c)) = owned.into_iter().find(|(_, c)| c.id == conv) else { continue };
        let session = sessions::session_name(&c.id);
        let locus = crate::agents::Locus::Idea { session: session.clone(), dir: ctx.ideas_dir().to_path_buf(), session_id: c.session_id.clone() };
        out.push(recap::Candidate {
            target: Target::Idea { idea, conv },
            where_: "Idea".to_string(),
            title: if c.title.trim().is_empty() { d.title.clone() } else { format!("{} \u{b7} {}", d.title, c.title) },
            mood: mood(&session, Some(locus)),
            who: Some(worktrees_core::provider::CLAUDE.label),
            person: None,
            hint: None,
            failure: None,
            needs: None,
        });
    }
    out
}

/// A desk session's [`recap::Talk`] from its turns row's answer: the same
/// reader (`turns`) the chat draws from, person and assistant text only.
fn desk_talk(v: Result<serde_json::Value, String>) -> recap::Talk {
    let Ok(v) = v else { return recap::Talk::default() };
    let Some(turns) = v.get("turns").and_then(|t| t.as_array()) else { return recap::Talk::default() };
    let turns: Vec<worktrees_core::turns::Turn> = turns
        .iter()
        .map(|t| {
            // A notice is no person's prompt (`turns::Notice`), and an engine
            // line no person's either: neither counts as "you asked".
            let theirs = t.get("notice").is_none_or(|n| n.is_null()) && t.get("engine").is_none_or(|e| e.is_null());
            worktrees_core::turns::Turn {
                id: String::new(),
                at: t.get("at").and_then(|a| a.as_i64()),
                user: t.get("user").and_then(|u| u.as_str()).filter(|_| theirs).map(str::to_string),
                notice: None,
                engine: None,
                reply: t.get("reply").and_then(|r| r.as_str()).unwrap_or_default().to_string(),
                tools: Vec::new(),
                truncated: false,
                steps: Vec::new(),
            }
        })
        .collect();
    if turns.is_empty() {
        return recap::Talk::default();
    }
    recap::talk_of(&turns)
}

/// `note_visit`: the person has been in `target` for `dwell` seconds. The
/// console's alone; serve's clock dates it (`visits`).
pub fn note_visit(ctx: &Ctx, target: Target, dwell: i64) -> Result<(), String> {
    if !ctx.is_console() {
        return Err(ERR_DIGEST_CONSOLE.to_string());
    }
    visits::append_at(&visits::path_in(&ctx.config_dir), &target, dwell, sysclock::now_epoch()).map_err(|e| format!("the visit could not be recorded: {e}"))
}

fn inputs() -> Result<(registry::Registry, Option<tmux::PaneList>, Extras), String> {
    let reg = registry::read_strict_at(&registry::path()).map_err(|e| format!("the list of projects could not be read: {e}"))?;
    let panes = tmux::PaneList::fetch();
    let extras = Extras { prs: cached_prs(), drafts: drafts(panes.as_ref()) };
    Ok((reg, panes, extras))
}

/// The digest at `now`, from the user's registry, this process's PR cache and
/// the live panes. The CLI's answer too: a process with no cache gives no
/// pull-request reason, which is said by the absence and never fetched for.
pub fn answer(now: i64, since: Option<i64>, limit: Option<u32>, offset: Option<u32>) -> Result<Answer, String> {
    let (reg, panes, extras) = inputs()?;
    let limit = limit.map_or(digest::LIMIT_DEFAULT, |n| n as usize);
    Ok(digest::digest_in(&reg, now, panes.as_ref(), &extras, since, limit, offset.unwrap_or(0) as usize))
}

/// Every project's last good pull-request list, as the cache holds it.
fn cached_prs() -> HashMap<String, PrSource> {
    let entries = crate::project::PR_CACHE.entries.lock().unwrap_or_else(|e| e.into_inner());
    entries
        .iter()
        .filter_map(|(repo, e)| e.snap.as_ref().map(|(_, snap)| (repo.clone(), PrSource { push_owner: e.push_owner.clone(), snap: snap.clone() })))
        .collect()
}

/// Unsent text by place directory. Never logged, never shown: the digest
/// only says that there is some.
fn drafts(panes: Option<&tmux::PaneList>) -> HashMap<String, String> {
    let Some(panes) = panes else { return HashMap::new() };
    crate::ops::scan_drafts(panes).unwrap_or_default().into_iter().map(|d| (d.path, d.text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use worktrees_core::authz::{Capability, Caps, Device, DeviceId, PrincipalId};
    use worktrees_core::store::{By, LaunchedBy};

    /// A paired device holding every capability is refused in words, before
    /// anything is read.
    #[test]
    fn the_digest_is_the_consoles_alone() {
        let dir = std::env::temp_dir().join(format!("wt-digest-console-{}", std::process::id()));
        let ctx = Ctx::new(dir, std::sync::Arc::new(crate::tests::Recorder::default()));
        let caps = Caps::of(&[Capability::Read, Capability::Write, Capability::Answer, Capability::Instruct, Capability::Admin]);
        let by = By { principal: PrincipalId::new("owner"), device: Device::Paired(DeviceId::new("phone")) };
        let phone = ctx.granted(caps, false).acting_for(LaunchedBy { by, cross_project: None });
        assert!(!phone.is_console());
        assert_eq!(digest(&phone, None, None, None).unwrap_err(), ERR_DIGEST_CONSOLE);
        let target = Target::Place { repo: "/r".into(), slug: "s".into() };
        assert_eq!(note_visit(&phone, target, 30).unwrap_err(), ERR_DIGEST_CONSOLE, "nor may it write where the person was");
    }

    /// A chat's start or fold opener, and an idea's start opener, reach the
    /// recap only through the turns row's answer: its `engine` and `notice`
    /// fields are what keep them from reading as "You asked". Serialized
    /// from real `Turn`s, so the shape is the row's own.
    #[test]
    fn a_desk_sessions_engine_lines_and_notices_are_not_the_persons() {
        use worktrees_core::turns::{Engine, Notice, Turn};
        let turn = |user: &str, at: i64, reply: &str| Turn { id: "t".into(), at: Some(at), user: Some(user.into()), notice: None, engine: None, reply: reply.into(), tools: vec![], truncated: false, steps: vec![] };
        let turns = vec![
            turn("plan the release", 10, "Planned."),
            Turn { engine: Some(Engine::Start), ..turn("Begin.", 20, "Hello.") },
            Turn { engine: Some(Engine::Fold), ..turn("Fold into memory.", 30, "Folded.") },
            Turn { notice: Some(Notice::Interrupt), ..turn("[Request interrupted by user]", 40, "") },
        ];
        let t = desk_talk(Ok(serde_json::json!({ "turns": turns })));
        assert_eq!(t.asked, Some(("plan the release".into(), Some(10))));
        assert_eq!(t.reply.as_deref(), Some("Folded."));
    }

    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wt-recap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The console's visit lands in ITS config directory's log (a test's own,
    /// never the user's), dated by serve.
    #[test]
    fn a_visit_is_logged_in_the_engines_config_dir() {
        let dir = scratch("visit");
        let ctx = Ctx::new(dir.clone(), std::sync::Arc::new(crate::tests::Recorder::default()));
        let target = Target::Chat { workspace: "w".into(), conv: "c".into() };
        note_visit(&ctx, target.clone(), 40).unwrap();
        let ev = visits::read_at(&visits::path_in(&dir));
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].target, target);
        assert_eq!(ev[0].until - ev[0].at, 40);
        assert!(note_visit(&ctx, Target::Idea { idea: String::new(), conv: "c".into() }, 1).is_err());
    }

    /// A place visited in the day before leaving, whose agent's log nobody
    /// reads here, is on the recap with its state; one visited before that
    /// day is not; and the recap never reads an idea that is not there.
    #[test]
    fn the_recap_reads_the_visit_log_and_tolerates_what_is_gone() {
        let dir = scratch("recap");
        let ctx = Ctx::new(dir.clone(), std::sync::Arc::new(crate::tests::Recorder::default()))
            .with_workspaces_file(dir.join("workspaces.json"))
            .with_workspaces_dir(dir.join("ws"))
            .with_ideas_dir(dir.join("ideas"));
        let since = 1_796_800_000;
        let log = visits::path_in(&dir);
        let place = |slug: &str| Target::Place { repo: "/r".into(), slug: slug.into() };
        visits::append_at(&log, &place("today"), 600, since - 3600).unwrap();
        visits::append_at(&log, &place("last-week"), 600, since - 7 * 86_400).unwrap();
        visits::append_at(&log, &Target::Idea { idea: "01GONE".into(), conv: "c".into() }, 600, since - 60).unwrap();
        let card = |slug: &str| digest::Card { project: "p".into(), repo: "/r".into(), slug: slug.into(), path: dir.join(slug).to_string_lossy().into_owned(), provider: Some("pi"), state: Some(activity::State::Idle), ..Default::default() };
        let (entries, _) = recap_in(&ctx, &[card("today"), card("last-week")], since + 10 * 3600, since);
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0].target, place("today"));
        assert_eq!(entries[0].here, since - 3600);
        assert_eq!(entries[0].lines, vec![recap::Line { kind: recap::LineKind::Agent, text: "pi is between turns".into() }]);
    }
}
