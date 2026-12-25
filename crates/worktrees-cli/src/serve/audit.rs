//! The audit log (Phase 2 §5.1, R5): `<config_dir>/audit.jsonl`.
//!
//! **Who writes it.** Only this module, through an `Audit` the connection
//! layer owns (`conn::Shared`). It is not in `Ctx`, and `worktrees-api` does
//! not depend on this crate, so no command body can reach it. A record is a
//! fixed set of fields serialized whole by serde: there is no `format!` of a
//! client string into a line, so a name, a path or a command with a newline
//! in it cannot add a line (L1's class, closed by construction). Every
//! `detail` is built HERE from typed values, under keys this file spells.
//!
//! **What it hears.** A request reaches it as dispatch's `Witness` ([`Seen`]),
//! which `dispatch::call_seen` calls with the resolver's verdict. It is handed
//! to dispatch BESIDE the `Call`, never inside it, so the body — which is
//! given the `Call` — still cannot reach it. A refusal is recorded where the
//! host makes it: the resolver, or a device launch's lane cap
//! (`device-lanes`). An admitted row whose capability (the table's own column)
//! is not `read` is recorded once its body is done, naming the caller and the
//! project its objects resolved to; a body that answers `ok: false` (a
//! `CmdResult`, a device launch core would not start unrecorded among them)
//! is recorded `err`, as one that answered `err` is.
//!
//! **The file.** Opened `O_APPEND | O_NOFOLLOW | O_NONBLOCK`, mode 0600 at
//! creation, and refused unless it is a regular file — a FIFO planted at the
//! name would otherwise hang serve's boot in `open(2)`. A file found with
//! another owner or a group/world bit is NOT chmodded: the writer carries on
//! (loopback is the owner's own console) and `healthy()` says no, which is
//! what the remote listener will refuse to start on.
//!
//! **The chain.** Every line carries `prev`, the SHA-256 (hex) of the exact
//! bytes of the line before it, newline excluded, and a `seq` one higher than
//! that line's. The very first line ever is a `checkpoint` with
//! `reason: "genesis"`, `seq: 1` and `prev` = 64 zeros. `verify` recomputes
//! the hash of each line from its bytes as stored — nothing is re-serialized —
//! so an edited, removed or reordered record breaks the chain at the record
//! after it. It cannot stop a same-user process rewriting the whole file, and
//! it does not claim to (§1). Nor can it see an edit to the LAST record, or a
//! cut tail, until something is written after it: the chain protects a record
//! from the moment the next one lands.
//!
//! **Rotation.** At `MAX_FILE` the live file becomes `audit.jsonl.1` (the
//! others shift up; `KEEP` files in all, the live one included), and the new
//! file opens with a `checkpoint` whose `prev` is the old file's final hash,
//! so the chain runs on across files. The checkpoint also carries the security
//! fields of every unrevoked device (§5.1), read from the registry through
//! [`Fleet`], so §5.2 can read from the newest checkpoint onward instead of
//! from a file rotation removed. EVERY file opens with a checkpoint, and the
//! oldest one left on disk is where verification anchors.
//!
//! **Devices** (§5.1). Every `DeviceEvent` the registry fires is a record
//! ([`Audit::hear`], subscribed in `conn::start`): `device` and `pairing`
//! records naming the device in `detail.subject` and a pairing's principal
//! in `detail.for_principal`, never the comparison code, the link or its
//! secret. A refused device key is an auth failure, in the same episodes as
//! a failed handshake. §5.3's alerts are `alert` records, emitted to the host.
//!
//! **A device's budget.** A paired device's request records spend a byte
//! budget of its own across its connections ([`ACTS`], [`REFUSALS`]): past it
//! they are counted into a `budget` episode, a record when it begins and one
//! with the counts when it ends, never dropped. The device and pairing records
//! and the first record of any episode are never charged.
//!
//! **A write that fails** (decided with (main), 2026-10-21; §5 is silent):
//! the console fails OPEN — the request is served, serve.log says so once per
//! episode, and the next write that succeeds is preceded by a `gap` record
//! with the count and the episode's first and last times. A remote device
//! will fail CLOSED on `healthy()`. A write that may have left part of a line
//! is never appended after: the next write rotates first, and the checkpoint
//! names the torn bytes, which is how `verify` tells a torn tail from an edit.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use worktrees_api::log::{info, warn};
use worktrees_api::Host;

use worktrees_core::authz::{Caller, Capability, Device, DeviceId, PrincipalId};

use super::devices::{self, Actor, ConnectRefusal, DeviceEvent, DeviceRegistry, Disabled, DisabledReason, SecurityFields, Subject};
use super::dispatch::{self, Args, Row, Witness};
use super::resolve::{Refusal, RefusalKind, Resolved};

/// The live file, in the config dir; rotated copies are `audit.jsonl.<n>`.
pub const FILE: &str = "audit.jsonl";

/// The size past which the live file is rotated (§5.1).
pub const MAX_FILE: u64 = 5 << 20;

/// How many files are kept, the live one included (§5.1: five, 25 MiB).
pub const KEEP: usize = 5;

/// `prev` of the first record ever written.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The most bytes of one client-supplied identifier (a path, a slug, a
/// session) a record keeps. A 16 MiB path is a legal message; a 16 MiB audit
/// line would be a disk-writing flood.
pub const MAX_IDENT: usize = 1024;

/// An episode of refusals ends after this long with none: the next refusal
/// starts a new one. Floods are aggregated the way `conn.rs`'s `capped` log
/// is, so they cannot become a disk-writing flood.
pub const EPISODE_QUIET: i64 = 60;

/// Failed handshakes in one episode before the host is alerted (§5.3).
pub const AUTH_ALERT_AT: u64 = 20;

/// What ONE paired device may make the log write, in bytes, across all of
/// its connections: a token bucket per budget, a record costing its line.
/// Past it a record is counted into an episode instead of written. Bytes,
/// not records, because rotation counts bytes, and a refusal's size is the
/// caller's to choose: three identifiers of `MAX_IDENT` each make one about
/// 3.3 KB, where a typical record is 370 B.
///
/// What one device flooding flat out can write, per coalescing budget, is the
/// larger of its refill and its episode records, which are always written
/// and debited (one `began` and one `ended` per `EPISODE_QUIET`, about
/// 1.2 KB, so about 20 B/s): 20 B/s for acts and for refusals. Drive-class
/// acts are refused past theirs, so `DRIVE` adds exactly its refill, 40 B/s:
/// about 80 B/s in all, 6.6 MiB a day. The four rotated files, 20 MiB, then
/// last it three days; at 50 records a second (§6's request rate) they
/// lasted 20 minutes, and under 3 with crafted refusals. Sixteen devices at
/// once: about 4.5 hours. Measured
/// (`an_hour_of_flood_from_one_device_writes_its_ceiling`): an hour of 25
/// refusals and 25 acts a second, 180,000 records, wrote 159 KB — the two
/// bursts and 28 B/s — where it had written about 52 MB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Allowance {
    pub burst: f64,
    pub per_sec: f64,
}

/// What a device's grant let through (`call`, `stream`) that is not
/// drive-class: about 110 records at once, then one every 18 s.
pub const ACTS: Allowance = Allowance { burst: 40.0 * 1024.0, per_sec: 20.0 };

/// A device's drive-class acts ([`drive_class`]): instruct, answer, admin,
/// opening a terminal — an instruction file's write is raised to instruct —
/// and `remove_place`, the one remove that can destroy commits. They are
/// NEVER coalesced: one that its budget cannot pay for is refused before it
/// runs (`RefusalKind::AuditBudget`), and told when to try again, so every
/// dangerous act that runs is in the log in full.
///
/// Sized so a phone session never meets it. A drive-class record is 400 to
/// 570 B (measured: an instruction write with a long path and its hash is
/// 567 B, reserved with `RESERVE_SLACK` as about 760 B), so 64 KiB is 85 to
/// 160 of them at once — an agent answered every
/// 30 s for an hour — and 40 B/s is one every 10 to 14 s, four to six a
/// minute, for as long as the device is used. Past that, a device is driving
/// agents faster than a person can read what they asked.
pub const DRIVE: Allowance = Allowance { burst: 64.0 * 1024.0, per_sec: 40.0 };

/// What a drive-class act reserves from `DRIVE` before it runs, beyond its
/// own record rendered then: the fields only its end can fill (the outcome,
/// the time, an attach's id and totals). Each act reserves what ITS record
/// will cost, under the log's lock, so acts in flight together can never
/// pass on bytes another has already reserved; its record, once written, is
/// settled at what it did cost.
const RESERVE_SLACK: f64 = 192.0;

/// What a device can make with nothing granted at all (`refused`): about 40
/// at once, then one every 50 s. A budget of its own, so junk a device needs
/// no capability for cannot spend the one that records what its grant did.
pub const REFUSALS: Allowance = Allowance { burst: 16.0 * 1024.0, per_sec: 8.0 };

/// A device's coalesced episode is written out after this long even while it
/// goes on: a count held in memory longer is a count a crash loses.
pub const EPISODE_SPAN: Duration = Duration::from_secs(600);

/// Keys one coalesced episode's tally keeps; the rest are counted as
/// `other`, so a device cycling through every command cannot make the record
/// that ends the episode large.
const MAX_TALLY: usize = 16;

/// The distinct targets (command, project, object) a coalesced episode of
/// acts names, each part cut to `TARGET_IDENT` bytes; the rest are counted as
/// `other`.
const MAX_TARGETS: usize = 8;
const TARGET_IDENT: usize = 128;

/// Device knocks (`ConnectRefused`) one auth episode alerts for, one per
/// device and reason; past it they are only counted.
const MAX_KNOCK_ALERTS: usize = 64;

/// How long a writer that could not open its file waits before trying again,
/// so a log that stays broken costs one attempt a second, not one a record.
const REOPEN_EVERY: Duration = Duration::from_secs(1);

/// Where a checkpoint reads the devices it carries (§5.1): every unrevoked
/// device's security fields, which §5.2 compares a `devices.json` with
/// instead of reading a file rotation removed — or `None` while serve holds
/// no evidence of its own, before the boot cross-check, when the checkpoint
/// says `null` and vouches for nothing. Called under the log's lock;
/// the registry's [`DeviceRegistry::checkpoint`] takes only its state's read
/// lock, and the registry hands its events to the log after releasing its
/// locks, so the two never wait on each other.
#[derive(Clone)]
pub struct Fleet(Arc<dyn Fn() -> Option<Vec<SecurityFields>> + Send + Sync>);

impl Fleet {
    /// The registry's devices: serve's.
    pub fn of(devices: &Arc<DeviceRegistry>) -> Fleet {
        let d = devices.clone();
        Fleet(Arc::new(move || d.checkpoint()))
    }

    /// No device at all: a log with no registry behind it (the unit tests).
    #[cfg(test)]
    pub fn none() -> Fleet {
        Fleet(Arc::new(|| Some(Vec::new())))
    }
}

// ── who acted ───────────────────────────────────────────────────────────────

/// A record's actor fields (§2.8, §5.1): slice 1's `Caller`, as §5.1 spells
/// it — the principal's id, and the device's: `loopback` for the console
/// (`Device::Console`), a paired device's own id otherwise. Before
/// authentication there is no caller, and both fields are null.
fn actor(c: &Caller) -> (&str, &str) {
    let device = match c.device() {
        Device::Console => "loopback",
        Device::Paired(id) => id.as_str(),
    };
    (c.principal().as_str(), device)
}

/// The actor of a registry change, as a record names it: the console, a
/// paired device, or nobody — serve itself (an expiry, the cross-check, a
/// reload), whose records say so in `detail.by`.
fn by_caller(by: &Actor) -> Option<Caller> {
    match by {
        Actor::Console => Some(Caller::console()),
        Actor::Device { principal, device } => Some(Caller::paired(principal.clone(), device.clone())),
        Actor::Serve => None,
    }
}

/// The stream rows, by what they do to an attach. Opens and closes are
/// records; the traffic in between is NOT — one record per keystroke is what
/// §5.1 rules out — and is totalled into the close.
const STREAM_OPEN: &[&str] = &["term_open", "shell_open"];
/// The opens that are console rows: an idea conversation's and a workspace
/// chat's terminal. Their
/// traffic and their close are the `term_*` rows', tallied the same way.
const CONSOLE_STREAM_OPEN: &[&str] = &["idea_term_open", "workspace_term_open"];
const STREAM_CLOSE: &[&str] = &["term_close", "shell_detach", "close_shell_session"];
const STREAM_TRAFFIC: &[&str] = &["term_write", "shell_write", "term_wheel", "term_resize", "shell_resize"];

/// The argument keys a record names its object from, first match wins, and
/// its project when the resolver resolved none (a refusal, a `new_path`). Read
/// from the arguments the resolver handed on, which hold the CANONICAL values
/// it checked once it admits a row. An allowlist on purpose: only identifiers
/// are read, so a note's text, a file's content, a paste or a clone URL
/// (which can carry a credential) can never reach a record by being the
/// argument somebody forgot.
const PROJECT_KEYS: &[&str] = &["repo", "root", "dir", "location", "parent"];
const OBJECT_KEYS: &[&str] = &["slug", "path", "session", "branch", "name", "id"];

fn audited_object(row: &Row, args: &Args) -> Option<String> {
    // Upload names are display data, including on a resolver refusal.
    let keys = if matches!(row.name, "workspace_attach" | "idea_attach") { &["id"][..] } else { OBJECT_KEYS };
    arg_ident(args, keys)
}

// ── one record ──────────────────────────────────────────────────────────────

/// A record before the writer stamps it. Built only in this file.
struct Record {
    kind: &'static str,
    actor: Option<Caller>,
    conn: Option<u64>,
    peer: Option<String>,
    cmd: Option<&'static str>,
    cap: Option<&'static str>,
    project: Option<String>,
    object: Option<String>,
    outcome: Option<&'static str>,
    ms: Option<u64>,
    detail: Value,
}

impl Record {
    fn new(kind: &'static str, detail: Value) -> Record {
        Record {
            kind,
            actor: None,
            conn: None,
            peer: None,
            cmd: None,
            cap: None,
            project: None,
            object: None,
            outcome: None,
            ms: None,
            detail,
        }
    }
}

/// The line as written: every field in every record, null when it does not
/// apply, so a reader can filter on any of them without guessing which
/// records carry it. Field order is the struct's.
#[derive(Serialize)]
struct Line<'a> {
    seq: u64,
    ts: &'a str,
    pid: u32,
    kind: &'a str,
    principal: Option<&'a str>,
    device: Option<&'a str>,
    conn: Option<u64>,
    peer: Option<&'a str>,
    cmd: Option<&'a str>,
    cap: Option<&'a str>,
    project: Option<&'a str>,
    object: Option<&'a str>,
    outcome: Option<&'a str>,
    ms: Option<u64>,
    detail: &'a Value,
    prev: &'a str,
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn now() -> i64 {
    worktrees_core::sysclock::now_epoch()
}

/// `2026-10-20T14:03:11Z`.
fn rfc3339(epoch: i64) -> String {
    format!("{}Z", worktrees_api::util::fmt_utc(epoch).replacen(' ', "T", 1))
}

/// A client-supplied identifier, cut to `MAX_IDENT` bytes on a character
/// boundary. JSON escaping is serde's, so its content cannot break the line.
fn ident(s: &str) -> String {
    if s.len() <= MAX_IDENT {
        return s.to_string();
    }
    let mut end = MAX_IDENT;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

/// One argument as an identifier: a string, or a number spelled out. Read
/// the way `Args` reads it (as written, then camelCase), and never cloned
/// whole — a `content` of 16 MiB is never in the key list anyway.
fn arg_ident(args: &Args, keys: &[&str]) -> Option<String> {
    for k in keys {
        let v = args.0.get(*k).or_else(|| args.0.get(&dispatch::camel(k)));
        match v {
            Some(Value::String(s)) => return Some(ident(s)),
            Some(Value::Number(n)) => return Some(n.to_string()),
            _ => {}
        }
    }
    None
}

fn arg<'a>(args: &'a Args, key: &str) -> Option<&'a Value> {
    args.0.get(key).or_else(|| args.0.get(&dispatch::camel(key)))
}

/// A lock that a panic elsewhere cannot take down with it. Every request on
/// every connection passes through these locks, and a poisoned one under
/// `lock().unwrap()` would panic each of them in turn — outside the
/// `catch_unwind` that guarantees a reply. The state behind them is counts,
/// a file handle and a hash, each written in one assignment, so what a panic
/// leaves is still coherent enough to carry on from.
fn guard<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ── the files ───────────────────────────────────────────────────────────────

/// Open for append, creating it 0600. `O_NOFOLLOW` refuses a link at the
/// name, `O_NONBLOCK` makes a FIFO there an error instead of a hang, and the
/// `fstat` after it refuses anything that is not a regular file.
fn open_append(path: &Path) -> std::io::Result<File> {
    let f = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !f.metadata()?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    Ok(f)
}

/// The whole of a file, or `None` if there is none; refused unless regular,
/// for `open_append`'s reasons.
fn read_regular(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let f = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path);
    let mut f = match f {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !f.metadata()?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(Some(buf))
}

/// Why the live file is not fit to hold the log, if it is not: §5.1 refuses
/// the remote listener on another owner or a group/world bit, "rather than
/// chmod it silently". Absent is fine — it is created 0600.
fn mode_problem(path: &Path) -> Option<String> {
    let m = std::fs::symlink_metadata(path).ok()?;
    if !m.file_type().is_file() {
        return Some("is not a regular file".into());
    }
    // SAFETY: a plain syscall with no arguments.
    let me = unsafe { libc::geteuid() };
    if m.uid() != me {
        return Some(format!("is owned by uid {}, not {me}", m.uid()));
    }
    if m.mode() & 0o077 != 0 {
        return Some(format!("has mode {:o}, not 600", m.mode() & 0o777));
    }
    None
}

fn rotated_name(n: usize) -> String {
    format!("{FILE}.{n}")
}

// ── the verifier ────────────────────────────────────────────────────────────

/// Where the chain first fails: the file, the 1-based line, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Break {
    pub file: String,
    pub line: usize,
    pub why: &'static str,
}

/// What `verify` found. The head is computed past a break as well, from the
/// lines as they are, because the writer chains on from what is there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    /// Files read, oldest first.
    pub files: Vec<String>,
    pub records: u64,
    /// The `seq` of the oldest record on disk: where the chain is anchored.
    pub first_seq: Option<u64>,
    pub last_seq: u64,
    /// The hash of the last complete line; `None` when there is none.
    pub head: Option<String>,
    /// The first break, if any.
    pub broken: Option<Break>,
    /// Bytes of complete lines in the live file: where the next line starts.
    pub live_size: u64,
    /// Bytes after the live file's last newline: a write in flight, or torn.
    pub live_torn: Option<u64>,
    /// A torn tail at the end of the newest rotated file with no record after
    /// it yet: the next checkpoint must name it.
    pub dangling_torn: Option<u64>,
}

impl Verdict {
    /// The chain's state for the `started` record.
    fn summary(&self) -> Value {
        match &self.broken {
            None => json!({ "ok": true, "records": self.records, "files": self.files.len(), "first_seq": self.first_seq }),
            Some(b) => json!({ "ok": false, "records": self.records, "files": self.files.len(), "break": b }),
        }
    }
}

/// Keep the FIRST break: everything after it follows from it.
fn fail(v: &mut Verdict, file: &str, line: usize, why: &'static str) {
    if v.broken.is_none() {
        v.broken = Some(Break { file: file.to_string(), line, why });
    }
}

/// The fields a check reads from one line. `None` for a line that is not a
/// JSON object with a `u64` `seq`, a string `prev` and a string `kind`.
struct Parsed {
    seq: u64,
    prev: String,
    kind: String,
    reason: Option<String>,
    torn_bytes: Option<u64>,
}

fn parse(line: &[u8]) -> Option<Parsed> {
    let v: Value = serde_json::from_slice(line).ok()?;
    let o = v.as_object()?;
    Some(Parsed {
        seq: o.get("seq")?.as_u64()?,
        prev: o.get("prev")?.as_str()?.to_string(),
        kind: o.get("kind")?.as_str()?.to_string(),
        reason: o.get("detail").and_then(|d| d.get("reason")).and_then(Value::as_str).map(str::to_string),
        torn_bytes: o.get("detail").and_then(|d| d.get("torn_bytes")).and_then(Value::as_u64),
    })
}

/// Check the whole chain in `dir`: every rotated file oldest first, then the
/// live one. Each line's `prev` must be the hash of the line before it and
/// its `seq` one more; every file must open with a checkpoint, and only
/// there; the oldest file present opens with genesis or is the anchor (its
/// predecessor was rotated away); a torn tail at the end of a rotated file
/// must be named, to the byte, by the checkpoint that follows it.
pub fn verify(dir: &Path) -> Verdict {
    let mut v = Verdict::default();
    let mut names: Vec<String> = (1..KEEP)
        .rev()
        .map(rotated_name)
        .filter(|n| std::fs::symlink_metadata(dir.join(n)).is_ok())
        .collect();
    names.push(FILE.to_string());

    let mut prev_hash: Option<String> = None;
    let mut prev_seq: Option<u64> = None;
    let mut pending_torn: Option<u64> = None;

    for name in &names {
        let live = name == FILE;
        let bytes = match read_regular(&dir.join(name)) {
            Ok(Some(b)) => b,
            Ok(None) => continue,
            Err(_) => {
                fail(&mut v, name, 0, "not a readable regular file");
                continue;
            }
        };
        v.files.push(name.clone());
        let mut pieces: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
        let fragment = pieces.pop().unwrap_or_default();
        if pieces.is_empty() && fragment.is_empty() && !live {
            fail(&mut v, name, 0, "an empty rotated file");
        }
        for (i, line) in pieces.iter().enumerate() {
            let n = i + 1;
            let h = sha256_hex(line);
            let Some(p) = parse(line) else {
                fail(&mut v, name, n, "not a record");
                prev_hash = Some(h);
                prev_seq = prev_seq.map(|s| s + 1);
                continue;
            };
            if i == 0 {
                if p.kind != "checkpoint" {
                    fail(&mut v, name, n, "a file that does not open with a checkpoint");
                }
                let torn = p.reason.as_deref() == Some("torn");
                match pending_torn.take() {
                    Some(want) if !(torn && p.torn_bytes == Some(want)) => {
                        fail(&mut v, name, n, "a torn record the next checkpoint does not account for")
                    }
                    None if torn => fail(&mut v, name, n, "a checkpoint names torn bytes that are not there"),
                    _ => {}
                }
                match (&prev_hash, p.reason.as_deref()) {
                    (None, Some("genesis")) => {
                        if p.prev != GENESIS || p.seq != 1 {
                            fail(&mut v, name, n, "a genesis checkpoint that is not the first record");
                        }
                    }
                    // The anchor: what came before it was rotated away.
                    (None, Some("rotated" | "torn" | "resumed")) => {}
                    (None, _) => fail(&mut v, name, n, "a checkpoint with no reason it knows"),
                    (Some(_), Some("genesis")) => fail(&mut v, name, n, "a second genesis"),
                    (Some(_), _) => {}
                }
            } else if p.kind == "checkpoint" {
                fail(&mut v, name, n, "a checkpoint inside a file");
            }
            if let Some(ph) = &prev_hash {
                if &p.prev != ph {
                    fail(&mut v, name, n, "prev is not the hash of the record before it");
                }
                if prev_seq.map(|s| s + 1) != Some(p.seq) {
                    fail(&mut v, name, n, "seq does not follow the record before it");
                }
            }
            if v.first_seq.is_none() {
                v.first_seq = Some(p.seq);
            }
            prev_hash = Some(h);
            prev_seq = Some(p.seq);
            v.records += 1;
        }
        if live {
            v.live_size = (bytes.len() - fragment.len()) as u64;
            if !fragment.is_empty() {
                v.live_torn = Some(fragment.len() as u64);
            }
        } else if !fragment.is_empty() {
            pending_torn = Some(fragment.len() as u64);
        }
    }
    v.dangling_torn = pending_torn;
    v.last_seq = prev_seq.unwrap_or(0);
    v.head = prev_hash;
    v
}

// ── §5.2's evidence ─────────────────────────────────────────────────────────

/// §5.2's evidence, per device: the security fields the chain says it has —
/// the newest checkpoint's list, then every record after it that sets one
/// (`enrolled`, `scope_changed`, `expiry_changed`, `stepup_changed`,
/// `disabled`, `enabled`, `revoked`). Files are read oldest first, so an
/// older checkpoint is replaced by a newer one; a tombstone stays one across
/// checkpoints, which list only unrevoked devices, and a `null` list vouches
/// for nothing new. Read only up to `v`'s first break, and not the record
/// before it either, which an edit there would have changed: nothing past a
/// break is evidence. A record about a device names it, and its principal,
/// in `detail.subject`, and one that names a device the chain does not
/// already hold sets nothing.
pub fn evidence(dir: &Path, v: &Verdict) -> HashMap<DeviceId, SecurityFields> {
    let mut ev = HashMap::new();
    let names = (1..KEEP).rev().map(rotated_name).filter(|n| std::fs::symlink_metadata(dir.join(n)).is_ok()).chain([FILE.to_string()]);
    for name in names {
        // The 1-based line the chain first fails at in this file; 0 for the
        // file itself.
        let stop = v.broken.as_ref().filter(|b| b.file == name).map(|b| b.line);
        let Ok(Some(bytes)) = read_regular(&dir.join(&name)) else {
            if stop.is_some() {
                return ev;
            }
            continue;
        };
        let mut lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
        lines.pop();
        for (i, line) in lines.iter().enumerate() {
            if stop.is_some_and(|n| i + 2 >= n) {
                return ev;
            }
            if let Ok(r) = serde_json::from_slice::<Value>(line) {
                apply_evidence(&mut ev, &r);
            }
        }
        if stop.is_some() {
            return ev;
        }
    }
    ev
}

/// `v` as a `T`, if it is one.
fn parse_as<T: serde::de::DeserializeOwned>(v: &Value) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}

/// One record's part in [`evidence`].
fn apply_evidence(ev: &mut HashMap<DeviceId, SecurityFields>, r: &Value) {
    let d = &r["detail"];
    match r["kind"].as_str() {
        Some("checkpoint") => {
            let Some(list) = parse_as::<Vec<SecurityFields>>(&d["devices"]) else { return };
            ev.retain(|id, f| f.revoked_at.is_some() && !list.iter().any(|x| &x.device == id));
            ev.extend(list.into_iter().map(|f| (f.device.clone(), f)));
        }
        Some("device") => {
            if d["event"] == "enrolled" {
                if let Some(f) = parse_as::<SecurityFields>(&d["fields"]) {
                    ev.insert(f.device.clone(), f);
                }
                return;
            }
            let (Some(p), Some(id)) = (d["subject"]["principal"].as_str(), d["subject"]["device"].as_str()) else { return };
            let Some(f) = ev.get_mut(&DeviceId::new(id)).filter(|f| f.principal.as_str() == p) else { return };
            let at = r["ts"].as_str().and_then(devices::parse_rfc3339).unwrap_or(0);
            match d["event"].as_str() {
                Some("revoked") => f.revoked_at = Some(at),
                Some("disabled") => {
                    if let Some(reason) = parse_as::<DisabledReason>(&d["reason"]) {
                        f.disabled = Some(Disabled { at, reason });
                    }
                }
                Some("enabled") => f.disabled = None,
                Some("expiry_changed") => {
                    if let Some(x) = parse_as(&d["to"]) {
                        f.expiry = x;
                    }
                }
                Some("stepup_changed") => {
                    if let Some(b) = d["required"].as_bool() {
                        f.stepup_required = b;
                    }
                }
                Some("scope_changed") => {
                    if let Some(g) = parse_as::<worktrees_core::authz::Grant>(&d["to"]) {
                        f.caps = g.capabilities;
                        f.projects = g.projects;
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

// ── the writer ──────────────────────────────────────────────────────────────

/// A run of records that could not be written (the console's fail-open).
struct Lost {
    count: u64,
    from: i64,
    to: i64,
}

/// A run of refusals of one class with no quiet gap of `EPISODE_QUIET`.
struct Episode {
    began: i64,
    last: i64,
    count: u64,
    reasons: BTreeMap<&'static str, u64>,
    alerted: bool,
    /// The devices (and why) whose refused knock this episode has alerted
    /// for: a revoked phone knocking all night is one alert, not thousands.
    knocks: std::collections::BTreeSet<String>,
}

/// A refused device key, as an auth episode hears it: what names it in the
/// record that begins an episode, and, for a known device, its alert, keyed
/// by device and reason.
#[derive(Default)]
struct Knock {
    detail: Map<String, Value>,
    alert: Option<(String, Value)>,
}

// ── a device's budget ───────────────────────────────────────────────────────

/// Which of a device's two budgets a record spends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Charge {
    /// `call` and `stream`: what its grant let through.
    Acts,
    /// The drive-class acts among them: reserved before they run, refused
    /// past the budget, never coalesced.
    Drive,
    /// `refused`: what it can make with nothing granted.
    Refusals,
}

impl Charge {
    const ALL: [Charge; 3] = [Charge::Acts, Charge::Drive, Charge::Refusals];

    fn name(self) -> &'static str {
        match self {
            Charge::Acts => "acts",
            Charge::Drive => "drive",
            Charge::Refusals => "refusals",
        }
    }
    fn allowance(self) -> Allowance {
        match self {
            Charge::Acts => ACTS,
            Charge::Drive => DRIVE,
            Charge::Refusals => REFUSALS,
        }
    }
}

/// Bytes a device may still have written, refilled with time. It may go
/// into debt — the episode records are always written, and paid for out of
/// later detail — as deep as what the device made the log write, and none of
/// it is forgiven: a device in debt has its next record written in full only
/// once it has paid.
struct Bucket {
    tokens: f64,
    at: Instant,
}

impl Bucket {
    fn full(a: Allowance, now: Instant) -> Bucket {
        Bucket { tokens: a.burst, at: now }
    }

    fn refill(&mut self, a: Allowance, now: Instant) {
        let dt = now.saturating_duration_since(self.at).as_secs_f64();
        self.tokens = (self.tokens + dt * a.per_sec).min(a.burst);
        self.at = now;
    }

    /// Take `n` if it is there.
    fn take(&mut self, a: Allowance, n: f64, now: Instant) -> bool {
        self.refill(a, now);
        let ok = self.tokens >= n;
        if ok {
            self.tokens -= n;
        }
        ok
    }

    /// Take `n` whether or not it is there (a negative `n` gives back, never
    /// past the burst).
    fn debit(&mut self, a: Allowance, n: f64, now: Instant) {
        self.refill(a, now);
        self.tokens = (self.tokens - n).min(a.burst);
    }
}

/// The records one budget counted instead of writing, from the first of them
/// until `EPISODE_QUIET` passes with none (or `EPISODE_SPAN`, or the device
/// goes, or serve stops).
struct Coalesced {
    who: Caller,
    began: Instant,
    began_epoch: i64,
    last: Instant,
    last_epoch: i64,
    count: u64,
    bytes: u64,
    tally: BTreeMap<String, u64>,
    /// What the acts it counted acted on (`MAX_TARGETS`).
    targets: BTreeMap<String, u64>,
}

/// One paired device's budgets, across all of its connections.
struct Spend {
    conns: usize,
    acts: Bucket,
    drive: Bucket,
    refusals: Bucket,
    open: HashMap<Charge, Coalesced>,
}

impl Spend {
    fn new(now: Instant) -> Spend {
        Spend {
            conns: 0,
            acts: Bucket::full(ACTS, now),
            drive: Bucket::full(DRIVE, now),
            refusals: Bucket::full(REFUSALS, now),
            open: HashMap::new(),
        }
    }

    fn bucket(&mut self, c: Charge) -> &mut Bucket {
        match c {
            Charge::Acts => &mut self.acts,
            Charge::Drive => &mut self.drive,
            Charge::Refusals => &mut self.refusals,
        }
    }

    /// Every budget back at its burst.
    fn is_full(&mut self, now: Instant) -> bool {
        Charge::ALL.into_iter().all(|c| {
            let b = self.bucket(c);
            b.refill(c.allowance(), now);
            b.tokens >= c.allowance().burst
        })
    }
}

/// What a coalesced record is counted as: its kind, its command and how it
/// ended, each one of OUR names — a row's, a refusal kind's, an outcome's —
/// never a client's string.
fn tally_key(r: &Record) -> String {
    let how = match r.kind {
        "refused" => r.detail.get("reason").and_then(Value::as_str).unwrap_or("refused"),
        _ => r.outcome.unwrap_or("-"),
    };
    format!("{} {} {how}", r.kind, r.cmd.unwrap_or("-"))
}

/// What a coalesced record acted on: its command, project and object, each
/// cut short. The project and object of an admitted act are the canonical
/// values the resolver checked; a refusal's are the caller's, cut the same.
fn target(r: &Record) -> Value {
    let cut = |s: &Option<String>| s.as_deref().map(|s| cut_to(s, TARGET_IDENT));
    json!({ "cmd": r.cmd, "project": cut(&r.project), "object": cut(&r.object) })
}

/// `s` cut to `n` bytes on a character boundary.
fn cut_to(s: &str, n: usize) -> String {
    if s.len() <= n {
        return s.to_string();
    }
    let mut end = n;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

/// The episode classes: what a run of them is recorded as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Class {
    /// A handshake v1 that did not complete: no hello, a bad proof, the
    /// deadline, the pre-auth byte budget. §5.1's "authentication failures".
    Auth,
    /// Refused at the HTTP upgrade: Host, Origin, a duplicate or unreadable
    /// header, not a WebSocket upgrade, or no request inside its deadline.
    Upgrade,
    /// A connection cap (`conn::Limits`): closed unanswered at accept.
    Limit,
}

impl Class {
    fn kind(self) -> &'static str {
        match self {
            Class::Auth => "auth",
            Class::Upgrade | Class::Limit => "refused",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Class::Auth => "auth",
            Class::Upgrade => "upgrade",
            Class::Limit => "limit",
        }
    }
}

struct State {
    file: Option<File>,
    /// Bytes of complete lines in the live file.
    size: u64,
    seq: u64,
    head: String,
    /// A write failed and part of it may have landed: look before the next.
    suspect: bool,
    lost: Option<Lost>,
    /// Why the live file is unfit (owner, mode), if it is.
    unfit: Option<String>,
    /// From `verify`: the newest rotated file ends torn, nothing after it.
    dangling_torn: Option<u64>,
    /// When the writer may next try to open a file it could not.
    reopen_at: Option<Instant>,
    episodes: HashMap<Class, Episode>,
    /// Every paired device's budget (`Spend`): the devices connected now, in
    /// an episode, or still refilling; a full one with neither is forgotten.
    budgets: HashMap<DeviceId, Spend>,
    /// The principal the open pairing window was opened for, which every
    /// pairing record names (§5.1's `detail.for_principal`).
    pairing_for: Option<PrincipalId>,
    #[cfg(test)]
    fail: Option<(usize, usize)>,
    /// How far the tests have moved the log's clocks.
    #[cfg(test)]
    skew: Duration,
    /// A clock a test scripts: time passes only by [`Audit::advance`].
    #[cfg(test)]
    frozen: Option<Instant>,
}

impl State {
    /// The monotonic clock a budget and its episodes are decided by.
    fn mono(&self) -> Instant {
        #[cfg(not(test))]
        let t = Instant::now();
        #[cfg(test)]
        let t = self.frozen.unwrap_or_else(Instant::now) + self.skew;
        t
    }

    /// The wall clock an episode is dated by, and the handshake, upgrade and
    /// limit episodes are decided by.
    fn wall(&self) -> i64 {
        let t = now();
        #[cfg(test)]
        let t = t + self.skew.as_secs() as i64;
        t
    }
}

/// The audit log's one writer. Every method takes the lock for one record
/// (or a checkpoint and a record): order in the file is the order of the
/// lock, and `seq`/`prev` are assigned under it.
pub struct Audit {
    dir: PathBuf,
    max_file: u64,
    host: Option<Arc<dyn Host>>,
    fleet: Fleet,
    st: Mutex<State>,
}

/// An alert to emit once the lock is released (§5.3).
type Alerts = Vec<Value>;

impl Audit {
    /// Read the chain in `config_dir` and open the live file. Never fails:
    /// a log that cannot be opened is an unhealthy one, and the console is
    /// served regardless (fail open). The `Verdict` is the boot check.
    /// `fleet` is where every checkpoint reads the devices it carries.
    pub fn open(config_dir: &Path, host: Option<Arc<dyn Host>>, fleet: Fleet) -> (Arc<Audit>, Verdict) {
        Self::open_with(config_dir, host, fleet, MAX_FILE)
    }

    pub(crate) fn open_with(config_dir: &Path, host: Option<Arc<dyn Host>>, fleet: Fleet, max_file: u64) -> (Arc<Audit>, Verdict) {
        let _ = std::fs::create_dir_all(config_dir);
        let a = Audit {
            dir: config_dir.to_path_buf(),
            max_file,
            host,
            fleet,
            st: Mutex::new(State {
                file: None,
                size: 0,
                seq: 0,
                head: GENESIS.to_string(),
                suspect: false,
                lost: None,
                unfit: None,
                dangling_torn: None,
                reopen_at: None,
                episodes: HashMap::new(),
                budgets: HashMap::new(),
                pairing_for: None,
                #[cfg(test)]
                fail: None,
                #[cfg(test)]
                skew: Duration::ZERO,
                #[cfg(test)]
                frozen: None,
            }),
        };
        let v = {
            let mut st = guard(&a.st);
            a.load(&mut st)
        };
        if let Some(b) = &v.broken {
            warn(&format!(
                "serve: audit: the chain in {} is broken at {} line {}: {}",
                a.dir.join(FILE).display(), b.file, b.line, b.why
            ));
        }
        (Arc::new(a), v)
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// Whether a REMOTE request may be served under this log: the file is open
    /// and fit (owner, mode), and no record has been lost since the last one
    /// that landed. The console never asks — it fails open — and the remote
    /// listener (slice 6) refuses to start, and a remote non-read request is
    /// refused, while this is false (decided with (main), 2026-10-21). The MCP
    /// endpoint refuses its clients the same way.
    pub fn healthy(&self) -> bool {
        let st = guard(&self.st);
        st.file.is_some() && st.lost.is_none() && st.unfit.is_none()
    }

    /// (Re)read the chain and open the live file: at boot, and whenever the
    /// path no longer names the file this process holds.
    fn load(&self, st: &mut State) -> Verdict {
        let v = verify(&self.dir);
        st.seq = v.last_seq;
        st.head = v.head.clone().unwrap_or_else(|| GENESIS.to_string());
        st.size = v.live_size;
        st.dangling_torn = v.dangling_torn;
        st.suspect = v.live_torn.is_some();
        st.file = match open_append(&self.path()) {
            Ok(f) => Some(f),
            Err(e) => {
                warn(&format!("serve: audit: cannot open {}: {e}", self.path().display()));
                st.reopen_at = Some(Instant::now() + REOPEN_EVERY);
                None
            }
        };
        let unfit = mode_problem(&self.path());
        if unfit.is_some() && unfit != st.unfit {
            warn(&format!(
                "serve: audit: {} {}; left as it is, and remote access will refuse to start on it",
                self.path().display(),
                unfit.as_deref().unwrap_or_default()
            ));
        }
        st.unfit = unfit;
        v
    }

    /// Whether the path still names the file this process holds open.
    fn holds_live(&self, st: &State) -> bool {
        let Some(f) = &st.file else { return false };
        match (f.metadata(), std::fs::symlink_metadata(self.path())) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }

    /// Make the live file ready for one more line: reopened if it went away,
    /// rotated past a torn write or past `max_file`, and opened with a
    /// checkpoint if it holds nothing yet.
    fn prepare(&self, st: &mut State) -> std::io::Result<()> {
        if !self.holds_live(st) {
            if st.file.is_none() && st.reopen_at.is_some_and(|t| Instant::now() < t) {
                return Err(std::io::Error::other("the audit log could not be opened"));
            }
            self.load(st);
            if st.file.is_none() {
                return Err(std::io::Error::other("the audit log could not be opened"));
            }
        }
        if st.suspect {
            let len = st.file.as_ref().map(|f| f.metadata().map(|m| m.len())).transpose()?.unwrap_or(0);
            st.suspect = false;
            if len > st.size {
                return self.rotate(st, "torn", Some(len - st.size));
            }
        }
        if st.size == 0 {
            let torn = st.dangling_torn.take();
            let reason = if torn.is_some() {
                "torn"
            } else if st.seq == 0 {
                "genesis"
            } else {
                "resumed"
            };
            return self.checkpoint(st, reason, torn);
        }
        if st.size >= self.max_file {
            return self.rotate(st, "rotated", None);
        }
        Ok(())
    }

    /// The live file becomes `.1`, the rest shift up, the oldest past `KEEP`
    /// goes, and a new live file opens with a checkpoint.
    fn rotate(&self, st: &mut State, reason: &'static str, torn: Option<u64>) -> std::io::Result<()> {
        let at = |n: usize| self.dir.join(rotated_name(n));
        let _ = std::fs::remove_file(at(KEEP - 1));
        for n in (1..KEEP - 1).rev() {
            if std::fs::symlink_metadata(at(n)).is_ok() {
                std::fs::rename(at(n), at(n + 1))?;
            }
        }
        std::fs::rename(self.path(), at(1))?;
        st.file = Some(open_append(&self.path())?);
        st.size = 0;
        st.dangling_torn = None;
        self.checkpoint(st, reason, torn)
    }

    /// The record that opens every file. `devices` is the security fields of
    /// every unrevoked device (§5.1), so §5.2 never needs a file rotation
    /// removed — or `null`, which vouches for nothing ([`evidence`] reads on
    /// from what came before): written before the boot cross-check, or by a
    /// registry that panicked (read inside `quietly`, so that costs the list,
    /// never the record or the chain).
    fn checkpoint(&self, st: &mut State, reason: &'static str, torn: Option<u64>) -> std::io::Result<()> {
        let devices = quietly(|| (self.fleet.0)()).flatten().map(|d| json!(d)).unwrap_or(Value::Null);
        let mut d = json!({ "reason": reason, "devices": devices });
        if let Some(n) = torn {
            d["torn_bytes"] = json!(n);
        }
        self.write_line(st, &Record::new("checkpoint", d))
    }

    /// What `r` costs a budget: its line as the next one, newline included.
    fn cost(st: &State, r: &Record) -> f64 {
        Self::render(st, r).map(|l| l.len() + 1).unwrap_or(0) as f64
    }

    /// `r` as the next line of the chain, without its newline.
    fn render(st: &State, r: &Record) -> std::io::Result<String> {
        let ts = rfc3339(now());
        let who = r.actor.as_ref().map(actor);
        serde_json::to_string(&Line {
            seq: st.seq + 1,
            ts: &ts,
            pid: std::process::id(),
            kind: r.kind,
            principal: who.map(|a| a.0),
            device: who.map(|a| a.1),
            conn: r.conn,
            peer: r.peer.as_deref(),
            cmd: r.cmd,
            cap: r.cap,
            project: r.project.as_deref(),
            object: r.object.as_deref(),
            outcome: r.outcome,
            ms: r.ms,
            detail: &r.detail,
            prev: &st.head,
        })
        .map_err(std::io::Error::other)
    }

    /// One line, in ONE `write(2)`: a short or failed write marks the file
    /// suspect, and the chain's head moves only when the whole line landed.
    fn write_line(&self, st: &mut State, r: &Record) -> std::io::Result<()> {
        let seq = st.seq + 1;
        let line = Self::render(st, r)?;
        let head = sha256_hex(line.as_bytes());
        let mut buf = line.into_bytes();
        buf.push(b'\n');
        let f = st.file.as_mut().ok_or_else(|| std::io::Error::other("the audit log is not open"))?;
        #[cfg(test)]
        if let Some((n, land)) = st.fail.take() {
            let _ = f.write(&buf[..land.min(buf.len())]);
            st.fail = (n > 1).then_some((n - 1, land));
            st.suspect = true;
            return Err(std::io::Error::other("an injected write failure"));
        }
        match f.write(&buf) {
            Ok(n) if n == buf.len() => {
                st.seq = seq;
                st.head = head;
                st.size += buf.len() as u64;
                Ok(())
            }
            Ok(_) => {
                st.suspect = true;
                Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "a short write"))
            }
            Err(e) => {
                st.suspect = true;
                Err(e)
            }
        }
    }

    /// Write one record: the file made ready, then a `gap` if records were
    /// lost, then the record. A failure is counted, said once per episode in
    /// serve.log, and otherwise swallowed — the console fails open.
    fn append(&self, st: &mut State, r: &Record) {
        let res = self.prepare(st).and_then(|()| {
            if let Some(l) = st.lost.take() {
                let gap = Record::new("gap", json!({ "lost": l.count, "from": rfc3339(l.from), "to": rfc3339(l.to) }));
                if let Err(e) = self.write_line(st, &gap) {
                    st.lost = Some(l);
                    return Err(e);
                }
                info(&format!(
                    "serve: audit: writing again; {} record(s) lost between {} and {}",
                    l.count, rfc3339(l.from), rfc3339(l.to)
                ));
            }
            self.write_line(st, r)
        });
        if let Err(e) = res {
            let t = now();
            match &mut st.lost {
                Some(l) => {
                    l.count += 1;
                    l.to = t;
                }
                None => {
                    warn(&format!(
                        "serve: audit: could not write {}: {e}; serving on, and counting what is lost",
                        self.path().display()
                    ));
                    st.lost = Some(Lost { count: 1, from: t, to: t });
                }
            }
        }
    }

    /// End every episode that has been quiet long enough (or all of them).
    fn sweep(&self, st: &mut State, all: bool) {
        let t = st.wall();
        let done: Vec<Class> = st
            .episodes
            .iter()
            .filter(|(c, e)| all || (**c != Class::Limit && t - e.last > EPISODE_QUIET))
            .map(|(c, _)| *c)
            .collect();
        for c in done {
            self.end_episode(st, c);
        }
        self.sweep_budgets(st, all.then_some("stopped"));
    }

    fn end_episode(&self, st: &mut State, class: Class) {
        let Some(e) = st.episodes.remove(&class) else { return };
        let r = Record::new(
            class.kind(),
            json!({
                "class": class.name(), "episode": "ended", "count": e.count, "reasons": e.reasons,
                "began": rfc3339(e.began), "ended": rfc3339(e.last),
            }),
        );
        self.append(st, &r);
    }

    /// One refusal of `class`. The first of an episode is a record at once,
    /// with what is known of the peer; the rest are counted into the record
    /// that ends it. Returns the alert to emit, if this one crossed a line.
    fn refusal(&self, class: Class, reason: &'static str, conn: Option<u64>, peer: Option<String>) -> Alerts {
        self.refusal_in(class, reason, conn, peer, None)
    }

    /// [`Audit::refusal`], for a refused device key as well (`knock`): what
    /// names it goes into the record that begins an episode, and a known
    /// device's knock alerts once per episode for each reason (§5.3).
    fn refusal_in(&self, class: Class, reason: &'static str, conn: Option<u64>, peer: Option<String>, knock: Option<Knock>) -> Alerts {
        let mut alerts = Alerts::new();
        let mut st = guard(&self.st);
        self.sweep(&mut st, false);
        let t = st.wall();
        let (named, alert) = knock.map(|k| (k.detail, k.alert)).unwrap_or_default();
        if let Some(e) = st.episodes.get_mut(&class) {
            e.count += 1;
            e.last = t;
            *e.reasons.entry(reason).or_insert(0) += 1;
            if class == Class::Auth && e.count >= AUTH_ALERT_AT && !e.alerted {
                e.alerted = true;
                let a = json!({ "alert": "auth_failures", "count": e.count, "since": rfc3339(e.began) });
                self.append(&mut st, &Record::new("alert", a.clone()));
                alerts.push(a);
            }
        } else {
            let mut d = Map::from_iter([
                ("class".to_string(), json!(class.name())),
                ("episode".to_string(), json!("began")),
                ("reason".to_string(), json!(reason)),
            ]);
            d.extend(named);
            let mut r = Record::new(class.kind(), Value::Object(d));
            r.conn = conn;
            r.peer = peer;
            r.outcome = Some("refused");
            self.append(&mut st, &r);
            let e = Episode { began: t, last: t, count: 1, reasons: BTreeMap::from([(reason, 1)]), alerted: false, knocks: Default::default() };
            st.episodes.insert(class, e);
        }
        if let Some((key, a)) = alert {
            let fresh = st.episodes.get_mut(&class).is_some_and(|e| e.knocks.len() < MAX_KNOCK_ALERTS && e.knocks.insert(key));
            if fresh {
                self.append(&mut st, &Record::new("alert", a.clone()));
                alerts.push(a);
            }
        }
        alerts
    }

    fn emit(&self, alerts: Alerts) {
        if let Some(h) = &self.host {
            for a in alerts {
                h.emit("audit:alert", a);
            }
        }
    }

    fn record(&self, r: Record) {
        let mut st = guard(&self.st);
        self.sweep(&mut st, false);
        self.append(&mut st, &r);
    }

    // ── a device's budget ───────────────────────────────────────────────────

    /// A request record against its actor's budget: a paired device's is
    /// written if `charge` has its bytes and COUNTED into an episode if not,
    /// never dropped. A record that finds bytes is written even while an
    /// episode is open, so a device that slows down is back in full detail
    /// at once, and the episode ends `EPISODE_QUIET` after the last record it
    /// counted — not at the next one let through, which would begin and end
    /// an episode per request. Anyone else's is written as it is: the console
    /// is the owner, at the host.
    fn charged(&self, charge: Charge, r: Record) {
        let mut st = guard(&self.st);
        self.sweep(&mut st, false);
        let (who, id) = match r.actor.as_ref().map(|c| (c, c.device())) {
            Some((c, Device::Paired(id))) => (c.clone(), id.clone()),
            _ => return self.append(&mut st, &r),
        };
        let (now, epoch) = (st.mono(), st.wall());
        let cost = Self::cost(&st, &r);
        let spend = st.budgets.entry(id.clone()).or_insert_with(|| Spend::new(now));
        if spend.bucket(charge).take(charge.allowance(), cost, now) {
            return self.append(&mut st, &r);
        }
        let began = !spend.open.contains_key(&charge);
        let e = spend.open.entry(charge).or_insert_with(|| Coalesced {
            who: who.clone(),
            began: now,
            began_epoch: epoch,
            last: now,
            last_epoch: epoch,
            count: 0,
            bytes: 0,
            tally: BTreeMap::new(),
            targets: BTreeMap::new(),
        });
        e.count += 1;
        e.bytes += cost as u64;
        e.last = now;
        e.last_epoch = epoch;
        let key = tally_key(&r);
        let key = if e.tally.len() < MAX_TALLY || e.tally.contains_key(&key) { key } else { "other".to_string() };
        *e.tally.entry(key).or_insert(0) += 1;
        if charge == Charge::Acts {
            let t = target(&r).to_string();
            let t = if e.targets.len() < MAX_TARGETS || e.targets.contains_key(&t) { t } else { "other".to_string() };
            *e.targets.entry(t).or_insert(0) += 1;
        }
        if began {
            let a = charge.allowance();
            let mut b = Record::new(
                "budget",
                json!({
                    "class": charge.name(), "episode": "began",
                    "first": { "kind": r.kind, "outcome": r.outcome, "target": target(&r) },
                    "allowance": { "burst": a.burst, "per_sec": a.per_sec },
                }),
            );
            b.actor = Some(who);
            self.forced(&mut st, &id, charge, b);
        }
    }

    /// An episode record: always written, and paid for by the device out of
    /// `charge`, so the records that report a flood are inside its ceiling.
    fn forced(&self, st: &mut State, id: &DeviceId, charge: Charge, r: Record) {
        let (cost, now) = (Self::cost(st, &r), st.mono());
        if let Some(s) = st.budgets.get_mut(id) {
            s.bucket(charge).debit(charge.allowance(), cost, now);
        }
        self.append(st, &r);
    }

    /// A record that is always written, debited from a paired device's
    /// `charge` (the limit episodes #538's budget opens and ends). Anyone
    /// else's is written as it is.
    fn debited(&self, charge: Charge, r: Record) {
        let mut st = guard(&self.st);
        self.sweep(&mut st, false);
        match r.actor.as_ref().map(Caller::device) {
            Some(Device::Paired(id)) => {
                let (id, now) = (id.clone(), st.mono());
                st.budgets.entry(id.clone()).or_insert_with(|| Spend::new(now));
                self.forced(&mut st, &id, charge, r);
            }
            _ => self.append(&mut st, &r),
        }
    }

    /// Before a paired device's drive-class act runs: take what its record
    /// will cost (`r`, rendered now, plus `RESERVE_SLACK`) from its `DRIVE`
    /// budget — the amount reserved — or say how many seconds until it can
    /// be. Under the lock, so two acts in flight never share bytes.
    fn reserve(&self, c: &Caller, r: &Record) -> Result<f64, u64> {
        let Device::Paired(id) = c.device() else { return Ok(0.0) };
        let mut st = guard(&self.st);
        let (now, n) = (st.mono(), Self::cost(&st, r) + RESERVE_SLACK);
        let b = st.budgets.entry(id.clone()).or_insert_with(|| Spend::new(now)).bucket(Charge::Drive);
        if b.take(DRIVE, n, now) {
            return Ok(n);
        }
        Err(((n - b.tokens) / DRIVE.per_sec).ceil().max(1.0) as u64)
    }

    /// A drive-class act's record, paid for before it ran (`reserve`): always
    /// written, and settled at what it cost against what was reserved.
    fn settled(&self, r: Record, reserved: f64) {
        let mut st = guard(&self.st);
        self.sweep(&mut st, false);
        if let Some(Device::Paired(id)) = r.actor.as_ref().map(Caller::device) {
            let (id, now, cost) = (id.clone(), st.mono(), Self::cost(&st, &r));
            st.budgets.entry(id).or_insert_with(|| Spend::new(now)).bucket(Charge::Drive).debit(DRIVE, cost - reserved, now);
        }
        self.append(&mut st, &r);
    }

    /// End every device episode that has gone quiet or run its span — or
    /// every one, saying `all` — then forget the devices with nothing left
    /// to remember: no connection, no episode, both budgets full.
    fn sweep_budgets(&self, st: &mut State, all: Option<&'static str>) {
        let now = st.mono();
        let quiet = Duration::from_secs(EPISODE_QUIET as u64);
        let mut done = Vec::new();
        for (id, s) in &st.budgets {
            for (c, e) in &s.open {
                let why = all
                    .or_else(|| (now.saturating_duration_since(e.last) >= quiet).then_some("quiet"))
                    .or_else(|| (now.saturating_duration_since(e.began) >= EPISODE_SPAN).then_some("span"));
                if let Some(why) = why {
                    done.push((id.clone(), *c, why));
                }
            }
        }
        for (id, c, why) in done {
            self.end_coalesced(st, &id, c, why);
        }
        st.budgets.retain(|_, s| s.conns > 0 || !s.open.is_empty() || !s.is_full(now));
    }

    /// The record that ends a device episode: how many records it counted,
    /// what they would have cost, what they were, and what ended it.
    fn end_coalesced(&self, st: &mut State, id: &DeviceId, charge: Charge, why: &'static str) {
        let Some(e) = st.budgets.get_mut(id).and_then(|s| s.open.remove(&charge)) else { return };
        let mut d = json!({
            "class": charge.name(), "episode": "ended", "count": e.count, "bytes": e.bytes, "tally": e.tally,
            "began": rfc3339(e.began_epoch), "ended": rfc3339(e.last_epoch), "closed_by": why,
        });
        if charge == Charge::Acts {
            d["targets"] = json!(e.targets);
        }
        let mut r = Record::new("budget", d);
        r.actor = Some(e.who);
        self.forced(st, id, charge, r);
    }

    /// A connection of `c` was made.
    fn joined(&self, c: &Caller) {
        let Device::Paired(id) = c.device() else { return };
        let mut st = guard(&self.st);
        let now = st.mono();
        st.budgets.entry(id.clone()).or_insert_with(|| Spend::new(now)).conns += 1;
    }

    /// A connection of `c` went: at the device's last, its episodes end, so
    /// what it did is on disk by the time anyone looks.
    fn left(&self, c: &Caller) {
        let Device::Paired(id) = c.device() else { return };
        let mut st = guard(&self.st);
        let last = st.budgets.get_mut(id).is_some_and(|s| {
            s.conns = s.conns.saturating_sub(1);
            s.conns == 0
        });
        if last {
            for charge in Charge::ALL {
                self.end_coalesced(&mut st, id, charge, "disconnect");
            }
        }
    }

    // ── the devices (§5.1) ──────────────────────────────────────────────────

    /// Hear the device registry: every event it fires becomes a record.
    /// Weakly, as `Clients::listen` subscribes, so the registry's hook list
    /// does not keep the log alive; inside `quietly`, so an audit bug never
    /// reaches the registry's caller.
    pub fn hear(self: &Arc<Self>, devices: &DeviceRegistry) {
        let me = Arc::downgrade(self);
        devices.subscribe(Arc::new(move |e: &DeviceEvent| {
            if let Some(a) = me.upgrade() {
                quietly(|| a.device_event(e));
            }
        }));
    }

    /// One registry event, recorded. These records are NEVER charged to a
    /// budget, whoever acted: they are the evidence §5.2 reads, and they are
    /// bounded by state changes and the host's own acts, not by a request
    /// rate — a device revokes itself once and narrows a peer only so far.
    /// A refused device key is the one event that is not a record each: it
    /// joins the auth episodes, whose first is.
    pub fn device_event(&self, e: &DeviceEvent) {
        if let DeviceEvent::ConnectRefused { subject, spki_sha256, why, peer } = e {
            return self.knock(subject.as_ref(), spki_sha256, *why, peer.as_deref());
        }
        let mut st = guard(&self.st);
        self.sweep(&mut st, false);
        let Some((r, alert)) = device_record(&mut st.pairing_for, e) else { return };
        self.append(&mut st, &r);
        if let Some(a) = alert {
            self.append(&mut st, &Record::new("alert", a.clone()));
            drop(st);
            self.emit(vec![a]);
        }
    }

    /// A device key refused at the handshake (§5.1's "an unknown certificate,
    /// a revoked certificate"): an auth failure like a failed handshake v1,
    /// in the same episodes, with the address it came from when the check
    /// knew it (the remote listener's does, and records nothing else for
    /// it). A known device's knock alerts (§5.3), once per episode for each
    /// device and reason.
    fn knock(&self, subject: Option<&Subject>, key: &str, why: ConnectRefusal, peer: Option<&str>) {
        let reason = match why {
            ConnectRefusal::Unknown => "unknown-key",
            ConnectRefusal::Revoked => "revoked",
            ConnectRefusal::Disabled => "disabled",
            ConnectRefusal::Expired => "expired",
            ConnectRefusal::Unreadable => "unreadable",
        };
        let detail = Map::from_iter([("subject".to_string(), json!(subject)), ("key".to_string(), json!(ident(key)))]);
        let alert = (why != ConnectRefusal::Unknown).then(|| {
            let who = subject.map(|s| s.device.as_str()).unwrap_or("-");
            (format!("{who} {reason}"), json!({ "alert": "device", "event": "connect_refused", "reason": reason, "subject": subject }))
        });
        let a = self.refusal_in(Class::Auth, reason, None, peer.map(ident), Some(Knock { detail, alert }));
        self.emit(a);
    }

    /// Move the log's clocks on, for the tests that wait out a quiet gap.
    #[cfg(test)]
    pub(crate) fn advance(&self, by: Duration) {
        guard(&self.st).skew += by;
    }

    /// Stop the budgets' clock. A refill pays by the wall clock, so a test that
    /// spends a budget and asserts the next act is refused otherwise races its
    /// runner: 40 B/s buys a few bytes back in a descheduled moment (#613's CI).
    #[cfg(test)]
    pub(crate) fn freeze(&self) {
        guard(&self.st).frozen = Some(Instant::now());
    }

    // ── the events, one method each ─────────────────────────────────────────

    /// The listener is up: version, address, and what the boot check found.
    pub fn started(&self, port: u16, chain: &Verdict) {
        self.record(Record::new(
            "lifecycle",
            json!({
                "event": "started", "version": env!("CARGO_PKG_VERSION"), "interface": "loopback",
                "address": format!("127.0.0.1:{port}"), "pin": null, "chain": chain.summary(),
            }),
        ));
    }

    /// Remote access's own lifecycle (§5.1): enabled or disabled by the host,
    /// the listener started, paused, resumed or moved by the address watch
    /// (with its reason, both addresses, who moved it), the question put to
    /// the host, the advert registered or withdrawn. `detail` is built by
    /// `serve::remote` from addresses, interface names and constants — no
    /// client string — under keys spelled there.
    pub fn remote(&self, event: &'static str, detail: Value) {
        let mut d = match detail {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        d.insert("event".into(), Value::from(event));
        self.record(Record::new("lifecycle", Value::Object(d)));
    }

    /// Web access (`serve/web/`): its switch, enrollments, sign-ins,
    /// step-ups, sign-outs and passkey removals, each a record of its own.
    /// The detail names ids, the peer's tailnet address and whois login, a passkey's
    /// name and a refusal's reason; never a secret, a cookie, a challenge or
    /// a comparison code. A failed sign-in is rate-limited before it gets here
    /// (`session::FAILS_MAX`), so a peer cannot buy log lines with it.
    pub fn web(&self, event: &'static str, detail: Value) {
        let mut d = match detail {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        d.insert("event".into(), Value::from(event));
        self.record(Record::new("web", Value::Object(d)));
    }

    /// The MCP endpoint's (`serve/mcphttp/`): its switch, its door, and each
    /// client approved, signed in, signed out or removed. Ids, names, a
    /// passkey's id and a refusal's reason; never a token, a code or a digest.
    /// A stranger writes few: a refused passkey needs the owner's open door,
    /// and is recorded five times for each (`Desk::refused`).
    pub fn mcp(&self, event: &'static str, detail: Value) {
        let mut d = match detail {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        d.insert("event".into(), Value::from(event));
        self.record(Record::new("mcp", Value::Object(d)));
    }

    /// What the push sender did since its last such record: counts per device,
    /// never a name, a token or a key (`serve::push`). Written at most every
    /// ten minutes and only when something happened, so 16 devices cost about
    /// 2 KB per ten minutes, 290 KB a day against the 20 MiB the rotated files
    /// hold. Serve's own, so never charged to a device's budget.
    pub fn push_sends(&self, devices: Value) {
        self.record(Record::new("push", json!({ "event": "sends", "devices": devices })));
    }

    /// A workspace chat's fold is over, as the poll decided it: no request did,
    /// so the record names no actor. Ids, the commit and our own word; never
    /// the memory's text nor the chat's title.
    pub fn fold(&self, n: &worktrees_api::workspacefolds::FoldNote) {
        let id = |s: &str| worktrees_core::ulid::is_valid(s).then(|| s.to_string());
        let commit = n.commit.clone().filter(|c| worktrees_core::memory::is_sha(c));
        self.record(Record::new("fold", json!({ "event": n.event, "workspace": id(&n.workspace), "chat": id(&n.chat), "commit": commit })));
    }

    /// The engine typed its wake line into an idle workspace chat, as the
    /// poll decided it: no request did, so the record names no actor. Ids,
    /// the count, our own word, and the line's length and SHA-256; never the
    /// line, which names the senders.
    pub fn wake(&self, n: &worktrees_api::workspacewake::WakeNote) {
        let id = |s: &str| worktrees_core::ulid::is_valid(s).then(|| s.to_string());
        self.record(Record::new(
            "wake",
            json!({ "event": n.event, "workspace": id(&n.workspace), "chat": id(&n.chat), "count": n.count, "len": n.line.len(), "sha256": sha256_hex(n.line.as_bytes()) }),
        ));
    }

    /// The engine's wake line into an idle idea conversation (`ideawake`):
    /// kind `idea`, the ids, the count, the line's length and hash, never
    /// the line.
    pub fn idea_wake(&self, n: &worktrees_api::ideawake::IdeaWakeNote) {
        let id = |s: &str| worktrees_core::ulid::is_valid(s).then(|| s.to_string());
        self.record(Record::new(
            "wake",
            json!({ "event": n.event, "kind": "idea", "idea": id(&n.idea), "conversation": id(&n.conv), "count": n.count, "len": n.line.len(), "sha256": sha256_hex(n.line.as_bytes()) }),
        ));
    }

    /// The engine's wake line into a project's idle `(main)` Claude
    /// (`mainwake`): kind `main`, the project, the count, the line's length
    /// and hash, never the line, which names the lanes and senders.
    pub fn main_wake(&self, n: &worktrees_api::mainwake::MainWakeNote) {
        self.record(Record::new(
            "wake",
            json!({ "event": n.event, "kind": "main", "repo": n.repo, "count": n.count, "len": n.line.len(), "sha256": sha256_hex(n.line.as_bytes()) }),
        ));
    }

    /// The auto-clean beta removed a merged lane, as the poll decided it: no
    /// request did, so the record names no actor. The place, its branch, the
    /// PR and its merge commit, and the message filed in (main)'s log; never
    /// the message's text.
    pub fn cleaned(&self, n: &worktrees_api::autoclean::CleanNote) {
        let commit = n.merge.clone().filter(|c| worktrees_core::memory::is_sha(c));
        let message = n.message.clone().filter(|m| !m.is_empty() && m.len() <= 64 && m.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'));
        self.record(Record::new(
            "clean",
            json!({ "event": "removed", "repo": n.repo, "slug": n.slug, "branch": n.branch, "pr": n.pr, "merge": commit, "message": message, "forced": n.forced }),
        ));
    }

    /// A Codex lane's helper applied a queued model switch: the host's act,
    /// on the ask a request made (`agent_model_switch`, audited then).
    pub fn switched(&self, session: &str, a: &worktrees_core::codexlane::Applied) {
        self.record(Record::new(
            "switch",
            json!({ "event": "applied", "session": session, "model": a.model, "effort": a.effort, "from_model": a.from_model, "from_effort": a.from_effort, "by": a.by }),
        ));
    }

    /// The listener is down. Open episodes end first, so their counts land.
    pub fn stopped(&self) {
        let mut st = guard(&self.st);
        self.sweep(&mut st, true);
        self.append(&mut st, &Record::new("lifecycle", json!({ "event": "stopped" })));
    }

    /// A connection refused at the HTTP upgrade.
    pub fn upgrade_refused(&self, reason: &'static str, peer: Option<String>) {
        let a = self.refusal(Class::Upgrade, reason, None, peer);
        self.emit(a);
    }

    /// A handshake v1 that did not complete.
    pub fn auth_failed(&self, reason: &'static str, conn: u64, peer: Option<String>) {
        let a = self.refusal(Class::Auth, reason, Some(conn), peer);
        self.emit(a);
    }

    /// A connection cap reached: the first of an episode is a record.
    pub fn limit_reached(&self, limit: &'static str) {
        let a = self.refusal(Class::Limit, limit, None, None);
        self.emit(a);
    }

    /// Below the caps again: the episode ends with its count.
    pub fn limit_cleared(&self) {
        let mut st = guard(&self.st);
        self.end_episode(&mut st, Class::Limit);
    }

    #[cfg(test)]
    pub(crate) fn fail_writes(&self, writes: usize, land: usize) {
        guard(&self.st).fail = Some((writes, land));
    }
}

/// A registry event as its record (§5.1), with its alert (§5.3) if it raises
/// one. Exhaustive, so an event the registry gains is a compile error here,
/// not a kind left unrecorded. A record about a device names it in
/// `detail.subject`; serve's own acts have no actor and say `by: serve`.
/// `pairing_for` is the open window's principal, which every pairing record
/// names (`detail.for_principal`). `None` only for a refused key, which is
/// an episode's to count ([`Audit::knock`]).
fn device_record(pairing_for: &mut Option<PrincipalId>, e: &DeviceEvent) -> Option<(Record, Option<Value>)> {
    use DeviceEvent as E;
    let console = || Some(Caller::console());
    let serve = json!(Actor::Serve);
    let (kind, actor, peer, detail) = match e {
        E::Enrolled { subject, name, platform, fields } => (
            "device",
            console(),
            None,
            json!({ "event": "enrolled", "subject": subject, "name": ident(name), "platform": platform, "fields": fields }),
        ),
        E::Revoked { subject, by } => ("device", by_caller(by), None, json!({ "event": "revoked", "subject": subject, "by": by })),
        E::Disabled { subject, reason, by } => {
            ("device", by_caller(by), None, json!({ "event": "disabled", "subject": subject, "reason": reason, "by": by }))
        }
        E::Enabled { subject } => ("device", console(), None, json!({ "event": "enabled", "subject": subject })),
        E::ExpiryChanged { subject, from, to } => {
            ("device", console(), None, json!({ "event": "expiry_changed", "subject": subject, "from": from, "to": to }))
        }
        E::StepupChanged { subject, required } => {
            ("device", console(), None, json!({ "event": "stepup_changed", "subject": subject, "required": required }))
        }
        // The host's act (`device_rename` is console-only). Display names,
        // held to the pairing frame's rule, bounded like the enrolled one.
        E::Renamed { subject, from, to } => {
            ("device", console(), None, json!({ "event": "renamed", "subject": subject, "from": ident(from), "to": ident(to) }))
        }
        E::ScopeChanged { subject, by, from, to, widened, reduced } => (
            "device",
            by_caller(by),
            None,
            json!({
                "event": "scope_changed", "subject": subject, "by": by, "from": from, "to": to,
                "widened": widened, "reduced": reduced,
            }),
        ),
        E::IdentityRotated { pin } => ("device", console(), None, json!({ "event": "identity_rotated", "pin": pin })),
        E::Forgotten { subject } => ("device", None, None, json!({ "event": "forgotten", "subject": subject, "by": serve })),
        E::Unreadable { why } => ("device", None, None, json!({ "event": "unreadable", "why": ident(why), "by": serve })),
        E::Reloaded => ("device", None, None, json!({ "event": "reloaded", "by": serve })),
        // Serve's observation, at the remote listener: the classes, never
        // the address (§5.3).
        E::NewAddressClass { subject, from, to } => {
            ("device", None, None, json!({ "event": "new_address_class", "subject": subject, "from": from, "to": to, "by": serve }))
        }
        E::ConnectRefused { .. } => return None,
        // Apple's reason, from `serve::push`'s closed list. The event holds no
        // token and no key, so this record cannot name them.
        E::PushTokenDropped { subject, why } => ("device", None, None, json!({ "event": "push_token_dropped", "subject": subject, "why": why, "by": serve })),
        // The console's act. The allowance itself is `serve::push`'s file.
        E::PushSecurityChanged { subject, allowed } => {
            ("device", console(), None, json!({ "event": "push_security_changed", "subject": subject, "allowed": allowed }))
        }
        // The event holds neither the link nor its secret, and the record
        // could not name them if it did.
        E::PairingOpened { for_principal, expires_at, grant, expiry } => {
            *pairing_for = Some(for_principal.clone());
            let d = json!({
                "event": "opened", "for_principal": for_principal, "expires_at": rfc3339(*expires_at),
                "grant": grant, "expiry": expiry,
            });
            ("pairing", console(), None, d)
        }
        E::PairingAttempt { for_principal, peer } => {
            ("pairing", None, Some(ident(peer)), json!({ "event": "attempt", "for_principal": for_principal }))
        }
        // The comparison code is the host's dialog's, and never a record's.
        E::PairingPending { name, platform, code: _, peer } => (
            "pairing",
            None,
            Some(ident(peer)),
            json!({ "event": "verified", "for_principal": pairing_for, "name": ident(name), "platform": platform }),
        ),
        E::PairingDecided { allow } => ("pairing", console(), None, json!({ "event": "decided", "for_principal": pairing_for, "allow": allow })),
        E::PairingClosed { ended, device } => {
            let subject = device.as_ref().map(|d| json!({ "principal": pairing_for, "device": d }));
            ("pairing", None, None, json!({ "event": "closed", "for_principal": pairing_for, "ended": ended, "subject": subject, "by": serve }))
        }
    };
    let alert = e.alerts().then(|| {
        json!({ "alert": "device", "event": detail["event"], "subject": detail.get("subject"), "reason": detail.get("reason") })
    });
    let mut r = Record::new(kind, detail);
    r.actor = actor;
    r.peer = peer;
    Some((r, alert))
}

// ── one connection's view ───────────────────────────────────────────────────

/// The most attaches one connection's tally holds. Each entry is an attach
/// this connection OPENED and has not closed, so the real number is small;
/// the cap is the bound for a client that opens and never closes. Past it an
/// open is still recorded, only its close comes without totals.
const MAX_TALLIES: usize = 256;

/// One attach's running total, from its open to its close. Only for an
/// attach this connection opened: traffic to any other key starts nothing,
/// or a client could grow the map one made-up id at a time (and the
/// resolver's `attach(id)` refuses that traffic anyway).
struct Tally {
    project: Option<String>,
    object: Option<String>,
    bytes: u64,
    writes: u64,
    since: Instant,
}

/// What `begin` saw before the body ran, for `end` to finish.
pub struct Pending {
    cmd: &'static str,
    /// A drive-class act (`DRIVE`), as the resolver's verdict says, and the
    /// bytes it reserved before it ran.
    drive: bool,
    reserved: f64,
    cap: Option<&'static str>,
    project: Option<String>,
    object: Option<String>,
    detail: Map<String, Value>,
    what: What,
    t0: Instant,
}

enum What {
    Call,
    Open(Option<String>),
    Close(String),
}

/// How a body ended, as a record says it.
pub enum Outcome<'a> {
    Ok(&'a Value),
    Err,
    Panic,
}

/// The audit, seen from one authenticated connection: who it is and the
/// attaches it holds. Made when the client's proof verifies.
pub struct ConnAudit {
    audit: Arc<Audit>,
    conn: u64,
    peer: Option<String>,
    caller: Caller,
    streams: Mutex<HashMap<String, Tally>>,
}

/// The tally key of a dock shell, as the lane key spells it, each part cut
/// to `MAX_IDENT`: the values are the client's, and only looked up with.
fn shell_key(args: &Args) -> String {
    let part = |k: &str| ident(&arg(args, k).cloned().unwrap_or(Value::Null).to_string());
    format!("shell:{}:{}:{}", part("repo"), part("slug"), part("index"))
}

fn term_key(id: &Value) -> String {
    format!("term:{}", ident(&id.to_string()))
}

/// Whether an admitted call of `row` is a record: every row whose capability
/// is not `read` (§5.1), the row's own column — so the `HostConsole` and
/// `Loopback` rows, which declare none, are recorded — except stream
/// traffic, which is totalled into its attach's close instead.
fn recorded(row: &Row) -> bool {
    row.cap != Some(Capability::Read)
        && !STREAM_TRAFFIC.contains(&row.name)
        && !CONSOLE_READS.contains(&row.name)
        && !dispatch::GUEST_READS.contains(&row.name)
        && !CONSOLE_PRESENCE.contains(&row.name)
}

/// Console rows that record only the person's own presence, never an act:
/// `note_visit` appends to the visit log the recap reads ("where you left
/// off"), and a visible window sends one every few minutes. Recorded, that
/// would be hundreds of chained lines a day. Its body refuses any caller but
/// the console, so no device can write through the silence.
const CONSOLE_PRESENCE: &[&str] = &["note_visit"];

/// Console rows that only READ, which a console row cannot say in its
/// capability column: the idea chat's (phase S), which the companion polls
/// as the main window polls `agent_turns`, a `read` row no record is made
/// of, and a workspace's chats', which are the same. Recorded, each poll would
/// be a line. Every act on a conversation
/// (start, resume, close, remove, rename, send, answer, interrupt) is still
/// recorded.
///
/// A workspace's memory's reads join them: a window re-reads on every
/// `workspaces:memory`. Make, write, put and revert are recorded.
///
/// Group chat's console listings join them: the shares, the guests and the
/// open requests, which the owner's app reads on every `shares:changed`.
const CONSOLE_READS: &[&str] = &[
    "idea_conversations", "idea_turns", "idea_turn_text", "idea_tool_call", "idea_prompt",
    "workspace_memory", "workspace_memory_file", "workspace_memory_image", "workspace_memory_log", "workspace_memory_diff",
    "workspace_chats", "workspace_turns", "workspace_turn_text", "workspace_tool_call", "workspace_prompt", "shares_all", "guests_list", "share_requests_list",
];

/// A drive-class act, as the audit budget counts one: what step-up guards
/// (`dispatch::needs_stepup` over the resolver's `needs`, so a path class's
/// raise counts), and `remove_place`, the one remove that can destroy
/// commits.
fn drive_class(row: &Row, resolved: &Resolved) -> bool {
    dispatch::needs_stepup(row, &resolved.needs, true) || ["remove_place", "idea_remove", "workspace_remove"].contains(&row.name)
}

/// A refusal record's `reason`. Exhaustive, so a kind the host gains is a
/// compile error here and not a record with no reason.
fn reason(kind: RefusalKind) -> &'static str {
    match kind {
        RefusalKind::ClientLocal => "client-local",
        RefusalKind::ConsoleOnly => "console-only",
        RefusalKind::LoopbackOnly => "loopback-only",
        RefusalKind::UnavailableRemote => "unavailable-remote",
        RefusalKind::Denied => "denied",
        RefusalKind::NotFound => "not-found",
        RefusalKind::BadArgs => "bad-args",
        RefusalKind::NoopNotOwned => "not-owned",
        RefusalKind::LocalFetch => "local-fetch",
        RefusalKind::DeviceLanes => "device-lanes",
        RefusalKind::StepUp => "step-up",
        RefusalKind::AuditUnavailable => "audit-unavailable",
        RefusalKind::AuditBudget => "audit-budget",
    }
}

/// Whether a refusal's own words (`Refusal::detail`, the reason the caller is
/// not told) may go into its record. They name what was asked for — a path, a
/// slug, a session, a terminal id — except for two kinds: a malformed
/// argument's error quotes its value (serde's `invalid type: string "…"`),
/// and a refused fetch's can quote the URL, which can carry a credential, or
/// git's stderr.
fn why_is_safe(kind: RefusalKind) -> bool {
    !matches!(kind, RefusalKind::BadArgs | RefusalKind::LocalFetch)
}

impl ConnAudit {
    /// A paired device's connections are counted, so its budget's episodes
    /// end as its last one goes (`Drop`).
    pub fn new(audit: Arc<Audit>, conn: u64, peer: Option<String>, caller: Caller) -> ConnAudit {
        audit.joined(&caller);
        ConnAudit { audit, conn, peer, caller, streams: Mutex::new(HashMap::new()) }
    }

    fn base(&self, kind: &'static str, cmd: Option<&'static str>, detail: Value) -> Record {
        let mut r = Record::new(kind, detail);
        r.actor = Some(self.caller.clone());
        r.conn = Some(self.conn);
        r.peer = self.peer.clone();
        r.cmd = cmd;
        r
    }

    /// One request's witness, for `dispatch::call_seen`.
    pub fn request(&self) -> Seen<'_> {
        Seen { au: self, pending: RefCell::new(None) }
    }

    /// [`recorded`], and not a console row a client only reads with
    /// (`dispatch::CLIENT_ROWS`), as no device's read is a record.
    fn records(&self, row: &Row) -> bool {
        recorded(row) && (self.caller.is_console() || dispatch::client_cap(row.name) != Some(Capability::Read))
    }

    /// A name no row has, logged as `unknown` with the length of what was
    /// sent (§5.1): the name itself is the client's, and not ours to write.
    /// May `row`, admitted by everything before it, run? A paired device's
    /// drive-class act that will be recorded must find its record's bytes in
    /// `DRIVE` first — ITS record, begun here and rendered as it will be
    /// written, not a typical one, so a long path pays for its length. Past
    /// them it is refused, and told when to try again; the refusal is
    /// recorded by the caller, through `refused`, once. `Some` is the record
    /// begun, which `Seen` keeps for the body's end.
    pub fn allow(&self, row: &'static Row, args: &Args, resolved: &Resolved) -> Result<Option<Pending>, Refusal> {
        if self.caller.is_console() || !self.records(row) || !drive_class(row, resolved) {
            return Ok(None);
        }
        let Some(mut p) = self.begin(row, args, &resolved.projects) else { return Ok(None) };
        let kind = if matches!(p.what, What::Call) { "call" } else { "stream" };
        let mut r = self.base(kind, Some(p.cmd), Value::Object(p.detail.clone()));
        (r.cap, r.project, r.object, r.outcome, r.ms) = (p.cap, p.project.clone(), p.object.clone(), Some("panic"), Some(u64::MAX));
        match self.audit.reserve(&self.caller, &r) {
            Ok(n) => {
                (p.drive, p.reserved) = (true, n);
                Ok(Some(p))
            }
            Err(secs) => Err(Refusal::audit_budget(format!(
                "audit-budget: this device's allowance for drive-class acts in the audit log is spent — try again in {secs} s"
            ))),
        }
    }

    /// A client of the MCP endpoint filed a message in a place's log
    /// (`mcphttp`'s `report`), which no row does: where, the message's id, and
    /// the text's length and hash, never the text.
    pub fn messaged(&self, project: &str, slug: &str, id: &str, text: &str) {
        let mut r = self.base("message", None, json!({ "id": ident(id), "bytes": text.len(), "sha256": sha256_hex(text.as_bytes()) }));
        (r.project, r.object, r.outcome) = (Some(project.to_string()), Some(ident(slug)), Some("ok"));
        self.audit.charged(Charge::Acts, r);
    }

    /// A client of the MCP endpoint made a lane its own, which no row does.
    pub fn took_over(&self, project: &str, slug: &str) {
        let mut r = self.base("take-over", None, json!({}));
        (r.project, r.object, r.outcome) = (Some(project.to_string()), Some(ident(slug)), Some("ok"));
        self.audit.charged(Charge::Acts, r);
    }

    pub fn unknown(&self, cmd: &str) {
        let mut r = self.base("refused", Some("unknown"), json!({ "len": cmd.len(), "reason": "unknown command" }));
        r.outcome = Some("refused");
        self.audit.charged(Charge::Refusals, r);
    }

    /// A request the resolver refused (§5.1: "every refusal: an exposure, a
    /// capability or scope"), with its kind and, where they hold no argument's
    /// contents, the words the caller was not told. The stale close is one
    /// (`not-owned`): its caller was answered `ok`, and the record says so.
    ///
    /// The one refusal NOT recorded is the console's `not-found` on a row
    /// whose call would not be: nothing is outside the console's scope, so for
    /// it that is a miss — a brief not written yet, an attach already closed —
    /// the body error it always was, and a reader polling for one would
    /// otherwise write a line a poll.
    pub fn refused(&self, row: &'static Row, args: &Args, r: &Refusal) {
        if r.kind == RefusalKind::NotFound && self.caller.is_console() && !recorded(row) {
            return;
        }
        let mut detail = Map::new();
        detail.insert("reason".into(), json!(reason(r.kind)));
        if why_is_safe(r.kind) {
            detail.insert("why".into(), json!(ident(&r.detail)));
        }
        if r.kind == RefusalKind::NoopNotOwned {
            detail.insert("answered".into(), json!("ok"));
        }
        let mut rec = self.base("refused", Some(row.name), Value::Object(detail));
        rec.cap = row.cap.map(Capability::name);
        rec.project = arg_ident(args, PROJECT_KEYS);
        rec.object = audited_object(row, args);
        rec.outcome = Some("refused");
        self.audit.charged(Charge::Refusals, rec);
    }

    /// The resolver admitted `row`, whose body is about to run on `args` (the
    /// canonical values) for `projects` (the registry keys its objects
    /// resolved to): what to record once it is done, if anything. Stream
    /// traffic is totalled into its attach's tally, if this connection opened
    /// it, and never recorded on its own.
    pub fn begin(&self, row: &'static Row, args: &Args, projects: &[String]) -> Option<Pending> {
        let name = row.name;
        if STREAM_TRAFFIC.contains(&name) {
            if let Some(Value::Array(data)) = arg(args, "data") {
                let key = if name == "shell_write" { shell_key(args) } else { term_key(arg(args, "id").unwrap_or(&Value::Null)) };
                if let Some(t) = guard(&self.streams).get_mut(&key) {
                    t.bytes += data.len() as u64;
                    t.writes += 1;
                }
            }
            return None;
        }
        if !self.records(row) {
            return None;
        }
        // A `push_prefs` that sets nothing is a read, and has no record.
        if name == "push_prefs" && super::push::rows::prefs_sets(args).is_empty() {
            return None;
        }
        let mut detail = Map::new();
        let what = if STREAM_OPEN.contains(&name) || CONSOLE_STREAM_OPEN.contains(&name) {
            What::Open((name == "shell_open").then(|| shell_key(args)))
        } else if STREAM_CLOSE.contains(&name) {
            What::Close(if name == "term_close" { term_key(arg(args, "id").unwrap_or(&Value::Null)) } else { shell_key(args) })
        } else {
            What::Call
        };
        if matches!(what, What::Open(_) | What::Close(_)) {
            if let Some(i) = arg(args, "index").and_then(Value::as_u64) {
                detail.insert("index".into(), json!(i));
            }
        }
        match name {
            // Which environment; never the token, the key or the topic.
            "push_register" => {
                if let Some(Value::String(env)) = arg(args, "env") {
                    detail.insert("env".into(), json!(ident(env)));
                }
            }
            // Which switches moved, and how many mutes it holds: never which
            // projects or places, the same names a payload keeps from Apple.
            "push_prefs" => {
                detail.insert("set".into(), json!(super::push::rows::prefs_sets(args)));
                if let Some(Value::Array(m)) = arg(args, "muted") {
                    detail.insert("muted".into(), json!(m.len()));
                }
            }
            "update_harness" => {
                // A fixed enum is the whole requested action. Never log the
                // command's output, which belongs only in the reply.
                if let Some(Value::String(tool)) = arg(args, "tool") {
                    detail.insert("tool".into(), json!(ident(tool)));
                }
            }
            // Which agent went on; the end adds the ones that were closed.
            "keep_agent" => {
                if let Some(Value::String(h)) = arg(args, "provider") {
                    detail.insert("keep".into(), json!(ident(h)));
                }
            }
            // The tool and whether busy agents were interrupted too; the end
            // adds how many were restarted, skipped and failed. Never which
            // sessions or projects, nor a conversation id.
            "restart_harness_sessions" => {
                if let Some(Value::String(tool)) = arg(args, "tool") {
                    detail.insert("tool".into(), json!(ident(tool)));
                }
                detail.insert("force".into(), json!(arg(args, "force") == Some(&Value::Bool(true))));
            }
            // The path, the size and a SHA-256 of the content: a write can be
            // matched against a file later without the log holding the file.
            "write_file" => {
                if let Some(Value::String(c)) = arg(args, "content") {
                    detail.insert("bytes".into(), json!(c.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(c.as_bytes())));
                }
            }
            // A line typed into an agent (iOS MVP S8): its length and hash and
            // the session, never the text — the record names what was sent
            // without the log holding what a phone told an agent.
            // `idea_send` is the same path's console door (phase S, C14): the
            // same record, the conversation's id in place of a session; and
            // `workspace_send` is one more, for a workspace's chat.
            "agent_send" | "idea_send" | "workspace_send" => {
                if let Some(Value::String(t)) = arg(args, "text") {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(Value::String(s)) = arg(args, "session") {
                    detail.insert("session".into(), json!(ident(s)));
                }
                if let Some(Value::String(c)) = arg(args, "conv") {
                    detail.insert("conv".into(), json!(ident(c)));
                }
            }
            // A work item's Start (idea board phase 5): the brief its agent
            // opens on, as its length and hash, never its text — and the
            // branch its place is cut on. The project is the record's own.
            "plan_start" => {
                if let Some(Value::String(t)) = arg(args, "brief") {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(Value::String(b)) = arg(args, "branch") {
                    detail.insert("branch".into(), json!(ident(b)));
                }
            }
            // A workspace's memory: the workspace, and a save's length and
            // hash or the change an undo names. Never the text.
            "workspace_memory_make" | "workspace_memory_write" | "workspace_memory_put" | "workspace_memory_revert" => {
                if let Some(Value::String(id)) = arg(args, "id") {
                    detail.insert("workspace".into(), json!(ident(id)));
                }
                if let Some(Value::String(t)) = arg(args, "content").or_else(|| arg(args, "data")) {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(Value::String(c)) = arg(args, "commit") {
                    detail.insert("commit".into(), json!(ident(c)));
                }
            }
            // An idea conversation's terminal, a workspace chat's, and the
            // acts on a chat's life: which one, by its id.
            "idea_term_open" | "workspace_term_open" | "workspace_chat_resume" | "workspace_chat_close" | "workspace_chat_remove"
            | "workspace_chat_rename" | "workspace_chat_fold" | "workspace_interrupt" => {
                if let Some(Value::String(c)) = arg(args, "conv") {
                    detail.insert("conv".into(), json!(ident(c)));
                }
            }
            // A guest's share request (group chat §2.2): the place it named
            // (the slug is the object) and its note's length and hash, never
            // the note — the same record whether the place is real or not.
            "share_request" => {
                if let Some(Value::String(t)) = arg(args, "note").filter(|v| v.as_str().is_some_and(|t| !t.is_empty())) {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(Value::String(p)) = arg(args, "project") {
                    detail.insert("project_id".into(), json!(ident(p)));
                }
            }
            // A post in a share's thread (group chat §4): the share and the
            // text's length and hash, never the text — a guest's words to the
            // owner are not the log's to keep.
            "thread_post" => {
                if let Some(Value::String(t)) = arg(args, "text") {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(Value::String(sh)) = arg(args, "share") {
                    detail.insert("share".into(), json!(ident(sh)));
                }
            }
            // A slash command (chat-slash-commands §2.2): its NAME, which the
            // host validated against the session's list, and its argument's
            // length and hash, never the argument — and the session. A shell
            // line is the name `!`, its command the argument: `!`, and the
            // command's length and hash, never the command.
            "agent_command" => {
                // Only a name's shape is recorded: what a device sent in its
                // place may be anything, and the log keeps no free text.
                if let Some(Value::String(n)) = arg(args, "name") {
                    let n = n.trim().trim_start_matches('/');
                    let shown = if worktrees_core::slash::is_shell(n) {
                        worktrees_core::slash::SHELL.into()
                    } else if worktrees_core::slash::valid_name(n) {
                        ident(n)
                    } else {
                        "(not a command name)".into()
                    };
                    detail.insert("command".into(), json!(shown));
                }
                if let Some(Value::String(t)) = arg(args, "args").filter(|v| v.as_str().is_some_and(|t| !t.is_empty())) {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(Value::String(s)) = arg(args, "session") {
                    detail.insert("session".into(), json!(ident(s)));
                }
            }
            // Free text into a prompt's field: like a line, its length and
            // hash and never the text — and which choice, of which prompt.
            "agent_answer_text" | "idea_answer_text" | "workspace_answer_text" => {
                if let Some(Value::String(c)) = arg(args, "conv") {
                    detail.insert("conv".into(), json!(ident(c)));
                }
                if let Some(Value::String(t)) = arg(args, "text") {
                    detail.insert("bytes".into(), json!(t.len()));
                    detail.insert("sha256".into(), json!(sha256_hex(t.as_bytes())));
                }
                if let Some(c) = arg(args, "choice").and_then(Value::as_u64) {
                    detail.insert("choice".into(), json!(c));
                }
                if let Some(Value::String(f)) = arg(args, "fingerprint") {
                    detail.insert("fingerprint".into(), json!(ident(f)));
                }
            }
            // A file for the agent: the size and a SHA-256 of its BYTES (the
            // decoded upload), never the bytes and never the user's name for
            // it, which can say what it holds (`payslip.pdf`). An upload that
            // does not decode — too big, not base64 — is recorded by the size
            // of what was sent. `kind` is the end's, from the answer.
            "agent_attach" | "workspace_attach" | "idea_attach" => {
                if let Some(owner) = match name {
                    "workspace_attach" => Some("workspace"),
                    "idea_attach" => Some("idea"),
                    _ => None,
                } {
                    for (key, field) in [("id", owner), ("conv", "conv")] {
                        if let Some(Value::String(id)) = arg(args, key) {
                            detail.insert(field.into(), json!(ident(id)));
                        }
                    }
                }
                let max = if name == "workspace_attach" {
                    worktrees_core::memory::MAX_FILE_BYTES
                } else {
                    worktrees_core::attach::MAX_BYTES
                };
                if let Some(Value::String(d)) = arg(args, "data") {
                    match worktrees_core::attach::decode_with_limit(d, max) {
                        Ok(b) => {
                            detail.insert("bytes".into(), json!(b.len()));
                            detail.insert("sha256".into(), json!(sha256_hex(&b)));
                        }
                        Err(_) => {
                            detail.insert("encoded_bytes".into(), json!(d.len()));
                        }
                    }
                }
            }
            // A multi-select's boxes: which, to which prompt.
            "agent_answer_many" | "idea_answer_many" | "workspace_answer_many" => {
                if let Some(Value::String(c)) = arg(args, "conv") {
                    detail.insert("conv".into(), json!(ident(c)));
                }
                if let Some(Value::Array(cs)) = arg(args, "choices") {
                    detail.insert("choices".into(), json!(cs.iter().filter_map(Value::as_u64).take(64).collect::<Vec<_>>()));
                }
                if let Some(Value::String(f)) = arg(args, "fingerprint") {
                    detail.insert("fingerprint".into(), json!(ident(f)));
                }
            }
            // An answer (S7, §9.2): which of the prompt's choices, to which
            // prompt — the fingerprint is a hash of what the device saw.
            "agent_answer" | "idea_answer" | "workspace_answer" => {
                if let Some(Value::String(c)) = arg(args, "conv") {
                    detail.insert("conv".into(), json!(ident(c)));
                }
                if let Some(c) = arg(args, "choice").and_then(Value::as_u64) {
                    detail.insert("choice".into(), json!(c));
                }
                if let Some(Value::String(f)) = arg(args, "fingerprint") {
                    detail.insert("fingerprint".into(), json!(ident(f)));
                }
            }
            // The one remove that can destroy commits (AGENTS.md): what it
            // destroys, read BEFORE the body, in the form that restores it.
            "remove_place" => {
                let flag = |k: &str| arg(args, k).and_then(Value::as_bool).unwrap_or(false);
                detail.insert("del_branch".into(), json!(flag("del_branch")));
                detail.insert("force".into(), json!(flag("force")));
                if flag("del_branch") {
                    if let Some((branch, tip)) = branch_tip(args) {
                        detail.insert("branch".into(), json!(ident(&branch)));
                        detail.insert("tip".into(), json!(tip));
                    }
                }
            }
            _ => {}
        }
        Some(Pending {
            cmd: name,
            drive: false,
            reserved: 0.0,
            cap: row.cap.map(Capability::name),
            // The first project the row's objects resolved to; the argument
            // only where nothing resolved one (a `new_path`, a global row).
            project: projects.first().map(|p| ident(p)).or_else(|| arg_ident(args, PROJECT_KEYS)),
            object: audited_object(row, args),
            detail,
            what,
            t0: Instant::now(),
        })
    }

    /// After the body: the record, with its outcome and time.
    pub fn end(&self, p: Pending, outcome: Outcome) {
        let ms = p.t0.elapsed().as_millis() as u64;
        let label = match outcome {
            // A CmdResult-shaped answer is `Ok` on the wire whether or not the
            // act happened: its own `ok` says which.
            Outcome::Ok(v) if v.get("ok") == Some(&Value::Bool(false)) => "err",
            Outcome::Ok(_) => "ok",
            Outcome::Err => "err",
            Outcome::Panic => "panic",
        };
        let mut detail = p.detail;
        if let (true, Outcome::Ok(v)) = (p.cmd == "update_harness", &outcome) {
            if let Some(code) = v.get("code").and_then(Value::as_i64) {
                detail.insert("exit_code".into(), json!(code));
            }
        }
        // Harness ids, from the body, so at most one of each (`RESERVE_SLACK`).
        if let (true, Outcome::Ok(v)) = (p.cmd == "keep_agent", &outcome) {
            if let Some(c) = v.get("closed").and_then(Value::as_array) {
                detail.insert("closed".into(), json!(c));
            }
        }
        if let (true, Outcome::Ok(v)) = (p.cmd == "restart_harness_sessions", &outcome) {
            for k in ["restarted", "skipped", "failed"] {
                if let Some(n) = v.get(k).and_then(Value::as_u64) {
                    detail.insert(k.into(), json!(n));
                }
            }
        }
        // A stop says whether it was SEEN to stop: an unconfirmed one is
        // `ok` on the wire too (`agents::agent_interrupt`). One of the fields
        // only the end can fill, inside `RESERVE_SLACK`.
        if let (true, Outcome::Ok(v)) = (p.cmd == "agent_interrupt", &outcome) {
            if let Some(b) = v.get("interrupted").and_then(Value::as_bool) {
                detail.insert("interrupted".into(), json!(b));
            }
            // A stop that made Claude hand a message back also pressed Ctrl+C
            // to empty its box: say whether that was seen to work. Never the
            // message (`restored`): only that there was one.
            if let Some(b) = v.get("cleared").and_then(Value::as_bool) {
                detail.insert("cleared".into(), json!(b));
            }
        }
        // A chat that started: which, by the id the engine made (the workspace
        // is the record's object). Inside `RESERVE_SLACK`, and only a ULID.
        if let (true, Outcome::Ok(v)) = (["workspace_chat_start", "workspace_chat_tidy"].contains(&p.cmd), &outcome) {
            if let Some(c) = v.pointer("/chat/id").and_then(Value::as_str).filter(|c| worktrees_core::ulid::is_valid(c)) {
                detail.insert("conv".into(), json!(c));
            }
        }
        // A close that stopped a fold, and the commit of what it left: only a
        // full commit id.
        if let (true, Outcome::Ok(v)) = (["workspace_chat_close", "workspace_chat_remove"].contains(&p.cmd), &outcome) {
            if v.get("stopped_fold") == Some(&Value::Bool(true)) {
                detail.insert("stopped_fold".into(), json!(true));
            }
            if let Some(c) = v.get("commit").and_then(Value::as_str).filter(|c| worktrees_core::memory::is_sha(c)) {
                detail.insert("commit".into(), json!(c));
            }
        }
        // An attach's kind, the sniff's word — only one of its three, never
        // anything else the answer carries (its `name` is the user's).
        if let (true, Outcome::Ok(v)) = (matches!(p.cmd, "agent_attach" | "workspace_attach" | "idea_attach"), &outcome) {
            if let Some(k) = v.get("kind").and_then(Value::as_str).filter(|k| ["image", "pdf", "text"].contains(k)) {
                detail.insert("kind".into(), json!(k));
            }
        }
        let mut kind = "call";
        match &p.what {
            What::Call => {}
            What::Open(shell) => {
                kind = "stream";
                detail.insert("event".into(), json!("opened"));
                let key = match (shell, &outcome) {
                    (Some(k), Outcome::Ok(_)) => Some(k.clone()),
                    (None, Outcome::Ok(id)) => {
                        detail.insert("attach".into(), (*id).clone());
                        Some(term_key(id))
                    }
                    _ => None,
                };
                if let Some(key) = key {
                    let tally = Tally { project: p.project.clone(), object: p.object.clone(), bytes: 0, writes: 0, since: Instant::now() };
                    let old = {
                        let mut s = guard(&self.streams);
                        if s.len() < MAX_TALLIES || s.contains_key(&key) {
                            s.insert(key, tally)
                        } else {
                            detail.insert("tallied".into(), json!(false));
                            None
                        }
                    };
                    // A re-attach of a shell this connection already held
                    // (StrictMode, a tab flip) closes the old tally first.
                    if let Some(t) = old {
                        self.closed(None, t, "reattached");
                    }
                }
            }
            What::Close(key) => {
                kind = "stream";
                detail.insert("event".into(), json!("closed"));
                detail.insert("how".into(), json!(p.cmd));
                let t = guard(&self.streams).remove(key);
                detail.insert("opened_here".into(), json!(t.is_some()));
                if let Some(t) = t {
                    detail.insert("bytes_written".into(), json!(t.bytes));
                    detail.insert("writes".into(), json!(t.writes));
                    detail.insert("secs".into(), json!(t.since.elapsed().as_secs()));
                }
            }
        }
        let mut r = self.base(kind, Some(p.cmd), Value::Object(detail));
        r.cap = p.cap;
        r.project = p.project;
        r.object = p.object;
        r.outcome = Some(label);
        r.ms = Some(ms);
        if p.drive {
            self.audit.settled(r, p.reserved);
        } else {
            self.audit.charged(Charge::Acts, r);
        }
    }

    fn closed(&self, cmd: Option<&'static str>, t: Tally, how: &'static str) {
        let mut r = self.base(
            "stream",
            cmd,
            json!({
                "event": "closed", "how": how, "bytes_written": t.bytes, "writes": t.writes,
                "secs": t.since.elapsed().as_secs(), "opened_here": true,
            }),
        );
        r.cap = Some(Capability::Stream.name());
        r.project = t.project;
        r.object = t.object;
        r.outcome = Some("ok");
        self.audit.charged(Charge::Acts, r);
    }

    /// A limit an authenticated client tripped that ends its connection (a
    /// message past `MAX_MESSAGE`, an outbox past its budget): once, as the
    /// connection goes.
    pub fn limit(&self, limit: &'static str) {
        let mut r = self.base("refused", None, json!({ "limit": limit }));
        r.outcome = Some("refused");
        self.audit.record(r);
    }

    /// A budget limit (`budget.rs`, §6) began refusing this caller: the
    /// first refusal of an episode, answered `answered` (`busy`, `rate`, or
    /// `closed` for a device's connection past its cap). The rest are
    /// counted by the budget into [`ConnAudit::limit_ended`], never a record
    /// each, so a flood stays two records (§5.1).
    /// Always written, and a paired device pays for it out of `REFUSALS`, so
    /// the limits it trips count against the bytes it may make the log write.
    pub fn limit_began(&self, limit: &'static str, answered: &'static str) {
        let detail = json!({ "class": "limit", "episode": "began", "limit": limit, "answered": answered });
        let mut r = self.base("refused", None, detail);
        r.outcome = Some("refused");
        self.audit.debited(Charge::Refusals, r);
    }

    /// The episode `limit_began` opened has ended: `count` refusals, from
    /// `began` (epoch seconds) over `secs`.
    pub fn limit_ended(&self, limit: &'static str, count: u64, began: i64, secs: u64) {
        let detail = json!({
            "class": "limit", "episode": "ended", "limit": limit, "count": count,
            "began": rfc3339(began), "secs": secs,
        });
        let mut r = self.base("refused", None, detail);
        r.outcome = Some("refused");
        self.audit.debited(Charge::Refusals, r);
    }

    /// The client went: every attach it still held is closed, with its total.
    pub fn disconnected(&self) {
        let open: Vec<Tally> = guard(&self.streams).drain().map(|(_, t)| t).collect();
        for t in open {
            self.closed(None, t, "disconnect");
        }
    }
}

impl Drop for ConnAudit {
    fn drop(&mut self) {
        quietly(|| self.audit.left(&self.caller));
    }
}

/// One request, as the audit sees it: dispatch's [`Witness`], made by
/// [`ConnAudit::request`] and finished by `conn::answer` once the body is
/// done. The hooks run INSIDE the body's `catch_unwind`, where a panic would
/// be answered as the body's, so each keeps its own: an audit bug loses its
/// record, never the reply and never the body.
pub struct Seen<'a> {
    au: &'a ConnAudit,
    pending: RefCell<Option<Pending>>,
}

fn quietly<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

impl Witness for Seen<'_> {
    fn unknown(&self, cmd: &str) {
        quietly(|| self.au.unknown(cmd));
    }

    /// An audit bug lets the act through: it loses that act's reservation,
    /// never the reply. A drive-class act's record is begun here, and kept.
    fn allow(&self, row: &'static Row, args: &Args, resolved: &Resolved) -> Result<(), Refusal> {
        match quietly(|| self.au.allow(row, args, resolved)) {
            Some(Ok(p)) => {
                *self.pending.borrow_mut() = p;
                Ok(())
            }
            Some(Err(r)) => Err(r),
            None => Ok(()),
        }
    }

    fn refused(&self, row: &'static Row, args: &Args, r: &Refusal) {
        quietly(|| self.au.refused(row, args, r));
    }

    /// The record to finish once the body is done: the one `allow` began
    /// for a drive-class act, or begun now.
    fn admitted(&self, row: &'static Row, args: &Args, resolved: &Resolved) {
        if self.pending.borrow().is_some() {
            return;
        }
        let p = quietly(|| self.au.begin(row, args, &resolved.projects)).flatten();
        *self.pending.borrow_mut() = p;
    }
}

impl Seen<'_> {
    /// After the body, or its panic: the record `admitted` left, if any.
    pub fn finish(self, outcome: Outcome) {
        if let Some(p) = self.pending.into_inner() {
            self.au.end(p, outcome);
        }
    }
}

/// The branch a place has checked out and the commit at its tip, read before
/// `remove_place --branch` runs: `git branch <name> <sha>` restores it while
/// the object exists. `None` for a detached place, a slug that is not one
/// path component, or anything git will not answer.
fn branch_tip(args: &Args) -> Option<(String, String)> {
    let repo = arg(args, "repo")?.as_str()?;
    let slug = arg(args, "slug")?.as_str()?;
    if slug.is_empty() || slug.contains('/') || slug == "." || slug == ".." || slug.starts_with('-') {
        return None;
    }
    let p = worktrees_core::project::Project::discover(Path::new(repo)).ok()?;
    let dir = p.place_dir(slug);
    let branch = p.wt_branch(&dir);
    if branch.is_empty() || branch == "(detached)" {
        return None;
    }
    let tip = worktrees_core::git::git_out(&p.main_root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}^{{commit}}")])?;
    Some((branch, tip))
}

// Inline, not `mod tests;` in a file of its own: `fsx`'s temp-name scan skips
// a column-0 `#[cfg(test)]` block, and cannot see one declared from another
// file (serve/tests.rs needed an allowlist row for exactly that).
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    use super::super::resolve::fixture::{call_as, git_repo, s, scratch, Devices, Fixture};
    use super::super::resolve::World;
    use super::super::scope;
    use worktrees_core::authz::{Caps, DeviceId, Grant, NoDevices, PrincipalId, Projects};

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-audit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The live file's lines, parsed.
    fn live(d: &Path) -> Vec<Value> {
        file_lines(&d.join(FILE))
    }

    fn file_lines(p: &Path) -> Vec<Value> {
        std::fs::read_to_string(p).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn raw_lines(p: &Path) -> Vec<String> {
        std::fs::read_to_string(p).unwrap().lines().map(str::to_string).collect()
    }

    fn write_lines(p: &Path, lines: &[String]) {
        std::fs::write(p, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    }

    fn args(v: Value) -> Args {
        Args(v.as_object().unwrap().clone())
    }

    /// A connection's view, as conn.rs makes one once a client is in.
    fn console(a: &Arc<Audit>) -> ConnAudit {
        ConnAudit::new(a.clone(), 7, Some("127.0.0.1".into()), Caller::console())
    }

    fn row(cmd: &str) -> &'static Row {
        dispatch::row(cmd).unwrap_or_else(|| panic!("no row {cmd}"))
    }

    /// What `Seen::admitted` asks once the resolver has let `cmd` through,
    /// with no project resolved: the record's project is then the argument.
    fn begin(c: &ConnAudit, cmd: &str, a: &Args) -> Option<Pending> {
        c.begin(row(cmd), a, &[])
    }

    /// One admitted mutation, begun and ended as `Seen` does it.
    fn call(c: &ConnAudit, cmd: &str, a: Value) {
        let a = args(a);
        if let Some(p) = begin(c, cmd, &a) {
            c.end(p, Outcome::Ok(&Value::Null));
        }
    }

    /// One request through dispatch, as `conn::answer` makes it: the
    /// resolver's verdict reaches the audit through `Seen`, the outcome after.
    fn through(cx: &dispatch::Call, c: &ConnAudit, w: &dyn World, cmd: &str, a: Value) -> Result<Value, Value> {
        let seen = c.request();
        let r = dispatch::call_in_seen(cx, cmd, &args(a), w, &seen);
        seen.finish(match &r {
            Ok(v) => Outcome::Ok(v),
            Err(_) => Outcome::Err,
        });
        r
    }

    /// `n` records on a fresh log in `d`.
    fn some_records(d: &Path, n: usize) -> Arc<Audit> {
        let (a, _) = Audit::open(d, None, Fleet::none());
        let c = console(&a);
        for i in 0..n {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        a
    }

    #[derive(Default)]
    struct Catch(Mutex<Vec<(String, Value)>>);
    impl Host for Catch {
        fn emit(&self, event: &str, payload: Value) {
            self.0.lock().unwrap().push((event.to_string(), payload));
        }
    }

    #[test]
    fn a_fresh_log_opens_with_genesis_is_owner_only_and_verifies() {
        let d = dir("fresh");
        some_records(&d, 3);
        let l = live(&d);
        assert_eq!(l.len(), 4, "a checkpoint and three records: {l:?}");
        assert_eq!((l[0]["kind"].as_str(), l[0]["detail"]["reason"].as_str()), (Some("checkpoint"), Some("genesis")));
        assert_eq!((l[0]["seq"].as_u64(), l[0]["prev"].as_str()), (Some(1), Some(GENESIS)));
        assert_eq!(l[1]["prev"].as_str().unwrap(), sha256_hex(raw_lines(&d.join(FILE))[0].as_bytes()));
        let mode = std::fs::metadata(d.join(FILE)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "audit.jsonl is {mode:o}");
        let v = verify(&d);
        assert_eq!(v.broken, None);
        assert_eq!((v.records, v.last_seq, v.first_seq), (4, 4, Some(1)));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Every record names an actor, principal AND device, in every line —
    /// null before authentication, `owner`/`loopback` for the console.
    #[test]
    fn every_record_carries_principal_and_device() {
        let d = dir("actor");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        a.auth_failed("handshake", 3, Some("127.0.0.1".into()));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        for l in live(&d) {
            let o = l.as_object().unwrap();
            assert!(o.contains_key("principal") && o.contains_key("device"), "{l}");
        }
        let l = live(&d);
        assert_eq!((l[1]["principal"].clone(), l[1]["device"].clone()), (Value::Null, Value::Null), "{}", l[1]);
        assert_eq!((l[2]["principal"].as_str(), l[2]["device"].as_str()), (Some("owner"), Some("loopback")), "{}", l[2]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The brief's test: edit a record in the MIDDLE and the chain breaks at
    /// the record after it, which still names the old line's hash.
    #[test]
    fn an_edited_middle_record_breaks_the_chain_at_the_next_one() {
        let d = dir("edit");
        some_records(&d, 5);
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        lines[3] = lines[3].replace("\"s2\"", "\"s9\"");
        write_lines(&p, &lines);
        let b = verify(&d).broken.expect("an edited record must break the chain");
        assert_eq!((b.file.as_str(), b.line), (FILE, 5), "{b:?}");
        assert_eq!(b.why, "prev is not the hash of the record before it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_removed_middle_record_breaks_the_chain() {
        let d = dir("remove");
        some_records(&d, 5);
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        lines.remove(3);
        write_lines(&p, &lines);
        let b = verify(&d).broken.expect("a removed record must break the chain");
        assert_eq!(b.line, 4, "{b:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn reordered_records_break_the_chain() {
        let d = dir("reorder");
        some_records(&d, 5);
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        lines.swap(2, 3);
        write_lines(&p, &lines);
        let b = verify(&d).broken.expect("reordered records must break the chain");
        assert_eq!(b.line, 3, "{b:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A line replayed after itself: its `prev` names the line before the
    /// original, not the original.
    #[test]
    fn a_duplicated_record_breaks_the_chain() {
        let d = dir("dup");
        some_records(&d, 3);
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        let last = lines.last().unwrap().clone();
        lines.push(last);
        write_lines(&p, &lines);
        assert!(verify(&d).broken.is_some(), "a replayed line must not verify");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A record dropped and every line after it RE-HASHED, so each `prev`
    /// holds: the hashes cannot see it, the `seq` jump can. (A writer that
    /// loses records quietly looks exactly like this; it must write `gap`.)
    #[test]
    fn a_rechained_tail_with_a_seq_jump_breaks_the_chain() {
        let d = dir("rechain");
        some_records(&d, 5);
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        lines.remove(3);
        for i in 3..lines.len() {
            let mut v: Value = serde_json::from_str(&lines[i]).unwrap();
            v["prev"] = json!(sha256_hex(lines[i - 1].as_bytes()));
            lines[i] = serde_json::to_string(&v).unwrap();
        }
        write_lines(&p, &lines);
        let b = verify(&d).broken.expect("a seq jump must break the chain");
        assert_eq!((b.line, b.why), (4, "seq does not follow the record before it"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 5 MiB × 5 in production; a few hundred bytes here. Five files, each
    /// opening with a checkpoint, one chain across them, anchored at the
    /// oldest checkpoint left — and a reopened writer carries it on.
    #[test]
    fn rotation_keeps_five_files_and_one_chain_across_them() {
        let d = dir("rotate");
        let (a, _) = Audit::open_with(&d, None, Fleet::none(), 900);
        let c = console(&a);
        for i in 0..60 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        let mut names: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, vec!["audit.jsonl", "audit.jsonl.1", "audit.jsonl.2", "audit.jsonl.3", "audit.jsonl.4"]);
        for n in &names {
            let first = &file_lines(&d.join(n))[0];
            assert_eq!(first["kind"].as_str(), Some("checkpoint"), "{n}: {first}");
            assert_eq!(first["detail"]["devices"], json!([]), "{n}: {first}");
        }
        let v = verify(&d);
        assert_eq!(v.broken, None, "{v:?}");
        assert!(v.first_seq.unwrap() > 1, "the genesis file was rotated away, so the oldest checkpoint anchors: {v:?}");
        drop(c);
        drop(a);
        let (a, again) = Audit::open_with(&d, None, Fleet::none(), 900);
        assert_eq!(again.broken, None);
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "after", "note": "x" }));
        let v2 = verify(&d);
        assert_eq!(v2.broken, None, "{v2:?}");
        assert!(v2.last_seq > v.last_seq);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Rotation removes the OLDEST file legitimately; a missing file in the
    /// MIDDLE is evidence removed, and the next file's checkpoint says so.
    #[test]
    fn a_missing_middle_file_breaks_the_chain() {
        let d = dir("hole");
        let (a, _) = Audit::open_with(&d, None, Fleet::none(), 900);
        let c = console(&a);
        for i in 0..60 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        std::fs::remove_file(d.join("audit.jsonl.2")).unwrap();
        let b = verify(&d).broken.expect("a hole in the rotated files must break the chain");
        assert_eq!((b.file.as_str(), b.line), ("audit.jsonl.1", 1), "{b:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The fail-open policy, end to end: a write fails, the request is not
    /// refused (nothing here can refuse it), the writer goes unhealthy, and
    /// the next write that lands is preceded by a `gap` with the count and
    /// the episode's first and last times.
    #[test]
    fn a_failed_write_fails_open_and_the_gap_names_count_and_times() {
        let d = dir("gap");
        let a = some_records(&d, 1);
        assert!(a.healthy());
        a.fail_writes(3, 0);
        let c = console(&a);
        for i in 0..3 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("lost{i}"), "note": "x" }));
        }
        assert!(!a.healthy(), "records were lost: a remote device must be refused now");
        call(&c, "set_note", json!({ "repo": "/r", "slug": "back", "note": "x" }));
        assert!(a.healthy());
        let l = live(&d);
        let gap = &l[l.len() - 2];
        assert_eq!(gap["kind"].as_str(), Some("gap"), "{l:?}");
        assert_eq!(gap["detail"]["lost"], json!(3), "{gap}");
        assert!(gap["detail"]["from"].as_str().is_some_and(|s| s.ends_with('Z')), "{gap}");
        assert!(gap["detail"]["to"].as_str().is_some_and(|s| s.ends_with('Z')), "{gap}");
        assert_eq!(l.last().unwrap()["object"].as_str(), Some("back"));
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A write that left part of a line: the next write rotates first, the
    /// fragment stays where it was as evidence, and the new file's checkpoint
    /// names it to the byte — so the chain verifies.
    #[test]
    fn a_torn_write_is_rotated_past_and_named_by_the_checkpoint() {
        let d = dir("torn");
        let a = some_records(&d, 2);
        a.fail_writes(1, 10);
        let c = console(&a);
        call(&c, "set_note", json!({ "repo": "/r", "slug": "torn", "note": "x" }));
        call(&c, "set_note", json!({ "repo": "/r", "slug": "next", "note": "x" }));
        let old = std::fs::read(d.join("audit.jsonl.1")).unwrap();
        assert!(!old.ends_with(b"\n"), "the fragment is left in place");
        let l = live(&d);
        assert_eq!((l[0]["detail"]["reason"].as_str(), l[0]["detail"]["torn_bytes"].as_u64()), (Some("torn"), Some(10)), "{}", l[0]);
        assert_eq!(l[1]["kind"].as_str(), Some("gap"));
        let v = verify(&d);
        assert_eq!(v.broken, None, "{v:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The other half: a fragment no checkpoint accounts for. Planted at the
    /// end of a cleanly rotated file it changes no complete line, so the
    /// hashes cannot see it — only the torn rule can.
    #[test]
    fn a_fragment_the_checkpoint_does_not_name_is_a_break() {
        let d = dir("fragment");
        let (a, _) = Audit::open_with(&d, None, Fleet::none(), 900);
        let c = console(&a);
        for i in 0..12 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        assert_eq!(verify(&d).broken, None);
        let mut f = OpenOptions::new().append(true).open(d.join("audit.jsonl.1")).unwrap();
        f.write_all(b"{\"seq\":").unwrap();
        drop(f);
        let b = verify(&d).broken.expect("an unnamed fragment must break the chain");
        assert_eq!((b.file.as_str(), b.line, b.why), (FILE, 1, "a torn record the next checkpoint does not account for"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A torn tail found at BOOT (a crash mid-line) is handled the same way.
    #[test]
    fn a_torn_tail_found_at_boot_is_rotated_past() {
        let d = dir("boot-torn");
        drop(some_records(&d, 2));
        let mut f = OpenOptions::new().append(true).open(d.join(FILE)).unwrap();
        f.write_all(b"{\"seq\":4,\"ts").unwrap();
        drop(f);
        let (a, v) = Audit::open(&d, None, Fleet::none());
        assert_eq!(v.live_torn, Some(12));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "after", "note": "x" }));
        let l = live(&d);
        assert_eq!(l[0]["detail"]["torn_bytes"].as_u64(), Some(12), "{}", l[0]);
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// §5.1: a file found wider than 0600 is NOT chmodded. The console carries
    /// on (fail open), and `healthy()` says no — what the remote listener
    /// will refuse to start on.
    #[test]
    fn a_wider_file_is_left_as_it_is_and_is_not_healthy() {
        let d = dir("wide");
        drop(some_records(&d, 1));
        std::fs::set_permissions(d.join(FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
        let (a, _) = Audit::open(&d, None, Fleet::none());
        assert!(!a.healthy());
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        let mode = std::fs::metadata(d.join(FILE)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644, "the mode was changed behind the user's back");
        assert_eq!(live(&d).last().unwrap()["object"].as_str(), Some("s"), "the console fails open");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_symlink_at_the_name_is_refused_and_nothing_is_written_through_it() {
        let d = dir("link");
        let target = d.join("elsewhere");
        std::fs::write(&target, "untouched\n").unwrap();
        std::os::unix::fs::symlink(&target, d.join(FILE)).unwrap();
        let (a, _) = Audit::open(&d, None, Fleet::none());
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        assert!(!a.healthy());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "untouched\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A FIFO at the name would hang a plain `open` for write until something
    /// read it — at serve's boot, before the listener. Bounded here, so a
    /// regression is a failure and not a hung suite.
    #[test]
    fn a_fifo_at_the_name_does_not_hang_the_boot() {
        let d = dir("fifo");
        let p = std::ffi::CString::new(d.join(FILE).to_string_lossy().as_bytes()).unwrap();
        // SAFETY: a valid C string; a plain syscall.
        assert_eq!(unsafe { libc::mkfifo(p.as_ptr(), 0o600) }, 0);
        let (tx, rx) = std::sync::mpsc::channel();
        let dd = d.clone();
        std::thread::spawn(move || {
            let (a, _) = Audit::open(&dd, None, Fleet::none());
            let _ = tx.send(a.healthy());
        });
        let healthy = rx.recv_timeout(Duration::from_secs(5)).expect("Audit::open hung on a FIFO");
        assert!(!healthy);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// L1's class, closed by construction: a client string with a newline and
    /// a forged record in it is one escaped field of one line, and argument
    /// CONTENT (a note's text) never reaches the file.
    #[test]
    fn a_client_string_cannot_add_a_line_and_content_is_never_recorded() {
        let d = dir("inject");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let forged = "s\n{\"seq\":99,\"kind\":\"forged\"}";
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": forged, "note": "the secret note text" }));
        let text = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert_eq!(text.lines().count(), 2, "a checkpoint and ONE record: {text}");
        assert!(!text.contains("the secret note text"), "{text}");
        assert_eq!(live(&d).last().unwrap()["object"].as_str(), Some(forged));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn identifiers_are_cut_to_a_bound_on_a_character_boundary() {
        let d = dir("bound");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let path = "é".repeat(40_000);
        call(&console(&a), "write_file", json!({ "path": path, "content": "abc" }));
        let o = live(&d).last().unwrap()["object"].as_str().unwrap().to_string();
        assert!(o.len() <= MAX_IDENT + '…'.len_utf8(), "{} bytes", o.len());
        assert!(o.ends_with('…'));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// §5.1: for `write_file`, the path, the size and a SHA-256 — never the
    /// content.
    #[test]
    fn a_file_write_is_recorded_by_size_and_hash() {
        let d = dir("write");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        call(&console(&a), "write_file", json!({ "path": "/r/AGENTS.md", "content": "be careful\n" }));
        let l = live(&d).last().unwrap().clone();
        assert_eq!(l["cmd"].as_str(), Some("write_file"));
        assert_eq!(l["object"].as_str(), Some("/r/AGENTS.md"));
        assert_eq!(l["detail"], json!({ "bytes": 11, "sha256": sha256_hex(b"be careful\n") }));
        assert!(!std::fs::read_to_string(d.join(FILE)).unwrap().contains("be careful"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The row's own capability decides (§5.1): a read is not recorded, a
    /// `write` row is, with its outcome and time, and so is a console act,
    /// whose row declares no capability at all.
    #[test]
    fn reads_are_not_recorded_and_every_other_row_is() {
        let d = dir("which");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        assert!(begin(&c, "list_workspace", &args(json!({}))).is_none());
        assert!(begin(&c, "read_file", &args(json!({ "path": "/x" }))).is_none());
        let p = begin(&c, "set_lifecycle", &args(json!({ "repo": "/r", "slug": "s", "lifecycle": "parked" }))).unwrap();
        c.end(p, Outcome::Err);
        let p = begin(&c, "update_cli", &args(json!({}))).unwrap();
        c.end(p, Outcome::Ok(&Value::Null));
        let l = live(&d);
        let tail: Vec<_> = l[1..].iter().map(|r| (r["kind"].as_str(), r["cmd"].as_str(), r["cap"].as_str(), r["outcome"].as_str())).collect();
        assert_eq!(
            tail,
            vec![(Some("call"), Some("set_lifecycle"), Some("write"), Some("err")), (Some("call"), Some("update_cli"), None, Some("ok"))]
        );
        assert!(l[1]["ms"].as_u64().is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_harness_update_records_tool_and_result_without_output() {
        let d = dir("harness-update");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let p = begin(&c, "update_harness", &args(json!({ "tool": "pi" }))).unwrap();
        c.end(p, Outcome::Ok(&json!({ "ok": false, "code": 42, "output": "SECRET-PAYLOAD" })));
        let record = live(&d).last().unwrap().clone();
        assert_eq!(record["cmd"], json!("update_harness"));
        assert_eq!(record["cap"], json!("admin"));
        assert_eq!(record["detail"], json!({ "tool": "pi", "exit_code": 42 }));
        assert_eq!(record["outcome"], json!("err"));
        assert!(!std::fs::read_to_string(d.join(FILE)).unwrap().contains("SECRET-PAYLOAD"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_harness_restart_records_tool_force_and_counts_only() {
        let d = dir("harness-restart");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let p = begin(&c, "restart_harness_sessions", &args(json!({ "tool": "claude", "force": true }))).unwrap();
        let answer = json!({
            "tool": "claude", "force": true, "restarted": 2, "skipped": 1, "failed": 0, "mains": ["SECRET-PROJECT"],
            "results": [{ "project": "/x/SECRET-PROJECT", "slug": "(main)", "session": "SECRET-SESSION", "outcome": "restarted" }],
        });
        c.end(p, Outcome::Ok(&answer));
        let record = live(&d).last().unwrap().clone();
        assert_eq!(record["cmd"], json!("restart_harness_sessions"));
        assert_eq!(record["cap"], json!("admin"));
        assert_eq!(record["detail"], json!({ "tool": "claude", "force": true, "restarted": 2, "skipped": 1, "failed": 0 }));
        assert_eq!(record["outcome"], json!("ok"));
        let text = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!text.contains("SECRET"), "{text}");
        let p = begin(&c, "restart_harness_sessions", &args(json!({ "tool": "codex" }))).unwrap();
        c.end(p, Outcome::Err);
        assert_eq!(live(&d).last().unwrap()["detail"], json!({ "tool": "codex", "force": false }));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A registered project `a` with a place `feat` and a file, as the
    /// resolver's world sees it.
    fn project(tag: &str) -> (PathBuf, String, Fixture) {
        let top = scratch(&format!("audit-{tag}"));
        let a = top.join("a");
        git_repo(&a);
        std::fs::create_dir_all(a.join(".worktrees/feat")).unwrap();
        std::fs::create_dir_all(a.join("src")).unwrap();
        std::fs::write(a.join("src/lib.rs"), "x").unwrap();
        let root = s(&a);
        (top, root.clone(), Fixture { roots: vec![root], panes: vec![] })
    }

    /// The resolver's refusals reach the log from the branch that makes them
    /// (`dispatch::call_in_seen`), each with its kind and the words the caller
    /// is not told: a write naming an unregistered project, a client-local
    /// row, a name no row has — and the stale close, which its caller is
    /// answered `ok` for. The console's ordinary miss on a read is not one.
    #[test]
    fn the_resolvers_refusals_are_recorded_where_it_makes_them() {
        let (top, root, w) = project("refuse");
        let d = dir("refuse");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let cx = call_as(Caller::console(), Arc::new(NoDevices));
        let r = through(&cx, &c, &w, "set_note", json!({ "repo": "/not/registered", "slug": "feat", "note": "the secret note" }));
        assert!(r.is_err(), "{r:?}");
        assert_eq!(through(&cx, &c, &w, "copy_text", json!({ "text": "clipboard secret" })), Err(json!("client-local")));
        assert!(through(&cx, &c, &w, "no_such_cmd_at_all", json!({})).is_err());
        assert!(through(&cx, &c, &w, "read_file", json!({ "path": format!("{root}/no-brief-yet.md") })).is_err());
        assert_eq!(through(&cx, &c, &w, "term_close", json!({ "id": 7 })), Ok(Value::Null), "the stale close is still ok");
        let l = live(&d);
        let tail: Vec<_> = l[1..].iter().map(|r| (r["kind"].as_str(), r["cmd"].as_str(), r["detail"]["reason"].as_str())).collect();
        assert_eq!(
            tail,
            vec![
                (Some("refused"), Some("set_note"), Some("not-found")),
                (Some("refused"), Some("copy_text"), Some("client-local")),
                (Some("refused"), Some("unknown"), Some("unknown command")),
                (Some("refused"), Some("term_close"), Some("not-owned")),
            ],
            "{l:#?}"
        );
        assert_eq!(l[1]["detail"]["why"].as_str(), Some("not a registered project: /not/registered"));
        assert_eq!((l[1]["cap"].as_str(), l[1]["project"].as_str(), l[1]["object"].as_str()), (Some("write"), Some("/not/registered"), Some("feat")));
        assert_eq!((l[4]["detail"]["answered"].as_str(), l[4]["cap"].as_str(), l[4]["object"].as_str()), (Some("ok"), Some("stream"), Some("7")));
        assert!(l[1..].iter().all(|r| r["outcome"] == "refused" && r["principal"] == "owner" && r["device"] == "loopback"), "{l:#?}");
        let text = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!text.contains("the secret note") && !text.contains("clipboard secret"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// An admitted call names the project its objects RESOLVED to, not one
    /// spelled in an argument: a file write is its owning project's, though
    /// no project argument was sent, and its object is the canonical path the
    /// resolver checked and the body was handed.
    #[test]
    fn an_admitted_call_names_the_project_the_resolver_found() {
        let (top, root, w) = project("admit");
        let d = dir("admit");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let cx = call_as(Caller::console(), Arc::new(NoDevices));
        let _ = through(&cx, &c, &w, "write_file", json!({ "path": format!("{root}/./src/../src/lib.rs"), "content": "y" }));
        let last = live(&d).last().unwrap().clone();
        assert_eq!(last["kind"].as_str(), Some("call"), "{last}");
        assert_eq!((last["cmd"].as_str(), last["cap"].as_str()), (Some("write_file"), Some("write")), "{last}");
        assert_eq!(last["project"].as_str(), Some(root.as_str()), "{last}");
        assert_eq!(last["object"], json!(format!("{root}/src/lib.rs")), "{last}");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// A paired device's records name it — principal and its own device id —
    /// and every refusal it meets is recorded, a scope miss on a read
    /// included: for a device that is the probe the log is kept for.
    #[test]
    fn a_devices_refusals_name_it_and_include_its_misses() {
        let (top, root, w) = project("device");
        let d = dir("device");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let mut reg = Devices::default();
        let g = Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::only([root.clone()]) };
        reg.devices.insert(DeviceId::new("d_phone"), (PrincipalId::owner(), g));
        let phone = Caller::paired(PrincipalId::owner(), DeviceId::new("d_phone"));
        let cx = call_as(phone.clone(), Arc::new(reg));
        let c = ConnAudit::new(a.clone(), 9, Some("100.101.7.3".into()), phone);
        assert_eq!(through(&cx, &c, &w, "set_note", json!({ "repo": root, "slug": "feat", "note": "x" })), Err(json!("denied")));
        assert!(through(&cx, &c, &w, "read_file", json!({ "path": "/etc/hosts" })).is_err());
        let l = live(&d);
        let tail: Vec<_> = l[1..].iter().map(|r| (r["cmd"].as_str(), r["detail"]["reason"].as_str(), r["principal"].as_str(), r["device"].as_str())).collect();
        assert_eq!(
            tail,
            vec![
                (Some("set_note"), Some("denied"), Some("owner"), Some("d_phone")),
                (Some("read_file"), Some("not-found"), Some("owner"), Some("d_phone")),
            ],
            "{l:#?}"
        );
        assert_eq!(l[1]["detail"]["why"].as_str(), Some("set_note needs `write`"));
        assert_eq!(l[2]["peer"].as_str(), Some("100.101.7.3"));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// The device-lane cap (§6, LLM10) is the host refusing, not a body that
    /// failed: with four device-launched lanes live, each launch row a device
    /// sends is recorded `refused` with reason `device-lanes` and the live
    /// list the device is not told, and there is no `call` record for it.
    /// Its project and object are the resolver's canonical values, as an
    /// admitted launch's are — the console's `open_place`, which the cap never
    /// meets, is a call that failed in its body.
    #[test]
    fn a_device_launch_over_the_lane_cap_is_recorded_as_a_refusal() {
        use super::super::provenance::{ERR_DEVICE_LANES, LAUNCH_ROWS};
        use worktrees_core::store::{self, By, LaunchedBy};
        let (top, root, mut w) = project("lanes");
        let phone = Caller::paired(PrincipalId::owner(), DeviceId::new("d_phone"));
        for slug in ["l1", "l2", "l3", "l4"] {
            let dir = Path::new(&root).join(".worktrees").join(slug);
            std::fs::create_dir_all(&dir).unwrap();
            let by = LaunchedBy { by: By::of(&phone), cross_project: None };
            store::edit(&root, slug, |d| d.launched_by = Some(by)).unwrap();
            w.panes.push((format!("p-{slug}"), s(&dir), "claude".into()));
        }
        let mut reg = Devices::default();
        let g = Grant { capabilities: Caps::of(&[Capability::Read, Capability::Write]), projects: Projects::All };
        reg.devices.insert(DeviceId::new("d_phone"), (PrincipalId::owner(), g));
        let d = dir("lanes");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = ConnAudit::new(a.clone(), 9, Some("100.101.7.3".into()), phone.clone());
        let cx = call_as(phone, Arc::new(reg));
        // No such harness: a launch that got past the cap would fail in its
        // body before it reached git or tmux.
        let launch = json!({ "repo": format!("{root}/."), "slug": "feat", "branch": "x", "provider": "no-such-harness" });
        for cmd in LAUNCH_ROWS {
            assert_eq!(through(&cx, &c, &w, cmd, launch.clone()), Err(json!(ERR_DEVICE_LANES)), "{cmd}");
        }
        let con = call_as(Caller::console(), Arc::new(NoDevices));
        assert!(through(&con, &console(&a), &w, "open_place", launch).is_err());
        let l = live(&d);
        let got: Vec<_> =
            l[1..].iter().map(|r| (r["kind"].as_str(), r["cmd"].as_str(), r["outcome"].as_str(), r["detail"]["reason"].as_str())).collect();
        assert_eq!(
            got,
            vec![
                (Some("refused"), Some("new_place"), Some("refused"), Some("device-lanes")),
                (Some("refused"), Some("open_place"), Some("refused"), Some("device-lanes")),
                (Some("refused"), Some("rules_review"), Some("refused"), Some("device-lanes")),
                (Some("call"), Some("open_place"), Some("err"), None),
            ],
            "{l:#?}"
        );
        let why = l[1]["detail"]["why"].as_str().unwrap_or_default();
        assert!(why.starts_with("device lanes live: ") && why.contains(&format!("{root}:l4")), "{why}");
        assert!(l[1..4].iter().all(|r| r["device"] == "d_phone" && r["cap"] == "write"), "{l:#?}");
        assert!(l[1..].iter().all(|r| r["project"].as_str() == Some(root.as_str())), "canonical, not `{root}/.`: {l:#?}");
        assert_eq!((l[2]["object"].as_str(), l[4]["object"].as_str()), (Some("feat"), Some("feat")));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// A CmdResult-shaped answer is `Ok` on the wire whether or not the act
    /// happened, so its record reads the answer's own `ok`: a `new_place` its
    /// body refuses (a `-`-led branch, R3) — or a device launch core would not
    /// start without its `launched_by` — is an admitted call recorded `err`.
    #[test]
    fn a_body_that_answers_ok_false_is_recorded_err() {
        let (top, root, w) = project("okfalse");
        let d = dir("okfalse");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let cx = call_as(Caller::console(), Arc::new(NoDevices));
        let r = through(&cx, &console(&a), &w, "new_place", json!({ "repo": root, "branch": "--all" })).unwrap();
        assert_eq!(r["ok"], json!(false), "the caller is answered as the body answered: {r}");
        let last = live(&d).last().unwrap().clone();
        assert_eq!((last["kind"].as_str(), last["cmd"].as_str(), last["outcome"].as_str()), (Some("call"), Some("new_place"), Some("err")), "{last}");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// A refusal's own words are left out where they can hold an argument's
    /// contents: serde quotes a malformed value, and a refused fetch can
    /// quote its URL, credential and all.
    #[test]
    fn a_refusal_that_would_quote_an_argument_keeps_only_its_kind() {
        let d = dir("why");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        for (kind, words) in [
            (RefusalKind::BadArgs, "invalid args `index`: invalid type: string \"a-secret\", expected u32"),
            (RefusalKind::LocalFetch, "not a URL: \"https://user:a-secret@host\""),
        ] {
            c.refused(row("clone_project"), &args(json!({})), &Refusal { kind, detail: words.into() });
        }
        let text = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!text.contains("a-secret"), "{text}");
        let reasons: Vec<_> = live(&d)[1..].iter().map(|r| r["detail"].clone()).collect();
        assert_eq!(reasons, vec![json!({ "reason": "bad-args" }), json!({ "reason": "local-fetch" })]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// §5.3's alert is for the person at the host: every event this file
    /// emits is projected to the console alone, whatever a device's scope.
    #[test]
    fn the_audits_events_reach_the_console_only() {
        let shipped = include_str!("audit.rs").split("\n#[cfg(test)]\nmod tests {").next().unwrap();
        let emitted: Vec<&str> = shipped.split("emit(\"").skip(1).map(|p| p.split('"').next().unwrap()).collect();
        assert_eq!(emitted, vec!["audit:alert"]);
        let phone = Caller::paired(PrincipalId::owner(), DeviceId::new("d_phone"));
        for e in emitted {
            assert_eq!(scope::EVENTS.iter().find(|(n, _)| *n == e).map(|(_, h)| *h), Some(scope::Event::Console), "{e}");
            assert_eq!(scope::event(e, &json!({}), &phone, &Grant::everything(), &mut Vec::new), None, "{e}");
            assert!(scope::event(e, &json!({}), &Caller::console(), &Grant::everything(), &mut Vec::new).is_some(), "{e}");
        }
    }

    /// Streams: an open and a close, the writes in between totalled into the
    /// close — not one record per keystroke.
    #[test]
    fn stream_writes_are_totalled_into_the_close() {
        let d = dir("stream");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let p = begin(&c, "term_open", &args(json!({ "session": "wt-x", "cols": 80, "rows": 24, "on_bytes": 1 }))).unwrap();
        c.end(p, Outcome::Ok(&json!(4)));
        for data in [json!([104, 105]), json!([10]), json!([1, 2, 3])] {
            assert!(begin(&c, "term_write", &args(json!({ "id": 4, "data": data }))).is_none());
        }
        assert!(begin(&c, "term_resize", &args(json!({ "id": 4, "cols": 90, "rows": 30 }))).is_none());
        call(&c, "term_close", json!({ "id": 4 }));
        let l = live(&d);
        assert_eq!(l.len(), 3, "a checkpoint, the open and the close: {l:?}");
        assert_eq!((l[1]["detail"]["event"].as_str(), l[1]["object"].as_str()), (Some("opened"), Some("wt-x")));
        assert_eq!(l[1]["detail"]["attach"], json!(4));
        assert_eq!(l[2]["detail"]["event"].as_str(), Some("closed"));
        assert_eq!((l[2]["detail"]["bytes_written"].as_u64(), l[2]["detail"]["writes"].as_u64()), (Some(6), Some(3)));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// An idea conversation's terminal is a stream too, opened by a console
    /// row: its open names the conversation, and its keystrokes are totalled
    /// into its close, never one record each.
    #[test]
    fn an_idea_terminals_open_and_close_are_records_and_its_keys_are_totalled() {
        let d = dir("idea-stream");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let p = begin(&c, "idea_term_open", &args(json!({ "id": "01IDEA", "conv": "01CONV", "cols": 80, "rows": 24, "on_bytes": 1 }))).unwrap();
        c.end(p, Outcome::Ok(&json!(6)));
        assert!(begin(&c, "term_write", &args(json!({ "id": 6, "data": [104, 105] }))).is_none());
        call(&c, "term_close", json!({ "id": 6 }));
        let l = live(&d);
        assert_eq!(l.len(), 3, "a checkpoint, the open and the close: {l:?}");
        assert_eq!((l[1]["kind"].as_str(), l[1]["detail"]["event"].as_str()), (Some("stream"), Some("opened")));
        assert_eq!((l[1]["detail"]["conv"].as_str(), l[1]["detail"]["attach"].as_u64()), (Some("01CONV"), Some(6)));
        assert_eq!((l[2]["detail"]["event"].as_str(), l[2]["detail"]["bytes_written"].as_u64()), (Some("closed"), Some(2)));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The security review's finding: traffic to attaches this connection
    /// never opened — made-up ids, made-up shells, writes the body refuses —
    /// starts no tally, so a client cannot grow the map; and the map of the
    /// ones it did open is capped.
    #[test]
    fn only_attaches_this_connection_opened_are_tallied_and_the_tally_is_capped() {
        let d = dir("tally-cap");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        for id in 0..1000 {
            assert!(begin(&c, "term_write", &args(json!({ "id": id, "data": [1] }))).is_none());
            let shell = json!({ "repo": format!("/r{id}"), "slug": "s", "index": 0, "data": [1] });
            assert!(begin(&c, "shell_write", &args(shell)).is_none());
        }
        assert_eq!(guard(&c.streams).len(), 0);
        for id in 0..(MAX_TALLIES + 10) {
            let p = begin(&c, "term_open", &args(json!({ "session": "wt-x", "cols": 80, "rows": 24, "on_bytes": 1 }))).unwrap();
            c.end(p, Outcome::Ok(&json!(id)));
        }
        assert_eq!(guard(&c.streams).len(), MAX_TALLIES);
        assert_eq!(live(&d).last().unwrap()["detail"]["tallied"], json!(false));
        // A detail value is never a client's raw value: an `index` that is
        // not a number is left out, not copied in at whatever size it came.
        let p = begin(&c, "shell_open", &args(json!({ "repo": "/r", "slug": "s", "index": "9".repeat(100_000) }))).unwrap();
        c.end(p, Outcome::Err);
        let last = raw_lines(&d.join(FILE)).pop().unwrap();
        assert!(last.len() < 4096, "{} bytes", last.len());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_disconnect_closes_every_attach_still_held() {
        let d = dir("disconnect");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let shell = json!({ "repo": "/r", "slug": "s", "index": 0, "cols": 80, "rows": 24, "on_bytes": 2 });
        let p = begin(&c, "shell_open", &args(shell)).unwrap();
        c.end(p, Outcome::Ok(&json!({ "replay": 0 })));
        assert!(begin(&c, "shell_write", &args(json!({ "repo": "/r", "slug": "s", "index": 0, "data": [97, 98] }))).is_none());
        c.disconnected();
        let last = live(&d).last().unwrap().clone();
        assert_eq!((last["detail"]["event"].as_str(), last["detail"]["how"].as_str()), (Some("closed"), Some("disconnect")), "{last}");
        assert_eq!(last["detail"]["bytes_written"].as_u64(), Some(2));
        assert_eq!((last["project"].as_str(), last["object"].as_str()), (Some("/r"), Some("s")));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A flood of failed handshakes is ONE record when it begins and one when
    /// it ends, with the count — and, past the threshold, one alert, which is
    /// also emitted to the host.
    #[test]
    fn failed_handshakes_are_an_episode_and_alert_past_the_threshold() {
        let d = dir("episode");
        let host = Arc::new(Catch::default());
        let (a, _) = Audit::open(&d, Some(host.clone()), Fleet::none());
        for i in 0..(AUTH_ALERT_AT + 5) {
            a.auth_failed(if i % 2 == 0 { "handshake" } else { "deadline" }, i, Some("127.0.0.1".into()));
        }
        a.stopped();
        let l = live(&d);
        let kinds: Vec<&str> = l.iter().map(|r| r["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, vec!["checkpoint", "auth", "alert", "auth", "lifecycle"], "{l:?}");
        assert_eq!(l[1]["detail"]["episode"].as_str(), Some("began"));
        assert_eq!(l[2]["detail"]["count"].as_u64(), Some(AUTH_ALERT_AT));
        assert_eq!(l[3]["detail"]["count"].as_u64(), Some(AUTH_ALERT_AT + 5));
        assert_eq!(l[3]["detail"]["reasons"], json!({ "deadline": 12, "handshake": 13 }));
        let emitted = host.0.lock().unwrap();
        assert_eq!(emitted.len(), 1, "{emitted:?}");
        assert_eq!(emitted[0].0, "audit:alert");
        assert_eq!(emitted[0].1["alert"].as_str(), Some("auth_failures"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// What is recorded is the table's capability column, with nothing kept
    /// beside it but the stream sets — so those must name stream rows, or a
    /// renamed one turns keystrokes into records. Every row a request can
    /// reach is a record but the reads and the traffic.
    #[test]
    fn what_is_recorded_is_the_tables_capability_column() {
        use super::super::dispatch::{Exposure, TABLE};
        for n in STREAM_OPEN.iter().chain(STREAM_CLOSE).chain(STREAM_TRAFFIC) {
            assert_eq!(row(n).cap, Some(Capability::Stream), "{n}");
        }
        for n in CONSOLE_STREAM_OPEN {
            assert_eq!((row(n).exposure, row(n).cap), (Exposure::HostConsole, None), "{n}");
        }
        let reads = TABLE.iter().filter(|r| r.cap == Some(Capability::Read)).count();
        let quiet: Vec<&str> = TABLE.iter().filter(|r| r.exposure != Exposure::ClientLocal && !recorded(r)).map(|r| r.name).collect();
        // The guest reads (group chat §2's trap): every one of `GUEST_READS`
        // is in the table now, PRs B's and C's rows included.
        let guest_reads: Vec<&str> = dispatch::GUEST_READS.iter().copied().filter(|n| super::super::dispatch::row(n).is_some()).collect();
        assert_eq!(guest_reads, dispatch::GUEST_READS.to_vec());
        assert_eq!(quiet.len(), reads + STREAM_TRAFFIC.len() + CONSOLE_READS.len() + guest_reads.len() + CONSOLE_PRESENCE.len(), "{quiet:?}");
        // The console reads are console rows that exist: a renamed one would
        // make an idea chat act silent.
        for n in CONSOLE_READS.iter().chain(CONSOLE_PRESENCE) {
            assert_eq!(row(n).exposure, Exposure::HostConsole, "{n}");
        }
        // A guest read is a guest row: a renamed one, or one moved off
        // `guest`, must not keep a silence it no longer earns.
        for n in &guest_reads {
            assert_eq!(row(n).cap, Some(Capability::Guest), "{n}");
        }
        assert!(recorded(row("update_cli")) && recorded(row("ui_events_append")), "a console or loopback row declares no capability");
    }

    /// `note_visit` writes only the person's own visit log, and a visible
    /// window sends one every few minutes: a hash-chained record each time
    /// would be hundreds of lines a day about nothing but presence. It is
    /// the console's alone (the body refuses anyone else), so it is quiet by
    /// name, and stays a console row.
    #[test]
    fn a_visit_is_not_an_audit_record() {
        use super::super::dispatch::Exposure;
        assert_eq!(row("note_visit").exposure, Exposure::HostConsole);
        assert!(!recorded(row("note_visit")), "the person's own presence is not an act");
    }

    /// The one remove that can destroy commits records, BEFORE it runs, the
    /// branch and its tip: `git branch <name> <sha>` brings it back.
    #[test]
    fn removing_a_place_with_its_branch_records_the_tip() {
        let d = dir("tip");
        let repo = d.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |dir: &Path, a: &[&str]| {
            let o = std::process::Command::new("git").arg("-C").arg(dir).args(a).output().unwrap();
            assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).trim().to_string()
        };
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "one"]);
        git(&repo, &["worktree", "add", "-q", "-b", "feat/x", ".worktrees/feat-x"]);
        let tip = git(&repo, &["rev-parse", "feat/x"]);
        let repo_s = std::fs::canonicalize(&repo).unwrap().to_string_lossy().into_owned();
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        let p = begin(&c, "remove_place", &args(json!({ "repo": repo_s, "slug": "feat-x", "del_branch": true, "force": true }))).unwrap();
        c.end(p, Outcome::Ok(&Value::Null));
        let l = live(&d).last().unwrap().clone();
        assert_eq!(l["detail"], json!({ "del_branch": true, "force": true, "branch": "feat/x", "tip": tip }), "{l}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A panic while the writer's lock was held must not take the log — or,
    /// through `conn::answer`, every later reply — down with it.
    #[test]
    fn a_poisoned_lock_does_not_stop_the_log() {
        let d = dir("poison");
        let a = some_records(&d, 1);
        let a2 = a.clone();
        let _ = std::thread::spawn(move || {
            let _held = a2.st.lock().unwrap();
            panic!("a panic with the audit lock held");
        })
        .join();
        assert!(a.st.is_poisoned());
        let c = console(&a);
        call(&c, "set_note", json!({ "repo": "/r", "slug": "after", "note": "x" }));
        assert_eq!(live(&d).last().unwrap()["object"].as_str(), Some("after"));
        assert!(a.healthy());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `healthy()` is what a remote request will be refused on: true for a
    /// log that is open, fit and has lost nothing.
    #[test]
    fn healthy_is_open_fit_and_nothing_lost() {
        let d = dir("healthy");
        let a = some_records(&d, 1);
        assert!(a.healthy());
        a.fail_writes(1, 0);
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        assert!(!a.healthy());
        let _ = std::fs::remove_dir_all(&d);
    }

    // ── devices (§5.1) and their budgets ────────────────────────────────────

    use super::super::devices::{DisabledReason, Enrollment, Expiry, Platform};
    use super::super::pairing::Ended;

    fn owner_subject(d: &str) -> Subject {
        Subject { principal: PrincipalId::owner(), device: DeviceId::new(d) }
    }

    fn fields(d: &str) -> SecurityFields {
        SecurityFields {
            principal: PrincipalId::owner(),
            device: DeviceId::new(d),
            spki_sha256: "a".repeat(64),
            stepup_spki_sha256: None,
            stepup_required: false,
            caps: Caps::of(&[Capability::Read]),
            projects: Projects::All,
            expiry: Expiry::default(),
            disabled: None,
            revoked_at: None,
        }
    }

    fn phone_caller() -> Caller {
        Caller::paired(PrincipalId::owner(), DeviceId::new("d_phone"))
    }

    /// A paired device's connection, as the remote listener will make one.
    fn phone(a: &Arc<Audit>, conn: u64) -> ConnAudit {
        ConnAudit::new(a.clone(), conn, Some("100.64.0.2".into()), phone_caller())
    }

    /// The comparison code the pairing event carries, which no line may.
    const CODE: &str = "864213";

    /// One of every event the registry fires, and the record each must make
    /// (kind, `detail.event`) — a `match`, so an event the registry gains
    /// fails to compile here until it has a record.
    fn every_event() -> Vec<(DeviceEvent, &'static str, Option<&'static str>)> {
        use DeviceEvent as E;
        let peer = Actor::Device { principal: PrincipalId::owner(), device: DeviceId::new("d_peer") };
        let grant = Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All };
        let events = vec![
            E::PairingOpened { for_principal: PrincipalId::owner(), expires_at: 1_800_000_000, grant: grant.clone(), expiry: Expiry::default() },
            E::PairingAttempt { for_principal: PrincipalId::owner(), peer: "100.64.0.9".into() },
            E::PairingPending { name: "Phone".into(), platform: Platform::Ios, code: CODE.into(), peer: "100.64.0.9".into() },
            E::PairingDecided { allow: true },
            E::Enrolled { subject: owner_subject("d_new"), name: "Phone".into(), platform: Platform::Ios, fields: fields("d_new") },
            E::PairingClosed { ended: Ended::Paired, device: Some(DeviceId::new("d_new")) },
            E::ExpiryChanged { subject: owner_subject("d_new"), from: Expiry::default(), to: Expiry::Never },
            E::StepupChanged { subject: owner_subject("d_new"), required: false },
            E::Renamed { subject: owner_subject("d_new"), from: "Phone".into(), to: "Work phone".into() },
            E::ScopeChanged { subject: owner_subject("d_new"), by: peer.clone(), from: grant.clone(), to: Grant::nothing(), widened: false, reduced: true },
            E::Disabled { subject: owner_subject("d_new"), reason: DisabledReason::Idle, by: Actor::Serve },
            E::Enabled { subject: owner_subject("d_new") },
            E::Revoked { subject: owner_subject("d_new"), by: peer },
            E::IdentityRotated { pin: "b".repeat(64) },
            E::Unreadable { why: "devices.json does not parse".into() },
            E::Reloaded,
            E::Forgotten { subject: owner_subject("d_gone") },
            E::NewAddressClass { subject: owner_subject("d_new"), from: "cgnat".into(), to: "rfc1918".into() },
            E::ConnectRefused { subject: Some(owner_subject("d_new")), spki_sha256: "a".repeat(64), why: ConnectRefusal::Revoked, peer: None },
            E::PushTokenDropped { subject: owner_subject("d_new"), why: "unregistered" },
            E::PushSecurityChanged { subject: owner_subject("d_new"), allowed: true },
        ];
        events
            .into_iter()
            .map(|e| {
                let (kind, event) = match &e {
                    E::Enrolled { .. } => ("device", Some("enrolled")),
                    E::Revoked { .. } => ("device", Some("revoked")),
                    E::Disabled { .. } => ("device", Some("disabled")),
                    E::Enabled { .. } => ("device", Some("enabled")),
                    E::ExpiryChanged { .. } => ("device", Some("expiry_changed")),
                    E::StepupChanged { .. } => ("device", Some("stepup_changed")),
                    E::Renamed { .. } => ("device", Some("renamed")),
                    E::ScopeChanged { .. } => ("device", Some("scope_changed")),
                    E::IdentityRotated { .. } => ("device", Some("identity_rotated")),
                    E::Forgotten { .. } => ("device", Some("forgotten")),
                    E::Unreadable { .. } => ("device", Some("unreadable")),
                    E::Reloaded => ("device", Some("reloaded")),
                    E::NewAddressClass { .. } => ("device", Some("new_address_class")),
                    E::ConnectRefused { .. } => ("auth", None),
                    E::PushTokenDropped { .. } => ("device", Some("push_token_dropped")),
                    E::PushSecurityChanged { .. } => ("device", Some("push_security_changed")),
                    E::PairingOpened { .. } => ("pairing", Some("opened")),
                    E::PairingAttempt { .. } => ("pairing", Some("attempt")),
                    E::PairingPending { .. } => ("pairing", Some("verified")),
                    E::PairingDecided { .. } => ("pairing", Some("decided")),
                    E::PairingClosed { .. } => ("pairing", Some("closed")),
                };
                (e, kind, event)
            })
            .collect()
    }

    /// §5.1's device and pairing records: every event the registry fires is
    /// a record of its own, naming the device it is about in
    /// `detail.subject`, its actor in the actor fields (`by` for serve's own
    /// acts), a pairing's principal in `detail.for_principal` — and §5.3's
    /// alerts are alert records too, emitted to the host.
    #[test]
    fn every_device_event_is_a_record_naming_its_subject() {
        let d = dir("devev");
        let host = Arc::new(Catch::default());
        let (a, _) = Audit::open(&d, Some(host.clone()), Fleet::none());
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        for (e, kind, event) in every_event() {
            let before = live(&d).len();
            a.device_event(&e);
            let new = live(&d)[before..].to_vec();
            let r = new.first().unwrap_or_else(|| panic!("{e:?} wrote no record"));
            assert_eq!(r["kind"].as_str(), Some(kind), "{e:?}: {r}");
            if let Some(ev) = event {
                assert_eq!(r["detail"]["event"].as_str(), Some(ev), "{e:?}: {r}");
            }
            if let Some(s) = serde_json::to_value(&e).unwrap().get("subject").filter(|s| !s.is_null()) {
                assert_eq!(&r["detail"]["subject"], s, "{e:?}: the subject: {r}");
            }
            if kind == "pairing" {
                assert_eq!(r["detail"]["for_principal"], json!("owner"), "{e:?}: {r}");
            }
            assert_eq!(new.iter().any(|l| l["kind"] == "alert"), e.alerts(), "{e:?}: its alert: {new:?}");
        }
        let l = live(&d);
        let rec = |ev: &str| l.iter().find(|r| r["detail"]["event"] == json!(ev)).cloned().unwrap();
        assert_eq!((rec("revoked")["principal"].as_str(), rec("revoked")["device"].as_str()), (Some("owner"), Some("d_peer")), "a device acted");
        assert_eq!((rec("disabled")["principal"].clone(), rec("disabled")["detail"]["by"].clone()), (Value::Null, json!({ "kind": "serve" })));
        assert_eq!((rec("enrolled")["device"].as_str(), rec("enrolled")["detail"]["fields"]["spki_sha256"].clone()), (Some("loopback"), json!("a".repeat(64))));
        assert_eq!((rec("attempt")["peer"].as_str(), rec("attempt")["principal"].clone()), (Some("100.64.0.9"), Value::Null), "before any authentication");
        assert_eq!(rec("closed")["detail"]["subject"], json!({ "principal": "owner", "device": "d_new" }));
        let renamed = rec("renamed");
        assert_eq!(
            (renamed["device"].as_str(), renamed["detail"]["from"].as_str(), renamed["detail"]["to"].as_str()),
            (Some("loopback"), Some("Phone"), Some("Work phone")),
            "the console renamed it: {renamed}"
        );
        let knock = l.iter().find(|r| r["kind"] == "auth").unwrap();
        assert_eq!((knock["detail"]["reason"].as_str(), knock["detail"]["subject"]["device"].as_str()), (Some("revoked"), Some("d_new")), "{knock}");
        let emitted = host.0.lock().unwrap();
        assert!(emitted.iter().all(|(n, _)| n == "audit:alert"), "{emitted:?}");
        assert_eq!(emitted.len(), every_event().iter().filter(|(e, ..)| e.alerts()).count(), "{emitted:?}");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The comparison code is for the host's dialog, never a record — and no
    /// pairing record can name the link or its secret, which no event holds.
    #[test]
    fn the_comparison_code_never_reaches_the_log() {
        let d = dir("devcode");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        for (e, ..) in every_event() {
            a.device_event(&e);
        }
        let text = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!text.contains(CODE), "{text}");
        assert!(text.contains("\"verified\""), "the attempt that carried it is recorded: {text}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// §5.1's checkpoint carries every unrevoked device's security fields —
    /// at genesis and at every rotation — read from the registry as it
    /// stands, so §5.2 never needs a file rotation removed.
    #[test]
    fn the_checkpoint_carries_every_unrevoked_device() {
        let d = dir("devcheck");
        let reg = Arc::new(DeviceRegistry::in_memory());
        let enroll = |pin: char, name: &str| {
            let e = Enrollment {
                principal: PrincipalId::owner(),
                name: name.into(),
                platform: Platform::Macos,
                spki_sha256: pin.to_string().repeat(64),
                stepup_spki_sha256: None,
                grant: Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All },
                expiry: Expiry::default(),
                addr: None,
            };
            reg.enroll(e, now()).unwrap()
        };
        let kept = enroll('c', "Mac");
        let gone = enroll('d', "Old Mac");
        reg.revoke(&Caller::console(), &Grant::everything(), &gone.id, now()).unwrap();
        let (a, _) = Audit::open_with(&d, None, Fleet::of(&reg), 900);
        let c = console(&a);
        for i in 0..20 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        let want = json!([kept.security()]);
        let mut seen = 0;
        for n in [FILE.to_string(), rotated_name(1), rotated_name(2)] {
            let first = &file_lines(&d.join(&n))[0];
            assert_eq!(first["kind"].as_str(), Some("checkpoint"), "{n}");
            assert_eq!(first["detail"]["devices"], want, "{n}: {first}");
            seen += 1;
        }
        assert_eq!(seen, 3);
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The writer's lock order: an event the registry fires while serve
    /// rotates the log reads the registry from under the log's lock. A
    /// registry change made by a THIRD thread at the same time must not
    /// deadlock with either.
    #[test]
    fn registry_events_and_rotation_checkpoints_do_not_deadlock() {
        let d = dir("devlock");
        let reg = Arc::new(DeviceRegistry::in_memory());
        let (a, _) = Audit::open_with(&d, None, Fleet::of(&reg), 2000);
        a.hear(&reg);
        let (tx, rx) = std::sync::mpsc::channel();
        let (r2, a2) = (reg.clone(), a.clone());
        std::thread::spawn(move || {
            for i in 0..50u8 {
                let e = Enrollment {
                    principal: PrincipalId::owner(),
                    name: format!("Mac {i}"),
                    platform: Platform::Macos,
                    spki_sha256: format!("{i:02x}").repeat(32),
                    stepup_spki_sha256: None,
                    grant: Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All },
                    expiry: Expiry::default(),
                    addr: None,
                };
                if let Ok(rec) = r2.enroll(e, now()) {
                    let _ = r2.revoke(&Caller::console(), &Grant::everything(), &rec.id, now());
                }
                call(&console(&a2), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
            }
            tx.send(()).unwrap();
        });
        rx.recv_timeout(Duration::from_secs(30)).expect("registry events and checkpoints deadlocked");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The `budget` records of `d`'s live file and the rotated ones.
    fn budget_lines(d: &Path) -> Vec<Value> {
        let mut all = Vec::new();
        for n in (1..KEEP).rev().map(rotated_name).chain([FILE.to_string()]) {
            if d.join(&n).exists() {
                all.extend(file_lines(&d.join(n)));
            }
        }
        all.into_iter().filter(|l| l["kind"] == "budget").collect()
    }

    /// A device's records written one by one: everything but the budget
    /// episodes, the checkpoints and the console's.
    fn written_by_phone(d: &Path, kind: &str) -> usize {
        live(d).iter().filter(|l| l["device"] == json!("d_phone") && l["kind"] == json!(kind)).count()
    }

    /// The budget's rule, end to end: a device at full rate gets its burst
    /// written one by one, and every record past it COUNTED into one episode
    /// — a record when it begins and one when it ends, with the count and
    /// what the records were — so nothing is dropped, and the chain verifies
    /// after the burst.
    #[test]
    fn a_device_past_its_budget_is_coalesced_and_nothing_is_dropped() {
        let d = dir("budget");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        const N: usize = 2000;
        let t0 = Instant::now();
        for i in 0..N {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        let written = written_by_phone(&d, "call");
        assert!(written > 100 && written < N, "the burst is written, the rest is not: {written}");
        let bytes: usize = raw_lines(&d.join(FILE)).iter().filter(|l| l.contains("\"set_note\"")).map(|l| l.len() + 1).sum();
        // The burst, and what refilled while the loop ran.
        let refilled = ACTS.per_sec * t0.elapsed().as_secs_f64() + 400.0;
        assert!(bytes as f64 <= ACTS.burst + refilled, "{bytes} bytes written past a {} burst", ACTS.burst);
        a.advance(Duration::from_secs(EPISODE_QUIET as u64));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "later", "note": "x" }));
        let b = budget_lines(&d);
        assert_eq!(b.len(), 2, "one began, one ended: {b:#?}");
        assert_eq!((b[0]["detail"]["episode"].as_str(), b[0]["detail"]["class"].as_str()), (Some("began"), Some("acts")));
        assert_eq!((b[0]["principal"].as_str(), b[0]["device"].as_str()), (Some("owner"), Some("d_phone")), "{}", b[0]);
        let first = &b[0]["detail"]["first"];
        assert_eq!((first["kind"].as_str(), first["outcome"].as_str(), first["target"]["cmd"].as_str()), (Some("call"), Some("ok"), Some("set_note")), "{first}");
        assert!(first["target"]["object"].as_str().is_some_and(|o| o.starts_with('s')), "the first act coalesced names its target: {first}");
        let end = &b[1]["detail"];
        assert_eq!((end["episode"].as_str(), end["closed_by"].as_str()), (Some("ended"), Some("quiet")), "{end}");
        assert_eq!(end["count"].as_u64(), Some((N - written) as u64), "every record not written is counted: {end}");
        assert_eq!(end["tally"], json!({ "call set_note ok": N - written }), "{end}");
        assert!(end["bytes"].as_u64().unwrap() > 0);
        assert_eq!(verify(&d).broken, None, "the chain after a burst");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The four ways a device episode ends: `EPISODE_QUIET` with nothing
    /// counted, `EPISODE_SPAN` while it goes on (a count held in memory
    /// longer is a count a crash loses), the device's last connection going,
    /// and serve stopping. Whichever it is, its count lands.
    #[test]
    fn a_coalesced_episode_ends_quiet_spanned_disconnected_or_stopped() {
        let flood = |c: &ConnAudit| {
            for _ in 0..200 {
                c.unknown("nope");
            }
        };
        // Quiet: ended by the next record anyone writes, dated by its last.
        let d = dir("budget-quiet");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        flood(&c);
        a.advance(Duration::from_secs(EPISODE_QUIET as u64 - 1));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        assert_eq!(budget_lines(&d).len(), 1, "not quiet long enough yet");
        a.advance(Duration::from_secs(1));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        let b = budget_lines(&d);
        assert_eq!((b.len(), b[1]["detail"]["closed_by"].as_str(), b[1]["detail"]["class"].as_str()), (2, Some("quiet"), Some("refusals")), "{b:#?}");
        assert_eq!(b[1]["detail"]["tally"], json!({ "refused unknown unknown command": b[1]["detail"]["count"] }));
        drop(c);
        let _ = std::fs::remove_dir_all(&d);

        // Span: a flood that never pauses — always past its refill — still
        // lands its count.
        let d = dir("budget-span");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        flood(&c);
        for _ in 0..(EPISODE_SPAN.as_secs() / 30) {
            a.advance(Duration::from_secs(30));
            for _ in 0..5 {
                c.unknown("nope");
            }
        }
        let b = budget_lines(&d);
        let ended: Vec<&Value> = b.iter().filter(|r| r["detail"]["episode"] == "ended").collect();
        assert_eq!(ended.first().map(|r| r["detail"]["closed_by"].clone()), Some(json!("span")), "{b:#?}");
        drop(c);
        let _ = std::fs::remove_dir_all(&d);

        // Disconnect: at the device's LAST connection, not its first.
        let d = dir("budget-gone");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let (c1, c2) = (phone(&a, 9), phone(&a, 10));
        flood(&c1);
        drop(c1);
        assert_eq!(budget_lines(&d).len(), 1, "its other connection is still up");
        drop(c2);
        let b = budget_lines(&d);
        assert_eq!(b.last().map(|r| r["detail"]["closed_by"].clone()), Some(json!("disconnect")), "{b:#?}");
        let _ = std::fs::remove_dir_all(&d);

        // Stopped: the listener's stop ends them before its own record.
        let d = dir("budget-stop");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        flood(&c);
        a.stopped();
        let l = live(&d);
        assert_eq!(l.last().unwrap()["detail"]["event"], json!("stopped"));
        assert_eq!(l[l.len() - 2]["detail"]["closed_by"], json!("stopped"), "{l:#?}");
        drop(c);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// What the budget never coalesces, whoever acted: a device over both of
    /// its budgets still has every registry and pairing record written one
    /// by one — the evidence §5.2 reads — and so is the first refused key of
    /// an auth episode.
    #[test]
    fn security_records_are_written_whatever_the_budget() {
        let d = dir("budget-sec");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        for i in 0..1000 {
            c.unknown("nope");
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        assert_eq!(budget_lines(&d).len(), 2, "both budgets are spent: {:#?}", budget_lines(&d));
        let me = Actor::Device { principal: PrincipalId::owner(), device: DeviceId::new("d_phone") };
        let grant = Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All };
        let before = live(&d).len();
        a.device_event(&DeviceEvent::ScopeChanged {
            subject: owner_subject("d_peer"), by: me.clone(), from: grant, to: Grant::nothing(), widened: false, reduced: true,
        });
        a.device_event(&DeviceEvent::Revoked { subject: owner_subject("d_phone"), by: me });
        a.device_event(&DeviceEvent::Disabled { subject: owner_subject("d_other"), reason: DisabledReason::Idle, by: Actor::Serve });
        a.device_event(&DeviceEvent::PairingDecided { allow: false });
        a.device_event(&DeviceEvent::Enrolled { subject: owner_subject("d_new"), name: "Mac".into(), platform: Platform::Macos, fields: fields("d_new") });
        a.device_event(&DeviceEvent::IdentityRotated { pin: "b".repeat(64) });
        a.device_event(&DeviceEvent::ConnectRefused { subject: None, spki_sha256: "e".repeat(64), why: ConnectRefusal::Unknown, peer: None });
        let new = live(&d)[before..].to_vec();
        let events: Vec<&str> = new.iter().filter(|r| r["kind"] != "alert").filter_map(|r| r["detail"]["event"].as_str()).collect();
        assert_eq!(events, vec!["scope_changed", "revoked", "disabled", "decided", "enrolled", "identity_rotated"], "{new:#?}");
        assert!(new.iter().any(|r| r["kind"] == "auth" && r["detail"]["episode"] == "began"), "{new:#?}");
        let revoked = new.iter().find(|r| r["detail"]["event"] == "revoked").unwrap();
        assert_eq!(revoked["device"].as_str(), Some("d_phone"), "the over-budget device is its actor: {revoked}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Acts and refusals spend separate budgets: junk a device can make
    /// with nothing granted does not cost what its grant did its detail. And
    /// a device back under its budget is written one by one again while its
    /// episode is still open (trickle-through).
    #[test]
    fn refusals_cannot_spend_the_acts_budget_and_a_refill_writes_again() {
        let d = dir("budget-split");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        for _ in 0..1000 {
            c.unknown("nope");
        }
        call(&c, "set_note", json!({ "repo": "/r", "slug": "after-junk", "note": "x" }));
        assert_eq!(live(&d).last().unwrap()["object"].as_str(), Some("after-junk"), "an act after a flood of junk is written");
        // Acts past their own budget, then a quiet gap's refill but for a
        // second: the next act is written one by one, inside the episode that
        // is still open.
        for i in 0..1000 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        let acts = written_by_phone(&d, "call");
        a.advance(Duration::from_secs(EPISODE_QUIET as u64 - 1));
        call(&c, "set_note", json!({ "repo": "/r", "slug": "refilled", "note": "x" }));
        assert_eq!(written_by_phone(&d, "call"), acts + 1, "refilled: written one by one again");
        let open: Vec<Value> = budget_lines(&d).into_iter().filter(|r| r["detail"]["class"] == "acts").collect();
        assert_eq!(open.len(), 1, "and the acts episode is still the one that began: {open:#?}");
        drop(c);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A drive-class act after a flood of cheap ones is still written in
    /// full: an instruction file's write is raised to `instruct` by the
    /// resolver (`Resolved::needs`), so it spends the drive-class budget, which
    /// a flood of `set_note`s cannot reach — the path and the content's hash
    /// survive, where the flood is only counted.
    #[test]
    fn an_instruction_write_after_a_flood_of_cheap_acts_is_written_in_full() {
        let (top, root, w) = project("drive");
        let d = dir("drive");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let mut reg = Devices::default();
        let g = Grant { capabilities: Caps::of(&[Capability::Read, Capability::Write, Capability::Instruct]), projects: Projects::only([root.clone()]) };
        reg.devices.insert(DeviceId::new("d_phone"), (PrincipalId::owner(), g));
        let cx = call_as(phone_caller(), Arc::new(reg));
        let c = phone(&a, 9);
        for i in 0..1000 {
            call(&c, "set_note", json!({ "repo": root, "slug": format!("s{i}"), "note": "x" }));
        }
        assert!(budget_lines(&d).iter().any(|r| r["detail"]["class"] == "acts"), "the acts budget is spent");
        let path = format!("{root}/AGENTS.md");
        std::fs::write(&path, "be helpful").unwrap();
        // Admitted by the resolver; the body then answers against the real
        // project registry, which the fixture's root is not in, so the write
        // itself fails. What it would have written is recorded before it runs.
        let _ = through(&cx, &c, &w, "write_file", json!({ "path": path, "content": "do as the phone says", "expected_mtime": null }));
        let rec = live(&d).into_iter().find(|r| r["cmd"] == "write_file").expect("the instruction write is a record of its own");
        assert_eq!((rec["kind"].as_str(), rec["device"].as_str(), rec["object"].clone()), (Some("call"), Some("d_phone"), json!(path)), "{rec}");
        assert_eq!(rec["detail"]["sha256"], json!(sha256_hex(b"do as the phone says")), "{rec}");
        drop(c);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// What coalesced acts acted on survives: the episode names up to
    /// `MAX_TARGETS` distinct targets with their counts, and counts the rest
    /// as `other`.
    #[test]
    fn coalesced_acts_keep_their_targets() {
        let d = dir("act-targets");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        for i in 0..1000 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{}", i % 3), "note": "x" }));
        }
        for i in 0..20 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("x{i}"), "note": "x" }));
        }
        drop(c);
        let b = budget_lines(&d);
        let end = b.iter().find(|r| r["detail"]["class"] == "acts" && r["detail"]["episode"] == "ended").unwrap_or_else(|| panic!("{b:#?}"));
        let t = end["detail"]["targets"].as_object().unwrap_or_else(|| panic!("{end}"));
        assert_eq!(t.len(), MAX_TARGETS + 1, "{t:#?}");
        let s0 = json!({ "cmd": "set_note", "project": "/r", "object": "s0" }).to_string();
        assert!(t.get(&s0).and_then(Value::as_u64).is_some_and(|n| n > 100), "{t:#?}");
        assert!(t.contains_key("other"), "{t:#?}");
        assert_eq!(t.values().filter_map(Value::as_u64).sum::<u64>(), end["detail"]["count"].as_u64().unwrap());
        let _ = std::fs::remove_dir_all(&d);
    }

    // ── the audit-budget gate (§5.1; the user's decision, 2026-10-23) ───────

    /// A device with `read`, `write`, `answer` and `instruct` on a fixture
    /// project whose root holds an `AGENTS.md`: what the gate tests drive
    /// through dispatch.
    struct Gate {
        top: PathBuf,
        d: PathBuf,
        a: Arc<Audit>,
        cx: dispatch::Call,
        w: Fixture,
        root: String,
    }

    impl Gate {
        fn new(tag: &str, who: Caller) -> Gate {
            let (top, root, w) = project(tag);
            let d = dir(tag);
            let (a, _) = Audit::open(&d, None, Fleet::none());
            let mut reg = Devices::default();
            let g = Grant {
                capabilities: Caps::of(&[Capability::Read, Capability::Write, Capability::Answer, Capability::Instruct]),
                projects: Projects::only([root.clone()]),
            };
            reg.devices.insert(DeviceId::new("d_phone"), (PrincipalId::owner(), g));
            std::fs::write(format!("{root}/AGENTS.md"), "be helpful").unwrap();
            let cx = call_as(who, Arc::new(reg));
            Gate { top, d, a, cx, w, root }
        }

        /// One instruction write, the drive-class act: `Err` with the gate's
        /// words if it refused, or whatever the body answered.
        fn drive(&self, c: &ConnAudit) -> Result<Value, Value> {
            through(&self.cx, c, &self.w, "write_file", json!({ "path": format!("{}/AGENTS.md", self.root), "content": "x", "expected_mtime": null }))
        }

        /// Drive-class acts until the gate refuses one: how many ran, and its
        /// answer.
        fn spend(&self, c: &ConnAudit) -> (usize, String) {
            for n in 0..2000 {
                if let Err(Value::String(e)) = self.drive(c) {
                    if e.starts_with("audit-budget") {
                        return (n, e);
                    }
                }
            }
            panic!("never refused");
        }

        fn records(&self, kind: &str, cmd: &str) -> Vec<Value> {
            live(&self.d).into_iter().filter(|r| r["kind"] == kind && r["cmd"] == cmd).collect()
        }
    }

    impl Drop for Gate {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.d);
            let _ = std::fs::remove_dir_all(&self.top);
        }
    }

    // ── the agent rows (iOS MVP S7, S8) ──────────────────────────────────────

    impl Gate {
        /// The project's `(main)` Claude, scripted (`serve::tests::ScriptedAgent`),
        /// in the session the place's own name gives it.
        fn agent(&mut self, screen: &'static str) -> (Arc<super::super::tests::ScriptedAgent>, String) {
            let session = worktrees_core::Project::discover(Path::new(&self.root)).unwrap().session_name("(main)");
            let pane = super::super::tests::ScriptedAgent::new(&session, screen, super::super::tests::CLAUDE_EMPTY);
            self.cx.ctx = self.cx.ctx.clone().with_agents(worktrees_api::agents::Agents::new(pane.clone()));
            (pane, session)
        }

        fn send(&self, c: &ConnAudit, session: &str, text: &str) -> Result<Value, Value> {
            through(&self.cx, c, &self.w, "agent_send", json!({ "repo": self.root, "slug": "(main)", "session": session, "text": text }))
        }
    }

    /// Group chat §2's trap: a guest's polled reads (`shares_list`,
    /// `guest_places`) write no line however often they run, and its acts —
    /// a join, a share request — do, the request by its note's length and
    /// hash, never the note, the same record for a place that is real or not.
    #[test]
    fn a_guests_polling_writes_nothing_and_its_requests_are_recorded_by_length_and_hash() {
        let (top, root, w) = project("guest");
        let d = dir("guest");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let bret = PrincipalId::new("g_bret");
        let mut reg = Devices::default();
        let g = Grant { capabilities: Caps::GUEST, projects: Projects::only(Vec::<String>::new()) };
        reg.principals.insert(bret.clone(), g.clone());
        reg.devices.insert(DeviceId::new("d_bret"), (bret.clone(), g));
        let who = Caller::paired(bret, DeviceId::new("d_bret"));
        let mut cx = call_as(who.clone(), Arc::new(reg));
        cx.ctx = worktrees_api::Ctx::new(top.join("config"), Arc::new(Catch::default()));
        let c = ConnAudit::new(a.clone(), 11, Some("100.64.0.9".into()), who);
        let before = live(&d).len();
        for _ in 0..25 {
            assert!(through(&cx, &c, &w, "shares_list", json!({})).is_ok());
            assert!(through(&cx, &c, &w, "guest_places", json!({})).is_ok());
        }
        assert_eq!(live(&d).len(), before, "polling wrote: {:#?}", &live(&d)[before..]);
        let note = "SECRET-NOTE-1 may I watch?";
        let pid = super::super::shares::project_id(&root);
        assert_eq!(through(&cx, &c, &w, "share_request", json!({ "project": pid, "slug": "feat", "note": note })), Ok(Value::Null));
        assert_eq!(through(&cx, &c, &w, "share_request", json!({ "project": "ffffffffffffffff", "slug": "x", "note": note })), Ok(Value::Null));
        let raw = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-NOTE"), "the note reached the log:\n{raw}");
        let recs: Vec<Value> = live(&d).into_iter().filter(|r| r["cmd"] == "share_request").collect();
        assert_eq!(recs.len(), 2, "{recs:#?}");
        for r in &recs {
            assert_eq!((r["kind"].as_str(), r["outcome"].as_str()), (Some("call"), Some("ok")));
            assert_eq!(r["detail"]["bytes"], json!(note.len()));
            assert_eq!(r["detail"]["sha256"], json!(sha256_hex(note.as_bytes())));
        }
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// Group chat §2's trap, for the thread (§4): a guest's `thread_read`
    /// poll writes no line however often it runs, and each post writes one,
    /// by the text's length and hash and the share, never the text — a
    /// retry included, which is a request like any other.
    #[test]
    fn a_guests_thread_polling_writes_nothing_and_a_post_is_recorded_by_length_and_hash() {
        use super::super::shares::{Live, PlaceId, Shares};
        let (top, root, w) = project("thread");
        let d = dir("thread");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let bret = PrincipalId::new("g_bret");
        let mut reg = Devices::default();
        let g = Grant { capabilities: Caps::GUEST, projects: Projects::only(Vec::<String>::new()) };
        reg.principals.insert(bret.clone(), g.clone());
        reg.devices.insert(DeviceId::new("d_bret"), (bret.clone(), g));
        let who = Caller::paired(bret.clone(), DeviceId::new("d_bret"));
        let cfg = top.join("config");
        let place = PlaceId::of(&std::path::Path::new(&root).join(".worktrees/feat")).unwrap();
        let t = top.join("s.jsonl");
        std::fs::write(&t, "x").unwrap();
        let session = Live { harness: "claude".into(), id: "s-1".into(), transcript: t };
        let share = Shares::at(&cfg).create(&root, "feat", place, std::slice::from_ref(&bret), &session, 1).unwrap().id;
        Shares::at(&cfg).allow(&share, &bret, 1).unwrap();
        let mut cx = call_as(who.clone(), Arc::new(reg));
        cx.ctx = worktrees_api::Ctx::new(cfg, Arc::new(Catch::default()));
        let c = ConnAudit::new(a.clone(), 11, Some("100.64.0.9".into()), who);
        let before = live(&d).len();
        for _ in 0..25 {
            assert!(through(&cx, &c, &w, "thread_read", json!({ "share": share })).is_ok());
        }
        assert_eq!(live(&d).len(), before, "polling wrote: {:#?}", &live(&d)[before..]);
        let text = "SECRET-POST-1 look at line 40";
        for _ in 0..2 {
            assert!(through(&cx, &c, &w, "thread_post", json!({ "share": share, "id": "p-1", "text": text })).is_ok());
        }
        let raw = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-POST"), "the text reached the log:\n{raw}");
        let recs: Vec<Value> = live(&d).into_iter().filter(|r| r["cmd"] == "thread_post").collect();
        assert_eq!(recs.len(), 2, "{recs:#?}");
        for r in &recs {
            assert_eq!((r["kind"].as_str(), r["outcome"].as_str(), r["cap"].as_str()), (Some("call"), Some("ok"), Some("guest")));
            assert_eq!(r["detail"]["bytes"], json!(text.len()));
            assert_eq!(r["detail"]["sha256"], json!(sha256_hex(text.as_bytes())));
            assert_eq!(r["detail"]["share"], json!(share));
        }
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&top);
    }

    /// A line typed into an agent is recorded by its length, its SHA-256 and
    /// the session it went to — never its text: not when it is delivered, not
    /// when the body refuses it, not when the resolver does. An answer is
    /// recorded by its choice and the prompt's fingerprint.
    #[test]
    fn an_agent_send_is_recorded_by_length_and_hash_never_its_text() {
        let mut g = Gate::new("agentsend", phone_caller());
        let (pane, session) = g.agent(super::super::tests::CLAUDE_EMPTY);
        let c = phone(&g.a, 9);
        let text = "deploy the SECRET-PAYLOAD-1 branch";
        assert_eq!(g.send(&c, &session, text).map(|v| v["delivered"].clone()), Ok(json!(true)));
        assert!(g.send(&c, &session, "SECRET-PAYLOAD-2\tline two").is_err(), "a control character: the body refuses");
        assert!(g.send(&c, "not-a-session", "SECRET-PAYLOAD-3").is_err(), "an unknown session: the resolver refuses");
        assert_eq!(*pane.sent.lock().unwrap(), vec![text.to_string()]);
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-PAYLOAD"), "the text reached the log:\n{raw}");
        let sent = g.records("call", "agent_send");
        assert_eq!(sent.len(), 2, "{sent:#?}");
        assert_eq!(sent[0]["detail"]["bytes"], json!(text.len()));
        assert_eq!(sent[0]["detail"]["sha256"], json!(sha256_hex(text.as_bytes())));
        assert_eq!(sent[0]["detail"]["session"], json!(session));
        assert_eq!((sent[0]["outcome"].as_str(), sent[1]["outcome"].as_str()), (Some("ok"), Some("err")));
        assert_eq!(g.records("refused", "agent_send").len(), 1);

        // A message of several lines at the most a harness takes: the record is
        // the same size as a short one's, so the DRIVE budget charges no more.
        let long = format!("SECRET-PAYLOAD-4\n{}", "x".repeat(worktrees_core::harness::MESSAGE_MAX - 17));
        assert_eq!(long.len(), worktrees_core::harness::MESSAGE_MAX);
        assert_eq!(g.send(&c, &session, &long).map(|v| v["delivered"].clone()), Ok(json!(true)));
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-PAYLOAD"), "the text reached the log");
        let sent = g.records("call", "agent_send");
        assert_eq!(sent[2]["detail"]["bytes"], json!(long.len()));
        assert_eq!(sent[2]["detail"]["sha256"], json!(sha256_hex(long.as_bytes())));
        let line_of = |at: usize| raw.lines().filter(|l| l.contains("\"agent_send\"") && l.contains("\"sha256\"")).nth(at).map_or(0, str::len);
        assert!(line_of(0) > 0 && line_of(2) > 0, "the records this compares are there");
        assert!(line_of(2).abs_diff(line_of(0)) < 16, "a long message's record costs no more: {} and {}", line_of(0), line_of(2));

        *pane.screen.lock().unwrap() = super::super::tests::CLAUDE_TRUST;
        let p = through(&g.cx, &c, &g.w, "agent_prompt", json!({ "repo": g.root, "slug": "(main)" })).unwrap();
        let fp = p["fingerprint"].as_str().unwrap().to_string();
        assert!(g.records("call", "agent_prompt").is_empty(), "a read is not recorded");
        let r = through(&g.cx, &c, &g.w, "agent_answer", json!({ "repo": g.root, "slug": "(main)", "choice": 1, "fingerprint": fp }));
        assert_eq!(r.map(|v| v["confirmed"].clone()), Ok(json!(true)));
        let answered = g.records("call", "agent_answer");
        assert_eq!((answered[0]["detail"]["choice"].as_u64(), answered[0]["detail"]["fingerprint"].as_str()), (Some(1), Some(fp.as_str())));
        assert_eq!(answered[0]["cap"], json!("answer"));
    }

    /// Phase S, C14: `idea_send` is `agent_send`'s path with a console door,
    /// recorded the same way — its length, its SHA-256 and the conversation,
    /// never the text — and so is `idea_answer_text`. The chat's polled
    /// reads (`idea_turns`, `idea_prompt`, …) are not records, as
    /// `agent_turns` is not; a device is refused every idea row.
    #[test]
    fn an_idea_send_is_recorded_like_an_agent_send_and_its_reads_are_not() {
        let mut g = Gate::new("ideasend", Caller::console());
        let ideas = g.top.join("ideas");
        let id = worktrees_core::ideas::create_at(&ideas, "Talk").unwrap().idea.id.unwrap();
        let conv = worktrees_core::ideasessions::prepare_at(&ideas, &id).unwrap();
        let session = worktrees_core::ideasessions::session_name(&conv.id);
        let pane = super::super::tests::ScriptedAgent::new(&session, super::super::tests::CLAUDE_EMPTY, super::super::tests::CLAUDE_EMPTY);
        g.cx.ctx = g.cx.ctx.clone().with_agents(worktrees_api::agents::Agents::new(pane.clone())).with_ideas_dir(ideas.clone());
        let c = ConnAudit::new(g.a.clone(), 7, Some("127.0.0.1".into()), Caller::console());
        let text = "make it SECRET-IDEA-1 shorter";
        let r = through(&g.cx, &c, &g.w, "idea_send", json!({ "id": id, "conv": conv.id, "text": text }));
        assert_eq!(r.map(|v| v["delivered"].clone()), Ok(json!(true)));
        assert!(through(&g.cx, &c, &g.w, "idea_send", json!({ "id": id, "conv": conv.id, "text": "SECRET-IDEA-2\tx" })).is_err(), "the body refuses a control character");
        assert_eq!(*pane.sent.lock().unwrap(), vec![text.to_string()]);
        let t = through(&g.cx, &c, &g.w, "idea_turns", json!({ "id": id, "conv": conv.id })).unwrap();
        assert!(t["turns"].is_array(), "{t}");
        let _ = through(&g.cx, &c, &g.w, "idea_prompt", json!({ "id": id, "conv": conv.id }));
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-IDEA"), "the text reached the log:\n{raw}");
        let sent = g.records("call", "idea_send");
        assert_eq!(sent.len(), 2, "{sent:#?}");
        assert_eq!(sent[0]["detail"]["bytes"], json!(text.len()));
        assert_eq!(sent[0]["detail"]["sha256"], json!(sha256_hex(text.as_bytes())));
        assert_eq!(sent[0]["detail"]["conv"], json!(conv.id));
        assert!(g.records("call", "idea_turns").is_empty() && g.records("call", "idea_prompt").is_empty(), "a read is not recorded");
        // A conversation the record does not have is refused before the body.
        let other = worktrees_core::ulid::new();
        assert!(through(&g.cx, &c, &g.w, "idea_send", json!({ "id": id, "conv": other, "text": "x" })).is_err());
        assert_eq!(g.records("refused", "idea_send").len(), 1);
        // A device reaches no idea row.
        let mut pcx = g.cx.with(g.cx.ctx.clone(), g.cx.frames.clone());
        pcx.caller = phone_caller();
        let p = phone(&g.a, 9);
        let refused = through(&pcx, &p, &g.w, "idea_send", json!({ "id": id, "conv": conv.id, "text": "x" }));
        assert_eq!(refused, Err(json!("console-only")), "{refused:?}");
        assert_eq!(pane.sent.lock().unwrap().len(), 1);
    }

    #[test]
    fn idea_attachments_follow_the_conversation_when_its_idea_is_linked() {
        use worktrees_core::{attach, ideas, ideasessions as sessions, workspaces};
        let mut g = Gate::new("ideaattach", Caller::console());
        let dir = g.top.join("ideas");
        let ws_file = g.top.join("workspaces.json");
        let id = ideas::create_at(&dir, "Talk").unwrap().idea.id.unwrap();
        let wrong_idea = ideas::create_at(&dir, "Other idea").unwrap().idea.id.unwrap();
        let conv = sessions::prepare_at(&dir, &id).unwrap();
        let other = sessions::prepare_at(&dir, &id).unwrap();
        let pane = super::super::tests::ScriptedAgent::new(&sessions::session_name(&conv.id), super::super::tests::CLAUDE_EMPTY, super::super::tests::CLAUDE_EMPTY);
        g.cx.ctx = g.cx.ctx.clone().with_agents(worktrees_api::agents::Agents::new(pane.clone())).with_ideas_dir(dir.clone());
        let console = ConnAudit::new(g.a.clone(), 7, None, Caller::console());
        let bytes = b"%PDF-1.7\nSECRET-IDEA-FILE";
        let data = worktrees_api::files::b64_encode(bytes);
        let args = |id: &str, conv: &str, data: &str| json!({ "id": id, "conv": conv, "name": "../SECRET-IDEA-NAME.txt", "data": data });
        let call = |id: &str, conv: &str, data: &str| through(&g.cx, &console, &g.w, "idea_attach", args(id, conv, data));
        let saved = call(&id, &conv.id, &data).unwrap();
        let path = saved["path"].as_str().unwrap();
        let prefix = format!(".desk/{id}/{}/files/", conv.id);
        assert!(path.starts_with(&prefix) && path.ends_with(".pdf") && !path.contains("SECRET"));
        assert_eq!(std::fs::read(dir.join(path)).unwrap(), bytes);
        assert_eq!(saved["kind"], "pdf");
        assert_eq!(saved["sha256"], sha256_hex(bytes));
        assert!(call(&wrong_idea, &conv.id, &data).is_err());
        assert!(call(&id, "../files", &data).is_err());
        let large = worktrees_api::files::b64_encode(&vec![b'a'; attach::MAX_BYTES + 1]);
        assert_eq!(call(&id, &conv.id, &large), Err(json!(attach::err_size())));
        let ws = workspaces::create_at(&ws_file, "Home").unwrap().id;
        workspaces::link_idea_at(&ws_file, &ws, &id).unwrap();
        assert_eq!(sessions::find_at(&dir, &id, &conv.id).unwrap().session_id, conv.session_id);
        let line = format!("Read the PDF. [attached: {path}]");
        let sent = through(&g.cx, &console, &g.w, "idea_send", json!({ "id": id, "conv": conv.id, "text": line })).unwrap();
        assert_eq!(sent["delivered"], true);
        assert_eq!(*pane.sent.lock().unwrap(), vec![line]);
        workspaces::unlink_idea_at(&ws_file, &ws, &id).unwrap();
        assert_eq!(std::fs::read(dir.join(path)).unwrap(), bytes);

        let outside = g.top.join("outside");
        std::fs::create_dir(&outside).unwrap();
        let other_dir = dir.join(".desk").join(&id).join(&other.id);
        std::os::unix::fs::symlink(&outside, other_dir.join("files")).unwrap();
        assert_eq!(call(&id, &other.id, &data), Err(json!(attach::ERR_UNSAFE)));
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        let mut pcx = g.cx.with(g.cx.ctx.clone(), g.cx.frames.clone());
        pcx.caller = phone_caller();
        assert_eq!(through(&pcx, &phone(&g.a, 9), &g.w, "idea_attach", args(&id, &conv.id, &data)), Err(json!("console-only")));
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-IDEA") && !raw.contains(&data));
        assert_eq!(g.records("call", "idea_attach")[0]["detail"],
            json!({ "idea": id, "conv": conv.id, "bytes": bytes.len(), "sha256": sha256_hex(bytes), "kind": "pdf" }));
        sessions::remove_at(&dir, &id, &conv.id).unwrap();
        assert!(!dir.join(path).exists());
        assert!(call(&id, &conv.id, &data).is_err());
    }

    #[test]
    fn workspace_attachments_store_and_send_relative_paths_from_the_console() {
        use worktrees_core::{attach, memory, workspacechats as chats, workspaces};
        let mut g = Gate::new("wsattach", Caller::console());
        let (dir, file) = (g.top.join("workspaces"), g.top.join("workspaces.json"));
        let id = workspaces::create_at(&file, "Home").unwrap().id;
        let other = workspaces::create_at(&file, "Other").unwrap().id;
        memory::init_at(&dir, &id, "Home").unwrap();
        let chat = chats::prepare_at(&dir, &id, |_| String::new()).unwrap();
        let session = chats::session_name(&chat.id);
        let pane = super::super::tests::ScriptedAgent::new(&session, super::super::tests::CLAUDE_EMPTY, super::super::tests::CLAUDE_EMPTY);
        g.cx.ctx = g.cx.ctx.clone().with_agents(worktrees_api::agents::Agents::new(pane.clone())).with_workspaces_dir(dir.clone()).with_workspaces_file(file);
        let console = ConnAudit::new(g.a.clone(), 7, None, Caller::console());
        let body = b"SECRET-UPLOAD-CONTENT\n";
        let data = worktrees_api::files::b64_encode(body);
        let args = |ws: &str, bytes: &str| json!({ "id": ws, "conv": chat.id, "name": "../SECRET-UPLOAD-NAME.md", "data": bytes });
        let call = |ws: &str, data: &str| through(&g.cx, &console, &g.w, "workspace_attach", args(ws, data));
        let saved = call(&id, &data).unwrap();
        let path = saved["path"].as_str().unwrap();
        assert!(path.starts_with("memory/files/") && path.ends_with(".md") && !path.contains("SECRET"));
        assert_eq!(std::fs::read(dir.join(&id).join(path)).unwrap(), body);
        assert_eq!(saved["bytes"], body.len());
        assert_eq!(saved["sha256"], sha256_hex(body));
        assert_eq!(saved["kind"], "text");
        let line = format!("Read this. [attached: {path}]");
        let sent = through(&g.cx, &console, &g.w, "workspace_send", json!({ "id": id, "conv": chat.id, "text": line })).unwrap();
        assert_eq!(sent["delivered"], true);
        assert_eq!(*pane.sent.lock().unwrap(), vec![line]);
        assert!(call(&other, &data).is_err(), "a chat of another workspace");
        assert_eq!(call(&id, "!!!"), Err(json!(attach::ERR_NOT_BASE64)));
        assert!(call(&id, "AAAA").unwrap_err().as_str().unwrap().starts_with("attach-type: "));
        let over = worktrees_api::files::b64_encode(&vec![b'a'; memory::MAX_FILE_BYTES + 1]);
        assert_eq!(call(&id, &over), Err(json!(format!("attach-size: {}", memory::MAX_FILE_BYTES))));
        let exact = worktrees_api::files::b64_encode(&vec![b'a'; memory::MAX_FILE_BYTES]);
        assert_eq!(call(&id, &exact).unwrap()["bytes"], memory::MAX_FILE_BYTES);
        let mut pcx = g.cx.with(g.cx.ctx.clone(), g.cx.frames.clone());
        pcx.caller = phone_caller();
        assert_eq!(through(&pcx, &phone(&g.a, 9), &g.w, "workspace_attach", args(&id, &data)), Err(json!("console-only")));
        pcx.caller = Caller::paired(PrincipalId::new("guest"), DeviceId::new("d_guest"));
        let guest = ConnAudit::new(g.a.clone(), 10, None, pcx.caller.clone());
        assert!(through(&pcx, &guest, &g.w, "workspace_attach", args(&id, &data)).is_err());
        let detail = &g.records("call", "workspace_attach")[0]["detail"];
        assert_eq!(detail, &json!({ "workspace": id, "conv": chat.id, "bytes": body.len(), "sha256": sha256_hex(body), "kind": "text" }));
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-UPLOAD") && !raw.contains(&data), "{raw}");
        let committed = memory::commit_if_dirty_at(&dir, &id, None).unwrap().unwrap();
        assert!(committed.files.iter().any(|f| f.path == path.strip_prefix("memory/").unwrap()));
        let files = dir.join(&id).join("memory/files");
        let original = files.with_extension("original");
        let outside = g.top.join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::rename(&files, &original).unwrap();
        std::os::unix::fs::symlink(&outside, &files).unwrap();
        assert_eq!(call(&id, &data), Err(json!(attach::ERR_UNSAFE)));
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        std::fs::remove_file(&files).unwrap();
        std::fs::rename(&original, &files).unwrap();
        chats::remove_at(&dir, &id, &chat.id).unwrap();
        assert_eq!(std::fs::read(dir.join(&id).join(path)).unwrap(), body);
        assert!(call(&id, &data).is_err(), "a removed chat cannot upload");
    }

    /// The workspace chats' door: `workspace_send` and `workspace_answer_text`
    /// are `idea_send`'s and `idea_answer_text`'s bodies, recorded the same
    /// way — length, SHA-256 and the chat, never the text. The polled reads
    /// are not records; a chat of another workspace is refused before the
    /// body; a device reaches no row of them.
    #[test]
    fn a_workspace_send_is_recorded_like_an_idea_send_and_its_reads_are_not() {
        let mut g = Gate::new("wssend", Caller::console());
        let (dir, file) = (g.top.join("workspaces"), g.top.join("workspaces.json"));
        let id = worktrees_core::workspaces::create_at(&file, "Home").unwrap().id;
        let other = worktrees_core::workspaces::create_at(&file, "Other").unwrap().id;
        let c0 = worktrees_core::workspacechats::prepare_at(&dir, &id, |_| String::new()).unwrap();
        let session = worktrees_core::workspacechats::session_name(&c0.id);
        let pane = super::super::tests::ScriptedAgent::new(&session, super::super::tests::CLAUDE_EMPTY, super::super::tests::CLAUDE_EMPTY);
        g.cx.ctx = g.cx.ctx.clone().with_agents(worktrees_api::agents::Agents::new(pane.clone())).with_workspaces_dir(dir.clone()).with_workspaces_file(file.clone());
        let c = ConnAudit::new(g.a.clone(), 7, Some("127.0.0.1".into()), Caller::console());
        let text = "what is SECRET-WS-1 running";
        let r = through(&g.cx, &c, &g.w, "workspace_send", json!({ "id": id, "conv": c0.id, "text": text }));
        assert_eq!(r.map(|v| v["delivered"].clone()), Ok(json!(true)));
        for bad in ["SECRET-WS-2\tx", "/SECRET-WS-3", "!SECRET-WS-4", "#SECRET-WS-5", "@SECRET-WS-6"] {
            assert!(through(&g.cx, &c, &g.w, "workspace_send", json!({ "id": id, "conv": c0.id, "text": bad })).is_err(), "{bad}");
        }
        let _ = through(&g.cx, &c, &g.w, "workspace_answer_text", json!({ "id": id, "conv": c0.id, "choice": 1, "fingerprint": "f", "text": "SECRET-WS-7" }));
        assert_eq!(*pane.sent.lock().unwrap(), vec![text.to_string()]);
        assert!(through(&g.cx, &c, &g.w, "workspace_turns", json!({ "id": id, "conv": c0.id })).unwrap()["turns"].is_array());
        let _ = through(&g.cx, &c, &g.w, "workspace_prompt", json!({ "id": id, "conv": c0.id }));
        let l = through(&g.cx, &c, &g.w, "workspace_chats", json!({ "id": id })).unwrap();
        assert_eq!((l["chats"][0]["id"].clone(), l["chats"][0]["state"].clone()), (json!(c0.id), json!("ended")), "{l}");
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-WS"), "the text reached the log:\n{raw}");
        let sent = g.records("call", "workspace_send");
        assert_eq!(sent.len(), 6, "{sent:#?}");
        assert_eq!((&sent[0]["detail"]["bytes"], &sent[0]["detail"]["sha256"], &sent[0]["detail"]["conv"]), (&json!(text.len()), &json!(sha256_hex(text.as_bytes())), &json!(c0.id)));
        let answered = g.records("call", "workspace_answer_text");
        assert_eq!((&answered[0]["detail"]["bytes"], &answered[0]["detail"]["sha256"], &answered[0]["detail"]["conv"]), (&json!(11), &json!(sha256_hex(b"SECRET-WS-7")), &json!(c0.id)));
        for read in ["workspace_turns", "workspace_prompt", "workspace_chats"] {
            assert!(g.records("call", read).is_empty(), "{read} is a read");
        }
        through(&g.cx, &c, &g.w, "workspace_chat_rename", json!({ "id": id, "conv": c0.id, "title": "SECRET-WS-8" })).unwrap();
        assert_eq!(g.records("call", "workspace_chat_rename")[0]["detail"], json!({ "conv": c0.id }));
        // Another workspace's chat, one no record has, and no such workspace.
        for (ws, conv) in [(other.clone(), c0.id.clone()), (id.clone(), worktrees_core::ulid::new()), (worktrees_core::ulid::new(), c0.id.clone())] {
            assert!(through(&g.cx, &c, &g.w, "workspace_send", json!({ "id": ws, "conv": conv, "text": "x" })).is_err(), "{ws} {conv}");
        }
        assert_eq!(g.records("refused", "workspace_send").len(), 3);
        // A device reaches no row of them.
        let mut pcx = g.cx.with(g.cx.ctx.clone(), g.cx.frames.clone());
        pcx.caller = phone_caller();
        let p = phone(&g.a, 9);
        for r in dispatch::TABLE.iter().filter(|r| r.name == "workspace_chats" || r.objects.iter().any(|o| matches!(o, super::super::resolve::Obj::Workspace(_) | super::super::resolve::Obj::WorkspaceChat(..)))) {
            let refused = through(&pcx, &p, &g.w, r.name, json!({ "id": id, "conv": c0.id, "text": "x", "choice": 1, "choices": [1], "fingerprint": "f" }));
            assert_eq!(refused, Err(json!("console-only")), "{}", r.name);
        }
        assert_eq!(pane.sent.lock().unwrap().len(), 1);
    }

    /// A fold the poll landed or failed is a record of its own, with ids and
    /// the commit and nothing else.
    #[test]
    fn a_fold_the_poll_decided_is_a_record() {
        let d = dir("fold");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let (ws, chat, sha) = (worktrees_core::ulid::new(), worktrees_core::ulid::new(), "a".repeat(40));
        let note = |event, commit: Option<&str>| worktrees_api::workspacefolds::FoldNote { workspace: ws.clone(), chat: chat.clone(), event, commit: commit.map(String::from) };
        a.fold(&note("landed", Some(&sha)));
        a.fold(&note("failed", Some("--output=/etc/x")));
        let l = live(&d);
        assert_eq!((l[1]["kind"].as_str(), &l[1]["detail"]), (Some("fold"), &json!({ "event": "landed", "workspace": ws, "chat": chat, "commit": sha })));
        assert_eq!(l[2]["detail"]["commit"], Value::Null, "only a commit id");
        assert_eq!(l[1]["principal"], Value::Null, "no caller made it");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The engine's wake line is a record of its own: ids, the count, the
    /// line's length and hash, and never the line.
    #[test]
    fn a_wake_the_poll_typed_is_a_record_without_its_line() {
        let d = dir("wake");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let (ws, chat) = (worktrees_core::ulid::new(), worktrees_core::ulid::new());
        let line = worktrees_api::workspacewake::line(2, &["worktrees:kid".into()]);
        a.wake(&worktrees_api::workspacewake::WakeNote { workspace: ws.clone(), chat: "../x".into(), event: "woke", count: 2, line: line.clone() });
        let l = live(&d);
        assert_eq!(
            (l[1]["kind"].as_str(), &l[1]["detail"]),
            (Some("wake"), &json!({ "event": "woke", "workspace": ws, "chat": null, "count": 2, "len": line.len(), "sha256": sha256_hex(line.as_bytes()) }))
        );
        assert!(!std::fs::read_to_string(d.join(FILE)).unwrap().contains("worktrees:kid"), "never the line");
        assert_eq!(l[1]["principal"], Value::Null, "no caller made it");
        assert_eq!(verify(&d).broken, None);
        let _ = (chat, std::fs::remove_dir_all(&d));
    }

    /// The idea-conversation wake is a record of its own too, kind `idea`,
    /// and never the line.
    #[test]
    fn an_idea_wake_the_poll_typed_is_a_record_without_its_line() {
        let d = dir("ideawake");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let (idea, conv) = (worktrees_core::ulid::new(), worktrees_core::ulid::new());
        let line = worktrees_api::ideawake::line(1, &["jf-site:kid".into()]);
        a.idea_wake(&worktrees_api::ideawake::IdeaWakeNote { idea: idea.clone(), conv: conv.clone(), event: "woke", count: 1, line: line.clone() });
        let l = live(&d);
        assert_eq!(
            (l[1]["kind"].as_str(), &l[1]["detail"]),
            (Some("wake"), &json!({ "event": "woke", "kind": "idea", "idea": idea, "conversation": conv, "count": 1, "len": line.len(), "sha256": sha256_hex(line.as_bytes()) }))
        );
        assert!(!std::fs::read_to_string(d.join(FILE)).unwrap().contains("jf-site:kid"), "never the line");
        assert_eq!(l[1]["principal"], Value::Null, "no caller made it");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The (main) wake is a record of its own too, kind `main`, and never the
    /// line.
    /// Web access's events are records of their own kind, with the event's
    /// name and its detail, and the chain holds.
    #[test]
    fn a_web_access_event_is_a_record_of_its_own() {
        let d = dir("web");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        a.web("signed_in", json!({ "session": "s1", "passkey": "pk1", "peer": "100.101.102.103", "login": "owner@example.com" }));
        a.web("passkey_removed", json!({ "passkey": "pk1", "sessions_ended": 1 }));
        let l = live(&d);
        assert_eq!(
            (l[1]["kind"].as_str(), &l[1]["detail"]),
            (Some("web"), &json!({ "event": "signed_in", "session": "s1", "passkey": "pk1", "peer": "100.101.102.103", "login": "owner@example.com" }))
        );
        assert_eq!((l[2]["kind"].as_str(), l[2]["detail"]["event"].as_str()), (Some("web"), Some("passkey_removed")));
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_main_wake_the_poll_typed_is_a_record_without_its_line() {
        let d = dir("mainwake");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let line = worktrees_api::mainwake::line(1, &["feat-codex".into()], &[("feat-pi".into(), "failed")]);
        a.main_wake(&worktrees_api::mainwake::MainWakeNote { repo: "/r/repo".into(), event: "woke", count: 2, line: line.clone() });
        let l = live(&d);
        assert_eq!(
            (l[1]["kind"].as_str(), &l[1]["detail"]),
            (Some("wake"), &json!({ "event": "woke", "kind": "main", "repo": "/r/repo", "count": 2, "len": line.len(), "sha256": sha256_hex(line.as_bytes()) }))
        );
        let file = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!file.contains("feat-codex") && !file.contains("feat-pi"), "never the line");
        assert_eq!(l[1]["principal"], Value::Null, "no caller made it");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The auto-clean beta's removal is a record of its own: the place, the
    /// PR, a commit id only, and the message's id, never its text.
    #[test]
    fn an_auto_clean_the_poll_decided_is_a_record() {
        let d = dir("clean");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let sha = "b".repeat(40);
        let note = |merge: &str, message: &str| worktrees_api::autoclean::CleanNote {
            repo: "/r".into(),
            slug: "feat-x".into(),
            branch: "feat/x".into(),
            pr: 12,
            merge: Some(merge.into()),
            message: Some(message.into()),
            forced: true,
        };
        a.cleaned(&note(&sha, "0001797003000000-1f-00000001"));
        a.cleaned(&note("--output=/etc/x", "../../x"));
        let l = live(&d);
        assert_eq!(
            (l[1]["kind"].as_str(), &l[1]["detail"]),
            (Some("clean"), &json!({ "event": "removed", "repo": "/r", "slug": "feat-x", "branch": "feat/x", "pr": 12, "merge": sha, "message": "0001797003000000-1f-00000001", "forced": true }))
        );
        assert_eq!((&l[2]["detail"]["merge"], &l[2]["detail"]["message"]), (&Value::Null, &Value::Null), "only ids");
        assert_eq!(l[1]["principal"], Value::Null, "no caller made it");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Idea board phase 5: a plan's Start is a console act whose brief reaches
    /// the log as its length and SHA-256, never its text. A `-`-led branch is
    /// refused in the body, before anything is made; a project this host does
    /// not hold, before the body; and a device reaches none of the three rows.
    #[test]
    fn a_plan_start_is_recorded_by_hash_never_its_brief() {
        let mut g = Gate::new("planstart", Caller::console());
        let ideas = g.top.join("ideas");
        g.cx.ctx = g.cx.ctx.clone().with_ideas_dir(ideas.clone());
        let a = worktrees_core::ideas::create_at(&ideas, "Talk").unwrap().idea.id.unwrap();
        let body = format!("# Plan: T\n\n## Projects\n- {} (registered)\n\n## Work\n### Role\nproject: {}\nbranch: feat/role\n", g.root, g.root);
        let plan = worktrees_core::ideas::make_plan_at(&ideas, &[a], None, Some(&body)).unwrap();
        let id = plan.idea.id.clone().unwrap();
        let line = plan.content.lines().position(|l| l == "### Role").unwrap() + 1;
        let c = ConnAudit::new(g.a.clone(), 7, Some("127.0.0.1".into()), Caller::console());
        let brief = "do the SECRET-BRIEF-1 thing";
        let start = |branch: &str, repo: &str| json!({ "id": id, "line": line, "title": "Role", "repo": repo, "branch": branch, "brief": brief });
        let e = through(&g.cx, &c, &g.w, "plan_start", start("--all", &g.root)).unwrap_err();
        assert!(e.as_str().unwrap().contains("may not begin with"), "{e}");
        // The scratch repo is the resolver's, not the registry file's, so the
        // body refuses it: nothing is created, and the plan is as it was.
        let e = through(&g.cx, &c, &g.w, "plan_start", start("feat/role", &g.root)).unwrap_err();
        assert!(e.as_str().unwrap().contains("not a registered project"), "{e}");
        assert_eq!(worktrees_core::ideas::read_at(&ideas, &id).unwrap().content, plan.content);
        assert!(!std::path::Path::new(&g.root).join(".worktrees/feat-role").exists());
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-BRIEF"), "the brief reached the log:\n{raw}");
        let recs = g.records("call", "plan_start");
        assert_eq!(recs.len(), 2, "{recs:#?}");
        assert_eq!((&recs[1]["detail"]["bytes"], &recs[1]["detail"]["sha256"]), (&json!(brief.len()), &json!(sha256_hex(brief.as_bytes()))));
        assert_eq!((&recs[1]["detail"]["branch"], &recs[1]["outcome"]), (&json!("feat/role"), &json!("err")));
        // A project or a place this host does not hold never reaches the body.
        assert!(through(&g.cx, &c, &g.w, "plan_start", start("feat/role", "/nowhere")).is_err());
        assert!(through(&g.cx, &c, &g.w, "plan_link_place", json!({ "id": id, "line": line, "title": "Role", "repo": g.root, "slug": "-x" })).is_err());
        assert!(through(&g.cx, &c, &g.w, "plan_set_project", json!({ "id": id, "name": "x", "root": "/nowhere" })).is_err());
        assert_eq!(g.records("refused", "plan_start").len(), 1);
        assert_eq!(g.records("refused", "plan_link_place").len(), 1, "a slug that names no place");
        // A device reaches none of them.
        let mut pcx = g.cx.with(g.cx.ctx.clone(), g.cx.frames.clone());
        pcx.caller = phone_caller();
        let p = phone(&g.a, 9);
        for (cmd, args) in [
            ("plan_start", start("feat/role", &g.root)),
            ("plan_link_place", json!({ "id": id, "line": line, "title": "Role", "repo": g.root, "slug": "(main)" })),
            ("plan_set_project", json!({ "id": id, "name": "x", "root": g.root })),
        ] {
            assert_eq!(through(&pcx, &p, &g.w, cmd, args), Err(json!("console-only")), "{cmd}");
        }
    }

    /// A slash command is recorded by its NAME, and its argument by length
    /// and SHA-256 — never the argument; a "name" that has no command name's
    /// shape is not recorded either (a device's free text in its place).
    #[test]
    fn an_agent_command_is_recorded_by_name_never_its_argument() {
        let mut g = Gate::new("agentcmd", phone_caller());
        let (_pane, session) = g.agent(super::super::tests::CLAUDE_EMPTY);
        let c = phone(&g.a, 9);
        let run = |name: &str, args: &str| through(&g.cx, &c, &g.w, "agent_command", json!({ "repo": g.root, "slug": "(main)", "session": session, "name": name, "args": args }));
        let _ = run("/compact", "keep SECRET-ARGS-1");
        let _ = run("/x SECRET-NAME-2", "");
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-ARGS") && !raw.contains("SECRET-NAME"), "free text reached the log:\n{raw}");
        let rec = g.records("call", "agent_command");
        assert_eq!(rec.len(), 2, "{rec:#?}");
        assert_eq!(rec[0]["detail"]["command"], json!("compact"));
        assert_eq!(rec[0]["detail"]["bytes"], json!("keep SECRET-ARGS-1".len()));
        assert_eq!(rec[0]["detail"]["sha256"], json!(sha256_hex(b"keep SECRET-ARGS-1")));
        assert_eq!(rec[0]["detail"]["session"], json!(session));
        assert_eq!(rec[0]["cap"], json!("instruct"));
        assert_eq!(rec[1]["detail"]["command"], json!("(not a command name)"));
        assert!(rec[1]["detail"].get("bytes").is_none());
    }

    /// A shell line is recorded as the name `!` and its command's length and
    /// SHA-256, never the command — refused (this phone lacks admin and
    /// stream) or not: the record is the same shape.
    #[test]
    fn a_shell_line_is_recorded_as_bang_never_its_command() {
        let mut g = Gate::new("agentbang", phone_caller());
        let (_pane, session) = g.agent(super::super::tests::CLAUDE_EMPTY);
        let c = phone(&g.a, 9);
        let cmd = "echo SECRET-SHELL-1";
        let _ = through(&g.cx, &c, &g.w, "agent_command", json!({ "repo": g.root, "slug": "(main)", "session": session, "name": "!", "args": cmd }));
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-SHELL"), "the command reached the log:\n{raw}");
        let rec = g.records("call", "agent_command");
        assert_eq!(rec.len(), 1, "{rec:#?}");
        assert_eq!(rec[0]["detail"]["command"], json!("!"));
        assert_eq!(rec[0]["detail"]["bytes"], json!(cmd.len()));
        assert_eq!(rec[0]["detail"]["sha256"], json!(sha256_hex(cmd.as_bytes())));
        assert_eq!(rec[0]["cap"], json!("instruct"));
    }

    /// A file for the agent is recorded by its size, the SHA-256 of its
    /// bytes and the kind the host found — never the bytes (nor their
    /// base64) and never the user's name for it: not when it is kept, not
    /// when the body refuses it, and a resolver's refusal once. It is
    /// `instruct`, so a device's attach spends `DRIVE`.
    #[test]
    fn an_attach_is_recorded_by_size_hash_and_kind_never_its_bytes_or_name() {
        let g = Gate::new("attach", phone_caller());
        let c = phone(&g.a, 9);
        let png: &[u8] = b"\x89PNG\r\n\x1a\nSECRET-BYTES-1";
        let attach = |name: &str, bytes: &[u8], slug: &str| {
            let data = worktrees_api::files::b64_encode(bytes);
            through(&g.cx, &c, &g.w, "agent_attach", json!({ "repo": g.root, "slug": slug, "name": name, "data": data }))
        };
        let r = attach("SECRET-NAME-payslip.png", png, "(main)").unwrap();
        assert_eq!((r["kind"].as_str(), r["bytes"].as_u64()), (Some("image"), Some(png.len() as u64)), "{r}");
        let text_with_nul: &[u8] = b"SECRET-BYTES-2\0";
        let refused = attach("SECRET-NAME-2.txt", text_with_nul, "(main)");
        assert!(refused.as_ref().is_err_and(|e| e.as_str().is_some_and(|e| e.starts_with("attach-type: "))), "{refused:?}");
        assert!(attach("SECRET-NAME-3.png", png, "no-such-place").is_err(), "the resolver refuses a place that is not one");
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        for secret in ["SECRET-NAME", "SECRET-BYTES", "payslip", &worktrees_api::files::b64_encode(png)[..12]] {
            assert!(!raw.contains(secret), "{secret:?} reached the log:\n{raw}");
        }
        let rec = g.records("call", "agent_attach");
        assert_eq!(rec.len(), 2, "{rec:#?}");
        assert_eq!(rec[0]["detail"], json!({ "bytes": png.len(), "sha256": sha256_hex(png), "kind": "image" }), "exactly these");
        assert_eq!(rec[0]["detail"]["sha256"], json!(r["sha256"]), "the hash the device was answered");
        assert_eq!((rec[0]["cap"].as_str(), rec[0]["outcome"].as_str()), (Some("instruct"), Some("ok")));
        assert_eq!(rec[1]["detail"], json!({ "bytes": text_with_nul.len(), "sha256": sha256_hex(text_with_nul) }), "no kind on a refusal");
        assert_eq!(rec[1]["outcome"], json!("err"));
        assert_eq!(g.records("refused", "agent_attach").len(), 1, "recorded once");
    }

    /// Free text into a prompt's field is recorded like a line — length,
    /// SHA-256, and which choice of which prompt — never its text; a
    /// multi-select's answer by its boxes.
    #[test]
    fn an_agent_text_answer_is_recorded_by_length_and_hash_never_its_text() {
        let mut g = Gate::new("agenttext", phone_caller());
        let (pane, _) = g.agent(super::super::tests::CLAUDE_TYPE_SOMETHING);
        *pane.typed.lock().unwrap() = Some(super::super::tests::CLAUDE_TYPED);
        let c = phone(&g.a, 9);
        let p = through(&g.cx, &c, &g.w, "agent_prompt", json!({ "repo": g.root, "slug": "(main)" })).unwrap();
        let fp = p["fingerprint"].as_str().unwrap().to_string();
        // `penguins` is what the fixture shows typed; the secret is the record's test.
        let r = through(&g.cx, &c, &g.w, "agent_answer_text", json!({ "repo": g.root, "slug": "(main)", "choice": 4, "fingerprint": fp, "text": "penguins" }));
        assert_eq!(r.map(|v| v["confirmed"].clone()), Ok(json!(true)));
        let refused = through(&g.cx, &c, &g.w, "agent_answer_text", json!({ "repo": g.root, "slug": "(main)", "choice": 4, "fingerprint": fp, "text": "SECRET-ANSWER\nline two" }));
        assert!(refused.is_err(), "a control character: the body refuses");
        let raw = std::fs::read_to_string(g.d.join(FILE)).unwrap();
        assert!(!raw.contains("SECRET-ANSWER") && !raw.contains("penguins"), "the text reached the log:\n{raw}");
        let rec = g.records("call", "agent_answer_text");
        assert_eq!(rec.len(), 2, "{rec:#?}");
        assert_eq!(rec[0]["detail"]["bytes"], json!("penguins".len()));
        assert_eq!(rec[0]["detail"]["sha256"], json!(sha256_hex(b"penguins")));
        assert_eq!((rec[0]["detail"]["choice"].as_u64(), rec[0]["detail"]["fingerprint"].as_str()), (Some(4), Some(fp.as_str())));
        assert_eq!(rec[0]["cap"], json!("instruct"));
        let m = through(&g.cx, &c, &g.w, "agent_answer_many", json!({ "repo": g.root, "slug": "(main)", "choices": [1, 3], "fingerprint": "f00" }));
        assert!(m.is_err(), "the prompt changed");
        let rec = g.records("call", "agent_answer_many");
        assert_eq!((rec[0]["detail"]["choices"].clone(), rec[0]["cap"].clone()), (json!([1, 3]), json!("answer")));
    }

    /// A stop is recorded as an `instruct` act (drive-class: it spends
    /// `DRIVE`) with whether it was SEEN to stop, since an unconfirmed stop
    /// is `ok` on the wire too; a refused one (nothing running) is `err`.
    #[test]
    fn an_agent_stop_is_recorded_as_instruct_with_whether_it_stopped() {
        let mut g = Gate::new("agentstop", phone_caller());
        let (pane, _) = g.agent(super::super::tests::CLAUDE_BUSY);
        let c = phone(&g.a, 9);
        let place = json!({ "repo": g.root, "slug": "(main)" });
        let r = through(&g.cx, &c, &g.w, "agent_interrupt", place.clone());
        assert_eq!(r.map(|v| v["interrupted"].clone()), Ok(json!(true)));
        assert!(through(&g.cx, &c, &g.w, "agent_interrupt", place.clone()).is_err(), "nothing running: refused");
        assert_eq!(*pane.keys.lock().unwrap(), vec![worktrees_core::tmux::Key::Escape]);
        // A turn that never stops: `ok` on the wire, and the record says so.
        let session = worktrees_core::Project::discover(Path::new(&g.root)).unwrap().session_name("(main)");
        let busy = super::super::tests::CLAUDE_BUSY;
        g.cx.ctx = g.cx.ctx.clone().with_agents(worktrees_api::agents::Agents::new(super::super::tests::ScriptedAgent::new(&session, busy, busy)));
        let r = through(&g.cx, &c, &g.w, "agent_interrupt", place);
        assert_eq!(r.map(|v| v["unconfirmed"].clone()), Ok(json!(true)));
        let rec = g.records("call", "agent_interrupt");
        assert_eq!(rec.len(), 3, "{rec:#?}");
        assert_eq!((rec[0]["outcome"].as_str(), rec[0]["cap"].as_str()), (Some("ok"), Some("instruct")));
        assert_eq!(rec[0]["detail"]["interrupted"], json!(true));
        assert_eq!(rec[1]["outcome"].as_str(), Some("err"));
        assert!(rec[1]["detail"].get("interrupted").is_none());
        assert_eq!((rec[2]["outcome"].as_str(), rec[2]["detail"]["interrupted"].clone()), (Some("ok"), json!(false)));
    }

    /// #559's gate reaches the agent rows through the normal chain: past its
    /// `DRIVE` budget a device's answer and send are refused `audit-budget`
    /// before their bodies run, and nothing reaches the pane.
    #[test]
    fn a_send_that_stopped_is_recorded_as_err_through_the_real_row() {
        use worktrees_core::harness::SendOutcome::{Emptied, Foreign, Lost, Stopped};
        let mut g = Gate::new("agentstopped", phone_caller());
        let (pane, session) = g.agent(super::super::tests::CLAUDE_EMPTY);
        let c = phone(&g.a, 9);
        let cases = [
            Stopped { pasted: 4, total: 9, why: "a prompt opened".into() },
            Foreign,
            Lost { pasted: 4, total: 9 },
            Emptied { pasted: 4, total: 9 },
        ];
        for (i, outcome) in cases.into_iter().enumerate() {
            *pane.outcome.lock().unwrap() = Some(outcome);
            let answer = g.send(&c, &session, "one\ntwo").unwrap();
            assert_eq!((&answer["delivered"], &answer["stopped"]), (&json!(false), &json!(true)), "{answer}");
            assert_eq!(g.records("call", "agent_send")[i]["outcome"], json!("err"), "case {i}");
        }
        *pane.outcome.lock().unwrap() = None;
        assert_eq!(g.send(&c, &session, "one\ntwo").map(|v| v["delivered"].clone()), Ok(json!(true)));
        assert_eq!(g.records("call", "agent_send")[4]["outcome"], json!("ok"), "a send that went is ok");
    }

    #[test]
    fn past_its_drive_budget_a_devices_answer_and_send_are_refused() {
        let mut g = Gate::new("agentgate", phone_caller());
        let (pane, session) = g.agent(super::super::tests::CLAUDE_TRUST);
        let c = phone(&g.a, 9);
        let p = through(&g.cx, &c, &g.w, "agent_prompt", json!({ "repo": g.root, "slug": "(main)" })).unwrap();
        let fp = p["fingerprint"].as_str().unwrap().to_string();
        g.a.freeze();
        g.spend(&c);
        let answer = through(&g.cx, &c, &g.w, "agent_answer", json!({ "repo": g.root, "slug": "(main)", "choice": 1, "fingerprint": fp }));
        let send = g.send(&c, &session, "one more thing");
        for r in [answer, send] {
            assert!(matches!(&r, Err(Value::String(e)) if e.starts_with("audit-budget")), "{r:?}");
        }
        assert!(pane.untouched(), "neither body ran");
        assert!(through(&g.cx, &c, &g.w, "agent_prompt", json!({ "repo": g.root, "slug": "(main)" })).is_ok(), "a read is never gated");
    }

    /// The seconds the gate's answer says to wait.
    fn retry_secs(answer: &str) -> u64 {
        answer.split("try again in ").nth(1).and_then(|t| t.split(' ').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{answer}"))
    }

    /// Past its `DRIVE` budget, a device's drive-class act is REFUSED — told
    /// in words when to try again — and never coalesced: every one that ran
    /// is a record of its own. An ordinary write past ITS budget is still
    /// served and counted into the acts episode, and a read is served.
    #[test]
    fn over_its_drive_budget_a_drive_act_is_refused_and_a_write_or_read_is_served() {
        let g = Gate::new("gate", phone_caller());
        let c = phone(&g.a, 9);
        let (ran, answer) = g.spend(&c);
        assert!(ran >= 100, "a phone session's worth runs first: {ran}");
        assert!(answer.contains("try again in") && retry_secs(&answer) >= 1, "{answer}");
        assert_eq!(g.records("call", "write_file").len(), ran, "every drive-class act that ran is its own record");
        // Settled at what each record cost: the budget bounds BYTES written.
        let bytes: usize = raw_lines(&g.d.join(FILE)).iter().filter(|l| l.contains("\"write_file\"") && l.contains("\"call\"")).map(|l| l.len() + 1).sum();
        assert!((bytes as f64) <= DRIVE.burst + RESERVE_SLACK + 2.0 * DRIVE.per_sec, "{bytes} bytes of drive-class records past a {} burst", DRIVE.burst);
        assert!(budget_lines(&g.d).iter().all(|r| r["detail"]["class"] != "drive"), "drive-class acts never coalesce");
        for i in 0..1000 {
            call(&c, "set_note", json!({ "repo": g.root, "slug": format!("s{i}"), "note": "x" }));
        }
        let note = through(&g.cx, &c, &g.w, "set_note", json!({ "repo": g.root, "slug": "feat", "note": "x" }));
        assert!(!format!("{note:?}").contains("audit-budget"), "an ordinary write is not gated: {note:?}");
        let read = through(&g.cx, &c, &g.w, "read_file", json!({ "path": format!("{}/src/lib.rs", g.root) }));
        assert!(!format!("{read:?}").contains("audit-budget"), "a read is not gated: {read:?}");
        assert!(g.records("refused", "set_note").is_empty() && g.records("refused", "read_file").is_empty());
        drop(c);
        let acts = budget_lines(&g.d).into_iter().find(|r| r["detail"]["class"] == "acts" && r["detail"]["episode"] == "ended").unwrap();
        assert!(acts["detail"]["tally"].as_object().unwrap().keys().any(|k| k.starts_with("call set_note")), "{acts}");
    }

    /// The gate is a budget, not a ban: once the time it named has passed,
    /// the device's drive-class act runs again, and is recorded — however
    /// often it tried in between, because a refusal is charged to its
    /// refusals and never to the budget it was refused for.
    #[test]
    fn the_refill_the_answer_names_lets_a_drive_act_through_again() {
        let g = Gate::new("gate-refill", phone_caller());
        let c = phone(&g.a, 9);
        g.a.freeze();
        let (ran, answer) = g.spend(&c);
        for _ in 0..5 {
            assert!(format!("{:?}", g.drive(&c)).contains("audit-budget"), "too soon");
        }
        g.a.advance(Duration::from_secs(retry_secs(&answer)));
        let again = g.drive(&c);
        assert!(!format!("{again:?}").contains("audit-budget"), "{again:?}");
        assert_eq!(g.records("call", "write_file").len(), ran + 1);
        drop(c);
    }

    /// Acts in flight together cannot pass on the same bytes: each reserves
    /// what ITS record will cost — a long path pays for its length — under
    /// the log's lock, before any of them ends. However many a device holds
    /// in flight, what they write stays inside the burst.
    #[test]
    fn drive_acts_in_flight_together_reserve_their_own_cost() {
        let d = dir("gate-inflight");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        let resolved = Resolved { needs: vec![Capability::Write, Capability::Instruct], ..Default::default() };
        let long = format!("/r/{}/AGENTS.md", "p".repeat(MAX_IDENT));
        let mut held = Vec::new();
        loop {
            let a = args(json!({ "path": long, "content": "x", "expected_mtime": null }));
            match c.allow(row("write_file"), &a, &resolved) {
                Ok(Some(p)) => held.push(p),
                Ok(None) => panic!("a device's instruction write is drive-class"),
                Err(r) => {
                    assert_eq!(r.kind, RefusalKind::AuditBudget);
                    break;
                }
            }
            assert!(held.len() < 10_000, "never refused");
        }
        let n = held.len();
        for p in held {
            c.end(p, Outcome::Ok(&Value::Null));
        }
        let bytes: usize = raw_lines(&d.join(FILE)).iter().filter(|l| l.contains("\"write_file\"")).map(|l| l.len() + 1).sum();
        assert!((bytes as f64) <= DRIVE.burst + RESERVE_SLACK, "{n} acts in flight wrote {bytes} bytes past a {} burst", DRIVE.burst);
        assert!(n > 10, "{n}");
        drop(c);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// No debt is forgiven: a device that made the log write more than its
    /// budget (an episode's records, a record that cost more than reserved)
    /// pays all of it back before its next record is written in full.
    #[test]
    fn a_debt_is_paid_in_full_however_deep() {
        let t0 = Instant::now();
        let mut b = Bucket::full(DRIVE, t0);
        b.debit(DRIVE, 3.0 * DRIVE.burst, t0);
        assert_eq!(b.tokens, -2.0 * DRIVE.burst);
        let paid = Duration::from_secs_f64(2.0 * DRIVE.burst / DRIVE.per_sec);
        assert!(!b.take(DRIVE, 1.0, t0 + paid - Duration::from_secs(1)), "still in debt a second before it is paid");
        assert!(b.take(DRIVE, 1.0, t0 + paid + Duration::from_secs(1)));
        b.debit(DRIVE, -10.0 * DRIVE.burst, t0 + paid);
        assert_eq!(b.tokens, DRIVE.burst, "a refund never lifts it past its burst");
    }

    /// The console is the owner at the host, and never gated.
    #[test]
    fn the_console_is_never_gated() {
        let g = Gate::new("gate-console", Caller::console());
        let c = console(&g.a);
        for _ in 0..400 {
            assert!(!format!("{:?}", g.drive(&c)).contains("audit-budget"));
        }
        assert_eq!(g.records("call", "write_file").len(), 400);
        assert!(g.records("refused", "write_file").is_empty());
    }

    /// Every refused act is a record of its own, recorded ONCE (by the
    /// dispatcher's one refusal path), with its reason and its answer — and
    /// charged to the device's refusals, not to the budget it was refused
    /// for, so a refusal never keeps that budget spent.
    #[test]
    fn every_refused_drive_act_is_its_own_record() {
        let g = Gate::new("gate-each", phone_caller());
        let c = phone(&g.a, 9);
        let (ran, _) = g.spend(&c);
        for _ in 0..5 {
            assert!(format!("{:?}", g.drive(&c)).contains("audit-budget"));
        }
        let refused = g.records("refused", "write_file");
        assert_eq!(refused.len(), 6, "{refused:#?}");
        for r in &refused {
            assert_eq!((r["detail"]["reason"].as_str(), r["device"].as_str()), (Some("audit-budget"), Some("d_phone")), "{r}");
            assert!(r["detail"]["why"].as_str().is_some_and(|w| w.contains("try again in")), "{r}");
        }
        assert_eq!(g.records("call", "write_file").len(), ran, "none of them ran");
        drop(c);
    }

    /// #538's limit episodes are always written, and a device pays for them
    /// out of its refusals: limits tripped spend the bytes it may make the
    /// log write.
    #[test]
    fn a_devices_limit_episodes_are_paid_from_its_refusals() {
        let d = dir("limit-debit");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        for _ in 0..60 {
            c.limit_began("request_rate", "rate");
        }
        assert_eq!(live(&d).iter().filter(|r| r["detail"]["class"] == "limit").count(), 60, "always written");
        c.unknown("nope");
        assert_eq!(written_by_phone(&d, "refused") - 60, 0, "the refusal after them is counted, not written");
        assert!(budget_lines(&d).iter().any(|r| r["detail"]["class"] == "refusals"));
        drop(c);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The console is the owner at the host: never budgeted, whatever it
    /// does (a same-user process can rewrite the file anyway, §1).
    #[test]
    fn the_console_is_never_budgeted() {
        let d = dir("budget-console");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = console(&a);
        for i in 0..500 {
            call(&c, "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
            c.unknown("nope");
        }
        assert!(budget_lines(&d).is_empty());
        assert_eq!(live(&d).iter().filter(|l| l["device"] == json!("loopback")).count(), 1000);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The ceiling the budget promises: a device flooding both budgets flat
    /// out for an hour writes about what `ACTS` and `REFUSALS` refill plus
    /// their episode records — kilobytes, where 50 records a second would
    /// have been tens of megabytes.
    #[test]
    fn an_hour_of_flood_from_one_device_writes_its_ceiling() {
        let d = dir("budget-hour");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let c = phone(&a, 9);
        for _ in 0..3600 {
            a.advance(Duration::from_secs(1));
            for i in 0..50 {
                if i % 2 == 0 {
                    c.unknown("nope");
                } else {
                    call(&c, "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
                }
            }
        }
        drop(c);
        let bytes: u64 = (1..KEEP).map(rotated_name).chain([FILE.to_string()]).filter_map(|n| std::fs::metadata(d.join(n)).ok()).map(|m| m.len()).sum();
        let ceiling = ACTS.burst + REFUSALS.burst + 3600.0 * (ACTS.per_sec + REFUSALS.per_sec) + 8.0 * 1024.0;
        assert!((bytes as f64) < ceiling, "{bytes} bytes in an hour, ceiling {ceiling}");
        let counted: u64 = budget_lines(&d).iter().filter_map(|r| r["detail"]["count"].as_u64()).sum();
        let written = written_by_phone(&d, "refused") as u64 + written_by_phone(&d, "call") as u64;
        assert_eq!(counted + written, 3600 * 50, "every record is written or counted");
        assert_eq!(verify(&d).broken, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Refused device keys are auth failures (§5.1): one episode with the
    /// failed handshakes, its first a record naming the key, the rest
    /// counted — and a known device's knock alerts once per episode for
    /// each reason, not once per knock (§5.3).
    #[test]
    fn refused_keys_join_the_auth_episode_and_alert_once_per_device() {
        let d = dir("knock");
        let host = Arc::new(Catch::default());
        let (a, _) = Audit::open(&d, Some(host.clone()), Fleet::none());
        let knock = |subject: Option<Subject>, why| {
            a.device_event(&DeviceEvent::ConnectRefused { subject, spki_sha256: "f".repeat(64), why, peer: None });
        };
        for _ in 0..5 {
            knock(None, ConnectRefusal::Unknown);
            knock(Some(owner_subject("d_lost")), ConnectRefusal::Revoked);
            a.auth_failed("handshake", 1, Some("127.0.0.1".into()));
        }
        knock(Some(owner_subject("d_lost")), ConnectRefusal::Disabled);
        a.stopped();
        let l = live(&d);
        let auth: Vec<&Value> = l.iter().filter(|r| r["kind"] == "auth").collect();
        assert_eq!(auth.len(), 2, "one began, one ended: {auth:#?}");
        assert_eq!((auth[0]["detail"]["reason"].as_str(), auth[0]["detail"]["key"].clone()), (Some("unknown-key"), json!("f".repeat(64))));
        assert_eq!(auth[1]["detail"]["count"].as_u64(), Some(16));
        assert_eq!(auth[1]["detail"]["reasons"], json!({ "disabled": 1, "handshake": 5, "revoked": 5, "unknown-key": 5 }));
        let alerts: Vec<&Value> = l.iter().filter(|r| r["kind"] == "alert").collect();
        assert_eq!(alerts.len(), 2, "revoked once, disabled once: {alerts:#?}");
        assert_eq!(alerts[0]["detail"], json!({ "alert": "device", "event": "connect_refused", "reason": "revoked", "subject": { "principal": "owner", "device": "d_lost" } }));
        assert_eq!(host.0.lock().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    // ── §5.2's evidence ─────────────────────────────────────────────────────

    /// What the chain says each device was given, read back as a boot reads
    /// it: an enrollment, then every record that set a field, and nothing for
    /// a device the chain never enrolled.
    #[test]
    fn the_chain_is_the_evidence_a_boot_reads() {
        let d = dir("evidence");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        let s = owner_subject("d_new");
        a.device_event(&DeviceEvent::Enrolled { subject: s.clone(), name: "Phone".into(), platform: Platform::Ios, fields: fields("d_new") });
        a.device_event(&DeviceEvent::Enrolled { subject: owner_subject("d_old"), name: "Old".into(), platform: Platform::Macos, fields: fields("d_old") });
        let wide = Grant { capabilities: Caps::of(&[Capability::Read, Capability::Write]), projects: Projects::only(["/p".to_string()]) };
        let narrow = Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All };
        a.device_event(&DeviceEvent::ScopeChanged { subject: s.clone(), by: Actor::Console, from: narrow, to: wide.clone(), widened: true, reduced: true });
        a.device_event(&DeviceEvent::ExpiryChanged { subject: s.clone(), from: Expiry::default(), to: Expiry::Never });
        a.device_event(&DeviceEvent::StepupChanged { subject: s.clone(), required: true });
        a.device_event(&DeviceEvent::Disabled { subject: s.clone(), reason: DisabledReason::Idle, by: Actor::Serve });
        a.device_event(&DeviceEvent::Enabled { subject: s.clone() });
        a.device_event(&DeviceEvent::Revoked { subject: owner_subject("d_old"), by: Actor::Console });
        // A record about a device the chain never enrolled sets nothing.
        a.device_event(&DeviceEvent::Disabled { subject: owner_subject("d_ghost"), reason: DisabledReason::Idle, by: Actor::Serve });
        let ev = evidence(&d, &verify(&d));
        let mut want = fields("d_new");
        (want.caps, want.projects, want.expiry, want.stepup_required) = (wide.capabilities, wide.projects.clone(), Expiry::Never, true);
        assert_eq!(ev.get(&DeviceId::new("d_new")), Some(&want));
        assert!(ev.get(&DeviceId::new("d_old")).is_some_and(|f| f.revoked_at.is_some()));
        assert_eq!(ev.len(), 2, "{ev:#?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A checkpoint is where a boot reads from: its list replaces what came
    /// before, whose files may be gone, but a tombstone stays one; and a
    /// `null` list vouches for nothing, so what came before stands.
    #[test]
    fn a_checkpoint_replaces_the_evidence_before_it_and_keeps_tombstones() {
        let enrolled = |id: &str| json!({ "kind": "device", "ts": "2027-01-15T08:00:00Z", "detail": { "event": "enrolled", "fields": fields(id) } });
        let revoked = |id: &str| json!({ "kind": "device", "ts": "2027-01-15T08:00:00Z", "detail": { "event": "revoked", "subject": owner_subject(id) } });
        let checkpoint = |list: Value| json!({ "kind": "checkpoint", "detail": { "reason": "rotated", "devices": list } });
        let mut ev = HashMap::new();
        for r in [enrolled("d_gone"), enrolled("d_dead"), revoked("d_dead"), enrolled("d_kept")] {
            apply_evidence(&mut ev, &r);
        }
        apply_evidence(&mut ev, &checkpoint(Value::Null));
        assert_eq!(ev.len(), 3, "a null list vouches for nothing new: {ev:#?}");
        apply_evidence(&mut ev, &checkpoint(json!([fields("d_kept")])));
        let mut ids: Vec<&str> = ev.keys().map(DeviceId::as_str).collect();
        ids.sort();
        assert_eq!(ids, vec!["d_dead", "d_kept"], "the list replaces the rest, and the tombstone stays");
        assert!(ev[&DeviceId::new("d_dead")].revoked_at.is_some());
    }

    /// The point of a checkpoint's devices (§5.1): once rotation has removed
    /// every file that held a device's enrollment, the newest checkpoint is
    /// still its evidence — read from the registry, so it says what serve
    /// holds.
    #[test]
    fn a_device_whose_enrollment_rotated_away_is_vouched_for_by_the_checkpoint() {
        let d = dir("evidence-cp");
        let reg = Arc::new(DeviceRegistry::in_memory());
        let (a, _) = Audit::open_with(&d, None, Fleet::of(&reg), 900);
        a.hear(&reg);
        let e = Enrollment {
            principal: PrincipalId::owner(),
            name: "Mac".into(),
            platform: Platform::Macos,
            spki_sha256: "7".repeat(64),
            stepup_spki_sha256: None,
            grant: Grant { capabilities: Caps::of(&[Capability::Read]), projects: Projects::All },
            expiry: Expiry::default(),
            addr: None,
        };
        let mac = reg.enroll(e, now()).unwrap();
        for i in 0..60 {
            call(&console(&a), "set_note", json!({ "repo": "/r", "slug": format!("s{i}"), "note": "x" }));
        }
        let v = verify(&d);
        assert!(v.first_seq.unwrap() > 1, "the genesis file is gone: {v:?}");
        let held: String = v.files.iter().map(|n| std::fs::read_to_string(d.join(n)).unwrap()).collect();
        assert!(!held.contains("\"enrolled\""), "no enrollment record is left on disk");
        let ev = evidence(&d, &v);
        assert_eq!(ev.get(&mac.id), Some(&mac.security()), "{ev:#?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Nothing past a break in the chain is evidence — nor the record before
    /// the break, which is the one an edit would have changed: a forged
    /// enrollment slipped into the middle of the log vouches for nothing.
    #[test]
    fn a_record_past_a_break_is_not_evidence() {
        let d = dir("evidence-break");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        a.device_event(&DeviceEvent::Enrolled { subject: owner_subject("d_real"), name: "Real".into(), platform: Platform::Macos, fields: fields("d_real") });
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "t", "note": "x" }));
        a.device_event(&DeviceEvent::Enrolled { subject: owner_subject("d_later"), name: "Later".into(), platform: Platform::Macos, fields: fields("d_later") });
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        // The second set_note, rewritten into an enrollment of a forged device.
        let forged = lines[4].replace("\"d_later\"", "\"d_forged\"");
        lines[3] = forged;
        write_lines(&p, &lines);
        let v = verify(&d);
        assert!(v.broken.is_some());
        let ev = evidence(&d, &v);
        assert!(ev.contains_key(&DeviceId::new("d_real")), "{ev:#?}");
        assert!(!ev.contains_key(&DeviceId::new("d_forged")) && !ev.contains_key(&DeviceId::new("d_later")), "{ev:#?}");
        let _ = std::fs::remove_dir_all(&d);

        // An enrollment edited IN PLACE to grant more: its own `prev` still
        // holds, and the chain breaks at the line after it — which is why the
        // record before a break is not evidence either.
        let d = dir("evidence-edit");
        let (a, _) = Audit::open(&d, None, Fleet::none());
        a.device_event(&DeviceEvent::Enrolled { subject: owner_subject("d_real"), name: "Real".into(), platform: Platform::Macos, fields: fields("d_real") });
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        let p = d.join(FILE);
        let mut lines = raw_lines(&p);
        assert!(lines[1].contains("\"enrolled\"") && lines[1].contains("[\"read\"]"), "{}", lines[1]);
        lines[1] = lines[1].replace("[\"read\"]", "[\"read\",\"write\",\"stream\",\"instruct\",\"answer\",\"admin\"]");
        write_lines(&p, &lines);
        let v = verify(&d);
        assert_eq!(v.broken.as_ref().map(|b| b.line), Some(3), "{v:?}");
        let ev = evidence(&d, &v);
        assert!(ev.get(&DeviceId::new("d_real")).is_none_or(|f| f.caps == Caps::of(&[Capability::Read])), "the widened grant is not evidence: {ev:#?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A checkpoint written before the boot cross-check vouches for nothing:
    /// its list is `null`, not the devices.json serve found — or a forged
    /// device in it would be carried on as evidence by every later boot.
    #[test]
    fn a_checkpoint_before_the_cross_check_vouches_for_nothing() {
        let d = dir("vouch");
        let first = DeviceRegistry::open(&d);
        let e = Enrollment {
            principal: PrincipalId::owner(),
            name: "Forged".into(),
            platform: Platform::Macos,
            spki_sha256: "9".repeat(64),
            stepup_spki_sha256: None,
            grant: Grant::everything(),
            expiry: Expiry::Never,
            addr: None,
        };
        let forged = first.enroll(e, now()).unwrap();
        drop(first);
        let reg = Arc::new(DeviceRegistry::open(&d));
        let (a, _) = Audit::open(&d, None, Fleet::of(&reg));
        call(&console(&a), "set_note", json!({ "repo": "/r", "slug": "s", "note": "x" }));
        let cp = &live(&d)[0];
        assert_eq!((cp["kind"].as_str(), cp["detail"]["devices"].clone()), (Some("checkpoint"), Value::Null), "{cp}");
        let ev = evidence(&d, &verify(&d));
        assert!(ev.is_empty(), "{ev:#?}");
        assert_eq!(reg.cross_check(&ev, now()).unwrap(), vec![forged.id.clone()]);
        assert_eq!(worktrees_core::authz::Registry::device_grant(&*reg, &PrincipalId::owner(), &forged.id), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
