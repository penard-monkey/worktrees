//! The user's four Riverpup folders:
//!
//! - config: `$XDG_CONFIG_HOME/riverpup` (or `~/.config/riverpup`): the
//!   project registry, `config.toml`, workspaces, profiles' declarations,
//!   guidance, planning, skills and sync hubs;
//! - cache: `~/.cache/riverpup`: serve's log, the inbox, the usage probes'
//!   working folders, the plan hook, installer staging and auto-clean's kept
//!   plans;
//! - data: `$XDG_DATA_HOME/riverpup` (or `~/.local/share/riverpup`): each
//!   profile's Claude config folder, the skill store, ideas, workspaces and
//!   the agent guidance files;
//! - state: `$XDG_STATE_HOME/riverpup` (or `~/.local/state/riverpup`): init
//!   hints, pending prompts, lane finishes, slots and the launch lock.
//!
//! The app's own folder (`~/Library/Application Support/<identifier>`) is
//! the api crate's (`hostenv`).
//!
//! Riverpup is a program of its own, not a newer Worktrees: it starts in
//! these folders and never reads, moves or links Worktrees' (`…/worktrees`).
//! Only `riverpup migrate` reads those, and it copies
//! ([`worktrees_install`] names where they are;
//! proposals/riverpup-standalone.md).

use std::path::{Path, PathBuf};

/// The folders' name.
pub const NAME: &str = "riverpup";

/// Worktrees' name for the same folders. Read only by `riverpup migrate`;
/// `doctor` only asks whether one is there.
pub const WORKTREES_NAME: &str = "worktrees";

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
    data_base().join(NAME)
}

/// The user's state folder. `None` when neither `$XDG_STATE_HOME` nor
/// `$HOME` is set.
pub fn state_root() -> Option<PathBuf> {
    state_base().map(|b| b.join(NAME))
}

/// The user's config folder.
pub fn config_root() -> PathBuf {
    config_base().join(NAME)
}

/// The user's cache folder. `None` when `$HOME` is unset or not absolute.
pub fn cache_root() -> Option<PathBuf> {
    cache_base().map(|b| b.join(NAME))
}

/// Worktrees' config folder, when there is one: a Worktrees install on this
/// account. Asked by `doctor` (whether it is there) and read by `riverpup
/// migrate`; nothing else looks.
pub fn worktrees_install() -> Option<PathBuf> {
    let dir = config_base().join(WORKTREES_NAME);
    std::fs::symlink_metadata(&dir).is_ok().then_some(dir)
}

/// The record `riverpup migrate --apply` keeps in the config folder: what it
/// copied, with each file's hash, so a second run can tell Worktrees' newer
/// copy from a change made in Riverpup since.
pub const MIGRATION_RECORD: &str = "migrated-from-worktrees.json";

/// Whether `riverpup migrate --apply` has run on this account.
pub fn migrated() -> bool {
    config_root().join(MIGRATION_RECORD).is_file()
}

/// What `doctor` says about a Worktrees install on this account, or `None`.
/// `migrated` is whether `riverpup migrate --apply` has run here.
pub fn worktrees_install_line(migrated: bool) -> Option<String> {
    let dir = worktrees_install()?;
    let d = dir.display();
    Some(if migrated {
        format!("a Worktrees install is still here ({d}). Riverpup does not use it. `riverpup migrate` lists what to delete once you no longer need Worktrees")
    } else {
        format!("a Worktrees install is here ({d}). Riverpup does not use it: `riverpup migrate` shows what it would copy into Riverpup, and `riverpup migrate --apply` copies it")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_are_riverpups_and_worktrees_is_only_named() {
        assert_eq!(config_root().file_name().unwrap(), NAME);
        if let Some(c) = cache_root() {
            assert_eq!(c.file_name().unwrap(), NAME);
        }
        assert_ne!(NAME, WORKTREES_NAME);
    }
}
