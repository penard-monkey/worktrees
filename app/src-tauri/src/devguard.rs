// A build that is not an installed release must never act as the real app.
//
// 2026-12-03: a stale debug build (`target/debug/app`, opened from Finder, so
// macOS ran it in Terminal) started with the real identifier and no `$TMUX` or
// `TMUX_TMPDIR`, so it used the DEFAULT tmux server, the user's own. Its window
// looked like a stray sandbox; closing its sessions closed every lane's real
// session and tmux shut down. Nothing in the app told the two apart.
//
// So, before anything can reach an engine or tmux (`run()` decides here, before
// the Builder exists; the engine is only ever found or started later, by the
// page's `engine_connect`), a process decides what it is:
//
//   - an installed release bundle: it runs, as always, with no marker;
//   - any other build that is ISOLATED (its own identifier AND its own tmux
//     server): it runs, with a DEV marker in its windows;
//   - any other build that would be the real app (the real identifier, or the
//     default tmux server): it refuses, in a native dialog and a log line,
//     unless `ALLOW_REAL` is set to 1, which runs it with the marker saying so.
//
// "Installed release bundle" is decided from what the process can SEE, never
// from `debug_assertions` alone: an unbundled `target/release/app` carries the
// same hazard as a debug one.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// The one override: a developer who means to run an unbundled build as the
/// real app (the real identifier, the default tmux server) sets this to `1`.
/// It is logged at startup and named in the window's DEV marker.
pub const ALLOW_REAL: &str = "WORKTREES_DEV_ALLOW_REAL";

/// What the process can see about itself, gathered once by `Facts::current`.
#[derive(Debug, Clone)]
pub struct Facts {
    /// `current_exe()`.
    pub exe: PathBuf,
    /// `$APPDIR`, which an AppImage's AppRun sets for the app process.
    pub appdir: Option<PathBuf>,
    /// `cfg!(debug_assertions)`: a debug build is never a release, wherever it is.
    pub debug: bool,
    /// The identifier this process runs as (the live config's).
    pub ident: String,
    /// The tmux server every tmux call from this process (and the serve it
    /// starts, which inherits its environment) would reach.
    pub tmux_socket: PathBuf,
    /// The default server's socket for this user: `/tmp/tmux-<uid>/default`.
    pub default_socket: PathBuf,
    /// `ALLOW_REAL` is `1`.
    pub allow_real: bool,
}

impl Facts {
    pub fn current(ident: &str) -> Facts {
        let uid = unsafe { libc::getuid() };
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
        Facts {
            exe: std::env::current_exe().unwrap_or_default(),
            appdir: env("APPDIR").map(PathBuf::from),
            debug: cfg!(debug_assertions),
            ident: ident.to_string(),
            tmux_socket: tmux_socket(env("TMUX").as_deref(), env("TMUX_TMPDIR").as_deref(), uid),
            default_socket: tmux_socket(None, None, uid),
            allow_real: std::env::var(ALLOW_REAL).is_ok_and(|v| v == "1"),
        }
    }
}

/// The socket tmux itself picks with no `-L`/`-S`: the one `$TMUX` names when
/// it is set (its first comma field), else `${TMUX_TMPDIR:-/tmp}/tmux-<uid>/default`.
pub fn tmux_socket(tmux: Option<&std::ffi::OsStr>, tmpdir: Option<&std::ffi::OsStr>, uid: u32) -> PathBuf {
    if let Some(t) = tmux.and_then(|t| t.to_str()).and_then(|t| t.split(',').next()).filter(|s| !s.is_empty()) {
        return PathBuf::from(t);
    }
    let dir = tmpdir.map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    dir.join(format!("tmux-{uid}")).join("default")
}

/// macOS's `/tmp` is a link to `/private/tmp`, and tmux reports the resolved
/// path, so the two spellings name one socket. Resolve what exists; compare the
/// rest as written, with that one link folded.
fn same_socket(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| -> PathBuf {
        let p = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        match p.strip_prefix("/private/tmp") {
            Ok(rest) => Path::new("/tmp").join(rest),
            Err(_) => p,
        }
    };
    norm(a) == norm(b)
}

/// True when `exe` is the app inside an installed bundle:
/// - macOS: `<x>.app/Contents/MacOS/<exe>` (the updater's relaunch spawns that
///   same path directly);
/// - Linux: the .deb's `/usr/bin/worktrees-app`, or an AppImage's
///   `$APPDIR/usr/bin/worktrees-app`.
///
/// Where, not how it was built, except that a debug build never counts.
pub fn is_installed_bundle(exe: &Path, appdir: Option<&Path>, debug: bool) -> bool {
    if debug {
        return false;
    }
    let up = |n: usize| exe.ancestors().nth(n);
    let name = |n: usize| up(n).and_then(Path::file_name).and_then(|s| s.to_str());
    if cfg!(target_os = "macos") {
        name(1) == Some("MacOS")
            && name(2) == Some("Contents")
            && up(3).and_then(Path::extension).is_some_and(|e| e == "app")
    } else {
        exe == Path::new("/usr/bin/worktrees-app")
            || appdir.is_some_and(|d| d.is_absolute() && exe == d.join("usr/bin/worktrees-app"))
    }
}

/// What the window's DEV marker shows. `None` from `decide` for a release.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Marker {
    pub version: String,
    pub ident: String,
    pub tmux: String,
    /// Run as the real app on purpose (`ALLOW_REAL`).
    pub allow_real: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// An installed release bundle: no marker.
    Release,
    /// Any other build, allowed to run: isolated, or `ALLOW_REAL`.
    Dev(Marker),
    /// Would be the real app: the reasons, in words.
    Refuse(Vec<String>),
}

pub fn decide(f: &Facts, real_ident: &str, version: &str) -> Verdict {
    if is_installed_bundle(&f.exe, f.appdir.as_deref(), f.debug) {
        return Verdict::Release;
    }
    let mut why = Vec::new();
    if f.ident == real_ident {
        why.push(format!("it uses the real app's identifier, {real_ident} (its settings, its log, its engine)"));
    }
    if same_socket(&f.tmux_socket, &f.default_socket) {
        why.push(format!(
            "it would use the default tmux server ({}), which holds your real sessions",
            f.tmux_socket.display()
        ));
    }
    if !why.is_empty() && !f.allow_real {
        return Verdict::Refuse(why);
    }
    Verdict::Dev(Marker {
        version: version.to_string(),
        ident: f.ident.clone(),
        tmux: f.tmux_socket.display().to_string(),
        allow_real: !why.is_empty(),
    })
}

/// The refusal, as the dialog and the log say it.
pub fn refusal_text(exe: &Path, why: &[String]) -> String {
    format!(
        "This build of worktrees ({}) is not an installed release, and it would run as your real app:\n\n{}\n\nIt stopped before reaching any engine or tmux session.\n\nTo test a build, run app/scripts/sandbox.sh --app: it gives the app its own identifier and its own tmux server. To run this build as your real app on purpose, start it with {ALLOW_REAL}=1.",
        exe.display(),
        why.iter().map(|w| format!("• {w}")).collect::<Vec<_>>().join("\n"),
    )
}

/// The marker this process decided on, for the page (`dev_build`).
static MARKER: std::sync::OnceLock<Option<Marker>> = std::sync::OnceLock::new();

pub fn set_marker(m: Option<Marker>) {
    let _ = MARKER.set(m);
}

/// The marker `run()` decided on; `None` for an installed release.
pub fn marker() -> Option<Marker> {
    MARKER.get().cloned().flatten()
}


#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = "net.casadelvalle.worktrees";

    fn bundle_exe() -> &'static str {
        if cfg!(target_os = "macos") {
            "/Applications/worktrees.app/Contents/MacOS/app"
        } else {
            "/usr/bin/worktrees-app"
        }
    }

    fn facts(exe: &str, ident: &str, socket: &str) -> Facts {
        Facts {
            exe: exe.into(),
            appdir: None,
            debug: false,
            ident: ident.into(),
            tmux_socket: socket.into(),
            default_socket: "/tmp/tmux-501/default".into(),
            allow_real: false,
        }
    }

    #[test]
    fn the_socket_is_tmuxs_own_choice() {
        use std::ffi::OsStr;
        assert_eq!(tmux_socket(None, None, 501), Path::new("/tmp/tmux-501/default"));
        assert_eq!(tmux_socket(None, Some(OsStr::new("/tmp/claude-501/sbx")), 501), Path::new("/tmp/claude-501/sbx/tmux-501/default"));
        // $TMUX wins over TMUX_TMPDIR, as it does for tmux.
        assert_eq!(
            tmux_socket(Some(OsStr::new("/private/tmp/tmux-501/default,123,4")), Some(OsStr::new("/x")), 501),
            Path::new("/private/tmp/tmux-501/default")
        );
    }

    #[test]
    fn an_installed_bundle_is_told_by_where_it_is() {
        if cfg!(target_os = "macos") {
            for p in [
                "/Applications/worktrees.app/Contents/MacOS/app",
                "/Users/x/Applications/worktrees.app/Contents/MacOS/app",
                "/repo/target/release/bundle/macos/worktrees.app/Contents/MacOS/app",
            ] {
                assert!(is_installed_bundle(Path::new(p), None, false), "{p}");
                assert!(!is_installed_bundle(Path::new(p), None, true), "a debug build in a bundle: {p}");
            }
        } else {
            assert!(is_installed_bundle(Path::new("/usr/bin/worktrees-app"), None, false));
            let mount = Path::new("/tmp/.mount_worktrAbC");
            assert!(is_installed_bundle(&mount.join("usr/bin/worktrees-app"), Some(mount), false));
            assert!(!is_installed_bundle(&mount.join("usr/bin/worktrees-app"), None, false));
            assert!(!is_installed_bundle(&mount.join("usr/bin/worktrees-app"), Some(Path::new("/elsewhere")), false));
        }
        for p in [
            "/repo/target/debug/app",
            "/repo/target/release/app",
            "/repo/.worktrees/x/target/debug/app",
            "/repo/target/release/worktrees-app",
            "/Contents/MacOS/app",
            "/x/Contents/MacOS/app",
        ] {
            assert!(!is_installed_bundle(Path::new(p), None, false), "{p}");
        }
    }

    #[test]
    fn an_installed_release_runs_unmarked_even_as_the_real_app() {
        let f = facts(bundle_exe(), REAL, "/tmp/tmux-501/default");
        assert_eq!(decide(&f, REAL, "1.0.0"), Verdict::Release);
    }

    #[test]
    fn an_unbundled_build_as_the_real_app_refuses() {
        // The 2026-12-03 case: the real identifier and the default server.
        let f = facts("/repo/.worktrees/x/target/debug/app", REAL, "/tmp/tmux-501/default");
        match decide(&f, REAL, "0.55.0") {
            Verdict::Refuse(why) => assert_eq!(why.len(), 2, "{why:?}"),
            v => panic!("{v:?}"),
        }
        // An unbundled RELEASE binary is the same hazard.
        let f = facts("/repo/target/release/app", REAL, "/tmp/tmux-501/default");
        assert!(matches!(decide(&f, REAL, "0.55.0"), Verdict::Refuse(_)));
    }

    #[test]
    fn either_half_alone_is_enough_to_refuse() {
        // The sandbox identifier on the default server: closing its sessions
        // still closes the real ones.
        let f = facts("/repo/target/debug/app", "net.casadelvalle.worktrees.sbx", "/tmp/tmux-501/default");
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(w) if w.len() == 1 && w[0].contains("tmux")));
        // ...and /private/tmp is the same server on macOS.
        let f = facts("/repo/target/debug/app", "net.casadelvalle.worktrees.sbx", "/private/tmp/tmux-501/default");
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(_)));
        // The real identifier on a private server: the real settings and engine.
        let f = facts("/repo/target/debug/app", REAL, "/tmp/claude-501/sbx/tmux-501/default");
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(w) if w.len() == 1 && w[0].contains(REAL)));
    }

    #[test]
    fn an_isolated_build_runs_with_its_marker() {
        let f = facts("/repo/target/debug/app", "net.casadelvalle.worktrees.sbx", "/tmp/claude-501/sbx/tmux-501/default");
        assert_eq!(
            decide(&f, REAL, "0.57.0"),
            Verdict::Dev(Marker {
                version: "0.57.0".into(),
                ident: "net.casadelvalle.worktrees.sbx".into(),
                tmux: "/tmp/claude-501/sbx/tmux-501/default".into(),
                allow_real: false,
            })
        );
    }

    #[test]
    fn the_override_runs_it_and_says_so() {
        let mut f = facts("/repo/target/debug/app", REAL, "/tmp/tmux-501/default");
        f.allow_real = true;
        match decide(&f, REAL, "0.57.0") {
            Verdict::Dev(m) => assert!(m.allow_real && m.ident == REAL, "{m:?}"),
            v => panic!("{v:?}"),
        }
        // ...and a debug build inside a bundle is still not a release.
        let mut f = facts(bundle_exe(), REAL, "/tmp/tmux-501/default");
        f.debug = true;
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(_)));
    }

    #[test]
    fn the_refusal_names_both_ways_out() {
        let t = refusal_text(Path::new("/r/target/debug/app"), &["x".into()]);
        assert!(t.contains("sandbox.sh --app") && t.contains("WORKTREES_DEV_ALLOW_REAL=1") && t.contains("/r/target/debug/app"), "{t}");
    }
}
