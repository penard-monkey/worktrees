//! The user's two Riverpup folders and their names before Riverpup:
//!
//! - config: `$XDG_CONFIG_HOME/riverpup` (or `~/.config/riverpup`), which was
//!   `…/worktrees`: the project registry, `config.toml`, workspaces, profiles'
//!   declarations, guidance, planning, skills and sync hubs;
//! - cache: `~/.cache/riverpup`, which was `~/.cache/worktrees`: serve's log,
//!   the inbox, the usage probes' working folders, the plan hook, installer
//!   staging and auto-clean's kept plans.
//!
//! The data dir (`$XDG_DATA_HOME/worktrees`) and the state dir
//! (`$XDG_STATE_HOME/worktrees`) keep their names: a profile's
//! `CLAUDE_CONFIG_DIR` under the data dir is that profile's identity, and
//! nothing a person reads names either (proposals/riverpup-internal-rename.md,
//! D6).
//!
//! [`adopt_legacy`] moves each old folder to its new name and leaves a link
//! behind ([`crate::dirmove`]), once per process, from the entry points: the
//! CLI's `main` (every command but `--help` and `--version`, which are probes
//! an older app and the build scripts run under the user's own `HOME`) and the
//! app. Every reader goes through [`config_root`] and [`cache_root`], which
//! decide by what is on disk and change nothing, so a process that moved
//! nothing, or whose move failed, still reads the one folder there is.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::dirmove::{adopt, Adopted};

/// The folders' name.
pub const NAME: &str = "riverpup";

/// Their name before Riverpup.
pub const LEGACY_NAME: &str = "worktrees";

/// `$XDG_CONFIG_HOME`, or `~/.config`.
fn config_base() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(format!("{home}/.config"))
    })
}

/// `~/.cache`. `None` when `$HOME` is unset or not absolute.
fn cache_base() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'))?;
    Some(Path::new(&home).join(".cache"))
}

/// Which of `base/riverpup` and `base/worktrees` to use, by what is there:
/// the new one when it exists; else the old one when it leads somewhere (a
/// process that has moved nothing yet, or a move that failed); else the new
/// one, which the first write makes.
pub fn pick(base: &Path) -> PathBuf {
    let new = base.join(NAME);
    if new.exists() {
        return new;
    }
    let old = base.join(LEGACY_NAME);
    if old.exists() {
        old
    } else {
        new
    }
}

/// The user's config folder.
pub fn config_root() -> PathBuf {
    pick(&config_base())
}

/// The user's cache folder. `None` when `$HOME` is unset or not absolute.
pub fn cache_root() -> Option<PathBuf> {
    cache_base().map(|b| pick(&b))
}

/// What `doctor` says about an old folder still standing as a real folder at
/// `base`: beside the new one (which is the one in use), or alone because the
/// move did not happen. `None` once it is a link, or gone.
pub fn leftover_in(base: &Path) -> Option<String> {
    let (old, new) = (base.join(LEGACY_NAME), base.join(NAME));
    let real_dir = std::fs::symlink_metadata(&old).map(|m| m.is_dir()).unwrap_or(false);
    if !real_dir {
        return None;
    }
    let (o, n) = (old.display(), new.display());
    Some(if new.exists() {
        format!("{o} and {n} both exist: {n} is in use and {o} is not read. Move what you need from it, then remove it")
    } else {
        format!("{o} has not moved to {n}, so it is still the one in use. Check that its parent folder is writable; the next command tries again")
    })
}

/// [`leftover_in`] for the config and cache folders.
pub fn leftovers() -> Vec<String> {
    [Some(config_base()), cache_base()].into_iter().flatten().filter_map(|b| leftover_in(&b)).collect()
}

/// One line for a log about a folder this process moved, or found unmovable.
pub struct Moved {
    /// `info` for a clean move, `error` for a failed one, `warn` otherwise.
    pub level: &'static str,
    pub line: String,
    /// The folder moved in this process: said once, where a failure or two
    /// folders found side by side come back on every run.
    pub moved: bool,
}

static ADOPTED: OnceLock<Vec<Moved>> = OnceLock::new();

/// Move the config and cache folders to their new names, leaving links at
/// the old ones, once per process; later calls return the first call's
/// lines, so an entry point can log them once its log is up.
pub fn adopt_legacy() -> &'static [Moved] {
    ADOPTED.get_or_init(|| {
        let mut out = Vec::new();
        let bases = [Some(("config", config_base())), cache_base().map(|b| ("cache", b))];
        for (what, base) in bases.into_iter().flatten() {
            let (old, new) = (base.join(LEGACY_NAME), base.join(NAME));
            let got = adopt(&old, &new);
            if let Some(line) = got.line(&old, &new) {
                let level = match got {
                    Adopted::Moved { link: true, .. } => "info",
                    Adopted::Failed(_) => "error",
                    _ => "warn",
                };
                out.push(Moved { level, line: format!("{what} dir: {line}"), moved: matches!(got, Adopted::Moved { .. }) });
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

    #[test]
    fn doctor_names_an_old_folder_only_while_it_is_a_real_one() {
        let t = tmp();
        let (old, new) = (t.0.join(LEGACY_NAME), t.0.join(NAME));
        assert_eq!(leftover_in(&t.0), None, "a fresh install");
        std::fs::create_dir(&old).unwrap();
        let alone = leftover_in(&t.0).expect("not moved yet");
        assert!(alone.contains("has not moved") && alone.contains("still the one in use"), "{alone}");
        assert!(matches!(adopt(&old, &new), Adopted::Moved { link: true, .. }));
        assert_eq!(leftover_in(&t.0), None, "moved and linked: nothing to say");
        std::fs::remove_file(&old).unwrap();
        std::fs::create_dir(&old).unwrap();
        let both = leftover_in(&t.0).expect("both are folders");
        assert!(both.contains("both exist") && both.contains("is not read"), "{both}");
    }

    #[test]
    fn the_new_folder_wins_and_the_old_one_is_read_until_it_is_moved() {
        let t = tmp();
        let (old, new) = (t.0.join(LEGACY_NAME), t.0.join(NAME));
        assert_eq!(pick(&t.0), new, "neither: the new one, which the first write makes");
        std::fs::create_dir(&old).unwrap();
        assert_eq!(pick(&t.0), old, "only the old one: an install nothing has moved yet");
        assert!(matches!(adopt(&old, &new), Adopted::Moved { link: true, .. }));
        assert_eq!(pick(&t.0), new, "moved, with the old name a link to it");
        std::fs::remove_dir(&new).unwrap();
        assert_eq!(pick(&t.0), new, "a link that leads nowhere is not a folder to read");
        std::fs::remove_file(&old).unwrap();
        std::fs::create_dir(&old).unwrap();
        std::fs::create_dir(&new).unwrap();
        assert_eq!(pick(&t.0), new, "both real: the new one, as adopt says");
    }
}
