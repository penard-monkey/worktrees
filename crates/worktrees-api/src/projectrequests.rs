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
    if approving(id, req) {
        return Err(format!("request {req} is being approved: wait for that to finish"));
    }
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

/// The requests being approved now, `<workspace>/<request>`: one approve at
/// a time per request, and no decline under a running one (review S2).
/// Serve is the one engine, so a process-wide set holds every window.
static APPROVING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn approving(id: &str, req: &str) -> bool {
    APPROVING.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|k| *k == format!("{id}/{req}"))
}

/// Holds a request in [`APPROVING`] until dropped.
struct Approving(String);

impl Approving {
    fn take(id: &str, req: &str) -> Result<Self, String> {
        let key = format!("{id}/{req}");
        let mut set = APPROVING.lock().unwrap_or_else(|e| e.into_inner());
        if set.contains(&key) {
            return Err(format!("request {req} is being approved already: wait for that to finish"));
        }
        set.push(key.clone());
        Ok(Self(key))
    }
}

impl Drop for Approving {
    fn drop(&mut self) {
        APPROVING.lock().unwrap_or_else(|e| e.into_inner()).retain(|k| *k != self.0);
    }
}

/// An `add` names a repository's own folder: git's `main_root` for it,
/// canonical, IS the folder asked for (review M2). A folder inside a bigger
/// repository, or a linked worktree whose checkout lives elsewhere, would
/// otherwise link a repository the card never named. Answers the root.
pub fn repo_root_of(dir: &str) -> Result<String, String> {
    let at = resolved(Path::new(dir));
    let p = worktrees_core::Project::discover(Path::new(dir))
        .map_err(|_| format!("{dir} is not a git repository: ask for a repository's own folder, or for a new project (kind create)"))?;
    let main = canonical(&p.main_root);
    if Path::new(&main) != at {
        return Err(format!(
            "{dir} is not a repository's own folder (it is inside one, or a linked worktree of another checkout): ask for the repository's root"
        ));
    }
    Ok(main)
}

/// The rules a request is held to, asked when it is made AND again when it
/// is approved, because the record is a plain file any shell can write
/// (review S1): `projreq::check`'s (no credentials or `file://` in a url, a
/// plain name, an absolute `dir` outside every private project, the
/// workspaces' folder and the ideas folder), and for an `add`: not a folder
/// inside a registered project's tree, and a repository's own root.
/// `file_urls` lets a test's local origin stand in for the network.
pub fn vet(reg: &registry::Registry, workspaces_dir: &Path, ideas_dir: &Path, what: &projreq::What, why: &str, file_urls: bool) -> Result<(), String> {
    let mut refused = refused_roots(reg, workspaces_dir);
    refused.push(resolved(ideas_dir));
    let ask = match what {
        projreq::What::Clone { url, .. } if file_urls && url.starts_with("file://") => None,
        projreq::What::Clone { url, name } => Some(projreq::Ask { kind: "clone".into(), url: Some(url.clone()), name: name.clone(), why: why.into(), ..Default::default() }),
        projreq::What::Create { name } => Some(projreq::Ask { kind: "create".into(), name: Some(name.clone()), why: why.into(), ..Default::default() }),
        projreq::What::Add { dir } => Some(projreq::Ask { kind: "add".into(), dir: Some(dir.clone()), why: why.into(), ..Default::default() }),
    };
    if let Some(ask) = ask {
        let (again, _) = projreq::check(&ask, &refused)?;
        if &again != what {
            return Err("the request's record does not read back as it was asked: decline it".into());
        }
    }
    if let projreq::What::Add { dir } = what {
        let at = resolved(Path::new(dir));
        for e in reg.projects.iter().filter(|e| !e.private) {
            let root = std::fs::canonicalize(&e.root).unwrap_or_else(|_| std::path::PathBuf::from(&e.root));
            if at != root && at.starts_with(&root) {
                return Err(format!("{dir} is inside the project {}'s folder, where its places live: ask for that project itself", e.name));
            }
        }
        repo_root_of(dir)?;
    }
    Ok(())
}

/// How one approval runs.
pub struct ApproveOpts<'a> {
    /// The folder a clone or a new repository goes into; absent, the
    /// engine's [`default_location`].
    pub location: Option<&'a str>,
    pub clone: worktrees_core::clone::CloneOpts,
    pub cancel: &'a std::sync::atomic::AtomicBool,
    /// Tests only: a `file://` origin stands in for the network ([`vet`]).
    pub file_urls: bool,
    /// Who a new repository's first commit is by, written to its own config
    /// (`commitident`). A `create` without it is refused before anything is
    /// made; the global git identity is never used in its place.
    pub ident: Option<worktrees_core::commitident::Ident>,
    /// Tests only: the environment of the git calls that make a new
    /// repository (`None` removes a variable), so a test gives git a HOME and
    /// a global config of its own. Empty in the app: the person's git, as it
    /// is.
    pub git_env: Vec<(String, Option<String>)>,
}

/// Approve request `req` of workspace `id` in one act: the clone (into
/// `location`), the new repository (`git init`, the seeded `.gitignore`, a
/// first commit) or the existing checkout; then it is registered, linked to
/// the workspace with who asked (`added_by`) and the request answered
/// `done`. Nothing the repository declares runs (ADR 0001). The record is
/// checked again first ([`vet`]); one approve runs at a time per request,
/// and a decline waits for it. A request already answered writes nothing.
/// When the project was made but registering or linking failed, the request
/// is answered `partial`, so a second click finishes the membership and
/// never clones twice. A new repository whose setup failed is removed (only
/// the folder this call made). Sessions are adopted by the caller.
pub fn approve_in(f: &Files, workspaces_dir: &Path, id: &str, req: &str, o: &ApproveOpts) -> Result<Approved, String> {
    use worktrees_core::Project;
    let _held = Approving::take(id, req)?;
    let w = workspace(f, id)?;
    let r = projreq::find_at(&f.ws, id, req)?;
    let reg = registry::read_lenient_at(&f.reg);
    let loc = o.location.map(str::to_string).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| default_location(&w));
    if matches!(r.state, projreq::State::Pending) {
        vet(&reg, workspaces_dir, &f.ideas, &r.what, &r.why, o.file_urls)?;
    }
    let root = match (r.state, &r.what) {
        (projreq::State::Partial, _) => {
            let root = r.root.clone().ok_or("the request is partial but names no project")?;
            // The record's root is held to an `add`'s rules: a repository's
            // own folder outside every refused one.
            vet(&reg, workspaces_dir, &f.ideas, &projreq::What::Add { dir: root.clone() }, &r.why, o.file_urls)?;
            root
        }
        (projreq::State::Pending, projreq::What::Add { dir }) => {
            let at = resolved(Path::new(dir));
            if let Some(n) = inside_project(&reg, &at) {
                return Err(format!("{dir} is inside the project {n}'s folder (its places live there): ask for that project itself"));
            }
            let root = repo_root_of(dir)?;
            if !worktrees_core::git::has_commits(&root) {
                return Err(format!("{dir} is a git repository with no commit yet: make one first, or ask for a new project"));
            }
            root
        }
        (projreq::State::Pending, projreq::What::Clone { url, name }) => {
            use worktrees_core::clone as wclone;
            let src = wclone::parse_source(url)?;
            let target = new_target(f, workspaces_dir, &reg, &loc, name.as_deref().unwrap_or(&src.name))?;
            let shown = wclone::redact_url(&src.url);
            crate::log::info(&format!("project request {req}: clone {shown} -> {}", target.display()));
            let out = wclone::clone_repo(&src, &target, &o.clone, o.cancel, None).map_err(|e| e.message)?;
            Project::discover(Path::new(&out.dir)).map(|p| p.main_root).unwrap_or(out.dir)
        }
        (projreq::State::Pending, projreq::What::Create { name }) => {
            let target = new_target(f, workspaces_dir, &reg, &loc, name)?;
            // A new folder has no identity of its own: asked before anything
            // is made, never taken from the global config.
            let ident = o.ident.clone().ok_or_else(|| format!("{}. Nothing was made.", worktrees_core::commitident::NO_IDENT))?;
            if let Some(up) = target.parent() {
                std::fs::create_dir_all(up).map_err(|e| format!("cannot create {}: {e}", up.display()))?;
            }
            // Exclusive: a folder that appeared since `new_target` looked is
            // not this call's, and is never written into or removed.
            std::fs::create_dir(&target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
            let dir = target.to_string_lossy().into_owned();
            let made = (|| -> Result<(), String> {
                #[cfg(test)]
                if tests::FAIL_SETUP.with(|f| f.get()) {
                    return Err("the test's failure".into());
                }
                crate::workspace::bootstrap(&target, true, Some(ident), &o.git_env)
            })();
            if let Err(e) = made {
                let _ = std::fs::remove_dir_all(&target);
                return Err(format!("setting up {dir} as a git repository failed, and the folder was removed: {e}"));
            }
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
/// `author_name`/`author_email` are who a new repository's first commit is
/// by (a `create` needs them; a clone or an add ignores them).
pub fn project_request_approve(
    ctx: &Ctx,
    id: String,
    req: String,
    location: Option<String>,
    author_name: Option<String>,
    author_email: Option<String>,
) -> Result<Approved, String> {
    let ident = worktrees_core::commitident::given(author_name.as_deref(), author_email.as_deref())?;
    let f = Files::of(ctx);
    let r = projreq::find_at(&f.ws, &id, &req)?;
    let policy = match &r.what {
        projreq::What::Clone { url, .. } => ctx.fetch_policy(&worktrees_core::clone::parse_source(url)?.url)?,
        _ => Default::default(),
    };
    let o = ApproveOpts {
        location: location.as_deref(),
        clone: worktrees_core::clone::CloneOpts { policy, ..Default::default() },
        cancel: &std::sync::atomic::AtomicBool::new(false),
        file_urls: false,
        ident,
        git_env: Vec::new(),
    };
    let done = approve_in(&f, ctx.workspaces_dir(), &id, &req, &o)?;
    // A moved project's sessions take its new name (`adopt`): the user's
    // registry and tmux, so here and not in `approve_in` (review S9).
    if let Ok(p) = worktrees_core::Project::discover(Path::new(&done.root)) {
        worktrees_core::adopt::adopt(&p);
    }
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
    requests: Option<[(Option<std::time::SystemTime>, u64); 2]>,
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

/// One poll tick ([`tick_in`] on the context's files).
pub fn tick(ctx: &Ctx, watch: &mut Watch, live: &[String]) {
    tick_in(&Files::of(ctx), watch, live, &mut |name, v| ctx.emit(name, v), &mut |id| refresh_live_rules(ctx, id));
}

/// One poll tick: `emit` `workspaces:requests` (every pending request,
/// with its workspace's name) when the requests or `workspaces.json` moved
/// and the view changed, and on the first tick whatever it holds. A read
/// that fails stamps nothing, so the next tick tries again: a window's
/// baseline is never a late push of a real new request. When the
/// workspaces or the registry moved (never on the first tick), `refresh`
/// each workspace in `live` (those with a chat running).
pub fn tick_in(f: &Files, watch: &mut Watch, live: &[String], emit: &mut dyn FnMut(&str, serde_json::Value), refresh: &mut dyn FnMut(&str)) {
    let now = [stamp(&projreq::path_beside(&f.ws)), stamp(&f.ws)];
    if watch.requests != Some(now) {
        match pending_view(f) {
            Ok(v) => {
                watch.requests = Some(now);
                if watch.pushed.as_ref() != Some(&v) {
                    emit("workspaces:requests", v.clone());
                    watch.pushed = Some(v);
                }
            }
            Err(e) => crate::log::warn(&format!("project requests: {e}")),
        }
    }
    let rules = [stamp(&f.ws), stamp(&f.reg)];
    if watch.rules != Some(rules) {
        let first = watch.rules.is_none();
        watch.rules = Some(rules);
        if !first {
            for id in live {
                refresh(id);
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
        let o = ApproveOpts { location: Some(&loc), clone: Default::default(), cancel: &no, file_urls: true, ident: Some(tester()), git_env: git_env(&d) };
        let go = |id: &str| approve_in(&f, &wsdir, &w, id, &o);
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

    /// Who the tests' new repositories are by.
    fn tester() -> worktrees_core::commitident::Ident {
        worktrees_core::commitident::Ident { name: "T Tester".into(), email: "t@t".into() }
    }

    /// The environment of a test's new-repository git calls: a HOME and a
    /// global config of the test's own under `d` (never the developer's),
    /// no system config, and no identity variables from the shell.
    fn git_env(d: &Path) -> Vec<(String, Option<String>)> {
        let home = d.join("home");
        fs::create_dir_all(&home).unwrap();
        let global = home.join("gitconfig");
        if !global.exists() {
            fs::write(&global, "").unwrap();
        }
        let mut env: Vec<(String, Option<String>)> = vec![
            ("GIT_CONFIG_GLOBAL".into(), Some(global.to_string_lossy().into_owned())),
            ("GIT_CONFIG_NOSYSTEM".into(), Some("1".into())),
            ("HOME".into(), Some(home.to_string_lossy().into_owned())),
            ("XDG_CONFIG_HOME".into(), Some(home.to_string_lossy().into_owned())),
        ];
        for k in ["GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL", "EMAIL"] {
            env.push((k.into(), None));
        }
        env
    }

    /// A new repository's first commit is by the identity the approver gave,
    /// never the global one (the owner's rule, 2026-12-11): with none given
    /// it is refused and nothing is made, though the global config HAS an
    /// identity; with one, the new repository's own config holds it, the
    /// first commit's author and committer are it, and the global config is
    /// not written.
    #[test]
    fn a_new_repository_is_by_the_identity_given_never_the_global_one() {
        let x = World::new("ident");
        let env = git_env(&x.d);
        let global = x.d.join("home/gitconfig");
        fs::write(&global, "[user]\n\tname = G Global\n\temail = g@g\n").unwrap();
        let before = fs::read(&global).unwrap();
        let r = x.record(projreq::What::Create { name: "tidy".into() });
        let e = x.approve_as(&r.id, None, env.clone()).unwrap_err();
        assert!(e.contains("give a name and an email") && e.contains("Nothing was made"), "{e}");
        assert!(!x.d.join("code").exists(), "nothing made, not even the folder");
        assert_eq!(x.state(&r.id), projreq::State::Pending);
        let done = x.approve_as(&r.id, Some(tester()), env.clone()).unwrap();
        let read = |args: &[&str]| {
            let mut c = Command::new("git");
            c.arg("-C").arg(&done.root).args(args);
            for (k, v) in &env {
                match v {
                    Some(v) => c.env(k, v),
                    None => c.env_remove(k),
                };
            }
            String::from_utf8_lossy(&c.output().unwrap().stdout).trim().to_string()
        };
        assert_eq!(read(&["config", "--local", "user.email"]), "t@t");
        assert_eq!(read(&["config", "--local", "user.name"]), "T Tester");
        assert_eq!(read(&["log", "-1", "--format=%an|%ae|%cn|%ce|%s"]), "T Tester|t@t|T Tester|t@t|Initial commit");
        assert_eq!(fs::read(&global).unwrap(), before, "the global config is never written");
    }

    pub(super) use std::cell::Cell;
    thread_local! {
        /// Makes a new repository's setup fail, on this test's thread only.
        pub(super) static FAIL_SETUP: Cell<bool> = const { Cell::new(false) };
    }

    /// A scratch world: files, a workspaces folder, a git origin with one
    /// commit, a workspace and a way to ask as Chat 1.
    struct World {
        d: std::path::PathBuf,
        f: Files,
        wsdir: std::path::PathBuf,
        origin: std::path::PathBuf,
        w: String,
    }

    impl World {
        fn new(tag: &str) -> Self {
            let d = std::env::temp_dir().join(format!("wt-api-{tag}-{}", worktrees_core::ulid::new()));
            fs::create_dir_all(&d).unwrap();
            let d = fs::canonicalize(&d).unwrap();
            let f = Files { ideas: d.join("ideas"), ws: d.join("workspaces.json"), reg: d.join("projects.json") };
            let origin = d.join("origin");
            fs::create_dir_all(&origin).unwrap();
            git(&origin, &["init", "-q", "-b", "main"]);
            git(&origin, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "one"]);
            let w = store::create_at(&f.ws, "W").unwrap().id;
            World { wsdir: d.join("workspaces"), d, f, origin, w }
        }
        /// A request as the store keeps it, unchecked: what a shell could write.
        fn record(&self, what: projreq::What) -> projreq::Request {
            projreq::add_by_at(&self.f.ws, &self.w, "01CHAT", None, what, "needed".into()).unwrap().0
        }
        fn approve(&self, id: &str, file_urls: bool) -> Result<Approved, String> {
            self.approve_opts(id, file_urls, Some(tester()), git_env(&self.d))
        }
        fn approve_as(&self, id: &str, ident: Option<worktrees_core::commitident::Ident>, git_env: Vec<(String, Option<String>)>) -> Result<Approved, String> {
            self.approve_opts(id, false, ident, git_env)
        }
        fn approve_opts(
            &self,
            id: &str,
            file_urls: bool,
            ident: Option<worktrees_core::commitident::Ident>,
            git_env: Vec<(String, Option<String>)>,
        ) -> Result<Approved, String> {
            let loc = self.d.join("code").to_string_lossy().into_owned();
            let no = std::sync::atomic::AtomicBool::new(false);
            approve_in(&self.f, &self.wsdir, &self.w, id, &ApproveOpts { location: Some(&loc), clone: Default::default(), cancel: &no, file_urls, ident, git_env })
        }
        fn state(&self, id: &str) -> projreq::State {
            projreq::find_at(&self.f.ws, &self.w, id).unwrap().state
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.d);
        }
    }

    /// An `add` links exactly the folder asked for (review M2): a folder
    /// inside an unregistered repository, and a linked worktree whose
    /// checkout lives elsewhere, are refused at approve, in words, with
    /// nothing registered; `vet` (the ask's rule too) refuses both.
    #[test]
    fn an_add_must_name_a_repositorys_own_folder() {
        let x = World::new("m2");
        let sub = x.origin.join("docs");
        fs::create_dir_all(&sub).unwrap();
        let outside = x.d.join("wt-feature");
        git(&x.origin, &["worktree", "add", "-q", "-b", "feature", &outside.to_string_lossy()]);
        let reg = registry::read_lenient_at(&x.f.reg);
        for dir in [&sub, &outside] {
            let what = projreq::What::Add { dir: dir.to_string_lossy().into_owned() };
            let e = vet(&reg, &x.wsdir, &x.f.ideas, &what, "w", false).unwrap_err();
            assert!(e.contains("not a repository's own folder"), "{e}");
            let r = x.record(what);
            let e = x.approve(&r.id, false).unwrap_err();
            assert!(e.contains("not a repository's own folder"), "{e}");
            assert_eq!(x.state(&r.id), projreq::State::Pending);
        }
        assert!(!x.f.reg.exists(), "nothing registered");
        assert!(store::read_at(&x.f.ws).unwrap().workspaces[0].projects.is_empty(), "nothing linked");
        let plain = x.d.join("plain");
        fs::create_dir_all(&plain).unwrap();
        let e = vet(&reg, &x.wsdir, &x.f.ideas, &projreq::What::Add { dir: plain.to_string_lossy().into_owned() }, "w", false).unwrap_err();
        assert!(e.contains("not a git repository"), "{e}");
        // The repository's own folder passes.
        vet(&reg, &x.wsdir, &x.f.ideas, &projreq::What::Add { dir: x.origin.to_string_lossy().into_owned() }, "w", false).unwrap();
    }

    /// Approve checks the record again (review S1): a url with a password,
    /// a `file://` clone and a folder in the ideas or workspaces folder,
    /// written straight into the file, are refused, and nothing is cloned.
    #[test]
    fn approve_checks_a_record_written_behind_the_asks_back() {
        let x = World::new("s1");
        let cases = [
            (projreq::What::Clone { url: "https://user:tok@example.invalid/a/b.git".into(), name: None }, "user or a password"),
            (projreq::What::Clone { url: format!("file://{}", x.origin.display()), name: Some("copy".into()) }, "file:// url"),
            (projreq::What::Add { dir: x.f.ideas.join("r").to_string_lossy().into_owned() }, "not a folder this chat can ask for"),
            (projreq::What::Add { dir: x.wsdir.join("r").to_string_lossy().into_owned() }, "not a folder this chat can ask for"),
            (projreq::What::Create { name: "../up".into() }, "name"),
        ];
        for (what, words) in cases {
            let r = x.record(what);
            let e = x.approve(&r.id, false).unwrap_err();
            assert!(e.contains(words), "{words}: {e}");
            assert_eq!(x.state(&r.id), projreq::State::Pending);
        }
        assert!(!x.d.join("code").exists(), "nothing cloned or made");
        assert!(!x.f.reg.exists());
    }

    /// One approve at a time per request, and no decline under it (review
    /// S2); a new repository whose setup fails leaves no folder, so the next
    /// click is not "already exists"; and a link that fails answers
    /// `partial`, whose next click finishes the membership with no second
    /// clone.
    #[test]
    fn approve_is_one_at_a_time_cleans_up_and_finishes_a_partial_one() {
        let x = World::new("s2");
        let r = x.record(projreq::What::Create { name: "tidy".into() });
        {
            let _held = Approving::take(&x.w, &r.id).unwrap();
            assert!(x.approve(&r.id, false).unwrap_err().contains("being approved"));
            assert!(answer_in(&x.f, &x.w, &r.id, "decline", None).unwrap_err().contains("being approved"));
        }
        assert!(!approving(&x.w, &r.id), "released when done");
        let target = x.d.join("code/tidy");
        FAIL_SETUP.with(|f| f.set(true));
        let e = x.approve(&r.id, false).unwrap_err();
        FAIL_SETUP.with(|f| f.set(false));
        assert!(e.contains("folder was removed"), "{e}");
        assert!(!target.exists(), "its own folder, removed");
        assert_eq!(x.state(&r.id), projreq::State::Pending);
        let done = x.approve(&r.id, false).unwrap();
        assert_eq!(done.request.state, projreq::State::Done, "the retry makes it");
        // Partial: the registry cannot be written, so the link fails.
        let r = x.record(projreq::What::Clone { url: format!("file://{}", x.origin.display()), name: Some("pp".into()) });
        let saved = fs::read(&x.f.reg).unwrap();
        fs::remove_file(&x.f.reg).unwrap();
        fs::create_dir_all(&x.f.reg).unwrap();
        let e = x.approve(&r.id, true).unwrap_err();
        assert!(e.contains("Approve again to finish"), "{e}");
        let partial = projreq::find_at(&x.f.ws, &x.w, &r.id).unwrap();
        assert_eq!(partial.state, projreq::State::Partial);
        let root = partial.root.clone().unwrap();
        assert!(answer_in(&x.f, &x.w, &r.id, "decline", None).unwrap_err().contains("can no longer be declined"));
        fs::remove_dir_all(&x.f.reg).unwrap();
        fs::write(&x.f.reg, saved).unwrap();
        let done = x.approve(&r.id, true).unwrap();
        assert_eq!((done.request.state, done.root.as_str()), (projreq::State::Done, root.as_str()), "finished, the same project");
        assert!(store::read_at(&x.f.ws).unwrap().workspaces[0].projects.iter().any(|p| p.root == root));
        let clones = fs::read_dir(x.d.join("code")).unwrap().count();
        assert_eq!(clones, 2, "tidy and pp: no second clone");
    }

    /// The poll's push (review S7): the first tick pushes what is there; a
    /// tick with nothing moved pushes nothing; a renamed or removed
    /// workspace is pushed even though no request moved; a read that fails
    /// stamps nothing, and the next good tick pushes. The live rules are
    /// refreshed on a move of the workspaces or registry, never on the
    /// first tick.
    #[test]
    fn the_poll_pushes_on_a_change_of_requests_or_workspaces_and_retries_a_failed_read() {
        let x = World::new("s7");
        let r = x.record(projreq::What::Create { name: "tidy".into() });
        let (mut pushed, mut refreshed) = (Vec::<serde_json::Value>::new(), Vec::<String>::new());
        let mut w = Watch::default();
        let live = vec![x.w.clone()];
        let mut run = |w: &mut Watch, pushed: &mut Vec<serde_json::Value>, refreshed: &mut Vec<String>| {
            tick_in(&x.f, w, &live, &mut |n, v| {
                assert_eq!(n, "workspaces:requests");
                pushed.push(v)
            }, &mut |id| refreshed.push(id.to_string()))
        };
        run(&mut w, &mut pushed, &mut refreshed);
        assert_eq!(pushed.len(), 1, "the first tick pushes");
        assert_eq!(pushed[0]["requests"][0]["id"], serde_json::Value::from(r.id.clone()));
        assert_eq!(pushed[0]["requests"][0]["workspace"], "W");
        assert!(refreshed.is_empty(), "no refresh on the first tick");
        run(&mut w, &mut pushed, &mut refreshed);
        assert_eq!(pushed.len(), 1, "nothing moved, nothing pushed");
        std::thread::sleep(std::time::Duration::from_millis(20));
        store::rename_at(&x.f.ws, &x.w, "Jellyfin night").unwrap();
        run(&mut w, &mut pushed, &mut refreshed);
        assert_eq!(pushed.len(), 2, "a rename is pushed");
        assert_eq!(pushed[1]["requests"][0]["workspace"], "Jellyfin night");
        assert_eq!(refreshed, vec![x.w.clone()], "the workspaces moved: the live rules are refreshed");
        store::remove_at(&x.f.ws, &x.w).unwrap();
        run(&mut w, &mut pushed, &mut refreshed);
        assert_eq!(pushed[2]["requests"], serde_json::json!([]), "a removed workspace's request leaves the list");
        // A first tick whose read fails stamps nothing; the next pushes,
        // though neither file's stamp (mtime, length) moved in between.
        use std::os::unix::fs::PermissionsExt;
        let y = World::new("s7b");
        y.record(projreq::What::Create { name: "a".into() });
        let file = projreq::path_beside(&y.f.ws);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        let (mut w, mut got) = (Watch::default(), Vec::new());
        tick_in(&y.f, &mut w, &[], &mut |_, v| got.push(v), &mut |_| {});
        assert!(got.is_empty(), "nothing to push from a failed read");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        tick_in(&y.f, &mut w, &[], &mut |_, v| got.push(v), &mut |_| {});
        assert_eq!(got.len(), 1, "pushed once the read works");
        assert_eq!(got[0]["requests"].as_array().unwrap().len(), 1);
    }

    /// The engine's own folder for a clone or a new project: the one most
    /// of the workspace's projects share, else `~/workspace`.
    #[test]
    fn the_default_location_is_where_most_of_the_workspaces_projects_live() {
        let mut w = store::Workspace { id: "w".into(), name: "n".into(), ..Default::default() };
        assert_eq!(default_location(&w), "~/workspace");
        for r in ["/a/x", "/b/y", "/b/z"] {
            w.projects.push(store::ProjectRef { root: r.into(), ..Default::default() });
        }
        assert_eq!(default_location(&w), "/b");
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
