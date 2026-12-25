//! The auto-clean beta end to end through the poll's own entry
//! (`autoclean::tick_with`): real git, a real (private) tmux server, the
//! registry and the message log in a temp HOME, and a scripted PR source and
//! agent reader in place of `gh` and the activity derivation.
//!
//! Its own test binary: it sets `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`
//! and `TMUX_TMPDIR` for the process, removes `TMUX`, registers every
//! scenario's repository once and then calls `registry::forbid_real_writes()`.
//! The tests share that environment, so they run one at a time (`LOCK`).
//! tmux: the socket lives under a short `/tmp/wt-ac-<pid>` (macOS caps a
//! socket path at 104 bytes, measured after symlinks resolve), the test's own
//! calls name it with `-S`, each test ends the sessions it made, and an
//! `atexit` hook ends the server and removes the folder. A test that starts
//! a session skips, saying so, when `tmux -V` fails ([`skip_without_tmux`]);
//! CI's macOS `app` job installs tmux so that they run there. Cleanup never
//! needs tmux to exist ([`try_tmux`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use worktrees_api::autoclean::{self, AutoClean, CleanNote, Reader};
use worktrees_api::{Ctx, Host};
use worktrees_core::activity::State;
use worktrees_core::github::{PrRef, RepoRef, Snapshot};
use worktrees_core::Project;

const SCENARIOS: &[&str] = &[
    "happy", "past", "sibling", "asked", "flagoff", "modified", "staged", "untracked", "pinned", "main", "busy", "waiting", "draft", "term", "adopted",
    "reopened", "closed", "nohead", "retry", "locked", "stale", "subclean", "subdirty", "subhead", "subcommits", "subdeinit",
];

/// The scenarios whose repository has a submodule, `lib`, checked out in
/// the lane (`submodule update --init`, as this repository's own lanes do
/// for bats).
fn with_submodule(tag: &str) -> bool {
    tag.starts_with("sub") || tag == "locked"
}

#[derive(Default)]
struct Rec(Mutex<Vec<(String, serde_json::Value)>>);
impl Host for Rec {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        self.0.lock().unwrap().push((event.to_string(), payload));
    }
}

/// The scripted readers: the PR cache by main root, the agent's state, a
/// draft and the dock terminals, all set by the test.
#[derive(Default)]
struct Script {
    prs: Mutex<HashMap<String, Snapshot>>,
    agent: Mutex<Option<State>>,
    draft: Mutex<bool>,
    terminals: Mutex<usize>,
}

impl Reader for Script {
    fn prs(&self, main_root: &str, _root: &str) -> Option<(String, Snapshot)> {
        self.prs.lock().unwrap().get(main_root).map(|s| ("o".to_string(), s.clone()))
    }
    fn agent(&self, _: &Project, _: &str, _: &str) -> State {
        self.agent.lock().unwrap().unwrap_or(State::Idle)
    }
    fn draft(&self, _: &str) -> bool {
        *self.draft.lock().unwrap()
    }
    fn terminals(&self, _: &Ctx, _: &str, _: &str) -> usize {
        *self.terminals.lock().unwrap()
    }
}

struct World {
    top: PathBuf,
    sock: PathBuf,
}

fn run(cwd: &Path, program: &str, args: &[&str]) -> std::process::Output {
    Command::new(program).args(args).current_dir(cwd).stdin(Stdio::null()).output().unwrap()
}

/// A tmux call on the private server that does not panic when there is no
/// tmux at all: cleanup (`Drop`, the `atexit` hook) runs in every test,
/// including the ones that need no tmux (serve_bin.rs's `try_run`).
fn try_tmux(sock: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("tmux").arg("-S").arg(sock).args(args).env_remove("TMUX").output()
}

/// serve_bin.rs's `PrivateTmux::available`: is there a tmux that runs.
fn tmux_available() -> bool {
    Command::new("tmux").arg("-V").output().is_ok_and(|o| o.status.success())
}

/// For a test that starts a session: true, after saying so, when there is no
/// tmux, and the test returns. The rest of the file needs none.
fn skip_without_tmux() -> bool {
    if tmux_available() {
        return false;
    }
    eprintln!("skipped: no tmux on PATH (`tmux -V` failed)");
    true
}

fn git(cwd: &Path, args: &[&str]) -> String {
    let o = run(cwd, "git", args);
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn iso(epoch: i64) -> String {
    let (days, rem) = (epoch.div_euclid(86_400), epoch.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// A repository with one lane, `feat/x` at `.worktrees/feat-x`, whose work
/// was SQUASH-merged into `main`: the merge commit is main's new HEAD, not
/// the lane's tip. The lane holds `.planning/brief.md` (ignored), and its
/// worktree was made an hour before the merge. With [`with_submodule`],
/// `main` records `lib` (a local repository with two commits, at the second)
/// before the lane is made, and the lane checks it out.
fn scenario(top: &Path, tag: &str) {
    let repo = top.join(tag).join("proj");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("README"), "x\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    if with_submodule(tag) {
        let lib = top.join(tag).join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        git(&lib, &["init", "-q", "-b", "main"]);
        for n in ["1", "2"] {
            std::fs::write(lib.join("a"), format!("{n}\n")).unwrap();
            git(&lib, &["add", "a"]);
            git(&lib, &["commit", "-q", "-m", n]);
        }
        // Local paths only; git refuses the file protocol for submodules
        // unless asked.
        git(&repo, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", lib.to_str().unwrap(), "lib"]);
        git(&repo, &["commit", "-q", "-m", "add lib"]);
    }
    std::fs::write(repo.join(".git/info/exclude"), ".worktrees/\n.planning/\n.worktrees.places.json\n").unwrap();
    let lane = repo.join(".worktrees/feat-x");
    git(&repo, &["worktree", "add", "-q", "-b", "feat/x", lane.to_str().unwrap()]);
    if with_submodule(tag) {
        git(&lane, &["-c", "protocol.file.allow=always", "submodule", "update", "-q", "--init"]);
    }
    std::fs::write(lane.join("work.txt"), "work\n").unwrap();
    git(&lane, &["add", "work.txt"]);
    git(&lane, &["commit", "-q", "-m", "work"]);
    std::fs::create_dir_all(lane.join(".planning/notes")).unwrap();
    std::fs::write(lane.join(".planning/brief.md"), "# the brief\n").unwrap();
    std::fs::write(lane.join(".planning/notes/findings.md"), "found\n").unwrap();
    git(&repo, &["merge", "-q", "--squash", "feat/x"]);
    git(&repo, &["commit", "-q", "-m", "feat: x (#12)"]);
    let born = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options().write(true).open(lane.join(".git")).unwrap().set_modified(born).unwrap();
}

/// One test's turn at the shared world: the lock that runs the tests one
/// at a time.
struct Turn {
    _g: MutexGuard<'static, ()>,
}

static WORLD: OnceLock<World> = OnceLock::new();

/// At process exit, however many tests ran (a filtered run is one): end the
/// private tmux server and remove the folder.
extern "C" fn clean_world() {
    if let Some(w) = WORLD.get() {
        let _ = try_tmux(&w.sock, &["kill-server"]);
        let _ = std::fs::remove_dir_all(&w.top);
    }
}

fn world() -> (Turn, &'static World) {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let w = WORLD.get_or_init(|| {
        let top = PathBuf::from(format!("/tmp/wt-ac-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        for d in ["home", "xdg", "state", "t", "cfg"] {
            std::fs::create_dir_all(top.join(d)).unwrap();
        }
        let top = std::fs::canonicalize(&top).unwrap();
        std::env::set_var("HOME", top.join("home"));
        std::env::set_var("XDG_CONFIG_HOME", top.join("xdg"));
        std::env::set_var("XDG_STATE_HOME", top.join("state"));
        std::env::set_var("TMUX_TMPDIR", top.join("t"));
        std::env::remove_var("TMUX");
        std::env::remove_var("XDG_DATA_HOME");
        std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        for (k, v) in [("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@t"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@t")] {
            std::env::set_var(k, v);
        }
        for tag in SCENARIOS {
            scenario(&top, tag);
            let root = std::fs::canonicalize(top.join(tag).join("proj")).unwrap();
            worktrees_core::registry::add(&root.to_string_lossy()).unwrap();
        }
        // Every repository is in; from here a registry write is refused.
        worktrees_core::registry::forbid_real_writes();
        let uid = String::from_utf8(run(&top, "id", &["-u"]).stdout).unwrap().trim().to_string();
        let sock = top.join("t").join(format!("tmux-{uid}")).join("default");
        assert!(sock.as_os_str().len() < 100, "{}", sock.display());
        // `-S` does not make the socket's folder; tmux's own default does,
        // 0700, and the engine under test finds the server there.
        std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(sock.parent().unwrap()).unwrap();
        // SAFETY: registers a plain `extern "C" fn` with no captured state.
        unsafe { libc::atexit(clean_world) };
        World { top, sock }
    });
    (Turn { _g: guard }, w)
}

/// One scenario's handles.
struct S {
    repo: PathBuf,
    lane: PathBuf,
    tip: String,
    merge: String,
    project: Project,
    script: Arc<Script>,
    rec: Arc<Rec>,
    ctx: Ctx,
    cache: PathBuf,
    sock: PathBuf,
    sessions: Vec<String>,
    /// The poll's memory across this scenario's ticks.
    st: Mutex<AutoClean>,
}

impl Drop for S {
    fn drop(&mut self) {
        for s in &self.sessions {
            let _ = try_tmux(&self.sock, &["kill-session", "-t", &format!("={s}")]);
        }
    }
}

fn set_beta(cfg: &Path, on: Option<bool>) {
    match on {
        Some(v) => std::fs::write(cfg.join("ui-state.json"), serde_json::json!({ "theme": "x", autoclean::BETA_KEY: v }).to_string()).unwrap(),
        None => {
            let _ = std::fs::remove_file(cfg.join("ui-state.json"));
        }
    }
}

fn open(w: &World, tag: &str) -> S {
    let repo = std::fs::canonicalize(w.top.join(tag).join("proj")).unwrap();
    let lane = repo.join(".worktrees/feat-x");
    let tip = git(&lane, &["rev-parse", "HEAD"]);
    let merge = git(&repo, &["rev-parse", "HEAD"]);
    assert_ne!(tip, merge, "a squash-merge's commit is not the branch's tip");
    let project = Project::discover(&repo).unwrap();
    let cfg = w.top.join("cfg").join(tag);
    std::fs::create_dir_all(&cfg).unwrap();
    set_beta(&cfg, Some(true));
    let rec = Arc::new(Rec::default());
    let ctx = Ctx::new(cfg, rec.clone());
    let script = Arc::new(Script::default());
    script.prs.lock().unwrap().insert(project.main_root.clone(), snap(merged_pr("feat/x", "main", Some(&tip), Some(&merge), now() - 60)));
    S { cache: w.top.join(tag).join("cache"), repo, lane, tip, merge, project, script, rec, ctx, sock: w.sock.clone(), sessions: Vec::new(), st: Mutex::new(AutoClean::default()) }
}

fn merged_pr(head: &str, base: &str, head_oid: Option<&str>, merge_oid: Option<&str>, merged_at: i64) -> PrRef {
    PrRef {
        number: 12,
        title: "feat: x".into(),
        url: "https://example.invalid/o/proj/pull/12".into(),
        state: "MERGED".into(),
        updated_at: iso(merged_at),
        merged_at: Some(iso(merged_at)),
        closed_at: Some(iso(merged_at)),
        head: head.into(),
        head_owner: Some("o".into()),
        base: base.into(),
        author: Some("o".into()),
        head_oid: head_oid.map(String::from),
        merge_oid: merge_oid.map(String::from),
    }
}

fn snap(r: PrRef) -> Snapshot {
    Snapshot { repo: RepoRef { host: "github.com".into(), owner: "o".into(), repo: "proj".into() }, viewer: Some("o".into()), open_total: 0, open: vec![], recent: vec![r] }
}

impl S {
    fn tick(&self, now_ms: i64) -> Vec<CleanNote> {
        autoclean::tick_with(&self.ctx, &mut self.st.lock().unwrap(), now_ms, self.script.as_ref(), Some(&self.cache))
    }
    /// The reason the poll last logged for `slug`, `None` when it never
    /// refused it (or never looked: not a candidate).
    fn reason(&self, slug: &str) -> Option<&'static str> {
        self.st.lock().unwrap().reason(&self.project.main_root, slug)
    }
    fn tmux(&self, args: &[&str]) -> std::process::Output {
        try_tmux(&self.sock, args).expect("tmux: a test that starts a session calls skip_without_tmux first")
    }
    /// A tmux session `name` with its pane in `dir`, waited for: `new-session
    /// -c` answers before the pane has moved there.
    fn session(&mut self, name: &str, dir: &Path) {
        assert!(tmux_available(), "no tmux: a test that starts a session calls skip_without_tmux first");
        let o = self.tmux(&["new-session", "-d", "-s", name, "-c", dir.to_str().unwrap()]);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        self.sessions.push(name.to_string());
        let want = std::fs::canonicalize(dir).unwrap();
        let mut last = String::new();
        for _ in 0..200 {
            let o = self.tmux(&["display-message", "-p", "-t", &format!("={name}:"), "#{pane_current_path}"]);
            last = format!("{:?} {}", String::from_utf8_lossy(&o.stdout).trim(), String::from_utf8_lossy(&o.stderr).trim());
            if std::fs::canonicalize(String::from_utf8_lossy(&o.stdout).trim()).ok().as_deref() == Some(want.as_path()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the pane never reached {}: last {last}", dir.display());
    }
    fn alive(&self, name: &str) -> bool {
        self.tmux(&["has-session", "-t", &format!("={name}")]).status.success()
    }
    fn canonical(&self) -> String {
        self.project.session_name("feat-x")
    }
    fn log(&self) -> PathBuf {
        worktrees_core::messages::dir(Path::new(&self.project.git_common))
    }
    fn main_mail(&self) -> Vec<worktrees_core::messages::Message> {
        worktrees_core::messages::unread(&self.log(), "(main)", None, worktrees_core::messages::now_ms())
    }
    fn events(&self) -> Vec<String> {
        self.rec.0.lock().unwrap().iter().map(|(e, _)| e.clone()).collect()
    }
    /// Nothing was done: the tree, its session (if it had one), the branch
    /// and an empty log, no event and nothing kept. `why` is the refusal the
    /// poll logged (`Refusal::key`), or `None` for a place that was never a
    /// candidate, so each test pins its OWN rule and not a neighbour's.
    fn assert_left_alone(&self, what: &str, why: Option<&str>) {
        assert_eq!(self.reason("feat-x"), why, "{what}: the reason it was left alone");
        assert!(self.lane.join("work.txt").exists(), "{what}: the worktree is still there");
        assert!(git(&self.repo, &["worktree", "list", "--porcelain"]).contains(self.lane.to_str().unwrap()), "{what}");
        assert_eq!(git(&self.repo, &["rev-parse", "--verify", "refs/heads/feat/x"]), git(&self.lane, &["rev-parse", "HEAD"]), "{what}");
        for s in &self.sessions {
            assert!(self.alive(s), "{what}: session {s} is still up");
        }
        assert!(self.main_mail().is_empty(), "{what}: no report");
        assert!(!self.events().iter().any(|e| e == "places:cleaned"), "{what}: no event");
        assert!(!self.cache.exists(), "{what}: nothing kept");
    }
}

/// THE case: a squash-merged lane (merge commit ≠ tip, PR head == tip),
/// idle, clean, with a live session. It is cleaned: session closed, worktree
/// gone, branch KEPT at its tip, `.planning/` copied whole, and exactly one
/// message in (main)'s log naming it all. A second poll does nothing more.
#[test]
fn a_squash_merged_idle_clean_lane_is_cleaned_and_main_is_told_once() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "happy");
    let name = s.canonical();
    let lane = s.lane.clone();
    s.session(&name, &lane);
    // An ignored file is not "dirty": git's own removal leaves it to us.
    std::fs::write(s.lane.join(".planning/progress.md"), "p\n").unwrap();

    let notes = s.tick(worktrees_core::messages::now_ms());
    assert_eq!(notes.len(), 1, "{notes:?}");
    let n = &notes[0];
    assert_eq!((n.slug.as_str(), n.branch.as_str(), n.pr, n.merge.as_deref()), ("feat-x", "feat/x", 12, Some(s.merge.as_str())));
    assert!(n.message.is_some());

    assert!(!s.alive(&name), "the place's session is closed");
    assert!(!s.lane.exists(), "the worktree is removed");
    assert!(!git(&s.repo, &["worktree", "list", "--porcelain"]).contains("feat-x"));
    assert_eq!(git(&s.repo, &["rev-parse", "--verify", "refs/heads/feat/x"]), s.tip, "the branch is KEPT, at its tip");

    let proj = s.cache.join("proj").join("feat-x");
    let kept: Vec<PathBuf> = std::fs::read_dir(&proj).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    let kept = &kept[0];
    assert!(kept.file_name().unwrap().to_string_lossy().starts_with("planning-"));
    assert_eq!(std::fs::read_to_string(kept.join("brief.md")).unwrap(), "# the brief\n");
    assert_eq!(std::fs::read_to_string(kept.join("notes/findings.md")).unwrap(), "found\n");
    assert_eq!(std::fs::read_to_string(kept.join("progress.md")).unwrap(), "p\n");

    let mail = s.main_mail();
    assert_eq!(mail.len(), 1, "exactly one message: {mail:?}");
    let m = &mail[0];
    assert_eq!(m.from, worktrees_core::autoclean::SENDER);
    for want in ["feat-x", "feat/x", "PR #12", &s.merge[..12], &kept.to_string_lossy(), "KEPT"] {
        assert!(m.text.contains(want), "{want:?} in {}", m.text);
    }

    let ev = s.rec.0.lock().unwrap().clone();
    let cleaned: Vec<&serde_json::Value> = ev.iter().filter(|(e, _)| e == "places:cleaned").map(|(_, p)| p).collect();
    assert_eq!(cleaned.len(), 1, "{ev:?}");
    assert_eq!(cleaned[0]["slug"], "feat-x");
    assert_eq!(cleaned[0]["pr"], 12);
    assert_eq!(cleaned[0]["kept"], serde_json::Value::from(kept.to_string_lossy().into_owned()));
    assert!(ev.iter().any(|(e, _)| e == "places:changed"));

    // Gone is gone: the next poll has nothing to do and says nothing more.
    assert!(s.tick(worktrees_core::messages::now_ms() + 60_000).is_empty());
    assert_eq!(s.main_mail().len(), 1);
}

/// A connected app asked, so nobody was shown the files git ignores before they
/// went: the window is told them.
#[test]
fn a_lane_an_app_asked_for_names_the_ignored_files_that_went() {
    let (_g, w) = world();
    let s = open(w, "asked");
    autoclean::finish(&s.ctx, s.script.as_ref(), s.repo.to_str().unwrap(), "feat-x", "Phone", Some(".env"), &s.cache, worktrees_core::messages::now_ms()).unwrap();
    let ev = s.rec.0.lock().unwrap().clone();
    let (_, c) = ev.iter().find(|(e, _)| e == "places:cleaned").unwrap();
    assert_eq!((&c["asked_by"], &c["ignored"]), (&"Phone".into(), &".env".into()), "{c}");
}

/// Another place's registration is not auto-clean's to drop: with its `.git`
/// file gone, it is all that names the commit it stands on.
#[test]
fn a_cleaned_lane_leaves_the_other_places_registered() {
    let (_g, w) = world();
    let s = open(w, "sibling");
    git(&s.repo, &["worktree", "add", "-q", "--detach", ".worktrees/other"]);
    std::fs::remove_file(s.repo.join(".worktrees/other/.git")).unwrap();
    autoclean::finish(&s.ctx, s.script.as_ref(), s.repo.to_str().unwrap(), "feat-x", "Phone", None, &s.cache, worktrees_core::messages::now_ms()).unwrap();
    assert!(!s.lane.exists());
    assert!(git(&s.repo, &["worktree", "list", "--porcelain"]).contains(".worktrees/other"));
}

/// One commit past the merged head is work that did not merge.
#[test]
fn a_lane_one_commit_past_its_merged_head_stays() {
    let (_g, w) = world();
    let s = open(w, "past");
    std::fs::write(s.lane.join("more.txt"), "more\n").unwrap();
    git(&s.lane, &["add", "more.txt"]);
    git(&s.lane, &["commit", "-q", "-m", "after the PR"]);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("one commit past", Some("tip"));
}

/// The flag is off by default and reads `true` only.
#[test]
fn with_the_beta_off_nothing_is_cleaned() {
    let (_g, w) = world();
    let s = open(w, "flagoff");
    for on in [None, Some(false)] {
        set_beta(&s.ctx.config_dir, on);
        assert!(s.tick(worktrees_core::messages::now_ms()).is_empty(), "{on:?}");
        s.assert_left_alone("beta off", None);
    }
}

#[test]
fn a_modified_tracked_file_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "modified");
    std::fs::write(s.lane.join("work.txt"), "changed\n").unwrap();
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("modified", Some("dirty"));
}

#[test]
fn a_staged_file_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "staged");
    std::fs::write(s.lane.join("new.txt"), "new\n").unwrap();
    git(&s.lane, &["add", "new.txt"]);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("staged", Some("dirty"));
}

#[test]
fn an_untracked_file_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "untracked");
    std::fs::write(s.lane.join("scratch.txt"), "s\n").unwrap();
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("untracked", Some("dirty"));
}

#[test]
fn a_pinned_lane_stays() {
    let (_g, w) = world();
    let s = open(w, "pinned");
    worktrees_core::store::edit(&s.project.main_root, "feat-x", |d| d.pinned = Some(true)).unwrap();
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("pinned", Some("pinned"));
}

/// Even a merged PR whose head is `main` (into another base) never cleans
/// `(main)`.
#[test]
fn main_is_never_cleaned() {
    let (_g, w) = world();
    let s = open(w, "main");
    let tip = git(&s.repo, &["rev-parse", "HEAD"]);
    s.script.prs.lock().unwrap().insert(s.project.main_root.clone(), snap(merged_pr("main", "release", Some(&tip), Some(&tip), now() - 60)));
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    assert!(s.repo.join("README").exists() && s.repo.join(".git").is_dir());
    assert!(s.main_mail().is_empty());
    assert_eq!(s.reason("(main)"), Some("main"), "refused as (main), not by a neighbouring rule");
}

#[test]
fn a_busy_agent_keeps_the_lane() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "busy");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    *s.script.agent.lock().unwrap() = Some(State::Busy);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("busy", Some("busy"));
}

#[test]
fn an_agent_waiting_on_a_prompt_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "waiting");
    *s.script.agent.lock().unwrap() = Some(State::Waiting);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("waiting", Some("waiting"));
}

#[test]
fn an_unsent_draft_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "draft");
    *s.script.draft.lock().unwrap() = true;
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("draft", Some("draft"));
}

#[test]
fn an_open_dock_terminal_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "term");
    *s.script.terminals.lock().unwrap() = 1;
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("terminal", Some("terminal"));
}

/// A session someone made by hand in the lane is adopted, not named by
/// worktrees: closing it would end a session nobody asked us to.
#[test]
fn an_adopted_session_keeps_the_lane() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "adopted");
    let lane = s.lane.clone();
    s.session("by-hand", &lane);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("adopted", Some("adopted"));
}

/// The branch is kept, so it can be opened again: a worktree made after the
/// merge is someone continuing on purpose.
#[test]
fn a_lane_made_after_its_pr_merged_stays() {
    let (_g, w) = world();
    let s = open(w, "reopened");
    std::fs::File::options().write(true).open(s.lane.join(".git")).unwrap().set_modified(std::time::SystemTime::now()).unwrap();
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("reopened", Some("reopened"));
}

#[test]
fn a_closed_pr_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "closed");
    let mut closed = merged_pr("feat/x", "main", Some(&s.tip), None, now() - 60);
    closed.state = "CLOSED".into();
    closed.merged_at = None;
    s.script.prs.lock().unwrap().insert(s.project.main_root.clone(), snap(closed));
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("closed", None);
}

/// A cache from before the query asked for the head commit proves nothing.
#[test]
fn a_merged_pr_with_no_head_commit_keeps_the_lane() {
    let (_g, w) = world();
    let s = open(w, "nohead");
    s.script.prs.lock().unwrap().insert(s.project.main_root.clone(), snap(merged_pr("feat/x", "main", None, Some(&s.merge), now() - 60)));
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("no head", Some("no-head"));
}

/// Proved at the moment of the act: a lane refused while busy is cleaned on
/// a later poll once idle, but no sooner than the retry gap.
#[test]
fn a_refused_lane_is_tried_again_after_the_gap_and_cleaned_once_idle() {
    let (_g, w) = world();
    let s = open(w, "retry");
    let mut st = AutoClean::default();
    let t = worktrees_core::messages::now_ms();
    *s.script.agent.lock().unwrap() = Some(State::Busy);
    assert!(autoclean::tick_with(&s.ctx, &mut st, t, s.script.as_ref(), Some(&s.cache)).is_empty());
    *s.script.agent.lock().unwrap() = Some(State::Idle);
    assert!(autoclean::tick_with(&s.ctx, &mut st, t + 1_000, s.script.as_ref(), Some(&s.cache)).is_empty(), "inside the gap");
    assert!(s.lane.exists());
    let notes = autoclean::tick_with(&s.ctx, &mut st, t + autoclean::RETRY_MS, s.script.as_ref(), Some(&s.cache));
    assert_eq!(notes.len(), 1, "after the gap, idle: cleaned");
    assert!(!s.lane.exists());
    assert_eq!(s.main_mail().len(), 1);
}

/// A lock stops even the one `--force` a checked-out submodule gets, and
/// auto-clean never passes two: a locked lane is refused before anything is
/// closed, even with a CLEAN submodule that alone would be forced.
#[test]
fn a_locked_lane_with_a_clean_submodule_stays_and_keeps_its_session() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "locked");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    assert!(s.lane.join("lib/a").exists(), "the submodule is checked out");
    git(&s.repo, &["worktree", "lock", "--", s.lane.to_str().unwrap()]);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("locked", Some("locked"));
    git(&s.repo, &["worktree", "unlock", "--", s.lane.to_str().unwrap()]);
}

/// git refuses to remove a worktree with a checked-out submodule (proved
/// on this very tree first: the refusal changes nothing). A lane whose
/// submodule is clean, at the commit its merged tree records and holding no
/// commit of its own is removed with ONE `--force`: session closed, worktree
/// and its admin folder gone, branch kept, and (main) told it was forced.
#[test]
fn a_lane_with_a_clean_checked_out_submodule_is_cleaned_with_force() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "subclean");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    assert!(s.lane.join("lib/a").exists(), "the submodule is checked out");
    let admin = worktrees_core::autoclean::admin_dir(lane.to_str().unwrap()).expect("a linked worktree's admin folder");
    assert!(admin.join("modules/lib").is_dir());
    let o = run(&s.repo, "git", &["worktree", "remove", "--", lane.to_str().unwrap()]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("submodules"), "git refuses it: {}", String::from_utf8_lossy(&o.stderr));
    assert!(s.lane.join("work.txt").exists());

    let notes = s.tick(worktrees_core::messages::now_ms());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].forced, "removed with --force");
    assert!(!s.alive(&name), "the session is closed");
    assert!(!s.lane.exists(), "the worktree is removed");
    assert!(!admin.exists(), "its admin folder, the submodule's repository with it");
    assert_eq!(git(&s.repo, &["rev-parse", "--verify", "refs/heads/feat/x"]), s.tip, "the branch is KEPT");
    let mail = s.main_mail();
    assert_eq!(mail.len(), 1, "{mail:?}");
    assert!(mail[0].text.contains("with --force, because git removes no worktree with a checked-out submodule"), "{}", mail[0].text);
}

/// A submodule with a file of its own is refused, with its own reason,
/// before anything is closed: first a modified tracked file, then (put back)
/// an untracked one. A forced removal would delete either (measured).
#[test]
fn a_dirty_submodule_keeps_the_lane_modified_then_untracked() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "subdirty");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    std::fs::write(lane.join("lib/a"), "changed\n").unwrap();
    let t = worktrees_core::messages::now_ms();
    assert!(s.tick(t).is_empty());
    s.assert_left_alone("a modified file in the submodule", Some("submodule-dirty"));
    git(&lane.join("lib"), &["checkout", "-q", "--", "a"]);
    std::fs::write(lane.join("lib/new.txt"), "u\n").unwrap();
    assert!(s.tick(t + autoclean::RETRY_MS).is_empty());
    s.assert_left_alone("an untracked file in the submodule", Some("submodule-dirty"));
    assert!(lane.join("lib/new.txt").exists());
}

/// A submodule whose HEAD is not the commit the place's HEAD (the merged
/// tree) records: here its first commit, which its remote has too. Refused
/// with its own reason.
#[test]
fn a_submodule_head_the_merged_tree_does_not_record_keeps_the_lane() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "subhead");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    git(&lane.join("lib"), &["checkout", "-q", "HEAD~1"]);
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("the submodule at another commit", Some("submodule-head"));
}

/// A commit only the submodule's repository has (a local branch), with its
/// HEAD back at the recorded commit and its tree clean: the place's status
/// is clean too (measured), and a forced removal deletes that repository.
/// Refused with its own reason.
#[test]
fn a_commit_only_inside_a_submodule_keeps_the_lane() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "subcommits");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    let lib = lane.join("lib");
    let recorded = git(&lib, &["rev-parse", "HEAD"]);
    git(&lib, &["checkout", "-q", "-b", "side"]);
    std::fs::write(lib.join("s"), "s\n").unwrap();
    git(&lib, &["add", "s"]);
    git(&lib, &["commit", "-q", "-m", "only here"]);
    git(&lib, &["checkout", "-q", &recorded]);
    assert_eq!(git(&lane, &["status", "--porcelain", "--ignore-submodules=none"]), "", "the place's status sees nothing");
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("a commit only in the submodule", Some("submodule-commits"));
}

/// `git submodule deinit` takes the submodule's tree and KEEPS its
/// repository under the worktree's admin `modules/`, where git still refuses
/// the plain removal and a forced one would delete it. A commit only it has
/// keeps the lane.
#[test]
fn a_deinitialized_submodule_whose_repository_holds_a_commit_keeps_the_lane() {
    if skip_without_tmux() {
        return;
    }
    let (_g, w) = world();
    let mut s = open(w, "subdeinit");
    let (name, lane) = (s.canonical(), s.lane.clone());
    s.session(&name, &lane);
    let lib = lane.join("lib");
    let recorded = git(&lib, &["rev-parse", "HEAD"]);
    git(&lib, &["checkout", "-q", "-b", "side"]);
    std::fs::write(lib.join("s"), "s\n").unwrap();
    git(&lib, &["add", "s"]);
    git(&lib, &["commit", "-q", "-m", "only here"]);
    git(&lib, &["checkout", "-q", &recorded]);
    git(&lane, &["submodule", "deinit", "-q", "-f", "lib"]);
    assert!(!lib.join("a").exists(), "no longer checked out");
    let admin = worktrees_core::autoclean::admin_dir(lane.to_str().unwrap()).unwrap();
    assert!(admin.join("modules/lib/HEAD").is_file(), "its repository stays");
    let o = run(&s.repo, "git", &["worktree", "remove", "--", lane.to_str().unwrap()]);
    assert!(!o.status.success(), "git still refuses the plain removal");
    assert!(s.tick(worktrees_core::messages::now_ms()).is_empty());
    s.assert_left_alone("a deinitialized submodule's commit", Some("submodule-commits"));
}

/// The facts went stale between the proof and the act (here: locked after
/// they were read). git refuses the removal; the tree and its `.planning/`
/// stay, so the fresh copy is dropped rather than piled up, and nothing is
/// reported. The session was already closed: that is the act's order.
#[test]
fn a_removal_git_refuses_after_the_proof_keeps_the_tree_and_drops_the_copy() {
    let (_g, w) = world();
    let s = open(w, "stale");
    let pl = s.project.place_index().into_iter().find(|r| r.slug == "feat-x").unwrap();
    let snap = s.script.prs.lock().unwrap().get(&s.project.main_root).cloned().unwrap();
    let merged = worktrees_core::github::merged_for("feat/x", "o", &snap).map(worktrees_core::autoclean::Merged::of);
    let mut f = worktrees_core::autoclean::gather(&s.project, &pl, merged, None);
    f.agent = State::Idle;
    assert_eq!(worktrees_core::autoclean::decide(&f), Ok(()));
    git(&s.repo, &["worktree", "lock", "--", s.lane.to_str().unwrap()]);
    let mut ui = worktrees_core::ui::CaptureUi::default();
    let r = worktrees_core::autoclean::act(&s.project, &mut ui, &f, &s.cache, now(), None);
    assert!(matches!(&r, Err(worktrees_core::autoclean::Refusal::Remove(e)) if e.contains("locked")), "{r:?}");
    assert!(s.lane.join(".planning/brief.md").exists(), "the tree and its .planning/ stay");
    let copies = std::fs::read_dir(s.cache.join("proj").join("feat-x")).map(|d| d.count()).unwrap_or(0);
    assert_eq!(copies, 0, "the fresh copy is dropped");
    assert!(s.main_mail().is_empty(), "nothing is reported");
    git(&s.repo, &["worktree", "unlock", "--", s.lane.to_str().unwrap()]);
}
