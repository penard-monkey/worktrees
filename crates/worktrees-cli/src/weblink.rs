//! The link that opens one agent's own chat in the web edition
//! (`docs/proposals/remote-approvals.md` §4.2): `https://<host>/#chat=<project>/<slug>`
//! for a place, `#chat=workspace:<ws>/<chat>` for a workspace chat.
//!
//! serve is the one that knows its web address, and only while it serves it.
//! It leaves the address in `serve-web-link.json` (`0600`) for the agents'
//! server, which puts the link in `place_status` and `report`, and holds a lock
//! on that file while it lives: the kernel lets go of it however serve dies, so
//! a crash leaves no address behind, whoever gets its pid. The
//! file holds no secret, unlike `serve.json`, so that server never reads the
//! token to learn an address, and this module is not one of serve's: the
//! agents' server names nothing of serve's (provenance.rs). The page that
//! reads the link is `app/src/chatopen.ts`; `chatopen-check.mjs` holds the two
//! to one grammar.

use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const FILE: &str = "serve-web-link.json";

#[derive(Serialize, Deserialize)]
struct Published {
    /// `https://<name>[:<port>]/`.
    url: String,
    /// The tmux server whose agents that page shows ([`tmux_socket`]).
    tmux: String,
}

/// The address said, until this is dropped.
pub struct Link {
    path: PathBuf,
    file: File,
}

/// It answers there no longer. Only this serve's own word is taken back.
impl Drop for Link {
    fn drop(&mut self) {
        let id = |m: std::io::Result<std::fs::Metadata>| m.ok().map(|m| (m.dev(), m.ino()));
        if id(self.file.metadata()) == id(std::fs::symlink_metadata(&self.path)) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// The socket of the tmux server a bare `tmux` here talks to. An agent under
/// another one (a second serve's, with its own `--config-dir`) is not on this
/// page, so it gets no link to it.
///
/// That holds only where the harness passes `TMUX` to its MCP servers: Claude
/// 2.1.356, Kimi 2.11.0 and pi 1.10.0 do, Codex 0.178.0 does not (nor
/// `TMUX_TMPDIR`; all measured). So a Codex agent is taken to be on the default
/// server: right for the app's serve and a plain `worktrees serve`; under a
/// serve on another tmux server it gets no link to that one's page, and may get
/// the link to the page of a serve on the default server.
fn tmux_socket() -> String {
    let set = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let real = |p: &str| std::fs::canonicalize(p).map_or_else(|_| p.to_string(), |p| p.display().to_string());
    match set("TMUX") {
        // <socket>,<pid>,<session>
        Some(t) => real(t.rsplitn(3, ',').last().unwrap_or(&t)),
        // SAFETY: getuid cannot fail and touches nothing.
        None => format!("{}/tmux-{}/default", real(&set("TMUX_TMPDIR").unwrap_or_else(|| "/tmp".into())), unsafe { libc::getuid() }),
    }
}

/// Say where the web edition answers.
pub fn publish(dir: &Path, url: &str) -> Result<Link, String> {
    let json = serde_json::to_string_pretty(&Published { url: url.to_string(), tmux: tmux_socket() }).map_err(|e| e.to_string())? + "\n";
    let path = dir.join(FILE);
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    worktrees_core::fsx::write_atomic(&path, json.as_bytes(), Some(std::fs::Permissions::from_mode(0o600))).map_err(said)?;
    let file = File::open(&path).map_err(said)?;
    // Waits only for a reader's own moment on it.
    // SAFETY: flock on a descriptor `file` owns.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(said(std::io::Error::last_os_error()));
    }
    Ok(Link { path, file })
}

/// The web edition's address while a running serve answers on it.
pub fn base(dir: &Path) -> Option<String> {
    let f = File::open(dir.join(FILE)).ok()?;
    // SAFETY: flock on a descriptor `f` owns. Taken: nobody holds it, so the
    // serve that wrote it is gone.
    let free = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } == 0;
    if free || std::io::Error::last_os_error().raw_os_error() != Some(libc::EWOULDBLOCK) {
        return None;
    }
    let p: Published = serde_json::from_reader(&f).ok()?;
    (p.tmux == tmux_socket() && p.url.starts_with("https://") && p.url.ends_with('/')).then_some(p.url)
}

/// Everything but letters, digits and `-_.~` percent-encoded. Parentheses too:
/// `(main)` at the end of a link loses its `)` in most chat clients.
fn enc(s: &str) -> String {
    s.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        out
    })
}

/// The link to the chat of the agent in `project`'s place `slug`.
pub fn place(base: &str, project: &str, slug: &str) -> String {
    format!("{base}#chat={}/{}", enc(project), enc(slug))
}

/// The link to a workspace chat, by its bus address.
pub fn chat(base: &str, addr: &worktrees_core::workspacechats::Address) -> String {
    format!("{base}#chat={}", addr.text())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_survives_a_chat_client_and_names_nothing_else() {
        let b = "https://host.example.ts.net:8443/";
        assert_eq!(place(b, "worktrees", "(main)"), format!("{b}#chat=worktrees/%28main%29"));
        assert_eq!(place(b, "a/b c", "fix-1.2"), format!("{b}#chat=a%2Fb%20c/fix-1.2"));
        assert_eq!(place(b, "é&x=1", "s"), format!("{b}#chat=%C3%A9%26x%3D1/s"));
    }

    #[test]
    fn the_address_is_there_only_while_its_serve_runs() {
        let d = std::env::temp_dir().join(format!("wt-weblink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(base(&d), None);
        let link = publish(&d, "https://h.ts.net/").unwrap();
        assert_eq!(base(&d).as_deref(), Some("https://h.ts.net/"));
        assert_eq!(std::fs::metadata(d.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);

        // A crash: the file as it was, and nobody holding it.
        let left = std::fs::read(d.join(FILE)).unwrap();
        drop(link);
        assert!(!d.join(FILE).exists(), "turned off, the address stayed");
        std::fs::write(d.join(FILE), &left).unwrap();
        assert_eq!(base(&d), None, "a dead serve's address was handed out");

        // The next serve says its own; the one before takes back only its own.
        let old = publish(&d, "https://old.ts.net/").unwrap();
        let new = publish(&d, "https://h.ts.net:8444/").unwrap();
        drop(old);
        assert_eq!(base(&d).as_deref(), Some("https://h.ts.net:8444/"), "another's address was removed");
        drop(new);
        let _ = std::fs::remove_dir_all(&d);
    }
}
