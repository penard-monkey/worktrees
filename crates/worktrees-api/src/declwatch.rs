//! What another PROCESS wrote that the nav shows: a place's declared state,
//! the registry, and the workspaces. A lane's MCP server and the CLI write
//! those files themselves, so no body of serve's ran and nothing was emitted:
//! a note set over MCP reached the window on the poll's 30 s safety re-list
//! (measured 2026-12-22: 1.7, 23.1, 23.7 and 29.1 s), and a workspace not
//! until the window was focused.
//!
//! One `stat` a file a tick; a file is read only when its stamp moved. The
//! rule is what the nav SHOWS, never "the file changed": every finished turn
//! rewrites the sidecar's clocks (`last_worked_epoch`), and re-listing on
//! each would run git over every project for nothing.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use serde_json::{json, Value};
use worktrees_core::{registry, store, workspaces};

pub type Stamp = Option<(u128, u64)>;

fn stamp(p: &Path) -> Stamp {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos(), m.len()))
}

/// The declared fields a row draws, by slug. No clock among them.
fn shown(root: &str) -> BTreeMap<String, Value> {
    store::read_lenient(root)
        .places
        .iter()
        .map(|(slug, d)| {
            let v = json!({
                "lifecycle": d.lifecycle, "pinned": d.pinned.unwrap_or(false), "note": d.note, "title": d.title,
                "started_by": d.started_by, "handed_to": d.handed_to, "under": d.under,
            });
            (slug.clone(), v)
        })
        // A place whose first stamp is a clock shows nothing new.
        .filter(|(_, v)| v.as_object().is_some_and(|m| m.values().any(|x| !x.is_null() && x != &json!(false))))
        .collect()
}

/// The registry as the nav lists it: order, name, private.
fn listed(p: &Path) -> Vec<(String, String, bool)> {
    registry::read_lenient_at(p).projects.into_iter().map(|e| (e.root, e.name, e.private)).collect()
}

#[derive(Default)]
pub struct DeclWatch {
    places: HashMap<String, (Stamp, BTreeMap<String, Value>)>,
    registry: Option<(Stamp, Vec<(String, String, bool)>)>,
}

impl DeclWatch {
    /// Whether what the nav shows of `roots` moved since the last tick. A
    /// root's first tick takes its baseline and says nothing: a project just
    /// added moved the registry, which says it.
    pub fn moved(&mut self, roots: &[String], registry: &Path) -> bool {
        let mut moved = false;
        let at = stamp(registry);
        if self.registry.as_ref().map(|(s, _)| *s) != Some(at) {
            let now = listed(registry);
            moved |= self.registry.as_ref().is_some_and(|(_, was)| *was != now);
            self.registry = Some((at, now));
        }
        self.places.retain(|r, _| roots.contains(r));
        for root in roots {
            let at = stamp(&store::path_of(root));
            if self.places.get(root).is_some_and(|(s, _)| *s == at) {
                continue;
            }
            let now = shown(root);
            moved |= self.places.get(root).is_some_and(|(_, was)| *was != now);
            self.places.insert(root.clone(), (at, now));
        }
        moved
    }
}

/// The workspaces file as last announced, by a write of this process's own
/// (`workspaces::emit_writes`) or by [`workspaces_moved`]: shared, so a write
/// is announced once.
#[derive(Clone, Default)]
pub struct Announced(Arc<Mutex<Option<workspaces::WorkspacesFile>>>);

impl Announced {
    pub fn set(&self, f: &workspaces::WorkspacesFile) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(f.clone());
    }
}

/// `(before, after)` when `path` holds something nobody announced. The first
/// call takes the baseline; an unreadable file says nothing and is asked
/// again.
pub fn workspaces_moved(path: &Path, last: &mut Option<Stamp>, told: &Announced) -> Option<(workspaces::WorkspacesFile, workspaces::WorkspacesFile)> {
    let at = stamp(path);
    if *last == Some(at) {
        return None;
    }
    let now = workspaces::read_at(path).ok()?;
    *last = Some(at);
    let mut t = told.0.lock().unwrap_or_else(|e| e.into_inner());
    let was = t.replace(now.clone())?;
    (was != now).then_some((was, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wt-declwatch-{tag}-{}-{:x}", std::process::id(), worktrees_core::fsx::random_u64()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Both directions: every field a row draws is heard, and no clock is.
    #[test]
    fn a_shown_field_is_heard_and_a_clock_is_not() {
        let d = tmp("fields");
        let root = d.to_string_lossy().into_owned();
        let roots = vec![root.clone()];
        let reg = d.join("projects.json");
        let mut w = DeclWatch::default();
        assert!(!w.moved(&roots, &reg), "the baseline");
        type Edit = fn(&mut store::Declared);
        let heard: [(&str, Edit); 5] = [
            ("note", |d| d.note = Some("n".into())),
            ("title", |d| d.title = Some("t".into())),
            ("pin", |d| d.pinned = Some(true)),
            ("lifecycle", |d| d.lifecycle = Some("saved".into())),
            ("under", |d| d.under = Some(serde_json::from_value(json!({ "place": "(main)", "at": 1 })).unwrap())),
        ];
        for (what, f) in heard {
            store::edit(&root, "lane", f).unwrap();
            assert!(w.moved(&roots, &reg), "{what} is drawn");
            assert!(!w.moved(&roots, &reg), "{what} is said once");
        }
        let quiet: [(&str, Edit); 4] = [
            ("worked", |d| d.last_worked_epoch = Some(1_700_000_000)),
            ("opened", |d| d.last_opened_epoch = Some(1_700_000_000)),
            ("seen", |d| d.last_seen_epoch = Some(1_700_000_000)),
            ("a new place's clock", |_| {}),
        ];
        for (what, f) in quiet {
            store::edit(&root, if what.starts_with('a') { "other" } else { "lane" }, f).unwrap();
            assert!(!w.moved(&roots, &reg), "{what} is a clock");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_project_registered_renamed_or_made_private_is_heard() {
        let d = tmp("reg");
        let reg = d.join("projects.json");
        let write = |s: &str| std::fs::write(&reg, s).unwrap();
        let mut w = DeclWatch::default();
        write(r#"{"version":1,"projects":[{"root":"/r/a","name":"a"}]}"#);
        assert!(!w.moved(&[], &reg));
        write(r#"{"version":1,"projects":[{"root":"/r/a","name":"a"},{"root":"/r/bb","name":"bb"}]}"#);
        assert!(w.moved(&[], &reg));
        write(r#"{"version":1,"projects":[{"root":"/r/a","name":"a"},{"root":"/r/bb","name":"bee"}]}"#);
        assert!(w.moved(&[], &reg));
        write(r#"{"version":1,"projects":[{"root":"/r/a","name":"a","private":true},{"root":"/r/bb","name":"bee"}]}"#);
        assert!(w.moved(&[], &reg));
        assert!(!w.moved(&[], &reg));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Another process's write is said once; this process's own, which its
    /// observer announced, is not said again.
    #[test]
    fn another_processs_workspace_write_is_announced_once() {
        let d = tmp("ws");
        let p = d.join("workspaces.json");
        let (told, mut last) = (Announced::default(), None);
        assert!(workspaces_moved(&p, &mut last, &told).is_none(), "the baseline");
        crate::workspaces::create_in(&p, &d.join("projects.json"), "One").unwrap();
        let (before, after) = workspaces_moved(&p, &mut last, &told).expect("nobody announced it");
        assert_eq!((before.workspaces.len(), after.workspaces.len()), (0, 1));
        assert!(workspaces_moved(&p, &mut last, &told).is_none(), "once");
        crate::workspaces::create_in(&p, &d.join("projects.json"), "Two").unwrap();
        told.set(&workspaces::read_at(&p).unwrap());
        assert!(workspaces_moved(&p, &mut last, &told).is_none(), "its own observer said it");
        std::fs::remove_dir_all(d).unwrap();
    }
}
