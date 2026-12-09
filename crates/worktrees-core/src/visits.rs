//! The visit log: where the person was in the app, and for how long — the
//! "what was I working on" half of "Where you left off" (`recap`).
//!
//! An append-only file of EVENTS, one JSON object per line, so a later
//! timeline can grow from it (ROADMAP): `{"at", "until", "kind": "visit",
//! "target": {...}}`. `at` and `until` are serve's own clock (epoch seconds):
//! the client says only how long it has been there (`dwell`), never a time.
//! A stay is reported more than once (after a short dwell, then every few
//! minutes, then on leaving), each a new line with the same `at` and a later
//! `until`; a reader merges them ([`spans`]).
//!
//! Written only by serve, through the console-only `note_visit` row — never
//! by an agent, never into `ui-state.json` (the app's whole blob). Appended
//! with `O_APPEND | O_NOFOLLOW` (a link at the path is refused, not
//! followed), mode `0600`; compacted, when it grows past [`COMPACT_BYTES`],
//! by [`fsx::write_atomic`](crate::fsx::write_atomic) to the events of the
//! last [`KEEP_SECS`].
//!
//! Holds addresses and times only: no text the person typed.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file's name in the engine's config directory.
pub const FILE: &str = "left-off-visits.jsonl";
/// How long events are kept through a compaction: the recap reads the 24 h
/// before the person left, and they may have been away for days.
pub const KEEP_SECS: i64 = 14 * 86_400;
/// A compaction runs when an append finds the file larger than this.
pub const COMPACT_BYTES: u64 = 1024 * 1024;
/// The longest stay one report may claim: a client clock gone wrong cannot
/// stretch a visit back over days.
pub const DWELL_MAX: i64 = 12 * 3600;

/// What the person was in. The address a click goes back to.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Target {
    /// A place: its project's main root and its slug.
    Place { repo: String, slug: String },
    /// A workspace chat: the workspace's id and the chat's.
    Chat { workspace: String, conv: String },
    /// An idea conversation: the idea's id and the conversation's.
    Idea { idea: String, conv: String },
}

impl Target {
    /// Every field a short, single-line string: what the row accepts.
    pub fn check(&self) -> Result<(), String> {
        let fields: [&str; 2] = match self {
            Target::Place { repo, slug } => [repo, slug],
            Target::Chat { workspace, conv } => [workspace, conv],
            Target::Idea { idea, conv } => [idea, conv],
        };
        if fields.iter().any(|f| f.is_empty() || f.len() > 1024 || f.chars().any(char::is_control)) {
            return Err("a visit's target names an empty, overlong or multi-line field".to_string());
        }
        Ok(())
    }
}

/// One line of the log.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: i64,
    pub until: i64,
    /// `visit`: the only kind so far. Lines of a kind this build does not know
    /// are skipped by [`read_at`], never an error.
    pub kind: String,
    pub target: Target,
}

/// The log's path in `config_dir`.
pub fn path_in(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE)
}

/// Record that the person has been in `target` for `dwell` seconds, up to
/// `now`. Compacts first when the file has grown past [`COMPACT_BYTES`].
pub fn append_at(path: &Path, target: &Target, dwell: i64, now: i64) -> io::Result<()> {
    target.check().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.len() > COMPACT_BYTES) {
        compact_at(path, now)?;
    }
    let e = Event { at: now - dwell.clamp(0, DWELL_MAX), until: now, kind: "visit".to_string(), target: target.clone() };
    let mut line = serde_json::to_vec(&e).map_err(io::Error::other)?;
    line.push(b'\n');
    let mut f = open_append(path)?;
    // A torn last line (a write cut short) would swallow this one: start
    // on a fresh line.
    if !ends_in_newline(&f)? {
        line.insert(0, b'\n');
    }
    // One write of one short line: O_APPEND places it whole at the end.
    f.write_all(&line)
}

fn ends_in_newline(f: &std::fs::File) -> io::Result<bool> {
    use std::os::unix::fs::FileExt;
    let len = f.metadata()?.len();
    if len == 0 {
        return Ok(true);
    }
    let mut b = [0u8; 1];
    f.read_exact_at(&mut b, len - 1)?;
    Ok(b[0] == b'\n')
}

fn open_append(path: &Path) -> io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
}

/// Keep the events whose `until` is within [`KEEP_SECS`] of `now`, through a
/// fresh file renamed over the old one.
pub fn compact_at(path: &Path, now: i64) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let kept: Vec<u8> = read_at(path)
        .into_iter()
        .filter(|e| e.until >= now - KEEP_SECS)
        .flat_map(|e| {
            let mut l = serde_json::to_vec(&e).unwrap_or_default();
            l.push(b'\n');
            l
        })
        .collect();
    crate::fsx::write_atomic(path, &kept, Some(std::fs::Permissions::from_mode(0o600)))
}

/// Every event in the log, oldest first. A missing file, a link at the path,
/// and a line that does not parse (a torn write, a kind from a later build)
/// give nothing, never an error: the recap then leans on its other witness,
/// the person's own prompts.
pub fn read_at(path: &Path) -> Vec<Event> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let Ok(mut f) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC).open(path) else {
        return Vec::new();
    };
    let mut s = String::new();
    if f.read_to_string(&mut s).is_err() {
        return Vec::new();
    }
    s.lines().filter_map(|l| serde_json::from_str::<Event>(l).ok()).filter(|e| e.kind == "visit" && e.until >= e.at).collect()
}

/// The newest moment each target was visited inside `[from, to]`: a stay
/// that began before `to` counts up to `to`, never after it.
pub fn last_in(events: &[Event], from: i64, to: i64) -> Vec<(Target, i64)> {
    let mut best: std::collections::BTreeMap<&Target, i64> = Default::default();
    for e in events.iter().filter(|e| e.until >= from && e.at <= to) {
        let t = e.until.min(to);
        let b = best.entry(&e.target).or_insert(t);
        *b = (*b).max(t);
    }
    best.into_iter().map(|(t, at)| (t.clone(), at)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-visits-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join(FILE)
    }

    fn place(slug: &str) -> Target {
        Target::Place { repo: "/r".into(), slug: slug.into() }
    }

    #[test]
    fn a_stay_reported_three_times_is_one_visit_ending_at_its_last_report() {
        let p = tmp("stay");
        append_at(&p, &place("a"), 15, 1_000).unwrap();
        append_at(&p, &place("a"), 315, 1_300).unwrap();
        append_at(&p, &place("b"), 20, 1_400).unwrap();
        let ev = read_at(&p);
        assert_eq!(ev.len(), 3, "append-only: every report is its own line");
        assert_eq!(ev[0], Event { at: 985, until: 1_000, kind: "visit".into(), target: place("a") });
        let last = last_in(&ev, 0, 2_000);
        assert_eq!(last, vec![(place("a"), 1_300), (place("b"), 1_400)]);
        // A window ending mid-stay counts the stay up to its end, not after.
        assert_eq!(last_in(&ev, 0, 1_200), vec![(place("a"), 1_200)]);
        // A window that starts after a stay ended does not see it.
        assert_eq!(last_in(&ev, 1_350, 2_000), vec![(place("b"), 1_400)]);
    }

    #[test]
    fn the_file_is_the_persons_alone_and_a_link_is_never_followed() {
        use std::os::unix::fs::PermissionsExt;
        let p = tmp("mode");
        append_at(&p, &place("a"), 15, 1_000).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let q = tmp("link");
        let target = q.with_file_name("elsewhere");
        std::fs::write(&target, b"").unwrap();
        std::os::unix::fs::symlink(&target, &q).unwrap();
        assert!(append_at(&q, &place("a"), 15, 1_000).is_err(), "a link at the path is refused");
        assert_eq!(std::fs::read(&target).unwrap(), b"", "and nothing was written through it");
        assert!(read_at(&q).is_empty());
    }

    #[test]
    fn a_clock_gone_wrong_cannot_stretch_a_stay_and_a_bad_target_is_refused() {
        let p = tmp("clamp");
        append_at(&p, &place("a"), 10 * 86_400, 1_000_000).unwrap();
        assert_eq!(read_at(&p)[0].at, 1_000_000 - DWELL_MAX);
        append_at(&p, &place("b"), -50, 1_000_000).unwrap();
        assert_eq!(read_at(&p)[1].at, 1_000_000);
        assert!(append_at(&p, &place("two\nlines"), 1, 1).is_err());
        assert!(append_at(&p, &Target::Chat { workspace: String::new(), conv: "c".into() }, 1, 1).is_err());
    }

    #[test]
    fn a_torn_or_unknown_line_is_skipped_not_fatal() {
        let p = tmp("torn");
        append_at(&p, &place("a"), 15, 1_000).unwrap();
        let mut f = open_append(&p).unwrap();
        f.write_all(b"{\"at\":1,\"until\":2,\"kind\":\"prompt\",\"target\":{\"kind\":\"place\",\"repo\":\"/r\",\"slug\":\"x\"}}\n{\"at\":5,\"unt").unwrap();
        drop(f);
        append_at(&p, &place("b"), 15, 2_000).unwrap();
        let ev = read_at(&p);
        assert_eq!(ev.iter().map(|e| e.target.clone()).collect::<Vec<_>>(), vec![place("a"), place("b")]);
    }

    #[test]
    fn compaction_keeps_what_the_recap_can_still_ask_for() {
        let p = tmp("compact");
        let now = 10_000_000;
        append_at(&p, &place("old"), 15, now - KEEP_SECS - 10).unwrap();
        append_at(&p, &place("kept"), 15, now - KEEP_SECS + 10).unwrap();
        // Grow past the threshold with lines a compaction drops.
        let pad = format!("{}\n", serde_json::to_string(&Event { at: 1, until: 2, kind: "visit".into(), target: place("pad") }).unwrap());
        std::fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(pad.repeat((COMPACT_BYTES as usize / pad.len()) + 1).as_bytes()).unwrap();
        append_at(&p, &place("new"), 15, now).unwrap();
        let slugs: Vec<_> = read_at(&p).into_iter().map(|e| e.target).collect();
        assert_eq!(slugs, vec![place("kept"), place("new")]);
        assert!(std::fs::metadata(&p).unwrap().len() < 1024);
    }
}
