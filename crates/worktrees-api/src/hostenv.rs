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
/// `riverpup serve` has to agree on it to share that directory.
///
/// The one definition on the Rust side; tauri.conf.json's `identifier` is the
/// bundler's, and a test holds the two equal. Settled by the owner on
/// 2026-12-24 (D1); after 1.0.0 ships, changing it costs users a migration.
/// It must not end in `.app`: macOS Finder draws a folder with that ending
/// (this config dir, the log dir) as an application.
pub const APP_IDENT: &str = "com.riverpup.desktop";

/// The identifier every release before Riverpup's carried. Its config dir is
/// moved to [`APP_IDENT`]'s and linked to it on the first start
/// ([`adopt_legacy_config_dir`]); a build still running as it (one gone back
/// to, or an old serve) reaches the moved files through that link.
pub const LEGACY_APP_IDENT: &str = "net.casadelvalle.worktrees";

/// Where the desktop app keeps `ui-state.json`, `projects.json` and now
/// `serve.json`: what Tauri's `app_config_dir()` answers, computed without
/// Tauri. Tauri is `dirs::config_dir().join(identifier)`, which is
/// `~/Library/Application Support/<id>` on macOS and `$XDG_CONFIG_HOME/<id>`
/// (falling back to `~/.config/<id>`) on Linux; an empty or relative
/// `XDG_CONFIG_HOME` is ignored the way `dirs` ignores it. The dir of the
/// identifier before Riverpup's is the answer while that is the one there is:
/// nothing has moved it yet, or the move failed.
pub fn default_config_dir() -> PathBuf {
    let base = config_dir_base();
    worktrees_core::dirmove::pick(&base.join(LEGACY_APP_IDENT), &base.join(APP_IDENT))
}

/// Where app config dirs live: what `dirs::config_dir()` answers.
fn config_dir_base() -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        return home.join("Library/Application Support");
    }
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    xdg.unwrap_or_else(|| home.join(".config"))
}

/// Move the config dir of the identifier before Riverpup's to [`APP_IDENT`]'s
/// and link the old path to it (`dirmove`), when `dir` is the real app's under
/// either name. A sandbox's or a test's config dir has another name and is
/// never touched. Returns the dir to use, which is `dir` unless the real app's
/// has just moved or could not. Called by each entry point that owns the dir
/// before its first read (the app shim, `serve`, its console clients,
/// `remote`), never by a library function a test reaches. What it did is
/// logged once.
///
/// With both dirs there, the one that holds the person's data is used, whole,
/// and the other set aside ([`folder_notes`] says so when it held data too).
///
/// Everything in the dir goes with it: settings, `serve.json` and its lock,
/// the server identity a paired device pins, `devices.json`, the passkeys, web
/// access and Remote MCP files, the audit log with its chain,
/// `remote-hosts.json` and its keys, the dock's scrollback.
pub fn adopt_legacy_config_dir(dir: &Path) -> PathBuf {
    let (Some(name), Some(parent)) = (dir.file_name(), dir.parent()) else {
        return dir.to_path_buf();
    };
    if name != APP_IDENT && name != LEGACY_APP_IDENT {
        return dir.to_path_buf();
    }
    let (legacy, new) = (parent.join(LEGACY_APP_IDENT), parent.join(APP_IDENT));
    let got = worktrees_core::dirmove::adopt(&legacy, &new, worktrees_core::dirmove::Keep::Together);
    if let Some(line) = got.line(&legacy, &new) {
        applog(got.level(), &format!("config dir: {line}"));
    }
    worktrees_core::dirmove::pick(&legacy, &new)
}

/// What the person should know about their folders: two that both held their
/// data, of which one is in use (`dirmove::notes`). For the app's own dir only
/// when `dir` is it, so a sandbox says nothing about the real one.
pub fn folder_notes(dir: &Path) -> Vec<String> {
    let mut out = worktrees_core::userdirs::notes();
    if let (Some(name), Some(parent)) = (dir.file_name(), dir.parent()) {
        if name == APP_IDENT || name == LEGACY_APP_IDENT {
            out.extend(worktrees_core::dirmove::notes(&parent.join(LEGACY_APP_IDENT), &parent.join(APP_IDENT)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_real_apps_config_dir_takes_over_the_old_one() {
        let base = std::env::temp_dir().join(format!("wt-hostenv-adopt-{}-{}", std::process::id(), worktrees_core::fsx::random_u64()));
        std::fs::create_dir_all(&base).unwrap();
        let support = std::fs::canonicalize(&base).unwrap();
        let (old, new) = (support.join(LEGACY_APP_IDENT), support.join(APP_IDENT));
        std::fs::create_dir_all(old.join("term-history")).unwrap();
        std::fs::write(old.join("devices.json"), "{\"devices\":[]}").unwrap();
        // A sandbox's dir is another name: nothing moves, even beside an old one.
        let sbx = support.join(format!("{APP_IDENT}.sbx"));
        std::fs::create_dir_all(support.join(format!("{LEGACY_APP_IDENT}.sbx"))).unwrap();
        assert_eq!(adopt_legacy_config_dir(&sbx), sbx);
        assert!(support.join(format!("{LEGACY_APP_IDENT}.sbx")).is_dir() && !sbx.exists());
        // The real app's takes the old one, named either way, and the old name
        // leads to it.
        assert_eq!(adopt_legacy_config_dir(&old), new);
        assert_eq!(std::fs::read_to_string(new.join("devices.json")).unwrap(), "{\"devices\":[]}");
        assert!(new.join("term-history").is_dir());
        assert_eq!(std::fs::read_link(&old).unwrap(), PathBuf::from(APP_IDENT));
        assert_eq!(adopt_legacy_config_dir(&new), new);
        let _ = std::fs::remove_dir_all(&support);
    }

    #[test]
    fn a_folder_set_aside_with_data_is_named_for_the_real_app_alone() {
        let base = std::env::temp_dir().join(format!("wt-hostenv-notes-{}-{}", std::process::id(), worktrees_core::fsx::random_u64()));
        for (d, text) in [(LEGACY_APP_IDENT, "{\"theme\":\"nord\"}"), (APP_IDENT, "{\"theme\":\"dark\"}")] {
            std::fs::create_dir_all(base.join(d)).unwrap();
            std::fs::write(base.join(d).join("ui-state.json"), text).unwrap();
        }
        let base = std::fs::canonicalize(&base).unwrap();
        let ours = |d: &Path| folder_notes(d).into_iter().filter(|n| n.contains(&*base.to_string_lossy())).count();
        let dir = adopt_legacy_config_dir(&base.join(APP_IDENT));
        assert_eq!(dir, base.join(APP_IDENT));
        assert_eq!(ours(&dir), 1);
        assert_eq!(ours(&base.join(format!("{APP_IDENT}.sbx"))), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The bundler names the app's config dir from tauri.conf.json; serve and
    /// the CLI name it from `APP_IDENT`. They must be the same directory.
    #[test]
    fn the_bundle_identifier_is_app_ident() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../../app/src-tauri/tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"].as_str(), Some(APP_IDENT));
    }
}
