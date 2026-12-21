//! `worktrees agent-hook lane-notice`: the Claude hook that tells a place of a
//! lane that finished and never reported (`docs/proposals/lane-finish-notice.md`).
//!
//! The BUILT binary, a scratch repo and a private HOME with fixture transcripts,
//! probes and messages: no tmux (an empty socket dir), no real Claude.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_worktrees")
}

struct Sandbox {
    dir: PathBuf,
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Sandbox {
    fn new(tag: &str) -> Sandbox {
        let dir = std::env::temp_dir().join(format!("wt-lane-notice-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["home", "tmux", "state"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        Sandbox { dir: std::fs::canonicalize(&dir).unwrap() }
    }
    fn home(&self) -> PathBuf {
        self.dir.join("home")
    }
    fn cmd(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env("HOME", self.home())
            .env("XDG_STATE_HOME", self.dir.join("state"))
            .env("XDG_CONFIG_HOME", self.dir.join("config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .env_remove("XDG_DATA_HOME")
            .env_remove("CLAUDE_PROJECT_DIR")
            .env_remove("TMUX")
            .env("TMUX_TMPDIR", self.dir.join("tmux"));
        c
    }
    fn git(&self, cwd: &Path, args: &[&str]) {
        let st = self.cmd("git").args(args).current_dir(cwd).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap();
        assert!(st.success(), "git {args:?}");
    }
    /// What the hook prints for the Claude of `place`, session `sid`.
    fn notice(&self, place: &Path, sid: &str, event: &str, source: &str) -> String {
        use std::io::Write;
        let input = serde_json::json!({ "session_id": sid, "cwd": place, "source": source }).to_string();
        let mut child = self
            .cmd(bin())
            .args(["agent-hook", "lane-notice", event])
            .current_dir(place)
            .env("CLAUDE_PROJECT_DIR", place)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "the hook exits 0 whatever happens");
        assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

fn iso(epoch: i64) -> String {
    // Seconds-resolution UTC, the shape Claude writes.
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

/// A lane's transcript: the brief opener at `start`, a reply at `end`.
fn transcript(sb: &Sandbox, lane: &Path, start: i64, end: i64) {
    let mangled: String = lane.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let dir = sb.home().join(".claude/projects").join(mangled);
    std::fs::create_dir_all(&dir).unwrap();
    let lines = [
        serde_json::json!({"type": "user", "timestamp": iso(start), "message": {"content": "Read .planning/brief.md and begin."}}),
        serde_json::json!({"type": "assistant", "timestamp": iso(end), "message": {"content": [{"type": "text", "text": "done"}]}}),
    ];
    let body: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    std::fs::write(dir.join("11111111-1111-1111-1111-111111111111.jsonl"), body.join("\n") + "\n").unwrap();
}

fn lane(sb: &Sandbox, repo: &Path, name: &str) -> PathBuf {
    let path = repo.join(".worktrees").join(name);
    sb.git(repo, &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()]);
    std::fs::create_dir_all(path.join(".planning")).unwrap();
    std::fs::write(path.join(".planning/brief.md"), "# task\n").unwrap();
    // Written before the lane's turns, as a real brief is.
    let brief = std::fs::File::options().write(true).open(path.join(".planning/brief.md")).unwrap();
    brief.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3000)).unwrap();
    std::fs::write(path.join("work.txt"), name).unwrap();
    sb.git(&path, &["add", "work.txt"]);
    sb.git(&path, &["commit", "-q", "-m", name]);
    std::fs::canonicalize(path).unwrap()
}

fn repo(sb: &Sandbox) -> PathBuf {
    let repo = sb.dir.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    sb.git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("README"), "x").unwrap();
    sb.git(&repo, &["add", "."]);
    sb.git(&repo, &["commit", "-q", "-m", "init"]);
    // Where the main checkout keeps lanes' briefs and the like out of status.
    std::fs::write(repo.join(".git/info/exclude"), ".worktrees/\n.planning/\n").unwrap();
    std::fs::canonicalize(&repo).unwrap()
}

fn probe(sb: &Sandbox, cwd: &Path, status: &str) {
    let dir = sb.home().join(".claude/sessions");
    std::fs::create_dir_all(&dir).unwrap();
    let pid = std::process::id();
    let body = serde_json::json!({"pid": pid, "cwd": cwd, "status": status, "kind": "interactive", "entrypoint": "cli", "sessionId": "11111111-1111-1111-1111-111111111111"});
    std::fs::write(dir.join(format!("{pid}.json")), body.to_string()).unwrap();
}

#[test]
fn a_lane_that_finished_without_reporting_reaches_main_once_per_session() {
    let sb = Sandbox::new("once");
    let repo = repo(&sb);
    let quiet = lane(&sb, &repo, "docs-quiet");
    let told = lane(&sb, &repo, "docs-told");
    let t = now();
    transcript(&sb, &quiet, t - 900, t - 600);
    transcript(&sb, &told, t - 900, t - 600);
    // `docs-told` reported to (main) during its turn.
    let log = repo.join(".git/worktrees-messages");
    worktrees_core::messages::post(&log, "docs-told", "(main)", "done: b1", None, None, t * 1000 - 700_000).unwrap();

    let out = sb.notice(&repo, "sess-a", "prompt", "");
    assert!(out.contains("Worker docs-quiet's session ended 10m ago (1 commit ahead: "), "{out}");
    assert!(out.contains("and has not reported."), "{out}");
    assert!(!out.contains("Worker docs-told"), "a lane that reported is no unreported finish: {out}");
    // Its report is (main)'s unread mail: named by sender, never by its words.
    assert!(out.contains("[worktrees] (main) has 1 new message, from docs-told."), "{out}");
    assert!(!out.contains("done: b1"), "{out}");
    assert_eq!(out.lines().count(), 2, "{out}");

    assert_eq!(sb.notice(&repo, "sess-a", "prompt", ""), "", "once per session");
    assert!(sb.notice(&repo, "sess-b", "prompt", "").contains("docs-quiet"), "another session has not heard");
    // A compacted context lost what it was told: SessionStart says it again.
    assert_eq!(sb.notice(&repo, "sess-a", "session", "startup"), "", "a plain start does not repeat");
    assert!(sb.notice(&repo, "sess-a", "session", "compact").contains("docs-quiet"));
    // The lane's own place is not told about itself.
    assert_eq!(sb.notice(&quiet, "sess-q", "prompt", ""), "");
}

#[test]
fn a_lane_still_working_is_no_finish_and_a_late_report_ends_the_notice() {
    let sb = Sandbox::new("busy");
    let repo = repo(&sb);
    let busy = lane(&sb, &repo, "docs-busy");
    let t = now();
    transcript(&sb, &busy, t - 900, t - 600);
    probe(&sb, &busy, "busy");
    assert_eq!(sb.notice(&repo, "s1", "prompt", ""), "", "mid-turn is not a finish");
    probe(&sb, &busy, "idle");
    assert!(sb.notice(&repo, "s1", "prompt", "").contains("Worker docs-busy went idle"));
    // It reports afterwards: a new session hears of the report, not a finish.
    worktrees_core::messages::post(&repo.join(".git/worktrees-messages"), "docs-busy", "(main)", "done", None, None, t * 1000).unwrap();
    let s2 = sb.notice(&repo, "s2", "prompt", "");
    assert_eq!(s2, "[worktrees] (main) has 1 new message, from docs-busy. Read it with the worktrees messages tool.\n");
}

/// The bug of 2026-12-13 (filed on 0.60.0): a Codex lane reported to (main),
/// and (main)'s Claude heard nothing — no finish (the lane DID report) and no
/// mail note. Now its next prompt names the report, once per session, the
/// message stays unread for `messages`, and once read it is said no more.
#[test]
fn a_lanes_report_reaches_main_at_its_next_prompt_and_stays_unread() {
    let sb = Sandbox::new("report");
    let repo = repo(&sb);
    let codex = lane(&sb, &repo, "feat-codex");
    let log = repo.join(".git/worktrees-messages");
    let m = worktrees_core::messages::post(&log, "feat-codex", "(main)", "SECRET-WORDS: done at abc123", None, None, now() * 1000).unwrap();

    let out = sb.notice(&repo, "sess-a", "prompt", "");
    assert_eq!(out, "[worktrees] (main) has 1 new message, from feat-codex. Read it with the worktrees messages tool.\n");
    assert_eq!(sb.notice(&repo, "sess-a", "prompt", ""), "", "once per session");
    assert!(sb.notice(&repo, "sess-a", "session", "startup").is_empty(), "a plain start does not repeat");
    assert!(sb.notice(&repo, "sess-b", "session", "startup").contains("from feat-codex"), "a new session hears at its start");
    assert!(sb.notice(&repo, "sess-a", "session", "clear").contains("from feat-codex"), "a cleared context is told again");
    assert_eq!(sb.notice(&codex, "sess-c", "prompt", ""), "", "the sender is not told of its own report");
    // The hook marked nothing read; `messages` (an ack) does, and then it is over.
    let unread = worktrees_core::messages::unread(&log, "(main)", None, now() * 1000);
    assert_eq!(unread.len(), 1, "the hook never marks a message read");
    worktrees_core::messages::ack(&log, "(main)", std::slice::from_ref(&m.id)).unwrap();
    assert_eq!(sb.notice(&repo, "sess-d", "prompt", ""), "", "read mail is not news");
}

#[test]
fn it_prints_nothing_and_exits_0_outside_a_project_or_on_garbage() {
    let sb = Sandbox::new("none");
    let elsewhere = sb.dir.join("not-a-repo");
    std::fs::create_dir_all(&elsewhere).unwrap();
    assert_eq!(sb.notice(&elsewhere, "s", "prompt", ""), "");
    let out = sb.cmd(bin()).args(["agent-hook", "lane-notice", "prompt"]).current_dir(&elsewhere).stdin(Stdio::null()).output().unwrap();
    assert!(out.status.success() && out.stdout.is_empty());
}

/// The auto-clean beta's report reaches (main)'s Claude at its next prompt,
/// once per session, and only (main)'s; a place's report beside it is counted,
/// never quoted.
#[test]
fn an_auto_clean_report_reaches_main_once_per_session() {
    let sb = Sandbox::new("clean");
    let repo = repo(&sb);
    let other = lane(&sb, &repo, "docs-other");
    let log = repo.join(".git/worktrees-messages");
    let t = now() * 1000;
    worktrees_core::messages::post(&log, worktrees_core::autoclean::SENDER, "(main)", "Auto-clean (beta) cleaned up lane docs-x: PR #7 merged.", None, None, t).unwrap();
    worktrees_core::messages::post(&log, "docs-other", "(main)", "a lane's own report", None, None, t + 1).unwrap();

    let out = sb.notice(&repo, "sess-a", "prompt", "");
    assert!(out.contains("[worktrees] Auto-clean (beta) cleaned up lane docs-x: PR #7 merged."), "{out}");
    assert!(out.contains("from \"worktrees auto-clean\""), "{out}");
    // A place's report is counted beside it, never said in its own words.
    assert!(!out.contains("a lane's own report"), "{out}");
    assert!(out.contains("[worktrees] (main) has 1 new message, from docs-other."), "{out}");
    assert_eq!(out.lines().count(), 2, "{out}");
    assert_eq!(sb.notice(&repo, "sess-a", "prompt", ""), "", "once per session");
    assert!(sb.notice(&repo, "sess-b", "prompt", "").contains("docs-x"), "another session has not heard");
    assert!(sb.notice(&repo, "sess-a", "session", "compact").contains("docs-x"), "a compacted context is told again");
    assert_eq!(sb.notice(&other, "sess-o", "prompt", ""), "", "a lane is not told (main)'s mail");
}

/// One Codex rollout in the sandbox's `~/.codex/sessions`, the 0.174.0 shape
/// (`codex-rollout/0.174.0`): its `session_meta` for `cwd` (`meta` adds
/// fields: a sub-agent's `parent_thread_id`), then `events`, each an
/// `event_msg` payload stamped at its time.
fn rollout(sb: &Sandbox, cwd: &Path, start: i64, id: &str, meta: serde_json::Value, events: &[(i64, serde_json::Value)]) {
    let stamp = iso(start);
    let day = sb.home().join(".codex/sessions").join(&stamp[0..4]).join(&stamp[5..7]).join(&stamp[8..10]);
    std::fs::create_dir_all(&day).unwrap();
    let mut payload = serde_json::json!({"id": id, "timestamp": stamp, "cwd": cwd, "originator": "codex-tui", "cli_version": "0.174.0", "source": "cli"});
    for (k, v) in meta.as_object().unwrap() {
        payload[k] = v.clone();
    }
    let mut lines = vec![serde_json::json!({"timestamp": stamp, "type": "session_meta", "payload": payload}).to_string()];
    lines.extend(events.iter().map(|(at, p)| serde_json::json!({"timestamp": iso(*at), "type": "event_msg", "payload": p}).to_string()));
    let name = format!("rollout-{}-{id}.jsonl", stamp.replace(':', "-").trim_end_matches(".000Z"));
    std::fs::write(day.join(name), lines.join("\n") + "\n").unwrap();
}

fn started(at: i64) -> (i64, serde_json::Value) {
    (at, serde_json::json!({"type": "task_started", "turn_id": "t1", "started_at": at}))
}

fn completed(at: i64) -> (i64, serde_json::Value) {
    (at, serde_json::json!({"type": "task_complete", "turn_id": "t1", "last_agent_message": null, "completed_at": at}))
}

/// The bug of 2026-12-15: a Codex lane whose agent EXITED had no finish at
/// all, because the live reader sees only a running program, so neither the
/// hook nor `place_status` said it ended. Its own rollout says so now — the
/// lane's thread, never the auto-review guardian's that shares its folder and
/// starts later.
#[test]
fn an_exited_codex_lane_is_a_finish_from_its_own_rollout() {
    let sb = Sandbox::new("codex-gone");
    let repo = repo(&sb);
    let gone = lane(&sb, &repo, "feat-codex-gone");
    let told = lane(&sb, &repo, "feat-codex-told");
    let t = now();
    rollout(&sb, &gone, t - 900, "01a24dd4-eda4-70b2-84bb-f8a2261c2931", serde_json::json!({}), &[started(t - 900), completed(t - 600)]);
    // The guardian: same folder, later, still "running" — never the lane's.
    rollout(
        &sb,
        &gone,
        t - 550,
        "01a24dd4-eda4-70b2-84bb-f8a2261c2932",
        serde_json::json!({"parent_thread_id": "01a24dd4-eda4-70b2-84bb-f8a2261c2931", "source": {"subagent": "guardian"}}),
        &[started(t - 550)],
    );
    rollout(&sb, &told, t - 900, "01a24dd4-eda4-70b2-84bb-f8a2261c2933", serde_json::json!({}), &[started(t - 900), completed(t - 600)]);
    worktrees_core::messages::post(&repo.join(".git/worktrees-messages"), "feat-codex-told", "(main)", "done", None, None, (t - 650) * 1000).unwrap();

    let out = sb.notice(&repo, "sess-a", "prompt", "");
    assert!(out.contains("Worker feat-codex-gone's session ended 10m ago (1 commit ahead: "), "{out}");
    assert!(!out.contains("Worker feat-codex-told"), "it reported: {out}");
}

/// An exited Codex lane whose last turn FAILED says so in Codex's words; one
/// killed mid-turn (its rollout ends on `task_started`: a kill writes no
/// `turn_aborted`) ended; one the person interrupted is no finish.
#[test]
fn an_exited_codex_lane_that_failed_or_was_killed_says_so() {
    let sb = Sandbox::new("codex-fail");
    let repo = repo(&sb);
    let failed = lane(&sb, &repo, "feat-codex-failed");
    let killed = lane(&sb, &repo, "feat-codex-killed");
    let aborted = lane(&sb, &repo, "feat-codex-esc");
    let t = now();
    let refused = serde_json::json!({"type": "task_complete", "turn_id": "t1", "last_agent_message": null, "completed_at": t - 600,
        "error": {"message": "The 'astra' model is not supported when using Codex with a ChatGPT account.", "codex_error_info": "model_not_found"}});
    rollout(&sb, &failed, t - 900, "01a24dd4-eda4-70b2-84bb-f8a2261c2941", serde_json::json!({}), &[started(t - 900), (t - 600, refused)]);
    rollout(&sb, &killed, t - 900, "01a24dd4-eda4-70b2-84bb-f8a2261c2942", serde_json::json!({}), &[started(t - 900), completed(t - 800), started(t - 720)]);
    rollout(&sb, &aborted, t - 900, "01a24dd4-eda4-70b2-84bb-f8a2261c2943", serde_json::json!({}), &[started(t - 900), (t - 600, serde_json::json!({"type": "turn_aborted", "turn_id": "t1"}))]);

    let out = sb.notice(&repo, "sess-a", "prompt", "");
    assert!(
        out.contains("Worker feat-codex-failed did not start 10m ago (1 commit ahead: ") && out.contains("Codex stopped with an error: The 'astra' model is not supported"),
        "{out}"
    );
    assert!(out.contains("Worker feat-codex-killed's session ended 12m ago"), "{out}");
    assert!(!out.contains("feat-codex-esc"), "an interrupted turn is no finish: {out}");
}

/// pi and kimi lanes whose agent exited are read from their own logs, in the
/// shapes their fixtures pin (`pi-session/restart`, `kimi-wire/2.2.0`).
#[test]
fn an_exited_pi_or_kimi_lane_is_a_finish_from_its_own_log() {
    let sb = Sandbox::new("pi-kimi-gone");
    let repo = repo(&sb);
    let pi = lane(&sb, &repo, "feat-pi-gone");
    let kimi = lane(&sb, &repo, "feat-kimi-gone");
    // Both count only a session created no earlier than the place's folder
    // (a removed place's sessions are not a new one's), and the folders were
    // made just now: the turns are stamped a second on.
    let t = now() + 1;
    // pi: `<agent dir>/sessions/--<cwd with / as ->--/<ts>_<id>.jsonl`.
    let mangled: String = pi.to_string_lossy().trim_start_matches('/').chars().map(|c| if c == '/' { '-' } else { c }).collect();
    let dir = sb.home().join(".pi/agent/sessions").join(format!("--{mangled}--"));
    std::fs::create_dir_all(&dir).unwrap();
    let lines = [
        serde_json::json!({"type": "session", "version": 3, "id": "01a0efd0-474f-7028-bbf8-2f7684397b16", "timestamp": iso(t), "cwd": pi}),
        serde_json::json!({"type": "message", "id": "b86eb3f5", "parentId": null, "timestamp": iso(t), "message": {"role": "user"}}),
        serde_json::json!({"type": "message", "id": "22c484a6", "parentId": "b86eb3f5", "timestamp": iso(t), "message": {"role": "assistant", "stopReason": "stop"}}),
    ];
    let body: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    std::fs::write(dir.join(format!("{}_01a0efd0-474f-7028-bbf8-2f7684397b16.jsonl", iso(t).replace(':', "-"))), body.join("\n") + "\n").unwrap();
    // kimi: `<home>/sessions/wd_<folder>_<x>/<session>/state.json` + its wire log.
    let session = sb.home().join(".kimi-code/sessions/wd_feat-kimi-gone_1/session_0f8b1a52-3c1e-4c55-8a39-6e3e8d2b9f00");
    std::fs::create_dir_all(session.join("agents/main")).unwrap();
    let state = serde_json::json!({"id": "session_0f8b1a52-3c1e-4c55-8a39-6e3e8d2b9f00", "cwd": kimi, "createdAt": t * 1000, "updatedAt": t * 1000});
    std::fs::write(session.join("state.json"), state.to_string()).unwrap();
    let wire = [
        serde_json::json!({"type": "metadata", "protocol_version": "1.5", "created_at": t * 1000}),
        serde_json::json!({"type": "turn.prompt", "agentId": "main", "input": [{"type": "text", "text": "Read .planning/brief.md and begin."}], "origin": {"kind": "user"}, "turnId": 0, "time": t * 1000}),
        serde_json::json!({"type": "turn.ended", "agentId": "main", "turnId": 0, "reason": "completed", "durationMs": 1000, "time": t * 1000}),
    ];
    let body: Vec<String> = wire.iter().map(|l| l.to_string()).collect();
    std::fs::write(session.join("agents/main/wire.jsonl"), body.join("\n") + "\n").unwrap();

    let out = sb.notice(&repo, "sess-a", "prompt", "");
    for l in ["feat-pi-gone", "feat-kimi-gone"] {
        assert!(out.lines().any(|x| x.starts_with(&format!("Worker {l}'s session ended ")) && x.contains("and has not reported.")), "{l}: {out}");
    }
}
