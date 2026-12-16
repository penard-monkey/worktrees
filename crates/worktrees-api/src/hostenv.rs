//! The process environment a GUI or launchd-started program does not inherit.
//!
//! Not window-local, despite the names: these fix the PROCESS's `PATH` and
//! locale, and `worktrees serve` started by launchd needs both for exactly
//! the reason the app does — no homebrew on the inherited `PATH` means no
//! tmux, and every place this program manages lives in one.

use std::path::{Path, PathBuf};

use worktrees_core::proc::run_deadline;

use crate::log::log as applog;

/// GUI-launched apps inherit launchd's bare PATH (/usr/bin:/bin:…) — no
/// homebrew, no ~/.local/bin — so the engine's tmux/git shell-outs fail even
/// though they work in every terminal (tmux is homebrew-installed: every place
/// looks dead and Enter errors). Resolve the user's real PATH from their login
/// shell once at startup (marker-wrapped so chatty profiles can't corrupt it;
/// deadline-guarded so a hung profile can't block launch).
///
/// The usual install dirs are ALWAYS appended, not just when the probe fails:
/// a login shell whose profile never runs `brew shellenv` reports a PATH with no
/// /opt/homebrew/bin in it, and a brew-installed tmux would stay invisible even
/// though the probe "worked". Order is shell PATH → standard dirs → the original
/// PATH as a safety net, so the user's own resolution still wins; duplicate
/// entries are harmless.
///
/// Re-entrant on purpose: `tmux_check(refresh = true)` calls it again to pick up
/// a tmux installed after launch.
pub fn fixup_gui_path() {
    let current = std::env::var("PATH").unwrap_or_default();
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    // Through childenv, as every spawn: under an AppImage the login shell
    // would otherwise run the user's profile with the AppDir's libraries,
    // and hand the AppDir's paths straight back in the PATH this reads.
    let mut cmd = worktrees_core::childenv::command(&shell);
    cmd.args(["-lc", r#"printf '\n__WTPATH__%s' "$PATH""#]);
    let from_shell = run_deadline(cmd, 5)
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .rsplit("__WTPATH__")
                .next()
                .map(|p| p.trim().to_string())
        })
        .filter(|p| !p.is_empty());
    let home = std::env::var("HOME").unwrap_or_default();
    let std_dirs = format!("{home}/.local/bin:{home}/bin:/opt/homebrew/bin:/usr/local/bin");
    // dups harmless; `current` kept as the final safety net
    let path = match from_shell {
        Some(p) => format!("{p}:{std_dirs}:{current}"),
        None => format!("{std_dirs}:{current}"),
    };
    std::env::set_var("PATH", path);
    // The Codex VS Code extension bundles a usable CLI but does not always
    // put it on the GUI app's PATH. Its parent directory also lets the tmux
    // launch use the same `codex` command that MCP setup resolves below.
    if worktrees_core::profile::bin_on_path("codex").is_none() {
        if let Some(dir) = worktrees_core::profile::codex_bin().and_then(|p| p.parent().map(Path::to_path_buf)) {
            let current = std::env::var("PATH").unwrap_or_default();
            std::env::set_var("PATH", format!("{}:{current}", dir.display()));
        }
    }
}

/// Is tmux reachable right now? `refresh = true` re-resolves the GUI PATH first,
/// so a tmux installed AFTER the app launched is picked up without a restart
/// (startup resolves PATH exactly once). Async is not optional here: the
/// login-shell probe inside `fixup_gui_path` is deadline-guarded at 5s, and a
/// sync handler would spend all of it frozen on the main thread.
pub fn tmux_check(refresh: bool) -> Result<bool, String> {
    if !refresh {
        return Ok(worktrees_core::tmux::have_tmux());
    }
    let before = worktrees_core::tmux::have_tmux();
    fixup_gui_path();
    let after = worktrees_core::tmux::have_tmux();
    if after && !before {
        applog(
            "info",
            &format!("tmux_check: tmux found after PATH refresh; PATH={}", std::env::var("PATH").unwrap_or_default()),
        );
    }
    Ok(after)
}

/// Same launchd-bare-env problem as PATH, but for locale: GUI-launched apps
/// have no LC_ALL/LC_CTYPE/LANG, so everything we spawn (tmux server via the
/// engine's shell-outs, shells inside sessions) runs locale-less. The embedded
/// tmux client is already covered by `-u` in term_open; this covers the server
/// side when this app is the first tmux invocation.
pub fn fixup_gui_locale() {
    let has_utf8 = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .any(|v| v.to_uppercase().contains("UTF-8") || v.to_uppercase().contains("UTF8"));
    if !has_utf8 {
        std::env::set_var("LANG", "en_US.UTF-8");
    }
}

/// The identifier a `tauri build` bundle carries, and what the CLI assumes
/// when nothing has said otherwise. The app's config dir is named by it, so
/// `worktrees serve` has to agree on it to share that directory.
pub const APP_IDENT: &str = "net.casadelvalle.riverpup";

/// The identifier every release before Riverpup's carried. Its config dir is
/// moved to [`APP_IDENT`]'s and linked to it on the first start
/// ([`adopt_legacy_config_dir`]); a build still running as it (a downgrade, or
/// an old serve) reaches the moved files through that link.
pub const LEGACY_APP_IDENT: &str = "net.casadelvalle.worktrees";

/// Where the desktop app keeps `ui-state.json`, `projects.json` and now
/// `serve.json`: what Tauri's `app_config_dir()` answers, computed without
/// Tauri. Tauri is `dirs::config_dir().join(identifier)`, which is
/// `~/Library/Application Support/<id>` on macOS and `$XDG_CONFIG_HOME/<id>`
/// (falling back to `~/.config/<id>`) on Linux; an empty or relative
/// `XDG_CONFIG_HOME` is ignored the way `dirs` ignores it.
pub fn default_config_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        return home.join("Library/Application Support").join(APP_IDENT);
    }
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    xdg.unwrap_or_else(|| home.join(".config")).join(APP_IDENT)
}

/// Move the config dir of the identifier before Riverpup's to `dir` and link
/// the old path to it (`dirmove`), when `dir` is the real app's: the one
/// named [`APP_IDENT`]. A sandbox's or a test's config dir has another name
/// and is never touched. Called by each entry point that owns the dir before
/// its first read (the app shim, `serve`, `remote`), never by a library
/// function a test reaches. What it did is logged once.
///
/// Everything in the dir goes with it: settings, `serve.json` and its lock,
/// the server identity a paired device pins, `devices.json`, the audit log
/// with its chain, `remote-hosts.json` and its keys, the dock's scrollback.
pub fn adopt_legacy_config_dir(dir: &Path) -> worktrees_core::dirmove::Adopted {
    use worktrees_core::dirmove::{adopt, Adopted};
    let (Some(name), Some(parent)) = (dir.file_name(), dir.parent()) else {
        return Adopted::Nothing;
    };
    if name != APP_IDENT {
        return Adopted::Nothing;
    }
    let legacy = parent.join(LEGACY_APP_IDENT);
    let got = adopt(&legacy, dir);
    if let Some(line) = got.line(&legacy, dir) {
        let level = match got {
            Adopted::Moved { link: true, .. } => "info",
            Adopted::Failed(_) => "error",
            _ => "warn",
        };
        applog(level, &format!("config dir: {line}"));
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;
    use worktrees_core::dirmove::Adopted;

    #[test]
    fn only_the_real_apps_config_dir_takes_over_the_old_one() {
        let base = std::env::temp_dir().join(format!("wt-hostenv-adopt-{}-{}", std::process::id(), worktrees_core::fsx::random_u64()));
        let support = std::fs::canonicalize({
            std::fs::create_dir_all(&base).unwrap();
            &base
        })
        .unwrap();
        let old = support.join(LEGACY_APP_IDENT);
        std::fs::create_dir_all(old.join("term-history")).unwrap();
        std::fs::write(old.join("devices.json"), "{\"devices\":[]}").unwrap();
        // A sandbox's dir is another name: nothing moves, even beside an old one.
        std::fs::create_dir_all(support.join(format!("{LEGACY_APP_IDENT}.sbx"))).unwrap();
        assert_eq!(adopt_legacy_config_dir(&support.join(format!("{APP_IDENT}.sbx"))), Adopted::Nothing);
        assert!(support.join(format!("{LEGACY_APP_IDENT}.sbx")).is_dir());
        // The real app's dir takes the old one, and the old name leads to it.
        let new = support.join(APP_IDENT);
        assert_eq!(adopt_legacy_config_dir(&new), Adopted::Moved { link: true, note: None });
        assert_eq!(std::fs::read_to_string(new.join("devices.json")).unwrap(), "{\"devices\":[]}");
        assert!(new.join("term-history").is_dir());
        assert_eq!(std::fs::read_link(&old).unwrap(), PathBuf::from(APP_IDENT));
        assert_eq!(adopt_legacy_config_dir(&new), Adopted::AlreadyLinked);
        let _ = std::fs::remove_dir_all(&support);
    }
}
