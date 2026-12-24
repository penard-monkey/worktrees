//! Renaming a folder this program owns, and leaving a link where it was.
//!
//! Riverpup is Worktrees updated in place, and its first start gives the
//! folders named for Worktrees their new names: the app's config folder
//! (named by the bundle identifier), `~/.config/worktrees` and
//! `~/.cache/worktrees`. Moving each and leaving a symbolic link at the old
//! path is the one shape that keeps a single copy of everything:
//!
//! - an older build, a downgrade, or an old CLI still running in a pane opens
//!   the old path and reaches the same files through the link, so nothing
//!   diverges and going back loses nothing;
//! - a live serve keeps its open files (a rename moves no inode), its
//!   `serve.json` lock is the same lock under either path, and its next write
//!   by path goes through the link.
//!
//! A copy would make two registries, two audit logs and two device lists the
//! moment both builds ran. A move without a link would start every older
//! build empty.
//!
//! **One step, not two.** Renaming and then linking leaves an instant with
//! nothing at the old path, in which a running older engine that writes makes
//! a new, empty folder there. So the link is made first, at the NEW path and
//! already saying where it will lead, and then the two names are EXCHANGED in
//! one system call (`renamex_np(RENAME_SWAP)`, `renameat2(RENAME_EXCHANGE)`).
//! Until that call the link leads to itself, which every reader takes for "no
//! new folder yet"; a start that dies there leaves exactly that, and the next
//! one finishes the move. On a filesystem with no exchange it is the rename
//! and then the link.
//!
//! **One mover at a time.** Two exchanges would undo each other, so the
//! folder that holds both names is locked (`flock`) for the whole decision.
//!
//! [`adopt`] does it once, and does nothing when there is nothing to do. It
//! is called by the entry points that own a folder, before the first read,
//! and never by a library function a test could reach with the user's own
//! `HOME`.

use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a start waits for another that is moving the same folder. The
/// move is a few system calls; past this, this start uses what is there.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// What [`adopt`] found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adopted {
    /// No old folder: a fresh install, or one that never wrote this folder.
    Nothing,
    /// The old path is already a link (an earlier start did the move, or a
    /// person keeps the folder somewhere of their own).
    AlreadyLinked,
    /// Moved. `link` says whether the old path now leads to the new one;
    /// `false` means an older build will start empty, and `note` says why.
    Moved { link: bool, note: Option<String> },
    /// Both are real folders with something in them. Neither is touched; the
    /// new one wins.
    BothExist,
    /// The move did not happen; the old folder is untouched and in use, and
    /// the next start tries again.
    Failed(String),
}

impl Adopted {
    /// One line for a log, or `None` when there is nothing worth saying.
    pub fn line(&self, legacy: &Path, new: &Path) -> Option<String> {
        let (l, n) = (legacy.display(), new.display());
        match self {
            Adopted::Nothing | Adopted::AlreadyLinked => None,
            Adopted::Moved { link: true, .. } => Some(format!("moved {l} to {n}, and linked the old path to it")),
            Adopted::Moved { link: false, note } => {
                Some(format!("moved {l} to {n}; the old path is not linked ({})", note.as_deref().unwrap_or("unknown")))
            }
            Adopted::BothExist => Some(format!("both {l} and {n} exist; using {n} and leaving {l} as it is")),
            Adopted::Failed(e) => Some(format!("could not move {l} to {n}: {e}; still using {l}, and the next start tries again")),
        }
    }

    /// The line's level in a log.
    pub fn level(&self) -> &'static str {
        match self {
            Adopted::Moved { link: true, .. } | Adopted::Nothing | Adopted::AlreadyLinked => "info",
            Adopted::Failed(_) => "error",
            _ => "warn",
        }
    }
}

/// Which of the two names to use now, by what is there: the new one when it
/// leads to a folder; else the old one when it does (nothing has moved it yet,
/// the move failed, or a person's own link is there); else the new one, which
/// the first write makes. Changes nothing, so any process may ask.
pub fn pick(legacy: &Path, new: &Path) -> PathBuf {
    // `exists` follows links: an unfinished move's link to itself is "no".
    if !new.exists() && legacy.exists() {
        legacy.to_path_buf()
    } else {
        new.to_path_buf()
    }
}

/// Move `legacy` to `new` and link `legacy` to it, when `legacy` is a real
/// folder and `new` is not there yet (or is an empty folder, or what an
/// interrupted move left).
pub fn adopt(legacy: &Path, new: &Path) -> Adopted {
    adopt_with(legacy, new, &exchange)
}

/// [`adopt`], with the exchange given: a test can stop it, or have none.
fn adopt_with(legacy: &Path, new: &Path, exchange: &dyn Fn(&Path, &Path) -> io::Result<()>) -> Adopted {
    if let Err(e) = guard(legacy, new) {
        return Adopted::Failed(e);
    }
    // Asked first without the lock: every start after the first ends here.
    if !real_dir(legacy) {
        return if is_link(legacy) { Adopted::AlreadyLinked } else { Adopted::Nothing };
    }
    let _lock = match lock_parent(legacy) {
        Ok(l) => l,
        Err(e) => return Adopted::Failed(e),
    };
    // Again, under the lock: another start may have moved it meanwhile.
    if !real_dir(legacy) {
        return if is_link(legacy) { Adopted::AlreadyLinked } else { Adopted::Nothing };
    }
    let target = link_target(legacy, new);
    if real_dir(new) {
        // `remove_dir` refuses a folder with anything in it.
        if std::fs::remove_dir(new).is_err() {
            return Adopted::BothExist;
        }
    } else if std::fs::read_link(new).is_ok_and(|t| t == target) {
        // An interrupted move's link, which leads to itself: go on from there.
    } else if std::fs::symlink_metadata(new).is_ok() {
        return Adopted::BothExist;
    }
    if !is_link(new) {
        if let Err(e) = std::os::unix::fs::symlink(&target, new) {
            return Adopted::Failed(format!("{}: {e}", new.display()));
        }
    }
    let swapped = exchange(legacy, new);
    let Err(e) = swapped else { return Adopted::Moved { link: true, note: None } };
    // Not exchanged: the link leads nowhere, so it goes either way.
    if let Err(e) = std::fs::remove_file(new) {
        return Adopted::Failed(format!("{}: {e}", new.display()));
    }
    if !no_exchange_here(&e) {
        return Adopted::Failed(e.to_string());
    }
    if let Err(e) = std::fs::rename(legacy, new) {
        return Adopted::Failed(e.to_string());
    }
    match std::os::unix::fs::symlink(&target, legacy) {
        Ok(()) => Adopted::Moved { link: true, note: None },
        Err(e) => Adopted::Moved { link: false, note: Some(e.to_string()) },
    }
}

fn real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Exchange what two names lead to, in one step.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    let c = |p: &Path| std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(p.as_os_str())).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput));
    let (a, b) = (c(a)?, c(b)?);
    // SAFETY: two NUL-terminated paths that outlive the call.
    #[cfg(target_os = "macos")]
    let rc = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } as i64;
    // By number: the wrapper is missing from an older glibc.
    #[cfg(target_os = "linux")]
    let rc = {
        const RENAME_EXCHANGE: libc::c_uint = 2;
        // SAFETY: as above.
        unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), RENAME_EXCHANGE) as i64 }
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// The iPhone app builds this crate too, and has nothing to exchange.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn exchange(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from_raw_os_error(libc::ENOTSUP))
}

/// Whether the error means "this filesystem or kernel has no exchange", as
/// opposed to a refusal a plain rename would meet too.
fn no_exchange_here(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(c) if c == libc::ENOTSUP || c == libc::EOPNOTSUPP || c == libc::EINVAL || c == libc::ENOSYS)
}

/// Hold the folder that contains `legacy`. Closing it lets go.
fn lock_parent(legacy: &Path) -> Result<std::fs::File, String> {
    let parent = legacy.parent().ok_or("no parent folder")?;
    let f = std::fs::File::open(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let until = Instant::now() + LOCK_WAIT;
    loop {
        // SAFETY: a live descriptor, owned by `f`.
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(f);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::WouldBlock && e.kind() != io::ErrorKind::Interrupted {
            return Err(format!("could not lock {}: {e}", parent.display()));
        }
        if Instant::now() >= until {
            return Err(format!("{} stayed locked by another program", parent.display()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The link's target: the new folder's own name when both sit in one parent
/// (so the pair survives a moved home), else its absolute path.
fn link_target(legacy: &Path, new: &Path) -> PathBuf {
    match (legacy.parent(), new.parent(), new.file_name()) {
        (Some(a), Some(b), Some(name)) if a == b => PathBuf::from(name),
        _ => new.to_path_buf(),
    }
}

/// Both paths absolute and different, and, while a test has forbidden real
/// writes (`registry::forbid_real_writes`) or in this crate's own tests,
/// under the temp dir: a test that reached the user's own folders would MOVE
/// them.
fn guard(legacy: &Path, new: &Path) -> Result<(), String> {
    if !legacy.is_absolute() || !new.is_absolute() || legacy == new {
        return Err(format!("refused: {} and {} must be two absolute paths", legacy.display(), new.display()));
    }
    // A build run from a checkout is somebody's work in progress: it reads the
    // account's folders where they are and leaves the move to a release.
    if let (Ok(exe), Some(home)) = (std::env::current_exe(), account_home()) {
        if a_checkouts_build(&exe) && (legacy.starts_with(&home) || new.starts_with(&home)) {
            return Err("this is a build in a cargo target folder, which moves nothing in the account's own home".into());
        }
    }
    if cfg!(test) || crate::registry::real_writes_forbidden() {
        let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let under = |p: &Path| {
            let p = p.parent().and_then(|d| std::fs::canonicalize(d).ok()).unwrap_or_else(|| p.to_path_buf());
            p.starts_with(&tmp) || p.starts_with(std::env::temp_dir())
        };
        if !under(legacy) || !under(new) {
            return Err(format!(
                "refused: a test reached a folder outside the temp dir ({}); give the entry point a throwaway HOME",
                legacy.display()
            ));
        }
    }
    Ok(())
}

/// Whether `exe` sits where cargo builds: `…/target/[<triple>/]{debug,release}/…`.
fn a_checkouts_build(exe: &Path) -> bool {
    let parts: Vec<_> = exe.components().map(|c| c.as_os_str()).collect();
    parts.iter().position(|p| *p == "target").is_some_and(|i| parts[i + 1..].iter().take(2).any(|p| *p == "debug" || *p == "release"))
}

/// The account's own home from the user database, whatever `$HOME` says: a
/// test's throwaway `HOME` is not it.
fn account_home() -> Option<PathBuf> {
    static HOME: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        // SAFETY: called once per process, and what it points at is copied
        // before anything else can ask.
        unsafe {
            let p = libc::getpwuid(libc::getuid());
            if p.is_null() || (*p).pw_dir.is_null() {
                return None;
            }
            let dir = std::ffi::CStr::from_ptr((*p).pw_dir).to_bytes();
            Some(PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(dir))).filter(|d| d.is_absolute() && d.components().count() > 1)
        }
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct T(PathBuf);
    impl Drop for T {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn scratch(tag: &str) -> T {
        let d = std::env::temp_dir().join(format!("wt-dirmove-{tag}-{}-{}", std::process::id(), crate::fsx::random_u64()));
        fs::create_dir_all(&d).unwrap();
        T(fs::canonicalize(&d).unwrap())
    }
    /// A scratch folder with an old folder holding one file, and both names.
    fn old_install(tag: &str) -> (T, PathBuf, PathBuf) {
        let t = scratch(tag);
        let (old, new) = (t.0.join("worktrees"), t.0.join("riverpup"));
        fs::create_dir_all(old.join("inbox")).unwrap();
        fs::write(old.join("projects.json"), "[1]").unwrap();
        (t, old, new)
    }
    fn moved(old: &Path, new: &Path) {
        assert!(real_dir(new) && is_link(old), "the new name is the folder, the old one a link");
        assert_eq!(fs::read_to_string(old.join("projects.json")).unwrap(), "[1]");
        assert_eq!(fs::read_to_string(new.join("projects.json")).unwrap(), "[1]");
    }
    const DONE: Adopted = Adopted::Moved { link: true, note: None };

    #[test]
    fn a_real_old_folder_is_moved_and_its_old_path_reaches_the_same_files() {
        let (_t, old, new) = old_install("move");
        let held = fs::File::open(old.join("projects.json")).unwrap();
        assert_eq!(adopt(&old, &new), DONE);
        moved(&old, &new);
        assert_eq!(fs::read_link(&old).unwrap(), PathBuf::from("riverpup"), "relative, beside it");
        // An older build writing by the old path writes the one copy.
        fs::write(old.join("projects.json"), "[2]").unwrap();
        fs::write(old.join("inbox/x.json"), "{}").unwrap();
        assert_eq!(fs::read_to_string(new.join("projects.json")).unwrap(), "[2]");
        assert!(new.join("inbox/x.json").is_file());
        // A file held open across the move is the same file.
        let mut s = String::new();
        io::Read::read_to_string(&mut (&held), &mut s).unwrap();
        assert_eq!(s, "[2]");
        // A second start does nothing.
        assert_eq!(adopt(&old, &new), Adopted::AlreadyLinked);
    }

    /// This filesystem exchanges, so the tests above went the one-step way.
    #[test]
    fn the_exchange_is_real_here() {
        let t = scratch("swap");
        let (a, b) = (t.0.join("a"), t.0.join("b"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        exchange(&a, &b).unwrap();
        assert_eq!((fs::read_to_string(&a).unwrap(), fs::read_to_string(&b).unwrap()), ("b".into(), "a".into()));
    }

    /// At the moment of the exchange, and so if a start dies there: the old
    /// folder is whole, a reader still picks it, and the next start finishes.
    #[test]
    fn a_move_cut_off_before_the_exchange_is_finished_by_the_next_start() {
        let (_t, old, new) = old_install("cut");
        let died = std::panic::catch_unwind(|| adopt_with(&old, &new, &|_, _| panic!("killed here")));
        assert!(died.is_err());
        assert!(is_link(&new) && !new.exists(), "a link to itself");
        assert!(real_dir(&old));
        assert_eq!(pick(&old, &new), old, "readers stay on the old folder");
        assert_eq!(adopt(&old, &new), DONE);
        moved(&old, &new);
        assert_eq!(pick(&old, &new), new);
    }

    #[test]
    fn a_refused_exchange_leaves_the_old_folder_in_use_and_no_link_behind() {
        let (_t, old, new) = old_install("refused");
        let got = adopt_with(&old, &new, &|_, _| Err(io::Error::from_raw_os_error(libc::EPERM)));
        assert!(matches!(got, Adopted::Failed(_)), "{got:?}");
        assert!(got.line(&old, &new).unwrap().contains("still using"));
        assert!(real_dir(&old) && fs::symlink_metadata(&new).is_err());
        assert_eq!(pick(&old, &new), old);
        assert_eq!(adopt(&old, &new), DONE, "the next start tries again");
        moved(&old, &new);
    }

    #[test]
    fn with_no_exchange_it_is_a_rename_and_then_a_link() {
        for code in [libc::ENOTSUP, libc::EINVAL, libc::ENOSYS] {
            let (_t, old, new) = old_install("plain");
            assert_eq!(adopt_with(&old, &new, &|_, _| Err(io::Error::from_raw_os_error(code))), DONE);
            moved(&old, &new);
        }
    }

    /// Two exchanges undo each other: many starts at once must make one move.
    #[test]
    fn many_starts_at_once_make_one_move() {
        for _ in 0..20 {
            let (_t, old, new) = old_install("race");
            let gate = std::sync::Barrier::new(8);
            let got: Vec<Adopted> = std::thread::scope(|s| {
                let hs: Vec<_> = (0..8)
                    .map(|_| {
                        s.spawn(|| {
                            gate.wait();
                            adopt(&old, &new)
                        })
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            assert_eq!(got.iter().filter(|g| **g == DONE).count(), 1, "{got:?}");
            assert!(got.iter().all(|g| *g == DONE || *g == Adopted::AlreadyLinked), "{got:?}");
            moved(&old, &new);
        }
    }

    #[test]
    fn nothing_to_move_moves_nothing() {
        let t = scratch("none");
        let (old, new) = (t.0.join("worktrees"), t.0.join("riverpup"));
        assert_eq!(adopt(&old, &new), Adopted::Nothing);
        assert!(!new.exists() && fs::symlink_metadata(&old).is_err(), "no folder is made");
        assert_eq!(pick(&old, &new), new, "the first write makes the new one");
        // A plain file where the old folder would be is not a folder of ours.
        fs::write(&old, "x").unwrap();
        assert_eq!(adopt(&old, &new), Adopted::Nothing);
        assert_eq!(fs::read_to_string(&old).unwrap(), "x");
    }

    #[test]
    fn a_new_folder_already_in_use_wins_and_a_real_old_one_is_left_alone() {
        let (_t, old, new) = old_install("both");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("projects.json"), "new").unwrap();
        let got = adopt(&old, &new);
        assert_eq!(got, Adopted::BothExist);
        assert_eq!(fs::read_to_string(old.join("projects.json")).unwrap(), "[1]");
        assert_eq!(fs::read_to_string(new.join("projects.json")).unwrap(), "new");
        assert!(got.line(&old, &new).unwrap().contains("leaving"));
        assert_eq!(pick(&old, &new), new);
    }

    #[test]
    fn an_empty_new_folder_does_not_stand_in_the_way() {
        let (_t, old, new) = old_install("empty");
        fs::create_dir_all(&new).unwrap();
        assert_eq!(adopt(&old, &new), DONE);
        moved(&old, &new);
    }

    #[test]
    fn a_persons_own_link_at_the_old_path_is_followed_and_never_moved() {
        let t = scratch("link");
        let (old, new, elsewhere) = (t.0.join("worktrees"), t.0.join("riverpup"), t.0.join("mine"));
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &old).unwrap();
        assert_eq!(adopt(&old, &new), Adopted::AlreadyLinked);
        assert!(!new.exists());
        assert_eq!(fs::read_link(&old).unwrap(), elsewhere);
        assert_eq!(pick(&old, &new), old, "their folder is still the one read");
    }

    #[test]
    fn a_checkouts_build_is_told_by_where_it_sits() {
        for yes in ["/r/target/release/riverpup", "/r/target/debug/app", "/r/target/aarch64-apple-darwin/release/riverpup", "/r/target/debug/deps/x-1"] {
            assert!(a_checkouts_build(Path::new(yes)), "{yes}");
        }
        for no in ["/Users/x/.local/bin/riverpup", "/Applications/Riverpup.app/Contents/MacOS/riverpup", "/home/x/target/riverpup"] {
            assert!(!a_checkouts_build(Path::new(no)), "{no}");
        }
        // This test binary is one, and the account's home is refused to it.
        let home = account_home().expect("an account has a home");
        let got = adopt(&home.join(".config/wt-no-such-old"), &home.join(".config/wt-no-such-new"));
        assert!(matches!(&got, Adopted::Failed(e) if e.contains("cargo target folder")), "{got:?}");
    }

    #[test]
    fn a_path_outside_the_temp_dir_is_refused_under_test() {
        let home = PathBuf::from("/Users/nobody-here/.config");
        let got = adopt(&home.join("worktrees"), &home.join("riverpup"));
        assert!(matches!(&got, Adopted::Failed(e) if e.contains("outside the temp dir")), "{got:?}");
        assert!(matches!(adopt(Path::new("rel/a"), Path::new("/tmp/b")), Adopted::Failed(_)));
    }
}
