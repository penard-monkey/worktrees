//! The nav's mark for a lane that finished without reporting
//! (`docs/proposals/lane-finish-notice.md` §3): the poll's cache, the
//! snapshot's `unreported_finish`, and the re-list trigger.
//!
//! The question is timing, which no unit test of the rule can ask: the mark
//! appears within ONE poll tick of the finish and clears within one of a
//! `report`, and a tick where nothing moved neither recomputes nor re-lists.
//! A finished turn moves no tmux, so the only thing that can tell the poll is
//! what the cache stats; this drives exactly the calls the poll makes.
//!
//! Its own test binary (it sets `HOME` and `XDG_CONFIG_HOME`), one `#[test]`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use worktrees_api::{Ctx, Host};

#[derive(Default)]
struct Rec(Mutex<Vec<String>>);
impl Host for Rec {
    fn emit(&self, event: &str, _: serde_json::Value) {
        self.0.lock().unwrap().push(event.to_string());
    }
}

fn git(cwd: &Path, args: &[&str]) {
    let st = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "git {args:?}");
}

fn iso(epoch: i64) -> String {
    // Pure arithmetic (civil-from-days): `date -r <epoch>` is BSD syntax, and on
    // GNU or uutils date `-r` names a FILE, so a fixture built with it had no
    // timestamps on Linux and the derivation found no turn.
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
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn transcript(home: &Path, lane: &Path, start: i64, end: i64) {
    let mangled: String = lane.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let dir = home.join(".claude/projects").join(mangled);
    std::fs::create_dir_all(&dir).unwrap();
    let a = serde_json::json!({"type": "user", "timestamp": iso(start), "message": {"content": "Read .planning/brief.md and begin."}});
    let b = serde_json::json!({"type": "assistant", "timestamp": iso(end), "message": {"content": [{"type": "text", "text": "done"}]}});
    std::fs::write(dir.join("11111111-1111-1111-1111-111111111111.jsonl"), format!("{a}\n{b}\n")).unwrap();
}

/// `unreported_finish` of `slug` in the engine's own workspace listing.
fn listed(ctx: &Ctx, slug: &str) -> Option<serde_json::Value> {
    let ws = serde_json::to_value(worktrees_api::workspace::list_workspace(ctx).unwrap()).unwrap();
    let mut found = None;
    fn walk(v: &serde_json::Value, slug: &str, found: &mut Option<serde_json::Value>) {
        match v {
            serde_json::Value::Object(o) => {
                if o.get("slug").and_then(|s| s.as_str()) == Some(slug) && o.contains_key("path") {
                    *found = Some(o.get("unreported_finish").cloned().unwrap_or(serde_json::Value::Null));
                }
                o.values().for_each(|c| walk(c, slug, found));
            }
            serde_json::Value::Array(a) => a.iter().for_each(|c| walk(c, slug, found)),
            _ => {}
        }
    }
    walk(&ws, slug, &mut found);
    found.filter(|v| !v.is_null())
}

#[test]
fn the_mark_appears_within_a_poll_of_a_finish_and_clears_within_a_poll_of_a_report() {
    let top: PathBuf = std::fs::canonicalize({
        let t = std::env::temp_dir().join(format!("wt-lane-marks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("home")).unwrap();
        std::fs::create_dir_all(t.join("tmux")).unwrap();
        t
    })
    .unwrap();
    std::env::set_var("HOME", top.join("home"));
    std::env::set_var("XDG_CONFIG_HOME", top.join("xdg"));
    std::env::set_var("XDG_STATE_HOME", top.join("state"));
    std::env::set_var("TMUX_TMPDIR", top.join("tmux"));
    std::env::set_var("WORKTREES_WORKSPACES_DIR", top.join("workspaces"));
    std::env::remove_var("TMUX");
    std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");

    let repo = top.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("README"), "x").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let repo = std::fs::canonicalize(&repo).unwrap();
    let lane = repo.join(".worktrees/docs-x");
    git(&repo, &["worktree", "add", "-q", "-b", "docs-x", lane.to_str().unwrap()]);
    let lane = std::fs::canonicalize(&lane).unwrap();
    std::fs::create_dir_all(lane.join(".planning")).unwrap();
    std::fs::write(lane.join(".planning/brief.md"), "# task\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(lane.join(".planning/brief.md"))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3000))
        .unwrap();
    let root = repo.to_string_lossy().into_owned();
    worktrees_core::registry::add(&root).unwrap();

    let rec = Arc::new(Rec::default());
    let cfg = top.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let ctx = Ctx::new(cfg, rec.clone());
    let w = ctx.watch.clone();
    // One poll tick, as `host.rs` makes it: refresh with the tmux fingerprint,
    // then re-list when the set moved. `true` = it re-listed.
    let tick = |fp: &str| -> bool {
        assert!(w.lane_refresh(&root, Some(fp), false));
        w.lane_moved(&root)
    };

    // A lane that never ran: no mark, and the first tick says nothing.
    assert!(!tick("fp"));
    assert!(listed(&ctx, "docs-x").is_none());

    // It finishes: one transcript write, no tmux change. The very next tick sees it.
    let t = now();
    transcript(&top.join("home"), &lane, t - 900, t - 600);
    assert!(tick("fp"), "a finished turn must re-list within one poll");
    let mark = listed(&ctx, "docs-x").expect("the snapshot carries the mark");
    assert_eq!(mark["reports_to"], "(main)");
    assert_eq!(mark["ended"], true);
    assert_eq!(mark["ahead"], 0);
    assert!(mark["finished"].as_i64().unwrap() <= t - 600 + 1, "{mark}");
    assert!(mark.get("commits").is_none() && mark.get("lane").is_none(), "times, a count and a place only: {mark}");

    // Nothing moved: nothing is recomputed and nothing is announced.
    assert!(!tick("fp"));
    assert!(!tick("fp"));

    // It reports (the message log gains a file; filed during that turn): the next tick clears it.
    let log = repo.join(".git/worktrees-messages");
    worktrees_core::messages::post(&log, "docs-x", "(main)", "done", None, None, (now() - 500) * 1000).unwrap();
    assert!(tick("fp"), "a report must re-list within one poll");
    assert!(listed(&ctx, "docs-x").is_none(), "the mark clears");
    assert!(!tick("fp"));

    // A newer turn that nobody reports brings it back, as a NEW finish.
    let t2 = now();
    transcript(&top.join("home"), &lane, t2 - 100, t2 - 10);
    std::fs::write(lane.join(".planning/brief.md"), "# task\n").unwrap(); // brief rewritten: floor moves
    std::fs::File::options()
        .write(true)
        .open(lane.join(".planning/brief.md"))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3000))
        .unwrap();
    // The old report predates this turn, so it does not count for it.
    assert!(tick("fp"), "a newer unreported turn re-lists");
    assert!(listed(&ctx, "docs-x").is_some());

    // The same finish of a lane a client of the MCP endpoint started: the
    // client hears of it in its own inbox, once, and (main) hears nothing.
    use worktrees_core::clientinbox as ci;
    let home = worktrees_core::wsfolder::root();
    let duet = ci::open_at(&home, "Duet", "key-1").unwrap().text();
    let mail = || worktrees_core::messages::for_place(&ci::inbox_path(&home), "key-1", now() * 1000);
    let link = worktrees_core::store::Link { client: Some(duet.clone()), ..worktrees_core::store::Link::to("duet", t2 - 3000) };
    worktrees_core::store::edit(&root, "docs-x", |d| d.started_by = Some(link)).unwrap();
    let mut told = worktrees_api::clientfinish::Told::default();
    let views = || w.lane_view(&root).map(|(p, f)| (p.main_root, f)).into_iter().collect::<Vec<_>>();
    assert!(tick("fp"), "a lane that changes hands re-lists");
    told.tick(&views());
    told.tick(&views());
    // A serve that starts again remembers nothing but the log.
    worktrees_api::clientfinish::Told::default().tick(&views());
    let got = mail();
    assert_eq!(got.len(), 1, "one line per finish: {got:?}");
    assert_eq!((got[0].msg.from.as_str(), got[0].read), ("repo:docs-x", false));
    assert!(got[0].msg.text.starts_with("[worktrees: this computer wrote this line, not the lane] The lane ended without a report"), "{}", got[0].msg.text);
    assert_eq!(listed(&ctx, "docs-x").unwrap()["reports_to"], duet, "the host's own line is no report");
    let (project, _) = w.lane_view(&root).unwrap();
    let reader = worktrees_core::lanefinish::Reader::new(&project);
    assert!(reader.pending_for("(main)").is_empty(), "(main) is not told of a client's lane");
    // The lane reports to the client: settled.
    worktrees_core::messages::post_routed(&ci::inbox_path(&home), &log, "repo:docs-x", "key-1", "done", None, None, None, now() * 1000).unwrap();
    assert!(tick("fp"), "a report to a client re-lists too");
    assert!(listed(&ctx, "docs-x").is_none());
    // The client is gone before the next silent finish: (main) again, as its reports go.
    transcript(&top.join("home"), &lane, now() + 60, now() + 90);
    ci::close_at(&home, &ci::ClientAddress::parse(&duet).unwrap(), "key-1");
    assert!(w.lane_refresh(&root, Some("fp"), true));
    told.tick(&views());
    assert_eq!(mail().len(), 2);
    assert_eq!(listed(&ctx, "docs-x").unwrap()["reports_to"], "(main)");

    let _ = std::fs::remove_dir_all(&top);
}

/// Not a gate: `WT_COST_ROOT=<repo> cargo test -p worktrees-api --test lane_marks
/// -- --ignored --nocapture cost` prints what the poll's cache costs on a real
/// project (this repo has ten lanes).
#[test]
#[ignore]
fn cost() {
    let root = std::env::var("WT_COST_ROOT").expect("WT_COST_ROOT");
    let w = worktrees_api::watch::Watch::default();
    let t = std::time::Instant::now();
    assert!(w.lane_refresh(&root, Some("fp"), false));
    println!("first tick (discover + derive): {:?}", t.elapsed());
    let mut xs = Vec::new();
    for _ in 0..50 {
        let t = std::time::Instant::now();
        w.lane_refresh(&root, Some("fp"), false);
        w.lane_moved(&root);
        xs.push(t.elapsed());
    }
    xs.sort();
    println!("unchanged tick, n=50: min {:?} median {:?} max {:?}", xs[0], xs[25], xs[49]);
    let t = std::time::Instant::now();
    w.lane_refresh(&root, Some("fp"), true);
    println!("forced tick (re-discover + derive): {:?}", t.elapsed());
    let t = std::time::Instant::now();
    w.lane_refresh(&root, Some("fp2"), false);
    println!("tmux fingerprint moved (derive, project kept): {:?}", t.elapsed());
}
