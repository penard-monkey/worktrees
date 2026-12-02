//! Which Claude conversation of a place a reopen resumes by name.
//!
//! A worktrees-launched Claude is started `--name <session>` (the place's
//! tmux session, `audiorb-(main)`), and Claude records that name in the
//! conversation's transcript, `~/.claude/projects/<mangled cwd>/<uuid>.jsonl`:
//! `{"type":"custom-title","customTitle":"…"}` and `{"type":"agent-name",
//! "agentName":"…"}`, at the head of every start of it (measured on 2.1.332).
//! A rename in the picker (Ctrl+R) APPENDS a newer `custom-title` and leaves
//! `agent-name` alone, so the last `custom-title` is the name and `agent-name`
//! only the fallback. [`named_resume_id`] picks the conversation to resume
//! with `--resume <uuid>`, so the picker never shows.

use std::path::Path;

/// The conversation to resume for the place at `cwd` whose recorded name is
/// exactly `name`, as its UUID: NONE when no place conversation carries it.
///
/// Only a place agent counts, as `ClaudeProbe::represents_place_agent` has it
/// (no `sdk-cli`/`sdk-py` child), only one recorded in EXACTLY `cwd` (two
/// folders can mangle to one project dir), and of several the newest by the
/// timestamps INSIDE the transcripts — a file's mtime is Claude's bookkeeping
/// (`watch::transcript_epoch`). The timestamps are one fixed-width UTC
/// format, so they compare as text.
pub fn named_resume_id(claude_root: &Path, cwd: &str, name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let dir = crate::project::claude_dir_in(claude_root, cwd);
    let physical = std::fs::canonicalize(cwd).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| cwd.to_string());
    let mut best: Option<(String, String)> = None;
    for entry in std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok()) {
        let path = entry.path();
        let Some(id) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".jsonl")) else { continue };
        // Only a UUID may reach argv.
        if !crate::codex::is_uuid(id) {
            continue;
        }
        let Some(t) = read_transcript(&path) else { continue };
        if !t.cli || t.title.as_deref() != Some(name) || !t.cwd.as_deref().is_some_and(|c| c == cwd || c == physical) {
            continue;
        }
        if best.as_ref().is_none_or(|(ts, _)| t.last > *ts) {
            best = Some((t.last, id.to_string()));
        }
    }
    best.map(|(_, id)| id)
}

/// What the head and tail of one transcript say.
struct Seen {
    /// Not an SDK child (`entrypoint` `cli`, or none: older Claude).
    cli: bool,
    /// The conversation's name: its last `custom-title`, else its last `agent-name`.
    title: Option<String>,
    /// The folder the first entry that records one was written in.
    cwd: Option<String>,
    /// The newest `timestamp` seen, `""` for none.
    last: String,
}

/// The first and last of a transcript, which can be tens of MB: the head
/// holds the titles of its first start and its first `cwd`/`entrypoint`, the
/// tail the newest entries and any later rename.
const HEAD_BYTES: u64 = 64 * 1024;
const TAIL_BYTES: u64 = 1024 * 1024;

fn read_transcript(path: &Path) -> Option<Seen> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = vec![0u8; len.min(HEAD_BYTES) as usize];
    f.read_exact(&mut head).ok()?;
    let mut tail = Vec::new();
    if len > HEAD_BYTES {
        let from = len.saturating_sub(TAIL_BYTES).max(HEAD_BYTES);
        f.seek(SeekFrom::Start(from)).ok()?;
        f.read_to_end(&mut tail).ok()?;
        // A cut line is no line.
        if from > HEAD_BYTES {
            if let Some(nl) = tail.iter().position(|&b| b == b'\n') {
                tail.drain(..=nl);
            }
        }
    }
    let (mut custom, mut agent) = (None, None);
    let (mut cwd, mut cli, mut last) = (None, None, String::new());
    let mut first = true;
    for chunk in [&head, &tail] {
        let text = String::from_utf8_lossy(chunk);
        let mut lines: Vec<&str> = text.lines().collect();
        // The head's last line may be cut by the window.
        if first && len > HEAD_BYTES && !lines.is_empty() {
            lines.pop();
        }
        first = false;
        for line in lines {
            if line.len() > 64 * 1024 && !line.starts_with("{\"type\":\"custom-title\"") {
                // A huge entry (a tool result, an api blob): its `timestamp`
                // is near its end, which is not worth parsing here.
                continue;
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            match v.get("type").and_then(|t| t.as_str()) {
                Some("custom-title") => custom = v.get("customTitle").and_then(|t| t.as_str()).map(str::to_string).or(custom),
                Some("agent-name") => agent = v.get("agentName").and_then(|t| t.as_str()).map(str::to_string).or(agent),
                _ => {}
            }
            if cwd.is_none() {
                cwd = v.get("cwd").and_then(|c| c.as_str()).map(str::to_string);
                if cwd.is_some() {
                    cli = Some(v.get("entrypoint").and_then(|e| e.as_str()).is_none_or(|e| e == "cli"));
                }
            }
            if let Some(ts) = v.get("timestamp").and_then(|t| t.as_str()) {
                if ts > last.as_str() {
                    last = ts.to_string();
                }
            }
        }
    }
    // A transcript that never recorded a folder is no place's.
    Some(Seen { cli: cli?, title: custom.or(agent), cwd, last })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wt-cname-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A transcript: its head (title entries) and a user entry in `cwd` at
    /// `ts`, the way 2.1.332 writes one.
    fn transcript(root: &Path, folder: &str, id: &str, name: &str, cwd: &str, entrypoint: &str, ts: &str, extra: &str) {
        let d = root.join("projects").join(folder);
        std::fs::create_dir_all(&d).unwrap();
        let body = format!(
            "{{\"type\":\"custom-title\",\"customTitle\":\"{name}\",\"sessionId\":\"{id}\"}}\n\
             {{\"type\":\"agent-name\",\"agentName\":\"{name}\",\"sessionId\":\"{id}\"}}\n\
             {{\"type\":\"user\",\"cwd\":\"{cwd}\",\"entrypoint\":\"{entrypoint}\",\"timestamp\":\"{ts}\",\"sessionId\":\"{id}\"}}\n{extra}"
        );
        std::fs::write(d.join(format!("{id}.jsonl")), body).unwrap();
    }

    const A: &str = "11111111-1111-4111-8111-111111111111";
    const B: &str = "22222222-2222-4222-8222-222222222222";
    const C: &str = "33333333-3333-4333-8333-333333333333";
    const D: &str = "44444444-4444-4444-8444-444444444444";
    const CWD: &str = "/repo/.worktrees/a";
    const FOLDER: &str = "-repo--worktrees-a";

    /// Two conversations of one name: the one whose CONTENT is newer, whatever
    /// the files' mtimes say.
    #[test]
    fn the_newest_same_named_conversation_wins_by_its_timestamps() {
        let r = dir("newest");
        transcript(&r, FOLDER, A, "wt-a", CWD, "cli", "2026-11-30T10:00:00.000Z", "");
        transcript(&r, FOLDER, B, "wt-a", CWD, "cli", "2026-11-30T09:00:00.000Z", "");
        // B is touched last: its mtime is the newer, its content is not.
        std::fs::write(r.join("projects").join(FOLDER).join(format!("{B}.jsonl")), std::fs::read(r.join("projects").join(FOLDER).join(format!("{B}.jsonl"))).unwrap()).unwrap();
        assert_eq!(named_resume_id(&r, CWD, "wt-a").as_deref(), Some(A));
    }

    #[test]
    fn another_name_is_not_resumed() {
        let r = dir("other");
        transcript(&r, FOLDER, A, "wt-b", CWD, "cli", "2026-11-30T10:00:00.000Z", "");
        assert_eq!(named_resume_id(&r, CWD, "wt-a"), None);
        assert_eq!(named_resume_id(&r, CWD, "wt-"), None, "the name is matched whole");
        assert_eq!(named_resume_id(&r, "/repo/.worktrees/none", "wt-b"), None);
    }

    /// A rename appends a newer `custom-title`; `agent-name` keeps the old
    /// one. The conversation is the renamed one's, not the launch's.
    #[test]
    fn a_rename_in_the_picker_changes_the_name() {
        let r = dir("rename");
        transcript(&r, FOLDER, A, "wt-a", CWD, "cli", "2026-11-30T10:00:00.000Z", "{\"type\":\"custom-title\",\"customTitle\":\"mine\",\"sessionId\":\"x\"}\n");
        assert_eq!(named_resume_id(&r, CWD, "wt-a"), None);
        assert_eq!(named_resume_id(&r, CWD, "mine").as_deref(), Some(A));
    }

    /// `a/b` and `a-b` mangle to one folder: the recorded cwd is the proof.
    #[test]
    fn a_colliding_folder_name_is_another_place() {
        let r = dir("collide");
        transcript(&r, FOLDER, A, "wt-a", "/repo-/worktrees/a", "cli", "2026-11-30T10:00:00.000Z", "");
        assert_eq!(named_resume_id(&r, CWD, "wt-a"), None);
        transcript(&r, FOLDER, B, "wt-a", CWD, "cli", "2026-11-30T08:00:00.000Z", "");
        assert_eq!(named_resume_id(&r, CWD, "wt-a").as_deref(), Some(B), "the older one that IS this place's");
    }

    /// Claude's SDK children (`claude -p`, the Python SDK) are no place agent.
    #[test]
    fn an_sdk_child_is_never_resumed() {
        let r = dir("sdk");
        transcript(&r, FOLDER, A, "wt-a", CWD, "sdk-cli", "2026-11-30T10:00:00.000Z", "");
        transcript(&r, FOLDER, B, "wt-a", CWD, "sdk-py", "2026-11-30T11:00:00.000Z", "");
        assert_eq!(named_resume_id(&r, CWD, "wt-a"), None);
        transcript(&r, FOLDER, C, "wt-a", CWD, "cli", "2026-11-30T07:00:00.000Z", "");
        assert_eq!(named_resume_id(&r, CWD, "wt-a").as_deref(), Some(C));
    }

    /// Only a UUID becomes argv, and a transcript with no title has no name.
    #[test]
    fn only_uuid_named_transcripts_with_a_title_count() {
        let r = dir("uuid");
        transcript(&r, FOLDER, "not-a-uuid", "wt-a", CWD, "cli", "2026-11-30T10:00:00.000Z", "");
        let d = r.join("projects").join(FOLDER);
        std::fs::write(d.join(format!("{D}.jsonl")), format!("{{\"type\":\"user\",\"cwd\":\"{CWD}\",\"timestamp\":\"2026-11-30T10:00:00.000Z\"}}\n")).unwrap();
        assert_eq!(named_resume_id(&r, CWD, "wt-a"), None);
    }
}
