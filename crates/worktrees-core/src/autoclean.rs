//! Auto-clean (beta, the owner's ask of 2026-12-11): a lane whose pull
//! request has merged is cleaned up, and `(main)` is told.
//!
//! Until this, `(main)`'s Claude did it by hand: find each place whose
//! branch's PR merged with the branch's tip as its head, close the place's
//! session, remove the worktree, KEEP the local branch (a squash-merged branch
//! is "unmerged" to git and needs a forced `-D`), and say so. This module is
//! that procedure as code, in three parts:
//!
//! - **The rule** ([`decide`]), pure: every condition the act needs, each a
//!   [`Refusal`] of its own. The poll (`worktrees_api::autoclean`) proves the
//!   facts at the moment of the act, under the place's lock, and logs a
//!   refusal once per place and reason.
//! - **The reading** ([`gather`]): git, the store and tmux, nothing cached.
//!   The agent's state and a draft are the caller's to fill, from the one
//!   activity derivation and the draft scan the app's ✎ uses.
//! - **The act** ([`act`]): keep a copy of `.planning/`, end the place's
//!   sessions, `git worktree remove` WITHOUT `--force`, and post one message
//!   to `(main)`'s log ([`SENDER`]), which the lane-notice hook reads to
//!   `(main)`'s Claude at its next prompt ([`notices`]).
//!
//! **Why the tip must EQUAL the merged head, not merely be merged.** A
//! squash-merge writes a NEW commit on the base, so git can never say a
//! squash-merged branch is merged, and "is the tip in the base" is useless.
//! The PR's `headRefOid` is the commit GitHub merged; a branch whose tip is
//! that commit holds nothing that did not merge. One commit past it (work
//! after the PR, or a second round not yet pushed) is exactly the work a
//! removal would strand, so it stays.
//!
//! Never: `--force` on the removal, `branch -D` (or any branch deletion), a
//! remote branch, another project, `(main)`, a pinned place, a session that
//! was ADOPTED by pane cwd (killing it takes a whole session nobody named), or
//! a place whose project declares a compose stack (its teardown is `down -v`,
//! which deletes volumes).

use std::path::{Path, PathBuf};

use crate::activity::State;
use crate::model::PlaceRef;
use crate::project::Project;
use crate::ui::Ui;
use crate::{git, github, lineage, messages, ops, projcfg, store, tmux};

/// The sender of the report in `(main)`'s log. It has a space in it, which a
/// git branch name cannot, so no place's slug is ever this and nothing a
/// place's server resolves itself to can claim it. It is not `<project>:<slug>`
/// shaped either.
pub const SENDER: &str = "worktrees auto-clean";

/// The most `.planning/` a cleanup keeps. Past it the place stays: working
/// memory that large is not working memory, and a copy is not the place to
/// find out what it is.
pub const MAX_PLANNING_BYTES: u64 = 64 * 1024 * 1024;

/// The place's working memory, git-ignored, kept before the tree goes.
pub const PLANNING_DIR: &str = ".planning";

/// A branch's PR, as the PR cache says, when it is MERGED.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pub number: u64,
    /// The head commit GitHub merged. `None` from a reply that did not carry
    /// it, which can prove nothing.
    pub head: Option<String>,
    /// The commit the merge made on the base.
    pub merge: Option<String>,
    /// When it merged (epoch seconds, GitHub's clock).
    pub merged_at: Option<i64>,
}

impl Merged {
    pub fn of(r: &github::PrRef) -> Merged {
        let merged_at = r.merged_at.as_deref().and_then(crate::sysclock::parse_iso8601);
        Merged { number: r.number, head: r.head_oid.clone(), merge: r.merge_oid.clone(), merged_at }
    }
}

/// Everything [`decide`] judges, about one place, read at one moment.
#[derive(Clone, Debug)]
pub struct Facts {
    pub slug: String,
    pub path: String,
    pub is_main: bool,
    /// git knows the worktree (an unregistered directory is not a lane).
    pub registered: bool,
    pub pinned: bool,
    /// `None` on a detached HEAD.
    pub branch: Option<String>,
    /// `git rev-parse HEAD` in the place.
    pub tip: Option<String>,
    /// When the worktree was made: its `.git` file's mtime, which `git
    /// worktree add` writes and nothing after it rewrites.
    pub born: Option<i64>,
    pub merged: Option<Merged>,
    /// `git status --porcelain` lines: modified, staged and untracked files
    /// that are not ignored.
    pub dirty: usize,
    /// The place's agents, by the one activity derivation (the most active).
    pub agent: State,
    /// An unsent draft in one of its agents' composers.
    pub draft: bool,
    /// Live dock terminals the person opened in the place (serve's own pty
    /// shells, which no agent reading sees). The caller's to fill.
    pub terminals: usize,
    /// The place's live tmux session, if any.
    pub session: Option<String>,
    /// The session name worktrees gives the place.
    pub canonical: String,
    /// The project declares a `[compose]` stack.
    pub compose: bool,
    /// `git worktree lock`ed: git refuses its removal without `--force`.
    pub locked: bool,
    /// A submodule is checked out in it: git refuses its removal without
    /// `--force` (measured on git 2.54.0; an uninitialized one is fine).
    pub submodules: bool,
}

/// Why a place was left alone. One per condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Main,
    Pinned,
    Unregistered,
    Detached,
    NotMerged,
    /// The merged PR's head commit is unknown.
    NoHead { pr: u64 },
    /// The branch's tip is not what merged.
    Tip { pr: u64, tip: String, head: String },
    /// The place was made after its PR merged (or either time is unknown):
    /// someone opened the kept branch again on purpose.
    Reopened { pr: u64 },
    Dirty { files: usize },
    Agent(State),
    Draft,
    Terminal { open: usize },
    Adopted { session: String },
    Compose,
    Locked,
    Submodules,
    Planning(String),
    /// `git worktree remove` refused, or the tree changed after the session
    /// was closed.
    Remove(String),
}

impl Refusal {
    /// What a refusal is logged once by: its kind, not its details (a dirty
    /// count that moves is the same reason).
    pub fn key(&self) -> &'static str {
        match self {
            Refusal::Main => "main",
            Refusal::Pinned => "pinned",
            Refusal::Unregistered => "unregistered",
            Refusal::Detached => "detached",
            Refusal::NotMerged => "not-merged",
            Refusal::NoHead { .. } => "no-head",
            Refusal::Tip { .. } => "tip",
            Refusal::Reopened { .. } => "reopened",
            Refusal::Dirty { .. } => "dirty",
            Refusal::Agent(State::Busy) => "busy",
            Refusal::Agent(State::Waiting) => "waiting",
            Refusal::Agent(_) => "agent",
            Refusal::Draft => "draft",
            Refusal::Terminal { .. } => "terminal",
            Refusal::Adopted { .. } => "adopted",
            Refusal::Compose => "compose",
            Refusal::Locked => "locked",
            Refusal::Submodules => "submodules",
            Refusal::Planning(_) => "planning",
            Refusal::Remove(_) => "remove",
        }
    }

    /// The reason in words, for serve.log.
    pub fn why(&self) -> String {
        match self {
            Refusal::Main => "it is (main)".into(),
            Refusal::Pinned => "it is pinned".into(),
            Refusal::Unregistered => "git does not know it as a worktree".into(),
            Refusal::Detached => "its HEAD is detached".into(),
            Refusal::NotMerged => "its branch's PR is not merged".into(),
            Refusal::NoHead { pr } => format!("PR #{pr}'s merged head commit is not known yet"),
            Refusal::Tip { pr, tip, head } => {
                format!("its tip {} is not PR #{pr}'s merged head {}: the branch holds work that did not merge", short(tip), short(head))
            }
            Refusal::Reopened { pr } => format!("it was made after PR #{pr} merged (or when is not known): the kept branch was opened again"),
            Refusal::Dirty { files } => format!("its tree has {files} changed or untracked file{}", if *files == 1 { "" } else { "s" }),
            Refusal::Agent(State::Busy) => "its agent is busy".into(),
            Refusal::Agent(State::Waiting) => "its agent is waiting on a prompt".into(),
            Refusal::Agent(_) => "something other than a shell runs in its session".into(),
            Refusal::Draft => "an agent there has an unsent draft".into(),
            Refusal::Terminal { open } => format!("{open} dock terminal{} open in it", if *open == 1 { " is" } else { "s are" }),
            Refusal::Adopted { session } => format!("its live session {session} was adopted, not named by worktrees, and closing it would end that whole session"),
            Refusal::Compose => "its project declares a compose stack, whose teardown deletes volumes".into(),
            Refusal::Locked => "it is locked (git worktree lock), and git removes a locked worktree only with --force".into(),
            Refusal::Submodules => "a submodule is checked out in it, and git removes such a worktree only with --force, which auto-clean never passes".into(),
            Refusal::Planning(e) => format!(".planning/ could not be kept: {e}"),
            Refusal::Remove(e) => format!("the worktree was not removed: {e}"),
        }
    }
}

fn short(oid: &str) -> &str {
    oid.get(..12).unwrap_or(oid)
}

/// Whether the place may be cleaned up now. Pure. The order is cheapest and
/// most permanent first, the live state last.
pub fn decide(f: &Facts) -> Result<(), Refusal> {
    if f.is_main || f.slug == lineage::MAIN {
        return Err(Refusal::Main);
    }
    if f.pinned {
        return Err(Refusal::Pinned);
    }
    if !f.registered {
        return Err(Refusal::Unregistered);
    }
    if f.branch.as_deref().is_none_or(str::is_empty) {
        return Err(Refusal::Detached);
    }
    let Some(m) = &f.merged else { return Err(Refusal::NotMerged) };
    let Some(head) = m.head.as_deref().filter(|h| !h.is_empty()) else { return Err(Refusal::NoHead { pr: m.number }) };
    let tip = f.tip.as_deref().unwrap_or("");
    if !tip.eq_ignore_ascii_case(head) {
        return Err(Refusal::Tip { pr: m.number, tip: tip.to_string(), head: head.to_string() });
    }
    match (f.born, m.merged_at) {
        (Some(b), Some(at)) if b > 0 && b < at => {}
        _ => return Err(Refusal::Reopened { pr: m.number }),
    }
    if f.dirty > 0 {
        return Err(Refusal::Dirty { files: f.dirty });
    }
    if f.compose {
        return Err(Refusal::Compose);
    }
    // What `git worktree remove` would refuse without `--force`, asked
    // BEFORE anything is closed, so a refusal never leaves a lane with its
    // session ended and its tree kept.
    if f.locked {
        return Err(Refusal::Locked);
    }
    if f.submodules {
        return Err(Refusal::Submodules);
    }
    if let Some(s) = f.session.as_deref().filter(|s| *s != f.canonical) {
        return Err(Refusal::Adopted { session: s.to_string() });
    }
    if !matches!(f.agent, State::Idle | State::None) {
        return Err(Refusal::Agent(f.agent));
    }
    if f.draft {
        return Err(Refusal::Draft);
    }
    if f.terminals > 0 {
        return Err(Refusal::Terminal { open: f.terminals });
    }
    Ok(())
}

// ── the reading ─────────────────────────────────────────────────────────────

/// The changed, staged and untracked (non-ignored) files of the tree at `dir`.
/// `None` when git cannot say, which [`gather`] counts as dirty.
pub fn dirty_files(dir: &str) -> Option<usize> {
    let out = git::git(dir, &["status", "--porcelain", "--untracked-files=normal"]).ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty()).count())
}

/// When the worktree at `dir` was made: its `.git` FILE's mtime (a linked
/// worktree's pointer to its admin folder). A `.git` directory is a main
/// checkout, which has none.
pub fn born_of(dir: &str) -> Option<i64> {
    let md = std::fs::symlink_metadata(Path::new(dir).join(".git")).ok().filter(|m| m.file_type().is_file())?;
    md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// The worktree's admin folder (`<common>/worktrees/<id>`), from its `.git`
/// file's `gitdir:` line. `None` for a main checkout or a broken link.
pub fn admin_dir(dir: &str) -> Option<PathBuf> {
    let dotgit = Path::new(dir).join(".git");
    if !std::fs::symlink_metadata(&dotgit).ok()?.file_type().is_file() {
        return None;
    }
    let text = std::fs::read_to_string(&dotgit).ok()?;
    let target = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
    let p = Path::new(dir).join(target);
    p.is_dir().then_some(p)
}

/// Whether a submodule is checked out in the worktree at `dir`, as `git
/// worktree remove` decides it (`validate_no_submodules`): its admin folder
/// has `modules/`, or a gitlink in its index is populated. Unknown counts as
/// yes.
pub fn has_submodules(dir: &str, admin: Option<&Path>) -> bool {
    if admin.is_some_and(|a| a.join("modules").is_dir()) {
        return true;
    }
    let Ok(out) = git::git(dir, &["ls-files", "--stage", "-z"]) else { return true };
    if !out.status.success() {
        return true;
    }
    out.stdout
        .split(|b| *b == 0)
        .filter_map(|e| std::str::from_utf8(e).ok())
        .filter(|e| e.starts_with("160000 "))
        .filter_map(|e| e.split_once('\t').map(|(_, name)| name))
        .any(|name| std::fs::symlink_metadata(Path::new(dir).join(name).join(".git")).is_ok())
}

/// The commit `HEAD` names in the tree at `dir`.
pub fn tip_of(dir: &str) -> Option<String> {
    git::git_out(dir, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// The facts about place `r`, as git, the store and tmux say now. `merged` is
/// the PR cache's word; the agent's state, a draft and the dock terminals are
/// the caller's (`State::None`, `false` and 0 until it fills them).
pub fn gather(p: &Project, r: &PlaceRef, merged: Option<Merged>, panes: Option<&tmux::PaneList>) -> Facts {
    let st = store::read_lenient(&p.main_root);
    let pinned = st.places.get(&r.slug).and_then(|d| d.pinned) == Some(true);
    let compose = matches!(projcfg::load(Path::new(&p.main_root)), Ok((Some(cfg), _)) if cfg.compose.is_some());
    let admin = admin_dir(&r.path);
    Facts {
        slug: r.slug.clone(),
        path: r.path.clone(),
        is_main: r.is_main,
        registered: r.registered,
        pinned,
        branch: r.branch.clone(),
        tip: tip_of(&r.path),
        born: born_of(&r.path),
        merged,
        // A tree git cannot read is not known to be clean.
        dirty: dirty_files(&r.path).unwrap_or(usize::MAX),
        agent: State::None,
        draft: false,
        terminals: 0,
        session: ops::live_session(p, &r.slug, &r.path, panes),
        canonical: p.session_name(&r.slug),
        compose,
        locked: admin.as_ref().is_some_and(|a| a.join("locked").exists()),
        submodules: has_submodules(&r.path, admin.as_deref()),
    }
}

// ── the act ─────────────────────────────────────────────────────────────────

/// What happened to `.planning/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Copied here.
    At(PathBuf),
    /// The place had none.
    Nothing,
    /// It is a link; its target is outside the tree and was left as it was.
    Link,
}

/// One cleanup that happened.
#[derive(Clone, Debug)]
pub struct Cleaned {
    pub slug: String,
    pub path: String,
    pub branch: String,
    pub pr: u64,
    pub head: String,
    pub merge: Option<String>,
    pub kept: Kept,
    /// The tmux sessions it ended.
    pub sessions: Vec<String>,
    /// What the removal said beyond the routine (leftover processes, a lane
    /// moved up): warnings, for the log.
    pub warnings: Vec<String>,
    /// The message posted to `(main)`'s log, or why it was not.
    pub message: Result<String, String>,
}

/// `~/.cache/worktrees`: the scratch cache the close-out ritual keeps a
/// place's leftovers in (`<project>/<place>/`).
pub fn cache_root() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'))?;
    Some(Path::new(&home).join(".cache/worktrees"))
}

/// Where `.planning/` of `slug` goes: `<cache>/<project>/<slug>/planning-<UTC
/// stamp>`, a fresh directory (`-2`, `-3`… when that second is taken).
fn keep_dir(cache: &Path, p: &Project, slug: &str, now: i64) -> PathBuf {
    let project = Path::new(&p.main_root).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "project".into());
    let base = cache.join(project).join(slug).join(format!("planning-{}", stamp(now)));
    let mut dir = base.clone();
    let mut n = 2;
    while std::fs::symlink_metadata(&dir).is_ok() {
        dir = PathBuf::from(format!("{}-{n}", base.display()));
        n += 1;
    }
    dir
}

/// `YYYYMMDD-HHMMSS`, UTC.
fn stamp(epoch: i64) -> String {
    let (days, rem) = (epoch.div_euclid(86_400), epoch.rem_euclid(86_400));
    let (y, m, d) = crate::attach::civil_from_days(days);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// The bytes under `dir`, regular files only, links not followed.
fn tree_bytes(dir: &Path) -> std::io::Result<u64> {
    let mut total = 0;
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let t = e.file_type()?;
        if t.is_dir() {
            total += tree_bytes(&e.path())?;
        } else if t.is_file() {
            total += e.metadata()?.len();
        }
    }
    Ok(total)
}

/// Copy `src` (a real directory) to the fresh `dst`: directories and regular
/// files, every link skipped (one pointing out of the tree must not carry
/// anything else along). 0700 directories, as the cache's own.
fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(false), 0o700).create(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let t = e.file_type()?;
        let to = dst.join(e.file_name());
        if t.is_dir() {
            copy_tree(&e.path(), &to)?;
        } else if t.is_file() {
            std::fs::copy(e.path(), &to)?;
        }
    }
    Ok(())
}

/// Keep `.planning/` of the place at `path` under `cache`.
pub fn keep_planning(p: &Project, slug: &str, path: &str, cache: &Path, now: i64) -> Result<Kept, String> {
    let src = Path::new(path).join(PLANNING_DIR);
    let md = match std::fs::symlink_metadata(&src) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Kept::Nothing),
        Err(e) => return Err(e.to_string()),
    };
    if md.file_type().is_symlink() {
        return Ok(Kept::Link);
    }
    if !md.is_dir() {
        return Err(format!("{PLANNING_DIR} is not a directory"));
    }
    let bytes = tree_bytes(&src).map_err(|e| e.to_string())?;
    if bytes > MAX_PLANNING_BYTES {
        return Err(format!("it holds {} MB, more than the {} MB a cleanup keeps", bytes / (1024 * 1024), MAX_PLANNING_BYTES / (1024 * 1024)));
    }
    let dst = keep_dir(cache, p, slug, now);
    let parent = dst.parent().ok_or("no folder to keep it in")?;
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700).create(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    if let Err(e) = copy_tree(&src, &dst) {
        let _ = std::fs::remove_dir_all(&dst);
        return Err(format!("{}: {e}", dst.display()));
    }
    Ok(Kept::At(dst))
}

/// Clean up the place `f` describes, which [`decide`] has just passed under
/// the place's lock: keep `.planning/` under `cache`, end its sessions,
/// remove the worktree without `--force`, keep the branch, and post the report
/// to `(main)`'s log. A refusal from here on left the tree where it was
/// (`Planning`), or closed the session but kept the tree (`Remove`).
pub fn act(p: &Project, ui: &mut dyn Ui, f: &Facts, cache: &Path, now: i64) -> Result<Cleaned, Refusal> {
    decide(f)?;
    let (Some(branch), Some(m)) = (f.branch.clone(), f.merged.clone()) else { return Err(Refusal::NotMerged) };
    let head = m.head.clone().unwrap_or_default();
    let kept = keep_planning(p, &f.slug, &f.path, cache, now).map_err(Refusal::Planning)?;
    let (sessions, cap) = match close_and_remove(p, f, &head) {
        Ok(done) => done,
        Err(e) => {
            // The tree is still there, `.planning/` in it: the fresh copy is
            // not the only one, and a lane retried later must not pile them up.
            if let Kept::At(d) = &kept {
                if Path::new(&f.path).join(PLANNING_DIR).is_dir() {
                    let _ = std::fs::remove_dir_all(d);
                }
            }
            return Err(e);
        }
    };
    for l in &cap.lines {
        ui.info(l);
    }
    let mut c = Cleaned {
        slug: f.slug.clone(),
        path: f.path.clone(),
        branch,
        pr: m.number,
        head,
        merge: m.merge,
        kept,
        sessions,
        warnings: cap.lines.clone(),
        message: Err(String::new()),
    };
    let dir = messages::dir(Path::new(&p.git_common));
    c.message = messages::post(&dir, SENDER, lineage::MAIN, &message_text(&c), None, None, now.saturating_mul(1000)).map(|m| m.id);
    Ok(c)
}

/// End the place's sessions, prove the tree again, and remove it without
/// `--force`; lanes it briefed are handed up, as `rm` does. The sessions it
/// ended and what it said.
fn close_and_remove(p: &Project, f: &Facts, head: &str) -> Result<(Vec<String>, crate::ui::CaptureUi), Refusal> {
    let handoff = ops::handoff_plan(p, &f.slug);
    // Sessions: the place's own (decided canonical) and its harness sidecars,
    // then the dock's scratch shells, as `rm` ends them.
    let mut sessions: Vec<String> = f.session.iter().cloned().collect();
    sessions.extend(ops::own_sidecars(p, &f.slug).into_iter().map(|(_, s)| s).filter(|s| !f.session.as_ref().is_some_and(|o| o == s)));
    let before = crate::leftovers::Before::of_sessions(&sessions);
    for s in &sessions {
        tmux::kill_session(s);
    }
    tmux::kill_shell_sidecars(&f.canonical, &f.path, None);
    // Proved again with nobody left to write: the agent's last act could have
    // been a file.
    match (dirty_files(&f.path), tip_of(&f.path)) {
        (Some(0), Some(t)) if t.eq_ignore_ascii_case(head) => {}
        (Some(0), t) => return Err(Refusal::Remove(format!("its tip moved to {} after its session closed; the session is closed and the tree kept", t.as_deref().map_or("nothing", short)))),
        (n, _) => return Err(Refusal::Remove(format!("{} file(s) changed as its session closed; the session is closed and the tree kept", n.map_or("some".into(), |n| n.to_string())))),
    }
    let mut cap = crate::ui::CaptureUi::default();
    let found = crate::leftovers::find(&before, Path::new(&f.path), None);
    crate::leftovers::report(&mut cap, &format!("'{}'", f.slug), &found, false);
    // No `--force`: git refuses a tree with changes or untracked files itself.
    let out = git::git(&p.main_root, &["worktree", "remove", "--", &f.path]).map_err(|e| Refusal::Remove(e.to_string()))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(Refusal::Remove(format!("git: {}; the session is closed and the tree kept", if why.is_empty() { "worktree remove failed".into() } else { why })));
    }
    let _ = git::git(&p.main_root, &["worktree", "prune"]);
    ops::apply_handoff(p, &mut cap, &f.slug, &handoff);
    Ok((sessions, cap))
}

/// The report `(main)` reads: the place, the branch, the PR and its merge
/// commit, where `.planning/` went, and that the branch was kept.
pub fn message_text(c: &Cleaned) -> String {
    let merge = c.merge.as_deref().map_or(String::new(), |m| format!(" as {}", short(m)));
    let kept = match &c.kept {
        Kept::At(d) => format!(".planning/ was kept at {}.", d.display()),
        Kept::Nothing => "It had no .planning/ to keep.".to_string(),
        Kept::Link => ".planning/ was a link; what it points to was left as it was.".to_string(),
    };
    format!(
        "Auto-clean (beta) cleaned up place {slug}: PR #{pr} merged{merge}, and the branch {branch}'s tip was the PR's merged head ({head}). \
         Its session is closed and its worktree removed. The branch {branch} was KEPT (a squash-merged branch needs `git branch -D {branch}` to delete). {kept}",
        slug = c.slug,
        pr = c.pr,
        branch = c.branch,
        head = short(&c.head),
    )
}

// ── the report, at (main)'s next prompt ─────────────────────────────────────

/// The unread auto-clean reports addressed to `me`, oldest first, as
/// `(marker id, line)` for the lane-notice hook. The message stays unread in
/// the log: the hook's marker is what says each once per Claude session, and
/// `messages` is still where it is read and acknowledged.
pub fn notices(dir: &Path, me: &str, now_ms: i64) -> Vec<(String, String)> {
    messages::unread(dir, me, Some(SENDER), now_ms)
        .into_iter()
        .map(|m| (format!("clean:{}", m.id), format!("[worktrees] {} (In your messages, from \"{SENDER}\".)", m.text)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIP: &str = "1111111111111111111111111111111111111111";

    fn facts() -> Facts {
        Facts {
            slug: "feat-x".into(),
            path: "/r/.worktrees/feat-x".into(),
            is_main: false,
            registered: true,
            pinned: false,
            branch: Some("feat/x".into()),
            tip: Some(TIP.into()),
            born: Some(1_000),
            merged: Some(Merged { number: 12, head: Some(TIP.into()), merge: Some("2222222222222222222222222222222222222222".into()), merged_at: Some(2_000) }),
            dirty: 0,
            agent: State::Idle,
            draft: false,
            terminals: 0,
            session: Some("wt-feat-x".into()),
            canonical: "wt-feat-x".into(),
            compose: false,
            locked: false,
            submodules: false,
        }
    }

    #[test]
    fn a_clean_idle_place_whose_tip_is_the_merged_head_may_be_cleaned() {
        assert_eq!(decide(&facts()), Ok(()));
        assert_eq!(decide(&Facts { agent: State::None, session: None, ..facts() }), Ok(()), "no agent, no session");
    }

    /// A squash-merge's commit on the base is NOT the branch's tip, and that
    /// is fine: the PR's head is what has to match.
    #[test]
    fn a_squash_merge_is_cleaned_because_the_head_matches_whatever_the_merge_commit() {
        let f = facts();
        assert_ne!(f.merged.as_ref().unwrap().merge.as_deref(), f.tip.as_deref());
        assert_eq!(decide(&f), Ok(()));
        let unknown_merge = Facts { merged: Some(Merged { merge: None, ..f.merged.clone().unwrap() }), ..facts() };
        assert_eq!(decide(&unknown_merge), Ok(()), "the merge commit only names the report");
    }

    #[test]
    fn main_is_never_cleaned() {
        assert_eq!(decide(&Facts { is_main: true, ..facts() }), Err(Refusal::Main));
        assert_eq!(decide(&Facts { slug: "(main)".into(), ..facts() }), Err(Refusal::Main));
    }

    #[test]
    fn a_pinned_place_is_never_cleaned() {
        assert_eq!(decide(&Facts { pinned: true, ..facts() }), Err(Refusal::Pinned));
    }

    #[test]
    fn an_unregistered_dir_or_a_detached_head_is_left_alone() {
        assert_eq!(decide(&Facts { registered: false, ..facts() }), Err(Refusal::Unregistered));
        assert_eq!(decide(&Facts { branch: None, ..facts() }), Err(Refusal::Detached));
    }

    #[test]
    fn a_branch_whose_pr_is_not_merged_is_left_alone() {
        assert_eq!(decide(&Facts { merged: None, ..facts() }), Err(Refusal::NotMerged));
        let no_head = Facts { merged: Some(Merged { head: None, ..facts().merged.unwrap() }), ..facts() };
        assert_eq!(decide(&no_head), Err(Refusal::NoHead { pr: 12 }), "a merged PR with no head commit proves nothing");
    }

    /// One commit past what merged is work a removal would strand.
    #[test]
    fn a_branch_one_commit_past_the_merged_head_stays() {
        let past = "3333333333333333333333333333333333333333";
        let r = decide(&Facts { tip: Some(past.into()), ..facts() });
        assert_eq!(r, Err(Refusal::Tip { pr: 12, tip: past.into(), head: TIP.into() }));
        assert!(r.unwrap_err().why().contains("did not merge"));
        assert!(matches!(decide(&Facts { tip: None, ..facts() }), Err(Refusal::Tip { .. })), "no tip at all is not the head");
        // The comparison is the object id's, whatever its case.
        assert_eq!(decide(&Facts { tip: Some(TIP.to_uppercase()), ..facts() }), Ok(()));
    }

    /// The branch is KEPT, so it can be opened again: a place made after the
    /// merge is someone continuing on purpose, not a lane that finished.
    #[test]
    fn a_place_made_after_its_pr_merged_stays() {
        assert_eq!(decide(&Facts { born: Some(2_000), ..facts() }), Err(Refusal::Reopened { pr: 12 }));
        assert_eq!(decide(&Facts { born: Some(3_000), ..facts() }), Err(Refusal::Reopened { pr: 12 }));
        assert_eq!(decide(&Facts { born: None, ..facts() }), Err(Refusal::Reopened { pr: 12 }), "when is not known");
        let no_time = Facts { merged: Some(Merged { merged_at: None, ..facts().merged.unwrap() }), ..facts() };
        assert_eq!(decide(&no_time), Err(Refusal::Reopened { pr: 12 }));
    }

    #[test]
    fn a_tree_with_changed_staged_or_untracked_files_stays() {
        assert_eq!(decide(&Facts { dirty: 1, ..facts() }), Err(Refusal::Dirty { files: 1 }));
        assert_eq!(decide(&Facts { dirty: usize::MAX, ..facts() }).unwrap_err().key(), "dirty", "a tree git cannot read");
    }

    #[test]
    fn a_busy_or_waiting_agent_or_an_unknown_program_stays() {
        assert_eq!(decide(&Facts { agent: State::Busy, ..facts() }), Err(Refusal::Agent(State::Busy)));
        assert_eq!(decide(&Facts { agent: State::Waiting, ..facts() }), Err(Refusal::Agent(State::Waiting)));
        assert_eq!(decide(&Facts { agent: State::Unknown, ..facts() }), Err(Refusal::Agent(State::Unknown)));
        assert_eq!(Refusal::Agent(State::Busy).key(), "busy");
        assert_eq!(Refusal::Agent(State::Waiting).key(), "waiting");
    }

    #[test]
    fn an_unsent_draft_stays() {
        assert_eq!(decide(&Facts { draft: true, ..facts() }), Err(Refusal::Draft));
    }

    /// A terminal the person opened in the dock is something they are using.
    #[test]
    fn an_open_dock_terminal_stays() {
        assert_eq!(decide(&Facts { terminals: 2, ..facts() }), Err(Refusal::Terminal { open: 2 }));
    }

    #[test]
    fn an_adopted_session_or_a_compose_stack_stays() {
        assert_eq!(decide(&Facts { session: Some("my-own".into()), ..facts() }), Err(Refusal::Adopted { session: "my-own".into() }));
        assert_eq!(decide(&Facts { compose: true, ..facts() }), Err(Refusal::Compose));
    }

    /// What git's removal refuses without `--force` is refused before
    /// anything is closed.
    #[test]
    fn a_locked_worktree_or_a_checked_out_submodule_stays() {
        assert_eq!(decide(&Facts { locked: true, ..facts() }), Err(Refusal::Locked));
        assert_eq!(decide(&Facts { submodules: true, ..facts() }), Err(Refusal::Submodules));
    }

    #[test]
    fn every_refusal_has_its_own_key_and_words() {
        let all = [
            Refusal::Main,
            Refusal::Pinned,
            Refusal::Unregistered,
            Refusal::Detached,
            Refusal::NotMerged,
            Refusal::NoHead { pr: 1 },
            Refusal::Tip { pr: 1, tip: "a".into(), head: "b".into() },
            Refusal::Reopened { pr: 1 },
            Refusal::Dirty { files: 2 },
            Refusal::Agent(State::Busy),
            Refusal::Agent(State::Waiting),
            Refusal::Agent(State::Unknown),
            Refusal::Draft,
            Refusal::Terminal { open: 1 },
            Refusal::Adopted { session: "s".into() },
            Refusal::Compose,
            Refusal::Locked,
            Refusal::Submodules,
            Refusal::Planning("x".into()),
            Refusal::Remove("y".into()),
        ];
        let keys: std::collections::HashSet<&str> = all.iter().map(Refusal::key).collect();
        assert_eq!(keys.len(), all.len());
        assert!(all.iter().all(|r| !r.why().is_empty()));
    }

    #[test]
    fn the_sender_can_never_be_a_place() {
        // A branch name cannot hold a space (git check-ref-format), and a
        // place's slug is its branch with `/` made `-`.
        assert!(SENDER.contains(' ') && !SENDER.contains(':'));
    }

    #[test]
    fn the_report_names_the_place_branch_pr_merge_commit_and_where_planning_went() {
        let c = Cleaned {
            slug: "feat-x".into(),
            path: "/r/.worktrees/feat-x".into(),
            branch: "feat/x".into(),
            pr: 12,
            head: TIP.into(),
            merge: Some("2222222222222222222222222222222222222222".into()),
            kept: Kept::At(PathBuf::from("/h/.cache/worktrees/r/feat-x/planning-20261211-153000")),
            sessions: vec!["wt-feat-x".into()],
            warnings: vec![],
            message: Ok("id".into()),
        };
        let t = message_text(&c);
        for want in ["feat-x", "feat/x", "PR #12", "222222222222", "111111111111", "/h/.cache/worktrees/r/feat-x/planning-20261211-153000", "KEPT"] {
            assert!(t.contains(want), "{want} in {t}");
        }
        assert!(t.len() < messages::MAX_TEXT);
        let none = message_text(&Cleaned { kept: Kept::Nothing, merge: None, ..c.clone() });
        assert!(none.contains("no .planning/") && !none.contains(" as "), "{none}");
        assert!(message_text(&Cleaned { kept: Kept::Link, ..c }).contains("was a link"));
    }

    #[test]
    fn the_stamp_is_utc_and_sortable() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_797_003_000), "20261211-153000");
    }

    #[test]
    fn notices_are_the_unread_reports_from_auto_clean_only() {
        let dir = std::env::temp_dir().join(format!("wt-autoclean-notices-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t0 = messages::now_ms();
        let a = messages::post(&dir, SENDER, "(main)", "cleaned a", None, None, t0).unwrap();
        messages::post(&dir, "feat-y", "(main)", "a lane's report", None, None, t0 + 1).unwrap();
        messages::post(&dir, SENDER, "other", "not for main", None, None, t0 + 2).unwrap();
        let n = notices(&dir, "(main)", t0 + 10);
        assert_eq!(n.len(), 1, "{n:?}");
        assert_eq!(n[0].0, format!("clean:{}", a.id));
        assert!(n[0].1.contains("cleaned a"));
        messages::ack(&dir, "(main)", &[a.id]).unwrap();
        assert!(notices(&dir, "(main)", t0 + 10).is_empty(), "read in `messages` is said no more");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
