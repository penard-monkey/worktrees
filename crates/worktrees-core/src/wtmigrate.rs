//! `riverpup migrate`: copy a Worktrees install into Riverpup
//! (docs/proposals/riverpup-standalone.md).
//!
//! Riverpup is its own program. It never reads Worktrees' folders except
//! here, and here it only COPIES: Worktrees keeps every file and keeps
//! working. A run with no `--apply` only says what it would do.
//!
//! What it does, by area:
//! - the five folders (config, cache, data, state and the app's), each file
//!   by the rules in [`plan_copy`], with a record of what it copied so a
//!   second run can tell Worktrees' newer copy from a change made in Riverpup;
//! - the user-scope MCP server of Claude, Codex and pi: `worktrees` is
//!   replaced by `riverpup` through each harness's own CLI, never by writing
//!   its config, and a hand-extended entry is left alone and named (D5, D19);
//! - reports, never edits: Claude permission rules naming Worktrees' tools,
//!   `WORKTREES_*` variables in shell profiles and scripts (D7), the
//!   developer staging agent (D17, which `--apply` unloads), and the paths a
//!   user deletes once Worktrees is no longer wanted.

use std::collections::BTreeMap;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::mcpsetup::{SERVER_KEY, WORKTREES_SERVER_KEY, WORKTREES_TOOL_PREFIX};
use crate::userdirs::MIGRATION_RECORD;

/// Worktrees' app identifier; the api crate's `hostenv` has the same, and
/// the CLI passes the app folders in.
const WORKTREES_IDENT: &str = "net.casadelvalle.worktrees";
const WORKTREES_CLI: &str = crate::profile::WORKTREES_CLI_NAME;
const PROVIDER_VAR: &str = "RIVERPUP_MCP_PROVIDER";

// ── where ────────────────────────────────────────────────────────────────────

/// One area: Worktrees' folder and Riverpup's.
#[derive(Clone, Debug, Serialize)]
pub struct Pair {
    pub old: PathBuf,
    pub new: PathBuf,
}

/// Everything the migration reads or writes, so tests can point it at a
/// scratch HOME.
#[derive(Clone, Debug, Serialize)]
pub struct Paths {
    pub home: PathBuf,
    pub config: Pair,
    pub cache: Option<Pair>,
    pub data: Pair,
    pub state: Option<Pair>,
    /// The desktop app's own folder (`hostenv`).
    pub app: Pair,
    pub claude_json: PathBuf,
    pub claude_dir: PathBuf,
    pub codex_config: PathBuf,
    pub pi_config: PathBuf,
}

impl Paths {
    /// From the environment, with the app folders from the caller (the api
    /// crate's `hostenv`, which core cannot see).
    pub fn from_env(app_old: PathBuf, app_new: PathBuf) -> Paths {
        use crate::userdirs::*;
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
        Paths {
            config: Pair { old: config_base().join(WORKTREES_NAME), new: config_root() },
            cache: cache_base().map(|b| Pair { old: b.join(WORKTREES_NAME), new: b.join(NAME) }),
            data: Pair { old: data_base().join(WORKTREES_NAME), new: data_root() },
            state: state_base().map(|b| Pair { old: b.join(WORKTREES_NAME), new: b.join(NAME) }),
            app: Pair { old: app_old, new: app_new },
            claude_json: crate::mcpsetup::claude_json_path(),
            claude_dir: home.join(".claude"),
            codex_config: crate::codexmcp::config_path(),
            pi_config: crate::pimcp::config_path(),
            home,
        }
    }

    fn areas(&self) -> Vec<(Area, &Pair)> {
        let mut v = vec![(Area::Config, &self.config)];
        if let Some(c) = &self.cache {
            v.push((Area::Cache, c));
        }
        v.push((Area::Data, &self.data));
        if let Some(s) = &self.state {
            v.push((Area::State, s));
        }
        v.push((Area::App, &self.app));
        v
    }

    /// Worktrees' roots and Riverpup's, for rewriting a link that points into
    /// one of them.
    fn root_pairs(&self) -> Vec<(PathBuf, PathBuf)> {
        self.areas().into_iter().map(|(_, p)| (p.old.clone(), p.new.clone())).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Config,
    Cache,
    Data,
    State,
    App,
}

impl Area {
    pub fn label(self) -> &'static str {
        match self {
            Area::Config => "config",
            Area::Cache => "cache",
            Area::Data => "data",
            Area::State => "state",
            Area::App => "app",
        }
    }
}

// ── which files ──────────────────────────────────────────────────────────────

/// Whether `rel` (an entry inside the area, by component) is copied. A
/// folder that is not copied is not walked.
///
/// - config: everything but locks;
/// - cache: only auto-clean's kept plans (`<project>/<place>/planning-*`),
///   the one thing there nothing regenerates;
/// - data: the profiles' Claude folders, the skill store, ideas and
///   workspaces (the agent and pi guidance folders are rewritten per launch);
/// - state: only the init hints the user dismissed;
/// - app: everything but the running serve's file, locks, the docs viewer's
///   derived tree and the old app's project list (read once, long ago).
pub fn keep(area: Area, rel: &[&str], is_dir: bool) -> bool {
    let Some(last) = rel.last() else { return true };
    if last.ends_with(".lock") || (rel.len() == 1 && *last == MIGRATION_RECORD) {
        return false;
    }
    match area {
        Area::Config => true,
        Area::Cache => match rel.len() {
            1 | 2 => is_dir,
            _ => rel[2].starts_with("planning-"),
        },
        Area::Data => ["profiles", "skills", "ideas", "workspaces"].contains(&rel[0]),
        Area::State => rel[0] == "init-hints",
        Area::App => !(rel.len() == 1 && ["serve.json", "viewer", "projects.json"].contains(&rel[0])),
    }
}

/// Whether a folder that `keep` allows is worth creating when nothing under
/// it is copied: the cache's project and place folders are not.
fn create_empty(area: Area, rel: &[&str]) -> bool {
    !(area == Area::Cache && rel.len() < 3)
}

// ── the copy plan ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Act {
    /// Riverpup has none: copied.
    Copy,
    /// Riverpup's is the copy an earlier run made and Worktrees' changed since.
    Update,
    /// Riverpup's already is what the copy would write.
    Same,
    /// An earlier run copied it and Riverpup has changed it since: left alone
    /// unless `--overwrite`. Expected once Riverpup is in use, so no failure.
    /// Riverpup's own audit log is always this (`keep_own_audit`).
    Kept,
    /// Riverpup's differs and no run ever copied it, so Worktrees' was never
    /// taken: left alone unless `--overwrite`, and someone has to choose.
    Conflict,
    /// A `Kept` or `Conflict` replaced because of `--overwrite`.
    Overwrite,
    /// Never written: a folder on the way is a link, or the two are not the
    /// same kind of thing.
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Dir(u32),
    File(u32),
    Link(PathBuf),
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub area: Area,
    pub rel: String,
    pub act: Act,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip)]
    kind: Kind,
    #[serde(skip)]
    src: PathBuf,
    #[serde(skip)]
    dst: PathBuf,
    /// Hash of what was read from Worktrees, and of what would be written.
    #[serde(skip)]
    src_hash: String,
    #[serde(skip)]
    out_hash: String,
}

impl Row {
    /// A folder's row: created, not counted as a copied file.
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, Kind::Dir(_))
    }
}

/// What an area held that the copy does not take, for the report.
#[derive(Clone, Debug, Serialize)]
pub struct AreaNote {
    pub area: Area,
    pub old: String,
    pub new: String,
    pub note: String,
}

/// The record kept in Riverpup's config folder (`MIGRATION_RECORD`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub version: u32,
    /// `<area>/<rel>` → the hashes of the last copy.
    pub files: BTreeMap<String, Hashes>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Hashes {
    pub src: String,
    pub dst: String,
}

fn key(area: Area, rel: &str) -> String {
    format!("{}/{rel}", area.label())
}

fn hash(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn link_hash(target: &Path) -> String {
    hash(format!("link:{}", target.display()).as_bytes())
}

pub fn read_record(config_new: &Path) -> Record {
    std::fs::read_to_string(config_new.join(MIGRATION_RECORD))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// The bytes Riverpup gets for a file Worktrees has. Only `profiles.json`
/// changes: its `keychain_service` names WORKTREES' keychain item for each
/// profile, and Riverpup deletes the item it names when a profile is
/// deleted, which would sign the profile out of Worktrees. Riverpup records
/// its own the first time the profile logs in.
fn transform(area: Area, rel: &str, bytes: Vec<u8>) -> Vec<u8> {
    if area != Area::Config || rel != "profiles.json" {
        return bytes;
    }
    let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return bytes };
    let mut changed = false;
    if let Some(ps) = v.get_mut("profiles").and_then(|p| p.as_object_mut()) {
        for p in ps.values_mut() {
            if let Some(o) = p.as_object_mut() {
                changed |= o.remove("keychain_service").is_some();
            }
        }
    }
    if !changed {
        return bytes;
    }
    let mut out = serde_json::to_vec_pretty(&v).unwrap_or(bytes);
    out.push(b'\n');
    out
}

/// A link that points into one of Worktrees' folders points into Riverpup's.
fn rewrite_link(target: &Path, roots: &[(PathBuf, PathBuf)]) -> PathBuf {
    for (old, new) in roots {
        if let Ok(rest) = target.strip_prefix(old) {
            return new.join(rest);
        }
    }
    target.to_path_buf()
}

/// Whether every folder from `root` (exclusive) down to `path`'s parent is a
/// real folder or absent: the copy never writes through a link.
fn parents_are_folders(root: &Path, path: &Path) -> Result<(), String> {
    let Ok(rest) = path.strip_prefix(root) else {
        return Err(format!("{} is not under {}", path.display(), root.display()));
    };
    let mut cur = root.to_path_buf();
    let comps: Vec<Component> = rest.components().collect();
    for c in comps.iter().take(comps.len().saturating_sub(1)) {
        cur.push(c);
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => return Err(format!("{} is a link", cur.display())),
            Ok(m) if !m.is_dir() => return Err(format!("{} is not a folder", cur.display())),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("{}: {e}", cur.display())),
        }
    }
    Ok(())
}

/// Plan the copy of every area. `notes` gets one line per area that is
/// skipped as a whole, and per file that still names a Worktrees folder.
pub fn plan_copy(paths: &Paths, record: &Record, overwrite: bool, notes: &mut Vec<AreaNote>) -> Vec<Row> {
    let roots = paths.root_pairs();
    let mut rows = Vec::new();
    for (area, pair) in paths.areas() {
        let note = |n: &str| AreaNote {
            area,
            old: pair.old.display().to_string(),
            new: pair.new.display().to_string(),
            note: n.to_string(),
        };
        if std::fs::symlink_metadata(&pair.old).is_err() {
            notes.push(note("Worktrees has none"));
            continue;
        }
        // A folder an earlier Riverpup build turned into a link to its own.
        let canon = |p: &Path| std::fs::canonicalize(p).ok();
        if canon(&pair.old).is_some() && canon(&pair.old) == canon(&pair.new) {
            notes.push(note("Worktrees' folder is a link to Riverpup's: nothing to copy"));
            continue;
        }
        let Some(src_root) = canon(&pair.old) else {
            notes.push(note("Worktrees' folder cannot be read"));
            continue;
        };
        walk(area, &src_root, &pair.new, &mut Vec::new(), &roots, record, overwrite, &mut rows, notes);
    }
    keep_own_audit(&paths.app.new, record, &mut rows);
    rows
}

/// The audit log's files in the app folder: `audit.jsonl` and its rotated
/// `audit.jsonl.<n>`.
pub fn is_audit(rel: &str) -> bool {
    rel.strip_prefix("audit.jsonl").is_some_and(|r| r.is_empty() || r.strip_prefix('.').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// Once Riverpup has written its audit log, none of Worktrees' replaces or
/// joins it, `--overwrite` or not: it is the only record of what Riverpup
/// did, and the files are one hash chain, which a single file of another's
/// breaks. It is Riverpup's when any of its files is not as a run copied it.
fn keep_own_audit(app_new: &Path, record: &Record, rows: &mut [Row]) {
    let audit = |r: &Row| r.area == Area::App && is_audit(&r.rel);
    let same: Vec<String> = rows.iter().filter(|r| audit(r) && r.act == Act::Same).map(|r| r.rel.clone()).collect();
    let own = std::fs::read_dir(app_new).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).any(|n| {
        let as_copied = || {
            let now = std::fs::read(app_new.join(&n)).map(|b| hash(&b)).ok();
            now.is_some() && now.as_ref() == record.files.get(&key(Area::App, &n)).map(|h| &h.dst)
        };
        is_audit(&n) && !same.contains(&n) && !as_copied()
    });
    if !own {
        return;
    }
    for r in rows.iter_mut().filter(|r| audit(r) && matches!(r.act, Act::Copy | Act::Update | Act::Overwrite | Act::Conflict | Act::Kept)) {
        r.act = Act::Kept;
        r.why = Some("Riverpup keeps its own audit log, with --overwrite too".into());
    }
}

/// Whether this plan takes Worktrees' paired devices beside an audit log of
/// Riverpup's own, which has no record of them: serve turns those off
/// (`unrecorded`) until someone turns them on again.
pub fn devices_beside_own_audit(rows: &[Row]) -> bool {
    let app = |f: &dyn Fn(&Row) -> bool| rows.iter().any(|r| r.area == Area::App && f(r));
    app(&|r| r.rel == "devices.json" && matches!(r.act, Act::Copy | Act::Update | Act::Overwrite)) && app(&|r| is_audit(&r.rel) && r.act == Act::Kept)
}

#[allow(clippy::too_many_arguments)]
fn walk(
    area: Area,
    src_root: &Path,
    dst_root: &Path,
    rel: &mut Vec<String>,
    roots: &[(PathBuf, PathBuf)],
    record: &Record,
    overwrite: bool,
    rows: &mut Vec<Row>,
    notes: &mut Vec<AreaNote>,
) {
    let dir = rel.iter().fold(src_root.to_path_buf(), |p, c| p.join(c));
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut names: Vec<String> = rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).collect();
    names.sort();
    for name in names {
        rel.push(name);
        let rel_s = rel.join("/");
        let src = src_root.join(&rel_s);
        let meta = std::fs::symlink_metadata(&src).ok();
        let (kept, make_empty) = {
            let parts: Vec<&str> = rel.iter().map(String::as_str).collect();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            (keep(area, &parts, is_dir), create_empty(area, &parts))
        };
        if kept {
            let dst = dst_root.join(&rel_s);
            if let Some(m) = meta {
                let ft = m.file_type();
                if ft.is_symlink() {
                    if let Ok(t) = std::fs::read_link(&src) {
                        let t2 = rewrite_link(&t, roots);
                        rows.push(judge(area, &rel_s, Kind::Link(t2.clone()), src, dst, link_hash(&t), link_hash(&t2), dst_root, record, overwrite));
                    }
                } else if ft.is_dir() {
                    let row = judge(area, &rel_s, Kind::Dir(m.permissions().mode()), src, dst, String::new(), String::new(), dst_root, record, overwrite);
                    let refused = row.act == Act::Refused;
                    if make_empty {
                        rows.push(row);
                    }
                    if !refused {
                        walk(area, src_root, dst_root, rel, roots, record, overwrite, rows, notes);
                    }
                } else if ft.is_file() {
                    match std::fs::read(&src) {
                        Ok(bytes) => {
                            let src_hash = hash(&bytes);
                            let out = transform(area, &rel_s, bytes);
                            if matches!(area, Area::Config | Area::App) && names_old_root(&out, roots) {
                                notes.push(AreaNote {
                                    area,
                                    old: src.display().to_string(),
                                    new: dst.display().to_string(),
                                    note: "names a Worktrees folder; the copy keeps that path".into(),
                                });
                            }
                            let out_hash = hash(&out);
                            rows.push(judge(area, &rel_s, Kind::File(m.permissions().mode()), src, dst, src_hash, out_hash, dst_root, record, overwrite));
                        }
                        Err(e) => rows.push(Row {
                            area,
                            rel: rel_s,
                            act: Act::Refused,
                            why: Some(format!("cannot read it: {e}")),
                            kind: Kind::File(0),
                            src,
                            dst,
                            src_hash: String::new(),
                            out_hash: String::new(),
                        }),
                    }
                }
                // sockets and fifos are a running program's, never copied
            }
        }
        rel.pop();
    }
}

fn names_old_root(bytes: &[u8], roots: &[(PathBuf, PathBuf)]) -> bool {
    let Ok(s) = std::str::from_utf8(bytes) else { return false };
    roots.iter().any(|(old, _)| {
        let o = old.display().to_string();
        // a root followed by a separator or a quote: `…/worktrees` is not
        // `…/worktrees-other`
        s.match_indices(&o).any(|(i, _)| matches!(s.as_bytes().get(i + o.len()), Some(b'/' | b'"' | b'\'') | None))
    })
}

#[allow(clippy::too_many_arguments)]
fn judge(
    area: Area,
    rel: &str,
    kind: Kind,
    src: PathBuf,
    dst: PathBuf,
    src_hash: String,
    out_hash: String,
    dst_root: &Path,
    record: &Record,
    overwrite: bool,
) -> Row {
    let mk = |act: Act, why: Option<String>| Row {
        area,
        rel: rel.to_string(),
        act,
        why,
        kind: kind.clone(),
        src: src.clone(),
        dst: dst.clone(),
        src_hash: src_hash.clone(),
        out_hash: out_hash.clone(),
    };
    if let Err(e) = parents_are_folders(dst_root, &dst) {
        return mk(Act::Refused, Some(e));
    }
    let have = std::fs::symlink_metadata(&dst);
    let Ok(have) = have else { return mk(Act::Copy, None) };
    if let Kind::Dir(_) = kind {
        return if have.is_dir() && !have.file_type().is_symlink() {
            mk(Act::Same, None)
        } else {
            mk(Act::Refused, Some("Riverpup has a file or link here, Worktrees a folder".into()))
        };
    }
    if have.is_dir() && !have.file_type().is_symlink() {
        return mk(Act::Refused, Some("Riverpup has a folder here".into()));
    }
    let dst_hash = if have.file_type().is_symlink() {
        std::fs::read_link(&dst).map(|t| link_hash(&t)).unwrap_or_default()
    } else {
        std::fs::read(&dst).map(|b| hash(&b)).unwrap_or_default()
    };
    if dst_hash == out_hash {
        return mk(Act::Same, None);
    }
    let copied = record.files.get(&key(area, rel));
    if copied.is_some_and(|h| h.dst == dst_hash) {
        return mk(Act::Update, None);
    }
    if overwrite {
        mk(Act::Overwrite, Some("Riverpup's copy differs; replaced (--overwrite)".into()))
    } else if let Some(h) = copied {
        let why = if h.src == src_hash { "changed in Riverpup" } else { "changed in both; Worktrees' change was not copied" };
        mk(Act::Kept, Some(why.into()))
    } else {
        mk(Act::Conflict, Some("Riverpup's copy differs and was not made by `riverpup migrate`".into()))
    }
}

/// Carry out the rows that write. Returns the rows that failed, by index,
/// with why; updates `record` for every file and link now in step.
pub fn apply_copy(paths: &Paths, rows: &mut [Row], record: &mut Record) -> Vec<(usize, String)> {
    let mut failed = Vec::new();
    for (i, row) in rows.iter_mut().enumerate() {
        let root: PathBuf = match row.area {
            Area::Config => paths.config.new.clone(),
            Area::Cache => paths.cache.as_ref().map(|c| c.new.clone()).unwrap_or_default(),
            Area::Data => paths.data.new.clone(),
            Area::State => paths.state.as_ref().map(|c| c.new.clone()).unwrap_or_default(),
            Area::App => paths.app.new.clone(),
        };
        let writes = matches!(row.act, Act::Copy | Act::Update | Act::Overwrite);
        if writes {
            if let Err(e) = write_one(&root, row) {
                row.why = Some(e.clone());
                failed.push((i, e));
                continue;
            }
        }
        if matches!(row.act, Act::Copy | Act::Update | Act::Overwrite | Act::Same) && !matches!(row.kind, Kind::Dir(_)) {
            record.files.insert(key(row.area, &row.rel), Hashes { src: row.src_hash.clone(), dst: row.out_hash.clone() });
        }
    }
    failed
}

fn write_one(root: &Path, row: &Row) -> Result<(), String> {
    // checked again: an earlier row may have created a folder, and nothing
    // may have put a link on the way since the plan
    parents_are_folders(root, &row.dst)?;
    if let Some(parent) = row.dst.parent() {
        make_dirs(root, parent)?;
    }
    match &row.kind {
        Kind::Dir(mode) => {
            match std::fs::create_dir(&row.dst) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("{}: {e}", row.dst.display())),
            }
            std::fs::set_permissions(&row.dst, std::fs::Permissions::from_mode(mode & 0o7777)).map_err(|e| format!("{}: {e}", row.dst.display()))
        }
        Kind::File(mode) => {
            let bytes = std::fs::read(&row.src).map_err(|e| format!("{}: {e}", row.src.display()))?;
            if hash(&bytes) != row.src_hash {
                return Err(format!("{} changed while the migration ran; run it again", row.src.display()));
            }
            let out = transform(row.area, &row.rel, bytes);
            crate::fsx::write_atomic(&row.dst, &out, Some(std::fs::Permissions::from_mode(mode & 0o7777)))
                .map_err(|e| format!("{}: {e}", row.dst.display()))
        }
        Kind::Link(target) => {
            if let Ok(m) = std::fs::symlink_metadata(&row.dst) {
                if m.is_dir() && !m.file_type().is_symlink() {
                    return Err(format!("{} is a folder", row.dst.display()));
                }
                std::fs::remove_file(&row.dst).map_err(|e| format!("{}: {e}", row.dst.display()))?;
            }
            std::os::unix::fs::symlink(target, &row.dst).map_err(|e| format!("{}: {e}", row.dst.display()))
        }
    }
}

/// `create_dir_all` from `root` down, refusing a link on the way.
fn make_dirs(root: &Path, dir: &Path) -> Result<(), String> {
    if !root.exists() {
        std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    }
    let rest = dir.strip_prefix(root).map_err(|_| format!("{} is not under {}", dir.display(), root.display()))?;
    let mut cur = root.to_path_buf();
    for c in rest.components() {
        cur.push(c);
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => return Err(format!("{} is a link", cur.display())),
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(format!("{} is not a folder", cur.display())),
            Err(_) => std::fs::create_dir(&cur).map_err(|e| format!("{}: {e}", cur.display()))?,
        }
    }
    Ok(())
}

pub fn write_record(config_new: &Path, record: &Record) -> Result<(), String> {
    let mut text = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    text.push(b'\n');
    let path = config_new.join(MIGRATION_RECORD);
    if std::fs::read(&path).ok().as_deref() == Some(text.as_slice()) {
        return Ok(());
    }
    make_dirs(config_new, config_new)?;
    crate::fsx::write_atomic(&path, &text, Some(std::fs::Permissions::from_mode(0o600))).map_err(|e| format!("{}: {e}", path.display()))
}

// ── MCP ──────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Harness {
    Claude,
    Codex,
    Pi,
}

impl Harness {
    pub fn label(self) -> &'static str {
        match self {
            Harness::Claude => "Claude",
            Harness::Codex => "Codex",
            Harness::Pi => "pi",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state", content = "why")]
pub enum McpState {
    /// No `worktrees` entry.
    None,
    /// Will be (or was) replaced by `riverpup`.
    Replace,
    Replaced,
    /// Left alone, with why.
    Kept(String),
    /// The harness's CLI failed, with what it said.
    Failed(String),
}

#[derive(Clone, Debug, Serialize)]
pub struct McpRow {
    pub harness: Harness,
    #[serde(flatten)]
    pub state: McpState,
    /// The config file read, for the user to look at.
    pub config: String,
    /// The entry as it was, as the command that puts it back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restore: Option<String>,
    #[serde(skip)]
    mutations: bool,
    #[serde(skip)]
    add: bool,
}

/// What a `worktrees` entry runs, and what it carries beyond that.
struct Old {
    command: String,
    args: Vec<String>,
    extra: Vec<String>,
    /// Every variable as found, the provider's included: what the restore
    /// line puts back.
    env: Vec<(String, String)>,
}

impl Old {
    fn is_worktrees(&self) -> bool {
        self.command.rsplit('/').next() == Some(WORKTREES_CLI) && self.args.iter().any(|a| a == "mcp")
    }
}

fn claude_old(entry: &serde_json::Value) -> Old {
    let s = |k: &str| entry.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let args = entry.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut extra: Vec<String> = entry
        .as_object()
        .map(|o| o.keys().filter(|k| !["type", "command", "args", "env"].contains(&k.as_str())).cloned().collect())
        .unwrap_or_default();
    if entry.get("type").and_then(|t| t.as_str()).is_some_and(|t| t != "stdio") {
        extra.push("type".into());
    }
    let mut env = Vec::new();
    if let Some(e) = entry.get("env").and_then(|e| e.as_object()) {
        for (k, v) in e {
            if k != PROVIDER_VAR && *k != crate::envname::legacy(PROVIDER_VAR) {
                extra.push(format!("env.{k}"));
            }
            env.push((k.clone(), v.as_str().unwrap_or("").to_string()));
        }
    }
    Old { command: s("command"), args, extra, env }
}

/// A command line to paste: a word is quoted only when the shell would read
/// it otherwise.
fn quote_all(words: &[String]) -> String {
    let plain = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./=:@+,%".contains(&b));
    words.iter().map(|w| if plain(w) { w.clone() } else { crate::profile::shell_quote(w) }).collect::<Vec<_>>().join(" ")
}

fn env_words(words: &mut Vec<String>, env: &[(String, String)]) {
    for (k, v) in env {
        words.push("--env".into());
        words.push(format!("{k}={v}"));
    }
}

/// Plan the three harnesses. `riverpup_bin` is the program the new entries
/// run.
pub fn plan_mcp(paths: &Paths) -> Vec<McpRow> {
    let mut rows = vec![plan_claude(paths), plan_codex(paths), plan_pi(paths)];
    // An entry left alone needs no way back, and its variables may be secrets.
    for r in rows.iter_mut().filter(|r| r.state != McpState::Replace) {
        r.restore = None;
    }
    rows
}

fn row(harness: Harness, config: &Path, state: McpState) -> McpRow {
    McpRow { harness, state, config: config.display().to_string(), restore: None, mutations: false, add: false }
}

fn plan_claude(paths: &Paths) -> McpRow {
    let h = Harness::Claude;
    let text = match std::fs::read_to_string(&paths.claude_json) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return row(h, &paths.claude_json, McpState::None),
        Err(e) => return row(h, &paths.claude_json, McpState::Kept(format!("cannot read it: {e}"))),
    };
    let Ok(cj) = serde_json::from_str::<serde_json::Value>(&text) else {
        return row(h, &paths.claude_json, McpState::Kept("cannot parse it".into()));
    };
    let servers = cj.get("mcpServers");
    let Some(entry) = servers.and_then(|s| s.get(WORKTREES_SERVER_KEY)) else {
        return row(h, &paths.claude_json, McpState::None);
    };
    let old = claude_old(entry);
    let mut r = row(h, &paths.claude_json, McpState::Replace);
    let mut words = vec!["claude".into(), "mcp".into(), "add".into(), "-s".into(), "user".into(), WORKTREES_SERVER_KEY.into()];
    env_words(&mut words, &old.env);
    words.push("--".into());
    words.push(old.command.clone());
    words.extend(old.args.iter().cloned());
    r.restore = Some(quote_all(&words));
    r.mutations = old.args.iter().any(|a| a == "--mutations");
    if !old.is_worktrees() {
        r.state = McpState::Kept(format!("it runs `{}`, not Worktrees' server", old.command));
    } else if !old.extra.is_empty() {
        r.state = McpState::Kept(format!("hand-extended, with {}: replace it by hand", old.extra.join(", ")));
    } else {
        match servers.and_then(|s| s.get(SERVER_KEY)) {
            Some(v) if !crate::mcpsetup::is_ours(v) => {
                r.state = McpState::Kept(format!("a `{SERVER_KEY}` server that is not Riverpup's is already registered"))
            }
            Some(_) => r.add = false,
            None => r.add = true,
        }
    }
    r
}

fn plan_codex(paths: &Paths) -> McpRow {
    let h = Harness::Codex;
    let text = match std::fs::read_to_string(&paths.codex_config) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return row(h, &paths.codex_config, McpState::None),
        Err(e) => return row(h, &paths.codex_config, McpState::Kept(format!("cannot read it: {e}"))),
    };
    let Ok(root) = toml::from_str::<toml::Value>(&text) else {
        return row(h, &paths.codex_config, McpState::Kept("cannot parse it".into()));
    };
    let Some(e) = crate::codexmcp::entry_in(&root, WORKTREES_SERVER_KEY) else {
        return row(h, &paths.codex_config, McpState::None);
    };
    let env = root
        .get("mcp_servers")
        .and_then(|s| s.get(WORKTREES_SERVER_KEY)?.get("env")?.as_table())
        .map(|t| t.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    let old = Old { command: e.command.clone(), args: e.args.clone(), extra: e.extra.clone(), env };
    let mut r = row(h, &paths.codex_config, McpState::Replace);
    let mut words = vec!["codex".into(), "mcp".into(), "add".into(), WORKTREES_SERVER_KEY.into()];
    env_words(&mut words, &old.env);
    words.push("--".into());
    words.push(old.command.clone());
    words.extend(old.args.iter().cloned());
    r.restore = Some(quote_all(&words));
    r.mutations = e.mutations;
    if !old.is_worktrees() {
        r.state = McpState::Kept(format!("it runs `{}`, not Worktrees' server", old.command));
    } else if !old.extra.is_empty() {
        r.state = McpState::Kept(format!("hand-extended, with {}: replace it by hand", old.extra.join(", ")));
    } else {
        match crate::codexmcp::entry_in(&root, SERVER_KEY) {
            Some(n) if !n.ours => r.state = McpState::Kept(format!("a `{SERVER_KEY}` server that is not Riverpup's is already registered")),
            Some(_) => r.add = false,
            None => r.add = true,
        }
    }
    r
}

fn plan_pi(paths: &Paths) -> McpRow {
    let h = Harness::Pi;
    let text = match std::fs::read_to_string(&paths.pi_config) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return row(h, &paths.pi_config, McpState::None),
        Err(e) => return row(h, &paths.pi_config, McpState::Kept(format!("cannot read it: {e}"))),
    };
    let Ok(found) = crate::pimcp::parse_entry_at(&text, WORKTREES_SERVER_KEY) else {
        return row(h, &paths.pi_config, McpState::Kept("cannot parse it".into()));
    };
    let Some(e) = found else { return row(h, &paths.pi_config, McpState::None) };
    let env = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| Some(v.get("mcpServers")?.get(WORKTREES_SERVER_KEY)?.get("env")?.as_object()?.clone()))
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    let old = Old { command: e.command.clone(), args: e.args.clone(), extra: e.extra.clone(), env };
    let mut r = row(h, &paths.pi_config, McpState::Replace);
    let mut words = vec!["pi".into(), "mcp".into(), "add".into(), WORKTREES_SERVER_KEY.into()];
    env_words(&mut words, &old.env);
    if let Some(x) = &e.exposure {
        words.push("--exposure".into());
        words.push(x.clone());
    }
    words.push("--".into());
    words.push(old.command.clone());
    words.extend(old.args.iter().cloned());
    r.restore = Some(quote_all(&words));
    r.mutations = e.mutations;
    if !old.is_worktrees() {
        r.state = McpState::Kept(format!("it runs `{}`, not Worktrees' server", old.command));
    } else if !old.extra.is_empty() {
        r.state = McpState::Kept(format!("hand-extended, with {}: replace it by hand", old.extra.join(", ")));
    } else if !e.enabled {
        r.state = McpState::Kept("it is turned off in pi: replace it by hand if you want it".into());
    } else {
        match crate::pimcp::parse_entry_at(&text, SERVER_KEY) {
            Ok(Some(n)) if !n.ours => r.state = McpState::Kept(format!("a `{SERVER_KEY}` server that is not Riverpup's is already registered")),
            Ok(Some(_)) => r.add = false,
            _ => r.add = true,
        }
    }
    r
}

/// Replace each planned entry: add `riverpup` (unless Riverpup's is there),
/// prove it landed by reading the config again, and only then remove
/// `worktrees`. A failed step leaves the `worktrees` entry in place.
pub fn apply_mcp(rows: &mut [McpRow], riverpup_bin: Option<&Path>) {
    for r in rows.iter_mut().filter(|r| r.state == McpState::Replace) {
        r.state = match replace(r, riverpup_bin) {
            Ok(()) => McpState::Replaced,
            Err(e) => McpState::Failed(e),
        };
    }
}

fn replace(r: &McpRow, riverpup_bin: Option<&Path>) -> Result<(), String> {
    let bin = riverpup_bin.ok_or("no `riverpup` binary to point the server at")?.to_string_lossy().into_owned();
    let config = PathBuf::from(&r.config);
    let mut args_tail: Vec<String> = vec!["--".into(), bin, "mcp".into()];
    if r.mutations {
        args_tail.push("--mutations".into());
    }
    match r.harness {
        Harness::Claude => {
            let claude = crate::profile::bin_on_path("claude").ok_or("`claude` is not on PATH")?;
            let claude = claude.to_string_lossy();
            if r.add {
                let mut a: Vec<String> = vec!["mcp".into(), "add".into(), "-s".into(), "user".into(), SERVER_KEY.into()];
                a.extend(args_tail.iter().cloned());
                run_checked(|v| crate::mcpsetup::run(&claude, v), &a)?;
            }
            let landed = std::fs::read_to_string(&config)
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.get("mcpServers").and_then(|s| s.get(SERVER_KEY)).cloned())
                .is_some_and(|v| crate::mcpsetup::is_ours(&v));
            if !landed {
                return Err(format!("`claude mcp add` did not register `{SERVER_KEY}`; `worktrees` was left in place"));
            }
            run_checked(|v| crate::mcpsetup::run(&claude, v), &["mcp".into(), "remove".into(), WORKTREES_SERVER_KEY.into(), "-s".into(), "user".into()])?;
            let gone = std::fs::read_to_string(&config)
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .is_some_and(|v| v.get("mcpServers").and_then(|s| s.get(WORKTREES_SERVER_KEY)).is_none());
            if !gone {
                return Err("`claude mcp remove worktrees` left the entry".into());
            }
        }
        Harness::Codex => {
            let codex = crate::profile::codex_bin().ok_or("`codex` is not on PATH")?;
            let codex = codex.to_string_lossy();
            if r.add {
                let env = format!("{PROVIDER_VAR}=codex");
                let mut a: Vec<String> = vec!["mcp".into(), "add".into(), SERVER_KEY.into(), "--env".into(), env];
                a.extend(args_tail.iter().cloned());
                run_checked(|v| crate::codexmcp::run(&codex, v), &a)?;
            }
            if !crate::codexmcp::entry_at(&config, SERVER_KEY).is_some_and(|e| e.ours) {
                return Err(format!("`codex mcp add` did not register `{SERVER_KEY}`; `worktrees` was left in place"));
            }
            run_checked(|v| crate::codexmcp::run(&codex, v), &["mcp".into(), "remove".into(), WORKTREES_SERVER_KEY.into()])?;
            if crate::codexmcp::entry_at(&config, WORKTREES_SERVER_KEY).is_some() {
                return Err("`codex mcp remove worktrees` left the entry".into());
            }
        }
        Harness::Pi => {
            // The pi `pi mcp --install` would run (its status), spawned through
            // the one builder (pimcp's `run`).
            let pi = crate::pimcp::status().pi_bin.ok_or("pi is not installed")?;
            if r.add {
                let bin = &args_tail[1];
                run_checked(|v| crate::pimcp::run_pi(&pi, v), &crate::pimcp::add_args(bin, r.mutations))?;
            }
            let read = |k: &str| std::fs::read_to_string(&config).ok().and_then(|t| crate::pimcp::parse_entry_at(&t, k).ok().flatten());
            if !read(SERVER_KEY).is_some_and(|e| e.ours) {
                return Err(format!("`pi mcp add` did not register `{SERVER_KEY}`; `worktrees` was left in place"));
            }
            run_checked(|v| crate::pimcp::run_pi(&pi, v), &["mcp".into(), "remove".into(), WORKTREES_SERVER_KEY.into()])?;
            if read(WORKTREES_SERVER_KEY).is_some() {
                return Err("`pi mcp remove worktrees` left the entry".into());
            }
        }
    }
    Ok(())
}

fn run_checked(run: impl Fn(&[&str]) -> Result<(bool, String), String>, args: &[String]) -> Result<(), String> {
    let v: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, out) = run(&v)?;
    if ok {
        Ok(())
    } else {
        Err(format!("`{}` failed: {}", args.join(" "), out.trim()))
    }
}

// ── reports: permission rules, variables, the staging agent ─────────────────

/// A Claude permission rule that names Worktrees' tools (`mcp__worktrees…`).
#[derive(Clone, Debug, Serialize)]
pub struct Rule {
    pub file: String,
    pub path: String,
    pub rule: String,
}

/// Where Claude keeps permission rules for this account and its projects:
/// the user's settings, each project's and place's `.claude/settings*.json`,
/// the profiles' declarations, and `~/.claude.json`'s per-project
/// `allowedTools`.
pub fn find_rules(paths: &Paths, repos: &[String]) -> Vec<Rule> {
    let mut files: Vec<PathBuf> = vec![paths.claude_dir.join("settings.json"), paths.claude_dir.join("settings.local.json")];
    for repo in repos {
        let root = Path::new(repo);
        let mut dirs = vec![root.to_path_buf()];
        if let Ok(rd) = std::fs::read_dir(root.join(".worktrees")) {
            let mut places: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
            places.sort();
            dirs.extend(places);
        }
        for d in dirs {
            files.push(d.join(".claude/settings.json"));
            files.push(d.join(".claude/settings.local.json"));
        }
    }
    files.push(paths.config.old.join("profiles.json"));
    files.push(paths.config.new.join("profiles.json"));
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for f in files {
        if !seen.insert(f.clone()) {
            continue;
        }
        let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
        strings_with_prefix(&v, "", &mut |path, s| out.push(Rule { file: f.display().to_string(), path, rule: s.to_string() }));
    }
    if let Some(cj) = std::fs::read_to_string(&paths.claude_json).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        if let Some(ps) = cj.get("projects").and_then(|p| p.as_object()) {
            for (proj, v) in ps {
                if let Some(tools) = v.get("allowedTools") {
                    strings_with_prefix(tools, &format!("projects.{proj}.allowedTools"), &mut |path, s| {
                        out.push(Rule { file: paths.claude_json.display().to_string(), path, rule: s.to_string() })
                    });
                }
            }
        }
    }
    out
}

fn strings_with_prefix(v: &serde_json::Value, at: &str, f: &mut dyn FnMut(String, &str)) {
    match v {
        serde_json::Value::String(s) if s.starts_with(WORKTREES_TOOL_PREFIX) => f(at.to_string(), s),
        serde_json::Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                strings_with_prefix(x, &format!("{at}[{i}]"), f);
            }
        }
        serde_json::Value::Object(o) => {
            for (k, x) in o {
                let p = if at.is_empty() { k.clone() } else { format!("{at}.{k}") };
                strings_with_prefix(x, &p, f);
            }
        }
        _ => {}
    }
}

/// A line that names a `WORKTREES_*` variable.
#[derive(Clone, Debug, Serialize)]
pub struct VarLine {
    pub file: String,
    pub line: usize,
    pub names: Vec<String>,
}

/// The names `WORKTREES_[A-Z0-9_]+` in `text`, in order, once each.
pub fn worktrees_vars(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let b = text.as_bytes();
    let mut i = 0;
    while let Some(j) = text[i..].find("WORKTREES_") {
        let start = i + j;
        let before_ok = start == 0 || !(b[start - 1].is_ascii_alphanumeric() || b[start - 1] == b'_');
        let mut end = start + "WORKTREES_".len();
        while end < b.len() && (b[end].is_ascii_uppercase() || b[end].is_ascii_digit() || b[end] == b'_') {
            end += 1;
        }
        if before_ok && end > start + "WORKTREES_".len() {
            let n = text[start..end].to_string();
            if !out.contains(&n) {
                out.push(n);
            }
        }
        i = end.max(start + 1);
    }
    out
}

/// The shell profiles and script folders D7 asks about: zsh, bash, sh and
/// fish start-up files, systemd's `environment.d`, and the scripts in
/// `~/bin` and `~/.local/bin`.
pub fn var_files(home: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [
        ".zshenv", ".zprofile", ".zshrc", ".zlogin", ".bashrc", ".bash_profile", ".bash_login", ".profile", ".config/fish/config.fish",
    ]
    .iter()
    .map(|f| home.join(f))
    .collect();
    if let Some(z) = std::env::var_os("ZDOTDIR").map(PathBuf::from).filter(|z| z != home) {
        for f in [".zshenv", ".zprofile", ".zshrc", ".zlogin"] {
            v.push(z.join(f));
        }
    }
    for dir in [".config/fish/conf.d", ".config/environment.d", "bin", ".local/bin"] {
        if let Ok(rd) = std::fs::read_dir(home.join(dir)) {
            let mut fs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            fs.sort();
            v.extend(fs);
        }
    }
    v
}

pub fn find_vars(files: &[PathBuf]) -> Vec<VarLine> {
    let mut out = Vec::new();
    for f in files {
        let Ok(m) = std::fs::symlink_metadata(f) else { continue };
        if !m.is_file() || m.len() > 1 << 20 {
            continue;
        }
        let Ok(bytes) = std::fs::read(f) else { continue };
        if bytes.iter().take(8192).any(|&b| b == 0) {
            continue; // a program, not a script
        }
        let text = String::from_utf8_lossy(&bytes);
        for (i, line) in text.lines().enumerate() {
            let names = worktrees_vars(line);
            if !names.is_empty() {
                out.push(VarLine { file: f.display().to_string(), line: i + 1, names });
            }
        }
    }
    out
}

/// The developer staging agent Worktrees' `app/scripts/staging.sh --watch`
/// installed (D17).
#[derive(Clone, Debug, Serialize)]
pub struct Agent {
    pub label: String,
    pub plist: String,
    pub loaded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
}

pub const STAGING_LABEL: &str = "net.casadelvalle.worktrees.staging";

fn launchctl() -> PathBuf {
    crate::profile::bin_on_path("launchctl").unwrap_or_else(|| PathBuf::from("/bin/launchctl"))
}

fn uid() -> u32 {
    // SAFETY: getuid cannot fail.
    unsafe { libc::getuid() }
}

pub fn find_agents(home: &Path) -> Vec<Agent> {
    let dir = home.join("Library/LaunchAgents");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out: Vec<Agent> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with(STAGING_LABEL) && n.ends_with(".plist"))
        .map(|n| {
            let label = n.trim_end_matches(".plist").to_string();
            let loaded = run_launchctl(&["print", &format!("gui/{}/{label}", uid())]).is_ok();
            Agent { plist: dir.join(&n).display().to_string(), label, loaded, done: None }
        })
        .collect();
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

fn run_launchctl(args: &[&str]) -> Result<(), String> {
    let out = crate::childenv::command(launchctl())
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("launchctl: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Unload each agent and keep it from loading again at the next login
/// (`disable`). The plist itself goes on the delete list: the migration
/// deletes nothing.
pub fn stop_agents(agents: &mut [Agent]) {
    for a in agents.iter_mut() {
        let target = format!("gui/{}/{}", uid(), a.label);
        let mut said = Vec::new();
        if a.loaded {
            match run_launchctl(&["bootout", &target]) {
                Ok(()) => said.push("unloaded".to_string()),
                Err(e) => said.push(format!("unload failed: {e}")),
            }
        }
        match run_launchctl(&["disable", &target]) {
            Ok(()) => said.push("disabled".to_string()),
            Err(e) => said.push(format!("disable failed: {e}")),
        }
        a.done = Some(said.join(", "));
    }
}

// ── running Worktrees ────────────────────────────────────────────────────────

/// A Worktrees process that a copy must not race: its serve rewrites the
/// files being copied, and the app owns its serve.
#[derive(Clone, Debug, Serialize)]
pub struct Running {
    pub pid: u32,
    pub what: String,
}

/// Is this command line a Worktrees serve, or Worktrees' desktop app?
pub fn worktrees_kind(cmd: &str) -> Option<&'static str> {
    let mut w = cmd.split_whitespace();
    let bin = w.next().unwrap_or("");
    let name = Path::new(bin).file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == WORKTREES_CLI && w.next() == Some("serve") {
        return Some("a Worktrees serve");
    }
    if cmd.contains("/worktrees.app/Contents/MacOS/app") || name == "worktrees-app" {
        return Some("the Worktrees app");
    }
    None
}

/// The Worktrees serves and apps in `procs` running for this account's
/// `home` (a process's HOME as it started): another HOME's are another
/// install's. A process whose environment cannot be read is another user's
/// (the kernel shows only our own); macOS also hides a platform binary's,
/// which no Worktrees build is.
pub fn worktrees_running(procs: &[crate::leftovers::Proc], home: &Path, home_of: impl Fn(u32) -> Option<String>) -> Vec<Running> {
    procs
        .iter()
        .filter(|p| !p.zombie)
        .filter_map(|p| worktrees_kind(&p.cmd).map(|w| (p, w)))
        .filter(|(p, _)| home_of(p.pid).is_some_and(|h| Path::new(&h) == home))
        .map(|(p, w)| Running { pid: p.pid, what: w.to_string() })
        .collect()
}

/// The tmux server a process's tmux commands reach, from its environment as
/// it started: `$TMUX`'s socket, else `${TMUX_TMPDIR:-/tmp}/tmux-<uid>/default`.
pub fn tmux_socket_of(tmux: Option<&str>, tmux_tmpdir: Option<&str>, uid: u32) -> PathBuf {
    if let Some(s) = tmux.and_then(|t| t.split(',').next()).filter(|s| !s.is_empty()) {
        return canon_dir_of(Path::new(s));
    }
    let dir = tmux_tmpdir.filter(|d| !d.is_empty()).unwrap_or("/tmp");
    canon_dir_of(&Path::new(dir).join(format!("tmux-{uid}")).join("default"))
}

fn canon_dir_of(p: &Path) -> PathBuf {
    match (p.parent().and_then(|d| std::fs::canonicalize(d).ok()), p.file_name()) {
        (Some(d), Some(n)) => d.join(n),
        _ => p.to_path_buf(),
    }
}

/// The Worktrees serves in `procs` on this account (`home`, as each started)
/// whose tmux server is `mine`: they would act on the same projects' sessions
/// as this serve (wakes, auto-clean, the agent rows), so one host would have
/// two engines. A serve on another tmux server, or another HOME's (a sandbox,
/// a test), shares neither.
pub fn worktrees_serves_on(
    procs: &[crate::leftovers::Proc],
    home: &Path,
    mine: &Path,
    home_of: impl Fn(u32) -> Option<String>,
    socket_of: impl Fn(u32) -> PathBuf,
) -> Vec<u32> {
    procs
        .iter()
        .filter(|p| !p.zombie && p.pid != std::process::id() && worktrees_kind(&p.cmd) == Some("a Worktrees serve"))
        .filter(|p| home_of(p.pid).is_some_and(|h| Path::new(&h) == home))
        .filter(|p| socket_of(p.pid) == mine)
        .map(|p| p.pid)
        .collect()
}

/// The pid of a Worktrees serve that would act on the same sessions as an
/// engine this process starts, and the tmux server they would share. Serve
/// refuses to start beside one, and the app asks the same question before it
/// starts serve, so its window can name the cause.
pub fn worktrees_serve_beside() -> Option<(u32, PathBuf)> {
    let mine = my_tmux_socket();
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let home_of = |pid: u32| crate::procinfo::env_var(pid as i32, "HOME");
    let pid = *worktrees_serves_on(&crate::leftovers::snapshot(), &home, &mine, home_of, tmux_socket_of_pid).first()?;
    Some((pid, mine))
}

/// This process's tmux server, by the same rule.
pub fn my_tmux_socket() -> PathBuf {
    tmux_socket_of(std::env::var("TMUX").ok().as_deref(), std::env::var("TMUX_TMPDIR").ok().as_deref(), uid())
}

/// Another process's tmux server, by the same rule.
pub fn tmux_socket_of_pid(pid: u32) -> PathBuf {
    let p = pid as i32;
    tmux_socket_of(crate::procinfo::env_var(p, "TMUX").as_deref(), crate::procinfo::env_var(p, "TMUX_TMPDIR").as_deref(), uid())
}

// ── what to delete ───────────────────────────────────────────────────────────

/// Something of Worktrees' a user deletes once it is no longer wanted.
#[derive(Clone, Debug, Serialize)]
pub struct Leftover {
    pub what: String,
    pub path: String,
}

pub fn leftovers(paths: &Paths, agents: &[Agent]) -> Vec<Leftover> {
    let mut cand: Vec<(String, PathBuf)> = Vec::new();
    let mut add = |what: &str, p: PathBuf| cand.push((what.to_string(), p));
    let h = &paths.home;
    add("the `worktrees` command", h.join(".local/bin").join(WORKTREES_CLI));
    if let Some(b) = crate::profile::bin_on_path(WORKTREES_CLI) {
        if b != h.join(".local/bin").join(WORKTREES_CLI) {
            add("the `worktrees` command", b);
        }
    }
    for (area, pair) in paths.areas() {
        add(&format!("Worktrees' {} folder", area.label()), pair.old.clone());
    }
    if cfg!(target_os = "macos") {
        add("the Worktrees app", PathBuf::from("/Applications/worktrees.app"));
        add("the Worktrees app", h.join("Applications/worktrees.app"));
        add("the Worktrees app's log", h.join("Library/Logs").join(WORKTREES_IDENT));
        add("the Worktrees app's web storage", h.join("Library/WebKit").join(WORKTREES_IDENT));
        add("the Worktrees app's web cache", h.join("Library/Caches").join(WORKTREES_IDENT));
    } else {
        add("the Worktrees app", h.join("Applications/worktrees.AppImage"));
        add("the Worktrees app's menu entry", h.join(".local/share/applications/worktrees.desktop"));
        add("the Worktrees app's icon", h.join(".local/share/icons/hicolor/128x128/apps/worktrees.png"));
        add("the Worktrees app's log and web storage", h.join(".local/share").join(WORKTREES_IDENT));
        add("the Worktrees app's web cache", h.join(".cache").join(WORKTREES_IDENT));
        add("the Worktrees .deb (remove it with `sudo apt remove worktrees`)", PathBuf::from("/usr/bin/worktrees-app"));
    }
    let mut out: Vec<Leftover> = cand
        .into_iter()
        .filter(|(_, p)| std::fs::symlink_metadata(p).is_ok())
        .map(|(what, p)| Leftover { what, path: p.display().to_string() })
        .collect();
    for a in agents {
        out.push(Leftover { what: format!("the staging agent {}", a.label), path: a.plist.clone() });
    }
    // Each profile's Claude login, in the keychain item Worktrees recorded.
    if let Some(ps) = std::fs::read_to_string(paths.config.old.join("profiles.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("profiles").and_then(|p| p.as_object()).cloned())
    {
        for (id, p) in ps {
            if let Some(s) = p.get("keychain_service").and_then(|s| s.as_str()) {
                out.push(Leftover {
                    what: format!("profile {id}'s Claude login under Worktrees (a keychain item: `security delete-generic-password -s {}`)", crate::profile::shell_quote(s)),
                    path: s.to_string(),
                });
            }
        }
    }
    out
}

/// The profiles whose Claude login stays with Worktrees: each signs in once
/// under Riverpup (its Claude folder's path is part of the login's name).
pub fn profiles(paths: &Paths) -> Vec<String> {
    std::fs::read_to_string(paths.config.old.join("profiles.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("profiles").and_then(|p| p.as_object()).map(|o| o.keys().cloned().collect()))
        .unwrap_or_default()
}

/// The projects Worktrees knows, by root.
pub fn worktrees_repos(paths: &Paths) -> Vec<String> {
    crate::registry::read_lenient_at(&paths.config.old.join("projects.json")).projects.into_iter().map(|e| e.root).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-mig-{name}-{}-{}", std::process::id(), crate::fsx::random_u64()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn paths_in(root: &Path) -> Paths {
        let p = |a: &str, n: &str| root.join(a).join(n);
        Paths {
            home: root.to_path_buf(),
            config: Pair { old: p("config", "worktrees"), new: p("config", "riverpup") },
            cache: Some(Pair { old: p("cache", "worktrees"), new: p("cache", "riverpup") }),
            data: Pair { old: p("data", "worktrees"), new: p("data", "riverpup") },
            state: Some(Pair { old: p("state", "worktrees"), new: p("state", "riverpup") }),
            app: Pair { old: p("app", "net.casadelvalle.worktrees"), new: p("app", "com.riverpup.desktop") },
            claude_json: root.join(".claude.json"),
            claude_dir: root.join(".claude"),
            codex_config: root.join(".codex/config.toml"),
            pi_config: root.join(".pi/agent/mcp.json"),
        }
    }

    fn put(p: &Path, s: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    }

    fn run(paths: &Paths, overwrite: bool) -> Vec<Row> {
        let mut rec = read_record(&paths.config.new);
        let mut notes = Vec::new();
        let mut rows = plan_copy(paths, &rec, overwrite, &mut notes);
        let failed = apply_copy(paths, &mut rows, &mut rec);
        assert!(failed.is_empty(), "{failed:?}");
        write_record(&paths.config.new, &rec).unwrap();
        rows
    }

    fn act(rows: &[Row], area: Area, rel: &str) -> Option<Act> {
        rows.iter().find(|r| r.area == area && r.rel == rel).map(|r| r.act)
    }

    #[test]
    fn which_files_are_copied() {
        assert!(keep(Area::Config, &["projects.json"], false));
        assert!(!keep(Area::Config, &["projects.json.lock"], false));
        assert!(!keep(Area::Config, &["profiles.json.lock"], true));
        assert!(!keep(Area::Config, &[MIGRATION_RECORD], false));
        assert!(keep(Area::Cache, &["proj", "place", "planning-20261201"], true));
        assert!(!keep(Area::Cache, &["serve.log"], false));
        assert!(!keep(Area::Cache, &["proj", "notes.txt"], false));
        assert!(!keep(Area::Cache, &["inbox", "x", "y"], false));
        assert!(keep(Area::Data, &["ideas", "a.md"], false));
        assert!(!keep(Area::Data, &["agent"], true));
        assert!(!keep(Area::Data, &["pi"], true));
        assert!(keep(Area::State, &["init-hints", "abc"], false));
        assert!(!keep(Area::State, &["pending"], true));
        assert!(!keep(Area::App, &["serve.json"], false));
        assert!(!keep(Area::App, &["viewer"], true));
        assert!(!keep(Area::App, &["projects.json"], false));
        assert!(!keep(Area::App, &["server-identity.lock"], false));
        assert!(keep(Area::App, &["server-identity.key"], false));
        assert!(keep(Area::App, &["term-history", "projects.json"], false));
    }

    #[test]
    fn a_copy_keeps_modes_rewrites_links_and_never_touches_worktrees() {
        let root = tmp("copy");
        let p = paths_in(&root);
        put(&p.config.old.join("projects.json"), "{\"projects\":[]}");
        put(&p.config.old.join("projects.json.lock"), "");
        put(&p.app.old.join("server-identity.key"), "KEY");
        std::fs::set_permissions(p.app.old.join("server-identity.key"), std::fs::Permissions::from_mode(0o600)).unwrap();
        put(&p.app.old.join("serve.json"), "{}");
        put(&p.data.old.join("skills/s1/SKILL.md"), "skill");
        std::fs::create_dir_all(p.data.old.join("profiles/p1/skills")).unwrap();
        std::os::unix::fs::symlink(p.data.old.join("skills/s1"), p.data.old.join("profiles/p1/skills/s1")).unwrap();
        put(&p.data.old.join("agent/x/rules.md"), "regenerated");
        put(&p.cache.as_ref().unwrap().old.join("proj/place/planning-1/task_plan.md"), "plan");
        put(&p.cache.as_ref().unwrap().old.join("serve.log"), "log");
        put(&p.state.as_ref().unwrap().old.join("init-hints/h"), "");
        put(&p.state.as_ref().unwrap().old.join("pending/x"), "");
        let worktrees = |p: &Paths| {
            let mut s = String::new();
            for (_, pair) in p.areas() {
                s += &tree(&pair.old);
            }
            s
        };
        let before = worktrees(&p);

        let rows = run(&p, false);
        assert_eq!(act(&rows, Area::Config, "projects.json"), Some(Act::Copy));
        assert_eq!(std::fs::read_to_string(p.config.new.join("projects.json")).unwrap(), "{\"projects\":[]}");
        assert!(!p.config.new.join("projects.json.lock").exists());
        assert!(!p.app.new.join("serve.json").exists());
        let mode = std::fs::metadata(p.app.new.join("server-identity.key")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(std::fs::read_link(p.data.new.join("profiles/p1/skills/s1")).unwrap(), p.data.new.join("skills/s1"));
        assert!(!p.data.new.join("agent").exists());
        assert!(p.cache.as_ref().unwrap().new.join("proj/place/planning-1/task_plan.md").is_file());
        assert!(!p.cache.as_ref().unwrap().new.join("serve.log").exists());
        assert!(p.state.as_ref().unwrap().new.join("init-hints/h").is_file());
        assert!(!p.state.as_ref().unwrap().new.join("pending").exists());
        assert!(p.config.new.join(MIGRATION_RECORD).is_file());
        // Worktrees' side: every file, link and folder as it was
        assert_eq!(worktrees(&p), before);
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn tree(d: &Path) -> String {
        let mut out = String::new();
        let Ok(rd) = std::fs::read_dir(d) else { return out };
        let mut es: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        es.sort();
        for e in es {
            let m = std::fs::symlink_metadata(&e).unwrap();
            if m.is_dir() {
                out += &format!("{}/\n", e.display());
                out += &tree(&e);
            } else if m.file_type().is_symlink() {
                out += &format!("{} -> {}\n", e.display(), std::fs::read_link(&e).unwrap().display());
            } else {
                out += &format!("{} {}\n", e.display(), hash(&std::fs::read(&e).unwrap()));
            }
        }
        out
    }

    #[test]
    fn a_second_run_writes_nothing_and_a_riverpup_edit_is_a_conflict() {
        let root = tmp("again");
        let p = paths_in(&root);
        put(&p.config.old.join("config.toml"), "a = 1\n");
        put(&p.config.old.join("planning.json"), "{}\n");
        run(&p, false);
        let rec1 = std::fs::read(p.config.new.join(MIGRATION_RECORD)).unwrap();
        let rows = run(&p, false);
        assert!(rows.iter().all(|r| r.act == Act::Same), "{:?}", rows.iter().map(|r| (&r.rel, r.act)).collect::<Vec<_>>());
        assert_eq!(std::fs::read(p.config.new.join(MIGRATION_RECORD)).unwrap(), rec1);

        // Worktrees changed one file and Riverpup's copy is untouched: updated.
        put(&p.config.old.join("config.toml"), "a = 2\n");
        // Riverpup alone changed the other: kept, and it says so.
        put(&p.config.new.join("planning.json"), "{\"mine\":1}\n");
        let why = |rows: &[Row]| rows.iter().find(|r| r.rel == "planning.json").and_then(|r| r.why.clone());
        let rows = plan_copy(&p, &read_record(&p.config.new), false, &mut Vec::new());
        assert_eq!((act(&rows, Area::Config, "planning.json"), why(&rows).as_deref()), (Some(Act::Kept), Some("changed in Riverpup")));
        // Then Worktrees did too: still kept, and the reason differs.
        put(&p.config.old.join("planning.json"), "{\"theirs\":1}\n");
        let rows = run(&p, false);
        assert_eq!(act(&rows, Area::Config, "config.toml"), Some(Act::Update));
        assert_eq!(std::fs::read_to_string(p.config.new.join("config.toml")).unwrap(), "a = 2\n");
        assert_eq!(act(&rows, Area::Config, "planning.json"), Some(Act::Kept));
        assert!(why(&rows).unwrap().starts_with("changed in both"));
        assert_eq!(std::fs::read_to_string(p.config.new.join("planning.json")).unwrap(), "{\"mine\":1}\n");
        // --overwrite takes Worktrees'.
        let rows = run(&p, true);
        assert_eq!(act(&rows, Area::Config, "planning.json"), Some(Act::Overwrite));
        assert_eq!(std::fs::read_to_string(p.config.new.join("planning.json")).unwrap(), "{\"theirs\":1}\n");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn overwrite_never_takes_the_audit_log_riverpup_wrote() {
        let root = tmp("audit");
        let p = paths_in(&root);
        let (old, new) = (p.app.old.clone(), p.app.new.clone());
        let read = |f: &str| std::fs::read_to_string(new.join(f)).ok();
        put(&old.join("audit.jsonl"), "wt 1\n");
        put(&old.join("devices.json"), "{}\n");
        // Never written by Riverpup: copied, and updated like any other file.
        run(&p, false);
        put(&old.join("audit.jsonl"), "wt 2\n");
        assert_eq!(act(&run(&p, true), Area::App, "audit.jsonl"), Some(Act::Update));
        // Riverpup rotated the copy and began its own file; Worktrees wrote
        // on and rotated too. None of Worktrees' files may join that chain.
        std::fs::rename(new.join("audit.jsonl"), new.join("audit.jsonl.1")).unwrap();
        put(&new.join("audit.jsonl"), "rp\n");
        put(&old.join("audit.jsonl"), "wt 4\n");
        put(&old.join("audit.jsonl.1"), "wt 3\n");
        put(&old.join("audit.jsonl.2"), "wt 2\n");
        put(&old.join("devices.json"), "{\"theirs\":1}\n");
        for overwrite in [false, true] {
            let rows = run(&p, overwrite);
            for f in ["audit.jsonl", "audit.jsonl.1", "audit.jsonl.2"] {
                assert_eq!(act(&rows, Area::App, f), Some(Act::Kept), "{f} overwrite={overwrite}");
            }
            assert_eq!((read("audit.jsonl").as_deref(), read("audit.jsonl.1").as_deref(), read("audit.jsonl.2")), (Some("rp\n"), Some("wt 2\n"), None));
        }
        // Everything else still follows --overwrite, and the devices it takes
        // are ones that log does not know.
        put(&new.join("devices.json"), "{\"mine\":1}\n");
        let rows = run(&p, true);
        assert_eq!(read("devices.json").as_deref(), Some("{\"theirs\":1}\n"));
        assert!(devices_beside_own_audit(&rows));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_audit_log_from_before_the_first_migration_is_kept_whole() {
        let root = tmp("audit-first");
        let p = paths_in(&root);
        put(&p.app.old.join("audit.jsonl"), "wt\n");
        put(&p.app.old.join("audit.jsonl.1"), "wt 1\n");
        put(&p.app.new.join("audit.jsonl"), "rp\n");
        let rows = run(&p, false);
        assert_eq!((act(&rows, Area::App, "audit.jsonl"), act(&rows, Area::App, "audit.jsonl.1")), (Some(Act::Kept), Some(Act::Kept)));
        assert_eq!(std::fs::read_to_string(p.app.new.join("audit.jsonl")).unwrap(), "rp\n");
        assert!(!p.app.new.join("audit.jsonl.1").exists());
        std::fs::remove_dir_all(&root).unwrap();
        assert!(is_audit("audit.jsonl") && is_audit("audit.jsonl.12"));
        assert!(!is_audit("audit.jsonl.") && !is_audit("audit.jsonl.bak") && !is_audit("audit.jsonlx") && !is_audit("x/audit.jsonl"));
    }

    #[test]
    fn the_copy_never_writes_through_a_link() {
        let root = tmp("link");
        let p = paths_in(&root);
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        put(&p.data.old.join("ideas/a.md"), "idea");
        std::fs::create_dir_all(&p.data.new).unwrap();
        std::os::unix::fs::symlink(&elsewhere, p.data.new.join("ideas")).unwrap();
        let mut notes = Vec::new();
        let rows = plan_copy(&p, &Record::default(), true, &mut notes);
        assert_eq!(act(&rows, Area::Data, "ideas"), Some(Act::Refused));
        assert_eq!(act(&rows, Area::Data, "ideas/a.md"), None, "a refused folder is not walked");
        let mut rows = rows;
        apply_copy(&p, &mut rows, &mut Record::default());
        assert!(!elsewhere.join("a.md").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_copied_profiles_forget_worktrees_keychain_items() {
        let src = br#"{"version":1,"profiles":{"work":{"name":"Work","keychain_service":"Claude Code-credentials-abcd1234","worktrees_mcp":true}}}"#;
        let out = transform(Area::Config, "profiles.json", src.to_vec());
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert!(v["profiles"]["work"].get("keychain_service").is_none());
        assert_eq!(v["profiles"]["work"]["worktrees_mcp"], true);
        assert_eq!(transform(Area::App, "profiles.json", src.to_vec()), src.to_vec());
    }

    #[test]
    fn variables_are_found_by_name() {
        assert_eq!(worktrees_vars("export WORKTREES_PREFIX=x WORKTREES_AI=claude"), vec!["WORKTREES_PREFIX", "WORKTREES_AI"]);
        assert_eq!(worktrees_vars("MY_WORKTREES_X=1 $WORKTREES_"), Vec::<String>::new());
        assert_eq!(worktrees_vars("${WORKTREES_JSON:-0}"), vec!["WORKTREES_JSON"]);
    }

    #[test]
    fn worktrees_processes_are_told_apart_and_scoped_by_home() {
        use crate::leftovers::Proc;
        let p = |pid, cmd: &str| Proc { pid, ppid: 1, zombie: false, age: "00:01".into(), cmd: cmd.into() };
        let procs = vec![
            p(10, "/Users/u/.local/bin/worktrees serve --owner app"),
            p(11, "/Applications/worktrees.app/Contents/MacOS/app"),
            p(12, "/Users/u/.local/bin/riverpup serve"),
            p(13, "/Users/u/.local/bin/worktrees mcp --mutations"),
            p(14, "/Users/other/.local/bin/worktrees serve"),
        ];
        let home_of = |pid| Some(if pid == 14 { "/Users/other".to_string() } else { "/Users/u".to_string() });
        let r = worktrees_running(&procs, Path::new("/Users/u"), home_of);
        assert_eq!(r.iter().map(|r| r.pid).collect::<Vec<_>>(), vec![10, 11]);
        let mine = PathBuf::from("/tmp/tmux-501/default");
        let sock = |pid| if pid == 10 || pid == 14 { mine.clone() } else { PathBuf::from("/x/tmux-501/default") };
        // 14 is on the same tmux server but another HOME's
        assert_eq!(worktrees_serves_on(&procs, Path::new("/Users/u"), &mine, home_of, sock), vec![10]);
        let other = |_| PathBuf::from("/x/tmux-501/default");
        assert!(worktrees_serves_on(&procs, Path::new("/Users/u"), &mine, home_of, other).is_empty());
    }

    #[test]
    fn a_tmux_socket_comes_from_tmux_else_its_folder() {
        assert_eq!(tmux_socket_of(Some("/nonexistent-a/s,123,0"), Some("/x"), 501), PathBuf::from("/nonexistent-a/s"));
        assert_eq!(tmux_socket_of(None, Some("/nonexistent-b"), 501), PathBuf::from("/nonexistent-b/tmux-501/default"));
        assert_eq!(tmux_socket_of(None, None, 501), tmux_socket_of(None, Some(""), 501));
    }

    #[test]
    fn a_hand_extended_or_foreign_mcp_entry_is_left_alone() {
        let root = tmp("mcp");
        let p = paths_in(&root);
        put(
            &p.claude_json,
            r#"{"mcpServers":{"worktrees":{"type":"stdio","command":"/u/.local/bin/worktrees","args":["mcp","--mutations"],"env":{"TOKEN":"x"}}}}"#,
        );
        put(&p.codex_config, "[mcp_servers.worktrees]\ncommand = \"/u/.local/bin/worktrees\"\nargs = [\"mcp\"]\nenv = { WORKTREES_MCP_PROVIDER = \"codex\" }\n");
        put(&p.pi_config, r#"{"mcpServers":{"worktrees":{"command":"/opt/other","args":["mcp"]}}}"#);
        let rows = plan_mcp(&p);
        assert_eq!(rows[0].state, McpState::Kept("hand-extended, with env.TOKEN: replace it by hand".into()));
        assert_eq!(rows[1].state, McpState::Replace);
        assert!(rows[1].add);
        assert!(!rows[1].mutations);
        let restore = rows[1].restore.as_deref().unwrap();
        assert!(restore.starts_with("codex mcp add worktrees "), "{restore}");
        assert_eq!(restore, "codex mcp add worktrees --env WORKTREES_MCP_PROVIDER=codex -- /u/.local/bin/worktrees mcp");
        assert_eq!(rows[2].state, McpState::Kept("it runs `/opt/other`, not Worktrees' server".into()));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_restore_line_is_the_entry_as_it_was_found() {
        let root = tmp("restore");
        let p = paths_in(&root);
        let lines = |rows: &[McpRow]| rows.iter().map(|r| r.restore.clone().unwrap_or_default()).collect::<Vec<_>>();
        // As a plain `<harness> mcp add worktrees -- …` writes them: no env.
        put(&p.claude_json, r#"{"mcpServers":{"worktrees":{"type":"stdio","command":"/b/worktrees","args":["mcp","--mutations"],"env":{}}}}"#);
        put(&p.codex_config, "[mcp_servers.worktrees]\ncommand = \"/b/worktrees\"\nargs = [\"mcp\", \"--mutations\"]\n");
        put(&p.pi_config, r#"{"mcpServers":{"worktrees":{"command":"/b/worktrees","args":["mcp"]}}}"#);
        assert_eq!(
            lines(&plan_mcp(&p)),
            [
                "claude mcp add -s user worktrees -- /b/worktrees mcp --mutations",
                "codex mcp add worktrees -- /b/worktrees mcp --mutations",
                "pi mcp add worktrees -- /b/worktrees mcp",
            ]
        );
        // With the provider's variable, under either name, it is put back.
        put(&p.claude_json, r#"{"mcpServers":{"worktrees":{"command":"/b/worktrees","args":["mcp"],"env":{"WORKTREES_MCP_PROVIDER":"claude"}}}}"#);
        put(&p.codex_config, "[mcp_servers.worktrees]\ncommand = \"/b/worktrees\"\nargs = [\"mcp\"]\nenv = { RIVERPUP_MCP_PROVIDER = \"codex\" }\n");
        put(&p.pi_config, r#"{"mcpServers":{"worktrees":{"command":"/b/worktrees","args":["mcp"],"env":{"WORKTREES_MCP_PROVIDER":"pi"},"exposure":"direct"}}}"#);
        assert_eq!(
            lines(&plan_mcp(&p)),
            [
                "claude mcp add -s user worktrees --env WORKTREES_MCP_PROVIDER=claude -- /b/worktrees mcp",
                "codex mcp add worktrees --env RIVERPUP_MCP_PROVIDER=codex -- /b/worktrees mcp",
                "pi mcp add worktrees --env WORKTREES_MCP_PROVIDER=pi --exposure direct -- /b/worktrees mcp",
            ]
        );
        // One left alone prints no line, so no secret of its env.
        put(&p.codex_config, "[mcp_servers.worktrees]\ncommand = \"/b/worktrees\"\nargs = [\"mcp\"]\nenv = { TOKEN = \"s\" }\n");
        assert_eq!(plan_mcp(&p)[1].restore, None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rules_naming_worktrees_tools_are_found_with_where_they_are() {
        let root = tmp("rules");
        let p = paths_in(&root);
        put(&p.claude_dir.join("settings.json"), r#"{"permissions":{"allow":["Bash(ls)","mcp__worktrees__list_places"],"deny":["mcp__worktrees"]}}"#);
        let repo = root.join("repo");
        put(&repo.join(".worktrees/feat/.claude/settings.local.json"), r#"{"permissions":{"allow":["mcp__worktrees__report"]}}"#);
        put(&p.claude_json, r#"{"projects":{"/r":{"allowedTools":["mcp__worktrees__send"]}}}"#);
        let rules = find_rules(&p, &[repo.display().to_string()]);
        let got: Vec<(String, String)> = rules.iter().map(|r| (r.path.clone(), r.rule.clone())).collect();
        assert_eq!(
            got,
            vec![
                ("permissions.allow[1]".into(), "mcp__worktrees__list_places".into()),
                ("permissions.deny[0]".into(), "mcp__worktrees".into()),
                ("permissions.allow[0]".into(), "mcp__worktrees__report".into()),
                ("projects./r.allowedTools[0]".into(), "mcp__worktrees__send".into()),
            ]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
