//! Renaming a folder this program owns, and leaving a link where it was.
//!
//! The Riverpup rename moves the folders named for worktrees: the app's
//! config dir (named by the bundle identifier), `~/.config/worktrees` and
//! `~/.cache/worktrees` (proposals/riverpup-internal-rename.md §1.4). Moving
//! them and leaving a symbolic link at the old path is the one shape that
//! keeps a single copy of everything:
//!
//! - an older build, a downgrade, or an old CLI still running in a pane opens
//!   the old path and reaches the same files through the link, so nothing
//!   diverges and a downgrade loses nothing;
//! - a live serve keeps its open files (a rename moves no inode), its
//!   `serve.json` `flock` is the same lock under either path, and its next
//!   write by path goes through the link.
//!
//! A copy would make two registries, two audit logs and two device lists the
//! moment both builds ran. A move without a link would start every older
//! build empty.
//!
//! [`adopt`] does it once, and does nothing when there is nothing to do: the
//! new folder already there (a real old folder beside it is reported, never
//! merged), the old one already a link, or no old one at all. It is called by
//! the entry points that own a folder, before the first read, and never by a
//! library function a test could reach with the user's own `HOME`.

use std::io;
use std::path::{Path, PathBuf};

/// What [`adopt`] found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adopted {
    /// No old folder: a fresh install, or one that never wrote this folder.
    Nothing,
    /// The old path is already a link (an earlier start did the move).
    AlreadyLinked,
    /// Moved. `link` says whether the old path now leads to the new one;
    /// `false` means an older build will start empty, and `note` says why.
    Moved { link: bool, note: Option<String> },
    /// Both are real folders: something wrote the old one after the move,
    /// or the new one was made first. Neither is touched; the new one wins.
    BothExist,
    /// The move itself failed; the old folder is untouched and in use.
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
            Adopted::Failed(e) => Some(format!("could not move {l} to {n}: {e}; still using {l}")),
        }
    }

    /// Whether the new folder is the one to use now. Only a failed move keeps
    /// the old one.
    pub fn use_new(&self) -> bool {
        !matches!(self, Adopted::Failed(_))
    }
}

/// Move `legacy` to `new` and link `legacy` to it, when `legacy` is a real
/// folder and `new` does not exist yet. Safe to race: whichever process
/// renames first wins, and the others find the new folder there.
pub fn adopt(legacy: &Path, new: &Path) -> Adopted {
    if let Err(e) = guard(legacy, new) {
        return Adopted::Failed(e);
    }
    let real_dir = |p: &Path| std::fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false);
    let is_link = |p: &Path| std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false);
    let exists = |p: &Path| std::fs::symlink_metadata(p).is_ok();
    let settled = || {
        if real_dir(legacy) {
            Adopted::BothExist
        } else if is_link(legacy) {
            Adopted::AlreadyLinked
        } else {
            Adopted::Nothing
        }
    };
    if exists(new) {
        return settled();
    }
    if !real_dir(legacy) {
        return if is_link(legacy) { Adopted::AlreadyLinked } else { Adopted::Nothing };
    }
    if let Some(parent) = new.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return Adopted::Failed(format!("{}: {e}", parent.display()));
        }
    }
    if let Err(e) = std::fs::rename(legacy, new) {
        // Another process moved it first, or made the new folder meanwhile.
        if exists(new) {
            return settled();
        }
        return Adopted::Failed(e.to_string());
    }
    match std::os::unix::fs::symlink(link_target(legacy, new), legacy) {
        Ok(()) => Adopted::Moved { link: true, note: None },
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Adopted::Moved {
            link: false,
            note: Some("something made the old path again while it was moved".into()),
        },
        Err(e) => Adopted::Moved { link: false, note: Some(e.to_string()) },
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

    #[test]
    fn a_real_old_folder_is_moved_and_its_old_path_reaches_the_same_files() {
        let t = scratch("move");
        let (old, new) = (t.0.join("worktrees"), t.0.join("riverpup"));
        fs::create_dir_all(old.join("inbox")).unwrap();
        fs::write(old.join("projects.json"), "[1]").unwrap();
        let held = fs::File::open(old.join("projects.json")).unwrap();
        assert_eq!(adopt(&old, &new), Adopted::Moved { link: true, note: None });
        assert!(fs::symlink_metadata(&new).unwrap().is_dir());
        assert!(fs::symlink_metadata(&old).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_link(&old).unwrap(), PathBuf::from("riverpup"), "relative, beside it");
        assert_eq!(fs::read_to_string(new.join("projects.json")).unwrap(), "[1]");
        // An older build writing by the old path writes the one copy.
        fs::write(old.join("projects.json"), "[2]").unwrap();
        fs::write(old.join("inbox/x.json"), "{}").unwrap();
        assert_eq!(fs::read_to_string(new.join("projects.json")).unwrap(), "[2]");
        assert!(new.join("inbox/x.json").is_file());
        // A file held open across the move is the same file.
        use std::io::Read;
        let mut s = String::new();
        (&held).read_to_string(&mut s).unwrap();
        assert_eq!(s, "[2]");
        // A second start does nothing.
        assert_eq!(adopt(&old, &new), Adopted::AlreadyLinked);
    }

    #[test]
    fn nothing_to_move_moves_nothing() {
        let t = scratch("none");
        let (old, new) = (t.0.join("worktrees"), t.0.join("riverpup"));
        assert_eq!(adopt(&old, &new), Adopted::Nothing);
        assert!(!new.exists() && fs::symlink_metadata(&old).is_err(), "no folder is made");
        // A plain file where the old folder would be is not a folder of ours.
        fs::write(&old, "x").unwrap();
        assert_eq!(adopt(&old, &new), Adopted::Nothing);
        assert_eq!(fs::read_to_string(&old).unwrap(), "x");
    }

    #[test]
    fn a_new_folder_already_there_wins_and_a_real_old_one_is_left_alone() {
        let t = scratch("both");
        let (old, new) = (t.0.join("worktrees"), t.0.join("riverpup"));
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("a"), "old").unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("a"), "new").unwrap();
        let got = adopt(&old, &new);
        assert_eq!(got, Adopted::BothExist);
        assert!(got.use_new());
        assert_eq!((fs::read_to_string(old.join("a")).unwrap(), fs::read_to_string(new.join("a")).unwrap()), ("old".into(), "new".into()));
        assert!(got.line(&old, &new).unwrap().contains("leaving"));
    }

    #[test]
    fn a_new_folder_in_another_parent_is_linked_by_its_absolute_path() {
        let t = scratch("apart");
        let (old, new) = (t.0.join("Library/worktrees"), t.0.join("Support/net.example.riverpup"));
        fs::create_dir_all(&old).unwrap();
        assert_eq!(adopt(&old, &new), Adopted::Moved { link: true, note: None });
        assert_eq!(fs::read_link(&old).unwrap(), new);
        assert!(new.is_dir(), "the new parent is made");
    }

    #[test]
    fn a_link_at_the_old_path_is_left_as_it_is() {
        let t = scratch("link");
        let (old, new, elsewhere) = (t.0.join("worktrees"), t.0.join("riverpup"), t.0.join("mine"));
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &old).unwrap();
        assert_eq!(adopt(&old, &new), Adopted::AlreadyLinked);
        assert!(!new.exists(), "a person's own link is not followed into a move");
        assert_eq!(fs::read_link(&old).unwrap(), elsewhere);
    }

    #[test]
    fn a_path_outside_the_temp_dir_is_refused_under_test() {
        let home = PathBuf::from("/Users/nobody-here/.config");
        let got = adopt(&home.join("worktrees"), &home.join("riverpup"));
        assert!(matches!(&got, Adopted::Failed(e) if e.contains("outside the temp dir")), "{got:?}");
        assert!(!got.use_new());
        assert!(matches!(adopt(Path::new("rel/a"), Path::new("/tmp/b")), Adopted::Failed(_)));
    }
}
