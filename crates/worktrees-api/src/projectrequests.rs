//! A workspace chat's project requests, as the console reads and answers them
//! (slice 3 of docs/proposals/ideas-and-workspaces.md; the store and its rules
//! are `worktrees_core::projreq`).
//!
//! The person approves a request in the EXISTING dialog (Clone from URL…, New
//! project…, Add existing…), which does the work through its own row and
//! validators; this module only lists the requests and records the answer:
//! `decline`, or `done` with the project that dialog made. Each answer checks
//! the workspace is still there (a stale request writes nothing), that the
//! project is registered, and whether it is in the workspace yet (`partial`
//! when not, so a retry adds the membership and never clones again).
use crate::plans::Files;
use crate::Ctx;
use std::path::Path;
use worktrees_core::{projreq, registry, workspaces as store};

fn workspace(f: &Files, id: &str) -> Result<store::Workspace, String> {
    store::read_at(&f.ws)?
        .workspaces
        .into_iter()
        .find(|w| w.id == id)
        .ok_or_else(|| format!("the workspace {id} is no longer in the list: its requests are stale, and nothing was written"))
}

fn canonical(p: &str) -> String {
    std::fs::canonicalize(p).map(|c| c.to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string())
}

pub fn requests_in(f: &Files, id: &str) -> Result<serde_json::Value, String> {
    workspace(f, id)?;
    Ok(serde_json::json!({ "id": id, "requests": projreq::list_at(&f.ws, id)? }))
}

/// `answer`: `decline`, or `done` with `root`, the project the dialog made.
pub fn answer_in(f: &Files, id: &str, req: &str, answer: &str, root: Option<&str>) -> Result<projreq::Request, String> {
    let w = workspace(f, id)?;
    let a = match answer {
        "decline" => projreq::Answer::Decline,
        "done" => {
            let root = root.map(str::trim).filter(|r| !r.is_empty()).ok_or("done needs the project's root")?;
            let at = canonical(root);
            let reg = registry::read_lenient_at(&f.reg);
            if reg.by_root(&at).is_none() && reg.by_root(root).is_none() {
                return Err(format!("{root} is not a registered project: finish it in the dialog, then answer the request"));
            }
            let member = w.projects.iter().any(|p| canonical(&p.root) == at);
            projreq::Answer::Done { root: at, member }
        }
        other => return Err(format!("answer must be decline or done: got {other:?}")),
    };
    projreq::answer_at(&f.ws, id, req, a)
}

/// What one click did.
#[derive(serde::Serialize, Debug)]
pub struct Approved {
    pub request: projreq::Request,
    /// The project's root, canonical.
    pub root: String,
    /// Its registry name.
    pub project: Option<String>,
}

/// Where a clone or a new project goes when the client names no folder: the
/// folder most of the workspace's projects share, else `~/workspace`. The
/// app sends its own `defaultLocation`, which asks the `projects_parent`
/// setting first.
pub fn default_location(w: &store::Workspace) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for p in &w.projects {
        if let Some(parent) = Path::new(&p.root).parent() {
            let k = parent.to_string_lossy().into_owned();
            match counts.iter_mut().find(|(c, _)| *c == k) {
                Some((_, n)) => *n += 1,
                None => counts.push((k, 1)),
            }
        }
    }
    counts.into_iter().max_by_key(|(_, n)| *n).map(|(p, _)| p).unwrap_or_else(|| "~/workspace".into())
}

/// The registered project whose tree holds `at` (canonical), when `at` is not
/// its root: a place, its `.worktrees/`, or any folder in it.
fn inside_project(reg: &registry::Registry, at: &Path) -> Option<String> {
    reg.projects.iter().find_map(|e| {
        let root = std::fs::canonicalize(&e.root).unwrap_or_else(|_| std::path::PathBuf::from(&e.root));
        (at != root && at.starts_with(&root)).then(|| e.name.clone())
    })
}

/// A new project's folder `<location>/<name>`, by the dialogs' own rules: an
/// absolute location, one plain name, never inside `.git`, a project's tree,
/// a private project, the workspaces' or the ideas folder, never there yet.
fn new_target(f: &Files, workspaces_dir: &Path, reg: &registry::Registry, location: &str, name: &str) -> Result<std::path::PathBuf, String> {
    crate::workspace::valid_project_name(name)?;
    let base = crate::workspace::expand_home(location.trim());
    if !base.is_absolute() {
        return Err(format!("the location must be an absolute path (or start with ~): got {location:?}"));
    }
    let target = base.join(name);
    let roots: Vec<std::path::PathBuf> = reg.roots().iter().filter_map(|r| std::fs::canonicalize(r).ok()).collect();
    crate::projects::forbid_new_path(&roots, &target)?;
    worktrees_core::wsfolder::refuse_project(&target, workspaces_dir)?;
    let at = resolved(&target);
    if let Some(n) = inside_project(reg, &at) {
        return Err(format!("{} is inside the project {n}'s folder: pick another location", target.display()));
    }
    if at.starts_with(resolved(&f.ideas)) {
        return Err(format!("{} is inside the ideas folder: pick another location", target.display()));
    }
    if target.exists() {
        return Err(format!("{} already exists: pick another name or location", target.display()));
    }
    Ok(target)
}

/// `p` with its longest existing part canonicalised.
fn resolved(p: &Path) -> std::path::PathBuf {
    worktrees_core::wsfolder::resolved(p)
}

/// Approve request `req` of workspace `id` in one act: the clone (into
/// `location`), the new repository (`git init`, the seeded `.gitignore`, a
/// first commit) or the existing checkout; then it is registered, linked to
/// the workspace with who asked (`added_by`) and the request answered
/// `done`. Nothing the repository declares runs (ADR 0001). A request already
/// answered writes nothing. When the project was made but registering or
/// linking failed, the request is answered `partial`, so a second click
/// finishes the membership and never clones twice.
pub fn approve_in(
    f: &Files,
    workspaces_dir: &Path,
    id: &str,
    req: &str,
    location: Option<&str>,
    opts: &worktrees_core::clone::CloneOpts,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Approved, String> {
    use worktrees_core::Project;
    let w = workspace(f, id)?;
    let r = projreq::find_at(&f.ws, id, req)?;
    let reg = registry::read_lenient_at(&f.reg);
    let loc = location.map(str::to_string).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| default_location(&w));
    let root = match (r.state, &r.what) {
        (projreq::State::Partial, _) => r.root.clone().ok_or("the request is partial but names no project")?,
        (projreq::State::Pending, projreq::What::Add { dir }) => {
            let at = resolved(Path::new(dir));
            if let Some(n) = inside_project(&reg, &at) {
                return Err(format!("{dir} is inside the project {n}'s folder (its places live there): ask for that project itself"));
            }
            let p = Project::discover(Path::new(dir)).map_err(|e| format!("{dir}: {}", e.msg))?;
            if !worktrees_core::git::has_commits(&p.main_root) {
                return Err(format!("{dir} is a git repository with no commit yet: make one first, or ask for a new project"));
            }
            p.main_root
        }
        (projreq::State::Pending, projreq::What::Clone { url, name }) => {
            use worktrees_core::clone as wclone;
            let src = wclone::parse_source(url)?;
            let target = new_target(f, workspaces_dir, &reg, &loc, name.as_deref().unwrap_or(&src.name))?;
            let shown = wclone::redact_url(&src.url);
            crate::log::info(&format!("project request {req}: clone {shown} -> {}", target.display()));
            let out = wclone::clone_repo(&src, &target, opts, cancel, None).map_err(|e| e.message)?;
            Project::discover(Path::new(&out.dir)).map(|p| p.main_root).unwrap_or(out.dir)
        }
        (projreq::State::Pending, projreq::What::Create { name }) => {
            let target = new_target(f, workspaces_dir, &reg, &loc, name)?;
            std::fs::create_dir_all(&target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
            let dir = target.to_string_lossy().into_owned();
            let made = (|| -> Result<(), String> {
                worktrees_core::git::git_status_captured(&dir, &["init"])?;
                if crate::workspace::seed_gitignore(&dir)? {
                    worktrees_core::git::git_status_captured(&dir, &["add", ".gitignore"])?;
                }
                crate::workspace::first_commit(&dir)
            })();
            made.map_err(|e| format!("made {dir}, but setting it up as a git repository failed: {e}"))?;
            Project::discover(&target).map(|p| p.main_root).unwrap_or(dir)
        }
        (s, _) => return Err(format!("request {req} is already answered ({})", serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())),
    };
    let root = canonical(&root);
    if reg.by_root(&root).is_some_and(|e| e.private) {
        return Err(projreq::not_askable(&root));
    }
    let link = (|| -> Result<(), String> {
        registry::add_at(&f.reg, &root)?;
        store::add_project_by_at(&f.ws, id, &root, &r.added_by())?;
        Ok(())
    })();
    if let Err(e) = link {
        let _ = projreq::answer_at(&f.ws, id, req, projreq::Answer::Done { root: root.clone(), member: false });
        return Err(format!("made {root}, but adding it to the workspace failed: {e}. Approve again to finish"));
    }
    if let Ok(p) = Project::discover(Path::new(&root)) {
        worktrees_core::adopt::adopt(&p);
    }
    let request = projreq::answer_at(&f.ws, id, req, projreq::Answer::Done { root: root.clone(), member: true })?;
    let project = registry::read_lenient_at(&f.reg).by_root(&root).map(|e| e.name.clone());
    crate::log::info(&format!(
        "project request {req} approved: {} for workspace {id}, asked by {} {}",
        root,
        r.added_by().kind,
        r.chat
    ));
    Ok(Approved { request, root, project })
}

pub fn project_requests(ctx: &Ctx, id: String) -> Result<serde_json::Value, String> {
    requests_in(&Files::of(ctx), &id)
}

/// `project_request_approve`: the one click (`approve_in`), with the clone
/// pinned by the caller's fetch policy, and then the workspace's live read
/// rules rewritten (`workspacechats::write_live_rules_at`), so its running
/// chats read the project at once. `location` is the client's default folder
/// for a clone or a new project; absent, the engine's (`default_location`).
pub fn project_request_approve(ctx: &Ctx, id: String, req: String, location: Option<String>) -> Result<Approved, String> {
    let f = Files::of(ctx);
    let r = projreq::find_at(&f.ws, &id, &req)?;
    let policy = match &r.what {
        projreq::What::Clone { url, .. } => ctx.fetch_policy(&worktrees_core::clone::parse_source(url)?.url)?,
        _ => Default::default(),
    };
    let opts = worktrees_core::clone::CloneOpts { policy, ..Default::default() };
    let done = approve_in(&f, ctx.workspaces_dir(), &id, &req, location.as_deref(), &opts, &std::sync::atomic::AtomicBool::new(false))?;
    refresh_live_rules(ctx, &id);
    ctx.emit("places:changed", serde_json::Value::Null);
    Ok(done)
}

/// Rewrite workspace `id`'s live read rules, when it has a folder (a chat was
/// ever started). Logged, never fatal: the project is the person's already.
pub fn refresh_live_rules(ctx: &Ctx, id: &str) {
    use worktrees_core::workspacechats as chats;
    let Ok(folder) = worktrees_core::wsfolder::folder_at(ctx.workspaces_dir(), id) else { return };
    if std::fs::symlink_metadata(&folder).is_err() {
        return;
    }
    let Ok(w) = workspace(&Files::of(ctx), id) else { return };
    let reg = match chats::policy(&w) {
        Ok(r) => r,
        Err(e) => return crate::log::warn(&format!("live rules {id}: {e}")),
    };
    let src = chats::Sources { root: ctx.workspaces_dir(), ideas: ctx.ideas_dir(), reg: &reg };
    if let Err(e) = chats::write_live_rules_at(ctx.workspaces_dir(), &w, &src) {
        crate::log::warn(&format!("live rules {id}: {e}"));
    }
}

/// What serve's poll remembers between ticks: the files' stamps it last
/// acted on, and the last push.
#[derive(Default)]
pub struct Watch {
    requests: Option<(Option<std::time::SystemTime>, u64)>,
    rules: Option<[(Option<std::time::SystemTime>, u64); 2]>,
    pushed: Option<serde_json::Value>,
}

fn stamp(p: &Path) -> (Option<std::time::SystemTime>, u64) {
    std::fs::metadata(p).map(|m| (m.modified().ok(), m.len())).unwrap_or((None, 0))
}

/// Every pending request, as the app shows and announces it: the workspace's
/// name and the asker's beside each.
pub fn pending_view(f: &Files) -> Result<serde_json::Value, String> {
    let names: std::collections::HashMap<String, String> = store::read_at(&f.ws)?.workspaces.into_iter().map(|w| (w.id, w.name)).collect();
    let rows: Vec<serde_json::Value> = projreq::pending_at(&f.ws)?
        .into_iter()
        .filter_map(|r| {
            let name = names.get(&r.ws)?.clone();
            let mut v = serde_json::to_value(&r).ok()?;
            v["workspace"] = serde_json::Value::from(name);
            Some(v)
        })
        .collect();
    Ok(serde_json::json!({ "requests": rows }))
}

/// One poll tick: push `workspaces:requests` (every pending request) when
/// the file moved, and on the first tick whatever it holds; and when the
/// workspaces or the registry moved, rewrite the live read rules of each
/// workspace in `live` (those with a chat running).
pub fn tick(ctx: &Ctx, watch: &mut Watch, live: &[String]) {
    let f = Files::of(ctx);
    let now = stamp(&projreq::path_beside(&f.ws));
    if watch.requests != Some(now) {
        watch.requests = Some(now);
        match pending_view(&f) {
            Ok(v) if watch.pushed.as_ref() != Some(&v) => {
                ctx.emit("workspaces:requests", v.clone());
                watch.pushed = Some(v);
            }
            Ok(_) => {}
            Err(e) => crate::log::warn(&format!("project requests: {e}")),
        }
    }
    let rules = [stamp(&f.ws), stamp(&f.reg)];
    if watch.rules != Some(rules) {
        let first = watch.rules.is_none();
        watch.rules = Some(rules);
        if !first {
            for id in live {
                refresh_live_rules(ctx, id);
            }
        }
    }
}

/// `made`: the root of the project the dialog made (`done` only). Not
/// `root`: the dispatch table reads that name as a project object.
pub fn project_request_answer(ctx: &Ctx, id: String, req: String, answer: String, made: Option<String>) -> Result<projreq::Request, String> {
    answer_in(&Files::of(ctx), &id, &req, &answer, made.as_deref())
}

/// The folders a request may not name: every private project's root, and
/// the workspaces' own folder (`wsfolder::refuse_project`'s rule).
pub fn refused_roots(reg: &registry::Registry, workspaces_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<std::path::PathBuf> = reg
        .projects
        .iter()
        .filter(|e| e.private)
        .map(|e| std::fs::canonicalize(&e.root).unwrap_or_else(|_| std::path::PathBuf::from(&e.root)))
        .collect();
    v.push(std::fs::canonicalize(workspaces_dir).unwrap_or_else(|_| workspaces_dir.to_path_buf()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").current_dir(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(ok.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ok.stderr));
    }

    /// The proposal's slice 3 row, against a temp repository and a local
    /// clone: a declined or stale request writes nothing, a partial success
    /// is retried as membership alone (never a second clone), and the chat's
    /// launch-time reach does not grow.
    #[test]
    fn a_clone_request_is_answered_once_and_a_partial_one_finishes_without_a_second_clone() {
        let d = std::env::temp_dir().join(format!("wt-api-projreq-{}", worktrees_core::ulid::new()));
        fs::create_dir_all(&d).unwrap();
        let f = Files { ideas: d.join("ideas"), ws: d.join("workspaces.json"), reg: d.join("projects.json") };
        let origin = d.join("origin");
        fs::create_dir_all(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]);
        git(&origin, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "one"]);
        let w = store::create_at(&f.ws, "Empty").unwrap().id;
        let (what, why) = projreq::check(
            &projreq::Ask { kind: "clone".into(), url: Some("https://example.invalid/team/origin.git".into()), why: "the plan needs it".into(), ..Default::default() },
            &[],
        )
        .unwrap();
        let (r, _) = projreq::add_at(&f.ws, &w, "C1", what, why).unwrap();
        // The dialog's clone, as the app runs it, minus the workspace step:
        // the person's URL (here a local fixture), the request answered by root.
        let dest = d.join("dest");
        fs::create_dir_all(&dest).unwrap();
        let src = worktrees_core::clone::parse_source(&format!("file://{}", origin.display())).unwrap();
        let target = worktrees_core::clone::plan_target(&dest.to_string_lossy(), &src.name).unwrap();
        worktrees_core::clone::clone_repo(&src, &target, &Default::default(), &std::sync::atomic::AtomicBool::new(false), None).unwrap();
        let root = canonical(&target.to_string_lossy());
        // Not registered yet: refused, nothing written.
        let before = fs::read(projreq::path_beside(&f.ws)).unwrap();
        assert!(answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap_err().contains("not a registered project"));
        assert_eq!(fs::read(projreq::path_beside(&f.ws)).unwrap(), before);
        registry::add_at(&f.reg, &root).unwrap();
        let p = answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap();
        assert_eq!(p.state, projreq::State::Partial, "registered, not yet in the workspace");
        // The retry is membership only: the workspace takes it, the answer
        // finishes, and nothing clones (the target exists: a clone would fail).
        assert!(target.exists(), "the clone is there: what is left is the membership");
        store::set_projects_at(&f.ws, &w, std::slice::from_ref(&root), |_| true).unwrap();
        let done = answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap();
        assert_eq!(done.state, projreq::State::Done);
        // A second answer, and any answer for a gone workspace, write nothing.
        let before = fs::read(projreq::path_beside(&f.ws)).unwrap();
        assert!(answer_in(&f, &w, &r.id, "decline", None).is_err());
        store::remove_at(&f.ws, &w).unwrap();
        assert!(answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap_err().contains("stale"));
        assert!(requests_in(&f, &w).is_err());
        assert_eq!(fs::read(projreq::path_beside(&f.ws)).unwrap(), before);
    }

    /// One click (owner, 2026-12-06): Approve clones (or makes, or takes) the
    /// project, registers it, links it to the asking workspace with who
    /// asked, and answers the request, in one act. Answered twice, it writes
    /// nothing; a request for a folder inside a project's tree is refused.
    #[test]
    fn approving_a_request_makes_registers_and_links_the_project_in_one_act() {
        let d = std::env::temp_dir().join(format!("wt-api-approve-{}", worktrees_core::ulid::new()));
        fs::create_dir_all(&d).unwrap();
        let d = fs::canonicalize(&d).unwrap();
        let f = Files { ideas: d.join("ideas"), ws: d.join("workspaces.json"), reg: d.join("projects.json") };
        let wsdir = d.join("workspaces");
        let origin = d.join("origin");
        fs::create_dir_all(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]);
        git(&origin, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "one"]);
        let w = store::create_at(&f.ws, "Jellyfin").unwrap().id;
        let asker = projreq::Asker { kind: "chat".into(), title: "Chat 1".into(), idea: None };
        let ask = |what: projreq::What| projreq::add_by_at(&f.ws, &w, "01CHAT", Some(asker.clone()), what, "the plan needs it".into()).unwrap().0;
        let into = d.join("code");
        let loc = into.to_string_lossy().into_owned();
        let no = std::sync::atomic::AtomicBool::new(false);
        let go = |id: &str| approve_in(&f, &wsdir, &w, id, Some(&loc), &Default::default(), &no);
        // A clone (a local origin stands in for the network).
        let r = ask(projreq::What::Clone { url: format!("file://{}", origin.display()), name: Some("potluck-player".into()) });
        let done = go(&r.id).unwrap();
        let root = into.join("potluck-player").to_string_lossy().into_owned();
        assert_eq!(done.request.state, projreq::State::Done);
        assert_eq!(done.root, root);
        assert_eq!(done.project.as_deref(), Some("potluck-player"));
        assert!(registry::read_lenient_at(&f.reg).by_root(&root).is_some(), "registered");
        let ws = store::read_at(&f.ws).unwrap().workspaces.remove(0);
        let by = ws.projects.iter().find(|p| p.root == root).and_then(|p| p.added_by.clone()).expect("linked, with who asked");
        assert_eq!((by.kind.as_str(), by.id.as_str(), by.title.as_str()), ("chat", "01CHAT", "Chat 1"));
        let before = (fs::read(&f.ws).unwrap(), fs::read(projreq::path_beside(&f.ws)).unwrap());
        assert!(go(&r.id).unwrap_err().contains("already answered"));
        assert_eq!((fs::read(&f.ws).unwrap(), fs::read(projreq::path_beside(&f.ws)).unwrap()), before, "a second click writes nothing");
        // A new, empty repository: init with a first commit.
        let r = ask(projreq::What::Create { name: "tidy".into() });
        let done = go(&r.id).unwrap();
        assert!(worktrees_core::git::has_commits(&done.root), "a first commit");
        // An existing checkout.
        let r = ask(projreq::What::Add { dir: origin.to_string_lossy().into_owned() });
        assert_eq!(go(&r.id).unwrap().root, origin.to_string_lossy());
        // A folder inside a registered project's tree is refused, nothing written.
        fs::create_dir_all(Path::new(&root).join("sub")).unwrap();
        let r = ask(projreq::What::Add { dir: format!("{root}/sub") });
        let before = fs::read(&f.reg).unwrap();
        assert!(go(&r.id).unwrap_err().contains("inside the project"), "inside potluck-player");
        assert_eq!(fs::read(&f.reg).unwrap(), before);
        // A target that is there already is never written into.
        let r = ask(projreq::What::Create { name: "tidy".into() });
        assert!(go(&r.id).unwrap_err().contains("already exists"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_declined_request_writes_no_project_and_no_membership() {
        let d = std::env::temp_dir().join(format!("wt-api-projreq-d-{}", worktrees_core::ulid::new()));
        fs::create_dir_all(&d).unwrap();
        let f = Files { ideas: d.join("ideas"), ws: d.join("workspaces.json"), reg: d.join("projects.json") };
        let w = store::create_at(&f.ws, "Empty").unwrap().id;
        let (r, _) = projreq::add_at(&f.ws, &w, "C1", projreq::What::Create { name: "tidy".into() }, "why".into()).unwrap();
        let ws_before = fs::read(&f.ws).unwrap();
        let x = answer_in(&f, &w, &r.id, "decline", None).unwrap();
        assert_eq!(x.state, projreq::State::Declined);
        assert_eq!(fs::read(&f.ws).unwrap(), ws_before, "the workspace is untouched");
        assert!(!f.reg.exists(), "no project registered");
        assert_eq!(requests_in(&f, &w).unwrap()["requests"][0]["state"], "declined");
    }
}
