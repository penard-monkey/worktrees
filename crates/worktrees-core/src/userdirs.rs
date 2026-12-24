//! The user's four Riverpup folders:
//!
//! - config: `$XDG_CONFIG_HOME/riverpup` (or `~/.config/riverpup`): the
//!   project registry, `config.toml`, workspaces, profiles' declarations,
//!   guidance, planning, skills and sync hubs;
//! - cache: `~/.cache/riverpup`: serve's log, the inbox, the usage probes'
//!   working folders, the plan hook, installer staging and auto-clean's kept
//!   plans;
//! - data: `$XDG_DATA_HOME/worktrees` (or `~/.local/share/worktrees`): each
//!   profile's Claude config folder, the skill store, ideas, workspaces and
//!   the agent guidance files;
//! - state: `$XDG_STATE_HOME/worktrees` (or `~/.local/state/worktrees`): init
//!   hints, pending prompts, lane finishes, slots and the launch lock.
//!
//! The app's own folder (`~/Library/Application Support/<identifier>`) is
//! the api crate's (`hostenv`).
//!
//! Riverpup is Worktrees updated in place (the owner, 2026-12-24), so config
//! and cache are what `…/worktrees` was. [`adopt_legacy`] gives each its new
//! name and leaves a link at the old one ([`crate::dirmove`]), once per
//! process, from the entry points: the CLI's `main` (every command but
//! `--help` and `--version`, probes an older app and the build scripts run
//! under the user's own `HOME`) and the app. Every reader goes through
//! [`config_root`] and [`cache_root`], which decide by what is on disk and
//! change nothing, so a process whose move failed still reads the one folder
//! there is.
//!
//! **Data and state keep Worktrees' name for good.** A profile's
//! `CLAUDE_CONFIG_DIR` is a path under the data folder, and Claude keys that
//! profile's login on the path: under another name every profile would be
//! signed out.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::dirmove::{adopt, Adopted, Keep};

/// The config and cache folders' name.
pub const NAME: &str = "riverpup";

/// Their name before Riverpup, and still the data and state folders'.
pub const LEGACY_NAME: &str = "worktrees";

/// `$XDG_CONFIG_HOME`, or `~/.config`.
pub fn config_base() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(format!("{home}/.config"))
    })
}

/// `~/.cache`. `None` when `$HOME` is unset or not absolute.
pub fn cache_base() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'))?;
    Some(Path::new(&home).join(".cache"))
}

/// `$XDG_DATA_HOME`, or `~/.local/share`.
pub fn data_base() -> PathBuf {
    std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(format!("{home}/.local/share"))
    })
}

/// `$XDG_STATE_HOME`, or `~/.local/state`. `None` when neither it nor
/// `$HOME` is set.
pub fn state_base() -> Option<PathBuf> {
    let base = std::env::var("XDG_STATE_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOME").ok().filter(|s| !s.is_empty()).map(|h| format!("{h}/.local/state")))?;
    Some(PathBuf::from(base))
}

/// The user's data folder.
pub fn data_root() -> PathBuf {
    data_base().join(LEGACY_NAME)
}

/// The user's state folder. `None` when neither `$XDG_STATE_HOME` nor
/// `$HOME` is set.
pub fn state_root() -> Option<PathBuf> {
    state_base().map(|b| b.join(LEGACY_NAME))
}

/// `base/riverpup`, or `base/worktrees` while that is the one there is
/// ([`crate::dirmove::pick`]).
pub fn pick(base: &Path) -> PathBuf {
    crate::dirmove::pick(&base.join(LEGACY_NAME), &base.join(NAME))
}

/// The user's config folder.
pub fn config_root() -> PathBuf {
    pick(&config_base())
}

/// The user's cache folder. `None` when `$HOME` is unset or not absolute.
pub fn cache_root() -> Option<PathBuf> {
    cache_base().map(|b| pick(&b))
}

/// What `doctor` says about a folder still real under its old name at `base`,
/// because the move has not happened. `None` once it is a link, or gone.
pub fn leftover_in(base: &Path) -> Option<String> {
    let (old, new) = (base.join(LEGACY_NAME), base.join(NAME));
    if !std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let next = match crate::dirmove::may_move_here() {
        Ok(()) => "The next command tries again; if this stays, check that its parent folder is writable",
        Err(why) => why,
    };
    Some(format!("{} has not moved to {}. {} is in use and nothing is lost. {next}", old.display(), new.display(), pick(base).display()))
}

/// What the person should know about folders that both held their data
/// ([`crate::dirmove::notes`]), for the config and cache folders.
pub fn notes() -> Vec<String> {
    [Some(config_base()), cache_base()].into_iter().flatten().flat_map(|b| crate::dirmove::notes(&b.join(LEGACY_NAME), &b.join(NAME))).collect()
}

/// What `doctor` says about a data or state folder under Riverpup's name: a
/// test build of 1.0, for a while a program of its own, wrote there and
/// nothing reads it.
fn unread_in(base: &Path) -> Option<String> {
    let (old, new) = (base.join(LEGACY_NAME), base.join(NAME));
    new.is_dir().then(|| format!("{} is from a test build of Riverpup and is not read: {} is in use", new.display(), old.display()))
}

/// [`leftover_in`] and [`notes`] for the config and cache folders, and
/// [`unread_in`] for the data and state ones.
pub fn leftovers() -> Vec<String> {
    let moving = [Some(config_base()), cache_base()].into_iter().flatten().filter_map(|b| leftover_in(&b));
    let kept = [Some(data_base()), state_base()].into_iter().flatten().filter_map(|b| unread_in(&b));
    moving.chain(notes()).chain(kept).collect()
}

/// One line for a log about a folder this process moved, or could not.
pub struct Moved {
    /// `info` for a clean move, `error` for a failed one, `warn` otherwise.
    pub level: &'static str,
    pub line: String,
}

static ADOPTED: OnceLock<Vec<Moved>> = OnceLock::new();

/// Give the config and cache folders their new names, leaving links at the
/// old ones, once per process; later calls return the first call's lines, so
/// an entry point can log them once its log is up.
pub fn adopt_legacy() -> &'static [Moved] {
    ADOPTED.get_or_init(|| {
        let bases = [Some(("config", config_base())), cache_base().map(|b| ("cache", b))];
        let mut out = Vec::new();
        for (what, base) in bases.into_iter().flatten() {
            let (old, new) = (base.join(LEGACY_NAME), base.join(NAME));
            let got: Adopted = adopt(&old, &new, Keep::Each);
            if let Some(line) = got.line(&old, &new) {
                out.push(Moved { level: got.level(), line: format!("{what} dir: {line}") });
            }
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp() -> Tmp {
        let d = std::env::temp_dir().join(format!("wt-userdirs-{}-{}", std::process::id(), crate::fsx::random_u64()));
        std::fs::create_dir_all(&d).unwrap();
        Tmp(std::fs::canonicalize(&d).unwrap())
    }

    /// Claude keys a profile's login on this path (the module doc).
    #[test]
    fn data_and_state_keep_the_name_logins_are_kept_under() {
        assert_eq!(data_root().file_name().unwrap(), "worktrees");
        if let Some(s) = state_root() {
            assert_eq!(s.file_name().unwrap(), "worktrees");
        }
    }

    #[test]
    fn doctor_names_an_old_folder_only_while_it_is_a_real_one() {
        let t = tmp();
        let (old, new) = (t.0.join(LEGACY_NAME), t.0.join(NAME));
        assert_eq!(leftover_in(&t.0), None, "a fresh install");
        std::fs::create_dir(&old).unwrap();
        let alone = leftover_in(&t.0).expect("not moved yet");
        assert!(alone.contains("has not moved") && alone.contains("nothing is lost"), "{alone}");
        assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Moved { link: true, .. }));
        assert_eq!(leftover_in(&t.0), None, "moved and linked: nothing to say");
        let t = tmp();
        let (old, new) = (t.0.join(LEGACY_NAME), t.0.join(NAME));
        std::fs::create_dir(&old).unwrap();
        std::fs::create_dir(&new).unwrap();
        let both = leftover_in(&t.0).expect("both are folders");
        assert!(both.contains(&format!("{} is in use", old.display())), "the pick, not a guess: {both}");
    }

    #[test]
    fn a_test_builds_data_folder_is_named_as_unread() {
        let t = tmp();
        std::fs::create_dir(t.0.join(LEGACY_NAME)).unwrap();
        assert_eq!(unread_in(&t.0), None);
        std::fs::create_dir(t.0.join(NAME)).unwrap();
        assert!(unread_in(&t.0).unwrap().contains("is not read"));
    }
}
