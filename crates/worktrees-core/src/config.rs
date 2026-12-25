//! Config + naming resolution, faithful to the bash CLI.
//! Precedence: flag > env > user config > default. The config is parsed as
//! data, never executed.
//!
//! The user config is TWO files in `~/.config/riverpup` (respecting
//! `$XDG_CONFIG_HOME`): `config.toml` first, then the original kv `config` as a
//! permanent silent fallback — every install predating TOML keeps working, and
//! nobody is asked to migrate. Proposal §8 splits the formats on *who writes
//! them*: human files are TOML, machine files are JSON.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// tmux/name-safe prefix: lowercase, then every byte not in `[a-z0-9_-]` → `-`
/// (per-byte, NOT run-collapsing — matches `tr -c 'a-z0-9_-' '-'`), then a
/// leading `-` → `_`.
///
/// The last step is gap 8 of the Server Edition Phase 2 proposal: `-` is in
/// the allow-list, so a name could START with one, and the prefix can come
/// from a cloned repo's `[project] prefix`. A session called `--force-main` is
/// a flag to any tmux call that takes it as a positional rather than a `-t`
/// value. None does today; this is defence in depth for R3, and a checkout
/// in `.dotfiles` (`-dotfiles` before) is the everyday case it renames.
pub fn sanitize_prefix(s: &str) -> String {
    let mut out = sanitize_prefix_legacy(s);
    if out.starts_with('-') {
        out.replace_range(..1, "_");
    }
    out
}

/// `sanitize_prefix` as it was up to 0.43, leading `-` kept. Only for finding
/// a session an older binary named (`legacy_prefix_from`); never a new name.
fn sanitize_prefix_legacy(s: &str) -> String {
    s.chars()
        .map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Last matching `key = value` line (inline ` #…` stripped, trailing ws trimmed),
/// or `None`. Mirrors the bash `cfg_get` sed pipeline.
pub fn cfg_get(cfg_path: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(cfg_path).ok()?;
    let mut found = None;
    for line in text.lines() {
        if let Some(v) = parse_kv_line(line.trim_start(), key) {
            found = Some(v);
        }
    }
    found
}

/// `key <ws>* = <ws>* value` (line already left-trimmed) → the value, with an
/// inline ` #…` comment and trailing whitespace removed.
fn parse_kv_line(line: &str, key: &str) -> Option<String> {
    let rest = line.strip_prefix(key)?.trim_start();
    let rest = rest.strip_prefix('=')?;
    let mut val = rest.trim_start().to_string();
    if let Some(idx) = find_inline_comment(&val) {
        val.truncate(idx);
    }
    Some(val.trim_end().to_string())
}

/// Index of a ` #` / `\t#` inline comment (whitespace immediately before `#`).
fn find_inline_comment(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    (1..b.len()).find(|&i| b[i] == b'#' && (b[i - 1] == b' ' || b[i - 1] == b'\t')).map(|i| i - 1)
}

/// `$XDG_CONFIG_HOME/riverpup` (or `~/.config/riverpup`), which was
/// `…/worktrees` before Riverpup ([`crate::userdirs`]).
fn config_dir() -> PathBuf {
    crate::userdirs::config_root()
}

/// The original kv config. Still read, forever — see the module docstring.
pub fn config_path() -> PathBuf {
    config_dir().join("config")
}

/// The TOML user config, which wins over `config_path()` key by key.
pub fn config_toml_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// One top-level string key from `config.toml`, or `None`.
///
/// Lenient on purpose, unlike `.worktrees.toml`: this file is the USER's, the
/// resolvers below have no error channel (they return a `String`), and a typo
/// here must never lock someone out of their own tool — the kv `config` still
/// answers. Non-string values are `None` (the three keys are all strings).
pub fn cfg_toml_get(path: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let table: BTreeMap<String, toml::Value> = toml::from_str(&text).ok()?;
    table.get(key)?.as_str().map(|s| s.to_string())
}

/// Every in-process writer of the user's `config.toml` holds this across its
/// read-modify-write, so two of them (the app's Settings saving `[quota]` while
/// a `trust` grant lands) cannot interleave and lose one edit.
static USER_CONFIG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Read-modify-write the user's `config.toml` — THE way to write it.
///
/// `edit` gets the current text ("" when absent) and answers the new text, or
/// `None` for "nothing to change". Three things a bare tmp-write-and-rename
/// gets wrong, and all three writers (`quota`, `reach`, `trust`) used to:
///
/// - **A symlink is edited THROUGH, not replaced.** stow/chezmoi/home-manager
///   keep `config.toml` as a link into a dotfiles repo. Renaming onto the LINK
///   turns it into a regular file and leaves the dotfiles copy with the old
///   content — silently, until the next `stow` puts the old settings back. So
///   the rename lands on the link's resolved target, in the target's own
///   directory (a rename cannot cross filesystems).
/// - **The mode is kept.** A fresh temp file is created 0644 under the usual
///   umask; a config someone made 0600 must not come back world-readable.
/// - **One writer at a time**, in process (`USER_CONFIG_LOCK`).
///
/// Returns whether anything was written.
pub fn edit_user_config(
    path: &Path,
    edit: impl FnOnce(&str) -> Result<Option<String>, String>,
) -> Result<bool, String> {
    let _g = USER_CONFIG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let target = resolve_link(path);
    let text = match std::fs::read_to_string(&target) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    let Some(new) = edit(&text)? else { return Ok(false) };
    if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    let perms = std::fs::metadata(&target).ok().map(|m| m.permissions());
    crate::fsx::write_atomic(&target, new.as_bytes(), perms)
        .map_err(|e| format!("could not replace {}: {e}", target.display()))?;
    Ok(true)
}

/// `path` with every symlink in its LAST component followed, a relative link
/// resolved against the link's own directory. A dangling link resolves to the
/// file it names (which the write then creates). Bounded, so a link loop
/// stops rather than spins — the read then fails with a real error.
fn resolve_link(path: &Path) -> PathBuf {
    let mut p = path.to_path_buf();
    for _ in 0..40 {
        let is_link = std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
        if !is_link {
            break;
        }
        let Ok(t) = std::fs::read_link(&p) else { break };
        p = if t.is_absolute() { t } else { p.parent().unwrap_or(Path::new("")).join(t) };
    }
    p
}

/// The `[sync]` section of `config.toml` (`sync.rs`'s schema), as data.
///
/// `cfg_toml_get` above reads top-level STRINGS only, and `sync` needs a table,
/// a bool and an array — so this is a second, deliberately narrow reader rather
/// than a general config framework. Same lenient posture as the rest of this
/// file: a parse error, a missing section or a wrong type is an absent value,
/// never a hard error.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SyncCfg {
    /// Pin the hub instead of auto-detecting a mounted volume.
    pub hub: Option<String>,
    /// Default for `--with-sessions`.
    pub with_sessions: bool,
    /// Keyed by project name (the basename of its root).
    pub projects: BTreeMap<String, SyncProject>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SyncProject {
    /// What `sync pull --install` runs. USER tier, so it may name a program —
    /// ADR 0001's line is about a CLONED REPO, and the hub manifest (which rode
    /// in on removable media) carries only a printed hint.
    pub install: Option<String>,
    /// Appended to sync.rs's builtin exclude set.
    pub extra_excludes: Vec<String>,
}

pub fn sync_cfg_from(path: &Path) -> SyncCfg {
    let mut out = SyncCfg::default();
    let Ok(text) = std::fs::read_to_string(path) else { return out };
    let Ok(root) = toml::from_str::<BTreeMap<String, toml::Value>>(&text) else { return out };
    let Some(sync) = root.get("sync").and_then(|v| v.as_table()) else { return out };
    out.hub = sync.get("hub").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
    out.with_sessions = sync.get("with_sessions").and_then(|v| v.as_bool()).unwrap_or(false);
    if let Some(projects) = sync.get("projects").and_then(|v| v.as_table()) {
        for (name, v) in projects {
            let Some(t) = v.as_table() else { continue };
            out.projects.insert(
                name.clone(),
                SyncProject {
                    install: t
                        .get("install")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_string),
                    extra_excludes: t
                        .get("extra_excludes")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_str()).map(str::to_string).collect())
                        .unwrap_or_default(),
                },
            );
        }
    }
    out
}

pub fn sync_cfg() -> SyncCfg {
    sync_cfg_from(&config_toml_path())
}

/// The user tier of the precedence chain: `config.toml` wins over the kv
/// `config` when both define a key. Pure form for testing (`*_from` convention).
/// Where an effective setting's value came from (settings-reorg §6 item 4):
/// Settings says "set by the environment" instead of drawing a control that
/// looks stuck. `Host` is the engine's host-policy file, `File` a worktrees
/// settings file (agent-guidance.json), `Config` the user's config.toml.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Host,
    Env,
    Config,
    File,
    Default,
}

/// A variable set in the environment of the process that answered.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct EnvVar {
    /// The name that is set: `RIVERPUP_<NAME>`, or its old spelling
    /// (`envname`).
    pub name: String,
    pub value: String,
}

/// What decided a value, and the variable that would have — reported even
/// when something outranks it, so Settings can say "set, but this computer's
/// choice wins".
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Origin {
    pub source: Source,
    pub env: Option<EnvVar>,
}

/// `$name` or its old spelling (`envname`), whichever is set to something
/// non-empty, the new one first.
pub fn env_var(name: &str) -> Option<EnvVar> {
    [name.to_string(), crate::envname::legacy(name)].into_iter().find_map(|n| {
        let value = std::env::var(&n).ok().filter(|v| !v.trim().is_empty())?;
        Some(EnvVar { name: n, value })
    })
}

pub fn user_cfg_from(toml_val: Option<&str>, kv_val: Option<&str>) -> Option<String> {
    toml_val
        .filter(|s| !s.is_empty())
        .or(kv_val.filter(|s| !s.is_empty()))
        .map(|s| s.to_string())
}

/// Live user-config lookup for one key (`ai_cmd`, `ai_resume_arg`, `prefix`,
/// `codex_permissions`).
pub fn user_cfg(key: &str) -> Option<String> {
    user_cfg_from(
        cfg_toml_get(&config_toml_path(), key).as_deref(),
        cfg_get(&config_path(), key).as_deref(),
    )
}

/// AI pane command: flag > `$RIVERPUP_AI_CMD` > `$RIVERPUP_CLAUDE_CMD` (deprecated)
/// > `ai_cmd` config > default `claude`. `none` → empty (plain shell). Pure form
/// for testing.
pub fn resolve_ai_cmd_from(
    flag: Option<&str>,
    env_ai: Option<&str>,
    env_claude: Option<&str>,
    cfg: Option<&str>,
) -> String {
    let v = flag
        .filter(|s| !s.is_empty())
        .or(env_ai.filter(|s| !s.is_empty()))
        .or(env_claude.filter(|s| !s.is_empty()))
        .or(cfg.filter(|s| !s.is_empty()))
        .unwrap_or(crate::provider::CLAUDE.match_word);
    if v == "none" {
        String::new()
    } else {
        crate::provider::by_id(v).map_or(v, |p| p.match_word).to_string()
    }
}

/// The prefix chain (§5), as a pure function:
///
/// ```text
/// $RIVERPUP_PREFIX > .worktree-prefix > [project] prefix > user config > basename(main_root)
/// ```
///
/// The legacy `.worktree-prefix` file comes FIRST among the two project-scoped
/// sources on purpose: every repo that already ships one keeps the name it has,
/// so adding `[project] prefix` alongside it is a no-op rather than a rename.
/// `doctor` reports the disagreement instead of the tool silently picking.
///
/// ⚠ Everything leaves through `sanitize_prefix`, and that is what makes a
/// PROJECT-settable prefix safe at all: a cloned repo's string is reduced to
/// `[a-z0-9_-]`, so it can carry no shell metacharacter, no path separator and
/// no whitespace into a tmux session name or a `docker -p` argument. The
/// allow-list in §5 rests on this one call — do not add a path that skips it.
///
/// A leading `-` comes out as `_` (gap 8, see `sanitize_prefix`); a session
/// an older binary named with the `-` is renamed by `Project::discover`, which
/// asks `legacy_prefix_from` for the old name. `profile::sanitize_id` strips
/// one instead, because a profile id becomes a bare path component.
pub fn resolve_prefix_from(
    env: Option<&str>,
    prefix_file: Option<&str>,
    project: Option<&str>,
    cfg: Option<&str>,
    fallback: &str,
) -> String {
    sanitize_prefix(prefix_source(env, prefix_file, project, cfg, fallback))
}

/// The prefix the rule before gap 8 made of the same inputs, when it is not
/// the one `resolve_prefix_from` makes now: the name sessions started by an
/// older binary carry. `None` for every prefix the change did not touch.
pub fn legacy_prefix_from(
    env: Option<&str>,
    prefix_file: Option<&str>,
    project: Option<&str>,
    cfg: Option<&str>,
    fallback: &str,
) -> Option<String> {
    let raw = prefix_source(env, prefix_file, project, cfg, fallback);
    let old = sanitize_prefix_legacy(raw);
    (old != sanitize_prefix(raw)).then_some(old)
}

/// The rung that wins, unsanitized.
fn prefix_source<'a>(
    env: Option<&'a str>,
    prefix_file: Option<&'a str>,
    project: Option<&'a str>,
    cfg: Option<&'a str>,
    fallback: &'a str,
) -> &'a str {
    // Whitespace-only is ABSENT, in every tier — the same rule the legacy file
    // tier has always applied (`project::prefix_file` strips whitespace and then
    // filters empty). Only checking `is_empty` let `[project] prefix = "   "`
    // win its rung and sanitize to `---`, so a repo could rename every session
    // to `----<slug>` with three spaces nobody can see in a diff.
    let present = |s: &&str| !s.trim().is_empty();
    env.filter(present)
        .or(prefix_file.filter(present))
        .or(project.filter(present))
        .or(cfg.filter(present))
        .unwrap_or(fallback)
}

/// Resume arg as SETTINGS shows it: `$RIVERPUP_AI_RESUME_ARG` >
/// `ai_resume_arg` > the default harness's display form. A display string, not
/// argv: a harness that resumes an exact session derives it per PLACE
/// (`resolve_ai_resume_arg_for`), and has no place to derive it from here.
pub fn resolve_ai_resume_arg_from(env: Option<&str>, cfg: Option<&str>) -> String {
    env.filter(|s| !s.is_empty())
        .or(cfg.filter(|s| !s.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| crate::harness::default_adapter().resume_display())
}

/// The user's default model for `harness`: `[model] <harness> = "…"` in
/// `config.toml`. User tier only — `model` is in `USER_ONLY_KEYS`, so a repo
/// cannot supply one.
pub fn default_model_from(text: &str, harness: &str) -> Option<String> {
    let root: BTreeMap<String, toml::Value> = toml::from_str(text).ok()?;
    let v = root.get("model")?.get(harness)?.as_str()?.trim().to_string();
    (!v.is_empty()).then_some(v)
}

pub fn default_model(harness: &str) -> Option<String> {
    default_model_from(&std::fs::read_to_string(config_toml_path()).ok()?, harness)
}

/// Live resolution reading env + user config.
pub fn resolve_ai_cmd(flag: Option<&str>) -> String {
    let env_ai = crate::envname::var("RIVERPUP_AI_CMD").ok();
    let env_claude = crate::envname::var("RIVERPUP_CLAUDE_CMD").ok();
    let cfg = user_cfg("ai_cmd");
    resolve_ai_cmd_from(flag, env_ai.as_deref(), env_claude.as_deref(), cfg.as_deref())
}

pub fn resolve_ai_resume_arg() -> String {
    let env = crate::envname::var("RIVERPUP_AI_RESUME_ARG").ok();
    let cfg = user_cfg("ai_resume_arg");
    resolve_ai_resume_arg_from(env.as_deref(), cfg.as_deref())
}

/// The resume words for `ai_cmd` in `cwd`, as its harness spells them (Codex
/// resumes by subcommand); a non-harness command inherits the default
/// harness's. An explicitly configured resume argument wins unless the
/// harness requires an exact place session (Codex and pi).
pub fn resolve_ai_resume_arg_for(ai_cmd: &str, cwd: &str) -> String {
    // Exact-session adapters resolve their own target. A generic override
    // could select another place through a picker or Codex's --last.
    if let Some(a) = crate::harness::for_cmd(ai_cmd).filter(|a| a.exact_resume()) {
        return a.resume_arg(cwd);
    }
    let env = crate::envname::var("RIVERPUP_AI_RESUME_ARG").ok();
    let cfg = user_cfg("ai_resume_arg");
    if let Some(arg) = env.as_deref().filter(|s| !s.is_empty()).or(cfg.as_deref().filter(|s| !s.is_empty())) {
        return arg.to_string();
    }
    crate::harness::for_cmd(ai_cmd).unwrap_or_else(crate::harness::default_adapter).resume_arg(cwd)
}

/// Test support for every writer of `config.toml` (`quota`, `reach`, `trust`):
/// a dotfiles-managed config is a SYMLINK to a mode-0600 file, and a writer
/// must edit it THROUGH the link — the link survives, its target gets the new
/// content, and the mode is kept. `write` edits the file at the path it is
/// given; `check` inspects the content that results.
#[cfg(test)]
pub(crate) fn assert_writes_through_a_link(tag: &str, write: impl Fn(&Path), check: impl Fn(&str) -> bool) {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("wt-cfglink-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
    std::fs::create_dir_all(dir.join("cfg")).unwrap();
    let target = dir.join("dotfiles").join("config.toml");
    std::fs::write(&target, "# managed by my dotfiles\nai_cmd = \"claude\"\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = dir.join("cfg").join("config.toml");
    // Relative, as stow writes them — resolved against the link's own dir.
    std::os::unix::fs::symlink("../dotfiles/config.toml", &link).unwrap();

    write(&link);

    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(meta.file_type().is_symlink(), "{tag}: the symlink was replaced by a regular file");
    let got = std::fs::read_to_string(&target).unwrap();
    assert!(check(&got), "{tag}: the link's TARGET does not have the new content:\n{got}");
    assert!(got.starts_with("# managed by my dotfiles\n"), "{tag}: {got}");
    let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{tag}: mode {mode:o} through the link, expected 600");

    // A plain file keeps its mode too — a 0600 config must not come back 0644.
    let plain = dir.join("cfg").join("plain.toml");
    std::fs::write(&plain, "ai_cmd = \"claude\"\n").unwrap();
    std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o600)).unwrap();
    write(&plain);
    assert!(check(&std::fs::read_to_string(&plain).unwrap()), "{tag}: plain file not written");
    let mode = std::fs::metadata(&plain).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{tag}: plain file mode {mode:o}, expected 600");
    let stray: Vec<_> = std::fs::read_dir(dir.join("cfg")).unwrap().chain(std::fs::read_dir(dir.join("dotfiles")).unwrap()).filter_map(|e| e.ok()).map(|e| e.file_name()).filter(|n| n.to_string_lossy().contains(".tmp")).collect();
    assert!(stray.is_empty(), "{tag}: temp files left behind: {stray:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sanitize_matches_bash_tr() {
        assert_eq!(sanitize_prefix("My.Repo!"), "my-repo-");
        assert_eq!(sanitize_prefix("feat/Foo"), "feat-foo");
        assert_eq!(sanitize_prefix("a b"), "a-b");
        assert_eq!(sanitize_prefix("ok-name_1"), "ok-name_1");
    }

    #[test]
    fn cfg_last_match_wins_and_strips_inline_comment() {
        let dir = std::env::temp_dir().join(format!("wtcfgtest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config");
        let mut f = std::fs::File::create(&p).unwrap();
        writeln!(f, "# comment").unwrap();
        writeln!(f, "ai_cmd = first").unwrap();
        writeln!(f, "ai_cmd = codex   # inline note").unwrap();
        writeln!(f, "prefix=teamx").unwrap();
        drop(f);
        assert_eq!(cfg_get(&p, "ai_cmd").as_deref(), Some("codex"));
        assert_eq!(cfg_get(&p, "prefix").as_deref(), Some("teamx"));
        assert_eq!(cfg_get(&p, "missing"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_cmd_precedence() {
        assert_eq!(resolve_ai_cmd_from(Some("flagcmd"), Some("envai"), None, Some("cfg")), "flagcmd");
        assert_eq!(resolve_ai_cmd_from(None, Some("envai"), Some("claudeenv"), Some("cfg")), "envai");
        assert_eq!(resolve_ai_cmd_from(None, None, Some("claudeenv"), Some("cfg")), "claudeenv");
        assert_eq!(resolve_ai_cmd_from(None, None, None, Some("cfg")), "cfg");
        assert_eq!(resolve_ai_cmd_from(None, None, None, None), "claude");
        assert_eq!(resolve_ai_cmd_from(Some("none"), None, None, None), "");
    }

    #[test]
    fn prefix_precedence_puts_the_legacy_file_ahead_of_the_project_config() {
        let r = |e, f, p, c| resolve_prefix_from(e, f, p, c, "reponame");
        // the full chain, one rung at a time
        assert_eq!(r(Some("envp"), Some("filep"), Some("projp"), Some("cfgp")), "envp");
        assert_eq!(r(None, Some("filep"), Some("projp"), Some("cfgp")), "filep");
        assert_eq!(r(None, None, Some("projp"), Some("cfgp")), "projp");
        assert_eq!(r(None, None, None, Some("cfgp")), "cfgp");
        assert_eq!(r(None, None, None, None), "reponame");
        // §5's migration rule, stated as an assertion: adding [project] prefix to
        // a repo that already ships .worktree-prefix renames NOTHING.
        assert_eq!(r(None, Some("legacy"), Some("brandnew"), None), "legacy");
        // an empty value is not a value, in every tier
        assert_eq!(r(Some(""), Some(""), Some(""), Some("")), "reponame");
        assert_eq!(r(Some(""), None, Some("projp"), None), "projp");
    }

    #[test]
    fn a_whitespace_only_prefix_is_absent_in_every_tier() {
        // The file tier has always read it this way (`project::prefix_file`
        // strips whitespace, then filters empty). The other tiers filtered only
        // `is_empty`, so `[project] prefix = "   "` won its rung and sanitized to
        // `---` — sessions named `----feat-x` from three invisible characters.
        let r = |e, f, p, c| resolve_prefix_from(e, f, p, c, "reponame");
        assert_eq!(r(None, None, Some("   "), None), "reponame");
        assert_eq!(r(Some(" \t "), None, None, None), "reponame");
        assert_eq!(r(None, Some("\t"), None, Some("cfgp")), "cfgp");
        // …and a blank rung is SKIPPED, not fatal: the next one still answers
        assert_eq!(r(Some("  "), None, Some("projp"), None), "projp");
    }

    #[test]
    fn a_hostile_project_prefix_cannot_survive_sanitization() {
        // THE reason §5 lets a project set this at all: whatever a cloned repo
        // writes is reduced to [a-z0-9_-] before it can reach a tmux session
        // name or a `docker -p` argument.
        for hostile in [
            "; rm -rf /",
            "$(whoami)",
            "../../etc",
            "--force",
            "a b\tc",
            "Team.X!",
            "sess'name",
            "\u{1b}[31m",
        ] {
            let got = resolve_prefix_from(None, None, Some(hostile), None, "reponame");
            assert!(
                got.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'),
                "{hostile} → {got}"
            );
        }
        assert_eq!(resolve_prefix_from(None, None, Some("Team.X!"), None, "r"), "team-x-");
        // and the fallback is sanitized too — a repo directory can be named anything
        assert_eq!(resolve_prefix_from(None, None, None, None, "My Repo"), "my-repo");
    }

    /// Gap 8 (Server Edition Phase 2, §8): `-` is inside the allow-list, so a
    /// prefix could START with one. `[project] prefix = "--force"` from a cloned
    /// repo named every session `--force-<slug>`, a flag to anything that takes
    /// the name as a positional, and a checkout in `.dotfiles` named them
    /// `-dotfiles-<slug>`. The first character maps to `_`; nothing else moves.
    #[test]
    fn a_prefix_never_starts_with_a_dash() {
        for (raw, want) in [
            ("--force", "_-force"),
            ("-rf", "_rf"),
            (".dotfiles", "_dotfiles"),
            (" x", "_x"),
            ("_x", "_x"),
            ("x-", "x-"),
            ("My.Repo!", "my-repo-"),
        ] {
            assert_eq!(sanitize_prefix(raw), want, "{raw:?}");
        }
        assert_eq!(resolve_prefix_from(None, None, Some("--force"), None, "r"), "_-force");
        assert_eq!(resolve_prefix_from(None, None, None, None, ".dotfiles"), "_dotfiles");
    }

    /// The name the rule before gap 8 gave the SAME inputs, when it differs:
    /// that is how a session started by an older binary is found. A prefix that
    /// already began with `_` was never anything else, so it has no old name.
    #[test]
    fn the_old_prefix_is_named_only_when_the_rule_changed_it() {
        let old = |e, f, p, c, fb| legacy_prefix_from(e, f, p, c, fb);
        assert_eq!(old(None, None, None, None, ".dotfiles"), Some("-dotfiles".to_string()));
        assert_eq!(old(None, None, Some("--force"), None, "r"), Some("--force".to_string()));
        // the same precedence as the live prefix: the env rung wins here
        assert_eq!(old(Some("-env"), None, Some("-proj"), None, "r"), Some("-env".to_string()));
        assert_eq!(old(None, None, None, None, "repo"), None);
        assert_eq!(old(None, None, Some("_x"), None, "r"), None);
        assert_eq!(old(None, None, Some("   "), None, "r"), None);
    }

    #[test]
    fn a_default_model_is_a_user_table_entry() {
        let t = "ai_cmd = \"pi\"\n[model]\npi = \"lm-studio/qwen3.6-27b\"\nclaude = \"  \"\n";
        assert_eq!(default_model_from(t, "pi").as_deref(), Some("lm-studio/qwen3.6-27b"));
        assert_eq!(default_model_from(t, "claude"), None, "blank is absent");
        assert_eq!(default_model_from(t, "codex"), None);
        assert_eq!(default_model_from("model = \"x\"\n", "pi"), None, "a top-level string is not the table");
        assert_eq!(default_model_from("[broken", "pi"), None);
    }

    #[test]
    fn resume_arg_precedence() {
        assert_eq!(resolve_ai_resume_arg_from(Some("resume"), Some("--cont")), "resume");
        assert_eq!(resolve_ai_resume_arg_from(None, Some("--cont")), "--cont");
        assert_eq!(resolve_ai_resume_arg_from(None, None), "-r");
    }

    #[test]
    fn config_toml_wins_but_the_kv_file_stays_a_fallback() {
        assert_eq!(user_cfg_from(Some("codex"), Some("claude")).as_deref(), Some("codex"));
        assert_eq!(user_cfg_from(None, Some("claude")).as_deref(), Some("claude"));
        assert_eq!(user_cfg_from(Some("codex"), None).as_deref(), Some("codex"));
        assert_eq!(user_cfg_from(None, None), None);
        // an empty value is not a value, in either tier
        assert_eq!(user_cfg_from(Some(""), Some("claude")).as_deref(), Some("claude"));
        assert_eq!(user_cfg_from(Some(""), Some("")), None);
    }

    #[test]
    fn sync_cfg_reads_the_table_and_shrugs_at_anything_broken() {
        let dir = std::env::temp_dir().join(format!("wtsynccfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.toml");

        std::fs::write(
            &p,
            "ai_cmd = \"codex\"\n\
             [sync]\n\
             hub = \"/Volumes/FastSSD\"\n\
             with_sessions = true\n\
             [sync.projects.worktrees]\n\
             install = \"cargo build\"\n\
             extra_excludes = [\"scratch/\", \"*.bin\"]\n\
             [sync.projects.other]\n",
        )
        .unwrap();
        let c = sync_cfg_from(&p);
        assert_eq!(c.hub.as_deref(), Some("/Volumes/FastSSD"));
        assert!(c.with_sessions);
        let w = c.projects.get("worktrees").unwrap();
        assert_eq!(w.install.as_deref(), Some("cargo build"));
        assert_eq!(w.extra_excludes, vec!["scratch/", "*.bin"]);
        // a section with nothing in it is a project with no overrides, not an error
        assert_eq!(c.projects.get("other").unwrap(), &SyncProject::default());

        // wrong types are absent values, exactly like cfg_toml_get's posture
        std::fs::write(&p, "[sync]\nhub = 7\nwith_sessions = \"yes\"\nprojects = 3\n").unwrap();
        let c = sync_cfg_from(&p);
        assert_eq!(c, SyncCfg::default());

        // no [sync] section, a broken file, and an absent file are all defaults
        assert_eq!(sync_cfg_from(&dir.join("absent.toml")), SyncCfg::default());
        std::fs::write(&p, "[sync\n").unwrap();
        assert_eq!(sync_cfg_from(&p), SyncCfg::default());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cfg_toml_reads_top_level_strings_and_shrugs_at_anything_else() {
        let dir = std::env::temp_dir().join(format!("wtcfgtoml-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.toml");

        std::fs::write(&p, "# note\nai_cmd = \"codex\"\nprefix = \"teamx\"\nai_auto = true\n").unwrap();
        assert_eq!(cfg_toml_get(&p, "ai_cmd").as_deref(), Some("codex"));
        assert_eq!(cfg_toml_get(&p, "prefix").as_deref(), Some("teamx"));
        assert_eq!(cfg_toml_get(&p, "ai_auto"), None, "non-string values are not config values");
        assert_eq!(cfg_toml_get(&p, "missing"), None);

        // a broken file falls through to the kv config rather than erroring out
        std::fs::write(&p, "ai_cmd = \n").unwrap();
        assert_eq!(cfg_toml_get(&p, "ai_cmd"), None);
        assert_eq!(cfg_toml_get(&dir.join("absent.toml"), "ai_cmd"), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
