//! What is no project's: a workspace's chats, an idea's conversations, and
//! the ideas, plans, memories and workspaces themselves. The agent tools take
//! a chat's address where they take a place's ([`Who`]), and run the same
//! bodies on it; everything here goes through a console row that
//! `dispatch::CLIENT_ROWS` opens to a client.
//!
//! A chat reads every project of its workspace, so a client reaches it only
//! when it may see them all; an idea belongs to no project, so it takes a
//! grant for every one.

use serde_json::{json, Value};
use worktrees_api::agents::DeskLog;
use worktrees_core::authz::Projects;
use worktrees_core::ideainbox::IdeaAddress;
use worktrees_core::workspacechats::Address;
use worktrees_core::{activity, workspaces};

use super::tools::{at_row, briefed, clip_said, flag, op, opt_text, said, text, At, Reach, TEXT_MAX};
use super::{Host, Session};
use crate::mcp::{self, clip};

// ── whose agent ──────────────────────────────────────────────────────────────

/// An agent a client may read and drive.
pub(super) enum Who {
    Lane(Box<At>),
    Desk(Desk),
}

/// A workspace's chat (`ws`) or an idea's conversation, resolved.
pub(super) struct Desk {
    address: String,
    ws: bool,
    id: String,
    conv: String,
}

impl Desk {
    fn kind(&self) -> &'static str {
        if self.ws { "workspace" } else { "idea" }
    }

    pub fn run(&self, h: &Host, s: &Session, cmd: &str, more: Value) -> Result<Value, String> {
        let mut v = json!({ "id": self.id, "conv": self.conv });
        if let (Some(v), Some(more)) = (v.as_object_mut(), more.as_object()) {
            v.extend(more.clone());
        }
        row(h, s, cmd, v)
    }

    /// The start, resume or close row's name.
    fn life(&self, act: &str) -> String {
        if self.ws { format!("workspace_chat_{act}") } else { format!("idea_conversation_{act}") }
    }

    pub fn activity(&self) -> activity::Activity {
        if self.ws { mcp::chat_recipient_activity(&self.address, &self.conv) } else { mcp::idea_recipient_activity(&self.address, &self.conv) }
    }

    pub fn log(&self, h: &Host) -> Result<DeskLog, String> {
        let r = if self.ws { worktrees_api::workspacechats::chat_log(&h.ctx, &self.id, &self.conv) } else { worktrees_api::ideasessions::conversation_log(&h.ctx, &self.id, &self.conv) };
        r.map_err(|e| clean(h, e))
    }

    /// Start it again where it was.
    pub fn resume(&self, h: &Host, s: &Session) -> Result<Value, String> {
        self.run(h, s, &self.life("resume"), json!({}))?;
        Ok(json!({ "place": self.address, "ok": true }))
    }

    pub fn close(&self, h: &Host, s: &Session) -> Result<Value, String> {
        let v = self.run(h, s, &self.life("close"), json!({}))?;
        Ok(json!({ "place": self.address, "ok": true, "was_running": v["closed"] }))
    }
}

impl Who {
    pub fn address(&self) -> &str {
        match self {
            Who::Lane(at) => &at.address,
            Who::Desk(d) => &d.address,
        }
    }

    /// The agent row `act` (`send`, `prompt`, `turns`…) on this agent. A
    /// refusal that names a row names the tool instead.
    pub fn run(&self, h: &Host, s: &Session, act: &str, more: Value) -> Result<Value, String> {
        let r = match self {
            Who::Lane(at) => at_row(h, s, at, &format!("agent_{act}"), at.args(more)),
            Who::Desk(d) => d.run(h, s, &format!("{}_{act}", d.kind()), more),
        };
        r.map_err(|e| ["agent_answer_text", "agent_answer_many", "agent_answer"].iter().fold(e, |e, row| e.replace(row, "answer_agent")))
    }
}

/// A console row, its errors without the host's paths.
fn row(h: &Host, s: &Session, cmd: &str, args: Value) -> Result<Value, String> {
    h.run(s, cmd, args).map_err(|e| clean(h, said(&e)))
}

fn clean(h: &Host, e: String) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    [h.ctx.workspaces_dir().to_string_lossy(), h.ctx.ideas_dir().to_string_lossy(), home.into()]
        .iter()
        .filter(|p| !p.is_empty())
        .fold(e, |e, p| e.replace(&format!("{p}/"), "").replace(p.as_ref(), "~"))
}

// ── what a client reaches ────────────────────────────────────────────────────

const ERR_IDEAS: &str = "ideas belong to no project: this client would need a grant for every project";

impl Reach {
    /// `<project>:<slug>`, or a chat's address as list_workspaces gives it.
    pub(super) fn who(&self, h: &Host, address: &str) -> Result<Who, String> {
        let bad = || format!("no such chat: {:?}. list_workspaces has their addresses", clip(address, 80));
        if Address::claims(address) {
            let a = Address::parse(address).ok_or_else(bad)?;
            let w = self.workspace(h, &a.ws)?;
            if !worktrees_api::workspacewake::beta_on(&h.ctx.config_dir) {
                return Err("workspace chats are off on this computer: the user turns them on in Settings".into());
            }
            return Ok(Who::Desk(Desk { address: a.text(), ws: true, id: w.id, conv: a.conv }));
        }
        if IdeaAddress::claims(address) {
            let a = IdeaAddress::parse(address).ok_or_else(bad)?;
            self.ideas()?;
            idea_chats_on(h)?;
            return Ok(Who::Desk(Desk { address: a.text(), ws: false, id: a.idea, conv: a.conv }));
        }
        self.place(address).map(|at| Who::Lane(Box::new(at)))
    }

    /// Whether ideas are this client's to see.
    pub(super) fn ideas(&self) -> Result<(), String> {
        if *self.projects() == Projects::All { Ok(()) } else { Err(ERR_IDEAS.into()) }
    }

    /// Why workspace `w` is not this client's: it holds a project that is not.
    fn shut(&self, w: &workspaces::Workspace) -> bool {
        w.projects.iter().any(|p| self.registered(&p.root) && !self.sees(&p.root))
    }

    /// A workspace by its name or id, every project of which this client sees.
    pub(super) fn workspace(&self, h: &Host, name: &str) -> Result<workspaces::Workspace, String> {
        let all = workspaces_of(h)?;
        let name = name.trim();
        let same: Vec<&workspaces::Workspace> = match all.iter().find(|w| w.id == name) {
            Some(w) => vec![w],
            None => all.iter().filter(|w| w.name.to_lowercase() == name.to_lowercase()).collect(),
        };
        match same[..] {
            [w] if !self.shut(w) && (!w.projects.is_empty() || *self.projects() == Projects::All) => Ok(w.clone()),
            [_, _, ..] => Err(format!("more than one workspace is named {:?}: pass its id, from list_workspaces", clip(name, 80))),
            // One answer, whether it is not there or not this client's.
            _ => Err(format!("no workspace {:?} that you may see whole. list_workspaces has them", clip(name, 80))),
        }
    }
}

fn idea_chats_on(h: &Host) -> Result<(), String> {
    if worktrees_api::ideawake::beta_on(&h.ctx.config_dir) { Ok(()) } else { Err("ideas are off on this computer: the user turns them on in Settings".into()) }
}

fn workspaces_of(h: &Host) -> Result<Vec<workspaces::Workspace>, String> {
    Ok(workspaces::read_at(h.ctx.workspaces_file()).map_err(|_| "the workspaces could not be read")?.workspaces)
}

// ── workspaces ───────────────────────────────────────────────────────────────

pub(super) fn list(h: &Host, s: &Session, a: &Value) -> Result<Value, String> {
    let r = Reach::of(h, s);
    let Some(name) = opt_text(a, "workspace")? else {
        let all = workspaces_of(h)?;
        let rows: Vec<Value> = all
            .iter()
            .filter(|w| !r.shut(w) && (!w.projects.is_empty() || r.ideas().is_ok()))
            .map(|w| {
                let mut v = json!({ "id": w.id, "name": clip(&w.name, 120), "projects": r.names(w) });
                if !w.ideas.is_empty() {
                    v["ideas"] = json!(w.ideas.len());
                }
                v
            })
            .collect();
        return Ok(json!({ "workspaces": rows }));
    };
    let w = r.workspace(h, name)?;
    let mut out = json!({ "id": w.id, "name": clip(&w.name, 120), "projects": r.names(&w) });
    let chat = |address: String, c: &Value| json!({ "chat": address, "title": clip(c["title"].as_str().unwrap_or_default(), 200), "state": c["state"], "started": c["started"] });
    let v = row(h, s, "workspace_chats", json!({ "id": w.id }))?;
    let rows = |v: &Value, f: &dyn Fn(&Value) -> Value| v.as_array().into_iter().flatten().take(50).map(f).collect::<Vec<_>>();
    out["chats"] = json!(rows(&v["chats"], &|c| chat(Address::of(&w.id, c["id"].as_str().unwrap_or_default()).text(), c)));
    if r.ideas().is_ok() {
        let mut ideas = Vec::new();
        for id in w.ideas.iter().chain(&w.plan).take(50) {
            // One that is gone is the app's to say.
            let Ok(v) = row(h, s, "idea_conversations", json!({ "id": id })) else { continue };
            let title = row(h, s, "idea_read", json!({ "id": id })).map(|d| (d["title"].clone(), d["kind"].clone())).unwrap_or_default();
            let chats = rows(&v["conversations"], &|c| chat(IdeaAddress::of(c["owner"].as_str().unwrap_or_default(), c["id"].as_str().unwrap_or_default()).text(), c));
            ideas.push(json!({ "id": id, "title": title.0, "kind": title.1, "chats": chats }));
        }
        out["ideas"] = json!(ideas);
    }
    Ok(out)
}

/// A new workspace, or a change to one: its name, projects and linked ideas.
pub(super) fn edit(h: &Host, s: &Session, name: &str, a: &Value) -> Result<Value, String> {
    let r = Reach::of(h, s);
    let words = |k: &str| -> Result<Vec<String>, String> {
        match &a[k] {
            Value::Null => Ok(Vec::new()),
            v => v.as_array().and_then(|l| l.iter().map(|x| x.as_str().map(str::to_string)).collect()).ok_or_else(|| format!("{k} must be a list of strings")),
        }
    };
    // Everything named is looked up before anything is changed.
    let root = |n: &String| r.project(n).map(|p| p.main_root);
    let add = words(if name == "create_workspace" { "projects" } else { "add_projects" })?.iter().map(root).collect::<Result<Vec<_>, _>>()?;
    let drop = words("remove_projects")?.iter().map(root).collect::<Result<Vec<_>, _>>()?;
    let (link, unlink) = (words("link_ideas")?, words("unlink_ideas")?);
    if !link.is_empty() || !unlink.is_empty() {
        r.ideas()?;
    }
    let id = match name {
        "create_workspace" => {
            if add.is_empty() {
                r.ideas()?;
            }
            let v = row(h, s, "workspace_create", json!({ "name": text(a, "name")? }))?;
            v["created_id"].as_str().ok_or("the workspace was not made")?.to_string()
        }
        _ => {
            let w = r.workspace(h, text(a, "workspace")?)?;
            if let Some(n) = opt_text(a, "name")? {
                row(h, s, "workspace_rename", json!({ "id": w.id, "name": n }))?;
                // The owner is told the name they knew, should it be asked to go.
                if let Some(now) = workspaces_of(h)?.into_iter().find(|x| x.id == w.id) {
                    h.book.renamed(&s.id, &w.id, &w.name, &now.name)?;
                }
            }
            w.id
        }
    };
    if !add.is_empty() || !drop.is_empty() {
        let w = workspaces_of(h)?.into_iter().find(|w| w.id == id).ok_or("the workspace is gone")?;
        let mut roots: Vec<String> = w.projects.into_iter().map(|p| p.root).filter(|x| !drop.contains(x)).collect();
        roots.extend(add.into_iter().filter(|x| !roots.contains(x)).collect::<Vec<_>>());
        row(h, s, "workspace_set_projects", json!({ "id": id, "roots": roots }))?;
    }
    for (cmd, ideas) in [("workspace_link_idea", link), ("workspace_unlink_idea", unlink)] {
        for idea in ideas {
            row(h, s, cmd, json!({ "id": id, "idea": idea }))?;
        }
    }
    let w = workspaces_of(h)?.into_iter().find(|w| w.id == id).ok_or("the workspace is gone")?;
    Ok(json!({ "ok": true, "id": w.id, "name": clip(&w.name, 120), "projects": r.names(&w), "ideas": w.ideas }))
}

pub(super) fn start_chat(h: &Host, s: &Session, a: &Value) -> Result<Value, String> {
    let r = Reach::of(h, s);
    let address = match (opt_text(a, "workspace")?, opt_text(a, "idea")?) {
        (Some(w), None) => {
            let w = r.workspace(h, w)?;
            if !worktrees_api::workspacewake::beta_on(&h.ctx.config_dir) {
                return Err("workspace chats are off on this computer: the user turns them on in Settings".into());
            }
            let v = row(h, s, "workspace_chat_start", json!({ "id": w.id, "model": opt_text(a, "model")? }))?;
            Address::of(&w.id, v["chat"]["id"].as_str().unwrap_or_default()).text()
        }
        (None, Some(id)) => {
            r.ideas()?;
            idea_chats_on(h)?;
            if opt_text(a, "model")?.is_some() {
                return Err("an idea's conversation runs on the default model".into());
            }
            let v = row(h, s, "idea_conversation_start", json!({ "id": id }))?;
            IdeaAddress::of(id, v["conversation"]["id"].as_str().unwrap_or_default()).text()
        }
        _ => return Err("give `workspace` or `idea`".into()),
    };
    Ok(json!({ "place": address, "ok": true, "note": "It reads its context first. Give message_agent this address to talk to it." }))
}

/// An idea gone from its list, as the owner said ([`super::removals`]), if it
/// is as they were shown it. It comes back with `idea_write restore`.
pub(super) fn remove_idea(h: &Host, s: &Session, id: &str, mtime: &Value) -> Result<Value, String> {
    let d = own_idea(h, s, id)?;
    row(h, s, "idea_remove", json!({ "id": d["id"], "expected_mtime": mtime }))?;
    Ok(json!({ "idea": d["id"], "title": clip(d["title"].as_str().unwrap_or_default(), 120) }))
}

/// A workspace gone, as the owner said; nothing of a project is touched. It
/// does not come back: its memory and chats are kept in `.removed/<id>/`, but
/// its name, projects and linked ideas are not, and no command restores it.
pub(super) fn remove_workspace(h: &Host, s: &Session, id: &str) -> Result<Value, String> {
    let w = Reach::of(h, s).workspace(h, id)?;
    row(h, s, "workspace_remove", json!({ "id": w.id }))?;
    Ok(json!({ "workspace": clip(&w.name, 120) }))
}

// ── ideas and plans ──────────────────────────────────────────────────────────

/// The idea `id` itself. A read follows a merged-away id to the idea that
/// absorbed it, and an act must not change that one instead.
pub(super) fn own_idea(h: &Host, s: &Session, id: &str) -> Result<Value, String> {
    let d = row(h, s, "idea_read", json!({ "id": id.trim() }))?;
    if d["id"] != json!(id.trim()) {
        return Err(format!("that idea was merged into {}: use that id", d["id"].as_str().unwrap_or("another")));
    }
    Ok(d)
}

pub(super) fn ideas(h: &Host, s: &Session, a: &Value) -> Result<Value, String> {
    Reach::of(h, s).ideas()?;
    let find = opt_text(a, "find")?.map(str::to_lowercase);
    let v = row(h, s, "ideas_list", json!({}))?;
    let all: Vec<Value> = v["ideas"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["id"].is_string() && d["problem"].is_null())
        .filter(|d| find.as_ref().is_none_or(|f| d["title"].as_str().unwrap_or_default().to_lowercase().contains(f)))
        .map(|d| json!({ "id": d["id"], "title": clip(d["title"].as_str().unwrap_or_default(), 200), "kind": d["kind"], "created": d["created"] }))
        .collect();
    let mut out = json!({ "ideas": all.iter().take(300).collect::<Vec<_>>() });
    if all.len() > 300 {
        out["total"] = json!(all.len());
    }
    Ok(out)
}

pub(super) fn read_idea(h: &Host, s: &Session, a: &Value) -> Result<Value, String> {
    let r = Reach::of(h, s);
    r.ideas()?;
    let id = text(a, "idea")?.trim();
    if flag(a, "history")? {
        let v = row(h, s, "idea_versions", json!({ "id": id }))?;
        return Ok(json!({ "idea": id, "versions": v.as_array().into_iter().flatten().take(50).collect::<Vec<_>>() }));
    }
    let d = row(h, s, "idea_read", json!({ "id": id }))?;
    let mut out = json!({ "idea": d["id"], "title": d["title"], "kind": d["kind"], "rev": d["rev"] });
    whole(&mut out, d["content"].as_str().unwrap_or_default());
    if !d["merged"].is_null() {
        out["merged"] = d["merged"].clone();
    }
    out["related"] = row(h, s, "idea_related", json!({ "id": id }))?;
    if d["kind"] == "plan" {
        let p = row(h, s, "plan_read", json!({ "id": id }))?;
        let states = p["work_states"].as_array().cloned().unwrap_or_default();
        let work = p["work"].as_array().into_iter().flatten().zip(states).map(|(w, st)| {
            let project = st["root"].as_str().and_then(|x| r.name_of(x));
            let mut v = json!({ "item": w["line"], "title": w["title"], "project": project, "branch": w["branch"] });
            if project.is_none() {
                v["project_said"] = w["project"].clone();
            }
            if let (Some(slug), Some(name)) = (w["place"]["slug"].as_str(), st["place_root"].as_str().and_then(|x| r.name_of(x))) {
                v["place"] = json!(format!("{name}:{slug}"));
            }
            if !w["proposed"].is_null() {
                v["proposed"] = json!("a chat proposed it; the user has not agreed to it yet");
            }
            v
        });
        out["work"] = json!(work.collect::<Vec<_>>());
    }
    Ok(out)
}

/// `text`, cut to what an answer may carry, and said to be.
fn whole(out: &mut Value, text: &str) {
    out["text"] = json!(clip(text, TEXT_MAX));
    if text.chars().count() > TEXT_MAX {
        out["cut"] = json!(true);
    }
}

/// Whether what a client read of `now` was all of it: a text put back from a
/// cut one would lose the rest.
fn replaceable(now: &str) -> Result<(), String> {
    if now.chars().count() > TEXT_MAX { Err("that text is longer than you were shown, so it cannot be replaced from here: use append".into()) } else { Ok(()) }
}

pub(super) fn create_idea(h: &Host, s: &Session, a: &Value) -> Result<Value, String> {
    Reach::of(h, s).ideas()?;
    let title = mcp::idea_arg(a, "title")?;
    let body = opt_text(a, "text")?.map(mcp::idea_body).transpose()?.unwrap_or_default();
    let from: Option<Vec<String>> = match &a["plan_of"] {
        Value::Null => None,
        v => Some(serde_json::from_value(v.clone()).map_err(|_| "plan_of must be a list of idea ids")?),
    };
    let d = match from {
        Some(ideas) if ideas.is_empty() => return Err("plan_of names no idea".into()),
        Some(ideas) => row(h, s, "plan_make", json!({ "ideas": ideas, "title": title }))?,
        None => row(h, s, "idea_create", json!({ "title": title }))?,
    };
    let mut rev = d["rev"].clone();
    if !body.is_empty() {
        let content = mcp::idea_joined(d["content"].as_str().unwrap_or_default(), body);
        mcp::idea_fits(&content)?;
        let args = json!({ "id": d["id"], "content": content, "expected_rev": d["rev"], "expected_mtime": d["mtime_ms"] });
        rev = row(h, s, "idea_write", args).map_err(|e| format!("made the idea {}, but its text was not written: {e}", d["id"].as_str().unwrap_or_default()))?["rev"].clone();
    }
    Ok(json!({ "ok": true, "idea": d["id"], "title": d["title"], "rev": rev }))
}

/// One change to an idea or a plan. Each keeps the text it replaces.
pub(super) fn write_idea(h: &Host, s: &Session, a: &Value) -> Result<Value, String> {
    Reach::of(h, s).ideas()?;
    let given: Vec<&str> = ["text", "append", "title", "relate_to", "restore"].into_iter().filter(|k| !a[*k].is_null()).collect();
    let [what] = given[..] else { return Err("give one of text, append, title, relate_to or restore".into()) };
    let arg = mcp::idea_arg(a, what)?;
    let id = text(a, "idea")?.trim();
    if what == "restore" {
        // It may be a removed idea, which no read finds.
        let now = own_idea(h, s, id).map(|d| d["mtime_ms"].clone()).unwrap_or(Value::Null);
        let d = row(h, s, "idea_restore", json!({ "id": id, "version": arg.trim(), "expected_mtime": now }))?;
        return Ok(json!({ "ok": true, "idea": d["id"], "title": d["title"], "rev": d["rev"] }));
    }
    let d = own_idea(h, s, id)?;
    let now = d["content"].as_str().unwrap_or_default();
    if let Some(rev) = opt_text(a, "rev")? {
        if d["rev"] != json!(rev) {
            return Err("the idea changed since you read it: read it again".into());
        }
    } else if what == "text" {
        return Err("text replaces the whole idea: pass the `rev` idea_read gave".into());
    }
    let v = match what {
        "title" => row(h, s, "idea_rename", json!({ "id": id, "title": arg, "expected_mtime": d["mtime_ms"] }))?,
        "relate_to" => row(h, s, "idea_relate", json!({ "id": id, "other": arg.trim() }))?,
        _ => {
            let content = if what == "text" {
                replaceable(now)?;
                arg.to_string()
            } else {
                mcp::idea_joined(now, mcp::idea_body(arg)?)
            };
            mcp::idea_fits(&content)?;
            row(h, s, "idea_write", json!({ "id": id, "content": content, "expected_rev": d["rev"], "keep_history": true }))?
        }
    };
    Ok(json!({ "ok": true, "idea": v["id"], "title": v["title"], "rev": v["rev"] }))
}

/// A plan's work item given its place: a new one, started on the item's own
/// brief, or one that is there.
pub(super) fn plan_work(h: &Host, s: &Session, name: &str, a: &Value) -> Result<Value, String> {
    let r = Reach::of(h, s);
    r.ideas()?;
    let plan = text(a, "plan")?.trim();
    let line = a["item"].as_u64().ok_or("item must be the number idea_read gives the item")?;
    let p = row(h, s, "plan_read", json!({ "id": plan }))?;
    let i = p["work"].as_array().and_then(|w| w.iter().position(|w| w["line"] == json!(line))).ok_or("the plan has no such item: read it again")?;
    let (it, st) = (&p["work"][i], &p["work_states"][i]);
    let title = &it["title"];
    if name == "plan_link_work" {
        let at = r.place(text(a, "place")?)?;
        let more = json!({ "id": plan, "line": line, "title": title, "expected_mtime": p["mtime_ms"] });
        at_row(h, s, &at, "plan_link_place", at.args(more)).map_err(|e| clean(h, e))?;
        return Ok(json!({ "ok": true, "item": title, "place": at.address }));
    }
    let root = st["root"].as_str().ok_or("that item names no registered project")?;
    let project = r.name_of(root).ok_or("that item's project is not one you may see")?;
    let own = it["brief"].as_str().filter(|b| !b.trim().is_empty());
    let brief = briefed(h, s, &json!({ "brief": opt_text(a, "brief")?.or(own) }))?.ok_or("the item has no brief: pass one")?;
    let args = json!({
        "id": plan, "line": line, "title": title, "repo": root, "branch": it["branch"], "brief": brief, "force": flag(a, "force")?, "expected_mtime": p["mtime_ms"],
        "provider": opt_text(a, "provider")?.or(it["ai"].as_str()), "model": opt_text(a, "model")?.or(it["model"].as_str().filter(|_| a["provider"].is_null())),
    });
    let v = row(h, s, "plan_start", args)?;
    let address = format!("{project}:{}", v["result"]["slug"].as_str().or(v["started"]["slug"].as_str()).unwrap_or_default());
    let mut out = op(v["result"].clone(), &address)?;
    out["item"] = title.clone();
    if let Some(e) = v["plan_error"].as_str() {
        out["plan_not_updated"] = json!(clip_said(e));
    }
    Ok(out)
}

// ── a workspace's memory ─────────────────────────────────────────────────────

pub(super) fn memory(h: &Host, s: &Session, name: &str, a: &Value) -> Result<Value, String> {
    let w = Reach::of(h, s).workspace(h, text(a, "workspace")?)?;
    let path = opt_text(a, "path")?;
    if name == "remember" {
        let (path, body, rev) = (path.ok_or("path is required")?, text(a, "text")?, opt_text(a, "rev")?);
        if rev.is_some() {
            replaceable(row(h, s, "workspace_memory_file", json!({ "id": w.id, "path": path }))?["content"].as_str().unwrap_or_default())?;
        }
        let v = row(h, s, "workspace_memory_write", json!({ "id": w.id, "path": path, "content": body, "expected_rev": rev, "keep_history": true }))?;
        return Ok(json!({ "ok": true, "path": v["path"], "rev": v["rev"] }));
    }
    if flag(a, "history")? {
        let v = row(h, s, "workspace_memory_log", json!({ "id": w.id, "path": path, "n": 30 }))?;
        let rows = v["changes"].as_array().into_iter().flatten().map(|c| {
            let files: Vec<&Value> = c["files"].as_array().into_iter().flatten().map(|f| &f["path"]).take(20).collect();
            json!({ "when": c["at"].as_i64().map(|t| mcp::overview::ago(t, worktrees_core::sysclock::now_epoch())), "what": c["subject"], "files": files })
        });
        return Ok(json!({ "changes": rows.collect::<Vec<_>>(), "older": v["more"] }));
    }
    if let Some(path) = path {
        let v = row(h, s, "workspace_memory_file", json!({ "id": w.id, "path": path }))?;
        let mut out = json!({ "path": v["path"], "rev": v["rev"] });
        whole(&mut out, v["content"].as_str().unwrap_or_default());
        return Ok(out);
    }
    let v = row(h, s, "workspace_memory", json!({ "id": w.id }))?;
    if v["made"] != json!(true) {
        return Ok(json!({ "files": [], "note": "this workspace has no memory yet: its first chat makes it" }));
    }
    let files = v["folders"].as_array().into_iter().flatten().flat_map(|f| f["files"].as_array().into_iter().flatten()).take(500);
    let mut out = json!({ "files": files.map(|f| json!({ "path": f["path"], "title": f["title"] })).collect::<Vec<_>>() });
    if let Some(ix) = v["index"].as_object() {
        out["path"] = ix["path"].clone();
        out["rev"] = ix["rev"].clone();
        whole(&mut out, ix["content"].as_str().unwrap_or_default());
    }
    Ok(out)
}
