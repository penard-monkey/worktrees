//! The web edition's two host files (`docs/proposals/web-edition.md` §1.4,
//! §7.1), beside `serve-remote.json` and read the same strict way:
//!
//! - `serve-web.json` — the opt-in: on or off, the loopback port the web
//!   listener binds, the HTTPS port Tailscale Serve answers on, and the one
//!   tailnet login allowed in. Off keeps the record, so turning it on again
//!   reuses the port and keeps the passkeys valid (their origin includes the
//!   HTTPS port).
//! - `web-passkeys.json` — the passkeys serve enrolled: each a credential id,
//!   its public key as COSE, its algorithm, the authenticator's sign counter,
//!   the RP ID it was made for, and a name. Kept apart from `devices.json` in
//!   this first pass: that file's boot cross-check (Phase 2 §5.2) disables any
//!   device the audit chain did not enroll through pairing, and a passkey is
//!   not paired.
//!
//! Both are written only by serve (a console act or a sign-in's counter),
//! `0600` through `fsx::write_atomic` under their own lock. Read strictly: an
//! unknown key, a newer version or a value out of its range makes the file
//! UNREADABLE, and then the web listener stays off and says why. Nothing
//! rewrites an unreadable file but the console enabling again (the opt-in)
//! or removing every passkey (the passkeys).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::servefile;

pub const FILE: &str = "serve-web.json";
pub const PASSKEYS: &str = "web-passkeys.json";

/// The format this build reads and writes, for both files.
pub const VERSION: u32 = 1;

/// The HTTPS port Tailscale Serve answers on when the console names none.
/// Not 443: Claude's apps need the MCP endpoint there, and a port is public or
/// the tailnet's as a whole (`docs/proposals/remote-mcp.md` §4.2). A host that
/// was set up on 443 keeps it.
pub const DEFAULT_HTTPS_PORT: u16 = 8443;

/// The opt-in as serve holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub version: u32,
    /// The web listener is on.
    pub on: bool,
    /// The loopback port it binds: 0 until the first bind chose one, then
    /// that one for good, because Tailscale Serve's mapping names it.
    pub port: u16,
    /// The port Tailscale Serve answers HTTPS on.
    pub https_port: u16,
    /// The one tailnet login allowed in (`tailscale whois`'s
    /// `UserProfile.LoginName`), besides this host's own node. `None` while
    /// off and never chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
}

impl Saved {
    pub fn off() -> Saved {
        Saved { version: VERSION, on: false, port: 0, https_port: DEFAULT_HTTPS_PORT, login: None }
    }

    fn check(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("version {} (this build reads {VERSION})", self.version));
        }
        if self.https_port == 0 {
            return Err("https_port 0".into());
        }
        if let Some(l) = &self.login {
            login_ok(l)?;
        }
        if self.on && self.login.is_none() {
            return Err("an opt-in that is on names its login".into());
        }
        Ok(())
    }
}

/// A login as tailscale prints one: an email-like name, or a tagged node's
/// pseudo-login. Printable ASCII with no space, quote, slash or control
/// character, at most 254 bytes — it is compared, shown and logged, never
/// parsed further.
pub fn login_ok(l: &str) -> Result<(), String> {
    if l.is_empty() || l.len() > 254 {
        return Err("a login is 1 to 254 bytes".into());
    }
    if !l.bytes().all(|b| (0x21..0x7f).contains(&b) && !matches!(b, b'"' | b'\\' | b'/' | b'<' | b'>')) {
        return Err(format!("{l:?} is not a login"));
    }
    Ok(())
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn passkeys_path(dir: &Path) -> PathBuf {
    dir.join(PASSKEYS)
}

/// The bytes at `p`, `Ok(None)` when there is no file, refused when the name
/// is anything but a regular file (a link is not followed).
fn read_regular(p: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", p.display())),
        Ok(m) if !m.file_type().is_file() => Err(format!("{} is not a regular file", p.display())),
        Ok(_) => fs::read(p).map(Some).map_err(|e| format!("{}: {e}", p.display())),
    }
}

fn write_owner_only(dir: &Path, lock: &str, p: &Path, json: String) -> Result<(), String> {
    servefile::with_lock(dir, lock, || {
        worktrees_core::fsx::write_atomic(p, json.as_bytes(), Some(fs::Permissions::from_mode(0o600))).map_err(|e| format!("{}: {e}", p.display()))
    })
}

/// The opt-in: `Ok(None)` with no file (off, never set), `Err` when the file
/// is there and cannot be read as one.
pub fn read(dir: &Path) -> Result<Option<Saved>, String> {
    let p = path(dir);
    let Some(bytes) = read_regular(&p)? else { return Ok(None) };
    let s: Saved = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", p.display()))?;
    s.check().map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(Some(s))
}

pub fn write(dir: &Path, s: &Saved) -> Result<(), String> {
    s.check()?;
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())? + "\n";
    write_owner_only(dir, "serve-web", &path(dir), json)
}

// ── passkeys ─────────────────────────────────────────────────────────────────

/// One enrolled passkey.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passkey {
    /// serve's own id for it (random, shown in lists and audit lines).
    pub id: String,
    /// The authenticator's credential id, base64url without padding.
    pub credential: String,
    /// The COSE public key, base64url without padding.
    pub public_key: String,
    /// The COSE algorithm: -7 (ES256), the one this build verifies.
    pub alg: i64,
    /// The authenticator's last sign counter; 0 for one that keeps none.
    pub sign_count: u32,
    /// The RP ID it was made for: the host's ts.net name at enrollment.
    pub rp_id: String,
    /// What the owner called it.
    pub name: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeysFile {
    pub version: u32,
    #[serde(default)]
    pub passkeys: Vec<Passkey>,
}

/// The longest name a passkey may carry, in bytes.
pub const NAME_MAX: usize = 64;

/// The name a browser sent, as the file takes it: no control characters, cut
/// to [`NAME_MAX`] bytes between characters, never empty. The page counts 64
/// CHARACTERS; cut to that here, a longer name passed and was then refused by
/// `check` at the console's Allow, with the browser's passkey already made.
/// The file keeps its byte limit, because an older build refuses the whole
/// file over one longer name.
pub fn passkey_name(sent: &str) -> String {
    let mut name = String::new();
    for c in sent.trim().chars().filter(|c| !c.is_control()) {
        if name.len() + c.len_utf8() > NAME_MAX {
            break;
        }
        name.push(c);
    }
    match name.trim() {
        "" => "Passkey".into(),
        n => n.into(),
    }
}

/// The most passkeys serve keeps: a few devices' worth.
pub const PASSKEYS_MAX: usize = 32;

impl PasskeysFile {
    pub fn empty() -> PasskeysFile {
        PasskeysFile { version: VERSION, passkeys: Vec::new() }
    }

    fn check(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("version {} (this build reads {VERSION})", self.version));
        }
        if self.passkeys.len() > PASSKEYS_MAX {
            return Err(format!("more than {PASSKEYS_MAX} passkeys"));
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut creds = std::collections::BTreeSet::new();
        for p in &self.passkeys {
            if p.alg != super::webauthn::ES256 {
                return Err(format!("passkey {}: algorithm {}", p.id, p.alg));
            }
            if p.name.len() > NAME_MAX || p.name.chars().any(char::is_control) {
                return Err(format!("passkey {}: its name", p.id));
            }
            if p.id.is_empty() || p.credential.is_empty() || p.public_key.is_empty() || p.rp_id.is_empty() {
                return Err(format!("passkey {:?}: an empty field", p.id));
            }
            if !ids.insert(p.id.as_str()) || !creds.insert(p.credential.as_str()) {
                return Err(format!("passkey {}: listed twice", p.id));
            }
        }
        Ok(())
    }
}

/// The passkeys: an empty list with no file, `Err` when the file is there and
/// cannot be read — and then nobody signs in until the console sees to it.
pub fn read_passkeys(dir: &Path) -> Result<PasskeysFile, String> {
    let p = passkeys_path(dir);
    let Some(bytes) = read_regular(&p)? else { return Ok(PasskeysFile::empty()) };
    let f: PasskeysFile = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", p.display()))?;
    f.check().map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(f)
}

pub fn write_passkeys(dir: &Path, f: &PasskeysFile) -> Result<(), String> {
    f.check()?;
    let json = serde_json::to_string_pretty(f).map_err(|e| e.to_string())? + "\n";
    write_owner_only(dir, "web-passkeys", &passkeys_path(dir), json)
}

/// Read, change and write the passkeys under one lock-free read-modify-write.
/// serve is the file's only writer and calls this from one place at a time
/// (`WebAccess`'s mutex), so the read and the write cannot interleave with
/// another writer of its own.
pub fn update_passkeys<T>(dir: &Path, f: impl FnOnce(&mut PasskeysFile) -> Result<T, String>) -> Result<T, String> {
    let mut file = read_passkeys(dir)?;
    let out = f(&mut file)?;
    write_passkeys(dir, &file)?;
    Ok(out)
}

/// A passkey's answer to a challenge, decoded.
pub struct Assertion {
    pub credential: Vec<u8>,
    pub client_data: Vec<u8>,
    pub auth_data: Vec<u8>,
    pub signature: Vec<u8>,
}

/// The enrolled passkeys, for whoever asks the owner to use one: web access
/// signs in with it, and the MCP endpoint approves a client with it. One lock
/// over the file, so a sign counter two of them move goes only forward.
pub struct Passkeys {
    dir: PathBuf,
    lock: std::sync::Mutex<()>,
}

impl Passkeys {
    pub fn new(dir: PathBuf) -> Passkeys {
        Passkeys { dir, lock: Default::default() }
    }

    pub fn update<T>(&self, f: impl FnOnce(&mut PasskeysFile) -> Result<T, String>) -> Result<T, String> {
        let _k = self.lock.lock().unwrap();
        update_passkeys(&self.dir, f)
    }

    /// The credential ids enrolled under `rp_id`, for a browser to choose from.
    pub fn credentials(&self, rp_id: &str) -> Result<Vec<String>, String> {
        Ok(read_passkeys(&self.dir)?.passkeys.into_iter().filter(|k| k.rp_id == rp_id).map(|k| k.credential).collect())
    }

    /// The ids of every passkey enrolled now.
    pub fn ids(&self) -> Result<std::collections::BTreeSet<String>, String> {
        Ok(read_passkeys(&self.dir)?.passkeys.into_iter().map(|k| k.id).collect())
    }

    /// Which passkey signed `challenge` on `origin`, its counter moved on.
    pub fn check(&self, a: &Assertion, challenge: &[u8], origin: &str, rp_id: &str) -> Result<String, String> {
        use super::webauthn;
        let _k = self.lock.lock().unwrap();
        let f = read_passkeys(&self.dir)?;
        let want = webauthn::b64url(&a.credential);
        let pk = f.passkeys.iter().find(|p| p.credential == want && p.rp_id == rp_id).ok_or("an unknown passkey")?;
        let key = webauthn::cose_key(&webauthn::unb64url(&pk.public_key)?)?;
        let count = webauthn::assert(&a.client_data, &a.auth_data, &a.signature, &key, pk.sign_count, challenge, origin, rp_id)?;
        let id = pk.id.clone();
        let at = worktrees_core::sysclock::now_epoch();
        update_passkeys(&self.dir, |f| {
            if let Some(p) = f.passkeys.iter_mut().find(|p| p.id == id) {
                p.sign_count = count;
                p.last_used = Some(at);
            }
            Ok(())
        })?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-web-file-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn on() -> Saved {
        Saved { version: VERSION, on: true, port: 51234, https_port: 443, login: Some("owner@example.com".into()) }
    }

    fn key(id: &str) -> Passkey {
        Passkey {
            id: id.into(),
            credential: format!("cred-{id}"),
            public_key: "pk".into(),
            alg: -7,
            sign_count: 0,
            rp_id: "host.tail0.ts.net".into(),
            name: "Mac Mini".into(),
            created_at: 1,
            last_used: None,
        }
    }

    #[test]
    fn the_opt_in_round_trips_owner_only() {
        let d = dir("round");
        assert_eq!(read(&d), Ok(None), "no file is off");
        write(&d, &on()).unwrap();
        assert_eq!(read(&d).unwrap(), Some(on()));
        assert_eq!(fs::metadata(path(&d)).unwrap().permissions().mode() & 0o777, 0o600);
        let off = Saved { on: false, ..on() };
        write(&d, &off).unwrap();
        assert_eq!(read(&d).unwrap(), Some(off), "off keeps the port and the login");
        write(&d, &Saved::off()).unwrap();
        assert_eq!(read(&d).unwrap(), Some(Saved::off()));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_is_not_exactly_an_opt_in_is_unreadable() {
        let d = dir("strict");
        write(&d, &on()).unwrap();
        let good: serde_json::Value = serde_json::from_slice(&fs::read(path(&d)).unwrap()).unwrap();
        let bad = |f: &dyn Fn(&mut serde_json::Value)| {
            let mut v = good.clone();
            f(&mut v);
            fs::write(path(&d), v.to_string()).unwrap();
            read(&d)
        };
        assert!(bad(&|v| v["extra"] = 1.into()).is_err(), "unknown key");
        assert!(bad(&|v| v["version"] = 2.into()).is_err(), "newer version");
        assert!(bad(&|v| v["https_port"] = 0.into()).is_err(), "no https port");
        assert!(bad(&|v| v["port"] = 70000.into()).is_err(), "out of range");
        assert!(bad(&|v| v["login"] = "a b@c".into()).is_err(), "a space in a login");
        assert!(bad(&|v| { v.as_object_mut().unwrap().remove("login"); }).is_err(), "on with no login");
        assert!(bad(&|_| {}).is_ok(), "and the untouched file reads");
        fs::remove_file(path(&d)).unwrap();
        std::os::unix::fs::symlink(d.join("elsewhere"), path(&d)).unwrap();
        fs::write(d.join("elsewhere"), good.to_string()).unwrap();
        assert!(read(&d).is_err(), "a link at the name is not followed");
        assert!(write(&d, &Saved { login: None, ..on() }).is_err(), "nor is an unreadable opt-in written");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn passkeys_round_trip_and_refuse_what_they_cannot_be() {
        let d = dir("keys");
        assert_eq!(read_passkeys(&d).unwrap(), PasskeysFile::empty());
        update_passkeys(&d, |f| {
            f.passkeys.push(key("a"));
            Ok(())
        })
        .unwrap();
        assert_eq!(read_passkeys(&d).unwrap().passkeys, vec![key("a")]);
        assert_eq!(fs::metadata(passkeys_path(&d)).unwrap().permissions().mode() & 0o777, 0o600);
        let twice = update_passkeys(&d, |f| {
            f.passkeys.push(key("a"));
            Ok(())
        });
        assert!(twice.is_err(), "the same id twice is refused, and not written");
        assert_eq!(read_passkeys(&d).unwrap().passkeys.len(), 1);
        let rsa_less = update_passkeys(&d, |f| {
            f.passkeys.push(Passkey { alg: -8, ..key("b") });
            Ok(())
        });
        assert!(rsa_less.is_err(), "an algorithm we do not verify");
        fs::write(passkeys_path(&d), r#"{"version":1,"passkeys":[],"x":1}"#).unwrap();
        assert!(read_passkeys(&d).is_err(), "an unknown key makes the file unreadable");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn logins_are_plain_names() {
        for good in ["owner@example.com", "host.tail0.ts.net", "a+b@c.d"] {
            assert!(login_ok(good).is_ok(), "{good}");
        }
        for bad in ["", "a b", "a\"b", "a/b", "a\nb", "<a>", "é@x"] {
            assert!(login_ok(bad).is_err(), "{bad:?}");
        }
    }

    /// Every name the page can send is one the file takes, so Allow never
    /// refuses a passkey the browser has already made.
    #[test]
    fn a_name_the_page_allows_is_one_the_file_takes() {
        for (sent, kept) in [
            ("é".repeat(64), "é".repeat(32)),
            ("字".repeat(64), "字".repeat(21)),
            ("📱".repeat(32), "📱".repeat(16)),
            ("a".repeat(64), "a".repeat(64)),
            (" iPhone\n".into(), "iPhone".into()),
            ("\u{7}".into(), "Passkey".into()),
        ] {
            let name = passkey_name(&sent);
            assert_eq!(name, kept);
            let f = PasskeysFile { version: VERSION, passkeys: vec![Passkey { name, ..key("a") }] };
            f.check().unwrap_or_else(|e| panic!("{sent:?}: {e}"));
        }
    }
}
