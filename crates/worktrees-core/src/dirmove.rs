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
//! **Two folders are never a coin toss.** The new name can be taken before the
//! first start: a config file written there by hand, a test build of 1.0, a
//! script's scratch files. Then what is IN them decides ([`in_use`]): the one
//! that holds the person's data stays in use, under the new name; the other is
//! set aside whole, beside it, and nothing is deleted or overwritten. Where a
//! folder's files stand alone ([`Keep::Each`]) those the one in use lacks are
//! brought over first. When the one set aside held data too, [`notes`] says so
//! from what is on disk, and the app shows it.
//!
//! **Only a release moves an account's own folders** ([`may_move`]): a build
//! somebody made to try something reads them where they are.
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
    /// `false` means the link could not be made and the move could not be
    /// undone: an older build will start empty, and `note` says why.
    Moved { link: bool, note: Option<String> },
    /// Both names were taken. `old_won` says whose files are in use, under the
    /// new name; the other folder is at `aside` when anything was left in it.
    /// `clash` names the person's own files in there.
    Settled { old_won: bool, brought: usize, aside: Option<PathBuf>, clash: Vec<String> },
    /// Not this build's to move (`may_move`).
    Left(String),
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
            Adopted::Settled { old_won, brought, aside, clash } => {
                let mut s = format!("{l} and {n} both existed; {} is in use, as {n}", if *old_won { &l } else { &n });
                if *brought > 0 {
                    s += &format!("; {brought} of the other's entries were brought over");
                }
                if let Some(a) = aside {
                    s += &format!("; the rest of the other is kept at {}", a.display());
                }
                if !clash.is_empty() {
                    s += &format!(" (it holds {})", clash.join(", "));
                }
                Some(s)
            }
            Adopted::Left(why) => Some(format!("{l} was not moved to {n}: {why}")),
            Adopted::Failed(e) => Some(format!("could not move {l} to {n}: {e}; still using {l}, and the next start tries again")),
        }
    }

    /// The line's level in a log.
    pub fn level(&self) -> &'static str {
        match self {
            Adopted::Moved { link: true, .. } | Adopted::Nothing | Adopted::AlreadyLinked | Adopted::Left(_) => "info",
            Adopted::Settled { clash, .. } if clash.is_empty() => "info",
            Adopted::Failed(_) => "error",
            _ => "warn",
        }
    }
}

/// Which of the two names to use now, by what is there: the new one when it is
/// the only one that leads to a folder, or both are one folder; else the old
/// one when it is (nothing has moved it yet, the move failed, or a person's
/// own link is there); with two, the one that holds the person's data
/// ([`in_use`]); with none, the new one, which the first write makes. Changes
/// nothing on disk, so any process may ask.
///
/// Decided once per process: an older app at work in the other folder would
/// otherwise change the answer under a running engine, which would then read
/// one folder and write the other. Only this process's own [`adopt`] changes
/// it. Another process's move changes no answer that matters: it leaves a
/// link, and either name then leads to the folder in use.
pub fn pick(legacy: &Path, new: &Path) -> PathBuf {
    picked().entry((legacy.into(), new.into())).or_insert_with(|| look(legacy, new)).clone()
}

type Picked = std::collections::HashMap<(PathBuf, PathBuf), PathBuf>;
fn picked() -> std::sync::MutexGuard<'static, Picked> {
    static PICKED: std::sync::OnceLock<std::sync::Mutex<Picked>> = std::sync::OnceLock::new();
    PICKED.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// [`pick`], from the disk as it is now.
fn look(legacy: &Path, new: &Path) -> PathBuf {
    // After the move, every call ends here.
    if std::fs::read_link(legacy).is_ok_and(|t| t == link_target(legacy, new)) {
        return new.to_path_buf();
    }
    // Following links: an unfinished move's link to itself is "no".
    let old = match (legacy.is_dir(), new.is_dir()) {
        (true, true) => !one_folder(legacy, new) && in_use(legacy, new),
        (old, new) => old && !new,
    };
    if old { legacy } else { new }.to_path_buf()
}

fn one_folder(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// The files that hold what a person set up or cannot get back: the projects,
/// settings, profiles, paired devices and passkeys of the config folder and
/// of the app's. Everything else (logs, locks, caches, scrollback) can be made
/// again.
const DATA_FILES: &[&str] = &[
    // The config folder.
    "projects.json",
    "workspaces.json",
    "profiles.json",
    "config.toml",
    "config",
    "sync-hubs.json",
    "planning.json",
    "pi-models.json",
    "skills.json",
    "agent-guidance.json",
    // The app's.
    "ui-state.json",
    "devices.json",
    "web-passkeys.json",
    "remote-hosts.json",
    "host-policy.json",
    "shares.json",
    "mcp-clients.json",
    "push-devices.json",
];

/// What else a person would miss, files and folders: named when a folder is
/// set aside ([`notes`]), and no help in telling which folder was in use,
/// because an engine makes several of them by itself.
const ALSO_THEIRS: &[&str] = &[
    // The config folder.
    "project-requests.json",
    "guidance",
    "ideas",
    "chats.json",
    "chats",
    "memory",
    // The app's.
    "server-identity.key",
    "server-identity.crt",
    "audit.jsonl",
    "serve-remote.json",
    "serve-web.json",
    "serve-mcp.json",
    "apns-key.json",
    "remote-ui-state.json",
    "remote-keys",
    "share-threads",
    "shell-cwds.json",
    "attachments.json",
    "left-off-visits.jsonl",
    "term-history",
    // The cache folder: messages nobody has read yet.
    "inbox",
];

/// How much a file or folder says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Content {
    /// Missing, empty, an empty `{}` or `[]`, or a registry with no projects:
    /// anything may take its place.
    Nothing,
    /// It parses and has a key, all of them off, zero or empty. A switch
    /// turned off is a choice, so it is never replaced or left out in silence;
    /// but a program can leave such a file with nothing of theirs in it, so it
    /// does not show which folder the person was using.
    Written,
    /// A person's.
    Data,
}

/// The [`DATA_FILES`] of `dir` that show it was in use.
fn data_in(dir: &Path) -> Vec<String> {
    DATA_FILES.iter().filter(|f| content(&dir.join(f)) == Content::Data).map(|f| f.to_string()).collect()
}

/// Everything in `dir` that a person could miss.
fn theirs_in(dir: &Path) -> Vec<String> {
    DATA_FILES.iter().chain(ALSO_THEIRS).filter(|f| content(&dir.join(f)) > Content::Nothing).map(|f| f.to_string()).collect()
}

/// One that cannot be read, or does not parse, is a person's until somebody
/// has looked.
fn content(p: &Path) -> Content {
    if p.is_dir() {
        return if has_a_file(p) { Content::Data } else { Content::Nothing };
    }
    let bytes = match std::fs::read(p) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Content::Nothing,
        Err(_) => return Content::Data,
    };
    let text = String::from_utf8_lossy(&bytes);
    if text.trim().is_empty() {
        return Content::Nothing;
    }
    if p.extension().is_some_and(|x| x == "json") {
        return match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(serde_json::Value::Object(o)) if o.is_empty() => Content::Nothing,
            Ok(serde_json::Value::Array(a)) if a.is_empty() => Content::Nothing,
            // The registry's own empty shell, and no other file's: opening to
            // no projects would look like everything was lost.
            Ok(v) if p.ends_with(crate::registry::FILE) && v["projects"].as_array().is_some_and(|a| a.is_empty()) => Content::Nothing,
            Ok(v) if !says_something(&v) => Content::Written,
            _ => Content::Data,
        };
    }
    let says = text.lines().any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    if says { Content::Data } else { Content::Nothing }
}

fn has_a_file(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return true };
    entries.flatten().any(|e| if real_dir(&e.path()) { has_a_file(&e.path()) } else { true })
}

/// Whether a value is more than an empty list, a version number or a switch
/// that is off.
fn says_something(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => o.values().any(says_something),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Bool(b) => *b,
        _ => false,
    }
}

/// Of two folders, whether the OLD one stays in use. It does when it has every
/// data file the new one has, which covers a new folder with none. The new one
/// does when that holds the other way round. When each has one the other
/// lacks, or both have the same, the one whose data was written last: that is
/// the program the person was using. With no such file in either, the same
/// question is asked of everything else of theirs.
fn in_use(legacy: &Path, new: &Path) -> bool {
    let (mut o, mut n) = (data_in(legacy), data_in(new));
    if o.is_empty() && n.is_empty() {
        (o, n) = (theirs_in(legacy), theirs_in(new));
    }
    let within = |a: &[String], b: &[String]| a.iter().all(|f| b.contains(f));
    match (within(&n, &o), within(&o, &n)) {
        (true, false) => true,
        (false, true) => false,
        _ if o.is_empty() => true,
        _ => written(legacy, &o) >= written(new, &n),
    }
}

/// When the newest of `files` in `dir` was written.
fn written(dir: &Path, files: &[String]) -> Option<std::time::SystemTime> {
    files.iter().filter_map(|f| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok()).max()
}

/// Whether the files of a folder mean something one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// They do (config, cache): what the folder in use lacks is brought over.
    Each,
    /// They do not: the app's folder holds one host's identity, the devices
    /// that pinned it and the log that vouches for them. Two hosts' halves are
    /// no host, so the folder in use is used as it is.
    Together,
}

/// The two steps a filesystem can refuse, given so a test can refuse them.
struct Steps<'a> {
    exchange: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    link: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
}

/// Move `legacy` to `new` and link `legacy` to it, when `legacy` is a real
/// folder. With something at `new` already, the module doc says what happens.
pub fn adopt(legacy: &Path, new: &Path, keep: Keep) -> Adopted {
    adopt_with(legacy, new, keep, &Steps { exchange: &exchange, link: &|to, at| std::os::unix::fs::symlink(to, at) })
}

fn adopt_with(legacy: &Path, new: &Path, keep: Keep, fs: &Steps) -> Adopted {
    let got = decide(legacy, new, keep, fs);
    // What this process uses from here on ([`pick`]).
    if matches!(got, Adopted::Moved { .. } | Adopted::Settled { .. } | Adopted::AlreadyLinked) {
        picked().insert((legacy.into(), new.into()), look(legacy, new));
    }
    got
}

fn decide(legacy: &Path, new: &Path, keep: Keep, fs: &Steps) -> Adopted {
    // Asked first, without the lock: every start after the first ends here.
    if !real_dir(legacy) {
        return if is_link(legacy) { Adopted::AlreadyLinked } else { Adopted::Nothing };
    }
    if let Err(refused) = guard(legacy, new) {
        return refused;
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
    // An interrupted move's link leads to itself: go on from there.
    let ours = std::fs::read_link(new).is_ok_and(|t| t == target);
    // `remove_dir` refuses a folder with anything in it.
    let taken = !ours && std::fs::symlink_metadata(new).is_ok() && !(real_dir(new) && std::fs::remove_dir(new).is_ok());
    if taken {
        settle(legacy, new, &target, keep, fs)
    } else {
        move_and_link(legacy, new, &target, fs)
    }
}

fn move_and_link(legacy: &Path, new: &Path, target: &Path, fs: &Steps) -> Adopted {
    match leave_a_link(legacy, new, target, fs) {
        Ok(()) => Adopted::Moved { link: true, note: None },
        Err(Unlinked::Undone(e)) => Adopted::Failed(e),
        Err(Unlinked::Split(e)) => Adopted::Moved { link: false, note: Some(e) },
    }
}

enum Unlinked {
    /// `from` is where it was.
    Undone(String),
    /// `from` is at `to`, and nothing is at its old path.
    Split(String),
}

/// Put the folder `from` at `to` and a link reading `target` at `from`, in one
/// step where the filesystem has one. Nothing is at `to`, but perhaps the link
/// an interrupted start left there.
fn leave_a_link(from: &Path, to: &Path, target: &Path, fs: &Steps) -> Result<(), Unlinked> {
    let undone = |e: io::Error, p: &Path| Unlinked::Undone(format!("{}: {e}", p.display()));
    if !is_link(to) {
        (fs.link)(target, to).map_err(|e| undone(e, to))?;
    }
    let Err(e) = (fs.exchange)(from, to) else { return Ok(()) };
    // Not exchanged: the link leads nowhere, so it goes either way.
    std::fs::remove_file(to).map_err(|e| undone(e, to))?;
    if !no_exchange_here(&e) {
        return Err(Unlinked::Undone(e.to_string()));
    }
    std::fs::rename(from, to).map_err(|e| undone(e, from))?;
    let Err(e) = (fs.link)(target, from) else { return Ok(()) };
    // No link: put it back, or an older build would start an empty folder at
    // the old path and the two would part.
    let e = format!("could not link {}: {e}", from.display());
    Err(match std::fs::rename(to, from) {
        Ok(()) => Unlinked::Undone(e),
        Err(back) => Unlinked::Split(format!("{e}, and could not move it back: {back}")),
    })
}

/// Both names are taken: end with the folder that holds the person's data at
/// `new`, a link at `legacy`, and the other beside them. Every step leaves
/// both folders whole or reachable, so a start that dies here is finished by
/// the next: what was brought over is no longer in the way, and the choice
/// comes out the same.
fn settle(legacy: &Path, new: &Path, target: &Path, keep: Keep, fs: &Steps) -> Adopted {
    // Somebody's own link at the new name: their folder is not ours to sort.
    let keep = if is_link(new) || !new.is_dir() { Keep::Together } else { keep };
    let old_won = !new.is_dir() || in_use(legacy, new);
    let (winner, loser) = if old_won { (legacy, new) } else { (new, legacy) };
    let brought = if keep == Keep::Each { fill_empty(loser, winner, fs) + bring_over(loser, winner) } else { 0 };
    let clash = theirs_in(loser);
    // The link a start that died here left is where to go on from.
    let Some(aside) = free_name(new, (!old_won).then_some(target)) else {
        return Adopted::Failed(format!("no free name beside {} to set a folder aside", new.display()));
    };
    if old_won {
        if let Err(e) = std::fs::rename(new, &aside) {
            return Adopted::Failed(format!("{}: {e}", new.display()));
        }
        match move_and_link(legacy, new, target, fs) {
            Adopted::Moved { link: true, .. } => {}
            other => {
                // As it was, unless the new name is in use after all.
                if std::fs::symlink_metadata(new).is_err() {
                    let _ = std::fs::rename(&aside, new);
                }
                return other;
            }
        }
    } else if let Err(Unlinked::Undone(e) | Unlinked::Split(e)) = leave_a_link(legacy, &aside, target, fs) {
        return Adopted::Failed(e);
    }
    // Empty once everything was brought over; anything else stays.
    let gone = real_dir(&aside) && std::fs::remove_dir(&aside).is_ok();
    Adopted::Settled { old_won, brought, aside: (!gone).then_some(aside), clash }
}

/// A file that says [`Content::Nothing`] in `to` and is not in `from`
/// changes places with it. Any other was somebody's choice.
fn fill_empty(from: &Path, to: &Path, fs: &Steps) -> usize {
    DATA_FILES
        .iter()
        .map(|f| (from.join(f), to.join(f)))
        .filter(|(src, dst)| dst.is_file() && content(dst) == Content::Nothing && content(src) > Content::Nothing && (fs.exchange)(src, dst).is_ok())
        .count()
}

/// Move into `to` what `from` has and it lacks, folder by folder. Nothing is
/// overwritten: a name both have stays where it is. How many entries moved.
fn bring_over(from: &Path, to: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(from) else { return 0 };
    let mut n = 0;
    for e in entries.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if std::fs::symlink_metadata(&dst).is_err() {
            n += usize::from(std::fs::rename(&src, &dst).is_ok());
        } else if real_dir(&src) && real_dir(&dst) {
            n += bring_over(&src, &dst);
            let _ = std::fs::remove_dir(&src); // only once it is empty
        }
    }
    n
}

const ASIDE: &str = ".set-aside";

/// `<new>.set-aside`, or that with a number while it is taken; a link there
/// that reads `ours` counts as free.
fn free_name(new: &Path, ours: Option<&Path>) -> Option<PathBuf> {
    let name = new.file_name()?.to_str()?;
    (1..100)
        .map(|i| new.with_file_name(if i == 1 { format!("{name}{ASIDE}") } else { format!("{name}{ASIDE}-{i}") }))
        .find(|p| std::fs::symlink_metadata(p).is_err() || ours.is_some_and(|o| std::fs::read_link(p).is_ok_and(|t| t == o)))
}

/// What the person should know about these two names, read from the disk: a
/// folder set aside that holds data of theirs, or two folders in place at
/// once with data in the one that is not in use. Gone once they have moved or
/// removed it.
pub fn notes(legacy: &Path, new: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let used = pick(legacy, new);
    let other = if used == new { legacy } else { new };
    if other.is_dir() && !one_folder(legacy, new) {
        let has = theirs_in(other);
        if !has.is_empty() {
            out.push(note(other, &used, &has));
        }
    }
    let prefix = new.file_name().and_then(|n| n.to_str()).map(|n| format!("{n}{ASIDE}"));
    let beside = new.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten();
    let mut asides: Vec<PathBuf> =
        beside.filter(|e| prefix.as_ref().is_some_and(|p| e.file_name().to_string_lossy().starts_with(p.as_str()))).map(|e| e.path()).collect();
    asides.sort();
    for a in asides.into_iter().filter(|a| !one_folder(a, &used)) {
        let has = theirs_in(&a);
        if !has.is_empty() {
            out.push(note(&a, &used, &has));
        }
    }
    out
}

fn note(unused: &Path, used: &Path, has: &[String]) -> String {
    format!(
        "Two folders held Riverpup's data. {} is in use. {} is not, and nothing in it was changed; it holds {}. If something is missing, it is there.",
        used.display(),
        unused.display(),
        has.join(", ")
    )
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

/// Both paths absolute and different; a build that may move them; and, while a
/// test has forbidden real writes (`registry::forbid_real_writes`) or in this
/// crate's own tests, under the temp dir: a test that reached the user's own
/// folders would MOVE them.
fn guard(legacy: &Path, new: &Path) -> Result<(), Adopted> {
    if !legacy.is_absolute() || !new.is_absolute() || legacy == new {
        return Err(Adopted::Failed(format!("refused: {} and {} must be two absolute paths", legacy.display(), new.display())));
    }
    // Not the spelling: `HOME` may be a link, or lead through one.
    if account_home().is_some_and(|home| within_home(legacy, &home) || within_home(new, &home)) {
        may_move_here().map_err(|why| Adopted::Left(why.into()))?;
    }
    if cfg!(test) || crate::registry::real_writes_forbidden() {
        let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let under = |p: &Path| {
            let p = p.parent().and_then(|d| std::fs::canonicalize(d).ok()).unwrap_or_else(|| p.to_path_buf());
            p.starts_with(&tmp) || p.starts_with(std::env::temp_dir())
        };
        if !under(legacy) || !under(new) {
            return Err(Adopted::Failed(format!(
                "refused: a test reached a folder outside the temp dir ({}); give the entry point a throwaway HOME",
                legacy.display()
            )));
        }
    }
    Ok(())
}

/// Whether `p` is under `home`, as written or where its folder really is: by
/// what the folders are, so no spelling of either (a link, `..`, another case
/// on a Mac's disk) makes one home look like another.
fn within_home(p: &Path, home: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let id = |d: &Path| std::fs::metadata(d).ok().map(|m| (m.dev(), m.ino()));
    let real = p.parent().and_then(|d| std::fs::canonicalize(d).ok());
    p.starts_with(home) || id(home).is_some_and(|h| p.ancestors().chain(real.iter().flat_map(|r| r.ancestors())).any(|a| id(a) == Some(h)))
}

/// The tag this build was released under: release.yml and install.sh's source
/// build set it, and nothing else does.
const RELEASE_TAG: &str = match option_env!("RIVERPUP_RELEASE_TAG") {
    Some(t) if !t.is_empty() => t,
    _ => "none",
};
const PREFIX: &str = "\0RIVERPUP_RELEASE_TAG=";
const MARK_LEN: usize = PREFIX.len() + RELEASE_TAG.len() + 1;
/// The tag as a record release.yml can read out of the finished binary: one
/// that did not know its tag would never move anybody's folders.
static MARK: [u8; MARK_LEN] = {
    let (mut m, mut i) = ([0; MARK_LEN], 0);
    while i < MARK_LEN - 1 {
        m[i] = if i < PREFIX.len() { PREFIX.as_bytes()[i] } else { RELEASE_TAG.as_bytes()[i - PREFIX.len()] };
        i += 1;
    }
    m
};

fn release_tag() -> &'static str {
    // Read from the record, so that no linker drops it.
    let m = std::hint::black_box(&MARK);
    std::str::from_utf8(&m[PREFIX.len()..MARK_LEN - 1]).unwrap_or("")
}

/// Whether this process may move folders in the account's own home.
pub fn may_move_here() -> Result<(), &'static str> {
    // The file itself, not the link `make install` leaves to it.
    let exe = std::env::current_exe().and_then(std::fs::canonicalize).unwrap_or_default();
    may_move(&exe, release_tag())
}

/// Only a release does, and not from a cargo target folder either: any other
/// build is somebody's work in progress, wherever it was copied to.
fn may_move(exe: &Path, tag: &str) -> Result<(), &'static str> {
    if tag != concat!("v", env!("CARGO_PKG_VERSION")) {
        return Err("this build is not a release, and only a release moves the account's own folders");
    }
    if a_checkouts_build(exe) {
        return Err("this is a build in a cargo target folder, which moves nothing in the account's own home");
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
    use super::{notes as notes_here, pick as pick_here, *};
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
    /// The steps with this exchange and a link that works.
    fn no(exchange: &dyn Fn(&Path, &Path) -> io::Result<()>) -> Steps<'_> {
        Steps { exchange, link: &|to, at| std::os::unix::fs::symlink(to, at) }
    }
    /// What a process started now would say; the ones before it do not count.
    fn pick(old: &Path, new: &Path) -> PathBuf {
        picked().remove(&(old.into(), new.into()));
        pick_here(old, new)
    }
    fn notes(old: &Path, new: &Path) -> Vec<String> {
        picked().remove(&(old.into(), new.into()));
        notes_here(old, new)
    }
    const DONE: Adopted = Adopted::Moved { link: true, note: None };

    #[test]
    fn a_real_old_folder_is_moved_and_its_old_path_reaches_the_same_files() {
        let (_t, old, new) = old_install("move");
        let held = fs::File::open(old.join("projects.json")).unwrap();
        assert_eq!(adopt(&old, &new, Keep::Each), DONE);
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
        assert_eq!(adopt(&old, &new, Keep::Each), Adopted::AlreadyLinked);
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
        let died = std::panic::catch_unwind(|| adopt_with(&old, &new, Keep::Each, &no(&|_, _| panic!("killed here"))));
        assert!(died.is_err());
        assert!(is_link(&new) && !new.exists(), "a link to itself");
        assert!(real_dir(&old));
        assert_eq!(pick(&old, &new), old, "readers stay on the old folder");
        assert_eq!(adopt(&old, &new, Keep::Each), DONE);
        moved(&old, &new);
        assert_eq!(pick(&old, &new), new);
    }

    #[test]
    fn a_refused_exchange_leaves_the_old_folder_in_use_and_no_link_behind() {
        let (_t, old, new) = old_install("refused");
        let got = adopt_with(&old, &new, Keep::Each, &no(&|_, _| Err(io::Error::from_raw_os_error(libc::EPERM))));
        assert!(matches!(got, Adopted::Failed(_)), "{got:?}");
        assert!(got.line(&old, &new).unwrap().contains("still using"));
        assert!(real_dir(&old) && fs::symlink_metadata(&new).is_err());
        assert_eq!(pick(&old, &new), old);
        assert_eq!(adopt(&old, &new, Keep::Each), DONE, "the next start tries again");
        moved(&old, &new);
    }

    #[test]
    fn with_no_exchange_it_is_a_rename_and_then_a_link() {
        for code in [libc::ENOTSUP, libc::EINVAL, libc::ENOSYS] {
            let (_t, old, new) = old_install("plain");
            assert_eq!(adopt_with(&old, &new, Keep::Each, &no(&|_, _| Err(io::Error::from_raw_os_error(code)))), DONE);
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
                            adopt(&old, &new, Keep::Each)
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
        assert_eq!(adopt(&old, &new, Keep::Each), Adopted::Nothing);
        assert!(!new.exists() && fs::symlink_metadata(&old).is_err(), "no folder is made");
        assert_eq!(pick(&old, &new), new, "the first write makes the new one");
        // A plain file where the old folder would be is not a folder of ours.
        fs::write(&old, "x").unwrap();
        assert_eq!(adopt(&old, &new, Keep::Each), Adopted::Nothing);
        assert_eq!(fs::read_to_string(&old).unwrap(), "x");
    }

    #[test]
    fn an_empty_new_folder_does_not_stand_in_the_way() {
        let (_t, old, new) = old_install("empty");
        fs::create_dir_all(&new).unwrap();
        assert_eq!(adopt(&old, &new, Keep::Each), DONE);
        moved(&old, &new);
    }

    #[test]
    fn a_persons_own_link_at_the_old_path_is_followed_and_never_moved() {
        let t = scratch("link");
        let (old, new, elsewhere) = (t.0.join("worktrees"), t.0.join("riverpup"), t.0.join("mine"));
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &old).unwrap();
        assert_eq!(adopt(&old, &new, Keep::Each), Adopted::AlreadyLinked);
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
    }

    #[test]
    fn a_path_outside_the_temp_dir_is_refused_under_test() {
        let home = PathBuf::from("/Users/nobody-here/.config");
        let got = guard(&home.join("worktrees"), &home.join("riverpup")).unwrap_err();
        assert!(matches!(&got, Adopted::Failed(e) if e.contains("outside the temp dir")), "{got:?}");
        assert!(matches!(guard(Path::new("rel/a"), Path::new("/tmp/b")), Err(Adopted::Failed(_))));
    }

    // ── both names taken ───────────────────────────────────────────────────

    /// The new name is a real folder holding `files` (name, content).
    fn taken(new: &Path, files: &[(&str, &str)]) {
        fs::create_dir_all(new).unwrap();
        for (f, text) in files {
            fs::create_dir_all(new.join(f).parent().unwrap()).unwrap();
            fs::write(new.join(f), text).unwrap();
        }
    }
    fn read(p: PathBuf) -> String {
        fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// The review of #824, item 1: a script's scratch folder, or a config file
    /// written from the README before updating, took the new name, and the app
    /// opened with no projects.
    #[test]
    fn a_new_folder_without_the_persons_data_never_wins_over_one_with_it() {
        for keep in [Keep::Each, Keep::Together] {
            for stray in ["sandbox/x.log", "serve.log", "ui-state.json", "devices.json"] {
                let (_t, old, new) = old_install("stray");
                taken(&new, &[(stray, if stray.ends_with("json") { r#"{"version":1,"devices":[]}"# } else { "x" })]);
                assert_eq!(pick(&old, &new), old, "{stray}: a reader before the move");
                let got = adopt(&old, &new, keep);
                // Left out, a file with a key in it is said, whatever it says.
                let said = usize::from(keep == Keep::Together && stray.ends_with("json"));
                assert!(matches!(&got, Adopted::Settled { old_won: true, clash, .. } if clash.len() == said), "{stray}: {got:?}");
                moved(&old, &new);
                assert_eq!(pick(&old, &new), new);
                assert_eq!(notes(&old, &new).len(), said);
                // What was there is still somewhere.
                let kept = if keep == Keep::Each { new.join(stray) } else { t_aside(&new).join(stray) };
                assert!(kept.is_file(), "{}", kept.display());
            }
        }
    }
    fn t_aside(new: &Path) -> PathBuf {
        new.with_file_name(format!("{}.set-aside", new.file_name().unwrap().to_str().unwrap()))
    }

    #[test]
    fn what_does_not_collide_is_brought_over_and_what_does_is_kept_and_said() {
        let (_t, old, new) = old_install("merge");
        fs::write(old.join("config.toml"), "[model]\npi = \"a\"\n").unwrap();
        taken(&new, &[("config.toml", "[model]\npi = \"b\"\n"), ("planning.json", "{\"a\":\"full\"}"), ("inbox/new.json", "{}")]);
        let got = adopt(&old, &new, Keep::Each);
        // Neither has all of the other's data, and the new one was written last.
        let Adopted::Settled { old_won: false, aside: Some(aside), clash, .. } = &got else { panic!("{got:?}") };
        assert_eq!(clash, &["config.toml"]);
        assert_eq!(got.level(), "warn");
        moved(&old, &new);
        assert_eq!(read(new.join("config.toml")), "[model]\npi = \"b\"\n");
        assert_eq!(read(aside.join("config.toml")), "[model]\npi = \"a\"\n", "nothing overwritten, nothing deleted");
        assert!(new.join("inbox/new.json").is_file() && new.join("planning.json").is_file());
        let said = notes(&old, &new);
        assert!(said.len() == 1 && said[0].contains("config.toml") && said[0].contains(&aside.display().to_string()), "{said:?}");
        // It stays settled, and the note goes with the folder.
        assert_eq!(adopt(&old, &new, Keep::Each), Adopted::AlreadyLinked);
        fs::remove_dir_all(aside).unwrap();
        assert!(notes(&old, &new).is_empty());
    }

    /// The app's folder: one host's identity never lands beside another's
    /// devices, whichever wins.
    #[test]
    fn the_apps_files_are_never_mixed() {
        for old_newer in [true, false] {
            let (_t, old, new) = old_install("apart");
            fs::write(old.join("server-identity.key"), "OLD").unwrap();
            fs::write(old.join("devices.json"), r#"{"devices":["old"]}"#).unwrap();
            taken(&new, &[("devices.json", r#"{"devices":["new"]}"#), ("web-passkeys.json", "[1]")]);
            let late = std::time::SystemTime::now() + Duration::from_secs(60);
            let f = if old_newer { &old } else { &new }.join("devices.json");
            fs::File::options().write(true).open(f).unwrap().set_modified(late).unwrap();
            let got = adopt(&old, &new, Keep::Together);
            assert!(matches!(&got, Adopted::Settled { old_won, brought: 0, aside: Some(_), clash } if *old_won == old_newer && !clash.is_empty()), "{got:?}");
            assert_eq!(new.join("server-identity.key").exists(), old_newer);
            assert_eq!(new.join("web-passkeys.json").exists(), !old_newer);
            assert!(is_link(&old) && t_aside(&new).is_dir());
            assert_eq!(notes(&old, &new).len(), 1, "both held data, so it is said");
        }
    }

    /// Everything the old one has and more: a 1.0 in use, beside a folder an
    /// older build made again.
    #[test]
    fn the_new_folder_wins_when_it_has_all_the_old_one_has() {
        let (_t, old, new) = old_install("ahead");
        taken(&new, &[("projects.json", "[1,2]"), ("workspaces.json", "[3]")]);
        fs::File::options().write(true).open(old.join("projects.json")).unwrap().set_modified(std::time::SystemTime::now() + Duration::from_secs(60)).unwrap();
        assert_eq!(pick(&old, &new), new);
        assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Settled { old_won: false, .. }));
        assert_eq!(read(new.join("projects.json")), "[1,2]");
        assert_eq!(read(t_aside(&new).join("projects.json")), "[1]");
        // A second one finds another name.
        fs::remove_file(&old).unwrap();
        taken(&old, &[("projects.json", "[9]")]);
        assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Settled { old_won: false, .. }));
        assert_eq!(read(new.with_file_name("riverpup.set-aside-2").join("projects.json")), "[9]");
        assert_eq!(notes(&old, &new).len(), 2);
    }

    #[test]
    fn a_settling_cut_off_anywhere_is_finished_by_the_next_start() {
        for newer in ["old", "new"] {
            for no_exchange in [false, true] {
                let (_t, old, new) = old_install("cutboth");
                taken(&new, &[("workspaces.json", "[2]"), ("inbox/b.json", "{}")]);
                let f = if newer == "old" { old.join("projects.json") } else { new.join("workspaces.json") };
                fs::File::options().write(true).open(f).unwrap().set_modified(std::time::SystemTime::now() + Duration::from_secs(60)).unwrap();
                let die = |_: &Path, _: &Path| -> io::Result<()> { panic!("killed here") };
                let none = |_: &Path, _: &Path| Err(io::Error::from_raw_os_error(libc::ENOTSUP));
                let link = |to: &Path, at: &Path| std::os::unix::fs::symlink(to, at);
                let steps = if no_exchange { Steps { exchange: &none, link: &die } } else { Steps { exchange: &die, link: &link } };
                assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adopt_with(&old, &new, Keep::Each, &steps))).is_err());
                let used = pick(&old, &new);
                assert_eq!(read(used.join("projects.json")), "[1]", "{newer}: a reader in between has it all");
                assert_eq!(read(used.join("workspaces.json")), "[2]");
                adopt(&old, &new, Keep::Each);
                moved(&old, &new);
                assert_eq!(read(new.join("workspaces.json")), "[2]");
                assert!(new.join("inbox/b.json").is_file());
                assert!(notes(&old, &new).is_empty());
            }
        }
    }

    #[test]
    fn an_empty_project_list_is_not_kept_over_a_real_one() {
        let (_t, old, new) = old_install("emptylist");
        taken(&new, &[("projects.json", "[]"), ("workspaces.json", "[3]")]);
        assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Settled { .. }));
        moved(&old, &new);
        assert_eq!(read(new.join("projects.json")), "[1]");
        assert_eq!(read(new.join("workspaces.json")), "[3]");
        assert!(notes(&old, &new).is_empty(), "nothing with data was left out");
    }

    /// A registry with no projects is what removing the last one leaves, and
    /// opening to it would look like everything was lost. The registry alone:
    /// any other file with a key in it stays.
    #[test]
    fn a_registry_with_no_projects_is_filled_from_the_other_folder() {
        const REAL: &str = r#"{"version":1,"projects":[{"root":"/r","name":"r"}]}"#;
        for (file, theirs, empty, filled) in [
            ("projects.json", REAL, r#"{"version":1,"projects":[]}"#, true),
            ("projects.json", REAL, r#"{"version":1}"#, false),
            ("projects.json", REAL, r#"{"version":1,"projects":null}"#, false),
            ("workspaces.json", r#"{"workspaces":[{"id":"a"}]}"#, r#"{"version":1,"workspaces":[]}"#, false),
            ("planning.json", r#"{"projects":["x"]}"#, r#"{"projects":[]}"#, false),
        ] {
            let (_t, old, new) = old_install("registry");
            fs::write(old.join(file), theirs).unwrap();
            taken(&new, &[(file, empty), ("projects.json", if file == "projects.json" { empty } else { "[1]" }), ("skills.json", r#"{"a":"b"}"#)]);
            late(&new.join("skills.json"));
            assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Settled { old_won: false, .. }), "{file} {empty}");
            assert_eq!(read(new.join(file)), if filled { theirs } else { empty }, "{file}");
            assert_eq!(notes(&old, &new).is_empty(), filled, "{file} {empty}: said unless it was filled in");
        }
    }

    /// A person's own link at the old path (a dotfiles repository), with the
    /// README's config file at the new one.
    #[test]
    fn a_persons_link_with_the_data_is_read_over_a_new_folder_without_it() {
        let t = scratch("dotfiles");
        let (old, new, mine) = (t.0.join("worktrees"), t.0.join("riverpup"), t.0.join("dotfiles"));
        taken(&mine, &[("projects.json", "[1]"), ("config.toml", "a = 1")]);
        std::os::unix::fs::symlink(&mine, &old).unwrap();
        taken(&new, &[("config.toml", "b = 1")]);
        assert_eq!(adopt(&old, &new, Keep::Each), Adopted::AlreadyLinked, "never moved");
        assert_eq!(pick(&old, &new), old);
        let said = notes(&old, &new);
        assert!(said.len() == 1 && said[0].contains(&format!("{} is not", new.display())), "{said:?}");
        // Their link to the new folder itself is one folder, by any path.
        fs::remove_file(&old).unwrap();
        std::os::unix::fs::symlink(&new, &old).unwrap();
        assert_eq!(pick(&old, &new), new);
        assert!(notes(&old, &new).is_empty());
    }

    #[test]
    fn a_file_or_a_dangling_link_at_the_new_name_is_set_aside() {
        for link in [false, true] {
            let (t, old, new) = old_install("notadir");
            if link { std::os::unix::fs::symlink(t.0.join("gone"), &new).unwrap() } else { fs::write(&new, "x").unwrap() }
            assert_eq!(pick(&old, &new), old);
            assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Settled { old_won: true, aside: Some(_), .. }));
            moved(&old, &new);
            assert!(fs::symlink_metadata(t_aside(&new)).is_ok());
        }
    }

    /// Item 8: a link that cannot be made leaves the folder where it was,
    /// never one path moved and the other empty.
    #[test]
    fn with_no_exchange_a_link_that_fails_puts_the_folder_back() {
        let (_t, old, new) = old_install("nolink");
        let calls = std::cell::Cell::new(0);
        let steps = Steps {
            exchange: &|_, _| Err(io::Error::from_raw_os_error(libc::ENOTSUP)),
            link: &|to, at| {
                calls.set(calls.get() + 1);
                if calls.get() == 1 { std::os::unix::fs::symlink(to, at) } else { Err(io::Error::from_raw_os_error(libc::EPERM)) }
            },
        };
        let got = adopt_with(&old, &new, Keep::Each, &steps);
        assert!(matches!(&got, Adopted::Failed(e) if e.contains("could not link")), "{got:?}");
        assert!(real_dir(&old) && fs::symlink_metadata(&new).is_err());
        assert_eq!(pick(&old, &new), old);
        assert_eq!(adopt(&old, &new, Keep::Each), DONE);
        moved(&old, &new);
    }

    #[test]
    fn a_file_says_nothing_only_when_it_is_empty() {
        use Content::{Data, Nothing, Written};
        let t = scratch("says");
        for (name, text, want) in [
            ("projects.json", "[]", Nothing),
            ("projects.json", "[{\"root\":\"/r\"}]", Data),
            ("projects.json", "{not json", Data),
            ("projects.json", " \n", Nothing),
            ("devices.json", "{\"version\":2,\"seq\":4,\"devices\":[]}", Written),
            ("devices.json", "{\"version\":2,\"devices\":[{\"n\":1,\"id\":\"a\"}]}", Data),
            ("ui-state.json", "{}", Nothing),
            ("ui-state.json", "{\"wake_main\":false}", Written),
            ("ui-state.json", "{\"theme\":\"nord\"}", Data),
            ("config.toml", "# [model]\n\n", Nothing),
            ("config.toml", "[model]\n", Data),
        ] {
            fs::write(t.0.join(name), text).unwrap();
            assert_eq!(content(&t.0.join(name)), want, "{name}: {text}");
        }
        assert_eq!(content(&t.0.join("none.json")), Nothing);
    }

    // ── the second review's ────────────────────────────────────────────────

    /// A switch turned OFF is a choice: another folder's ON never takes its
    /// place, and what was left out is said.
    #[test]
    fn a_setting_turned_off_is_not_an_empty_file() {
        for off in [r#"{"wake_main":false}"#, r#"{"limit":0}"#, r#"{"name":""}"#, r#"{"a":{"b":[]}}"#, r#"{"a":null}"#] {
            let (_t, old, new) = old_install("off");
            fs::write(old.join("planning.json"), r#"{"wake_main":true,"name":"x"}"#).unwrap();
            taken(&new, &[("planning.json", off), ("projects.json", "[1]"), ("workspaces.json", "[3]")]);
            late(&new.join("workspaces.json"));
            assert!(matches!(adopt(&old, &new, Keep::Each), Adopted::Settled { old_won: false, .. }), "{off}");
            assert_eq!(read(new.join("planning.json")), off);
            assert!(notes(&old, &new).iter().any(|n| n.contains("planning.json")), "{off}");
        }
        // An empty file says nothing, and is filled.
        for empty in ["", " \n", "{}", "[]"] {
            let (_t, old, new) = old_install("blank");
            fs::write(old.join("planning.json"), r#"{"wake_main":false}"#).unwrap();
            taken(&new, &[("planning.json", empty), ("projects.json", "[1]"), ("workspaces.json", "[3]")]);
            late(&new.join("workspaces.json"));
            adopt(&old, &new, Keep::Each);
            assert_eq!(read(new.join("planning.json")), r#"{"wake_main":false}"#, "{empty:?}");
        }
    }
    fn late(f: &Path) {
        let t = std::time::SystemTime::now() + Duration::from_secs(60);
        fs::File::options().write(true).open(f).unwrap().set_modified(t).unwrap();
    }

    /// Whatever of theirs is in the folder set aside, it is said.
    #[test]
    fn a_folder_set_aside_is_named_for_anything_of_the_persons() {
        for theirs in [
            "chats.json", "server-identity.key", "server-identity.crt", "audit.jsonl", "serve-remote.json", "serve-web.json", "serve-mcp.json",
            "shell-cwds.json", "attachments.json", "project-requests.json", "guidance/rules.md", "ideas/a.md", "share-threads/x.jsonl", "remote-keys/k.pem",
        ] {
            let (_t, old, new) = old_install("theirs");
            taken(&new, &[(theirs, if theirs.ends_with(".json") { r#"{"on":false}"# } else { "x" })]);
            assert!(matches!(adopt(&old, &new, Keep::Together), Adopted::Settled { old_won: true, .. }), "{theirs}");
            let said = notes(&old, &new);
            assert!(said.len() == 1 && said[0].contains(theirs.split('/').next().unwrap()), "{theirs}: {said:?}");
        }
        // Not for what a program makes again, nor for an empty folder.
        let (_t, old, new) = old_install("remade");
        taken(&new, &[("serve.log", "x"), ("serve.json", r#"{"pid":1}"#), ("viewer/a.js", "x"), ("window-state.json", r#"{"w":1}"#)]);
        fs::create_dir_all(new.join("ideas")).unwrap();
        adopt(&old, &new, Keep::Together);
        assert!(notes(&old, &new).is_empty());
    }

    /// An older app at work in the folder that is not in use never moves a
    /// running engine to it.
    #[test]
    fn a_process_keeps_the_folder_it_started_with() {
        let (_t, old, new) = old_install("steady");
        taken(&new, &[("projects.json", "[2]")]);
        late(&new.join("projects.json"));
        assert_eq!(pick_here(&old, &new), new);
        fs::write(old.join("workspaces.json"), "[3]").unwrap();
        assert_eq!(pick_here(&old, &new), new, "the older app wrote more");
        // The move itself is what changes the answer.
        let (_t, old, new) = old_install("steady2");
        assert_eq!(pick_here(&old, &new), old);
        assert_eq!(adopt(&old, &new, Keep::Each), DONE);
        assert_eq!(pick_here(&old, &new), new);
    }

    /// `HOME` spelled through a link is the same home, and so is a config
    /// folder kept somewhere else and linked from it.
    #[test]
    fn a_home_spelled_through_a_link_is_the_same_home() {
        let t = scratch("spelled");
        let (home, alias, away) = (t.0.join("home"), t.0.join("alias"), t.0.join("away"));
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::create_dir_all(&away).unwrap();
        std::os::unix::fs::symlink(&home, &alias).unwrap();
        std::os::unix::fs::symlink(&away, home.join(".cache")).unwrap();
        for p in [home.join(".config/worktrees"), alias.join(".config/worktrees"), home.join(".cache/worktrees"), alias.join(".config/../.config/riverpup")] {
            assert!(within_home(&p, &home), "{}", p.display());
            assert!(within_home(&p, &alias), "the account's own home may be the link: {}", p.display());
        }
        assert!(!within_home(&away.join("worktrees"), &home));
        assert!(!within_home(&t.0.join("home2/.config/worktrees"), &home));
    }

    // ── who may move ───────────────────────────────────────────────────────

    #[test]
    fn only_a_release_outside_a_checkout_moves_the_accounts_folders() {
        let tag = concat!("v", env!("CARGO_PKG_VERSION"));
        let installed = Path::new("/Users/x/.local/bin/riverpup");
        assert_eq!(may_move(installed, tag), Ok(()));
        // A bundle built into a scratch folder, a staged sidecar, `cp`.
        for not in ["none", "", "v0.0.1", "true"] {
            assert!(may_move(installed, not).is_err(), "{not:?}");
        }
        assert!(may_move(Path::new("/r/target/release/riverpup"), tag).is_err());
        // This test binary is no release, and the account's home is refused to it.
        let home = account_home().expect("an account has a home");
        // Asked of the guard alone, with names that do not exist: a test that
        // ran the move on a real folder would be the harm it is about.
        let got = guard(&home.join(".config/wt-no-such-old"), &home.join(".config/wt-no-such-new")).unwrap_err();
        assert!(matches!(&got, Adopted::Left(why) if why.contains("only a release")), "{got:?}");
        assert_eq!(got.level(), "info");
    }

    /// `make install` leaves a link to the build in the checkout: the link's
    /// own path says nothing about where the program is from.
    #[test]
    fn a_link_to_a_checkouts_build_is_a_checkouts_build() {
        let src = include_str!("dirmove.rs");
        let body = &src[src.find("pub fn may_move_here").unwrap()..];
        assert!(body[..body.find("\n}\n").unwrap()].contains("current_exe().and_then(std::fs::canonicalize)"));
    }
}
