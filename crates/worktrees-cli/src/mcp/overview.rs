//! `overview`: every lane in one answer. A client that wants to know "what is
//! going on" called `place_status` once per lane (24 calls, 107 KB, in the
//! remote experiment's first half hour, 2026-12-22); this is the row each of
//! those calls was made for, and nothing else of the place.
//!
//! One pane list and one probe scan for the whole answer, one `git worktree
//! list` a project, and no git call a place.

use serde_json::{json, Value};
use worktrees_core::activity::{self, State};
use worktrees_core::{agent, harness, store, tmux, Project};

use super::wsmode::clip;

/// What the machine is running, read once for every project of an answer.
pub(crate) struct Seen {
    panes: Option<tmux::PaneList>,
    probes: Vec<agent::ClaudeProbe>,
    now: i64,
}

impl Seen {
    pub fn now() -> Seen {
        let panes = tmux::PaneList::fetch();
        let probes = agent::live_probes_in(panes.as_ref());
        Seen { panes, probes, now: worktrees_core::sysclock::now_epoch() }
    }
}

/// `12 min ago`: a client on a phone has no clock to read an epoch by.
pub(crate) fn ago(then: i64, now: i64) -> String {
    match (now - then).max(0) {
        s if s < 60 => "just now".into(),
        s if s < 3600 => format!("{} min ago", s / 60),
        s if s < 86_400 => format!("{} h ago", s / 3600),
        s => format!("{} d ago", s / 86_400),
    }
}

/// Waiting on a person first, then working, then the rest.
fn rank(s: State) -> u8 {
    match s {
        State::Waiting => 0,
        State::Busy => 1,
        State::Unknown => 2,
        State::Idle => 3,
        State::None => 4,
    }
}

/// `project`'s lanes. With `all`, the quiet ones too: no agent, not pinned,
/// nothing finished unsaid; else they are only counted.
pub(crate) fn project(p: &Project, name: Option<&str>, seen: &Seen, all: bool, whose: &dyn Fn(&store::Link) -> String) -> Value {
    let decls = store::read_lenient(&p.main_root);
    let scan = harness::Scan { probes: &seen.probes, panes: seen.panes.as_ref() };
    let finishes = worktrees_core::lanefinish::Reader::new(p);
    let mut quiet = 0;
    let mut rows: Vec<(u8, Value)> = Vec::new();
    for pl in p.place_index() {
        let d = decls.places.get(&pl.slug);
        let here = seen.panes.as_ref().map(|ps| p.place_panes(&pl.slug, ps));
        let readings = harness::place_activities(p, &pl.slug, &pl.path, &scan).into_iter().map(|(_, a)| a);
        let act = activity::place_answer(readings, here.as_deref(), &p.session_name(&pl.slug));
        let unsaid = if pl.is_main { None } else { finishes.finish_of(&pl.slug) };
        let pinned = d.and_then(|d| d.pinned).unwrap_or(false);
        if !all && act.state == State::None && !pinned && unsaid.is_none() {
            quiet += 1;
            continue;
        }
        let mut v = json!({ "slug": clip(&pl.slug, 120), "state": act.state });
        let mut put = |k: &str, x: Option<String>| {
            if let Some(x) = x.filter(|x| !x.is_empty()) {
                v[k] = json!(x);
            }
        };
        put("agent", act.provider.map(str::to_string));
        put("reason", act.reason.as_deref().map(|r| clip(r, 200)));
        put("branch", pl.branch.as_deref().map(|b| clip(b, 120)));
        put("title", d.and_then(|d| d.title.as_deref()).map(|t| clip(t, 120)));
        put("note", d.and_then(|d| d.note.as_deref()).map(|n| clip(n, 160)));
        put("started_by", d.and_then(|d| d.started_by.as_ref()).filter(|_| !pl.is_main).map(whose));
        put("lifecycle", d.and_then(|d| d.lifecycle.clone()));
        let done = act.last_done.max(d.and_then(|d| d.last_worked_epoch));
        put("last_finished", done.map(|t| ago(t, seen.now)));
        put("unreported", unsaid.map(|f| clip(&f.line(seen.now), 300)));
        if pinned {
            v["pinned"] = json!(true);
        }
        rows.push((rank(act.state), v));
    }
    rows.sort_by_key(|(r, _)| *r);
    let mut out = json!({ "project": name, "lanes": rows.into_iter().map(|(_, v)| v).collect::<Vec<_>>() });
    if quiet > 0 {
        out["quiet"] = json!(quiet);
    }
    out
}

/// The addresses of every lane stopped on a person, across `projects`.
pub(crate) fn waiting(projects: &[Value]) -> Vec<String> {
    projects
        .iter()
        .flat_map(|p| {
            let name = p["project"].as_str();
            p["lanes"].as_array().into_iter().flatten().filter(|l| l["state"] == json!(State::Waiting)).map(move |l| {
                let slug = l["slug"].as_str().unwrap_or_default();
                name.map_or_else(|| slug.to_string(), |n| format!("{n}:{slug}"))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_reads_without_a_clock() {
        let now = 1_000_000;
        for (then, says) in [(now, "just now"), (now + 5, "just now"), (now - 61, "1 min ago"), (now - 7200, "2 h ago"), (now - 200_000, "2 d ago")] {
            assert_eq!(ago(then, now), says);
        }
    }

    #[test]
    fn what_waits_is_named_by_the_address_other_tools_take() {
        let p = [json!({ "project": "a", "lanes": [{ "slug": "x", "state": "waiting" }, { "slug": "y", "state": "busy" }] }), json!({ "project": null, "lanes": [{ "slug": "z", "state": "waiting" }] })];
        assert_eq!(waiting(&p), ["a:x", "z"]);
    }
}
