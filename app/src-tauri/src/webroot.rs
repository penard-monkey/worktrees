//! The web edition's page, for a serve this app starts
//! (docs/proposals/web-edition.md §1.9).
//!
//! Settings → Web access serves this app's own frontend to a browser on the
//! tailnet, and serve, a separate process, needs it as files. The app already
//! carries it: tauri embeds `frontendDist` in the binary. So the app writes
//! those assets out ONCE per build, into `<config dir>/web-root/<key>/`, and
//! hands serve that folder as `WORKTREES_WEB_ROOT`, as it hands it the docs
//! viewer's bundle. Shipping `dist` a second time as a bundle resource would
//! do the same at twice the size, and a resource glob that matches nothing
//! fails every local build (`viewer/README`).
//!
//! `<key>` is the version and a hash of the embedded bytes, so a rebuilt app
//! never serves the last build's page. A folder is complete only once its
//! marker is written (last); an incomplete one is written again, and every
//! other folder under `web-root/` is removed once the current one is whole.

use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Component, Path, PathBuf};

/// Written last: a folder without it is not served.
pub const MARKER: &str = ".complete";
const DIR: &str = "web-root";

/// The folder `assets` would be written to: version plus a hash of the paths
/// and the (embedded, possibly compressed) bytes.
pub fn key<P: AsRef<str>, B: AsRef<[u8]>>(version: &str, assets: impl Iterator<Item = (P, B)>) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (p, b) in assets {
        p.as_ref().hash(&mut h);
        b.as_ref().hash(&mut h);
    }
    let v: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect();
    format!("{v}-{:016x}", h.finish())
}

/// An embedded path as a relative path under the root, or `None` for anything
/// that is not plain components (`..`, a root, an empty segment).
pub fn rel(asset: &str) -> Option<PathBuf> {
    let p = asset.strip_prefix('/').unwrap_or(asset);
    if p.is_empty() || p.split('/').any(|s| s.is_empty() || s == "." || s == "..") || p.contains(['\\', '\0']) {
        return None;
    }
    let pb = PathBuf::from(p);
    pb.components().all(|c| matches!(c, Component::Normal(_))).then_some(pb)
}

/// Write the assets into `<config>/web-root/<key>/` unless that folder is
/// already complete, then remove the others. `get` gives an asset's real
/// (decompressed) bytes. Returns the folder, or `None` when there is no
/// `index.html` among the assets (a dev build serves from its dev server).
pub fn materialize(config: &Path, key: &str, paths: &[String], get: impl Fn(&str) -> Option<Vec<u8>>) -> io::Result<Option<PathBuf>> {
    if !paths.iter().any(|p| p == "/index.html" || p == "index.html") {
        return Ok(None);
    }
    let base = config.join(DIR);
    // What the config dir sits in may not be there on a first launch
    // (`~/.config`, Linux). It is the person's, and may be a link; the config
    // dir and all below it are ours, and never one.
    if let Some(above) = config.parent() {
        std::fs::create_dir_all(above)?;
    }
    worktrees_core::fsx::make_dir(config)?;
    worktrees_core::fsx::make_dir(&base)?;
    let root = base.join(key);
    if !root.join(MARKER).is_file() {
        worktrees_core::fsx::make_dir(&root)?;
        for p in paths {
            let Some(r) = rel(p) else { continue };
            let Some(bytes) = get(p) else { continue };
            let file = root.join(&r);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            worktrees_core::fsx::write_atomic(&file, &bytes, None)?;
        }
        worktrees_core::fsx::write_atomic(&root.join(MARKER), b"", None)?;
    }
    // Older builds' folders: real directories only, never through a link.
    if let Ok(rd) = std::fs::read_dir(&base) {
        for e in rd.flatten() {
            if e.file_name() != std::ffi::OsStr::new(key) && e.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    Ok(Some(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Scratch {
            let d = std::env::temp_dir().join(format!("wt-webroot-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Scratch(d)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_path_is_plain_components_or_nothing() {
        assert_eq!(rel("/index.html"), Some(PathBuf::from("index.html")));
        assert_eq!(rel("/assets/a-1.js"), Some(PathBuf::from("assets/a-1.js")));
        for bad in ["/", "", "/../x", "/a/../b", "/a//b", "/./a", "/a\\b"] {
            assert_eq!(rel(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_page_is_written_once_per_build_and_older_builds_go() {
        let t = Scratch::new("build");
        let paths = vec!["/index.html".to_string(), "/assets/app.js".to_string(), "/../escape".to_string()];
        let get = |p: &str| Some(format!("body of {p}").into_bytes());
        let old = materialize(t.path(), "0.1.0-old", &paths, get).unwrap().unwrap();
        let new = materialize(t.path(), "0.2.0-new", &paths, get).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(new.join("assets/app.js")).unwrap(), "body of /assets/app.js");
        assert!(new.join(MARKER).is_file());
        assert!(!old.exists(), "the last build's page is removed");
        assert!(!t.path().join("escape").exists() && !t.path().join("web-root/escape").exists(), "a `..` path is never written");
        // Complete: not written again (a changed body would show it was).
        let changed = |p: &str| Some(format!("CHANGED {p}").into_bytes());
        materialize(t.path(), "0.2.0-new", &paths, changed).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("index.html")).unwrap(), "body of /index.html");
        // Incomplete (no marker): written again.
        std::fs::remove_file(new.join(MARKER)).unwrap();
        materialize(t.path(), "0.2.0-new", &paths, changed).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("index.html")).unwrap(), "CHANGED /index.html");
    }

    /// A new account may have no `~/.config` (Linux) when the app first starts.
    #[test]
    fn the_first_launch_makes_the_folders_above_the_config_dir() {
        let t = Scratch::new("first");
        let config = t.path().join("home/.config/net.example");
        let paths = vec!["/index.html".to_string()];
        let root = materialize(&config, "k", &paths, |_| Some(b"page".to_vec())).unwrap().unwrap();
        assert_eq!(std::fs::read(root.join("index.html")).unwrap(), b"page");
        // The config dir itself is still never followed through a link.
        let link = t.path().join("home/.config/linked");
        std::os::unix::fs::symlink(&config, &link).unwrap();
        assert!(materialize(&link, "k2", &paths, |_| Some(b"page".to_vec())).is_err(), "a linked config dir is refused");
        assert!(!config.join(DIR).join("k2").exists());
    }

    #[test]
    fn a_dev_build_with_no_page_hands_over_nothing() {
        let t = Scratch::new("dev");
        assert_eq!(materialize(t.path(), "k", &["/x.js".to_string()], |_| Some(vec![])).unwrap(), None);
    }

    #[test]
    fn the_key_moves_with_the_bytes() {
        let a = key("0.62.0", [("/index.html", &b"a"[..])].into_iter());
        let b = key("0.62.0", [("/index.html", &b"b"[..])].into_iter());
        assert_ne!(a, b);
        assert!(a.starts_with("0.62.0-"));
    }
}
