//! Named workspaces: lists of REFERENCES to registered projects
//! (`docs/proposals/idea-board-phases.md` §2.3, phase 2).
//!
//! `$XDG_CONFIG_HOME/worktrees/workspaces.json`, beside `projects.json`, which
//! it references. A workspace is `{id, name, projects: [{root}]}`; the list's
//! order is the nav's. A project is named by its registry `root` and nothing
//! else: a workspace never copies a project's name or settings.
//!
//! **The store never touches a project.** Removing a workspace removes the
//! list. A referenced project that leaves the registry stays referenced (the
//! app shows it as "not registered" and the user drops it by hand); nothing
//! here ever removes it for them, and nothing here writes `projects.json`.
//!
//! **Fields this build does not know are kept.** Later phases add `plan`,
//! `ideas` and `started` to a workspace (and may add to a project ref or the
//! file). Every struct carries a flattened `extra`, so an older build that
//! rewrites the file to rename a workspace does not erase them.
//!
//! **Writes are read-modify-write under a lock, then `fsx::write_atomic`**, the
//! registry's rule (`registry::edit_at`): an flock on a sidecar plus an
//! in-process mutex. A file that does not parse is never overwritten.
//!
//! Every function has an `_at(path)` form, and tests use only those. A process
//! that runs the engine for a test (`registry::forbid_real_writes`) is refused
//! a write to the REAL file, as it is for the registry.

use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const FILE: &str = "workspaces.json";
const VERSION: u32 = 1;
/// A name is a nav label. Long enough for anything a person types as one.
pub const NAME_MAX: usize = 80;
/// The colors a workspace's card may take, by NAME: each theme draws its own
/// shade of each (`--hue-<name>` in the app's tokens.css), so a card stays
/// readable in every theme. No color is the theme's accent. The app's
/// `WS_COLORS` mirrors this list, and workspaces-check.mjs holds the two equal.
pub const COLORS: &[&str] = &["blue", "purple", "green", "amber", "orange", "red", "teal", "gray"];

static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// What hears a write: the file as it was and as it is now.
pub type Observer = Arc<dyn Fn(&WorkspacesFile, &WorkspacesFile) + Send + Sync>;

/// Who hears a write, by path: [`watch_writes`]' entries.
static OBSERVERS: Mutex<Vec<(u64, PathBuf, Observer)>> = Mutex::new(Vec::new());
static NEXT_OBSERVER: AtomicU64 = AtomicU64::new(0);

/// Holds a [`watch_writes`] registration; dropping it ends it.
pub struct WriteWatch(u64);

impl Drop for WriteWatch {
    fn drop(&mut self) {
        OBSERVERS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(id, _, _)| *id != self.0);
    }
}

/// Call `f` after every write [`edit_at`] makes to `p`, with the file before
/// and after, once the write is on disk and every lock is released. This is
/// the ONE place every writer shares (create, rename, recolour, reorder,
/// membership, plan and idea links, delete), so the engine's
/// `workspaces:changed` lives here and in no caller. A write that changes
/// nothing is not a write, and is not heard. A hand edit of the file is not
/// heard either.
pub fn watch_writes(p: &Path, f: Observer) -> WriteWatch {
    let id = NEXT_OBSERVER.fetch_add(1, Ordering::SeqCst);
    OBSERVERS.lock().unwrap_or_else(|e| e.into_inner()).push((id, p.to_path_buf(), f));
    WriteWatch(id)
}

fn heard(p: &Path, before: &WorkspacesFile, after: &WorkspacesFile) {
    let hear: Vec<Observer> =
        OBSERVERS.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(_, q, _)| q == p).map(|(_, _, f)| f.clone()).collect();
    for f in hear {
        f(before, after);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ProjectRef {
    /// The registry entry's `root` (canonical main root).
    pub root: String,
    /// Who asked for it, when a conversation's request brought it in
    /// (`workspace-chat-powers.md` §11.1): "added by Chat 1". An older build
    /// keeps it in `extra` and writes it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_by: Option<AddedBy>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The conversation a project was added for: a workspace chat (`chat`) or an
/// idea conversation (`idea`), its id and its title then, and when.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct AddedBy {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Workspace {
    /// A ULID, written once at creation and never changed.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub projects: Vec<ProjectRef>,
    /// The card's color, one of `COLORS`; absent is the theme's accent. A
    /// build from before colors keeps it in `extra` and writes it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The plan it came from (phase 4, §2.3): a plan document's id in the
    /// ideas folder. One plan has at most one workspace ([`set_plan_at`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// Ideas linked to it as context (§2.3), by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ideas: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct WorkspacesFile {
    #[serde(default)]
    pub version: u32,
    /// In display order.
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl WorkspacesFile {
    fn get_mut(&mut self, id: &str) -> Result<&mut Workspace, String> {
        self.workspaces.iter_mut().find(|w| w.id == id).ok_or_else(|| format!("no workspace {id}"))
    }
}

/// `$XDG_CONFIG_HOME/worktrees/workspaces.json`.
pub fn path() -> PathBuf {
    crate::profile::config_root_pub().join(FILE)
}

/// Missing or empty = no workspaces. Anything else that does not parse is an
/// error, so a reader can say so and a writer never clobbers it.
pub fn read_at(p: &Path) -> Result<WorkspacesFile, String> {
    match fs::read(p) {
        Ok(b) if b.iter().all(u8::is_ascii_whitespace) => Ok(WorkspacesFile::default()),
        Ok(b) => serde_json::from_slice(&b)
            .map_err(|e| format!("{} is not valid JSON ({e}) — not overwriting", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(WorkspacesFile::default()),
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}

pub fn read() -> Result<WorkspacesFile, String> {
    read_at(&path())
}

/// The guard's rule on its inputs (`registry::refuse_real`'s twin).
pub(crate) fn refuse_real(p: &Path, real: &Path, forbidden: bool) -> Result<(), String> {
    if forbidden && p == real {
        return Err(format!(
            "refused: a test reached the user's real {FILE} ({}). Give the engine under test its own \
             XDG_CONFIG_HOME (in a child's environment, never set_var), or write a temp file with the `*_at` form.",
            p.display()
        ));
    }
    Ok(())
}

/// Read under the lock → mutate → atomic write, only when something changed.
pub fn edit_at<T>(p: &Path, f: impl FnOnce(&mut WorkspacesFile) -> Result<T, String>) -> Result<T, String> {
    refuse_real(p, &path(), crate::registry::real_writes_forbidden())?;
    let _serial = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = p.parent().ok_or("workspaces path has no parent")?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock_path = dir.join(format!("{FILE}.lock"));
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("{}: {e}", lock_path.display()))?;
    // SAFETY: flock gets a live descriptor; `lock` outlives the critical
    // section and closing it releases the lock on every exit path.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!("could not lock {}", lock_path.display()));
    }
    let mut file = read_at(p)?;
    let before = file.clone();
    let out = f(&mut file)?;
    let wrote = file != before;
    if wrote {
        file.version = file.version.max(VERSION);
        let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        crate::fsx::write_atomic(p, json.as_bytes(), None).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    drop(lock);
    drop(_serial);
    if wrote {
        heard(p, &before, &file);
    }
    Ok(out)
}

fn clean_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("a workspace needs a name".into());
    }
    if n.chars().count() > NAME_MAX {
        return Err(format!("a workspace name is at most {NAME_MAX} characters"));
    }
    if n.chars().any(|c| c.is_control()) {
        return Err("a workspace name cannot hold control characters".into());
    }
    Ok(n.to_string())
}

/// Names are labels the user tells apart by eye, so two may not differ only
/// by case.
fn name_taken(f: &WorkspacesFile, name: &str, except: Option<&str>) -> bool {
    let low = name.to_lowercase();
    f.workspaces.iter().any(|w| Some(w.id.as_str()) != except && w.name.to_lowercase() == low)
}

pub fn create_at(p: &Path, name: &str) -> Result<Workspace, String> {
    let name = clean_name(name)?;
    edit_at(p, |f| {
        if name_taken(f, &name, None) {
            return Err(format!("a workspace named '{name}' already exists"));
        }
        let w = Workspace { id: crate::ulid::new(), name, ..Default::default() };
        f.workspaces.push(w.clone());
        Ok(w)
    })
}

pub fn rename_at(p: &Path, id: &str, name: &str) -> Result<(), String> {
    let name = clean_name(name)?;
    edit_at(p, |f| {
        if name_taken(f, &name, Some(id)) {
            return Err(format!("a workspace named '{name}' already exists"));
        }
        f.get_mut(id)?.name = name;
        Ok(())
    })
}

/// Removes the list and nothing else. `false` when there was no such id.
pub fn remove_at(p: &Path, id: &str) -> Result<bool, String> {
    edit_at(p, |f| {
        let n = f.workspaces.len();
        f.workspaces.retain(|w| w.id != id);
        Ok(f.workspaces.len() != n)
    })
}

/// Replace a workspace's projects with `roots`, in that order. A root already
/// referenced keeps its ref (and any field a later build put on it); a NEW
/// root must satisfy `can_add` (the caller's "is it registered"), while one
/// already there is kept whether or not it still is — leaving the registry is
/// never a reason to drop it. Duplicates collapse to the first.
pub fn set_projects_at(
    p: &Path,
    id: &str,
    roots: &[String],
    can_add: impl Fn(&str) -> bool,
) -> Result<(), String> {
    edit_at(p, |f| {
        let w = f.get_mut(id)?;
        let mut old = std::mem::take(&mut w.projects);
        let mut next: Vec<ProjectRef> = Vec::with_capacity(roots.len());
        for r in roots {
            if next.iter().any(|x| &x.root == r) {
                continue;
            }
            if let Some(i) = old.iter().position(|x| &x.root == r) {
                next.push(old.remove(i));
            } else if r.is_empty() || !r.starts_with('/') {
                w.projects = old;
                return Err(format!("not a project root: {r:?}"));
            } else if !can_add(r) {
                w.projects = old;
                return Err(format!("not a registered project: {r}"));
            } else {
                next.push(ProjectRef { root: r.clone(), ..Default::default() });
            }
        }
        w.projects = next;
        Ok(())
    })
}

/// Link `root` (a registered root: the caller checked) to workspace `id`,
/// recording who asked. `false` when it is there already: nothing written,
/// and the first asker stays.
pub fn add_project_by_at(p: &Path, id: &str, root: &str, by: &AddedBy) -> Result<bool, String> {
    if root.is_empty() || !root.starts_with('/') {
        return Err(format!("not a project root: {root:?}"));
    }
    edit_at(p, |f| {
        let w = f.get_mut(id)?;
        if w.projects.iter().any(|x| x.root == root) {
            return Ok(false);
        }
        w.projects.push(ProjectRef { root: root.to_string(), added_by: Some(by.clone()), ..Default::default() });
        Ok(true)
    })
}

/// Set a workspace's card color to one of `COLORS`, or clear it (`None`, or an
/// empty string) back to the theme's accent. Any other name is refused and
/// nothing is written.
pub fn set_color_at(p: &Path, id: &str, color: Option<&str>) -> Result<(), String> {
    let color = match color.map(str::trim).filter(|c| !c.is_empty()) {
        None => None,
        Some(c) if COLORS.contains(&c) => Some(c.to_string()),
        Some(c) => return Err(format!("not a workspace color: {c:?} (one of {})", COLORS.join(", "))),
    };
    edit_at(p, |f| {
        f.get_mut(id)?.color = color;
        Ok(())
    })
}

/// Put the workspaces in the order `ids` names. An id that no longer exists is
/// ignored, and one `ids` leaves out keeps its place after the named ones: a
/// reorder computed a moment before a create or remove still lands.
pub fn reorder_at(p: &Path, ids: &[String]) -> Result<(), String> {
    edit_at(p, |f| {
        let mut rest = std::mem::take(&mut f.workspaces);
        let mut next = Vec::with_capacity(rest.len());
        for id in ids {
            if let Some(i) = rest.iter().position(|w| &w.id == id) {
                next.push(rest.remove(i));
            }
        }
        next.extend(rest);
        f.workspaces = next;
        Ok(())
    })
}

// ── phase 4: a workspace's plan and ideas (§2.3) ────────────────────────────

/// The workspace whose plan is `plan`, if any.
pub fn for_plan<'a>(f: &'a WorkspacesFile, plan: &str) -> Option<&'a Workspace> {
    f.workspaces.iter().find(|w| w.plan.as_deref() == Some(plan))
}

/// Set (or, with `None`, clear) workspace `id`'s plan. **One plan has at most
/// one workspace**: a plan another workspace already has is refused, naming
/// it. Setting the plan it has writes nothing.
pub fn set_plan_at(p: &Path, id: &str, plan: Option<&str>) -> Result<(), String> {
    if let Some(pl) = plan {
        if !crate::ulid::is_valid(pl) {
            return Err(format!("not a plan id: {pl:?}"));
        }
    }
    edit_at(p, |f| {
        if let Some(pl) = plan {
            if let Some(other) = f.workspaces.iter().find(|w| w.id != id && w.plan.as_deref() == Some(pl)) {
                return Err(format!("that plan already has a workspace, '{}': a plan has at most one", other.name));
            }
        }
        f.get_mut(id)?.plan = plan.map(str::to_string);
        Ok(())
    })
}

/// Link the idea `idea` to workspace `id` (appended, once).
pub fn link_idea_at(p: &Path, id: &str, idea: &str) -> Result<(), String> {
    if !crate::ulid::is_valid(idea) {
        return Err(format!("not an idea id: {idea:?}"));
    }
    edit_at(p, |f| {
        let w = f.get_mut(id)?;
        if !w.ideas.iter().any(|i| i == idea) {
            w.ideas.push(idea.to_string());
        }
        Ok(())
    })
}

/// Unlink `idea` from workspace `id`; one it does not hold writes nothing.
pub fn unlink_idea_at(p: &Path, id: &str, idea: &str) -> Result<(), String> {
    edit_at(p, |f| {
        f.get_mut(id)?.ideas.retain(|i| i != idea);
        Ok(())
    })
}

/// "Make workspace" from the plan `plan` (§2.3, phase 4): the workspace
/// that already has this plan, untouched (`false`), or a NEW one (`true`)
/// named `name` (`name 2`, `name 3`, … while the name is taken), holding the
/// plan, `ideas` and `roots` (each must pass `can_add`, the caller's "is it
/// registered"). One edit under the lock, so two clicks make one workspace.
pub fn from_plan_at(
    p: &Path,
    name: &str,
    plan: &str,
    ideas: &[String],
    roots: &[String],
    can_add: impl Fn(&str) -> bool,
) -> Result<(Workspace, bool), String> {
    if !crate::ulid::is_valid(plan) {
        return Err(format!("not a plan id: {plan:?}"));
    }
    let base = clean_name(name)?;
    edit_at(p, |f| {
        if let Some(w) = for_plan(f, plan) {
            return Ok((w.clone(), false));
        }
        let name = (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") })
            .find(|n| !name_taken(f, n, None))
            .expect("an unbounded range finds a free name");
        let mut projects: Vec<ProjectRef> = Vec::new();
        for r in roots {
            if !r.starts_with('/') || !can_add(r) {
                return Err(format!("not a registered project: {r}"));
            }
            if !projects.iter().any(|x| &x.root == r) {
                projects.push(ProjectRef { root: r.clone(), ..Default::default() });
            }
        }
        let mut ids: Vec<String> = Vec::new();
        for i in ideas {
            if crate::ulid::is_valid(i) && !ids.contains(i) {
                ids.push(i.clone());
            }
        }
        let w = Workspace { id: crate::ulid::new(), name, projects, plan: Some(plan.to_string()), ideas: ids, ..Default::default() };
        f.workspaces.push(w.clone());
        Ok((w, true))
    })
}

pub fn create(name: &str) -> Result<Workspace, String> {
    create_at(&path(), name)
}
pub fn rename(id: &str, name: &str) -> Result<(), String> {
    rename_at(&path(), id, name)
}
pub fn remove(id: &str) -> Result<bool, String> {
    remove_at(&path(), id)
}
pub fn set_projects(id: &str, roots: &[String], can_add: impl Fn(&str) -> bool) -> Result<(), String> {
    set_projects_at(&path(), id, roots, can_add)
}
pub fn reorder(ids: &[String]) -> Result<(), String> {
    reorder_at(&path(), ids)
}
pub fn set_color(id: &str, color: Option<&str>) -> Result<(), String> {
    set_color_at(&path(), id, color)
}
pub fn set_plan(id: &str, plan: Option<&str>) -> Result<(), String> {
    set_plan_at(&path(), id, plan)
}
pub fn link_idea(id: &str, idea: &str) -> Result<(), String> {
    link_idea_at(&path(), id, idea)
}
pub fn unlink_idea(id: &str, idea: &str) -> Result<(), String> {
    unlink_idea_at(&path(), id, idea)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Self {
            let d = std::env::temp_dir().join(format!(
                "wt-workspaces-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
            ));
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn file(&self) -> PathBuf {
            self.0.join(FILE)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    /// A project a chat or an idea conversation asked for is linked with who
    /// asked, once; a second link keeps the first record; an older build's
    /// file (the key in `extra`) reads it back, and writes it back unchanged.
    #[test]
    fn a_project_added_for_a_conversation_records_who_asked() {
        let t = Tmp::new("added-by");
        let w = create_at(&t.file(), "Home").unwrap();
        let by = AddedBy { kind: "chat".into(), id: "01ABC".into(), title: "Chat 1".into(), at: "2026-12-06T01:10:00Z".into() };
        assert!(add_project_by_at(&t.file(), &w.id, "/r/one", &by).unwrap(), "linked");
        let other = AddedBy { title: "Chat 2".into(), ..by.clone() };
        assert!(!add_project_by_at(&t.file(), &w.id, "/r/one", &other).unwrap(), "already there: nothing written");
        let got = read_at(&t.file()).unwrap().workspaces.remove(0);
        assert_eq!(got.projects.len(), 1);
        assert_eq!(got.projects[0].added_by.as_ref(), Some(&by), "the first asker stays");
        assert!(add_project_by_at(&t.file(), &w.id, "relative", &by).unwrap_err().contains("not a project root"));
        assert!(add_project_by_at(&t.file(), "nope", "/r/two", &by).is_err());
        // An older build read it into `extra` and wrote it back: still read.
        let raw = fs::read_to_string(t.file()).unwrap();
        assert!(raw.contains("\"added_by\"") && raw.contains("Chat 1"), "{raw}");
        let old: serde_json::Value = serde_json::from_str(&raw).unwrap();
        fs::write(t.file(), serde_json::to_string(&old).unwrap()).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[0].projects[0].added_by.as_ref(), Some(&by));
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn any(_: &str) -> bool {
        true
    }

    /// Every writer is heard ONCE per write that changed the file, through
    /// the one place they share, `edit_at` (the engine's `workspaces:changed`
    /// hangs on it); a write that changes nothing, a write to another file
    /// and a write after the watch is dropped are not heard.
    #[test]
    fn every_writer_is_heard_once_and_a_write_that_changes_nothing_is_not() {
        let t = Tmp::new("heard");
        let other = Tmp::new("heard-other");
        let n = Arc::new(Mutex::new(Vec::<(usize, usize)>::new()));
        let rec = n.clone();
        let watch = watch_writes(&t.file(), Arc::new(move |b: &WorkspacesFile, a: &WorkspacesFile| rec.lock().unwrap().push((b.workspaces.len(), a.workspaces.len()))));
        let heard = || std::mem::take(&mut *n.lock().unwrap());
        let a = create_at(&t.file(), "A").unwrap().id;
        assert_eq!(heard(), [(0, 1)], "create");
        let b = create_at(&t.file(), "B").unwrap().id;
        assert_eq!(heard().len(), 1, "create");
        rename_at(&t.file(), &a, "A2").unwrap();
        assert_eq!(heard().len(), 1, "rename");
        rename_at(&t.file(), &a, "A2").unwrap();
        assert_eq!(heard(), [], "a rename to the same name writes nothing");
        set_color_at(&t.file(), &a, Some("red")).unwrap();
        assert_eq!(heard().len(), 1, "recolour");
        reorder_at(&t.file(), &s(&[&b, &a])).unwrap();
        assert_eq!(heard().len(), 1, "reorder");
        set_projects_at(&t.file(), &a, &s(&["/r/a"]), any).unwrap();
        assert_eq!(heard().len(), 1, "membership");
        let (plan, idea) = (crate::ulid::new(), crate::ulid::new());
        set_plan_at(&t.file(), &a, Some(&plan)).unwrap();
        assert_eq!(heard().len(), 1, "plan");
        link_idea_at(&t.file(), &a, &idea).unwrap();
        assert_eq!(heard().len(), 1, "link an idea");
        unlink_idea_at(&t.file(), &a, &idea).unwrap();
        assert_eq!(heard().len(), 1, "unlink an idea");
        let (_, made) = from_plan_at(&t.file(), "From plan", &crate::ulid::new(), &[], &[], any).unwrap();
        assert!(made);
        assert_eq!(heard().len(), 1, "from a plan");
        from_plan_at(&t.file(), "Again", &plan, &[], &[], any).unwrap();
        assert_eq!(heard(), [], "the plan's workspace exists already: nothing written");
        assert!(rename_at(&t.file(), "nosuch", "x").is_err());
        assert_eq!(heard(), [], "a refused write is not heard");
        remove_at(&t.file(), &b).unwrap();
        assert_eq!(heard(), [(3, 2)], "delete");
        create_at(&other.file(), "Elsewhere").unwrap();
        assert_eq!(heard(), [], "another file's write");
        drop(watch);
        create_at(&t.file(), "C").unwrap();
        assert_eq!(heard(), [], "a dropped watch hears nothing");
    }

    #[test]
    fn the_guard_refuses_only_the_real_file_and_only_when_forbidden() {
        let real = Path::new("/home/u/.config/worktrees/workspaces.json");
        let e = refuse_real(real, real, true).unwrap_err();
        assert!(e.contains("real workspaces.json") && e.contains("XDG_CONFIG_HOME"), "{e}");
        assert!(refuse_real(real, real, false).is_ok());
        assert!(refuse_real(Path::new("/tmp/t/workspaces.json"), real, true).is_ok());
    }

    /// A workspace's id comes from the one generator (`crate::ulid`) and
    /// passes its one rule.
    #[test]
    fn a_workspace_id_is_a_ulid_from_the_one_generator() {
        let t = Tmp::new("ulid");
        let a = create_at(&t.file(), "A").unwrap();
        let b = create_at(&t.file(), "B").unwrap();
        assert!(crate::ulid::is_valid(&a.id) && crate::ulid::is_valid(&b.id), "{} {}", a.id, b.id);
        assert!(a.id < b.id, "made in order, sorted in order");
    }

    #[test]
    fn create_rename_reorder_remove_round_trip_in_order() {
        let t = Tmp::new("crud");
        let a = create_at(&t.file(), "  Jellyfin ").unwrap();
        let b = create_at(&t.file(), "Phone").unwrap();
        assert_eq!(a.name, "Jellyfin", "trimmed");
        assert_ne!(a.id, b.id);
        assert!(create_at(&t.file(), "phone").unwrap_err().contains("already exists"), "case-blind");
        assert!(create_at(&t.file(), "   ").is_err());
        assert!(create_at(&t.file(), &"x".repeat(NAME_MAX + 1)).is_err());
        rename_at(&t.file(), &a.id, "Media").unwrap();
        rename_at(&t.file(), &a.id, "media").unwrap(); // its own name, other case
        assert!(rename_at(&t.file(), &a.id, "Phone").is_err());
        assert!(rename_at(&t.file(), "nope", "X").unwrap_err().contains("no workspace"));
        reorder_at(&t.file(), &s(&[&b.id, "gone"])).unwrap();
        let f = read_at(&t.file()).unwrap();
        assert_eq!(f.workspaces.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["Phone", "media"]);
        assert_eq!(f.workspaces[1].id, a.id, "the id is written once");
        assert_eq!(f.version, VERSION);
        assert!(remove_at(&t.file(), &b.id).unwrap());
        assert!(!remove_at(&t.file(), &b.id).unwrap());
        assert_eq!(read_at(&t.file()).unwrap().workspaces.len(), 1);
    }

    #[test]
    fn set_projects_adds_only_what_can_be_added_and_keeps_what_is_there() {
        let t = Tmp::new("projects");
        let w = create_at(&t.file(), "W").unwrap();
        let registered = |r: &str| r != "/gone" && r != "/never";
        set_projects_at(&t.file(), &w.id, &s(&["/a", "/b", "/a"]), registered).unwrap();
        let roots = |t: &Tmp| -> Vec<String> {
            read_at(&t.file()).unwrap().workspaces[0].projects.iter().map(|p| p.root.clone()).collect()
        };
        assert_eq!(roots(&t), ["/a", "/b"], "a duplicate collapses");
        assert!(set_projects_at(&t.file(), &w.id, &s(&["/a", "/never"]), registered)
            .unwrap_err()
            .contains("not a registered project"));
        assert_eq!(roots(&t), ["/a", "/b"], "a refused set writes nothing");
        assert!(set_projects_at(&t.file(), &w.id, &s(&["relative"]), any).is_err());
        // "/gone" was added while registered, then left the registry: it stays.
        set_projects_at(&t.file(), &w.id, &s(&["/b", "/a", "/gone"]), any).unwrap();
        set_projects_at(&t.file(), &w.id, &s(&["/gone", "/b"]), registered).unwrap();
        assert_eq!(roots(&t), ["/gone", "/b"], "kept though unregistered; order is the list's");
    }

    #[test]
    fn fields_this_build_does_not_know_survive_a_rewrite() {
        let t = Tmp::new("extra");
        fs::write(
            t.file(),
            r#"{"version":1,"later":{"x":1},"workspaces":[{"id":"01A","name":"J","plan":"01P","ideas":["01I"],
               "started":[{"item":"x"}],"projects":[{"root":"/a","pinned":true}]}]}"#,
        )
        .unwrap();
        rename_at(&t.file(), "01A", "Jelly").unwrap();
        set_projects_at(&t.file(), "01A", &s(&["/b", "/a"]), any).unwrap();
        let v: Value = serde_json::from_str(&fs::read_to_string(t.file()).unwrap()).unwrap();
        assert_eq!(v["later"]["x"], 1);
        let w = &v["workspaces"][0];
        assert_eq!(w["name"], "Jelly");
        assert_eq!(w["plan"], "01P");
        assert_eq!(w["ideas"][0], "01I");
        assert_eq!(w["started"][0]["item"], "x");
        assert_eq!(w["projects"][1]["root"], "/a");
        assert_eq!(w["projects"][1]["pinned"], true, "a project ref's own fields ride along");
    }

    #[test]
    fn an_unreadable_file_is_an_error_and_is_never_overwritten() {
        let t = Tmp::new("bad");
        fs::write(t.file(), "{not json").unwrap();
        assert!(read_at(&t.file()).is_err());
        assert!(create_at(&t.file(), "W").unwrap_err().contains("not overwriting"));
        assert_eq!(fs::read_to_string(t.file()).unwrap(), "{not json");
        fs::write(t.file(), "  \n").unwrap();
        assert_eq!(read_at(&t.file()).unwrap(), WorkspacesFile::default(), "empty is empty");
    }

    #[test]
    fn one_plan_has_at_most_one_workspace() {
        let t = Tmp::new("plan");
        let (pl, idea) = (crate::ulid::new(), crate::ulid::new());
        let (w, made) = from_plan_at(&t.file(), "Plan: Jellyfin", &pl, &[idea.clone(), idea.clone(), "junk".into()], &s(&["/a", "/a"]), any).unwrap();
        assert!(made);
        assert_eq!((w.name.as_str(), w.plan.as_deref(), w.ideas.clone()), ("Plan: Jellyfin", Some(pl.as_str()), vec![idea.clone()]));
        assert_eq!(w.projects.iter().map(|p| p.root.as_str()).collect::<Vec<_>>(), ["/a"]);
        // Again from the same plan: the same workspace, nothing written.
        let m0 = fs::metadata(t.file()).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let (again, made) = from_plan_at(&t.file(), "Other name", &pl, &[], &[], any).unwrap();
        assert!(!made);
        assert_eq!(again.id, w.id);
        assert_eq!(fs::metadata(t.file()).unwrap().modified().unwrap(), m0);
        // Another workspace may not take that plan; a second plan of the same
        // name gets a free name.
        let other = create_at(&t.file(), "Other").unwrap();
        let e = set_plan_at(&t.file(), &other.id, Some(&pl)).unwrap_err();
        assert!(e.contains("already has a workspace, 'Plan: Jellyfin'"), "{e}");
        assert_eq!(read_at(&t.file()).unwrap().workspaces[1].plan, None);
        let pl2 = crate::ulid::new();
        let (w2, _) = from_plan_at(&t.file(), "plan: jellyfin", &pl2, &[], &[], any).unwrap();
        assert_eq!(w2.name, "plan: jellyfin 2");
        assert!(from_plan_at(&t.file(), "X", &crate::ulid::new(), &[], &s(&["/never"]), |r| r != "/never").unwrap_err().contains("not a registered"));
        // Its own plan again is fine; clearing frees the plan.
        set_plan_at(&t.file(), &w.id, Some(&pl)).unwrap();
        set_plan_at(&t.file(), &w.id, None).unwrap();
        set_plan_at(&t.file(), &other.id, Some(&pl)).unwrap();
        assert!(set_plan_at(&t.file(), &other.id, Some("../x")).is_err());
        // Ideas link once and unlink.
        link_idea_at(&t.file(), &other.id, &idea).unwrap();
        link_idea_at(&t.file(), &other.id, &idea).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[1].ideas, vec![idea.clone()]);
        unlink_idea_at(&t.file(), &other.id, &idea).unwrap();
        let f = read_at(&t.file()).unwrap();
        assert!(f.workspaces[1].ideas.is_empty());
        let raw = fs::read_to_string(t.file()).unwrap();
        assert!(!raw.contains("\"ideas\": []"), "an empty list is not written: {raw}");
    }

    /// The card's color (#659), the project order (#660) and phase 4's plan
    /// and ideas live in one record: no edit of one drops another.
    #[test]
    fn color_projects_plan_and_ideas_keep_each_other() {
        let t = Tmp::new("keep-all");
        let (pl, idea) = (crate::ulid::new(), crate::ulid::new());
        let w = create_at(&t.file(), "W").unwrap();
        set_color_at(&t.file(), &w.id, Some("teal")).unwrap();
        set_projects_at(&t.file(), &w.id, &s(&["/a", "/b"]), any).unwrap();
        set_plan_at(&t.file(), &w.id, Some(&pl)).unwrap();
        link_idea_at(&t.file(), &w.id, &idea).unwrap();
        let same = |what: &str, roots: &[&str], color: Option<&str>| {
            let f = read_at(&t.file()).unwrap();
            let w = &f.workspaces[0];
            assert_eq!(w.color.as_deref(), color, "{what}: color");
            assert_eq!((w.plan.as_deref(), w.ideas.as_slice()), (Some(pl.as_str()), &[idea.clone()][..]), "{what}: plan and ideas");
            assert_eq!(w.projects.iter().map(|p| p.root.as_str()).collect::<Vec<_>>(), roots, "{what}: projects");
            assert!(w.extra.is_empty(), "{what}: every field is read by its name, none falls into `extra`: {:?}", w.extra);
        };
        same("after linking", &["/a", "/b"], Some("teal"));
        set_projects_at(&t.file(), &w.id, &s(&["/b", "/a"]), any).unwrap();
        same("after a move inside it", &["/b", "/a"], Some("teal"));
        rename_at(&t.file(), &w.id, "Renamed").unwrap();
        reorder_at(&t.file(), &s(&[&w.id])).unwrap();
        set_color_at(&t.file(), &w.id, None).unwrap();
        same("after clearing the color", &["/b", "/a"], None);
        // And a workspace made from a plan takes a color as any other.
        let (m, _) = from_plan_at(&t.file(), "M", &crate::ulid::new(), &[], &[], any).unwrap();
        assert_eq!(m.color, None);
        set_color_at(&t.file(), &m.id, Some("red")).unwrap();
        set_plan_at(&t.file(), &m.id, None).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[1].color.as_deref(), Some("red"));
    }

    /// The nav's Everything Else is the page's alone (#684): derived, never
    /// stored, under an id core cannot mint. So no plan or idea can be put on
    /// it, and nothing is written; nor does a plan of that name make it.
    #[test]
    fn everything_else_takes_no_plan_and_no_idea() {
        const EE: &str = "everything-else";
        let t = Tmp::new("ee");
        create_at(&t.file(), "W").unwrap();
        let before = fs::read_to_string(t.file()).unwrap();
        let (pl, idea) = (crate::ulid::new(), crate::ulid::new());
        assert!(!crate::ulid::is_valid(EE));
        for e in [
            set_plan_at(&t.file(), EE, Some(&pl)).unwrap_err(),
            set_plan_at(&t.file(), EE, None).unwrap_err(),
            link_idea_at(&t.file(), EE, &idea).unwrap_err(),
            unlink_idea_at(&t.file(), EE, &idea).unwrap_err(),
        ] {
            assert!(e.contains(EE), "it names what was not found: {e}");
        }
        assert_eq!(fs::read_to_string(t.file()).unwrap(), before, "a refusal writes nothing");
        assert!(from_plan_at(&t.file(), "X", EE, &[], &[], any).is_err(), "nor is it a plan");
        let (w, made) = from_plan_at(&t.file(), "Everything Else", &pl, &[], &[], any).unwrap();
        assert!(made && w.id != EE && crate::ulid::is_valid(&w.id), "a plan of that name makes a named workspace: {}", w.id);
    }

    #[test]
    fn a_no_op_edit_writes_nothing() {
        let t = Tmp::new("noop");
        let w = create_at(&t.file(), "W").unwrap();
        let m0 = fs::metadata(t.file()).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        rename_at(&t.file(), &w.id, "W").unwrap();
        reorder_at(&t.file(), &s(&[&w.id])).unwrap();
        assert_eq!(fs::metadata(t.file()).unwrap().modified().unwrap(), m0);
    }
    /// A card color is a NAME from the palette, cleared back to none (the
    /// theme's accent) by `None` or "", and anything else is refused with
    /// the file untouched.
    #[test]
    fn a_color_is_a_palette_name_and_clears_back_to_none() {
        let t = Tmp::new("color");
        let w = create_at(&t.file(), "W").unwrap();
        assert_eq!(w.color, None, "a new workspace has no color of its own");
        set_color_at(&t.file(), &w.id, Some("teal")).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[0].color.as_deref(), Some("teal"));
        let raw: Value = serde_json::from_str(&fs::read_to_string(t.file()).unwrap()).unwrap();
        assert_eq!(raw["workspaces"][0]["color"], "teal");

        let before = fs::read_to_string(t.file()).unwrap();
        let e = set_color_at(&t.file(), &w.id, Some("pink")).unwrap_err();
        assert!(e.contains("not a workspace color") && e.contains("teal"), "{e}");
        assert!(set_color_at(&t.file(), "01NOPE", Some("red")).is_err(), "an unknown id is refused");
        assert_eq!(fs::read_to_string(t.file()).unwrap(), before, "a refusal writes nothing");

        set_color_at(&t.file(), &w.id, Some("")).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[0].color, None, "\"\" clears it");
        set_color_at(&t.file(), &w.id, Some("gray")).unwrap();
        set_color_at(&t.file(), &w.id, None).unwrap();
        let raw: Value = serde_json::from_str(&fs::read_to_string(t.file()).unwrap()).unwrap();
        assert!(raw["workspaces"][0].get("color").is_none(), "a cleared color leaves no key: {raw}");
        for c in COLORS {
            set_color_at(&t.file(), &w.id, Some(c)).unwrap();
        }
    }

    /// The color is the workspace's: a rename or a project change keeps it,
    /// and a hand-written one is read.
    #[test]
    fn a_color_survives_the_other_edits() {
        let t = Tmp::new("color-keep");
        fs::write(t.file(), r#"{"version":1,"workspaces":[{"id":"01W","name":"Jelly","color":"amber","projects":[]}]}"#).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[0].color.as_deref(), Some("amber"));
        rename_at(&t.file(), "01W", "Jellyfin").unwrap();
        set_projects_at(&t.file(), "01W", &s(&["/a"]), any).unwrap();
        reorder_at(&t.file(), &s(&["01W"])).unwrap();
        assert_eq!(read_at(&t.file()).unwrap().workspaces[0].color.as_deref(), Some("amber"));
    }
}
