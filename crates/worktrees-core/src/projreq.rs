//! A workspace chat's request for a project (docs/proposals/ideas-and-workspaces.md,
//! slice 3; the owner's yes of 2026-12-01): "clone this", "make a new project
//! called that", "add this folder". A chat ASKS; nothing it sends is run.
//!
//! - **A request is structured data, never argv** (ADR 0001). It names a URL, a
//!   folder name or an absolute folder, each checked here by the same rules the
//!   app's dialogs use (`clone::parse_source`, `clone::valid_dir_name`). It never
//!   carries a command, a hook, a program or a credential: a URL with a user or
//!   password in it is refused, because a token must never sit in this file.
//! - **The person approves each exact operation in the existing dialog** (Clone
//!   from URL…, New project…, Add existing…), filled in from the request and
//!   aimed at the chat's own workspace, and that dialog's own checks and
//!   button do the work. This store only records the question and its answer.
//! - **No chat grants itself reach.** A chat's projects were fixed at its launch
//!   (`workspacechats::Access`); one added for it is read only by a chat started
//!   (or resumed) after. A request naming a folder inside a private project, or
//!   inside the workspaces' own folder, is refused in ONE voice that does not
//!   say whether such a folder exists.
//! - **A clone is never made twice.** The answer records the project's root.
//!   Done with the project not (yet) in the workspace is `partial`: what is left
//!   is the membership alone, and a partial request is never reviewed again.
//!
//! The file is `project-requests.json` beside `workspaces.json`, written under
//! an flock and `fsx::write_atomic`, as that file is (`workspaces::edit_at`).
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const FILE: &str = "project-requests.json";
/// Pending requests a workspace may hold at once: a chat that loops is told so.
pub const MAX_PENDING: usize = 8;
/// What a request's `why` keeps, in characters.
pub const WHY_MAX: usize = 400;
/// Answered requests kept per workspace, newest first, so the file stays small.
pub const KEEP_ANSWERED: usize = 20;

static WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// Clone `url` (into a folder the person picks), as `name` if given.
    Clone {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// A new, empty project called `name` (where: the person picks).
    Create { name: String },
    /// An existing checkout at `dir`.
    Add { dir: String },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Pending,
    Declined,
    /// Made and registered, but not (yet) in the workspace: `root` says which.
    Partial,
    Done,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    /// The workspace it is for: the asking chat's own.
    pub ws: String,
    /// The chat that asked.
    pub chat: String,
    /// When, `YYYY-MM-DDTHH:MM:SSZ`.
    pub at: String,
    #[serde(flatten)]
    pub what: What,
    /// The chat's reason, one line.
    pub why: String,
    pub state: State,
    /// The project it became (its root), once answered `done` or `partial`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<String>,
    /// Who asked, as the app names it: a workspace chat (`chat` is its id) or
    /// an idea conversation (`chat` is the conversation's id). Absent in a
    /// request an older build filed: a chat, by an unknown title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asker: Option<Asker>,
}

/// The conversation that asked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Asker {
    /// `chat` or `idea`.
    pub kind: String,
    /// Its title when it asked.
    pub title: String,
    /// For an idea conversation, its idea's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<String>,
}

impl Request {
    /// What a workspace's project entry records of this request's asker.
    pub fn added_by(&self) -> crate::workspaces::AddedBy {
        let a = self.asker.clone().unwrap_or_default();
        crate::workspaces::AddedBy {
            kind: if a.kind.is_empty() { "chat".into() } else { a.kind },
            id: self.chat.clone(),
            title: a.title,
            at: crate::desksessions::now_iso(),
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
pub struct RequestsFile {
    #[serde(default)]
    pub requests: Vec<Request>,
}

/// The file beside `ws_file` (`workspaces.json`).
pub fn path_beside(ws_file: &Path) -> PathBuf {
    ws_file.with_file_name(FILE)
}

pub fn read_at(p: &Path) -> Result<RequestsFile, String> {
    match fs::read(p) {
        Ok(b) if b.iter().all(u8::is_ascii_whitespace) => Ok(RequestsFile::default()),
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(RequestsFile::default()),
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}

/// Every workspace's pending requests, oldest first: what the app shows and
/// announces.
pub fn pending_at(ws_file: &Path) -> Result<Vec<Request>, String> {
    let mut v: Vec<Request> = read_at(&path_beside(ws_file))?.requests.into_iter().filter(|r| r.state == State::Pending).collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(v)
}

/// One request of `ws`, by id.
pub fn find_at(ws_file: &Path, ws: &str, id: &str) -> Result<Request, String> {
    list_at(ws_file, ws)?.into_iter().find(|r| r.id == id).ok_or_else(|| format!("request {id} is not one of this workspace's (answered and cleared, or never made)"))
}

/// One workspace's requests, newest first.
pub fn list_at(ws_file: &Path, ws: &str) -> Result<Vec<Request>, String> {
    let mut v: Vec<Request> = read_at(&path_beside(ws_file))?.requests.into_iter().filter(|r| r.ws == ws).collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(v)
}

fn edit_at<T>(ws_file: &Path, f: impl FnOnce(&mut RequestsFile) -> Result<T, String>) -> Result<T, String> {
    crate::workspaces::refuse_real(ws_file, &crate::workspaces::path(), crate::registry::real_writes_forbidden())?;
    let p = path_beside(ws_file);
    let _serial = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = p.parent().ok_or("the requests' path has no parent")?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock_path = dir.join(format!("{FILE}.lock"));
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("{}: {e}", lock_path.display()))?;
    // SAFETY: flock gets a live descriptor; `lock` outlives the critical
    // section and closing it releases the lock on every exit path.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!("could not lock {}", lock_path.display()));
    }
    let mut file = read_at(&p)?;
    let before = file.clone();
    let out = f(&mut file)?;
    if file != before {
        let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        crate::fsx::write_atomic(&p, json.as_bytes(), Some(std::os::unix::fs::PermissionsExt::from_mode(0o600))).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    drop(lock);
    Ok(out)
}

/// What a chat sends, before it is checked.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub kind: String,
    pub url: Option<String>,
    pub name: Option<String>,
    pub dir: Option<String>,
    pub why: String,
}

/// The one refusal for a folder a chat may not ask for: it does not say
/// whether the folder exists, is a project, or is private.
pub fn not_askable(dir: &str) -> String {
    format!("{dir}: not a folder this chat can ask for. Ask the person to add it from the app, if they want it here")
}

/// One line of free text: controls and invisible characters out, whitespace
/// folded, at most `max` characters.
fn one_line(s: &str, max: usize) -> String {
    let t: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !crate::harness::invisible(*c)).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > max { format!("{}…", t.chars().take(max).collect::<String>()) } else { t }
}

/// `p` with its longest existing prefix resolved (`/var` is `/private/var` on
/// macOS): so a folder that is not there is judged where it WOULD be, and the
/// answer cannot tell a reader whether it exists.
fn canonical_prefix(p: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut cur = p.to_path_buf();
    loop {
        if let Ok(c) = fs::canonicalize(&cur) {
            return rest.iter().rev().fold(c, |acc, n| acc.join(n));
        }
        match (cur.file_name().map(|n| n.to_os_string()), cur.parent()) {
            (Some(n), Some(up)) => {
                rest.push(n);
                cur = up.to_path_buf();
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// Check `ask` into a [`What`]. `refused` holds the folders a request may not
/// name (the private projects' roots and the workspaces' folder), canonical.
pub fn check(ask: &Ask, refused: &[PathBuf]) -> Result<(What, String), String> {
    let why = one_line(&ask.why, WHY_MAX);
    if why.is_empty() {
        return Err("why is required: one line the person reads beside the request".into());
    }
    let t = |o: &Option<String>| o.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let what = match ask.kind.trim() {
        "clone" => {
            let url = t(&ask.url).ok_or("url is required for a clone")?;
            let src = crate::clone::parse_source(&url)?;
            // A local repository is a folder: `add`, where the private rule
            // applies. A clone of one would copy a private project's history
            // into a project that is not.
            if src.url.starts_with("file://") {
                return Err("a file:// url is a folder on this machine: ask with kind add and its dir".into());
            }
            if crate::clone::redact_url(&src.url) != src.url {
                return Err("the url carries a user or a password: ask without it (the person's own git credentials apply)".into());
            }
            let name = t(&ask.name);
            if let Some(n) = &name {
                crate::clone::valid_dir_name(n)?;
            }
            What::Clone { url: src.url, name }
        }
        "create" => {
            let name = t(&ask.name).ok_or("name is required for a new project")?;
            crate::clone::valid_dir_name(&name)?;
            What::Create { name }
        }
        "add" => {
            let raw = t(&ask.dir).ok_or("dir is required to add a folder")?;
            if raw.chars().any(|c| c.is_control() || crate::harness::invisible(c)) {
                return Err("dir has a control or invisible character".into());
            }
            let p = crate::clone::expand_home(&raw);
            if !p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return Err(format!("dir must be an absolute path (or start with ~), with no '..': got {raw:?}"));
            }
            let at = canonical_prefix(&p);
            if refused.iter().any(|r| at.starts_with(r) || p.starts_with(r)) {
                return Err(not_askable(&raw));
            }
            What::Add { dir: p.to_string_lossy().into_owned() }
        }
        other => return Err(format!("kind must be clone, create or add: got {other:?}")),
    };
    Ok((what, why))
}

/// Record a checked request from `chat` for `ws`. The same pending request
/// asked again is the one already there (a retried call makes no second).
pub fn add_at(ws_file: &Path, ws: &str, chat: &str, what: What, why: String) -> Result<(Request, bool), String> {
    add_by_at(ws_file, ws, chat, None, what, why)
}

/// [`add_at`], saying who asked.
pub fn add_by_at(ws_file: &Path, ws: &str, chat: &str, asker: Option<Asker>, what: What, why: String) -> Result<(Request, bool), String> {
    let asker = asker.map(|a| Asker { title: one_line(&a.title, 120), ..a });
    edit_at(ws_file, |f| {
        if let Some(r) = f.requests.iter().find(|r| r.ws == ws && r.state == State::Pending && r.what == what) {
            return Ok((r.clone(), false));
        }
        let pending = f.requests.iter().filter(|r| r.ws == ws && r.state == State::Pending).count();
        if pending >= MAX_PENDING {
            return Err(format!(
                "this workspace already has {pending} requests waiting for the person: wait for them to answer one"
            ));
        }
        let r = Request {
            id: crate::ulid::new(),
            ws: ws.to_string(),
            chat: chat.to_string(),
            at: crate::desksessions::now_iso(),
            what,
            why,
            state: State::Pending,
            root: None,
            answered: None,
            asker,
        };
        f.requests.push(r.clone());
        Ok((r, true))
    })
}

/// The person's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Decline,
    /// The dialog made `root` (canonical); `member`: it is in the workspace now.
    Done { root: String, member: bool },
}

/// Answer request `id` of `ws`. A declined or done request is answered once:
/// asked again it is refused and nothing is written. A partial one takes only
/// `Done` (the membership finished); never a decline, never a second review.
pub fn answer_at(ws_file: &Path, ws: &str, id: &str, answer: Answer) -> Result<Request, String> {
    edit_at(ws_file, |f| {
        let keep = KEEP_ANSWERED;
        let r = f
            .requests
            .iter_mut()
            .find(|r| r.id == id && r.ws == ws)
            .ok_or_else(|| format!("request {id} is not one of this workspace's (answered and cleared, or never made)"))?;
        match (r.state, &answer) {
            (State::Pending, _) => {}
            (State::Partial, Answer::Done { root, .. }) if r.root.as_deref() == Some(root.as_str()) => {}
            (State::Partial, Answer::Done { .. }) => return Err(format!("request {id} already made its project ({}): only its membership is left", r.root.as_deref().unwrap_or("?"))),
            (State::Partial, Answer::Decline) => return Err(format!("request {id} already made its project: it can no longer be declined")),
            (s, _) => return Err(format!("request {id} is already answered ({})", serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())),
        }
        r.answered = Some(crate::desksessions::now_iso());
        match answer {
            Answer::Decline => r.state = State::Declined,
            Answer::Done { root, member } => {
                r.root = Some(root);
                r.state = if member { State::Done } else { State::Partial };
            }
        }
        let out = r.clone();
        // Old answers go, oldest first, past the workspace's keep.
        let mut answered: Vec<String> = f.requests.iter().filter(|x| x.ws == ws && matches!(x.state, State::Declined | State::Done)).map(|x| x.id.clone()).collect();
        answered.sort();
        if answered.len() > keep {
            let drop: std::collections::HashSet<String> = answered[..answered.len() - keep].iter().cloned().collect();
            f.requests.retain(|x| !drop.contains(&x.id));
        }
        Ok(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-projreq-{}", crate::ulid::new()));
        fs::create_dir_all(&d).unwrap();
        d.join("workspaces.json")
    }
    fn ask(kind: &str, url: Option<&str>, name: Option<&str>, dir: Option<&str>) -> Ask {
        Ask { kind: kind.into(), url: url.map(Into::into), name: name.map(Into::into), dir: dir.map(Into::into), why: "the plan needs it".into() }
    }

    /// Structured data only, each field by the dialogs' own rules.
    #[test]
    fn a_request_is_checked_data_and_never_carries_a_credential_or_an_option() {
        let ok = check(&ask("clone", Some("https://github.com/a/b.git"), None, None), &[]).unwrap();
        assert_eq!(ok.0, What::Clone { url: "https://github.com/a/b.git".into(), name: None });
        assert!(check(&ask("clone", Some("https://me:tok@github.com/a/b.git"), None, None), &[]).unwrap_err().contains("password"));
        assert!(check(&ask("clone", Some("--upload-pack=touch /tmp/x"), None, None), &[]).is_err());
        assert!(check(&ask("clone", Some("file:///Users/x/secret"), None, None), &[]).unwrap_err().contains("kind add"));
        assert!(check(&ask("clone", Some("/Users/x/secret"), None, None), &[]).is_err());
        assert!(check(&ask("clone", Some("https://github.com/a/b.git"), Some("../up"), None), &[]).is_err());
        assert!(check(&ask("create", None, Some(".hidden"), None), &[]).is_err());
        assert_eq!(check(&ask("create", None, Some("tidy"), None), &[]).unwrap().0, What::Create { name: "tidy".into() });
        assert!(check(&ask("add", None, None, Some("relative/dir")), &[]).is_err());
        assert!(check(&ask("add", None, None, Some("/a/../b")), &[]).is_err());
        assert!(check(&ask("run", None, None, None), &[]).is_err());
        let mut no_why = ask("create", None, Some("tidy"), None);
        no_why.why = " \u{7} ".into();
        assert!(check(&no_why, &[]).is_err());
    }

    /// A folder inside a private project or the workspaces' folder: one
    /// voice, whether or not it exists.
    #[test]
    fn a_folder_inside_a_refused_root_is_refused_in_one_voice() {
        let d = tmp();
        let private = d.parent().unwrap().join("secret");
        fs::create_dir_all(private.join("inner")).unwrap();
        let refused = vec![fs::canonicalize(&private).unwrap()];
        let there = private.join("inner").to_string_lossy().into_owned();
        let not_there = private.join("nope").to_string_lossy().into_owned();
        let a = check(&ask("add", None, None, Some(&there)), &refused).unwrap_err();
        let b = check(&ask("add", None, None, Some(&not_there)), &refused).unwrap_err();
        assert_eq!(a, not_askable(&there));
        assert_eq!(b, not_askable(&not_there));
        let elsewhere = d.parent().unwrap().join("open").to_string_lossy().into_owned();
        assert!(check(&ask("add", None, None, Some(&elsewhere)), &refused).is_ok());
    }

    /// Declined or done: answered once, a second answer writes nothing. A
    /// partial one finishes with its own root only, and never re-reviews.
    #[test]
    fn an_answered_or_stale_request_writes_nothing_and_a_partial_one_never_clones_twice() {
        let f = tmp();
        let w = "W1";
        let (what, why) = check(&ask("clone", Some("https://github.com/a/b.git"), None, None), &[]).unwrap();
        let (r, new) = add_at(&f, w, "C1", what.clone(), why.clone()).unwrap();
        assert!(new);
        let (again, new2) = add_at(&f, w, "C1", what.clone(), why.clone()).unwrap();
        assert!(!new2 && again.id == r.id, "the same ask is the same request");
        // Another workspace's id answers nothing.
        assert!(answer_at(&f, "W2", &r.id, Answer::Decline).is_err());
        let d = answer_at(&f, w, &r.id, Answer::Decline).unwrap();
        assert_eq!(d.state, State::Declined);
        let before = fs::read(path_beside(&f)).unwrap();
        assert!(answer_at(&f, w, &r.id, Answer::Done { root: "/x".into(), member: true }).is_err());
        assert!(answer_at(&f, w, &r.id, Answer::Decline).is_err());
        assert_eq!(fs::read(path_beside(&f)).unwrap(), before, "a stale answer writes nothing");
        // Partial: the clone happened, the membership did not.
        let (r2, _) = add_at(&f, w, "C1", What::Create { name: "tidy".into() }, why.clone()).unwrap();
        let p = answer_at(&f, w, &r2.id, Answer::Done { root: "/p/tidy".into(), member: false }).unwrap();
        assert_eq!((p.state, p.root.as_deref()), (State::Partial, Some("/p/tidy")));
        assert!(answer_at(&f, w, &r2.id, Answer::Decline).is_err());
        assert!(answer_at(&f, w, &r2.id, Answer::Done { root: "/p/other".into(), member: true }).is_err(), "never a second project");
        let done = answer_at(&f, w, &r2.id, Answer::Done { root: "/p/tidy".into(), member: true }).unwrap();
        assert_eq!(done.state, State::Done);
    }

    #[test]
    fn a_workspace_holds_a_bounded_number_of_pending_requests() {
        let f = tmp();
        for i in 0..MAX_PENDING {
            add_at(&f, "W", "C", What::Create { name: format!("p{i}") }, "why".into()).unwrap();
        }
        assert!(add_at(&f, "W", "C", What::Create { name: "one-more".into() }, "why".into()).unwrap_err().contains("waiting"));
        assert!(add_at(&f, "Other", "C", What::Create { name: "one-more".into() }, "why".into()).is_ok());
    }
}
