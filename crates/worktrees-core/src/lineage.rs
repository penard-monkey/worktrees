//! Who started which place, and where it hangs (`docs/proposals/lane-children.md`).
//!
//! Three declared links per place (`store::Declared`): `started_by` (origin,
//! written once at creation), `handed_to` (written when the starter is
//! removed) and `under` (adoption, display only). This module is the ONE
//! reading of them. It is pure: it takes the places that exist, their birth
//! times and their declared state, and a liveness question it asks lazily,
//! and answers per place:
//!
//! - `starter`: `started_by`, with whether the place it names is still there;
//! - `parent`: where the place is DRAWN — the first link that holds of
//!   `under`, `handed_to`, `started_by`; absent means top level;
//! - `reports_to`: where a `report` with no `to` goes (§6) — up `handed_to`,
//!   else `started_by`, to the first place with an agent running, else
//!   `(main)`. `under` never moves a report.
//!
//! A link HOLDS only when (§2):
//! 1. the place it names exists, or is `(main)`;
//! 2. that place was not born after the link was written (a removed slug
//!    made again is a different place) — a birth time the platform cannot
//!    give passes;
//! 3. following links upward from it never comes back to the place itself
//!    — or, when it does (a loop only a hand edit can make), it is not the
//!    newest link in that loop. A tie fails them all.
//!
//! A link that fails is read as absent. Nothing here rewrites the store.
//! A link into another project (`started_by.project`) is shown as the
//! starter and never nests or routes (§3, §6 K), and so is one to a
//! workspace chat (`started_by.chat`) or an idea conversation
//! (`started_by.idea`).
//!
//! Labels, never grants: nothing may read these to decide what a caller can do.

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::store::{Declared, Link};

/// The main checkout's slug, and the top of every walk.
pub const MAIN: &str = "(main)";

/// `lineage.starter`: the recorded starter, as the header names it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Starter {
    pub place: String,
    pub at: i64,
    /// Set when the starter is in another registered project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Set when the starter is a workspace chat: its bus address. `place` is
    /// then the chat's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    /// Set when the starter is an idea conversation: its bus address
    /// (`idea:<idea>/<conv>`). `place` is then the conversation's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<String>,
    /// Set when the starter is a client of the MCP endpoint: its bus address
    /// (`client:mcp/<name>`). `place` is then its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// The place it names is gone (removed, or its slug now belongs to a
    /// place made later). Never set for another project's starter, which this
    /// snapshot cannot see.
    #[serde(default, skip_serializing_if = "is_false")]
    pub removed: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// What a place's snapshot row carries as `lineage`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Lineage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter: Option<Starter>,
    /// `under`, when it holds: who moved it, where, and when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<Link>,
    /// `handed_to`, when it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed_to: Option<Link>,
    /// The drawn parent's slug. Absent: top level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The next place up by `handed_to`, else `started_by`: where a removal
    /// of this place moves its `lanes`, and the first step of the report
    /// walk. Absent: `(main)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up: Option<String>,
    /// Where a `report` with no `to` goes now. Absent only for `(main)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_to: Option<String>,
    /// The places whose starter (holding) is this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub started: Vec<String>,
    /// The places that hang from this one by `handed_to` or `started_by`:
    /// exactly the ones a removal of this place moves up (§7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lanes: Vec<String>,
}

/// Where a default report goes, and the places on the way that were skipped
/// because no agent runs there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub to: String,
    pub skipped: Vec<String>,
}

/// The places of one project, as the rules see them.
pub struct Index<'a> {
    /// slug -> (birth epoch, declared)
    nodes: BTreeMap<&'a str, (Option<i64>, Option<&'a Declared>)>,
}

impl<'a> Index<'a> {
    /// `places`: every place that exists (the snapshot's slugs, `(main)`
    /// included or not) with its birth epoch; `decl`: the store's places.
    pub fn new(places: impl IntoIterator<Item = (&'a str, Option<i64>)>, decl: &'a BTreeMap<String, Declared>) -> Index<'a> {
        let nodes = places.into_iter().map(|(s, born)| (s, (born, decl.get(s)))).collect();
        Index { nodes }
    }

    fn decl(&self, slug: &str) -> Option<&'a Declared> {
        self.nodes.get(slug).and_then(|(_, d)| *d)
    }

    pub fn exists(&self, slug: &str) -> bool {
        slug == MAIN || self.nodes.contains_key(slug)
    }

    /// Rules 1 and 2 for a link of `slug`'s.
    fn names_live_place(&self, slug: &str, l: &Link) -> bool {
        if l.project.is_some() || l.conversation().is_some() || l.place == slug {
            return false;
        }
        if l.place == MAIN {
            return true;
        }
        match self.nodes.get(l.place.as_str()) {
            None => false,
            Some((born, _)) => born.is_none_or(|b| b <= 0 || b <= l.at),
        }
    }

    /// The first of `links` that holds rules 1 and 2 — no cycle check.
    fn first_raw(&self, slug: &str, links: &[Option<&'a Link>]) -> Option<&'a Link> {
        links.iter().flatten().copied().find(|l| self.names_live_place(slug, l))
    }

    /// The first of `links` that holds all three rules, with `chain` the raw
    /// step the cycle check walks.
    fn first_holding(&self, slug: &str, links: &[Option<&'a Link>], chain: fn(&Self, &str) -> Option<&'a Link>) -> Option<&'a Link> {
        links.iter().flatten().copied().filter(|l| self.names_live_place(slug, l)).find(|l| {
            // Rule 3: walk the RAW chain up from the candidate. When it comes
            // back to `slug`, the loop is a hand edit's (every writer refuses
            // one), and the link read as absent is the NEWEST in it — the one
            // that closed it — so an adoption never outvotes the recorded
            // origin. A tie fails every link in it. A loop elsewhere just
            // stops the walk.
            let mut seen = Seen::new();
            let mut cur = l.place.clone();
            let mut others: Vec<i64> = Vec::new();
            while cur != MAIN && seen.insert(cur.clone()) {
                if cur == slug {
                    return others.iter().any(|at| *at > l.at);
                }
                match chain(self, &cur) {
                    Some(next) => {
                        others.push(next.at);
                        cur = next.place.clone();
                    }
                    None => break,
                }
            }
            true
        })
    }

    fn draw_links(&self, slug: &str) -> [Option<&'a Link>; 3] {
        let d = self.decl(slug);
        [d.and_then(|d| d.under.as_ref()), d.and_then(|d| d.handed_to.as_ref()), d.and_then(|d| d.started_by.as_ref())]
    }

    fn up_links(&self, slug: &str) -> [Option<&'a Link>; 2] {
        let d = self.decl(slug);
        [d.and_then(|d| d.handed_to.as_ref()), d.and_then(|d| d.started_by.as_ref())]
    }

    fn raw_draw(&self, slug: &str) -> Option<&'a Link> {
        self.first_raw(slug, &self.draw_links(slug))
    }

    fn raw_up(&self, slug: &str) -> Option<&'a Link> {
        self.first_raw(slug, &self.up_links(slug))
    }

    /// The drawn parent's slug; `None` for top level.
    pub fn parent(&self, slug: &str) -> Option<String> {
        self.first_holding(slug, &self.draw_links(slug), Self::raw_draw).map(|l| l.place.clone()).filter(|p| p != MAIN)
    }

    /// The next place up for reports (`handed_to`, else `started_by`);
    /// `None` for `(main)` / top.
    pub fn up(&self, slug: &str) -> Option<String> {
        self.first_holding(slug, &self.up_links(slug), Self::raw_up).map(|l| l.place.clone()).filter(|p| p != MAIN)
    }

    /// §6 rules 3 and 4: the nearest ancestor up the report chain that
    /// `live` says has an agent running, else `(main)`.
    pub fn route(&self, slug: &str, live: &dyn Fn(&str) -> bool) -> Route {
        let mut skipped = Vec::new();
        let mut seen = Seen::new();
        let mut cur = slug.to_string();
        seen.insert(cur.clone());
        while let Some(next) = self.up(&cur) {
            if !seen.insert(next.clone()) {
                break;
            }
            if live(&next) {
                return Route { to: next, skipped };
            }
            skipped.push(next.clone());
            cur = next;
        }
        Route { to: MAIN.to_string(), skipped }
    }

    /// `slug`'s whole lineage. `live` is asked only for places on its report
    /// chain, and for the bus address of a workspace chat that started it.
    pub fn lineage(&self, slug: &str, live: &dyn Fn(&str) -> bool) -> Lineage {
        let d = self.decl(slug);
        let starter = d.and_then(|d| d.started_by.as_ref()).filter(|l| l.project.is_some() || l.conversation().is_some() || l.place != slug).map(|l| Starter {
            place: l.place.clone(),
            at: l.at,
            project: l.project.clone(),
            chat: l.chat.clone(),
            idea: l.idea.clone(),
            client: l.client.clone(),
            removed: l.project.is_none() && l.conversation().is_none() && !self.names_live_place(slug, l),
        });
        // All three rules: a link a loop voids is not shown, or a header would
        // say "moved under X" for a move that draws nothing.
        let holding = |l: Option<&'a Link>, chain: fn(&Self, &str) -> Option<&'a Link>| self.first_holding(slug, &[l], chain).cloned();
        let others = || self.nodes.keys().filter(|s| **s != slug);
        Lineage {
            starter,
            under: holding(d.and_then(|d| d.under.as_ref()), Self::raw_draw),
            handed_to: holding(d.and_then(|d| d.handed_to.as_ref()), Self::raw_up),
            parent: self.parent(slug),
            up: self.up(slug),
            // A chat, an idea conversation or a client that started this place takes
            // its reports while `live` says it does (the MCP `report`'s own
            // rule), so the two agree.
            reports_to: (slug != MAIN).then(|| match d.and_then(|d| d.started_by.as_ref()).and_then(|l| l.conversation()) {
                Some(chat) if live(chat) => chat.to_string(),
                _ => self.route(slug, live).to,
            }),
            started: others()
                .filter(|s| {
                    self.decl(s)
                        .and_then(|d| d.started_by.as_ref())
                        .is_some_and(|l| l.place == slug && self.names_live_place(s, l))
                })
                .map(|s| s.to_string())
                .collect(),
            lanes: others().filter(|s| self.up(s).as_deref() == Some(slug)).map(|s| s.to_string()).collect(),
        }
    }

    /// Every place's lineage, asking `live` at most once per place.
    pub fn resolve_all(&self, live: &dyn Fn(&str) -> bool) -> HashMap<String, Lineage> {
        let memo: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
        let cached = |s: &str| -> bool {
            if let Some(v) = memo.borrow().get(s) {
                return *v;
            }
            let v = live(s);
            memo.borrow_mut().insert(s.to_string(), v);
            v
        };
        self.nodes.keys().map(|s| (s.to_string(), self.lineage(s, &cached))).collect()
    }

    /// What removing `slug` does (§7): the lanes that hang from it and the
    /// place they move up to.
    pub fn handoff(&self, slug: &str) -> (Vec<String>, String) {
        let lanes = self.nodes.keys().filter(|s| **s != slug && self.up(s).as_deref() == Some(slug)).map(|s| s.to_string()).collect();
        (lanes, self.up(slug).unwrap_or_else(|| MAIN.to_string()))
    }

    /// Whether `slug` may be drawn under `target` (`(main)` = top level):
    /// both exist, `slug` is not `(main)`, and the move makes no cycle.
    pub fn check_under(&self, slug: &str, target: &str) -> Result<(), String> {
        if slug == MAIN {
            return Err("(main) is the top of every project; it cannot be moved".into());
        }
        if !self.nodes.contains_key(slug) {
            return Err(format!("no such place: {slug}"));
        }
        if !self.exists(target) {
            return Err(format!("no such place to move it under: {target}"));
        }
        if target == slug {
            return Err(format!("{slug} cannot be drawn under itself"));
        }
        // The target's drawn chain must not pass through `slug`, or the move
        // closes a cycle (§8: refused at write time).
        let mut seen = Seen::new();
        let mut cur = Some(target.to_string());
        while let Some(c) = cur {
            if c == slug {
                return Err(format!("{target} is drawn under {slug}; moving {slug} under it would make a cycle"));
            }
            if !seen.insert(c.clone()) {
                break;
            }
            cur = self.parent(&c);
        }
        Ok(())
    }
}

/// Where `slug`'s report with no `to` goes in `p` now (§6 rules 3-4), and its
/// lineage for the reply's wording. For a caller with no snapshot in hand —
/// the MCP `report` arm: one `git worktree list`, a stat per place, one store
/// read, and `live` asked only up the chain.
pub fn route_in(p: &crate::project::Project, slug: &str, live: &dyn Fn(&str) -> bool) -> (Route, Lineage) {
    let store = crate::store::read_lenient(&p.main_root);
    let births = p.place_births();
    let index = Index::new(births.iter().map(|(s, b)| (s.as_str(), *b)), &store.places);
    (index.route(slug, live), index.lineage(slug, &|_| false))
}

/// `Project::agent_running` for any place of `p`, fetching the panes and the
/// Claude probes once, on the first question.
pub fn live_reader(p: &crate::project::Project) -> impl Fn(&str) -> bool + '_ {
    let state: std::cell::OnceCell<(HashMap<String, String>, Option<crate::tmux::PaneList>, Vec<crate::agent::ClaudeProbe>)> =
        std::cell::OnceCell::new();
    move |slug: &str| {
        let (paths, panes, probes) = state.get_or_init(|| {
            let paths = p.place_index().into_iter().map(|r| (r.slug, r.path)).collect();
            let panes = crate::tmux::PaneList::fetch();
            let probes = crate::agent::live_probes_in(panes.as_ref());
            (paths, panes, probes)
        });
        paths.get(slug).is_some_and(|path| p.agent_running(slug, path, probes, panes.as_ref()))
    }
}

/// Cut a place row's references into ANOTHER project, for a caller that may
/// not see other projects (a device whose scope is a list, an MCP server whose
/// cross-project reach is off). The only such reference lineage can make is a
/// starter in another project: `lineage.starter` and the raw
/// `declared.started_by` become `{at, elsewhere: true}` — no project name, no
/// slug. Every other lineage field names places of the row's own project,
/// which such a caller may list anyway (grants reach projects, not places).
/// A scope is a list of ROOTS and a starter names a registry NAME, so a
/// project the caller does see is cut too: the cut never needs the registry.
pub fn cut_foreign_starter(place: &mut serde_json::Value) {
    for ptr in ["/lineage/starter", "/declared/started_by"] {
        if let Some(v) = place.pointer_mut(ptr) {
            // A chat starter names a workspace, which such a caller may not
            // see either; an idea starter names an idea of the user's, and a client
            // starter another of the user's clients.
            if ["project", "chat", "idea", "client"].iter().any(|k| v.get(*k).is_some_and(|p| !p.is_null())) {
                let at = v.get("at").cloned().unwrap_or(serde_json::Value::Null);
                *v = serde_json::json!({ "at": at, "elsewhere": true });
            }
        }
    }
    // Where its reports go is that same starter by its address. A slug has no
    // `/`, so a place of the row's own project is never cut.
    for ptr in ["/lineage/reports_to", "/unreported_finish/reports_to"] {
        if let Some(v) = place.pointer_mut(ptr).filter(|v| v.as_str().is_some_and(|s| s.contains('/'))) {
            *v = serde_json::json!("its starter");
        }
    }
}

/// Whether `place_status`'s answer for a place means an agent runs there,
/// for the report walk (§6): busy, waiting or idle. NOT `unknown` — a program
/// that is not a shell and that no harness reports on (an editor, a dev
/// server) reads no mail, and a report filed there waits silently, where one
/// sent a place further up is read (§6.1). Not `none`: a pane back at its
/// shell reads nothing either.
pub fn counts_as_live(state: crate::activity::State) -> bool {
    use crate::activity::State;
    matches!(state, State::Busy | State::Waiting | State::Idle)
}

/// The reply's words for a default report that `route` sent somewhere other
/// than plain `(main)`, or `None` when it went to `(main)` with nothing on
/// the way (today's behaviour, said as today). Each clause says what `live`
/// READ, which is true when `live` is `counts_as_live` over `place_status`'s
/// answer: "which has an agent running" only for the place it answered yes
/// for (busy, waiting or idle); "shows no running agent" for one it answered
/// no for, which may still run a program, or an agent that reports nothing.
pub fn route_note(route: &Route, me: &Lineage) -> Option<String> {
    if route.to == MAIN && route.skipped.is_empty() {
        return None;
    }
    let first = route.skipped.first().unwrap_or(&route.to);
    let starter = me.starter.as_ref().filter(|s| s.project.is_none() && s.chat.is_none() && s.idea.is_none() && !s.removed).map(|s| s.place.as_str());
    let named = if starter == Some(first.as_str()) {
        format!("your starter {first}")
    } else {
        format!("{first}, the lane above you")
    };
    Some(if route.skipped.is_empty() {
        format!("No `to`: sent to {named}, which has an agent running.")
    } else if route.to == MAIN {
        let rest = if route.skipped.len() > 1 { ", nor does any lane above it" } else { "" };
        format!("No `to`: {named} shows no running agent{rest}. Sent to (main).")
    } else {
        format!("No `to`: {named} shows no running agent. Sent to the next lane up, {}.", route.to)
    })
}

/// A set used by walks to stop on a loop a hand edit made.
type Seen = HashSet<String>;

#[cfg(test)]
mod tests {
    use super::*;

    fn link(place: &str, at: i64) -> Option<Link> {
        Some(Link::to(place, at))
    }

    struct World {
        born: Vec<(String, Option<i64>)>,
        decl: BTreeMap<String, Declared>,
    }

    impl World {
        fn new() -> World {
            World { born: vec![(MAIN.into(), Some(1))], decl: BTreeMap::new() }
        }
        fn place(mut self, slug: &str, born: i64) -> World {
            self.born.push((slug.into(), Some(born)));
            self
        }
        fn started(mut self, slug: &str, by: &str, at: i64) -> World {
            self.decl.entry(slug.into()).or_default().started_by = link(by, at);
            self
        }
        fn handed(mut self, slug: &str, to: &str, at: i64, from: &str) -> World {
            let mut l = Link::to(to, at);
            l.from = Some(from.into());
            self.decl.entry(slug.into()).or_default().handed_to = Some(l);
            self
        }
        fn under(mut self, slug: &str, to: &str, at: i64) -> World {
            self.decl.entry(slug.into()).or_default().under = link(to, at);
            self
        }
        fn index(&self) -> Index<'_> {
            Index::new(self.born.iter().map(|(s, b)| (s.as_str(), *b)), &self.decl)
        }
    }

    fn nobody(_: &str) -> bool {
        false
    }

    /// A family: A started B, B started C.
    fn family() -> World {
        World::new().place("a", 10).place("b", 20).place("c", 30).started("b", "a", 15).started("c", "b", 25)
    }

    #[test]
    fn a_holding_starter_is_the_parent_at_any_depth() {
        let w = family();
        let i = w.index();
        assert_eq!(i.parent("a"), None);
        assert_eq!(i.parent("b").as_deref(), Some("a"));
        assert_eq!(i.parent("c").as_deref(), Some("b"));
        assert_eq!(i.lineage("c", &nobody).starter.map(|s| s.place), Some("b".into()));
        assert_eq!(i.lineage("a", &nobody).started, vec!["b".to_string()]);
        assert_eq!(i.lineage("a", &nobody).lanes, vec!["b".to_string()]);
    }

    #[test]
    fn a_place_with_no_record_is_top_level_and_reports_to_main() {
        let w = World::new().place("old", 10);
        let i = w.index();
        let l = i.lineage("old", &|_| true);
        assert_eq!(l, Lineage { reports_to: Some(MAIN.into()), ..Default::default() });
        assert_eq!(i.lineage(MAIN, &nobody).reports_to, None, "(main) reports to nobody by default");
    }

    #[test]
    fn rule_1_a_starter_that_no_longer_exists_does_not_hold() {
        let w = World::new().place("c", 30).started("c", "gone", 25);
        let i = w.index();
        assert_eq!(i.parent("c"), None);
        let s = i.lineage("c", &nobody).starter.expect("still named");
        assert!(s.removed, "the header says (removed)");
        assert_eq!(i.route("c", &|_| true).to, MAIN);
    }

    #[test]
    fn rule_2_a_slug_made_again_after_the_link_is_a_different_place() {
        // `a` was removed and made again at 50; the link was written at 15.
        let w = World::new().place("a", 50).place("b", 20).started("b", "a", 15);
        let i = w.index();
        assert_eq!(i.parent("b"), None);
        assert!(i.lineage("b", &nobody).starter.unwrap().removed);
        assert_eq!(i.route("b", &|_| true).to, MAIN);
        assert!(i.lineage("a", &nobody).started.is_empty(), "the new `a` started nothing");
    }

    #[test]
    fn rule_2_passes_when_the_platform_gives_no_birth_time() {
        let mut w = World::new().place("b", 20).started("b", "a", 15);
        w.born.push(("a".into(), None));
        assert_eq!(w.index().parent("b").as_deref(), Some("a"));
    }

    #[test]
    fn rule_3_a_cycle_a_hand_edit_made_is_read_as_absent() {
        let w = World::new().place("a", 10).place("b", 20).under("a", "b", 30).under("b", "a", 30);
        let i = w.index();
        assert_eq!(i.parent("a"), None);
        assert_eq!(i.parent("b"), None);
        // A self-link never holds either.
        let w = World::new().place("a", 10).started("a", "a", 20);
        assert_eq!(w.index().parent("a"), None);
        assert_eq!(w.index().lineage("a", &nobody).starter, None);
    }

    #[test]
    fn a_cycle_falls_back_to_the_next_link() {
        // b started by a; a hand edit put a under b. a's `under` would close
        // a loop, so a stays top level, and b stays under a.
        let w = World::new().place("a", 10).place("b", 20).started("b", "a", 15).under("a", "b", 30);
        let i = w.index();
        assert_eq!(i.parent("a"), None);
        assert_eq!(i.parent("b").as_deref(), Some("a"));
    }

    #[test]
    fn under_wins_the_drawing_and_never_the_report() {
        let w = family().place("x", 5).under("c", "x", 40);
        let i = w.index();
        assert_eq!(i.parent("c").as_deref(), Some("x"));
        assert_eq!(i.route("c", &|s| s == "b" || s == "x").to, "b", "reports still follow the starter");
        let l = i.lineage("c", &nobody);
        assert_eq!(l.under.map(|u| u.place), Some("x".into()));
        assert_eq!(l.starter.map(|s| s.place), Some("b".into()), "started_by survives adoption");
        // Adopted to the top level.
        let w = family().under("c", MAIN, 40);
        assert_eq!(w.index().parent("c"), None);
    }

    #[test]
    fn handed_to_outranks_started_by_for_drawing_and_reports() {
        // b was removed; c was handed to a.
        let w = World::new().place("a", 10).place("c", 30).started("c", "b", 25).handed("c", "a", 50, "b");
        let i = w.index();
        assert_eq!(i.parent("c").as_deref(), Some("a"));
        assert_eq!(i.route("c", &|s| s == "a").to, "a");
        let l = i.lineage("c", &nobody);
        assert!(l.starter.unwrap().removed);
        assert_eq!(l.handed_to.and_then(|h| h.from), Some("b".into()));
        assert_eq!(i.lineage("a", &nobody).lanes, vec!["c".to_string()]);
        assert!(i.lineage("a", &nobody).started.is_empty());
        assert_eq!(i.lineage("c", &nobody).up.as_deref(), Some("a"));
        assert_eq!(i.lineage("a", &nobody).up, None);
    }

    #[test]
    fn a_report_goes_to_the_nearest_live_ancestor() {
        let w = family();
        let i = w.index();
        assert_eq!(i.route("c", &|s| s == "b" || s == "a"), Route { to: "b".into(), skipped: vec![] });
        // b closed: skipped, a gets it.
        assert_eq!(i.route("c", &|s| s == "a"), Route { to: "a".into(), skipped: vec!["b".into()] });
        // nothing live: (main), live or not.
        assert_eq!(i.route("c", &nobody), Route { to: MAIN.into(), skipped: vec!["b".into(), "a".into()] });
        // b reopened: back to b, nothing written.
        assert_eq!(i.route("c", &|s| s == "b").to, "b");
    }

    #[test]
    fn a_starter_in_another_project_is_shown_and_skipped() {
        let mut w = World::new().place("c", 30);
        let mut l = Link::to("design", 25);
        l.project = Some("other".into());
        w.decl.entry("c".into()).or_default().started_by = Some(l);
        let i = w.index();
        assert_eq!(i.parent("c"), None, "never nests across projects");
        assert_eq!(i.route("c", &|_| true).to, MAIN);
        let s = i.lineage("c", &nobody).starter.unwrap();
        assert_eq!((s.project.as_deref(), s.place.as_str(), s.removed), (Some("other"), "design", false));
        // Two repos' lanes can share a slug: a starter in another project
        // named like this place is not a self link.
        let mut w = World::new().place("lane", 30);
        w.decl.entry("lane".into()).or_default().started_by = Some(Link { project: Some("other".into()), ..Link::to("lane", 25) });
        let s = w.index().lineage("lane", &nobody).starter.expect("another project's lane is no self link");
        assert_eq!((s.project.as_deref(), s.place.as_str()), (Some("other"), "lane"));
    }

    #[test]
    fn resolve_all_asks_liveness_once_per_place_and_only_on_chains() {
        let w = family().place("lone", 5);
        let asked = RefCell::new(Vec::<String>::new());
        let live = |s: &str| {
            asked.borrow_mut().push(s.to_string());
            false
        };
        let all = w.index().resolve_all(&live);
        assert_eq!(all["c"].reports_to.as_deref(), Some(MAIN));
        let mut a = asked.into_inner();
        a.sort();
        assert_eq!(a, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn handoff_names_the_lanes_and_the_next_place_up() {
        let w = family().place("d", 35).started("d", "b", 33).place("e", 36).started("e", "x", 34).under("e", "b", 37);
        let i = w.index();
        // Removing b: c and d move to a; e was only DRAWN under b and moves nowhere.
        assert_eq!(i.handoff("b"), (vec!["c".to_string(), "d".to_string()], "a".to_string()));
        // Removing a top-level starter hands to (main).
        assert_eq!(i.handoff("a"), (vec!["b".to_string()], MAIN.to_string()));
        assert_eq!(i.handoff("c"), (vec![], "b".to_string()));
    }

    #[test]
    fn the_route_note_names_the_starter_and_what_was_skipped() {
        let w = family();
        let i = w.index();
        let me = i.lineage("c", &nobody);
        let note = |live: &dyn Fn(&str) -> bool| route_note(&i.route("c", live), &me);
        assert_eq!(note(&|s| s == "b").as_deref(), Some("No `to`: sent to your starter b, which has an agent running."));
        assert_eq!(note(&|s| s == "a").as_deref(), Some("No `to`: your starter b shows no running agent. Sent to the next lane up, a."));
        assert_eq!(note(&nobody).as_deref(), Some("No `to`: your starter b shows no running agent, nor does any lane above it. Sent to (main)."));
        // A place with no lineage: today's (main), said as today.
        let w = World::new().place("old", 10);
        let i = w.index();
        assert_eq!(route_note(&i.route("old", &nobody), &i.lineage("old", &nobody)), None);
    }

    /// The shared cases (`tests/fixtures/lineage/cases.json`): this rule's
    /// answer for each is its `expect`, and `app/scripts/lineage-check.mjs`
    /// holds the mock's resolver to the same file — the drift check for the
    /// mock's copy of the rule. `WT_BLESS_LINEAGE=1` rewrites `expect`.
    #[test]
    fn the_shared_cases_are_this_rules_answers() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/lineage/cases.json");
        let mut file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let bless = std::env::var("WT_BLESS_LINEAGE").is_ok_and(|v| v == "1");
        let mut wrong = Vec::new();
        for case in file["cases"].as_array_mut().unwrap() {
            let born: Vec<(String, Option<i64>)> = case["places"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p["slug"].as_str().unwrap().to_string(), p["born"].as_i64()))
                .collect();
            let decl: BTreeMap<String, Declared> = serde_json::from_value(case["declared"].clone()).unwrap();
            let live: Vec<String> = serde_json::from_value(case["live"].clone()).unwrap();
            let index = Index::new(born.iter().map(|(s, b)| (s.as_str(), *b)), &decl);
            let got: BTreeMap<String, Lineage> = index.resolve_all(&|s| live.iter().any(|l| l == s)).into_iter().collect();
            let got = serde_json::to_value(got).unwrap();
            if bless {
                case["expect"] = got;
            } else if case["expect"] != got {
                wrong.push(format!("{}: expected {} got {}", case["name"], case["expect"], got));
            }
        }
        if bless {
            std::fs::write(path, serde_json::to_string_pretty(&file).unwrap() + "\n").unwrap();
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Live means an agent runs and reads mail: busy, waiting, idle. An
    /// `unknown` program and a bare shell do not.
    #[test]
    fn only_a_running_agent_counts_as_live() {
        use crate::activity::State;
        assert!(counts_as_live(State::Busy));
        assert!(counts_as_live(State::Waiting));
        assert!(counts_as_live(State::Idle));
        assert!(!counts_as_live(State::Unknown), "a pane running something no harness reports on reads no mail");
        assert!(!counts_as_live(State::None));
    }

    #[test]
    fn check_under_refuses_main_unknown_self_and_cycles() {
        let w = family();
        let i = w.index();
        assert!(i.check_under("c", MAIN).is_ok());
        assert!(i.check_under("c", "a").is_ok());
        assert!(i.check_under(MAIN, "a").is_err());
        assert!(i.check_under("nope", "a").is_err());
        assert!(i.check_under("c", "nope").is_err());
        assert!(i.check_under("c", "c").is_err());
        let e = i.check_under("a", "c").unwrap_err();
        assert!(e.contains("cycle") || e.contains("under itself"), "{e}");
    }

    /// A starter that is a workspace chat names a workspace, so a caller that
    /// may not see other projects gets it cut like another project's.
    #[test]
    fn a_chat_starter_is_cut_like_another_projects() {
        let chat = "workspace:01JC90A1000000000000000000/01JC90A1000000000000000001";
        let mut row = serde_json::json!({ "lineage": { "starter": { "place": "01JC90A1000000000000000001", "at": 5, "chat": chat } }, "declared": { "started_by": { "place": "01JC90A1000000000000000001", "at": 5, "chat": chat } } });
        cut_foreign_starter(&mut row);
        assert_eq!(row["lineage"]["starter"], serde_json::json!({ "at": 5, "elsewhere": true }));
        assert_eq!(row["declared"]["started_by"], serde_json::json!({ "at": 5, "elsewhere": true }));
    }

    /// A place a workspace chat started reports to it while it takes reports,
    /// so `reports_to` names where a report with no `to` goes now.
    #[test]
    fn a_chat_starter_takes_reports_while_it_is_live() {
        let chat = "workspace:01JC90A1000000000000000000/01JC90A1000000000000000001";
        let mut decl = BTreeMap::new();
        decl.insert("kid".to_string(), Declared { started_by: Some(Link { chat: Some(chat.into()), ..Link::to("01JC90A1000000000000000001", 5) }), ..Default::default() });
        let i = Index::new([("kid", Some(1))], &decl);
        assert_eq!(i.lineage("kid", &|s| s == chat).reports_to.as_deref(), Some(chat));
        assert_eq!(i.lineage("kid", &|_| false).reports_to.as_deref(), Some(MAIN), "not live: (main), as the report goes");
    }

    /// A place an idea conversation started is shown with it, never nested,
    /// and reports to it while it takes reports, as a chat's does.
    #[test]
    fn an_idea_starter_takes_reports_while_it_is_live_and_never_nests() {
        let idea = "idea:01JC90A1000000000000000000/01JC90A1000000000000000001";
        let mut decl = BTreeMap::new();
        decl.insert("kid".to_string(), Declared { started_by: Some(Link { idea: Some(idea.into()), ..Link::to("01JC90A1000000000000000001", 5) }), ..Default::default() });
        let i = Index::new([("kid", Some(1))], &decl);
        let l = i.lineage("kid", &|s| s == idea);
        assert_eq!(l.reports_to.as_deref(), Some(idea));
        let s = l.starter.unwrap();
        assert_eq!((s.idea.as_deref(), s.removed), (Some(idea), false), "shown, not a removed place");
        assert!(l.parent.is_none() && l.up.is_none(), "never nested or routed through");
        assert_eq!(i.lineage("kid", &|_| false).reports_to.as_deref(), Some(MAIN), "not live: (main)");
    }

    /// An idea starter names an idea of the user's, so a scoped caller gets
    /// it cut like a chat's.
    #[test]
    fn an_idea_starter_is_cut_like_a_chats() {
        let idea = "idea:01JC90A1000000000000000000/01JC90A1000000000000000001";
        let mut row = serde_json::json!({ "lineage": { "starter": { "place": "01JC90A1000000000000000001", "at": 5, "idea": idea } }, "declared": { "started_by": { "place": "01JC90A1000000000000000001", "at": 5, "idea": idea } } });
        cut_foreign_starter(&mut row);
        assert_eq!(row["lineage"]["starter"], serde_json::json!({ "at": 5, "elsewhere": true }));
        assert_eq!(row["declared"]["started_by"], serde_json::json!({ "at": 5, "elsewhere": true }));
    }

    /// A place a client of the MCP endpoint started: shown with it, never
    /// nested, reporting to it while it is connected, and cut for a caller
    /// that may not see the user's other clients.
    #[test]
    fn a_client_starter_takes_reports_while_connected_and_is_cut() {
        let client = "client:mcp/duet";
        let mut decl = BTreeMap::new();
        // A place of the client's own name is not its starter.
        decl.insert("kid".to_string(), Declared { started_by: Some(Link { client: Some(client.into()), ..Link::to("duet", 5) }), ..Default::default() });
        let i = Index::new([("kid", Some(1)), ("duet", Some(1))], &decl);
        let l = i.lineage("kid", &|s| s == client);
        assert_eq!(l.reports_to.as_deref(), Some(client));
        let s = l.starter.clone().unwrap();
        assert_eq!((s.client.as_deref(), s.removed), (Some(client), false));
        assert!(l.parent.is_none() && l.up.is_none());
        assert!(i.lineage("duet", &|_| false).started.is_empty());
        assert_eq!(i.lineage("kid", &|_| false).reports_to.as_deref(), Some(MAIN), "not connected: (main)");
        let mut row = serde_json::json!({ "lineage": l, "declared": { "started_by": { "place": "duet", "at": 5, "client": client } }, "unreported_finish": { "reports_to": client } });
        cut_foreign_starter(&mut row);
        assert!(!row.to_string().contains("client:mcp"), "its address is on no field: {row}");
        assert_eq!(row["unreported_finish"]["reports_to"], "its starter");
        assert_eq!(row["lineage"]["starter"], serde_json::json!({ "at": 5, "elsewhere": true }));
        assert_eq!(row["declared"]["started_by"], serde_json::json!({ "at": 5, "elsewhere": true }));
    }
}
