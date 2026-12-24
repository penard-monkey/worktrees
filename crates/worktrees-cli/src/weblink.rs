//! The link that opens one agent's own chat in the web edition
//! (`docs/proposals/remote-approvals.md` §4.2): `https://<host>/#chat=<project>/<slug>`
//! for a place, `#chat=workspace:<ws>/<chat>` for a workspace chat.
//!
//! serve is the one that knows its web address, and only while it serves it.
//! It leaves the address in `serve-web-link.json` (`0600`, with its pid) for
//! the agents' server, which puts the link in `place_status` and `report`. The
//! file holds no secret, unlike `serve.json`, so that server never reads the
//! token to learn an address, and this module is not one of serve's: the
//! agents' server names nothing of serve's (provenance.rs). The page that
//! reads the link is `app/src/chatopen.ts`; `chatopen-check.mjs` holds the two
//! to one grammar.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FILE: &str = "serve-web-link.json";

#[derive(Serialize, Deserialize)]
struct Published {
    /// `https://<name>[:<port>]/`.
    url: String,
    /// The serve that answers there: a crash leaves the file behind.
    pid: u32,
}

/// Say where the web edition answers.
pub fn publish(dir: &Path, url: &str) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&Published { url: url.to_string(), pid: std::process::id() }).map_err(|e| e.to_string())? + "\n";
    let p = dir.join(FILE);
    worktrees_core::fsx::write_atomic(&p, json.as_bytes(), Some(std::fs::Permissions::from_mode(0o600))).map_err(|e| format!("{}: {e}", p.display()))
}

/// It answers there no longer. Only this serve's own word is taken back.
pub fn withdraw(dir: &Path) {
    if read(dir).is_some_and(|p| p.pid == std::process::id()) {
        let _ = std::fs::remove_file(dir.join(FILE));
    }
}

fn read(dir: &Path) -> Option<Published> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}

/// The web edition's address while a running serve answers on it.
pub fn base(dir: &Path) -> Option<String> {
    read(dir).filter(|p| i32::try_from(p.pid).is_ok_and(worktrees_core::agent::pid_alive) && p.url.starts_with("https://") && p.url.ends_with('/')).map(|p| p.url)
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
        publish(&d, "https://h.ts.net/").unwrap();
        assert_eq!(base(&d).as_deref(), Some("https://h.ts.net/"));
        assert_eq!(std::fs::metadata(d.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);

        // A crash left it: no process has this pid.
        std::fs::write(d.join(FILE), r#"{"url":"https://h.ts.net/","pid":2000000000}"#).unwrap();
        assert_eq!(base(&d), None, "a dead serve's address was handed out");
        withdraw(&d);
        assert!(d.join(FILE).exists(), "another serve's file was removed");

        publish(&d, "https://h.ts.net/").unwrap();
        withdraw(&d);
        assert_eq!((base(&d), d.join(FILE).exists()), (None, false));
        let _ = std::fs::remove_dir_all(&d);
    }
}
