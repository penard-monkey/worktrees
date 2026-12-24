//! The inbox of a client of serve's MCP endpoint (`docs/proposals/
//! remote-mcp.md`): an assistant that runs on no place, so it is nobody's
//! `(main)` and has mail of its own.
//!
//! A client posts as `client:mcp/<name>` ([`ClientAddress`]), and a place's
//! `report` reaches it there. No place can hold that address: a slug has no
//! `/`, so even a project named `client` has no `client:mcp/<name>`. The `:`
//! in it is what keeps a client's message from waking a `(main)`
//! (`worktrees_api::mainwake::wakes_for`).
//!
//! All clients share ONE log in the engine half of the workspaces' folder
//! ([`inbox_at`]), keyed by the client's KEY and not its name: a client that
//! takes the name of one that is gone never reads that one's mail. Which name
//! is whose is a card, `cards/<name>.json`, that the endpoint writes when a
//! client is let in and removes when it is not ([`open_at`], [`close_at`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// What every client's bus address starts with.
pub const ADDRESS_PREFIX: &str = "client:mcp/";
/// The folder under the workspaces' engine half that holds the inbox.
pub const INBOX_DIR: &str = "clients";
const CARDS: &str = "cards";
const NAME_MAX: usize = 32;

/// `client:mcp/<name>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientAddress {
    name: String,
}

fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= NAME_MAX
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

impl ClientAddress {
    /// The address `s` names, or `None` for any other shape.
    pub fn parse(s: &str) -> Option<ClientAddress> {
        let name = s.trim().strip_prefix(ADDRESS_PREFIX)?;
        valid_name(name).then(|| ClientAddress { name: name.to_string() })
    }

    /// Whether `s` is meant as a client's address, well formed or not.
    pub fn claims(s: &str) -> bool {
        s.trim().starts_with(ADDRESS_PREFIX)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn text(&self) -> String {
        format!("{ADDRESS_PREFIX}{}", self.name)
    }
}

/// A client's own name for itself as an address holds it: `Claude Duet` is
/// `claude-duet`. `client` when nothing of it is left.
pub fn name_of(said: &str) -> String {
    let mut out = String::new();
    for c in said.chars() {
        if out.len() >= NAME_MAX {
            break;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() { "client".into() } else { out.to_string() }
}

/// Who an address is, now.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Card {
    key: String,
}

fn home(ws_root: &Path) -> PathBuf {
    ws_root.join(crate::wsfolder::ENGINE_DIR).join(INBOX_DIR)
}

/// The clients' folder, made the owner's alone, a link refused.
fn make_home(ws_root: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    crate::wsfolder::refuse_real(ws_root)?;
    std::fs::create_dir_all(ws_root).map_err(|e| format!("{}: {e}", ws_root.display()))?;
    let dir = home(ws_root);
    for d in [&ws_root.join(crate::wsfolder::ENGINE_DIR), &dir, &dir.join(CARDS)] {
        crate::fsx::make_dir(d).map_err(|e| format!("{}: {e}", d.display()))?;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    Ok(dir)
}

/// The log of every client's mail, its folders made.
pub fn inbox_at(ws_root: &Path) -> Result<PathBuf, String> {
    Ok(make_home(ws_root)?.join(crate::messages::DIR_NAME))
}

/// The log's path, made nothing: for a reader, which finds no folder as no
/// mail.
pub fn inbox_path(ws_root: &Path) -> PathBuf {
    home(ws_root).join(crate::messages::DIR_NAME)
}

fn card(ws_root: &Path, name: &str) -> PathBuf {
    home(ws_root).join(CARDS).join(format!("{name}.json"))
}

fn key_at(ws_root: &Path, name: &str) -> Option<String> {
    let p = card(ws_root, name);
    std::fs::symlink_metadata(&p).ok().filter(|m| m.file_type().is_file())?;
    serde_json::from_slice::<Card>(&std::fs::read(p).ok()?).ok().map(|c| c.key)
}

/// Give the client `key`, which calls itself `said`, an address of its own:
/// its name, or `<name>-2` and on when another client holds that. The same
/// key gets the address it already has.
pub fn open_at(ws_root: &Path, said: &str, key: &str) -> Result<ClientAddress, String> {
    let base = name_of(said);
    make_home(ws_root)?;
    let body = serde_json::to_vec(&Card { key: key.to_string() }).map_err(|e| e.to_string())?;
    for n in 1..100 {
        let name = match n {
            1 => base.clone(),
            _ => {
                let tail = format!("-{n}");
                format!("{}{tail}", base[..base.len().min(NAME_MAX - tail.len())].trim_end_matches('-'))
            }
        };
        let p = card(ws_root, &name);
        // `create_new` decides between two clients that open at once.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                std::io::Write::write_all(&mut f, &body).map_err(|e| format!("{}: {e}", p.display()))?;
                return Ok(ClientAddress { name });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if key_at(ws_root, &name).as_deref() == Some(key) {
                    return Ok(ClientAddress { name });
                }
            }
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    Err(format!("too many clients are named {base}"))
}

/// Take the client `key`'s address away. Its mail stays, unread by anyone,
/// until the log prunes it.
pub fn close_at(ws_root: &Path, addr: &ClientAddress, key: &str) {
    if key_at(ws_root, &addr.name).as_deref() == Some(key) {
        let _ = std::fs::remove_file(card(ws_root, &addr.name));
    }
}

/// The one refusal for a client a caller may not reach.
pub fn unreachable(addr: &str) -> String {
    format!("{addr} is not a client that is connected to this computer (or this project is private)")
}

/// The key `addr`'s mail is filed under, for a sender in the registered
/// project at `from_root`, which is not private. Every refusal is
/// [`unreachable`]'s.
pub fn reach_at(ws_root: &Path, reg: &crate::registry::Registry, addr: &ClientAddress, from_root: &str) -> Result<String, String> {
    reg.by_root(from_root).filter(|e| !e.private).and_then(|_| key_at(ws_root, &addr.name)).ok_or_else(|| unreachable(&addr.text()))
}

/// Whether the client at `addr` takes the reports of a place of the project
/// at `from_root` that it started: connected, and reachable from there. The
/// snapshot's `lineage.reports_to` asks this, as the MCP `report` does.
pub fn takes_reports(from_root: &str, addr: &str) -> bool {
    ClientAddress::parse(addr).is_some_and(|a| reach_at(&crate::wsfolder::root(), &crate::registry::read_lenient(), &a, from_root).is_ok())
}

/// `Message::via` of a line this computer filed under a lane's address: never
/// the lane's own words, so never its report.
pub const VIA_HOST: &str = "host";

/// Where `lane` of the project at `from_root` writes to the client at `addr`:
/// the log, the client's key, and the address the lane signs with.
fn thread(from_root: &str, addr: &ClientAddress, lane: &str) -> Option<(PathBuf, String, String)> {
    let (root, reg) = (crate::wsfolder::root(), crate::registry::read_lenient());
    let key = reach_at(&root, &reg, addr, from_root).ok()?;
    Some((inbox_path(&root), key, format!("{}:{lane}", reg.by_root(from_root)?.name)))
}

/// When `lane` itself reported to the client at `addr`.
pub fn reports(from_root: &str, addr: &ClientAddress, lane: &str) -> Vec<i64> {
    let Some((dir, key, from)) = thread(from_root, addr, lane) else { return Vec::new() };
    let mine = crate::messages::for_place(&dir, &key, crate::messages::now_ms()).into_iter().map(|s| s.msg);
    mine.filter(|m| m.from == from && m.via.as_deref() != Some(VIA_HOST)).map(|m| m.created).collect()
}

/// File a lane's silent finish with the client its reports go to, once per
/// finish: the log itself is what remembers, so a restart files nothing twice.
/// `false` when there was nothing to file.
pub fn tell_finish(from_root: &str, f: &crate::lanefinish::Finish) -> Result<bool, String> {
    let Some((dir, key, from)) = ClientAddress::parse(&f.reports_to).and_then(|a| thread(from_root, &a, &f.lane)) else { return Ok(false) };
    let (id, now) = (format!("finish {}", f.id()), crate::messages::now_ms());
    let told = crate::messages::for_place(&dir, &key, now).into_iter().any(|s| s.msg.from == from && s.msg.via.as_deref() == Some(VIA_HOST) && s.msg.routed.as_deref() == Some(&id));
    if told {
        return Ok(false);
    }
    crate::messages::post_routed(&dir, &dir, &from, &key, &f.client_line(), None, Some(VIA_HOST), Some(&id), now).map(|_| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Entry, Registry};

    fn root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("wt-clientinbox-{tag}-{}", crate::ulid::new()))
    }

    #[test]
    fn an_address_is_its_shape_and_never_a_places() {
        let a = ClientAddress::parse(" client:mcp/duet ").unwrap();
        assert_eq!((a.name(), a.text().as_str()), ("duet", "client:mcp/duet"));
        for bad in ["client:mcp/", "client:mcp/Duet", "client:mcp/a/b", "client:mcp/../x", "client:mcp/-a", "client:mcp/a b", "client:duet", "duet"] {
            assert_eq!(ClientAddress::parse(bad), None, "{bad}");
        }
        assert!(ClientAddress::claims("client:mcp/../x") && !ClientAddress::claims("client:duet"), "a project may be named client");
        for (said, name) in [("Claude Duet", "claude-duet"), ("  ¡Hola!  ", "hola"), ("../../x", "x"), ("", "client"), ("日本", "client")] {
            assert_eq!(name_of(said), name, "{said}");
        }
        let long = name_of(&"a b".repeat(40));
        assert!(valid_name(&long), "{long}");
    }

    #[test]
    fn a_name_is_one_clients_and_the_next_to_take_it_reads_none_of_its_mail() {
        let r = root("names");
        let a = open_at(&r, "Duet", "k1").unwrap();
        assert_eq!(open_at(&r, "Duet", "k1").unwrap(), a, "the same client, the same address");
        let b = open_at(&r, "duet", "k2").unwrap();
        assert_eq!((a.text().as_str(), b.text().as_str()), ("client:mcp/duet", "client:mcp/duet-2"));
        let long = "x".repeat(60);
        let (l1, l2) = (open_at(&r, &long, "k3").unwrap(), open_at(&r, &long, "k4").unwrap());
        assert!(l1 != l2 && ClientAddress::parse(&l2.text()).is_some(), "{l2:?}");
        // Another key cannot close it; its own does, and the name is free.
        close_at(&r, &a, "k2");
        assert_eq!(key_at(&r, "duet").as_deref(), Some("k1"));
        close_at(&r, &a, "k1");
        assert_eq!(open_at(&r, "Duet", "k5").unwrap(), a);
        assert_eq!(key_at(&r, "duet").as_deref(), Some("k5"), "its mail is filed under a key of its own");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn only_a_registered_project_that_is_not_private_reaches_one_that_is_connected() {
        let r = root("reach");
        let a = open_at(&r, "Duet", "k1").unwrap();
        let e = |root: &str, private| Entry { root: root.into(), name: root.trim_start_matches('/').into(), private, ..Default::default() };
        let reg = Registry { projects: vec![e("/a", false), e("/p", true)], ..Default::default() };
        assert_eq!(reach_at(&r, &reg, &a, "/a").as_deref(), Ok("k1"));
        let no = unreachable("client:mcp/duet");
        assert_eq!((reach_at(&r, &reg, &a, "/p"), reach_at(&r, &reg, &a, "/gone")), (Err(no.clone()), Err(no.clone())));
        close_at(&r, &a, "k1");
        assert_eq!(reach_at(&r, &reg, &a, "/a"), Err(no));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn the_inbox_is_in_the_engine_half_and_the_owners_alone() {
        use std::os::unix::fs::PermissionsExt;
        let r = root("dirs");
        let d = inbox_at(&r).unwrap();
        assert_eq!(d, inbox_path(&r));
        assert!(d.starts_with(r.join(crate::wsfolder::ENGINE_DIR)));
        assert_eq!(std::fs::metadata(d.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        let linked = root("link");
        std::fs::create_dir_all(linked.join(crate::wsfolder::ENGINE_DIR)).unwrap();
        std::os::unix::fs::symlink("/tmp", linked.join(crate::wsfolder::ENGINE_DIR).join(INBOX_DIR)).unwrap();
        assert!(inbox_at(&linked).is_err() && open_at(&linked, "Duet", "k").is_err());
        for d in [&r, &linked] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
