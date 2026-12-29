//! What a client asks to have removed waits for the person
//! (`docs/proposals/remote-mcp.md` §5.4).
//!
//! A client's word that the user agreed decides nothing. Its ask is kept here
//! with the state of what it names, and the owner presses Remove or Keep in
//! the app ([`Host::removal_decide`], a console row: no tool and no command
//! does it). The state is read again at the press; if it moved, nothing goes
//! and the owner is shown the new one. The removal then runs as the client,
//! through the row it always took, so its grant and git's own refusal hold.
//!
//! One case asks nobody: a lane whose work is proved merged, by auto-clean's
//! own rule and act (`worktrees_api::autoclean::finish`).
//!
//! In memory only: a serve that restarts forgets what waited, and nothing is
//! removed. A request's id names its target, so a client that asks about one
//! this serve does not know is told what became of the target.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};
use worktrees_core::authz::DeviceId;
use worktrees_core::{autoclean, sysclock};

use super::clock::Moment;
use super::desks;
use super::tools::{self, text, At, Reach};
use super::{Host, Session};
use crate::mcp::clip;

pub const WAIT_FOR: Duration = Duration::from_secs(24 * 3600);
/// What one client may have waiting: the owner reads each.
pub const WAITING_MAX: usize = 20;
/// Answers kept for a client to read, the oldest dropped first.
const ANSWERS_MAX: usize = 50;

/// The event the app reads the state again at: no payload.
pub const EVENT: &str = "remote_mcp:changed";

const SAY_WAITS: &str = "Nothing is removed yet. Worktrees is asking the user, who decides on their computer: Settings → Remote → Remote MCP. Tell them, and look later with removal_status.";

#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    /// `<project>:<slug>`.
    Place(String),
    Idea(String),
    Workspace(String),
}

impl What {
    fn kind(&self) -> &'static str {
        match self {
            What::Place(_) => "place",
            What::Idea(_) => "idea",
            What::Workspace(_) => "workspace",
        }
    }

    fn target(&self) -> &str {
        match self {
            What::Place(t) | What::Idea(t) | What::Workspace(t) => t,
        }
    }

    fn tool(&self) -> &'static str {
        match self {
            What::Place(_) => "remove_worktree",
            What::Idea(_) => "idea_remove",
            What::Workspace(_) => "workspace_remove",
        }
    }
}

#[derive(Clone, PartialEq)]
enum Stage {
    Waiting,
    /// Pressed, and being removed.
    Working,
    /// What the client is told.
    Over(Value),
}

#[derive(Clone)]
struct Request {
    id: String,
    client: DeviceId,
    name: String,
    what: What,
    /// What the owner is shown, and `seen` its digest: a press names it.
    state: Value,
    seen: String,
    /// Why it did not go by itself, for a lane.
    why: Option<String>,
    asked_at: i64,
    until: Moment,
    stage: Stage,
    /// The state the owner chose to keep ([`kept_as`]).
    kept: Option<String>,
}

#[derive(Default)]
pub struct Removals {
    all: Mutex<Vec<Request>>,
    /// Remote MCP is off: nothing is filed. Changed and read under `all`.
    closed: std::sync::atomic::AtomicBool,
    /// Run once: as the next press is carried out, or just before the next
    /// request is filed.
    #[cfg(test)]
    pub(super) meanwhile: Mutex<Option<Meanwhile>>,
}

#[cfg(test)]
pub(super) type Meanwhile = Box<dyn FnOnce(&Host) + Send>;

const OFF: &str = "nothing was removed: Remote MCP was turned off";
const KEPT: &str = "The user chose to keep it. Nothing was removed: do not ask again unless they tell you to. They can remove it themselves in Worktrees.";

fn digest(state: &Value) -> String {
    super::book::hash(&state.to_string())[..16].to_string()
}

/// What must change before an app may ask again about what was kept: a place's
/// commit or files. Nothing does for an idea or a workspace, whose text and
/// record the app writes itself.
fn kept_as(state: &Value) -> String {
    match state["kind"].as_str() {
        Some("place") => digest(&json!([state["born"], state["tip"], state["uncommitted"], state["ignored"]])),
        _ => String::new(),
    }
}

/// A place made again under the same name is another place.
fn birth(at: &At) -> String {
    autoclean::born_of(at.dir()).map_or_else(|| "0".into(), |b| format!("{b:x}"))
}

/// What is there now, or why a client may not have it removed.
fn state_of(h: &Host, s: &Session, what: &What) -> Result<Value, String> {
    let r = Reach::of(h, s);
    Ok(match what {
        What::Place(address) => {
            let at = r.place(address)?;
            let dir = at.dir();
            json!({
                "kind": "place", "name": at.address, "branch": at.branch(), "tip": autoclean::tip_of(dir), "born": birth(&at),
                "uncommitted": autoclean::dirty_files(dir), "unheld": worktrees_core::unheld::count(&at.project, dir), "ignored": tools::ignored(dir), "agent": at.agent(),
            })
        }
        What::Idea(id) => {
            r.ideas()?;
            let d = desks::own_idea(h, s, id)?;
            json!({ "kind": "idea", "name": clip(d["title"].as_str().unwrap_or_default(), 120), "mtime_ms": d["mtime_ms"] })
        }
        What::Workspace(id) => {
            let w = r.workspace(h, id)?;
            json!({ "kind": "workspace", "name": clip(&w.name, 120), "was": h.book.renamed_from(&w.id, &w.name).map(|n| clip(&n, 120)), "projects": r.names(&w), "record": digest(&json!(w)) })
        }
    })
}

/// Whether `client` may still have `what` removed.
fn may(h: &Host, client: &DeviceId, what: &What) -> bool {
    if !h.book.live(client) || !tools::offered(&h.book.grant(client), h.book.removes(client)).iter().any(|t| t["name"] == what.tool()) {
        return false;
    }
    let r = Reach::by(h, client);
    match what {
        What::Place(a) => a.split_once(':').is_some_and(|(p, _)| r.has_project(p)),
        What::Idea(_) => r.ideas().is_ok(),
        What::Workspace(id) => r.workspace(h, id).is_ok(),
    }
}

impl Host {
    /// `remove_worktree`, `idea_remove` and `workspace_remove`.
    pub(super) fn ask_removal(&self, s: &Session, name: &str, a: &Value) -> Result<Value, String> {
        self.recorded().map_err(|e| tools::said(&e))?;
        let what = match name {
            "remove_worktree" => What::Place(text(a, "place")?.trim().to_string()),
            "idea_remove" => What::Idea(text(a, "idea")?.trim().to_string()),
            // By its id, which a new name does not change.
            _ => What::Workspace(Reach::of(self, s).workspace(self, text(a, "workspace")?)?.id),
        };
        let mut lane = None;
        if let What::Place(address) = &what {
            let at = Reach::of(self, s).place(address)?;
            if at.is_main() {
                return Err("(main) is the project itself, not a place to remove".into());
            }
            match autoclean::dirty_files(at.dir()) {
                Some(0) => {}
                Some(_) => return Err("nothing was removed: the place has uncommitted changes. Its agent can commit them, or the user can remove it in the app".into()),
                None => return Err("nothing was removed: git could not say whether the place has uncommitted changes".into()),
            }
            tools::all_held(&at)?;
            lane = Some(at);
        }
        let state = state_of(self, s, &what)?;
        self.prune_removals();
        let kept = kept_as(&state);
        // Before the lane's own proof: a no holds against that too.
        if let Some(v) = self.kept(&s.id, &what, &kept)? {
            return Ok(v);
        }
        let mut why = None;
        if let Some(at) = &lane {
            match self.finished_lane(s, at) {
                Ok(v) => return Ok(v),
                Err(e) => why = Some(e),
            }
        }
        let made = match &what {
            What::Place(_) => state["born"].as_str().unwrap_or("0").to_string(),
            _ => "0".into(),
        };
        let seen = digest(&state);
        let app = self.app_name(&s.id);
        #[cfg(test)]
        self.meanwhile();
        let id = {
            let mut all = self.removals.all.lock().unwrap();
            // A call that was on its way when it went off files nothing.
            if self.removals_closed() {
                return Err(OFF.into());
            }
            // Asked again, it is the same request, shown as it is now.
            if let Some(r) = all.iter_mut().find(|r| r.client == s.id && r.what == what && r.stage != Stage::Working && !matches!(r.stage, Stage::Over(_))) {
                (r.state, r.seen, r.why) = (state, seen, why);
                r.id.clone()
            } else {
                if all.iter().filter(|r| r.client == s.id && r.stage == Stage::Waiting).count() >= WAITING_MAX {
                    return Err(format!("nothing was removed: {WAITING_MAX} removals already wait for the user"));
                }
                let id = format!("{}/{}/{made}-{}", what.kind(), what.target(), &worktrees_core::ulid::new()[16..]);
                self.audit.mcp("removal_asked", json!({ "client": s.id.as_str(), "name": app, "what": what.kind(), "target": what.target() }));
                all.push(Request { id: id.clone(), client: s.id.clone(), name: app, what, state, seen, why, asked_at: sysclock::now_epoch(), until: Moment::now() + WAIT_FOR, stage: Stage::Waiting, kept: None });
                id
            }
        };
        self.ctx.emit(EVENT, Value::Null);
        Ok(json!({ "removed": false, "waiting": true, "request": id, "say": SAY_WAITS }))
    }

    /// What `client` is told about something the owner kept as it still is.
    fn kept(&self, client: &DeviceId, what: &What, state: &str) -> Result<Option<Value>, String> {
        let all = self.removals.all.lock().unwrap();
        if self.removals_closed() {
            return Err(OFF.into());
        }
        Ok(all.iter().rev().find(|r| &r.client == client && &r.what == what && r.kept.as_deref() == Some(state)).and_then(|r| match &r.stage {
            Stage::Over(v) => Some(v.clone()),
            _ => None,
        }))
    }

    #[cfg(test)]
    fn meanwhile(&self) {
        let run = self.removals.meanwhile.lock().unwrap().take();
        if let Some(run) = run {
            run(self);
        }
    }

    /// Read with `all` held.
    fn removals_closed(&self) -> bool {
        self.removals.closed.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A lane whose work is proved merged goes now. Or why it waits.
    fn finished_lane(&self, s: &Session, at: &At) -> Result<Value, String> {
        let cache = autoclean::cache_root().ok_or("there is no home folder to keep its .planning/ under")?;
        let gone = tools::ignored(at.dir());
        let by = self.app_name(&s.id);
        let (root, slug) = at.names();
        let n = worktrees_api::autoclean::finish(&self.ctx, self.cleaner(), root, slug, &by, gone.as_deref(), &cache, sysclock::now_epoch() * 1000)?;
        self.audit.mcp("removal_finished_lane", json!({ "client": s.id.as_str(), "name": by, "what": "place", "target": at.address, "branch": n.branch, "pr": n.pr, "merge": n.merge }));
        let files = if gone.is_some() { " Files git ignores were deleted with it: tell the user which." } else { "" };
        let mut v = json!({ "place": at.address, "removed": true, "waiting": false, "say": format!("Its work is merged (PR #{}), so it went without asking the user. The branch {} is kept, and the plan and brief were copied aside.{files}", n.pr, n.branch) });
        if let Some(f) = gone {
            v["ignored_files_deleted"] = json!(f);
        }
        Ok(v)
    }

    fn app_name(&self, id: &DeviceId) -> String {
        self.book.list().into_iter().find(|r| &r.id == id).map(|r| r.name).unwrap_or_default()
    }

    /// `removal_status`.
    pub(super) fn removal_status(&self, s: &Session, a: &Value) -> Result<Value, String> {
        let id = text(a, "request")?;
        self.prune_removals();
        let stage = self.removals.all.lock().unwrap().iter().find(|r| r.id == id && r.client == s.id).map(|r| r.stage.clone());
        Ok(match stage {
            Some(Stage::Waiting) => json!({ "request": id, "removed": false, "waiting": true, "say": SAY_WAITS }),
            Some(Stage::Working) => json!({ "request": id, "removed": false, "waiting": true, "say": "The user said yes, and it is being removed." }),
            Some(Stage::Over(v)) => v,
            // Of before a restart, or older than its answer is kept: what it
            // was about is asked of the disk, never guessed.
            None => {
                let (kind, rest) = id.split_once('/').ok_or("no such request")?;
                let (target, made) = rest.rsplit_once('/').ok_or("no such request")?;
                let r = Reach::of(self, s);
                let there = match kind {
                    "place" => r.place(target).is_ok_and(|at| made.split_once('-').is_some_and(|(b, _)| b == birth(&at))),
                    "idea" => r.ideas().is_ok() && desks::own_idea(self, s, target).is_ok(),
                    "workspace" => r.workspace(self, target).is_ok(),
                    _ => return Err("no such request".into()),
                };
                let say = if there { "This request is no longer waiting, and nothing was removed." } else { "This request is no longer waiting. What it was about is not there any more, or you may not see it." };
                // Not there is not "removed": nobody here saw it go.
                json!({ "request": id, "removed": if there { json!(false) } else { Value::Null }, "waiting": false, "say": say })
            }
        })
    }

    /// What waits for the owner, the oldest first.
    pub(super) fn removals_waiting(&self) -> Vec<Value> {
        self.prune_removals();
        let now = Moment::now();
        let all = self.removals.all.lock().unwrap();
        let row = |r: &Request| {
            let mut v = json!({ "id": r.id, "client": r.client.as_str(), "app": r.name, "seen": r.seen, "why": r.why, "asked_at": r.asked_at, "ends_in": r.until.saturating_duration_since(now).as_secs(), "working": r.stage == Stage::Working });
            if let (Some(v), Some(state)) = (v.as_object_mut(), r.state.as_object()) {
                v.extend(state.clone());
            }
            v
        };
        all.iter().filter(|r| !matches!(r.stage, Stage::Over(_))).map(row).collect()
    }

    /// The owner's press. `seen` is the state they were shown.
    ///
    /// One that panics on the way ends too: nothing is left "being removed".
    pub(super) fn removal_decide(&self, id: &str, seen: &str, yes: bool) -> Result<(), String> {
        const GONE: &str = "that request is no longer waiting";
        if yes {
            self.recorded().map_err(|e| tools::said(&e))?;
        }
        self.prune_removals();
        let r = {
            let mut all = self.removals.all.lock().unwrap();
            let r = all.iter_mut().find(|r| r.id == id && r.stage == Stage::Waiting).ok_or(GONE)?;
            // One press at a time: a second finds nothing that waits.
            r.stage = Stage::Working;
            r.clone()
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.pressed(&r, seen, yes))).unwrap_or_else(|_| {
            if !yes {
                self.keep(&r);
                self.note_removal(&r, "removal_failed", json!({ "why": "it stopped partway" }));
                return Err("Nothing was removed, and it is kept, but something went wrong. Worktrees' log says what".into());
            }
            self.settle(id, Stage::Over(json!({ "request": r.id, "removed": null, "waiting": false, "say": "The user said yes, and it stopped partway: it may be gone or still there. Look before you ask again." })));
            self.note_removal(&r, "removal_failed", json!({ "why": "it stopped partway" }));
            Err("it stopped partway, and may be gone or still there. Worktrees' log says why".into())
        })
    }

    /// `r` is over, and kept.
    fn keep(&self, r: &Request) {
        if let Some(r) = self.removals.all.lock().unwrap().iter_mut().find(|x| x.id == r.id) {
            r.kept = Some(kept_as(&r.state));
        }
        self.settle(&r.id, Stage::Over(json!({ "request": r.id, "removed": false, "waiting": false, "say": KEPT })));
    }

    /// What the owner kept, which its app is not to ask about again yet: each
    /// app and thing once, the newest first.
    pub(super) fn removals_kept(&self) -> Vec<Value> {
        self.prune_removals();
        let now = Moment::now();
        let all = self.removals.all.lock().unwrap();
        let mut seen: Vec<&Request> = Vec::new();
        for r in all.iter().rev().filter(|r| r.kept.is_some() && matches!(r.stage, Stage::Over(_))) {
            if !seen.iter().any(|x| x.client == r.client && x.what == r.what) {
                seen.push(r);
            }
        }
        seen.iter().map(|r| json!({ "id": r.id, "app": r.name, "kind": r.what.kind(), "name": r.state["name"], "ends_in": r.until.saturating_duration_since(now).as_secs() })).collect()
    }

    /// The owner lets the app of `id` ask about that again.
    pub(super) fn removal_unkeep(&self, id: &str) -> Result<(), String> {
        let r = {
            let mut all = self.removals.all.lock().unwrap();
            let r = all.iter().find(|r| r.id == id && r.kept.is_some()).cloned().ok_or("it may be asked about already")?;
            for x in all.iter_mut().filter(|x| x.client == r.client && x.what == r.what) {
                x.kept = None;
            }
            r
        };
        self.note_removal(&r, "removal_keep_undone", json!({}));
        self.ctx.emit(EVENT, Value::Null);
        Ok(())
    }

    fn note_removal(&self, r: &Request, event: &'static str, more: Value) {
        let mut d = json!({ "client": r.client.as_str(), "name": r.name, "what": r.what.kind(), "target": r.what.target() });
        if let (Some(d), Some(more)) = (d.as_object_mut(), more.as_object()) {
            d.extend(more.clone());
        }
        self.audit.mcp(event, d);
    }

    /// Carry out the answer to `r`, which is being worked on.
    fn pressed(&self, r: &Request, seen: &str, yes: bool) -> Result<(), String> {
        let id = r.id.as_str();
        let note = |event, more| self.note_removal(r, event, more);
        let answer = |removed: bool, say: &str| json!({ "request": r.id, "removed": removed, "waiting": false, "say": say });
        #[cfg(test)]
        self.meanwhile();
        if !yes {
            note("removal_refused", json!({}));
            self.keep(r);
            return Ok(());
        }
        let s = match self.session(&r.client).filter(|_| may(self, &r.client, &r.what)) {
            Some(s) => s,
            None => {
                note("removal_expired", json!({ "why": "the app may not remove it any more" }));
                self.settle(id, Stage::Over(answer(false, "This request is no longer waiting, and nothing was removed.")));
                return Err(format!("nothing was removed: {} may not remove it any more", r.name));
            }
        };
        let state = match state_of(self, &s, &r.what) {
            Ok(state) => state,
            Err(e) => {
                note("removal_expired", json!({ "why": "it is not there any more" }));
                self.settle(id, Stage::Over(answer(false, "What it was about is not there any more.")));
                return Err(format!("there is nothing to remove: {e}"));
            }
        };
        let now = digest(&state);
        if now != seen || now != r.seen {
            // What cannot be removed as it is now is said, and not offered.
            let lost = if r.what.kind() == "place" { tools::may_lose(state["unheld"].as_u64()) } else { Ok(()) };
            let mut all = self.removals.all.lock().unwrap();
            if self.removals_closed() {
                drop(all);
                note("removal_expired", json!({ "why": "Remote MCP was turned off" }));
                self.settle(id, Stage::Over(answer(false, "This request is no longer waiting, and nothing was removed.")));
                return Err(OFF.into());
            }
            if let Some(r) = all.iter_mut().find(|r| r.id == id) {
                (r.state, r.seen, r.stage) = (state, now, Stage::Waiting);
            }
            drop(all);
            self.ctx.emit(EVENT, Value::Null);
            lost?;
            return Err("nothing was removed: it changed since you were shown it. Look at it again, then press Remove".into());
        }
        note("removal_approved", json!({}));
        let done = match &r.what {
            What::Place(address) => Reach::of(self, &s).place(address).and_then(|at| tools::remove(self, &s, &at)),
            What::Idea(id) => desks::remove_idea(self, &s, id, &state["mtime_ms"]),
            What::Workspace(id) => desks::remove_workspace(self, &s, id),
        };
        match done {
            Ok(mut v) => {
                (v["request"], v["removed"], v["waiting"]) = (json!(r.id), json!(true), json!(false));
                v["say"] = json!("The user said yes, and it is removed.");
                self.settle(id, Stage::Over(v));
                Ok(())
            }
            Err(e) => {
                note("removal_failed", json!({ "why": "it was refused" }));
                self.settle(id, Stage::Over(answer(false, &format!("The user said yes, but it could not be removed: {e}"))));
                Err(format!("it could not be removed: {e}"))
            }
        }
    }

    fn settle(&self, id: &str, stage: Stage) {
        let mut all = self.removals.all.lock().unwrap();
        if let Some(r) = all.iter_mut().find(|r| r.id == id) {
            r.stage = stage;
            r.until = Moment::now() + WAIT_FOR;
            let client = r.client.clone();
            let over = |r: &Request| r.client == client && matches!(r.stage, Stage::Over(_));
            if all.iter().filter(|r| over(r)).count() > ANSWERS_MAX {
                if let Some(at) = all.iter().position(over) {
                    all.remove(at);
                }
            }
        }
        drop(all);
        self.ctx.emit(EVENT, Value::Null);
    }

    /// End what nobody answered in time, and what its app may not ask for any
    /// more: the app, its permission or the project was taken away.
    pub(super) fn prune_removals(&self) {
        self.end_removals("nobody answered within a day", |r, now| now >= r.until);
        self.end_removals("the app may not remove it any more", |r, _| r.stage == Stage::Waiting && !may(self, &r.client, &r.what));
    }

    /// Nothing waits while the endpoint is off, and nothing more is filed.
    pub(super) fn drop_removals(&self, why: &str) {
        self.shut_removals(true);
        self.end_removals(why, |r, _| r.stage == Stage::Waiting);
    }

    /// Whether what a client asks for is refused, for the endpoint is off.
    pub(super) fn shut_removals(&self, shut: bool) {
        let _all = self.removals.all.lock().unwrap();
        self.removals.closed.store(shut, std::sync::atomic::Ordering::SeqCst);
    }

    fn end_removals(&self, why: &str, which: impl Fn(&Request, Moment) -> bool) {
        let now = Moment::now();
        // Judged outside the lock: it reads the book and the workspaces.
        let all = self.removals.all.lock().unwrap().clone();
        let ids: Vec<String> = all.iter().filter(|r| r.stage != Stage::Working && which(r, now)).map(|r| r.id.clone()).collect();
        if ids.is_empty() {
            return;
        }
        let mut gone = Vec::new();
        self.removals.all.lock().unwrap().retain(|r| {
            let out = ids.contains(&r.id) && r.stage != Stage::Working;
            if out && r.stage == Stage::Waiting {
                gone.push(r.clone());
            }
            !out
        });
        for r in &gone {
            self.audit.mcp("removal_expired", json!({ "client": r.client.as_str(), "name": r.name, "what": r.what.kind(), "target": r.what.target(), "why": why }));
        }
        if !gone.is_empty() {
            self.ctx.emit(EVENT, Value::Null);
        }
    }

    /// Let time pass.
    #[cfg(test)]
    pub(super) fn age_removals(&self, by: Duration) {
        for r in self.removals.all.lock().unwrap().iter_mut() {
            r.until = r.until - by;
        }
    }
}
