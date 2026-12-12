//! Will Codex stop at its folder-trust prompt in this directory? Read-only:
//! trust is the user's to give, so this never writes Codex's config.
//!
//! The one `-c` worktrees ever passes for trust is the user's own allowance:
//! a repo in `[trust] codex` (`worktrees trust codex`, or Settings → Policy →
//! Codex folder trust) gets `-c 'projects={"<repo root>"={trust_level="trusted"}}'`
//! on that launch (`harness::Codex::place_flags`, `trust::codex_launch_trust`),
//! for THAT run only — Codex saves nothing — whether or not its own config
//! already trusts the repo. A repo that is not allowed gets no `-c` at all.
//! `check` counts the allowance as trusted, so the refusal below never fires
//! for an allowed repo; it still fires, in words, for an allowed repo whose
//! path the override cannot spell (`trust::codex_trust_override`), and the
//! allowance never covers a config Codex cannot read.
//!
//! WHICH terminal runs decides whether the prompt can come at all (`Terminal`).
//! Codex's TUI checks trust at startup only when it is not remote, or is given
//! `--cd` (`tui/src/lib.rs`: `!uses_remote_workspace ||
//! remote_cwd_override.is_some()`, the same at 0.160.1 and 0.177.3). A lane on
//! its own app-server runs `codex --remote unix://<socket>` with no `--cd`
//! (`codexlane`), so it never asks, and this check does not refuse it: that
//! false refusal turned a lane away on 2026-12-12 while a forced retry of it
//! started with no prompt. The plain `codex` launch asks, and so does the
//! helper's fallback to it, which refuses with these same words
//! (`codexlane::fallback_refusal`).
//!
//! The decision itself mirrors the TUI's at upstream tag `rust-v0.177.3`,
//! unchanged from `rust-v0.160.1`
//! (`tui/src/config_update.rs::read_remote_project_trust`, which
//! `tui/src/onboarding/directory_trust.rs` asks at startup, whatever the
//! approval or sandbox flags), and the loader's `decision_for_dir`
//! (`config/src/loader/mod.rs`), which agrees with it:
//!
//! - the first `[projects."<path>"]` entry that HAS a `trust_level`, looked up
//!   for the cwd, then the nearest project root (`project_root_markers`,
//!   default `.git`), then the MAIN repository's root
//!   (`git-utils/src/trust.rs`, `git_root` below) — each by its canonical
//!   spelling, then the literal one. An entry without a `trust_level` is no
//!   decision and the lookup goes on; a trusted ancestor that is none of
//!   those three counts for nothing;
//! - Codex opens without asking iff that entry says `"trusted"`, or there is
//!   no entry and the directory is in no project at all.
//!
//! Not read: managed config (`/etc/codex`, MDM) and a cloud bundle, which can
//! also hold `projects` — a trust granted only there refuses here, and
//! `force` launches anyway.

use std::path::{Path, PathBuf};

/// What the refusal says when it is Codex's prompt that would stop a lane
/// (`ops`'s launch-anyway note keys on it: forcing starts Codex AT that prompt).
pub const PROMPT_PHRASE: &str = "it would stop at its folder-trust prompt";

/// Why Codex would not open without asking.
enum Block {
    /// Its config could not be read or parsed: no allowance fixes that.
    Config(String),
    /// Its folder-trust prompt, naming the root it would trust.
    Prompt(String),
}

impl Block {
    fn words(self) -> String {
        match self {
            Block::Config(s) => s,
            Block::Prompt(target) => format!(
                "Codex hasn't been told to trust {target} yet; {PROMPT_PHRASE}. \
                 Allow it for this repo in Settings → Policy → Codex folder trust (`worktrees trust codex`), \
                 or open Codex in that folder once and choose Trust"
            ),
        }
    }
}

/// Which Codex terminal a launch starts, and so whether anything asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    /// `codex …`: the TUI on its own app-server, in-process or the user's
    /// daemon. It checks folder trust at startup.
    Plain,
    /// `codex --remote unix://<sock>` with no `--cd`, the terminal of a lane on
    /// its own app-server (`codexlane`). Never asks.
    Remote,
}

/// `Ok` when the Codex `terminal()` names will open in `cwd` without asking —
/// by its own config, by the user's allowance, or because that terminal never
/// asks. `Err` says why not, as a sentence that ends on what the user must do.
pub fn check(cwd: &Path, terminal: impl FnOnce() -> Terminal) -> Result<(), String> {
    check_with(cwd, &crate::codexmcp::config_path(), terminal, || crate::trust::codex_launch_trust(&cwd.to_string_lossy()))
}

/// `check`, with Codex's config, the terminal and the allowance's verdict
/// given. The terminal, then the verdict, are asked only when Codex's own
/// config would stop at its prompt.
pub fn check_with(
    cwd: &Path,
    config: &Path,
    terminal: impl FnOnce() -> Terminal,
    allowance: impl FnOnce() -> crate::trust::CodexLaunchTrust,
) -> Result<(), String> {
    match decide(cwd, config) {
        Ok(()) => Ok(()),
        // The lane's terminal runs no trust check: nothing would stop it.
        Err(Block::Prompt(_)) if terminal() == Terminal::Remote => Ok(()),
        Err(Block::Prompt(target)) => {
            let t = allowance();
            match t.source {
                "allowance" => Ok(()),
                "unspellable" => Err(t.reason.unwrap_or_default()),
                _ => Err(Block::Prompt(target).words()),
            }
        }
        Err(b) => Err(b.words()),
    }
}

/// Codex's OWN decision from `config`, without the allowance.
pub fn check_in(cwd: &Path, config: &Path) -> Result<(), String> {
    decide(cwd, config).map_err(Block::words)
}

fn decide(cwd: &Path, config: &Path) -> Result<(), Block> {
    let text = match std::fs::read_to_string(config) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(Block::Config(format!("Codex's config {} could not be read ({e}); fix that", config.display()))),
    };
    let cfg: toml::Value = toml::from_str(&text)
        .map_err(|e| Block::Config(format!("Codex's config {} does not parse ({}); fix that", config.display(), e.message())))?;
    let markers: Vec<String> = match cfg.get("project_root_markers").and_then(toml::Value::as_array) {
        Some(list) => list.iter().filter_map(toml::Value::as_str).map(String::from).collect(),
        None => vec![".git".into()],
    };
    let project_root = project_root(cwd, &markers);
    let projectless = project_root.is_none() && self::project_root(cwd, &[".git".into()]).is_none();
    let git_root = git_root(cwd);
    let projects = cfg.get("projects").and_then(toml::Value::as_table);
    let saved = |dir: &Path| {
        keys(dir).into_iter().find_map(|key| {
            let level = projects?.get(&key)?.get("trust_level")?.as_str()?;
            Some((key, level.to_string()))
        })
    };
    let found = saved(cwd)
        .or_else(|| saved(project_root.as_deref().unwrap_or(cwd)))
        .or_else(|| git_root.as_deref().and_then(|r| saved(r)));
    let target = match found {
        Some((_, level)) if level == "trusted" => return Ok(()),
        None if projectless => return Ok(()),
        Some((key, _)) => key,
        // What Codex's prompt names: trusting applies to the repository root.
        None => git_root.as_deref().or(project_root.as_deref()).map_or_else(|| keys(cwd).remove(0), |r| keys(r).remove(0)),
    };
    Err(Block::Prompt(target))
}

/// A directory's lookup keys, as Codex spells them: canonical first, then the
/// literal path when that differs (`normalized_project_trust_keys`).
fn keys(dir: &Path) -> Vec<String> {
    let literal = dir.to_string_lossy().into_owned();
    match std::fs::canonicalize(dir).map(|p| p.to_string_lossy().into_owned()) {
        Ok(canonical) if canonical != literal => vec![canonical, literal],
        _ => vec![literal],
    }
}

/// The nearest ancestor of `cwd` holding one of `markers`; a `.git` directory
/// counts only with a `HEAD` in it (`discover_project_root`).
fn project_root(cwd: &Path, markers: &[String]) -> Option<PathBuf> {
    cwd.ancestors()
        .find(|dir| {
            markers.iter().any(|m| {
                let at = dir.join(m);
                match std::fs::metadata(&at) {
                    Ok(meta) => m != ".git" || !meta.is_dir() || at.join("HEAD").exists(),
                    Err(_) => false,
                }
            })
        })
        .map(Path::to_path_buf)
}

// Codex resolves this through filesystem metadata, not git rev-parse (which
// would accept separate git dirs and malformed worktree links it rejects).
fn metadata_file(path: &Path) -> Option<Vec<u8>> {
    let m = std::fs::symlink_metadata(path).ok()?;
    if !m.is_file() || m.len() > 64 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() <= 64 * 1024).then_some(bytes)
}

fn file_path(base: &Path, bytes: &[u8]) -> Option<PathBuf> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    (!text.is_empty()).then(|| base.join(text))
}

fn gitdir(path: &Path) -> Option<PathBuf> {
    let bytes = metadata_file(path)?;
    file_path(path.parent()?, bytes.trim_ascii().strip_prefix(b"gitdir:")?.trim_ascii())
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// The MAIN repository's root for `cwd` (`resolve_root_git_project_for_trust`):
/// a linked worktree resolves to the checkout that owns its common dir, and
/// only when the worktree's back-link and common dir both prove it.
pub(crate) fn git_root(cwd: &Path) -> Option<PathBuf> {
    let base = if cwd.is_dir() { cwd } else { cwd.parent()? };
    let repo = base.ancestors().find(|p| {
        let dot = p.join(".git");
        dot.exists() && (!dot.is_dir() || dot.join("HEAD").exists())
    })?;
    let dot = repo.join(".git");
    if dot.is_dir() {
        return Some(repo.to_path_buf());
    }
    let dir = gitdir(&dot)?;
    if !std::fs::symlink_metadata(&dir).ok()?.is_dir() {
        return None;
    }
    let canonical = std::fs::canonicalize(&dir).ok()?;
    let worktrees = canonical.parent()?;
    if worktrees.file_name()? != "worktrees" {
        return None;
    }
    let common = worktrees.parent()?;
    let registered = file_path(&canonical, &metadata_file(&canonical.join("gitdir"))?)?;
    let linked_common = file_path(&canonical, &metadata_file(&canonical.join("commondir"))?)?;
    if registered.file_name()? != ".git" || !same(registered.parent()?, repo) || !same(&linked_common, common) {
        return None;
    }
    let main = dir.parent()?.parent()?.parent()?;
    let main_dot = main.join(".git");
    let main_git = if main_dot.is_dir() { main_dot } else { gitdir(&main_dot)? };
    same(&main_git, common).then(|| main.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every case Codex 0.160.1 decides one way, against a scratch repo and a
    /// scratch config — which is read, never written, created or touched.
    #[test]
    fn codex_trust_lookup_follows_codex_and_never_writes() {
        let dir = std::env::temp_dir().join(format!("wt-codex-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cwd = dir.join("repo/subdir");
        std::fs::create_dir_all(&cwd).unwrap();
        let repo = cwd.parent().unwrap();
        std::fs::create_dir(repo.join(".git")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let cfg = dir.join("config.toml");
        let why = check_in(&cwd, &cfg).unwrap_err();
        assert!(why.contains(&*keys(repo)[0]), "the prompt names the repository root: {why}");
        assert!(!cfg.exists(), "a missing config must stay missing");
        let entry = |p: &Path, level: Option<&str>| match level {
            Some(l) => format!("[projects.\"{}\"]\ntrust_level = \"{l}\"\n", p.display()),
            None => format!("[projects.\"{}\"]\n", p.display()),
        };
        for (entries, opens) in [
            (entry(&dir, Some("trusted")), false), // an ancestor that is no root of it
            (entry(repo, Some("trusted")), true),
            (entry(repo, Some("untrusted")), false),
            (entry(repo, Some("Trusted")), false),
            // An entry with no level is no decision: the root's still holds.
            (entry(repo, Some("trusted")) + &entry(&cwd, None), true),
            (entry(repo, Some("trusted")) + &entry(&cwd, Some("untrusted")), false),
            (entry(repo, Some("untrusted")) + &entry(&cwd, Some("trusted")), true),
            ("broken = [".into(), false),
        ] {
            std::fs::write(&cfg, &entries).unwrap();
            let modified = std::fs::metadata(&cfg).unwrap().modified().unwrap();
            assert_eq!(check_in(&cwd, &cfg).is_ok(), opens, "{entries}");
            assert_eq!(std::fs::read_to_string(&cfg).unwrap(), entries);
            assert_eq!(std::fs::metadata(&cfg).unwrap().modified().unwrap(), modified, "never rewrite config");
        }
        // A linked worktree (git's own layout, built by hand): its project
        // root is the worktree, and the MAIN checkout's trust covers it.
        let wt = repo.join(".worktrees/feat");
        let admin = repo.join(".git/worktrees/feat");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        std::fs::write(admin.join("HEAD"), "ref: refs/heads/feat\n").unwrap();
        std::fs::write(admin.join("gitdir"), format!("{}\n", wt.join(".git").display())).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        assert_eq!(git_root(&wt).map(|r| keys(&r).remove(0)), Some(keys(repo).remove(0)));
        std::fs::write(&cfg, entry(repo, Some("trusted"))).unwrap();
        assert!(check_in(&wt, &cfg).is_ok(), "the main checkout's trust covers its worktrees");
        std::fs::write(&cfg, entry(&repo.join(".worktrees"), Some("trusted"))).unwrap();
        assert!(check_in(&wt, &cfg).is_err(), "a trusted parent that is no root counts for nothing");
        // A project root nearer than the repository's decides before it.
        std::fs::write(cwd.join("Cargo.toml"), "").unwrap();
        let markers = "project_root_markers = [\"Cargo.toml\"]\n";
        std::fs::write(&cfg, format!("{markers}{}", entry(&cwd, Some("trusted")) + &entry(repo, Some("untrusted")))).unwrap();
        std::fs::create_dir(cwd.join("src")).unwrap();
        assert!(check_in(&cwd.join("src"), &cfg).is_ok(), "its project root's trust covers it, not the repo's");
        // In no project at all, Codex does not ask.
        let loose = dir.join("loose");
        std::fs::create_dir(&loose).unwrap();
        std::fs::write(&cfg, "").unwrap();
        assert!(check_in(&loose, &cfg).is_ok());
        #[cfg(unix)]
        {
            let alias = dir.join("alias");
            std::os::unix::fs::symlink(&cwd, &alias).unwrap();
            let canonical = std::fs::canonicalize(&cwd).unwrap();
            std::fs::write(&cfg, entry(&alias, Some("trusted")) + &entry(&canonical, Some("untrusted"))).unwrap();
            assert!(check_in(&alias, &cfg).is_err(), "canonical spelling wins before the alias");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The allowance counts as trusted exactly where Codex itself would stop at
    /// its prompt, says how to get past it when it is not allowed, and never
    /// covers a config Codex cannot read.
    #[test]
    fn the_allowance_counts_as_trusted_and_the_refusal_names_the_way() {
        use crate::trust::codex_launch_trust_for as t;
        let dir = std::env::temp_dir().join(format!("wt-codex-allow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("my repo.v2");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let cfg = dir.join("config.toml");
        let root = keys(&repo).remove(0);
        // Not allowed: refused, and the words name the new way and no --force.
        let why = check_with(&repo, &cfg, || Terminal::Plain, || t(Some(&root), false)).unwrap_err();
        assert!(why.contains(PROMPT_PHRASE) && why.contains(&root), "{why}");
        assert!(why.contains("Settings → Policy → Codex folder trust") && why.contains("worktrees trust codex"), "{why}");
        assert!(!why.contains("--force"), "{why}");
        // Allowed: trusted, with no config file at all and nothing created.
        assert_eq!(check_with(&repo, &cfg, || Terminal::Plain, || t(Some(&root), true)), Ok(()));
        assert!(!cfg.exists(), "the allowance must not create Codex's config");
        // Allowed but Codex's config is broken: still refused (no allowance fixes it).
        std::fs::write(&cfg, "broken = [").unwrap();
        let why = check_with(&repo, &cfg, || Terminal::Plain, || t(Some(&root), true)).unwrap_err();
        assert!(why.contains("does not parse"), "{why}");
        // Allowed, unspellable path: refused with the reason, which still says it would stop.
        std::fs::write(&cfg, "").unwrap();
        let why = check_with(&repo, &cfg, || Terminal::Plain, || t(Some("/r\"x"), true)).unwrap_err();
        assert!(why.contains("cannot spell") && why.contains(PROMPT_PHRASE), "{why}");
        // Codex's own trust never asks the allowance at all.
        std::fs::write(&cfg, format!("[projects.\"{root}\"]\ntrust_level = \"trusted\"\n")).unwrap();
        assert_eq!(check_with(&repo, &cfg, || panic!("asked the terminal"), || panic!("asked the allowance")), Ok(()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The false refusal of 2026-12-12 (another registered repo, Codex
    /// 0.177.3): a lane on its own app-server runs `codex --remote` with no
    /// `--cd`, which never shows the folder-trust prompt (fixture
    /// `codex-trust/0.177.3/lane-remote.txt`), yet the launch was refused for
    /// one. The plain terminal still asks there (`plain-linked-worktree.txt`,
    /// `plain-no-commits.txt`), and a config Codex cannot read stops both.
    #[test]
    fn the_lane_terminal_is_never_refused_for_a_prompt_it_never_shows() {
        use crate::trust::codex_launch_trust_for as t;
        let dir = std::env::temp_dir().join(format!("wt-codex-terminal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let cfg = dir.join("config.toml");
        let root = keys(&repo).remove(0);
        // Untrusted, not allowed: the plain terminal would stop at the prompt.
        let why = check_with(&repo, &cfg, || Terminal::Plain, || t(Some(&root), false)).unwrap_err();
        assert!(why.contains(PROMPT_PHRASE), "{why}");
        // The same repo on the lane's terminal: no prompt, so no refusal, and
        // the allowance is never asked (it is not what lets it start).
        assert_eq!(check_with(&repo, &cfg, || Terminal::Remote, || panic!("asked the allowance")), Ok(()));
        assert!(!cfg.exists(), "nothing is written for it");
        // A config Codex cannot parse stops either terminal, and the terminal
        // is not even asked.
        std::fs::write(&cfg, "broken = [").unwrap();
        let why = check_with(&repo, &cfg, || panic!("asked the terminal"), || panic!("asked the allowance")).unwrap_err();
        assert!(why.contains("does not parse"), "{why}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
