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
//     server: no inherited `$TMUX`, and a `TMUX_TMPDIR` that is not `/tmp`):
//     it runs, with a DEV marker in its windows;
//   - any other build that would be the real app (the real identifier, or a
//     tmux server that may hold real sessions): it refuses, in a native dialog and a log line,
//     unless `ALLOW_REAL` is set to 1, which runs it with the marker saying so.
//
// "Installed release bundle" is decided from what the process can SEE, never
// from `debug_assertions` alone: an unbundled `target/release/app` carries the
// same hazard as a debug one.
//
// Out of its reach, on purpose for now: the serve an isolated app ADOPTS runs
// with the environment IT was started in (engine.rs), and a `.app` left under
// `target/*/bundle/` has an installed bundle's shape. A refused launch has
// still run `host::boot` (the login shell for PATH) and written its lines to
// the identifier's app.log.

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
    /// `$TMUX`: set when the process was started from inside a tmux client's
    /// pane, and then it names the server every tmux call from this process
    /// (and the serve it starts, which inherits its environment) reaches.
    pub tmux: Option<String>,
    /// `$TMUX_TMPDIR`: where tmux puts its socket directory when `$TMUX` is
    /// unset. Unset means `/tmp`, the default server's.
    pub tmux_tmpdir: Option<PathBuf>,
    pub uid: u32,
    /// `ALLOW_REAL` is `1`.
    pub allow_real: bool,
}

impl Facts {
    pub fn current(ident: &str) -> Facts {
        Facts::from_env(
            ident,
            std::env::current_exe().unwrap_or_default(),
            cfg!(debug_assertions),
            unsafe { libc::getuid() },
            |k| std::env::var_os(k),
        )
    }

    /// `current`, with the environment and the process's own facts handed in.
    /// An empty variable counts as unset, as tmux reads it.
    pub fn from_env(
        ident: &str,
        exe: PathBuf,
        debug: bool,
        uid: u32,
        var: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Facts {
        let env = |k: &str| var(k).filter(|v| !v.is_empty());
        Facts {
            exe,
            appdir: env("APPDIR").map(PathBuf::from),
            debug,
            ident: ident.to_string(),
            tmux: env("TMUX").map(|v| v.to_string_lossy().into_owned()),
            tmux_tmpdir: env("TMUX_TMPDIR").map(PathBuf::from),
            uid,
            allow_real: env(ALLOW_REAL).is_some_and(|v| v == "1"),
        }
    }

    /// The socket a bare `tmux` from this process reaches.
    pub fn tmux_socket(&self) -> PathBuf {
        tmux_socket(
            self.tmux.as_deref().map(std::ffi::OsStr::new),
            self.tmux_tmpdir.as_deref().map(Path::as_os_str),
            self.uid,
        )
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

/// A directory as the kernel will find it: `.` and `..` folded, then every
/// link in the longest part that exists resolved (the rest kept as written,
/// since a directory that does not exist yet links nowhere), and macOS's
/// `/private/tmp` spelled `/tmp`, which is what it links from.
fn resolved_dir(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut clean = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            c => clean.push(c),
        }
    }
    let mut rest = Vec::new();
    let mut head = clean.as_path();
    let real = loop {
        if let Ok(r) = head.canonicalize() {
            break r;
        }
        match (head.file_name(), head.parent()) {
            (Some(n), Some(up)) => {
                rest.push(n.to_os_string());
                head = up;
            }
            _ => break clean.clone(),
        }
    };
    let full = rest.iter().rev().fold(real, |acc, n| acc.join(n));
    match full.strip_prefix("/private/tmp") {
        Ok(r) => Path::new("/tmp").join(r),
        Err(_) => full,
    }
}

/// True when a bare `tmux` with this `TMUX_TMPDIR` (and no `$TMUX`) reaches
/// the default server: unset, or a directory that IS `/tmp` however it is
/// spelled (`/tmp/../tmp`, `/private/tmp`, a link to it).
fn is_default_tmpdir(tmpdir: Option<&Path>) -> bool {
    tmpdir.is_none_or(|d| resolved_dir(d) == resolved_dir(Path::new("/tmp")))
}

/// True when `exe` is the app inside an installed bundle:
/// - macOS: `<x>.app/Contents/MacOS/<exe>` (the updater's relaunch spawns that
///   same path directly);
/// - Linux: the .deb's `/usr/bin/worktrees-app`, or an AppImage's
///   `$APPDIR/usr/bin/worktrees-app`.
///
/// Where, not how it was built, except that a debug build never counts. Both
/// paths are compared RESOLVED: Linux's `current_exe()` is `/proc/self/exe`,
/// which has every link resolved, while `$APPDIR` is the mount as AppRun wrote
/// it, so a link anywhere above the mount (a linked `TMPDIR` or `/tmp`) would
/// otherwise refuse the installed app on every launch; and on macOS a release
/// started through a link to its `Contents/MacOS/app` is still that bundle.
pub fn is_installed_bundle(exe: &Path, appdir: Option<&Path>, debug: bool) -> bool {
    if debug {
        return false;
    }
    let resolved = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    if cfg!(target_os = "macos") {
        // Either spelling: a link TO the executable resolves into its bundle,
        // and a `worktrees.app` that is itself a link to a folder not named
        // `*.app` has the shape only as written.
        is_mac_bundle(exe) || is_mac_bundle(&resolved)
    } else {
        is_linux_install(&resolved, appdir)
    }
}

fn is_mac_bundle(exe: &Path) -> bool {
    let up = |n: usize| exe.ancestors().nth(n);
    let name = |n: usize| up(n).and_then(Path::file_name).and_then(|s| s.to_str());
    name(1) == Some("MacOS") && name(2) == Some("Contents") && up(3).and_then(Path::extension).is_some_and(|e| e == "app")
}

/// `exe` is already resolved; `appdir` is resolved here.
fn is_linux_install(exe: &Path, appdir: Option<&Path>) -> bool {
    linux_install(exe, appdir).is_some()
}

/// WHICH Linux install `exe` is, by the same rule as [`is_installed_bundle`]:
/// `"deb"` for `/usr/bin/worktrees-app`, `"appimage"` for
/// `$APPDIR/usr/bin/worktrees-app`, `None` for anything else. `exe` is
/// already resolved; `appdir` is resolved here. Settings → Updates reads it
/// (`app_build`), because tauri's `bundle_type()` is `None` on a binary the
/// bundler did not patch.
pub fn linux_install(exe: &Path, appdir: Option<&Path>) -> Option<&'static str> {
    if exe == Path::new("/usr/bin/worktrees-app") {
        return Some("deb");
    }
    appdir
        .filter(|d| {
            d.is_absolute() && exe == d.canonicalize().unwrap_or_else(|_| d.to_path_buf()).join("usr/bin/worktrees-app")
        })
        .map(|_| "appimage")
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
    } else if f.ident == worktrees_api::hostenv::LEGACY_APP_IDENT {
        // The identifier before Riverpup's names a link to the real dir once
        // a release has moved it (`hostenv::adopt_legacy_config_dir`).
        why.push(format!("it uses the real app's earlier identifier, {} (its settings, its log, its engine)", f.ident));
    }
    let socket = f.tmux_socket();
    if let Some(t) = &f.tmux {
        // An inherited `$TMUX` is never isolation, whichever socket it names:
        // a pane of a real server on `-L work`, or under a TMUX_TMPDIR the
        // user's shell exports, holds real sessions just as the default does.
        why.push(format!(
            "it was started inside a tmux session (TMUX={}), so it would use that server ({}), whose sessions are real",
            t.split(',').next().unwrap_or(t),
            socket.display()
        ));
    } else if is_default_tmpdir(f.tmux_tmpdir.as_deref()) {
        why.push(format!(
            "it would use the default tmux server ({}), which holds your real sessions",
            socket.display()
        ));
    }
    if !why.is_empty() && !f.allow_real {
        return Verdict::Refuse(why);
    }
    Verdict::Dev(Marker {
        version: version.to_string(),
        ident: f.ident.clone(),
        tmux: socket.display().to_string(),
        allow_real: !why.is_empty(),
    })
}

/// The refusal, as the dialog and the log say it.
pub fn refusal_text(exe: &Path, why: &[String]) -> String {
    format!(
        "This build of Riverpup ({}) is not an installed release, and it would run as your real app:\n\n{}\n\nIt stopped before reaching any engine or tmux session.\n\nTo test a build, run app/scripts/sandbox.sh --app: it gives the app its own identifier and its own tmux server. To run this build as your real app on purpose, start it with {ALLOW_REAL}=1.",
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
    use std::ffi::{OsStr, OsString};

    const REAL: &str = "net.casadelvalle.riverpup";
    const SBX: &str = "net.casadelvalle.riverpup.sbx";
    const PRIVATE: &str = "/tmp/wt-sbx-501/branch";

    fn bundle_exe() -> &'static str {
        if cfg!(target_os = "macos") {
            "/Applications/worktrees.app/Contents/MacOS/app"
        } else {
            "/usr/bin/worktrees-app"
        }
    }

    /// No `$TMUX`; `tmpdir` is `TMUX_TMPDIR` (None: the default server).
    fn facts(exe: &str, ident: &str, tmpdir: Option<&str>) -> Facts {
        Facts {
            exe: exe.into(),
            appdir: None,
            debug: false,
            ident: ident.into(),
            tmux: None,
            tmux_tmpdir: tmpdir.map(PathBuf::from),
            uid: 501,
            allow_real: false,
        }
    }

    /// A scratch directory of this test's own, removed first.
    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-devguard-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn the_socket_is_tmuxs_own_choice() {
        assert_eq!(tmux_socket(None, None, 501), Path::new("/tmp/tmux-501/default"));
        assert_eq!(tmux_socket(None, Some(OsStr::new("/tmp/claude-501/sbx")), 501), Path::new("/tmp/claude-501/sbx/tmux-501/default"));
        // $TMUX wins over TMUX_TMPDIR, as it does for tmux.
        assert_eq!(
            tmux_socket(Some(OsStr::new("/private/tmp/tmux-501/default,123,4")), Some(OsStr::new("/x")), 501),
            Path::new("/private/tmp/tmux-501/default")
        );
    }

    #[test]
    fn facts_read_the_variables_they_name() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
        };
        let f = Facts::from_env(
            SBX,
            "/x/app".into(),
            true,
            777,
            env(&[
                ("TMUX", "/tmp/tmux-777/work,9,0"),
                ("TMUX_TMPDIR", "/tmp/wt"),
                ("APPDIR", "/mnt/app"),
                (ALLOW_REAL, "1"),
            ]),
        );
        assert_eq!(f.exe, Path::new("/x/app"));
        assert!(f.debug);
        assert_eq!(f.uid, 777);
        assert_eq!(f.ident, SBX);
        assert_eq!(f.tmux.as_deref(), Some("/tmp/tmux-777/work,9,0"));
        assert_eq!(f.tmux_tmpdir.as_deref(), Some(Path::new("/tmp/wt")));
        assert_eq!(f.appdir.as_deref(), Some(Path::new("/mnt/app")));
        assert!(f.allow_real);
        assert_eq!(f.tmux_socket(), Path::new("/tmp/tmux-777/work"));
        // Empty is unset, as tmux reads it; the override is `1` and nothing else.
        let f = Facts::from_env(
            SBX,
            "/x/app".into(),
            false,
            777,
            env(&[("TMUX", ""), ("TMUX_TMPDIR", ""), ("APPDIR", ""), (ALLOW_REAL, "yes")]),
        );
        assert!(f.tmux.is_none() && f.tmux_tmpdir.is_none() && f.appdir.is_none() && !f.allow_real, "{f:?}");
        assert_eq!(f.tmux_socket(), Path::new("/tmp/tmux-777/default"));
    }

    #[test]
    fn an_installed_bundle_is_told_by_where_it_is() {
        if cfg!(target_os = "macos") {
            for p in [
                "/Applications/worktrees.app/Contents/MacOS/app",
                "/Users/x/Applications/worktrees.app/Contents/MacOS/app",
            ] {
                assert!(is_installed_bundle(Path::new(p), None, false), "{p}");
                assert!(!is_installed_bundle(Path::new(p), None, true), "a debug build in a bundle: {p}");
            }
        } else {
            assert!(is_installed_bundle(Path::new("/usr/bin/worktrees-app"), None, false));
        }
        let mount = Path::new("/tmp/.mount_worktrAbC");
        assert!(is_linux_install(&mount.join("usr/bin/worktrees-app"), Some(mount)));
        assert!(!is_linux_install(&mount.join("usr/bin/worktrees-app"), None));
        assert!(!is_linux_install(&mount.join("usr/bin/worktrees-app"), Some(Path::new("/elsewhere"))));
        assert_eq!(linux_install(Path::new("/usr/bin/worktrees-app"), None), Some("deb"));
        assert_eq!(linux_install(&mount.join("usr/bin/worktrees-app"), Some(mount)), Some("appimage"));
        assert_eq!(linux_install(Path::new("/usr/local/bin/worktrees-app"), Some(mount)), None);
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
    fn an_appimage_mounted_behind_a_link_is_still_installed() {
        // Linux's current_exe() is /proc/self/exe: every link resolved. AppRun's
        // $APPDIR is the mount as written, here through a linked directory.
        let d = scratch("appdir");
        let real = d.join("real/.mount_worktrX");
        std::fs::create_dir_all(real.join("usr/bin")).unwrap();
        std::fs::write(real.join("usr/bin/worktrees-app"), "").unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("linked")).unwrap();
        let exe = real.join("usr/bin/worktrees-app");
        assert!(is_linux_install(&exe, Some(&d.join("linked/.mount_worktrX"))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_bundle_started_through_a_link_is_still_installed() {
        let d = scratch("maclink");
        let exe = d.join("worktrees.app/Contents/MacOS/app");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        std::os::unix::fs::symlink(&exe, d.join("wt-app")).unwrap();
        assert!(is_installed_bundle(&d.join("wt-app"), None, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_bundle_that_is_a_link_to_a_plain_folder_is_still_installed() {
        let d = scratch("appislink");
        std::fs::create_dir_all(d.join("store/Contents/MacOS")).unwrap();
        std::fs::write(d.join("store/Contents/MacOS/app"), "").unwrap();
        std::os::unix::fs::symlink(d.join("store"), d.join("worktrees.app")).unwrap();
        assert!(is_installed_bundle(&d.join("worktrees.app/Contents/MacOS/app"), None, false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_installed_release_runs_unmarked_even_as_the_real_app() {
        let f = facts(bundle_exe(), REAL, None);
        assert_eq!(decide(&f, REAL, "1.0.0"), Verdict::Release);
    }

    #[test]
    fn an_unbundled_build_as_the_real_app_refuses() {
        // The 2026-12-03 case: the real identifier and the default server.
        let f = facts("/repo/.worktrees/x/target/debug/app", REAL, None);
        match decide(&f, REAL, "0.55.0") {
            Verdict::Refuse(why) => assert_eq!(why.len(), 2, "{why:?}"),
            v => panic!("{v:?}"),
        }
        // An unbundled RELEASE binary is the same hazard.
        let f = facts("/repo/target/release/app", REAL, None);
        assert!(matches!(decide(&f, REAL, "0.55.0"), Verdict::Refuse(_)));
    }

    #[test]
    fn either_half_alone_is_enough_to_refuse() {
        // The sandbox identifier on the default server: closing its sessions
        // still closes the real ones.
        let f = facts("/repo/target/debug/app", SBX, None);
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(w) if w.len() == 1 && w[0].contains("tmux")));
        // The real identifier on a private server: the real settings and engine.
        let f = facts("/repo/target/debug/app", REAL, Some(PRIVATE));
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(w) if w.len() == 1 && w[0].contains(REAL)));
        // So is the identifier before Riverpup's, which leads to the same dir.
        let old = worktrees_api::hostenv::LEGACY_APP_IDENT;
        let f = facts("/repo/target/debug/app", old, Some(PRIVATE));
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(w) if w.len() == 1 && w[0].contains(old)));
    }

    #[test]
    fn any_inherited_tmux_refuses_whichever_server_it_names() {
        // A pane of a real server on `-L work`, or under the user's own
        // TMUX_TMPDIR: not the default socket, and just as real.
        for t in ["/tmp/tmux-501/work,123,0", "/Users/x/.tmux/tmux-501/default,1,2", "/tmp/tmux-501/default,1,0"] {
            let mut f = facts("/repo/target/debug/app", SBX, Some(PRIVATE));
            f.tmux = Some(t.into());
            match decide(&f, REAL, "1") {
                Verdict::Refuse(w) => assert!(w.len() == 1 && w[0].contains("TMUX="), "{t}: {w:?}"),
                v => panic!("{t}: {v:?}"),
            }
        }
    }

    #[test]
    fn the_default_tmpdir_is_refused_however_it_is_spelled() {
        // uid 4000000: no server, so no socket exists to resolve. The directory
        // is what is judged.
        let d = scratch("tmpdir");
        std::os::unix::fs::symlink("/tmp", d.join("to-tmp")).unwrap();
        let link = d.join("to-tmp").display().to_string();
        let dotted = d.join("to-tmp/../to-tmp/.").display().to_string();
        for t in ["/tmp", "/tmp/", "/private/tmp", "/tmp/../tmp", "/tmp/./", link.as_str(), dotted.as_str()] {
            let mut f = facts("/repo/target/debug/app", SBX, Some(t));
            f.uid = 4_000_000;
            assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(w) if w.len() == 1 && w[0].contains("default tmux")), "{t}");
        }
        // A private directory that does not exist yet is not /tmp.
        let mut f = facts("/repo/target/debug/app", SBX, Some("/tmp/wt-sbx-4000000/nope"));
        f.uid = 4_000_000;
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Dev(_)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_isolated_build_runs_with_its_marker() {
        let f = facts("/repo/target/debug/app", SBX, Some(PRIVATE));
        assert_eq!(
            decide(&f, REAL, "0.57.0"),
            Verdict::Dev(Marker {
                version: "0.57.0".into(),
                ident: SBX.into(),
                tmux: format!("{PRIVATE}/tmux-501/default"),
                allow_real: false,
            })
        );
    }

    #[test]
    fn the_override_runs_it_and_says_so() {
        let mut f = facts("/repo/target/debug/app", REAL, None);
        f.allow_real = true;
        match decide(&f, REAL, "0.57.0") {
            Verdict::Dev(m) => assert!(m.allow_real && m.ident == REAL, "{m:?}"),
            v => panic!("{v:?}"),
        }
        // ...and a debug build inside a bundle is still not a release.
        let mut f = facts(bundle_exe(), REAL, None);
        f.debug = true;
        assert!(matches!(decide(&f, REAL, "1"), Verdict::Refuse(_)));
    }

    #[test]
    fn the_refusal_names_both_ways_out() {
        let t = refusal_text(Path::new("/r/target/debug/app"), &["x".into()]);
        assert!(t.contains("sandbox.sh --app") && t.contains("WORKTREES_DEV_ALLOW_REAL=1") && t.contains("/r/target/debug/app"), "{t}");
    }
}
