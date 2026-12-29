//! What removing a place, or leaving its HEAD, would lose: commits that no
//! branch, tag or remote-tracking ref has. One rule for every removal and for
//! `switch`.
//!
//! It goes by the worktree's REGISTRATION (`git worktree list` and the admin
//! folder behind it), never by a git run inside the place: with the place's
//! `.git` file gone, that git answers for the repository around it.
//!
//! Commits that only a reflog reaches are not counted.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::git;
use crate::project::Project;

/// A place as git has it registered.
pub struct Registered {
    /// As git spells it, which on a disk that ignores case need not be how it
    /// was asked for.
    pub path: String,
    /// The commit it stands on; `None` before the first one.
    pub head: Option<String>,
    /// `None` on a detached HEAD, which a rebase is too.
    pub branch: Option<String>,
    /// `<common>/worktrees/<id>`; `None` for the main checkout.
    pub admin: Option<PathBuf>,
    pub link: Link,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    Good,
    /// Its `.git` file is gone.
    NoGitFile,
    /// The folder, or the whole project, was moved: git lists the place at a
    /// path that is not there.
    Moved,
}

fn hex_id(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() >= 40 && s.bytes().all(|b| b.is_ascii_hexdigit()) && s.bytes().any(|b| b != b'0')).then(|| s.to_string())
}

fn first_line(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()?.lines().next().map(|l| l.trim().to_string()).filter(|l| !l.is_empty())
}

/// The `<worktree>/.git` an admin folder names (relative ones are its own).
fn named_by(admin: &Path) -> Option<PathBuf> {
    first_line(&admin.join("gitdir")).map(|t| admin.join(t))
}

/// `p` with its `..`s resolved. It need not be there: its folder is what is
/// asked, and where that is gone too the `..`s go by name.
fn settled(p: &Path) -> PathBuf {
    if let (Some(dir), Some(name)) = (p.parent().and_then(|d| std::fs::canonicalize(d).ok()), p.file_name()) {
        return dir.join(name);
    }
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// The admin folder's name in the `.git` file of the folder `dir`.
fn admin_named_in(dir: &Path) -> Option<std::ffi::OsString> {
    let text = first_line(&dir.join(".git"))?;
    Some(Path::new(text.strip_prefix("gitdir:")?.trim()).file_name()?.to_owned())
}

fn id_of(p: &Path) -> Option<(u64, u64)> {
    std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()))
}

impl Registered {
    /// The registration of the worktree at `dir`. `Ok(None)`: git has none.
    /// `Err`: git could not say, which is not the same.
    pub fn at(p: &Project, dir: &str) -> Result<Option<Registered>, String> {
        let out = git::git(&p.main_root, &["worktree", "list", "--porcelain"]).map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(git::why(&out));
        }
        let listed = parse(&String::from_utf8_lossy(&out.stdout));
        // A link in the place's stead is not the place it leads to.
        let real = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir());
        let same = |path: &str| real && id_of(Path::new(dir)).is_some_and(|i| id_of(Path::new(path)) == Some(i));
        let found = listed.iter().find(|r| r.0 == dir).or_else(|| listed.iter().find(|r| same(&r.0)));
        if let Some((path, head, branch)) = found {
            let link = if Path::new(path).join(".git").exists() { Link::Good } else { Link::NoGitFile };
            let here = id_of(Path::new(path));
            let admin = admins(p).into_iter().find(|a| {
                let named = named_by(a);
                let Some(d) = named.as_deref().and_then(Path::parent) else { return false };
                d == Path::new(path) || settled(d) == settled(Path::new(path)) || (here.is_some() && id_of(d) == here)
            });
            return Ok(Some(Registered { path: path.clone(), head: head.clone(), branch: branch.clone(), admin, link }));
        }
        Ok(moved(p, dir).map(|admin| {
            let head = first_line(&admin.join("HEAD")).unwrap_or_default();
            let branch = head.strip_prefix("ref: refs/heads/").map(String::from);
            Registered { path: dir.to_string(), head: hex_id(&head), branch, admin: Some(admin), link: Link::Moved }
        }))
    }

    /// `git worktree remove` stops at a lock even when forced once.
    pub fn locked(&self) -> bool {
        self.admin.as_ref().is_some_and(|a| a.join("locked").exists())
    }

    /// Where the folder went, for one renamed by hand beside the others: the
    /// `.git` file in it still names this registration.
    pub fn moved_to(&self, p: &Project) -> Option<PathBuf> {
        let id = self.admin.as_ref()?.file_name()?;
        let dirs = std::fs::read_dir(p.wt_root_dir()).ok()?;
        dirs.flatten().map(|e| e.path()).find(|d| d != Path::new(&self.path) && admin_named_in(d).as_deref() == Some(id))
    }

    /// Delete the folder and this registration, and no other: never `git
    /// worktree prune`, which drops every place with no `.git` file and, in a
    /// project moved by hand, every one of them. git deletes only what its own
    /// link leads to, so the rest is done here.
    pub fn remove(&self, p: &Project) -> Result<(), String> {
        if self.link == Link::Good {
            return git::git_status_captured(&p.main_root, &["worktree", "remove", "--force", "--", &self.path]);
        }
        let gone = |d: &Path| match std::fs::remove_dir_all(d) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", d.display())),
            _ => Ok(()),
        };
        gone(Path::new(&self.path))?;
        self.admin.as_deref().map_or(Ok(()), gone)
    }
}

/// What the folder `dir`, which is no place of the project, has that git would
/// call changed: a copy of a place is compared with the index it was copied
/// from. `Some("")` for one with no `.git` at all; `None` where git cannot say,
/// a repository of its own among them, whose commits are not looked at.
pub fn changes_in_stray(dir: &str) -> Option<String> {
    if std::fs::symlink_metadata(Path::new(dir).join(".git")).is_err() {
        return Some(String::new());
    }
    // The folder named outright: found through its `.git` file, git may write
    // this folder down as the place's own.
    let admin = crate::autoclean::admin_dir(dir)?;
    let git_dir = format!("--git-dir={}", admin.display());
    git::git_out(dir, &["--no-optional-locks", &git_dir, "--work-tree=.", "status", "--porcelain"])
}

fn admins(p: &Project) -> Vec<PathBuf> {
    std::fs::read_dir(Path::new(&p.git_common).join("worktrees")).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

/// The admin folder an unlisted `dir` belongs to: its `.git` file names it,
/// and the path git has for that one is not there. Where it is, `dir` is a
/// copy of a place, and not the place.
fn moved(p: &Project, dir: &str) -> Option<PathBuf> {
    let id = admin_named_in(Path::new(dir))?;
    let admin = Path::new(&p.git_common).join("worktrees").join(id);
    (!named_by(&admin)?.exists()).then_some(admin)
}

/// `git worktree list --porcelain` as (path, HEAD, branch).
fn parse(text: &str) -> Vec<(String, Option<String>, Option<String>)> {
    let mut out: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            out.push((path.to_string(), None, None));
        } else if let Some(r) = out.last_mut() {
            if let Some(id) = line.strip_prefix("HEAD ") {
                r.1 = hex_id(id);
            } else if let Some(b) = line.strip_prefix("branch ") {
                r.2 = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
            }
        }
    }
    out
}

/// The commits a place alone has.
pub struct Alone {
    /// `None`: git could not say.
    pub count: Option<u64>,
    /// The fewest commits that a branch each would keep them all by.
    pub tips: Vec<String>,
    /// The branch it is in the middle of rebasing.
    pub rebasing: Option<String>,
}

impl Alone {
    pub fn of(p: &Project, r: &Registered) -> Alone {
        let mut a = Alone { count: Some(0), tips: Vec::new(), rebasing: None };
        // What `git merge --autostash` put aside, on a branch too.
        let aside = r.admin.as_ref().and_then(|d| hex_id(&first_line(&d.join("MERGE_AUTOSTASH"))?));
        if r.branch.is_some() && aside.is_none() {
            return a;
        }
        let mut tips: Vec<String> = r.head.iter().cloned().chain(aside).collect();
        a.count = None;
        if let Some(admin) = &r.admin {
            // A rebase not done yet: where it started, and the changes
            // `--autostash` put aside. A bisect: where it goes back to, when
            // that was no branch.
            for state in ["rebase-merge", "rebase-apply"] {
                let d = admin.join(state);
                tips.extend(["orig-head", "autostash"].iter().filter_map(|f| hex_id(&first_line(&d.join(f))?)));
                a.rebasing = a.rebasing.or_else(|| first_line(&d.join("head-name"))?.strip_prefix("refs/heads/").map(String::from));
            }
            tips.extend(first_line(&admin.join("BISECT_START")).and_then(|l| hex_id(&l)));
        }
        if r.head.is_none() {
            return a;
        }
        tips.sort();
        tips.dedup();
        let count = |tips: &[String]| -> Option<u64> {
            let mut args = vec!["rev-list", "--count"];
            args.extend(tips.iter().map(String::as_str));
            args.extend(["--not", "--branches", "--tags", "--remotes"]);
            git::git_out(&p.main_root, &args)?.trim().parse().ok()
        };
        a.count = count(&tips);
        if a.count.is_none() {
            a.tips = r.head.iter().cloned().collect();
        } else if a.count > Some(0) {
            tips.retain(|t| count(std::slice::from_ref(t)) != Some(0));
            let mut args = vec!["merge-base", "--independent"];
            args.extend(tips.iter().map(String::as_str));
            a.tips = git::git_out(&p.main_root, &args).map(|o| o.lines().map(String::from).collect()).filter(|v: &Vec<String>| !v.is_empty()).unwrap_or(tips);
        }
        a
    }

    pub fn none(&self) -> bool {
        self.count == Some(0)
    }

    /// The command that keeps them, for each of `tips`. From the project: it
    /// works whatever state the place is in. `branch`, not `switch -c`, which
    /// git refuses during a rebase.
    pub fn keep_by(&self, p: &Project) -> Vec<String> {
        let one = self.tips.len() == 1;
        let name = |i: usize| if one { "<name>".to_string() } else { format!("<name-{}>", i + 1) };
        self.tips.iter().enumerate().map(|(i, t)| format!("git -C {} branch {} {t}", crate::profile::shell_quote(&p.main_root), name(i))).collect()
    }
}

/// How many commits only the place at `dir` has; `None` where git could not
/// say, or has no such place.
pub fn count(p: &Project, dir: &str) -> Option<u64> {
    Alone::of(p, &Registered::at(p, dir).ok()??).count
}

/// Why a removal refuses at this count; `None` where nothing would be lost.
pub fn would_lose(count: Option<u64>) -> Option<String> {
    match count {
        Some(0) => None,
        Some(1) => Some("1 commit would be lost with the place: no branch, tag or remote has it".into()),
        Some(n) => Some(format!("{n} commits would be lost with the place: no branch, tag or remote has them")),
        None => Some("git could not say whether commits would be lost with the place".into()),
    }
}
