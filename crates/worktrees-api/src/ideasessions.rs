//! The idea-session rows (`docs/proposals/idea-board-phases.md` §7.3,
//! phase S): conversations with Claude about one idea, and the chat that
//! drives them.
//!
//! Every row is addressed by the idea's id and, past the list and the start,
//! a conversation id from that idea's record (`worktrees_core::ideasessions`).
//! Serve declares them `HostConsole` on the objects `idea(id)` and
//! `idea_conv(conv, id)`: ideas are desktop only, so no device grant reaches
//! them.
//!
//! **The chat rows reuse the agent rows' bodies** (`agents::*_at`) on a
//! [`Locus::Idea`]: the same screen reads, proofs and paste, the same
//! `typed_line_ok` and empty-composer and no-prompt checks for `idea_send`
//! and `idea_answer_text` — `agent_send`'s path with a second, console-only
//! door (C14) — and one lock per conversation where a place has the place
//! lock. Attachments are stored in the conversation's folder and sent
//! through the same console door. These chats take no slash commands.
//!
//! **An ended conversation still reads**: its transcript is found by the
//! session id the record chose before the launch, so `idea_turns` answers
//! with `ended: true` (or says the transcript is no longer on disk).

use serde::Serialize;
use serde_json::{json, Value};
use worktrees_core::ideasessions::{self as sessions, Conversation, Start};
use worktrees_core::{activity, ideas, tmux};

use crate::agents::{self, Locus};
use crate::Ctx;

/// The conversation `conv` of the idea `id`, as a locus the agent bodies run
/// on.
fn locus(ctx: &Ctx, id: &str, conv: &str) -> Result<Locus, String> {
    let c = sessions::find_at(ctx.ideas_dir(), id, conv)?;
    Ok(Locus::Idea { session: sessions::session_name(&c.id), dir: ctx.ideas_dir().to_path_buf(), session_id: c.session_id })
}

/// The engine's wake line into the conversation's own session (`ideawake`):
/// `agents::wake_at`, which is `idea_send`'s body plus an idle check.
pub(crate) fn idea_wake(ctx: &Ctx, id: &str, conv: &str, line: String) -> Result<Value, String> {
    agents::wake_at(ctx, &locus(ctx, id, conv)?, sessions::session_name(conv), line)
}

/// One conversation as the list shows it.
#[derive(Serialize)]
pub struct Listed {
    #[serde(flatten)]
    pub conversation: Conversation,
    /// The idea whose record holds it: the idea asked for, or an id merged
    /// into it (its conversations stay in their own record). Every
    /// conversation row is addressed by this id.
    pub owner: String,
    /// Its tmux session.
    pub session: String,
    /// `running` (its session is up), `busy`, `waiting` (on the person) or
    /// `ended` (no session: closed, or its Claude exited).
    pub state: &'static str,
}

fn state_of(live: bool, a: &activity::Activity) -> &'static str {
    match (live, a.state) {
        (false, _) => "ended",
        (true, activity::State::Busy) => "busy",
        (true, activity::State::Waiting) => "waiting",
        (true, _) => "running",
    }
}

/// `idea_conversations`: the idea's conversations, newest first, each with
/// its state.
pub fn idea_conversations(ctx: &Ctx, id: String) -> Result<Value, String> {
    let (_, owned) = owned_at(ctx.ideas_dir(), &id)?;
    let live = tmux::session_names();
    let rows: Vec<Listed> = owned.into_iter().map(|(owner, c)| listed(ctx, &live, owner, c)).collect();
    Ok(json!({ "id": id, "conversations": rows }))
}

/// A conversation with its state: `ended` unless its session is in `live`.
fn listed(ctx: &Ctx, live: &[String], owner: String, c: Conversation) -> Listed {
    let session = sessions::session_name(&c.id);
    let up = live.contains(&session);
    let a = if up {
        ctx.agents.io().activity(&Locus::Idea { session: session.clone(), dir: ctx.ideas_dir().to_path_buf(), session_id: c.session_id.clone() })
    } else {
        activity::Activity::none()
    };
    Listed { state: state_of(up, &a), session, owner, conversation: c }
}

/// The live idea `id` names (a merged-away id resolves) and its
/// conversations: its own record's and those of every id merged into it,
/// each with the idea whose record holds it, newest first.
pub fn owned_at(root: &std::path::Path, id: &str) -> Result<(ideas::Idea, Vec<(String, Conversation)>), String> {
    let idx = ideas::list_at(root)?;
    let d = idx.resolve(id)?.clone();
    let live = d.id.clone().unwrap_or_default();
    let mut out = Vec::new();
    for owner in std::iter::once(live.clone()).chain(idx.absorbed_into(&live)) {
        out.extend(sessions::list_at(root, &owner)?.into_iter().map(|c| (owner.clone(), c)));
    }
    out.sort_by(|a, b| b.1.id.cmp(&a.1.id));
    Ok((d, out))
}

/// One idea a workspace links, and its conversations: what the workspace's
/// Chats list shows beside its own chats (`docs/proposals/ideas-and-workspaces.md`,
/// slice 1). A reference, never a copy: the conversation stays the idea's.
#[derive(Serialize)]
pub struct WsIdea {
    /// The live idea.
    pub idea: String,
    /// The id the workspace holds (its own, or one merged into it).
    pub held: String,
    pub title: String,
    pub conversations: Vec<Listed>,
}

/// The ideas workspace `ws` links, in its order, each once (two held ids
/// that resolve to one idea are one entry), with their conversations. An id
/// that resolves to nothing (a removed idea) is left out: the workspace's
/// Ideas tab says so.
pub fn workspace_idea_conversations_in(ctx: &Ctx, ws: &str, live: &[String]) -> Result<Vec<WsIdea>, String> {
    let file = worktrees_core::workspaces::read_at(ctx.workspaces_file())?;
    let w = file.workspaces.iter().find(|w| w.id == ws).ok_or_else(|| format!("no workspace {ws}"))?;
    let mut out: Vec<WsIdea> = Vec::new();
    for held in &w.ideas {
        let Ok((d, owned)) = owned_at(ctx.ideas_dir(), held) else { continue };
        let idea = d.id.clone().unwrap_or_default();
        if d.kind == ideas::Kind::Plan || out.iter().any(|x| x.idea == idea) {
            continue;
        }
        let conversations = owned.into_iter().map(|(owner, c)| listed(ctx, live, owner, c)).collect();
        out.push(WsIdea { idea, held: held.clone(), title: d.title.clone(), conversations });
    }
    Ok(out)
}

/// `workspace_idea_conversations`: [`workspace_idea_conversations_in`] with
/// the sessions tmux has now. Console only: nothing of it reaches a device.
pub fn workspace_idea_conversations(ctx: &Ctx, id: String) -> Result<Value, String> {
    let ideas = workspace_idea_conversations_in(ctx, &id, &tmux::session_names())?;
    Ok(json!({ "id": id, "ideas": ideas }))
}

/// `idea_conversation_start`: a new conversation on the idea — the history
/// copy, `start.md`, the record (with the session id) and then the launch.
/// A refused launch (the live-agent limit, a Claude below the floor) leaves
/// nothing behind but the history copy.
pub fn idea_conversation_start(ctx: &Ctx, id: String) -> Result<Value, String> {
    let (c, session) = sessions::start_at(ctx.ideas_dir(), &id)?;
    Ok(json!({ "id": id, "conversation": c, "session": session }))
}

/// `idea_conversation_resume`: launch an ended conversation again,
/// `--resume '<its session id>'` under the same tmux name, with no opener.
pub fn idea_conversation_resume(ctx: &Ctx, id: String, conv: String) -> Result<Value, String> {
    let session = sessions::launch_at(ctx.ideas_dir(), &id, &conv, Start::Resume)?;
    Ok(json!({ "id": id, "conv": conv, "session": session }))
}

/// `idea_conversation_close`: end its tmux session. The record and Claude's
/// transcript stay.
pub fn idea_conversation_close(ctx: &Ctx, id: String, conv: String) -> Result<Value, String> {
    sessions::find_at(ctx.ideas_dir(), &id, &conv)?;
    let was = sessions::close(&conv)?;
    Ok(json!({ "id": id, "conv": conv, "closed": was }))
}

/// `idea_conversation_remove`: close it if it runs, then forget it — its
/// record entry and its folder. Claude's transcript is Claude's file.
pub fn idea_conversation_remove(ctx: &Ctx, id: String, conv: String) -> Result<Value, String> {
    sessions::find_at(ctx.ideas_dir(), &id, &conv)?;
    sessions::close(&conv)?;
    sessions::remove_at(ctx.ideas_dir(), &id, &conv)?;
    Ok(json!({ "id": id, "conv": conv, "removed": true }))
}

/// `idea_conversation_rename`: a new title, one line.
pub fn idea_conversation_rename(ctx: &Ctx, id: String, conv: String, title: String) -> Result<Value, String> {
    let c = sessions::rename_at(ctx.ideas_dir(), &id, &conv, &title)?;
    Ok(json!({ "id": id, "conversation": c }))
}

/// Close every live conversation of idea `id`: what removing the idea does
/// first, so no Claude keeps talking about a file that is gone.
pub fn close_all(ctx: &Ctx, id: &str) {
    if let Ok(list) = sessions::list_at(ctx.ideas_dir(), id) {
        for c in list {
            if let Err(e) = sessions::close(&c.id) {
                crate::log::warn(&format!("idea {id}: could not close conversation {}: {e}", c.id));
            }
        }
    }
}

// ── the chat: the agent rows' bodies on the conversation ────────────────────

/// The conversation's transcript, for a client that reads further back than a
/// row.
pub fn conversation_log(ctx: &Ctx, id: &str, conv: &str) -> Result<agents::DeskLog, String> {
    Ok(agents::desk_log(&locus(ctx, id, conv)?, vec![sessions::start_opener(id, conv)]))
}

pub fn idea_turns(ctx: &Ctx, id: String, conv: String, n: Option<u32>) -> Result<Value, String> {
    agents::turns_at(ctx, &locus(ctx, &id, &conv)?, None, n, &[sessions::start_opener(&id, &conv)])
}

pub fn idea_turn_text(ctx: &Ctx, id: String, conv: String, turn_id: String) -> Result<Value, String> {
    agents::turn_text_at(ctx, &locus(ctx, &id, &conv)?, turn_id, &[sessions::start_opener(&id, &conv)])
}

pub fn idea_tool_call(ctx: &Ctx, id: String, conv: String, call_id: String) -> Result<Value, String> {
    agents::tool_call_at(ctx, &locus(ctx, &id, &conv)?, call_id)
}

pub fn idea_prompt(ctx: &Ctx, id: String, conv: String) -> Result<Value, String> {
    agents::prompt_at(ctx, &locus(ctx, &id, &conv)?, None)
}

pub fn idea_answer(ctx: &Ctx, id: String, conv: String, choice: u32, fingerprint: String) -> Result<Value, String> {
    agents::answer_at(ctx, &locus(ctx, &id, &conv)?, choice, fingerprint, None)
}

pub fn idea_answer_text(ctx: &Ctx, id: String, conv: String, choice: u32, fingerprint: String, text: String) -> Result<Value, String> {
    agents::answer_text_at(ctx, &locus(ctx, &id, &conv)?, choice, fingerprint, text, None)
}

pub fn idea_answer_many(ctx: &Ctx, id: String, conv: String, choices: Vec<u32>, fingerprint: String) -> Result<Value, String> {
    agents::answer_many_at(ctx, &locus(ctx, &id, &conv)?, choices, fingerprint, None)
}

/// Store a file in a conversation and answer with its path from Claude's cwd.
pub fn idea_attach(ctx: &Ctx, id: String, conv: String, name: String, data: String) -> Result<Value, String> {
    let bytes = worktrees_core::attach::decode(&data)?;
    let stored = sessions::put_attachment_at(ctx.ideas_dir(), &id, &conv, &name, &bytes)?;
    Ok(agents::attached_json(stored, &bytes))
}

/// `idea_send`: `agent_send`'s body, into the conversation's own session.
pub fn idea_send(ctx: &Ctx, id: String, conv: String, text: String) -> Result<Value, String> {
    let at = locus(ctx, &id, &conv)?;
    let Locus::Idea { session, .. } = &at else { unreachable!() };
    let session = session.clone();
    agents::send_at(ctx, &at, session, text)
}

pub fn idea_interrupt(ctx: &Ctx, id: String, conv: String) -> Result<Value, String> {
    agents::interrupt_at(ctx, &locus(ctx, &id, &conv)?, None)
}

/// `idea_term_open`: attach a terminal to the conversation's own session, as
/// `term_open` attaches one to a place's. The session is the record's, never
/// the client's string; `term_open` refuses one that is not running. Answers
/// the session and the attach's id, which the `term_*` rows then take.
pub fn idea_term_open(ctx: &Ctx, id: String, conv: String, cols: u16, rows: u16, on_bytes: std::sync::Arc<dyn crate::ByteSink>) -> Result<(String, u32), String> {
    let c = sessions::find_at(ctx.ideas_dir(), &id, &conv)?;
    let session = sessions::session_name(&c.id);
    let term = crate::term::term_open(session.clone(), cols, rows, on_bytes, &ctx.terminals)?;
    Ok((session, term))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The snapshot's agent rows (the nav's dots and agent cell,
    /// `list_places`, the agent rows' lanes) find a place's agents through
    /// `agent_session_names`: an idea conversation is never one of them,
    /// even with its pane inside the place.
    #[test]
    fn a_places_agent_rows_never_list_an_idea_session() {
        let idea = sessions::session_name(&worktrees_core::ulid::new());
        let panes = tmux::PaneList::from_panes(vec![tmux::Pane {
            session: idea.clone(),
            path: "/r/repo".into(),
            cmd: "claude".into(),
            id: Some("%3".into()),
            ..tmux::Pane::default()
        }]);
        let rows = crate::workspace::agent_session_names(Some(&panes), "repo-(main)", "repo-(main)", false, "/r/repo", Some("/r/repo/.worktrees"));
        assert!(rows.iter().all(|(_, name, up)| !up && *name != idea), "{:?}", rows.iter().map(|r| (&r.1, r.2)).collect::<Vec<_>>());
    }

    /// No lanes and a transcript that reads, or none on disk.
    struct Ended(Option<Vec<String>>);

    impl agents::AgentIo for Ended {
        fn lanes(&self, _: &Locus) -> Vec<agents::Lane> {
            Vec::new()
        }
        fn activity(&self, _: &Locus) -> activity::Activity {
            activity::Activity::none()
        }
        fn capture(&self, _: &agents::Lane) -> Option<String> {
            panic!("an ended conversation has no screen to read")
        }
        fn press(&self, _: &agents::Lane, _: tmux::Key) -> Result<(), String> {
            panic!("no key reaches an ended conversation")
        }
        fn paste(&self, _: &agents::Lane, _: &str) -> Result<(), String> {
            panic!("no text reaches an ended conversation")
        }
        fn deliver(&self, _: &Locus, _: &agents::Lane, _: &str) -> Result<worktrees_core::harness::SendOutcome, String> {
            panic!("no text reaches an ended conversation")
        }
        fn transcript(&self, at: &Locus, lane: &agents::Lane) -> Result<Vec<String>, String> {
            assert!(matches!(at, Locus::Idea { .. }) && lane.pane.is_empty(), "read by id, through no pane");
            self.0.clone().ok_or_else(|| agents::ERR_TRANSCRIPT_GONE.to_string())
        }
        fn asked(&self, _: &agents::Lane) -> Vec<worktrees_core::pending::Asked> {
            Vec::new()
        }
        fn forget(&self, _: &agents::Lane, _: worktrees_core::pending::Forget) {}
        fn plan_file(&self, _: &str) -> Option<(String, String)> {
            None
        }
        fn codex_models(&self) -> Vec<(String, usize)> {
            Vec::new()
        }
        fn commands_of(&self, _: &Locus, _: &agents::Lane) -> (Option<String>, Vec<worktrees_core::slash::Command>) {
            (None, Vec::new())
        }
        fn command(&self, _: &agents::Lane, _: &str, _: &str) -> Result<worktrees_core::harness::SendOutcome, String> {
            panic!("no commands")
        }
        fn terminal_activity(&self, _: &agents::Lane) -> Result<u64, String> {
            Err("none".into())
        }
        fn sleep(&self, _: u64) {}
    }

    /// An ENDED conversation reads read-only from its transcript, found by
    /// the record's session id (`ended: true`); one Claude has since pruned
    /// says so in words. A send into it is refused before any pane is
    /// touched, and a place's chat with no lane is unchanged ("no agent").
    #[test]
    fn an_ended_conversation_reads_from_its_transcript_and_takes_no_text() {
        let dir = std::env::temp_dir().join(format!("wt-idea-ended-{}", worktrees_core::ulid::new()));
        let ideas = dir.join("ideas");
        let id = worktrees_core::ideas::create_at(&ideas, "Talk").unwrap().idea.id.unwrap();
        let conv = sessions::prepare_at(&ideas, &id).unwrap();
        let fixture = include_str!("../../worktrees-core/tests/fixtures/transcripts/claude-2.1.309.jsonl");
        let lines: Vec<String> = fixture.lines().map(str::to_string).collect();
        let ctx = |io: Ended| crate::Ctx::new(dir.join("cfg"), std::sync::Arc::new(crate::tests::Recorder::default())).with_agents(agents::Agents::new(std::sync::Arc::new(io))).with_ideas_dir(ideas.clone());
        let t = idea_turns(&ctx(Ended(Some(lines))), id.clone(), conv.id.clone(), None).unwrap();
        assert_eq!(t["ended"], json!(true), "{t}");
        assert!(!t["turns"].as_array().unwrap().is_empty(), "{t}");
        // Its own opener is the engine's, short and whole, and the same words
        // of another conversation's are not.
        let said = |u: &str, id: &str| json!({ "type": "user", "uuid": id, "timestamp": "2027-01-15T08:00:05Z", "message": { "role": "user", "content": u } }).to_string();
        for (c, want) in [(conv.id.clone(), json!("start")), (worktrees_core::ulid::new(), Value::Null)] {
            let lines = vec![said(&sessions::opener(&id, &c), "u-1"), said("Hello", "u-2")];
            let t = idea_turns(&ctx(Ended(Some(lines.clone()))), id.clone(), conv.id.clone(), None).unwrap();
            assert_eq!((&t["turns"][0]["engine"], &t["turns"][1]["engine"]), (&want, &Value::Null), "{t}");
            let t = idea_turn_text(&ctx(Ended(Some(lines))), id.clone(), conv.id.clone(), "u-1".into()).unwrap();
            assert_eq!(t["turn"]["engine"], want, "{t}");
        }
        let gone = idea_turns(&ctx(Ended(None)), id.clone(), conv.id.clone(), None).unwrap();
        assert_eq!((gone["ended"].clone(), gone["reason"].clone()), (json!(true), json!(agents::ERR_TRANSCRIPT_GONE)));
        assert!(idea_send(&ctx(Ended(None)), id.clone(), conv.id.clone(), "hello".into()).is_err());
        assert!(idea_turns(&ctx(Ended(None)), id.clone(), worktrees_core::ulid::new(), None).is_err(), "a conversation the record lacks");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_conversation_reads_ended_without_a_session_and_its_activity_with_one() {
        let busy = activity::Activity { state: activity::State::Busy, ..activity::Activity::none() };
        let waiting = activity::Activity { state: activity::State::Waiting, ..activity::Activity::none() };
        assert_eq!(state_of(false, &busy), "ended");
        assert_eq!(state_of(true, &busy), "busy");
        assert_eq!(state_of(true, &waiting), "waiting");
        assert_eq!(state_of(true, &activity::Activity::none()), "running");
    }
    /// Slice 1: an idea's conversations show in every workspace that links
    /// it, by reference. One recorded under an id merged into the idea is
    /// the idea's too, addressed by its own owner; unlinking one workspace
    /// leaves the other's.
    #[test]
    fn a_linked_ideas_conversations_show_in_every_workspace_that_links_it() {
        use worktrees_core::workspaces as store;
        let dir = std::env::temp_dir().join(format!("wt-idea-ws-{}", worktrees_core::ulid::new()));
        let ideas = dir.join("ideas");
        let wsf = dir.join("workspaces.json");
        let a = worktrees_core::ideas::create_at(&ideas, "Jellyfin Sharing").unwrap().idea.id.unwrap();
        let b = worktrees_core::ideas::create_at(&ideas, "Home server GPU").unwrap().idea.id.unwrap();
        let other = worktrees_core::ideas::create_at(&ideas, "Other").unwrap().idea.id.unwrap();
        let ca = sessions::prepare_at(&ideas, &a).unwrap();
        let cb = sessions::prepare_at(&ideas, &b).unwrap();
        let co = sessions::prepare_at(&ideas, &other).unwrap();
        let w1 = store::create_at(&wsf, "Jellyfin").unwrap().id;
        let w2 = store::create_at(&wsf, "Homelab").unwrap().id;
        let empty = store::create_at(&wsf, "Empty").unwrap().id;
        store::link_idea_at(&wsf, &w1, &a).unwrap();
        // Held by b's own id, linked before the merge, and by a's too: one entry.
        store::link_idea_at(&wsf, &w2, &b).unwrap();
        store::link_idea_at(&wsf, &w2, &a).unwrap();
        worktrees_core::ideas::merge_at(&ideas, &a, &b, None, None, None).unwrap();
        let ctx = crate::Ctx::new(dir.join("cfg"), std::sync::Arc::new(crate::tests::Recorder::default()))
            .with_agents(agents::Agents::new(std::sync::Arc::new(Ended(None))))
            .with_ideas_dir(ideas.clone())
            .with_workspaces_file(wsf.clone());
        let live = vec![sessions::session_name(&ca.id)];
        let shape = |ws: &str| -> Vec<(String, String, Vec<(String, String, &'static str)>)> {
            workspace_idea_conversations_in(&ctx, ws, &live)
                .unwrap()
                .into_iter()
                .map(|i| (i.idea, i.held, i.conversations.into_iter().map(|c| (c.owner, c.conversation.id, c.state)).collect()))
                .collect()
        };
        let mut both = vec![(a.clone(), ca.id.clone(), "running"), (b.clone(), cb.id.clone(), "ended")];
        both.sort_by(|x, y| y.1.cmp(&x.1));
        assert_eq!(shape(&w1), vec![(a.clone(), a.clone(), both.clone())]);
        assert_eq!(shape(&w2), vec![(a.clone(), b.clone(), both.clone())], "the same conversations, once, by the first id it holds");
        assert!(shape(&empty).is_empty());
        assert!(!shape(&w1)[0].2.iter().any(|c| c.1 == co.id), "another idea's conversation is not shown");
        // Each is addressed by its owner, as the Ideas window's rows take it.
        let listed = idea_conversations_in_owned(&ideas, &a);
        assert_eq!(listed, both.iter().map(|c| (c.0.clone(), c.1.clone())).collect::<Vec<_>>());
        store::unlink_idea_at(&wsf, &w1, &a).unwrap();
        assert!(shape(&w1).is_empty(), "unlinked here");
        assert_eq!(shape(&w2).len(), 1, "and still there");
        assert!(workspace_idea_conversations_in(&ctx, "nope", &live).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn idea_conversations_in_owned(root: &std::path::Path, id: &str) -> Vec<(String, String)> {
        owned_at(root, id).unwrap().1.into_iter().map(|(o, c)| (o, c.id)).collect()
    }
}
