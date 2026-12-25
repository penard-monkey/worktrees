//! The resolver: every row's capability and objects, checked before its body.
//!
//! Server Edition Phase 2, R1 (`docs/proposals/server-edition-phase2.md` §3.3).
//! A row declares the capability it needs and the objects its arguments name
//! (`dispatch.rs`); [`authorize`] runs them, in order, against the grant of the
//! caller's (principal, device) pair:
//!
//! 1. the exposure — `ClientLocal` is never run, `HostConsole` and `Loopback`
//!    only for the console;
//! 2. the row's capability;
//! 3. each object: the argument is read, resolved to a project (a canonical
//!    registry root) and checked against the grant's scope, and the CANONICAL
//!    value is written back into the arguments, so the body acts on exactly
//!    what was checked.
//!
//! The body then runs on a `Ctx` narrowed to the same scope (`Ctx::scoped`),
//! so the api's own guard answers with the caller's roots: two checks, as R1
//! asked. Results and events are cut down to the scope in `scope.rs`.
//!
//! **A refusal says the same thing whether the object is missing or outside
//! the scope** — `not found or not in this device's scope` — so a scoped device
//! cannot probe which paths, projects or sessions exist. The real reason rides
//! in [`Refusal::detail`], for the host's eyes. The console is the exception,
//! and only in what it is TOLD: nothing is outside its scope, so it gets the
//! detail, which for a missing file or session is the error the body itself
//! would have given before this existed — loopback behaviour stays as it was.

use std::path::{Path, PathBuf};

use serde_json::Value;
use worktrees_core::authz::{self, Access, Capability, Caller, DeviceId, Grant, Requirement};
use worktrees_core::fetchpolicy::Pin;
use worktrees_core::tmux::PaneList;

use super::dispatch::{Args, Call, Exposure, Row};
use super::scope::Filter;

/// What an optional project argument's ABSENCE means, per row: each absent
/// form is a different act, so the table says which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Absent {
    /// Nothing more to check (a global read with an optional focus project).
    Free,
    /// The host-wide form: the effective scope must be `"*"`.
    AllScope,
    /// The host-wide form, an `admin` act: `admin` and scope `"*"`.
    AdminAll,
    /// The console only (`sync_apply`'s adopt form, §8 gap 4).
    Console,
}

/// One object a row's arguments name. The `&str`s are argument names, spelled
/// as the row reads them (`a.get("repo")`).
#[derive(Clone, Copy, Debug)]
pub enum Obj {
    /// The argument canonicalizes to EXACTLY a registered root (§3.3) — stricter
    /// than `guard_under_projects`, which takes anything under one. A root that
    /// no longer exists on disk still matches its registry key verbatim, so a
    /// deleted project can be removed.
    Project(&'static str),
    /// [`Obj::Project`] when present (non-null, non-empty); [`Absent`] when not.
    OptProject(&'static str, Absent),
    /// `project(repo)` and a slug that is `(main)` or one path component, and
    /// names a place that EXISTS: the main checkout, or a directory under the
    /// project's `.worktrees/` — `place_index`'s own rule, as a stat, because
    /// a dock shell's every keystroke resolves its place.
    Place(&'static str, &'static str),
    /// A slug alone, of the project an earlier object resolved, by the same
    /// rule (an optional place: `doctor`'s whole-project form).
    Slug(&'static str),
    /// A PLACE root: a registered root, or a direct child of its `.worktrees/`.
    Root(&'static str),
    /// An existing path under a registered project, owned by the innermost
    /// project that contains it, and its path class's requirement (§7): the
    /// class can RAISE the capability the row needs ([`file_requirement`]).
    File(&'static str),
    /// [`Obj::File`] for a yes/no question about the file (`file_readable`).
    /// A refusal for a missing, out-of-scope or unreadable file is answered
    /// `false` and the body does not run, which is what the body answers for a
    /// missing file, so the three look alike. The dispatcher does that
    /// (`dispatch::call_in`); the refusal keeps its real kind and reason.
    Probe(&'static str),
    /// A tmux session that belongs to a place in scope (§8 gap 3).
    Session(&'static str),
    /// A tmux session of the project another argument named (that argument's
    /// object must come first in the row).
    SessionIn(&'static str, &'static str),
    /// A tmux session of one place: (session, repo, slug), the place resolved
    /// earlier in the row.
    SessionOf(&'static str, &'static str, &'static str),
    /// A tmux attach this connection opened (§8 gap 16).
    Attach(&'static str),
    /// [`Obj::Attach`] for a CLOSE, which is idempotent: closing an attach
    /// this connection does not own is answered `ok` without running the body
    /// — what closing a missing one always was, and indistinguishable from it
    /// ([`RefusalKind::NoopNotOwned`]). A pane replaced on reconnect
    /// closes its old id over the NEW socket (#525), and on a restarted serve
    /// that id may name someone else's attach; it must neither close it nor
    /// turn a routine stale close into an error.
    Close(&'static str),
    /// Whose dock shells `(repo, slug)` names: a place (`place(repo, slug)`),
    /// or, for `repo` = `term::WORKSPACE_SCOPE`, a workspace (`slug` its
    /// id, `workspace(slug)`): the CONSOLE's alone, since its shells start in
    /// the host's home directory. Any other caller is refused as an
    /// out-of-scope place is, before `workspaces.json` is read.
    ShellScope(&'static str, &'static str),
    /// A dock shell: `shell_scope(repo, slug)` and a `u32` index.
    Shell(&'static str, &'static str, &'static str),
    /// An optional nested `{repo, slug, index}` (`resolve_term_paths.shell`).
    ShellRef(&'static str),
    /// A clone job THIS connection started: its id is namespaced per
    /// connection on the way in, so no other connection can name it.
    Job(&'static str),
    /// The id a new clone job will have, namespaced the same way.
    NewJob(&'static str),
    /// A device of the caller's own principal (§2.8); another principal's
    /// reads as missing. The console's principal is the owner.
    Device(&'static str),
    /// A device the caller may REVOKE (§2.5): its own, always; another of its
    /// principal only with `admin` — which also makes the act drive-class for
    /// step-up. Another principal's device reads as missing.
    Revocable(&'static str),
    /// A path where a project WILL be: `admin` (the row's) and scope `"*"`.
    NewPath(&'static str),
    /// A URL the host will fetch from (§3.4, `clone_project`): from a device,
    /// https only, and no host that is — or resolves to — a loopback,
    /// link-local, private or unspecified address, so a device can neither
    /// read an unregistered repo on the host's disk nor borrow the host's
    /// network position. The resolved addresses are PINNED for the body's git
    /// (gap 17, `worktrees_core::fetchpolicy`). The console is unaffected.
    RemoteUrl(&'static str),
    /// `project_prs.places`: each `{slug}` of the row's project passes the
    /// slug rule.
    Places(&'static str),
    /// `reorder_projects.roots`: every element a registered root in scope.
    Roots(&'static str),
    /// Strings scraped from text that MAY name files (`resolve_*_paths.paths`).
    /// Not objects: the body resolves each against the caller's roots (the
    /// scoped `project_roots`), and one that resolves nowhere is a null, never
    /// a refusal of the whole batch — which is what it is for the console too.
    Candidates(&'static str),
    /// No project object. Allowed to any caller holding the capability, and only
    /// for a row on `GLOBAL_OK` (a test holds the two together).
    Global,
    /// A multi-project read whose RESULT goes through the filter.
    Filtered(Filter),
    /// Host-wide: the effective scope must be `"*"`.
    All,
    /// Answered for the console only; a remote caller gets
    /// `unavailable-remote` (§8 gap 7: a loopback URL means nothing off the
    /// host, and carries the docs server's token).
    NotRemote,
    /// The inner object when its argument is present (non-null, non-empty).
    Opt(&'static Obj),
    /// An idea (idea board, phase S): a ULID the engine's index of its own
    /// ideas folder resolves (`ideas::Index::resolve`). Ideas are the host's,
    /// not a project's: only `HostConsole` rows name one.
    Idea(&'static str),
    /// A conversation of an idea: `(conv, id)`, a ULID in that idea's record
    /// (`ideasessions::find_at`). The idea is resolved too.
    IdeaConv(&'static str, &'static str),
    /// A named workspace (`workspaces.json`, `Ctx::workspaces_file`): an id
    /// the list has. Workspaces are the host's, not a project's: only
    /// `HostConsole` rows name one.
    Workspace(&'static str),
    /// A chat of a workspace: `(conv, id)`, a ULID in that workspace's
    /// `chats.json` (`workspacechats::find_at`). The workspace is resolved too.
    WorkspaceChat(&'static str, &'static str),
    /// A share (group chat §2), read from `shares.json` on every request: for
    /// the console, one that exists; for anyone else, one that names the
    /// caller's principal among its guests — another's reads as missing. An
    /// unreadable file refuses every guest.
    Share(&'static str),
    /// A guest row's own view (group chat §2, §2.2): no project object — a
    /// guest holds none — and the body reads only what that row allows. For
    /// a device, `shares.json` must be readable: an unreadable file refuses
    /// every guest, on every guest row.
    Guest,
}

impl Obj {
    /// The arguments this object covers, for the drift test.
    pub fn args(&self) -> Vec<&'static str> {
        use Obj::*;
        match *self {
            Project(a) | OptProject(a, _) | Slug(a) | Root(a) | File(a) | Probe(a) | Session(a) | Attach(a) | Close(a) | ShellRef(a) | Job(a)
            | NewJob(a) | Device(a) | Revocable(a) | NewPath(a) | RemoteUrl(a) | Places(a) | Roots(a) | Candidates(a) => vec![a],
            SessionIn(s, _) => vec![s],
            Idea(a) | Share(a) | Workspace(a) => vec![a],
            IdeaConv(c, i) | WorkspaceChat(c, i) => vec![c, i],
            Place(r, s) | ShellScope(r, s) => vec![r, s],
            SessionOf(s, _, _) => vec![s],
            Shell(r, s, i) => vec![r, s, i],
            Global | Filtered(_) | All | NotRemote | Guest => vec![],
            Opt(o) => o.args(),
        }
    }

    /// The argument whose absence makes an [`Obj::Opt`] skip.
    fn primary(&self) -> Option<&'static str> {
        self.args().first().copied()
    }

    pub fn is_global(&self) -> bool {
        matches!(self, Obj::Global)
    }

    pub fn filter(&self) -> Option<Filter> {
        match self {
            Obj::Filtered(f) => Some(*f),
            _ => None,
        }
    }

    /// A refusal of this object is the answer `false` ([`Obj::Probe`]).
    pub fn answers_false(&self) -> bool {
        matches!(self, Obj::Probe(_))
    }
}

// ── refusals ─────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    /// A `ClientLocal` row, over any socket.
    ClientLocal,
    /// A `HostConsole` row, from anything but the console.
    ConsoleOnly,
    /// A `Loopback` row, from anything but the loopback listener.
    LoopbackOnly,
    /// A row that answers only on the host (`open_docs_viewer`).
    UnavailableRemote,
    /// The grant lacks the capability, or the scope `"*"`, the act needs.
    Denied,
    /// The object does not exist, or is outside the scope — one answer.
    NotFound,
    /// An argument the resolver had to read is malformed. Its error is the one
    /// `Args::get` gives the body, and names nothing that exists.
    BadArgs,
    /// An idempotent act on something that is not there for this caller
    /// ([`Obj::Close`]): the dispatcher answers `ok` and does not run the body.
    /// An id another connection owns and an id nobody owns land here alike,
    /// so the wire cannot tell them apart; the audit lane records it as a
    /// refused act (§5.2) at the one place it is turned into `ok`,
    /// `dispatch::call_in_seen`.
    NoopNotOwned,
    /// A device asked the host to FETCH from somewhere only the host can
    /// reach — a local path, or a loopback, link-local or private address —
    /// or over anything but https ([`Obj::RemoteUrl`]).
    LocalFetch,
    /// A device's agent launch while the host's device-launched lanes are at
    /// their limit (§6, LLM10): not the resolver's, but the dispatcher's next
    /// step (`provenance::device_lane_gate`), and a refusal all the same.
    DeviceLanes,
    /// A drive-class act from a device whose step-up is due (§2.5):
    /// `dispatch::stepup_gate`, after the objects resolved.
    StepUp,
    /// A device's non-read act while the audit log cannot take its record
    /// (§5.1, the device half): `dispatch::audit_gate`. The console fails
    /// open; a device fails closed.
    AuditUnavailable,
    /// A device's drive-class act whose audit record its budget cannot pay
    /// for (§5.1, `audit::DRIVE`): refused before it runs, so no dangerous
    /// act runs without a record of its own. The last step before the body.
    AuditBudget,
}

/// Why a request was not run. `detail` is the real reason, never sent to a
/// device; slice 3's audit record keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub kind: RefusalKind,
    pub detail: String,
}

pub const ERR_CONSOLE_ONLY: &str = "console-only";
pub const ERR_LOOPBACK_ONLY: &str = "loopback-only";
pub const ERR_UNAVAILABLE_REMOTE: &str = "unavailable-remote";
pub const ERR_DENIED: &str = "denied";
pub const ERR_NOT_FOUND: &str = "not found or not in this device's scope";

impl Refusal {
    fn new(kind: RefusalKind, detail: impl Into<String>) -> Refusal {
        Refusal { kind, detail: detail.into() }
    }

    fn not_found(detail: impl Into<String>) -> Refusal {
        Refusal::new(RefusalKind::NotFound, detail)
    }

    fn denied(detail: impl Into<String>) -> Refusal {
        Refusal::new(RefusalKind::Denied, detail)
    }

    pub fn stepup(detail: impl Into<String>) -> Refusal {
        Refusal::new(RefusalKind::StepUp, detail)
    }

    pub fn audit_unavailable(detail: impl Into<String>) -> Refusal {
        Refusal::new(RefusalKind::AuditUnavailable, detail)
    }

    /// `detail` is the answer as well: our own words, with the seconds until
    /// the budget can pay, and nothing of the request's.
    pub fn audit_budget(detail: impl Into<String>) -> Refusal {
        Refusal::new(RefusalKind::AuditBudget, detail)
    }

    /// The wire's `err` for a paired device: fixed words per kind.
    pub fn wire(&self) -> Value {
        Value::from(match self.kind {
            RefusalKind::ClientLocal => super::wire::CLIENT_LOCAL,
            RefusalKind::ConsoleOnly => ERR_CONSOLE_ONLY,
            RefusalKind::LoopbackOnly => ERR_LOOPBACK_ONLY,
            RefusalKind::UnavailableRemote => ERR_UNAVAILABLE_REMOTE,
            RefusalKind::Denied => ERR_DENIED,
            RefusalKind::NotFound => ERR_NOT_FOUND,
            RefusalKind::BadArgs => return Value::from(self.detail.clone()),
            RefusalKind::NoopNotOwned => return Value::Null,
            RefusalKind::LocalFetch => ERR_DENIED,
            RefusalKind::DeviceLanes => super::provenance::ERR_DEVICE_LANES,
            RefusalKind::StepUp => super::stepup::ERR_STEPUP,
            RefusalKind::AuditUnavailable => super::dispatch::AUDIT_UNAVAILABLE,
            RefusalKind::AuditBudget => return Value::from(self.detail.clone()),
        })
    }

    /// The wire's `err` for THIS caller. The console has every capability and
    /// scope `"*"`, so a refusal can tell it nothing it could not list itself,
    /// and it gets the real reason — for a missing file or session, the error
    /// the body gave before the resolver existed.
    pub fn wire_for(&self, caller: &Caller) -> Value {
        if caller.is_console() && matches!(self.kind, RefusalKind::NotFound | RefusalKind::Denied) {
            return Value::from(self.detail.clone());
        }
        self.wire()
    }
}

// ── the world the resolver reads ─────────────────────────────────────────────

/// What resolution reads besides the request: the registered roots and the
/// tmux panes. A trait so the tests hand in fixtures rather than the user's
/// registry and tmux server (AGENTS.md: a throwaway tmux needs `-L`, and the
/// resolver's tests need none at all).
pub trait World: Send + Sync {
    /// Registered project roots, the registry's own keys, in nav order. ALL
    /// of them: the scope is applied by the resolver, not here.
    fn roots(&self) -> Vec<String>;
    /// One `list-panes -a` snapshot, or `None` when tmux is absent.
    fn panes(&self) -> Option<PaneList>;
}

/// The live world: the api's registry read (which merges the app's old list
/// once per process) and the tmux server.
pub struct Live<'a>(pub &'a worktrees_api::Ctx);

impl World for Live<'_> {
    fn roots(&self) -> Vec<String> {
        worktrees_api::projects::read_projects(self.0)
    }
    fn panes(&self) -> Option<PaneList> {
        PaneList::fetch()
    }
}

/// What the objects resolved to.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    /// The registry key of every project an object resolved to, in row order.
    pub projects: Vec<String>,
    /// A device's fetches, resolved and checked ([`Obj::RemoteUrl`]): the
    /// addresses the body's git may dial.
    pub pins: Vec<Pin>,
    /// An instruction-class file a DEVICE is writing (§7.3): the place to
    /// stamp `last_remote_instruction` on once the body has written it.
    pub instruction: Option<super::provenance::Instruction>,
    /// Every capability the act needs: the row's, and whatever its objects
    /// RAISED it to (a path class, revoking another device). Step-up (§2.5)
    /// asks whether any of them is drive-class.
    pub needs: Vec<Capability>,
}

/// Check `row` for `cx.caller` holding `grant`, and rewrite `args` to the
/// canonical objects. `Err` is a refusal: the body must not run. `world` is
/// [`Live`] in serve (`dispatch::call_seen`) and a fixture in the tests.
pub fn authorize(row: &Row, cx: &Call, grant: &Grant, args: &mut Args, world: &dyn World) -> Result<Resolved, Refusal> {
    let listed = super::dispatch::client_cap(row.name).filter(|_| cx.client && row.exposure == Exposure::HostConsole);
    match listed {
        Some(cap) if !grant.allows(cap) => return Err(Refusal::denied(format!("{} needs `{cap}`", row.name))),
        Some(_) => {}
        None => admissible(row, &cx.caller, grant)?,
    }
    let out = Resolved { needs: row.cap.or(listed).into_iter().collect(), ..Resolved::default() };
    let mut st = St { cx, grant, world, roots: None, panes: None, bound: Vec::new(), out };
    for obj in row.objects {
        st.resolve(row, obj, args)?;
    }
    Ok(st.out)
}

/// [`authorize`]'s first two steps, the ones that read nothing but the row,
/// the caller and the grant: the exposure and the row's capability. No I/O,
/// so serve's reader runs them before a request is admitted
/// (`dispatch::precheck`), and a request they refuse never takes a slot.
pub fn admissible(row: &Row, caller: &Caller, grant: &Grant) -> Result<(), Refusal> {
    // A guest (group chat §2) reaches the guest rows and NOTHING else — not
    // even the `own` rows every other caller may make — so a new row can
    // never widen a guest by accident: it would have to be a `guest` row.
    // Only a guest principal's grant holds `guest` (`devices::parse`).
    if grant.allows(Capability::Guest) && row.cap != Some(Capability::Guest) {
        return Err(Refusal::denied(format!("{} is not a guest row", row.name)));
    }
    match row.exposure {
        Exposure::ClientLocal => return Err(Refusal::new(RefusalKind::ClientLocal, "a client-local command")),
        Exposure::HostConsole if !caller.is_console() => {
            return Err(Refusal::new(RefusalKind::ConsoleOnly, format!("{} is a console act", row.name)))
        }
        Exposure::Loopback if caller.listener() != authz::Listener::Loopback => {
            return Err(Refusal::new(RefusalKind::LoopbackOnly, format!("{} is served on loopback only", row.name)))
        }
        _ => {}
    }
    if let Some(cap) = row.cap {
        let console_guest_row = cap == Capability::Guest && caller.is_console() && super::dispatch::CONSOLE_GUEST_ROWS.contains(&row.name);
        if !grant.allows(cap) && !console_guest_row {
            return Err(Refusal::denied(format!("{} needs `{cap}`", row.name)));
        }
    }
    Ok(())
}

/// The path class's requirement for one file, on top of the row's capability
/// (§7.1, `worktrees_core::pathclass::requirement`). `canon` is canonical, and
/// `world_roots` are EVERY registered root, canonical too, whatever the
/// caller's scope. The class is the strictest over every root that holds the
/// path, plus "a `.git` anywhere in the absolute path is forbidden", so
/// neither a nested project nor a root registered inside a `.git` directory
/// can make a path plainer than it is. A place's own directory is read as a
/// checkout's root (`Classifier::class_for`). A path under no root cannot be
/// classed, and is forbidden (the caller has already found its owner, so
/// that would be a world that changed in between).
pub fn file_requirement(world_roots: &[PathBuf], canon: &Path, access: Access) -> Requirement {
    use worktrees_core::pathclass::{self, Class, Classifier};
    pathclass::requirement(Classifier::new(world_roots).class_for(canon, access).unwrap_or(Class::Forbidden), access)
}

// ── resolution ───────────────────────────────────────────────────────────────

struct St<'a> {
    cx: &'a Call,
    grant: &'a Grant,
    world: &'a dyn World,
    roots: Option<Vec<String>>,
    /// One `list-panes` per request, however many sessions it names.
    panes: Option<Option<PaneList>>,
    /// Argument name → the project key (and place dir) it resolved to, for
    /// the objects that refer back to an earlier one.
    bound: Vec<(&'static str, String, Option<PathBuf>)>,
    out: Resolved,
}

/// A JSON argument that counts as absent: missing, `null` or `""`.
fn absent(v: &Value) -> bool {
    v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty())
}

fn canon(p: &str) -> Option<PathBuf> {
    std::fs::canonicalize(p).ok()
}

impl St<'_> {
    fn roots(&mut self) -> &[String] {
        if self.roots.is_none() {
            self.roots = Some(self.world.roots());
        }
        self.roots.as_deref().unwrap_or_default()
    }

    /// Where each pane of session `name` is cwd'd.
    fn pane_paths(&mut self, name: &str) -> Vec<String> {
        if self.panes.is_none() {
            self.panes = Some(self.world.panes());
        }
        match self.panes.as_ref().and_then(Option::as_ref) {
            Some(p) => p.session_paths(name).map(str::to_string).collect(),
            None => Vec::new(),
        }
    }

    /// Whether session `name` carries place `slug`'s name and is not its own.
    fn lives_elsewhere(&mut self, name: &str, project: &worktrees_core::Project, slug: &str) -> bool {
        if self.panes.is_none() {
            self.panes = Some(self.world.panes());
        }
        let panes = self.panes.as_ref().and_then(Option::as_ref);
        panes.is_some_and(|p| p.elsewhere(name, &project.place_dir(slug), project.place_exclude(slug)))
    }

    /// The projects session `name` has panes in, each by its registry key.
    /// A session with a pane in a project outside the scope is out of scope
    /// WHOLE: attaching shows every pane, so one split cd'd into an in-scope
    /// project must not open a session that is another project's.
    fn session_owners(&mut self, name: &str) -> Result<Vec<String>, Refusal> {
        let mut owners: Vec<String> = Vec::new();
        for p in self.pane_paths(name) {
            let c = canon(&p).unwrap_or_else(|| PathBuf::from(&p));
            if let Some((key, _)) = self.owner_of(&c) {
                if !owners.contains(&key) {
                    owners.push(key);
                }
            }
        }
        if let Some(k) = owners.iter().find(|k| !self.grant.projects.covers_root(k)) {
            return Err(Refusal::not_found(format!("session {name} has a pane in a project outside this device's scope: {k}")));
        }
        Ok(owners)
    }

    fn get<T: serde::de::DeserializeOwned>(&self, args: &Args, key: &str) -> Result<T, Refusal> {
        args.get(key).map_err(|e| Refusal::new(RefusalKind::BadArgs, e))
    }

    fn bind(&mut self, arg: &'static str, key: String, dir: Option<PathBuf>) {
        self.out.projects.push(key.clone());
        self.bound.push((arg, key, dir));
    }

    fn bound(&self, arg: &str) -> Option<&(&'static str, String, Option<PathBuf>)> {
        self.bound.iter().rev().find(|(a, _, _)| *a == arg)
    }

    /// The act needs `c` as well as the row's capability (already checked).
    fn raise(&mut self, c: Capability) {
        if !self.out.needs.contains(&c) {
            self.out.needs.push(c);
        }
    }

    fn need_all(&self, what: &str) -> Result<(), Refusal> {
        if self.grant.projects.is_all() {
            return Ok(());
        }
        Err(Refusal::denied(format!("{what} needs scope \"*\"")))
    }

    fn in_scope(&self, key: &str) -> Result<(), Refusal> {
        if self.grant.projects.covers_root(key) {
            return Ok(());
        }
        Err(Refusal::not_found(format!("project outside this device's scope: {key}")))
    }

    /// A registry key for `raw`: verbatim first (a deleted project still
    /// matches its key), then by canonical form, lazily so one dead mount
    /// among the roots costs nothing unless it is reached.
    fn match_root(&mut self, raw: &str) -> Option<String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        if let Some(r) = self.roots().iter().find(|r| r.as_str() == raw) {
            return Some(r.clone());
        }
        let c = canon(raw)?;
        self.roots().iter().find(|r| canon(r).as_deref() == Some(c.as_path())).cloned()
    }

    /// Every registered root, canonical: what a path's class is judged over.
    /// The world's, never the scope's — a root the caller cannot see can
    /// still make a path stricter ([`file_requirement`]).
    fn class_roots(&mut self) -> Vec<PathBuf> {
        self.roots().iter().filter_map(|r| canon(r)).collect()
    }

    /// The innermost registered project containing canonical `path`, as
    /// (registry key, canonical root).
    fn owner_of(&mut self, path: &Path) -> Option<(String, PathBuf)> {
        self.roots()
            .to_vec()
            .into_iter()
            .filter_map(|r| canon(&r).map(|c| (r, c)))
            .filter(|(_, c)| path.starts_with(c))
            .max_by_key(|(_, c)| c.components().count())
    }

    fn project(&mut self, arg: &'static str, args: &mut Args) -> Result<String, Refusal> {
        let raw: String = self.get(args, arg)?;
        let key = self.match_root(&raw).ok_or_else(|| Refusal::not_found(format!("not a registered project: {raw}")))?;
        self.in_scope(&key)?;
        args.set(arg, Value::from(key.clone()));
        let dir = canon(&key);
        self.bind(arg, key.clone(), dir);
        Ok(key)
    }

    /// A slug of the project most recently resolved in this row: the shape
    /// rule, then the place must exist. Returns the slug and the place's dir.
    fn slug(&mut self, arg: &'static str, args: &mut Args) -> Result<(String, PathBuf), Refusal> {
        let raw: String = self.get(args, arg)?;
        let slug = slug_rule(&raw).map_err(Refusal::not_found)?;
        let root = self.bound.last().and_then(|b| canon(&b.1));
        let dir = root.map(|root| if slug == "(main)" { root } else { root.join(".worktrees").join(&slug) });
        let Some(dir) = dir.filter(|d| d.is_dir()) else {
            return Err(Refusal::not_found(format!("no such place: {slug}")));
        };
        args.set(arg, Value::from(slug.clone()));
        Ok((slug, dir))
    }

    /// The stamp a device's write of canonical `path` earns (§7.3), when its
    /// class is one an agent obeys: `instruction`, or `executes` (a hook or an
    /// MCP list steers it harder still). Classed over EVERY registered root,
    /// strictest wins, as the class check itself is (`classify_canonical`).
    fn instruction(&mut self, key: &str, root: &Path, path: &Path) -> Option<super::provenance::Instruction> {
        use worktrees_core::pathclass::{classify_canonical, Class};
        if !matches!(classify_canonical(&self.class_roots(), path), Some(Class::Instruction | Class::Executes)) {
            return None;
        }
        let (slug, path) = super::provenance::place_of(path.strip_prefix(root).ok()?)?;
        Some(super::provenance::Instruction { project: key.to_string(), slug, path })
    }

    fn resolve(&mut self, row: &Row, obj: &Obj, args: &mut Args) -> Result<(), Refusal> {
        match *obj {
            Obj::Project(a) => {
                self.project(a, args)?;
            }
            Obj::OptProject(a, when_absent) => {
                if !absent(&args.raw(a)) {
                    self.project(a, args)?;
                } else {
                    match when_absent {
                        Absent::Free => {}
                        Absent::AllScope => self.need_all(row.name)?,
                        Absent::AdminAll => {
                            if !self.grant.allows(Capability::Admin) {
                                return Err(Refusal::denied(format!("{} without a project needs `admin`", row.name)));
                            }
                            self.need_all(row.name)?;
                        }
                        Absent::Console => {
                            if !self.cx.caller.is_console() {
                                return Err(Refusal::new(RefusalKind::ConsoleOnly, format!("{} without a project is a console act", row.name)));
                            }
                        }
                    }
                }
            }
            Obj::Place(r, s) => {
                self.project(r, args)?;
                let (_, dir) = self.slug(s, args)?;
                if let Some(b) = self.bound.iter_mut().rev().find(|(a, _, _)| *a == r) {
                    b.2 = Some(dir);
                }
            }
            Obj::Slug(s) => {
                self.slug(s, args)?;
            }
            Obj::Root(a) => {
                let raw: String = self.get(args, a)?;
                let c = canon(&raw).ok_or_else(|| Refusal::not_found(format!("not a directory: {raw}")))?;
                let (key, root) = self.owner_of(&c).ok_or_else(|| Refusal::not_found(format!("path outside workspace: {raw}")))?;
                let is_place = c == root || c.parent() == Some(root.join(".worktrees").as_path());
                if !is_place {
                    return Err(Refusal::not_found(format!("not a place root: {raw}")));
                }
                self.in_scope(&key)?;
                args.set(a, Value::from(c.to_string_lossy().into_owned()));
                self.bind(a, key, Some(c));
            }
            Obj::File(a) => {
                let raw: String = self.get(args, a)?;
                // `guard_under_projects`' rule and its words, so the console's
                // error is the one it always had — over the WORLD's roots: the
                // owning project is the innermost, and it must be in scope.
                let c = std::fs::canonicalize(&raw).map_err(|e| Refusal::not_found(format!("{raw}: {e}")))?;
                let (key, root) = self.owner_of(&c).ok_or_else(|| Refusal::not_found(format!("path outside workspace: {raw}")))?;
                self.in_scope(&key)?;
                let access = if row.cap == Some(Capability::Read) { Access::Read } else { Access::Write };
                match file_requirement(&self.class_roots(), &c, access) {
                    Requirement::Row => {}
                    Requirement::Cap(cap) if self.grant.allows(cap) => self.raise(cap),
                    Requirement::Cap(cap) => return Err(Refusal::denied(format!("{} of {raw} needs `{cap}`", row.name))),
                    Requirement::Console if self.cx.caller.is_console() => {}
                    Requirement::Console => return Err(Refusal::denied(format!("{} of {raw} is a console act", row.name))),
                    // The body's own guard's words (`projects::forbid_write`),
                    // so the console is told what it always was.
                    Requirement::Never => return Err(Refusal::denied(worktrees_api::projects::forbidden_message(&raw, &c))),
                }
                if access == Access::Write && !self.cx.caller.is_console() {
                    self.out.instruction = self.instruction(&key, &root, &c);
                }
                args.set(a, Value::from(c.to_string_lossy().into_owned()));
                self.bind(a, key, None);
            }
            Obj::Probe(a) => self.resolve(row, &Obj::File(a), args)?,
            Obj::Idea(a) => {
                let id: String = self.get(args, a)?;
                let idx = worktrees_core::ideas::list_at(self.cx.ctx.ideas_dir()).map_err(Refusal::not_found)?;
                idx.resolve(&id).map_err(Refusal::not_found)?;
            }
            Obj::IdeaConv(c, i) => {
                self.resolve(row, &Obj::Idea(i), args)?;
                let id: String = self.get(args, i)?;
                let conv: String = self.get(args, c)?;
                worktrees_core::ideasessions::find_at(self.cx.ctx.ideas_dir(), &id, &conv).map_err(Refusal::not_found)?;
            }
            Obj::Workspace(a) => {
                let id: String = self.get(args, a)?;
                let f = worktrees_core::workspaces::read_at(self.cx.ctx.workspaces_file()).map_err(Refusal::not_found)?;
                if !f.workspaces.iter().any(|w| w.id == id) {
                    return Err(Refusal::not_found(format!("no workspace {id}")));
                }
            }
            Obj::WorkspaceChat(c, i) => {
                self.resolve(row, &Obj::Workspace(i), args)?;
                let id: String = self.get(args, i)?;
                let conv: String = self.get(args, c)?;
                worktrees_core::workspacechats::find_at(self.cx.ctx.workspaces_dir(), &id, &conv).map_err(Refusal::not_found)?;
            }
            Obj::Share(a) => {
                let id: String = self.get(args, a)?;
                let f = super::shares::Shares::at(&self.cx.ctx.config_dir).read().map_err(Refusal::denied)?;
                let me = self.cx.caller.principal();
                let named = f.shares.iter().any(|s| s.id == id && (self.cx.caller.is_console() || s.guests.iter().any(|g| &g.principal == me)));
                if !named {
                    return Err(Refusal::not_found(format!("no share {id} names {me}")));
                }
            }
            Obj::Guest => {
                if !self.cx.caller.is_console() {
                    super::shares::Shares::at(&self.cx.ctx.config_dir).read().map_err(Refusal::denied)?;
                }
            }
            Obj::Session(a) => {
                let name: String = self.get(args, a)?;
                let key = self.session_project(&name, None)?;
                self.bind(a, key, None);
            }
            Obj::SessionIn(a, other) => {
                let name: String = self.get(args, a)?;
                let key = self.bound(other).map(|b| b.1.clone()).expect("SessionIn names an object resolved earlier in the row");
                self.session_project(&name, Some(&key))?;
            }
            Obj::SessionOf(a, r, s) => {
                let name: String = self.get(args, a)?;
                let (key, dir) = self.bound(r).map(|b| (b.1.clone(), b.2.clone())).expect("SessionOf names a place resolved earlier in the row");
                let slug: String = self.get(args, s)?;
                self.session_of_place(&name, &key, &slug, dir.as_deref())?;
            }
            Obj::Attach(a) => {
                let id: u32 = self.get(args, a)?;
                if !self.cx.frames.owns_term(id) {
                    return Err(Refusal::not_found("no such terminal"));
                }
            }
            Obj::Close(a) => {
                let id: u32 = self.get(args, a)?;
                if !self.cx.frames.owns_term(id) {
                    return Err(Refusal::new(RefusalKind::NoopNotOwned, format!("terminal {id} is not this connection's")));
                }
            }
            Obj::ShellScope(r, s) => {
                if args.raw(r).as_str() == Some(worktrees_api::term::WORKSPACE_SCOPE) {
                    if !self.cx.caller.is_console() {
                        return Err(Refusal::not_found("a workspace's dock shell is the console's"));
                    }
                    self.resolve(row, &Obj::Workspace(s), args)?;
                } else {
                    self.resolve(row, &Obj::Place(r, s), args)?;
                }
            }
            Obj::Shell(r, s, i) => {
                self.resolve(row, &Obj::ShellScope(r, s), args)?;
                let _: u32 = self.get(args, i)?;
            }
            Obj::ShellRef(a) => {
                let v = args.raw(a);
                if !v.is_null() {
                    let sh: worktrees_api::files::ShellRef =
                        serde_json::from_value(v).map_err(|e| Refusal::new(RefusalKind::BadArgs, format!("invalid args `{a}`: {e}")))?;
                    let mut inner = Args(serde_json::Map::new());
                    inner.set("repo", Value::from(sh.repo));
                    inner.set("slug", Value::from(sh.slug));
                    self.resolve(row, &Obj::ShellScope("repo", "slug"), &mut inner)?;
                    let mut fixed = serde_json::Map::new();
                    fixed.insert("repo".into(), inner.raw("repo"));
                    fixed.insert("slug".into(), inner.raw("slug"));
                    fixed.insert("index".into(), Value::from(sh.index));
                    args.set(a, Value::Object(fixed));
                }
            }
            Obj::Job(a) => {
                let id: String = self.get(args, a)?;
                args.set(a, Value::from(format!("{}/{id}", self.cx.frames.tag())));
            }
            Obj::NewJob(a) => {
                let id: String = self.get(args, a)?;
                let id = format!("{}/{id}", self.cx.frames.tag());
                // Remembered, so revoking the device cancels it (§2.5).
                self.cx.frames.note_job(id.clone());
                args.set(a, Value::from(id));
            }
            Obj::Device(a) => {
                let id: String = self.get(args, a)?;
                if !authz::owns_device(&*self.cx.registry, &self.cx.caller, &DeviceId::new(id.clone())) {
                    return Err(Refusal::not_found(format!("no device {id} of {}", self.cx.caller.principal())));
                }
            }
            Obj::Revocable(a) => {
                let id: String = self.get(args, a)?;
                let id = DeviceId::new(id);
                if !authz::owns_device(&*self.cx.registry, &self.cx.caller, &id) {
                    return Err(Refusal::not_found(format!("no device {id} of {}", self.cx.caller.principal())));
                }
                let own = matches!(self.cx.caller.device(), authz::Device::Paired(me) if me == &id);
                if !own && !self.cx.caller.is_console() {
                    if !self.grant.allows(Capability::Admin) {
                        return Err(Refusal::denied(format!("revoking another device needs `admin` ({id})")));
                    }
                    self.raise(Capability::Admin);
                }
            }
            Obj::NewPath(_) => self.need_all(row.name)?,
            Obj::RemoteUrl(a) => {
                if !self.cx.caller.is_console() {
                    let url: String = self.get(args, a)?;
                    let pin = remote_only(&url).map_err(|why| Refusal::new(RefusalKind::LocalFetch, why))?;
                    self.out.pins.push(pin);
                }
            }
            Obj::Places(a) => {
                let v = args.raw(a);
                let list = v.as_array().cloned().unwrap_or_default();
                for el in &list {
                    let slug = el.get("slug").and_then(Value::as_str).unwrap_or_default();
                    slug_rule(slug).map_err(Refusal::not_found)?;
                }
            }
            Obj::Roots(a) => {
                let raw: Vec<String> = self.get(args, a)?;
                let mut keys = Vec::with_capacity(raw.len());
                for r in &raw {
                    let key = self.match_root(r).ok_or_else(|| Refusal::not_found(format!("not a registered project: {r}")))?;
                    self.in_scope(&key)?;
                    keys.push(key);
                }
                self.out.projects.extend(keys.iter().cloned());
                args.set(a, Value::from(keys));
            }
            Obj::Candidates(_) | Obj::Global | Obj::Filtered(_) => {}
            Obj::All => self.need_all(row.name)?,
            Obj::NotRemote => {
                if !self.cx.caller.is_console() {
                    return Err(Refusal::new(RefusalKind::UnavailableRemote, format!("{} answers on the host only", row.name)));
                }
            }
            Obj::Opt(inner) => {
                let present = inner.primary().is_some_and(|k| !absent(&args.raw(k)));
                if present {
                    self.resolve(row, inner, args)?;
                }
            }
        }
        Ok(())
    }

    /// The project (registry key) of a place session `name` belongs to,
    /// within scope — and within `only`, when given.
    ///
    /// A session belongs to a place by the evidence adoption uses: a pane of
    /// it cwd'd inside the place (`PaneList::session_in`), which also covers
    /// the provider sidecars and an adopted foreign-named session. Failing
    /// that, by NAME: the canonical `<prefix>-<slug>` of a place, or one of its
    /// sidecars, which still holds when every pane has `cd`'d away — but not
    /// for one created in another place (`PaneList::elsewhere`), because two
    /// projects can render one name. A session
    /// with neither — the user's own tmux, a stranger's — is no place's, and
    /// the console cannot attach it through here either (§8 gap 3). One
    /// `list-panes` and no git in the common case; the name rule costs a
    /// `discover` per project in scope, and runs only when the panes say
    /// nothing.
    fn session_project(&mut self, name: &str, only: Option<&str>) -> Result<String, Refusal> {
        let missing = || Refusal::not_found(format!("no tmux session named {name}"));
        if name.trim().is_empty() {
            return Err(missing());
        }
        let owners = self.session_owners(name)?;
        match only {
            Some(o) if owners.iter().any(|k| k == o) => return Ok(o.to_string()),
            None if !owners.is_empty() => return Ok(owners[0].clone()),
            _ => {}
        }
        let grant = self.grant;
        let in_scope = |k: &str| grant.projects.covers_root(k) && only.is_none_or(|o| o == k);
        let keys: Vec<String> = self.roots().iter().filter(|k| in_scope(k)).cloned().collect();
        for key in keys {
            let Ok(project) = worktrees_core::Project::discover(Path::new(&key)) else { continue };
            let mine = project.place_index().into_iter().find(|p| names_of(&project, &p.slug).iter().any(|n| n == name));
            if mine.is_some_and(|p| !self.lives_elsewhere(name, &project, &p.slug)) {
                return Ok(key);
            }
        }
        Err(missing())
    }

    /// `name` is THIS place's session: its canonical name or a sidecar of it,
    /// or a session with a pane cwd'd in the place (for `(main)`, outside
    /// `.worktrees/`, which nests under it — adoption's own exclusion).
    fn session_of_place(&mut self, name: &str, key: &str, slug: &str, dir: Option<&Path>) -> Result<(), Refusal> {
        let missing = || Refusal::not_found(format!("no tmux session named {name} in {slug}"));
        self.session_owners(name)?;
        if let Ok(project) = worktrees_core::Project::discover(Path::new(key)) {
            if names_of(&project, slug).iter().any(|n| n == name) && !self.lives_elsewhere(name, &project, slug) {
                return Ok(());
            }
        }
        let Some(dir) = dir else { return Err(missing()) };
        let exclude = (slug == "(main)").then(|| dir.join(".worktrees"));
        let hit = self.pane_paths(name).iter().any(|p| {
            let c = canon(p).unwrap_or_else(|| PathBuf::from(p));
            c.starts_with(dir) && !exclude.as_ref().is_some_and(|e| c.starts_with(e))
        });
        if hit {
            return Ok(());
        }
        Err(missing())
    }
}

/// The device rule of [`Obj::RemoteUrl`]: the URL's [`Pin`], or why the host
/// may not fetch it. The resolution is `worktrees_core::fetchpolicy`'s, and it
/// is the ONE lookup: the pin goes out in [`Resolved::pins`] to the body's
/// `Ctx`, so git dials exactly the addresses checked here. A URL is pinned as
/// `clone::parse_source` writes it for git (the scheme lowercased, the
/// `owner/repo` shorthand expanded). That is what `clone_project` hands git;
/// a body that hands git another spelling is resolved again by the policy,
/// never let through.
///
/// **Not yet a complete SSRF control, and it must be before any remote bind
/// (slice 6).** Two ways remained around it, both in git rather than here: the
/// host is resolved here and git resolves it again, so a name that flips to a
/// private address in between (DNS rebinding) gets through; and git follows
/// an HTTP redirect on the initial request (`http.followRedirects=initial`),
/// so a public URL that redirects to `http://127.0.0.1/…` does too.
/// **Done (gap 17):** the fix was a fetch policy handed to core's clone and
/// skill-preview git calls for a non-console caller:
/// `-c http.followRedirects=false`,
/// `-c http.curloptResolve=<host>:<port>:<the address checked here>`, and
/// `-c protocol.file.allow=never`. It is `worktrees_core::fetchpolicy`, applied
/// by the caller's class (`Ctx::fetch_policy`). It also covers the host's own
/// git config, proxies and protocol v2, and it lets a device fetch over https
/// only; the module doc says why for each.
pub fn remote_only(url: &str) -> Result<Pin, String> {
    let git_url = worktrees_core::clone::parse_source(url).map(|s| s.url).unwrap_or_else(|_| url.to_string());
    Pin::resolve(&git_url)
}

/// Every session name a place answers to: its canonical one and each
/// provider's sidecar of it.
fn names_of(project: &worktrees_core::Project, slug: &str) -> Vec<String> {
    let canonical = project.session_name(slug);
    std::iter::once(canonical.clone())
        .chain(worktrees_core::provider::PROVIDERS.iter().map(|p| p.sidecar_name(&canonical)))
        .collect()
}

/// A place slug, as every caller must now send one (§3.5): `(main)`, or ONE
/// path component that core's `safe_arg` passes — no `/`, no leading `-`, no
/// `..`, no control characters. `place_dir` is `format!("{wt_root}/{slug}")`,
/// so `../x` used to leave `.worktrees/`.
pub fn slug_rule(raw: &str) -> Result<String, String> {
    if raw == "(main)" {
        return Ok(raw.to_string());
    }
    let s = worktrees_core::argv::safe_arg(raw, "slug")?;
    if s.contains(['/', '\\']) || s == "." || s.chars().any(char::is_control) {
        return Err(format!("not a place slug: {raw:?}"));
    }
    Ok(s)
}


/// What the resolver's tests and the dispatcher's share: a world of fixtures
/// (no registry file, no tmux server), a registry of fixture principals and
/// devices, and a `Call` as any caller.
#[cfg(test)]
pub(crate) mod fixture {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use worktrees_core::authz::{PrincipalId, Registry};

    #[derive(Default)]
    pub struct Fixture {
        pub roots: Vec<String>,
        /// `(session, pane cwd, pane command)`.
        pub panes: Vec<(String, String, String)>,
    }

    impl World for Fixture {
        fn roots(&self) -> Vec<String> {
            self.roots.clone()
        }
        fn panes(&self) -> Option<PaneList> {
            Some(PaneList::from_rows(self.panes.clone()))
        }
    }

    /// Principals and devices with grants, each device under one principal,
    /// and the names of those that have one.
    #[derive(Default)]
    pub struct Devices {
        pub principals: HashMap<PrincipalId, Grant>,
        pub devices: HashMap<DeviceId, (PrincipalId, Grant)>,
        pub names: std::sync::Mutex<HashMap<DeviceId, String>>,
    }

    impl Registry for Devices {
        fn principal_grant(&self, p: &PrincipalId) -> Option<Grant> {
            self.principals.get(p).cloned()
        }
        fn device_grant(&self, p: &PrincipalId, d: &DeviceId) -> Option<Grant> {
            self.devices.get(d).filter(|(owner, _)| owner == p).map(|(_, g)| g.clone())
        }
        fn device_principal(&self, d: &DeviceId) -> Option<PrincipalId> {
            self.devices.get(d).map(|(p, _)| p.clone())
        }
        fn stepup_required(&self, _: &PrincipalId, _: &DeviceId) -> bool {
            false
        }
        fn generation(&self) -> u64 {
            0
        }
        fn device_name(&self, p: &PrincipalId, d: &DeviceId) -> Option<String> {
            self.device_principal(d).filter(|owner| owner == p)?;
            self.names.lock().unwrap().get(d).cloned()
        }
    }

    /// A fresh scratch directory, canonical (macOS's `/var` is `/private/var`).
    pub fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wt-resolve-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::canonicalize(&d).unwrap()
    }

    /// A git repository at `dir` (the session name rule `discover`s it).
    pub fn git_repo(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        let ok = worktrees_core::childenv::command("git").args(["init", "-q"]).current_dir(dir).status().unwrap().success();
        assert!(ok, "git init {}", dir.display());
    }

    pub fn s(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    /// A `Call` from `caller`, over a scratch config dir, with a queue nobody
    /// drains.
    pub fn call_as(caller: Caller, registry: Arc<dyn Registry>) -> Call {
        struct Quiet;
        impl worktrees_api::Host for Quiet {
            fn emit(&self, _: &str, _: Value) {}
        }
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        // The receiver must outlive the call or every frame push fails; the
        // tests never read it, so it is leaked on purpose.
        std::mem::forget(rx);
        let ctx = worktrees_api::Ctx::new(std::env::temp_dir(), Arc::new(Quiet));
        let devices = std::sync::Arc::new(super::super::devices::DeviceRegistry::in_memory());
        let pairing = std::sync::Arc::new(super::super::pairing::Pairing::new(None, devices.clone()));
        Call {
            ctx,
            frames: super::super::wire::Frames::new(super::super::wire::Outbox::unbounded(tx)),
            caller,
            registry,
            world: None,
            devices,
            pairing,
            flights: Default::default(),
            remote: None,
            web: None,
            mcp: None,
            push: None,
            gate: None,
            client: false,
        }
    }

    pub fn args(v: Value) -> Args {
        Args(v.as_object().cloned().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::*;
    use super::*;
    use serde_json::json;
    use std::sync::Arc;
    use worktrees_core::authz::{Caps, NoDevices, PrincipalId, Projects};

    use Capability::*;

    fn row(name: &str) -> &'static Row {
        super::super::dispatch::row(name).unwrap_or_else(|| panic!("no row {name}"))
    }

    /// Two registered projects, `a` and `b`, each a git repo with one place.
    struct Two {
        top: PathBuf,
        a: PathBuf,
        b: PathBuf,
    }

    fn two(tag: &str) -> Two {
        let top = scratch(tag);
        let (a, b) = (top.join("a"), top.join("b"));
        for r in [&a, &b] {
            git_repo(r);
            std::fs::create_dir_all(r.join(".worktrees/feat")).unwrap();
            std::fs::create_dir_all(r.join("src")).unwrap();
            std::fs::write(r.join("src/lib.rs"), "x").unwrap();
        }
        Two { top, a, b }
    }

    impl Two {
        fn world(&self) -> Fixture {
            Fixture { roots: vec![s(&self.a), s(&self.b)], panes: vec![] }
        }
    }

    impl Drop for Two {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.top);
        }
    }

    /// The owner's phone, scoped to `roots` with `caps`.
    fn phone(caps: &[Capability], roots: &[&Path]) -> (Call, Grant) {
        let mut reg = Devices::default();
        let g = Grant { capabilities: Caps::of(caps), projects: Projects::only(roots.iter().map(|r| s(r))) };
        reg.devices.insert(DeviceId::new("phone"), (PrincipalId::owner(), g));
        let caller = Caller::paired(PrincipalId::owner(), DeviceId::new("phone"));
        let reg: Arc<dyn worktrees_core::authz::Registry> = Arc::new(reg);
        let grant = authz::effective(&*reg, &caller);
        (call_as(caller, reg), grant)
    }

    fn console() -> (Call, Grant) {
        (call_as(Caller::console(), Arc::new(NoDevices)), Grant::everything())
    }

    fn try_row(name: &str, cx: &Call, g: &Grant, a: Value, w: &dyn World) -> Result<Args, Refusal> {
        let mut a = args(a);
        authorize(row(name), cx, g, &mut a, w).map(|_| a)
    }

    // ── project(…) ───────────────────────────────────────────────────────

    /// `repo` canonicalizes to EXACTLY a registered root, and the registry's
    /// key is what the body then receives — a trailing slash, a `..` detour
    /// or a symlink to the root all arrive as the key; a path INSIDE a root,
    /// which `guard_under_projects` would take, does not.
    #[test]
    fn a_project_is_exactly_a_registered_root_and_arrives_canonical() {
        let t = two("project");
        let (cx, g) = console();
        let w = t.world();
        let key = s(&t.a);
        for raw in [key.clone(), format!("{key}/"), format!("{key}/../a")] {
            let a = try_row("list_places", &cx, &g, json!({ "repo": raw }), &w).unwrap();
            assert_eq!(a.raw("repo"), json!(key), "{raw}");
        }
        std::os::unix::fs::symlink(&t.a, t.top.join("link")).unwrap();
        let a = try_row("list_places", &cx, &g, json!({ "repo": s(&t.top.join("link")) }), &w).unwrap();
        assert_eq!(a.raw("repo"), json!(key), "a link to a root is that root");
        for raw in [s(&t.a.join("src")), s(&t.top), String::new(), "/nonexistent/x".into()] {
            let e = try_row("list_places", &cx, &g, json!({ "repo": raw }), &w).unwrap_err();
            assert_eq!(e.kind, RefusalKind::NotFound, "{raw}");
        }
        // A registered project deleted from disk still matches its key, so it
        // can be removed from the nav.
        let w = Fixture { roots: vec![key.clone(), "/gone/project".into()], panes: vec![] };
        assert!(try_row("remove_project", &cx, &g, json!({ "root": "/gone/project" }), &w).is_ok());
    }

    /// §3.5, for EVERY caller, the console included: `set_note` wrote
    /// `.worktrees.places.json` into any directory it was given (gap 10).
    #[test]
    fn an_unregistered_repo_is_refused_even_to_the_console() {
        let t = two("unreg");
        let (cx, g) = console();
        let stranger = t.top.join("stranger");
        git_repo(&stranger);
        let e = try_row("set_note", &cx, &g, json!({ "repo": s(&stranger), "slug": "(main)", "note": "x" }), &t.world()).unwrap_err();
        assert_eq!(e.kind, RefusalKind::NotFound);
        assert_eq!(e.wire_for(&cx.caller), json!(format!("not a registered project: {}", s(&stranger))), "the console is told why");
        assert!(try_row("set_note", &cx, &g, json!({ "repo": s(&t.a), "slug": "(main)", "note": "x" }), &t.world()).is_ok());
    }

    /// gap 5: `create_initial_commit("")` ran git in serve's own cwd
    /// (`git -C ""` means HERE).
    #[test]
    fn an_empty_repo_is_no_project() {
        let t = two("empty");
        let (cx, g) = console();
        for raw in [json!(""), json!("   "), json!(null)] {
            assert!(try_row("create_initial_commit", &cx, &g, json!({ "repo": raw }), &t.world()).is_err(), "{raw}");
        }
    }

    // ── place(…) and the slug ───────────────────────────────────────────

    /// §3.5: a slug is ONE path component. `place_dir` is
    /// `format!("{wt_root}/{slug}")`, so `../x` left `.worktrees/`.
    #[test]
    fn a_slug_is_main_or_one_component() {
        let t = two("slug");
        let (cx, g) = console();
        let w = t.world();
        std::fs::create_dir_all(t.a.join(".worktrees/feat-x.2")).unwrap();
        for ok in ["(main)", "feat", "feat-x.2"] {
            assert!(try_row("set_pin", &cx, &g, json!({ "repo": s(&t.a), "slug": ok, "on": true }), &w).is_ok(), "{ok}");
        }
        // Well-formed, and no place: refused like the rest (§3.3, refreshed).
        for bad in ["nope", "..", "../b", "a/b", "-x", ".", "", "x\ny", "..x"] {
            let e = try_row("set_pin", &cx, &g, json!({ "repo": s(&t.a), "slug": bad, "on": true }), &w).unwrap_err();
            assert_eq!(e.kind, RefusalKind::NotFound, "{bad:?}");
        }
        // An optional slug, where given, by the same rule.
        assert!(try_row("doctor", &cx, &g, json!({ "repo": s(&t.a), "slug": "feat" }), &w).is_ok());
        assert!(try_row("doctor", &cx, &g, json!({ "repo": s(&t.a), "slug": null }), &w).is_ok());
        assert!(try_row("doctor", &cx, &g, json!({ "repo": s(&t.a), "slug": "nope" }), &w).is_err());
        // The same rule in a dock shell's address and a nested one.
        assert!(try_row("shell_write", &cx, &g, json!({ "repo": s(&t.a), "slug": "../b", "index": 0, "data": [] }), &w).is_err());
        let e = try_row("resolve_term_paths", &cx, &g,
            json!({ "root": s(&t.a), "shell": { "repo": s(&t.a), "slug": "../b", "index": 0 }, "paths": [] }), &w).unwrap_err();
        assert_eq!(e.kind, RefusalKind::NotFound);
    }

    // ── file(…) and root(…) ──────────────────────────────────────────────

    /// A link inside an in-scope project that leads into an out-of-scope one
    /// is the file it leads to: refused, with the same words as a file that
    /// does not exist.
    #[test]
    fn a_symlink_out_of_the_scope_is_refused_like_a_missing_file() {
        let t = two("symlink");
        let (cx, g) = phone(&[Read], &[&t.a]);
        let w = t.world();
        std::os::unix::fs::symlink(t.b.join("src/lib.rs"), t.a.join("src/escape.rs")).unwrap();
        assert!(try_row("read_file", &cx, &g, json!({ "path": s(&t.a.join("src/lib.rs")) }), &w).is_ok());
        let out = try_row("read_file", &cx, &g, json!({ "path": s(&t.a.join("src/escape.rs")) }), &w).unwrap_err();
        let missing = try_row("read_file", &cx, &g, json!({ "path": s(&t.a.join("src/nope.rs")) }), &w).unwrap_err();
        let other = try_row("read_file", &cx, &g, json!({ "path": s(&t.b.join("src/lib.rs")) }), &w).unwrap_err();
        for e in [&out, &missing, &other] {
            assert_eq!(e.kind, RefusalKind::NotFound);
            assert_eq!(e.wire_for(&cx.caller), json!(ERR_NOT_FOUND), "one answer for missing and out of scope");
        }
        assert_ne!(out.detail, missing.detail, "the audit keeps the real reason");
    }

    /// §7.1–7.2: a path's class RAISES the capability its row needs. A plain
    /// path needs only the row's; an instruction file needs `instruct` to be
    /// written, a hook `stream`, and a secret `stream` even to be read.
    #[test]
    fn a_paths_class_raises_the_capability_its_row_needs() {
        let t = two("class");
        std::fs::create_dir_all(t.a.join(".claude")).unwrap();
        for f in ["AGENTS.md", ".claude/settings.json", ".env"] {
            std::fs::write(t.a.join(f), "x").unwrap();
        }
        let w = t.world();
        let read = |caps: &[Capability], f: &str| {
            let (cx, g) = phone(caps, &[&t.a]);
            try_row("read_file", &cx, &g, json!({ "path": s(&t.a.join(f)) }), &w).map(|_| ())
        };
        let write = |caps: &[Capability], f: &str| {
            let (cx, g) = phone(caps, &[&t.a]);
            try_row("write_file", &cx, &g, json!({ "path": s(&t.a.join(f)), "content": "y", "expected_mtime": null }), &w).map(|_| ())
        };
        let denied = |r: Result<(), Refusal>| r.map_err(|e| (e.kind, e.wire())) == Err((RefusalKind::Denied, json!(ERR_DENIED)));
        // plain: the row's own capability, and nothing more
        assert!(read(&[Read], "src/lib.rs").is_ok());
        assert!(write(&[Read, Write], "src/lib.rs").is_ok());
        assert!(denied(write(&[Read], "src/lib.rs")), "the row's `write`");
        // instruction: read as plain, written with `instruct`
        assert!(read(&[Read], "AGENTS.md").is_ok());
        assert!(denied(write(&[Read, Write], "AGENTS.md")), "a write to AGENTS.md needs instruct");
        assert!(write(&[Read, Write, Instruct], "AGENTS.md").is_ok());
        // executes: read as plain, written with `stream`
        assert!(read(&[Read], ".claude/settings.json").is_ok());
        assert!(denied(write(&[Read, Write, Instruct], ".claude/settings.json")), "a hook file needs stream");
        assert!(write(&[Read, Write, Stream], ".claude/settings.json").is_ok());
        // secret: `stream` both ways
        assert!(denied(read(&[Read, Write, Instruct], ".env")), "a read of .env needs stream");
        assert!(read(&[Read, Stream], ".env").is_ok());
        assert!(denied(write(&[Read, Write, Instruct], ".env")));
        assert!(write(&[Read, Write, Stream], ".env").is_ok());
        // …and a link is the class of what it lands on.
        std::os::unix::fs::symlink(t.a.join(".env"), t.a.join("src/notes.md")).unwrap();
        assert!(denied(read(&[Read], "src/notes.md")), "a plain name over a secret");
    }

    /// `.git/**` is never written, by the console either: `core.fsmonitor` in
    /// its config runs at the next git spawn. The console alone reads it, and
    /// its refusal carries the words the body's own guard gives.
    #[test]
    fn git_is_never_written_and_read_by_the_console_alone() {
        let t = two("gitclass");
        let w = t.world();
        let config = s(&t.a.join(".git/config"));
        let (con, all) = console();
        let (cx, g) = phone(&Capability::ALL, &[&t.a]);
        let write = |cx: &Call, g: &Grant| try_row("write_file", cx, g, json!({ "path": config, "content": "y", "expected_mtime": null }), &w);
        let read = |cx: &Call, g: &Grant| try_row("read_file", cx, g, json!({ "path": config }), &w);
        let e = write(&con, &all).unwrap_err();
        assert_eq!(e.kind, RefusalKind::Denied, "a write to .git/config is Never, the console included");
        let told = e.wire_for(&con.caller);
        assert!(told.as_str().is_some_and(|m| m.contains("never writes inside .git")), "{told}");
        assert_eq!(write(&cx, &g).unwrap_err().wire(), json!(ERR_DENIED), "every capability is not enough");
        assert!(read(&con, &all).is_ok(), "the console reads it");
        assert_eq!(read(&cx, &g).unwrap_err().wire(), json!(ERR_DENIED), "a device does not, whatever it holds");
    }

    /// A place's own directory is the root of a checkout, and a device lists
    /// it as it lists `(main)`'s, although nothing may be written or made at
    /// `.worktrees/<x>`. `.worktrees` itself, and a stray file in it, are
    /// worktrees' own and stay the console's.
    #[test]
    fn a_device_lists_a_places_root_and_not_the_tools_tree() {
        let t = two("placeroot");
        std::fs::write(t.a.join(".worktrees/stray.txt"), "x").unwrap();
        let w = t.world();
        let (cx, g) = phone(&[Read], &[&t.a]);
        let list = |p: &Path| try_row("list_dir", &cx, &g, json!({ "path": s(p), "show_ignored": null }), &w).map(|_| ());
        assert!(list(&t.a).is_ok(), "(main)");
        assert!(list(&t.a.join(".worktrees/feat")).is_ok(), "a place's root");
        assert!(list(&t.a.join(".worktrees/feat/../feat")).is_ok(), "however it is spelled");
        assert_eq!(list(&t.a.join(".worktrees")).unwrap_err().wire(), json!(ERR_DENIED), "the tool's tree");
        let stray = try_row("read_file", &cx, &g, json!({ "path": s(&t.a.join(".worktrees/stray.txt")) }), &w);
        assert_eq!(stray.unwrap_err().wire(), json!(ERR_DENIED), "a file directly in it");
        let (con, all) = console();
        assert!(try_row("list_dir", &con, &all, json!({ "path": s(&t.a.join(".worktrees")) }), &w).is_ok(), "the console lists it");
    }

    /// The class is the strictest over EVERY registered root holding the path,
    /// not the innermost root's alone: an outer project's `[[file]]` reaches
    /// into a project nested in it, and a root registered INSIDE a `.git`
    /// does not make `config` a plain file.
    #[test]
    fn a_paths_class_is_the_strictest_over_every_registered_root() {
        let t = two("strictest");
        let inner = t.a.join("vendor/lib");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("master.key"), "k").unwrap();
        std::fs::write(t.a.join(".worktrees.toml"), "[[file]]\npath = \"vendor/lib/master.key\"\n").unwrap();
        let w = Fixture { roots: vec![s(&t.a), s(&inner)], panes: vec![] };
        let (cx, g) = phone(&[Read], &[&t.a, &inner]);
        let e = try_row("read_file", &cx, &g, json!({ "path": s(&inner.join("master.key")) }), &w).unwrap_err();
        assert_eq!(e.kind, RefusalKind::Denied, "secret to the outer root, plain to the inner one");
        let (cx, g) = phone(&[Read, Stream], &[&t.a, &inner]);
        assert!(try_row("read_file", &cx, &g, json!({ "path": s(&inner.join("master.key")) }), &w).is_ok());

        let gitdir = t.a.join(".git");
        let w = Fixture { roots: vec![s(&gitdir), s(&t.b)], panes: vec![] };
        let (con, all) = console();
        let e = try_row("write_file", &con, &all, json!({ "path": s(&gitdir.join("config")), "content": "y", "expected_mtime": null }), &w).unwrap_err();
        assert_eq!(e.kind, RefusalKind::Denied, "`config` under a root registered inside .git is still .git's");
    }

    /// `file_readable` answers `false`, never an error, for a file that is
    /// missing, out of the scope, or of a class the caller may not read. The
    /// restore that asks it must not raise a banner (`files::file_readable`),
    /// and a device must not be able to tell the three apart.
    #[test]
    fn file_readable_answers_false_for_a_file_it_may_not_read() {
        let t = two("readable");
        std::fs::write(t.a.join(".env"), "x").unwrap();
        let w = t.world();
        let ask = |cx: &Call, a: Value| super::super::dispatch::call_in(cx, "file_readable", &args(a), &w);
        let (con, _) = console();
        assert_eq!(ask(&con, json!({ "path": s(&t.a.join("src/gone.rs")) })), Ok(json!(false)), "the console, of a deleted file");
        let (cx, g) = phone(&[Read], &[&t.a]);
        for p in [t.a.join(".env"), t.a.join("src/gone.rs"), t.b.join("src/lib.rs"), t.a.join(".git/config")] {
            assert_eq!(ask(&cx, json!({ "path": s(&p) })), Ok(json!(false)), "{}", p.display());
        }
        // A file it may read passes to the body (not run here: it reads the
        // registry), and a malformed argument is still an error.
        assert!(try_row("file_readable", &cx, &g, json!({ "path": s(&t.a.join("src/lib.rs")) }), &w).is_ok());
        assert!(ask(&cx, json!({ "path": 7 })).is_err());
    }

    #[test]
    fn a_root_is_a_place_root_and_nothing_else() {
        let t = two("root");
        let (cx, g) = console();
        let w = t.world();
        for ok in [t.a.clone(), t.a.join(".worktrees/feat")] {
            let a = try_row("changed_files", &cx, &g, json!({ "root": s(&ok) }), &w).unwrap();
            assert_eq!(a.raw("root"), json!(s(&ok)));
        }
        for bad in [t.a.join("src"), t.a.join(".worktrees"), t.top.clone()] {
            assert!(try_row("changed_files", &cx, &g, json!({ "root": s(&bad) }), &w).is_err(), "{}", bad.display());
        }
        // gap 5: resolve_doc_paths ran `git ls-files` in whatever `root` said.
        assert!(try_row("resolve_doc_paths", &cx, &g, json!({ "root": s(&t.top), "generation": 0, "paths": [] }), &w).is_err());
    }

    // ── session(…) ───────────────────────────────────────────────────────

    /// gap 3: a session is a PLACE's, in scope, by exact name. `api` and
    /// `api-fix` are different sessions however tmux would prefix-match them,
    /// and a session that is no place's — the user's own tmux — is refused.
    #[test]
    fn a_session_belongs_to_a_place_in_scope_by_its_exact_name() {
        let t = two("session");
        let (cx, g) = phone(&[Read, Stream], &[&t.b]);
        let w = Fixture {
            roots: vec![s(&t.a), s(&t.b)],
            panes: vec![
                ("api".into(), s(&t.a.join(".worktrees/feat")), "claude".into()),
                ("api-fix".into(), s(&t.b.join(".worktrees/feat")), "claude".into()),
                ("mine".into(), "/".into(), "zsh".into()),
            ],
        };
        let open = |name: &str| try_row("term_open", &cx, &g, json!({ "session": name, "cols": 80, "rows": 24 }), &w);
        assert!(open("api-fix").is_ok());
        for name in ["api", "api-", "mine", "nope", ""] {
            let e = open(name).unwrap_err();
            assert_eq!(e.wire(), json!(ERR_NOT_FOUND), "{name:?}");
        }
        // The console reaches both places' sessions, and still not `mine`.
        let (con, all) = console();
        let open = |name: &str| try_row("term_open", &con, &all, json!({ "session": name, "cols": 80, "rows": 24 }), &w);
        assert!(open("api").is_ok() && open("api-fix").is_ok());
        assert!(open("mine").is_err());
    }

    /// Two projects can render one session name (here: `b` took `a`'s prefix),
    /// and the name rule is what answers once every pane has `cd`'d away. A
    /// device whose scope is `b` must not reach `a`'s lane by it.
    #[test]
    fn a_session_made_in_another_project_is_not_a_places_by_its_name() {
        struct W(Vec<String>, PaneList);
        impl World for W {
            fn roots(&self) -> Vec<String> {
                self.0.clone()
            }
            fn panes(&self) -> Option<PaneList> {
                Some(self.1.clone())
            }
        }
        let t = two("samename");
        let prefix = worktrees_core::Project::discover(&t.a).unwrap().prefix;
        std::fs::write(t.b.join(".worktree-prefix"), &prefix).unwrap();
        let name = format!("{prefix}-feat");
        let made_in = |root: &Path| {
            let pane = worktrees_core::tmux::Pane {
                session: name.clone(),
                path: "/".into(),
                cmd: "claude".into(),
                start: Some(s(&root.join(".worktrees/feat"))),
                ..Default::default()
            };
            W(vec![s(&t.a), s(&t.b)], PaneList::from_panes(vec![pane]))
        };
        let (cx, g) = phone(&[Read, Stream], &[&t.b]);
        let open = |w: &W| try_row("term_open", &cx, &g, json!({ "session": name, "cols": 80, "rows": 24 }), w);
        assert_eq!(open(&made_in(&t.a)).unwrap_err().wire(), json!(ERR_NOT_FOUND));
        assert!(open(&made_in(&t.b)).is_ok(), "b's own lane, its pane cd'd away");
    }

    /// A session is out of scope WHOLE when any of its panes is in a project
    /// outside the scope: attaching shows every pane, so one split cd'd into
    /// an in-scope project does not open another project's session.
    #[test]
    fn a_session_with_a_pane_out_of_scope_is_out_of_scope() {
        let t = two("mixed");
        let (cx, g) = phone(&[Read, Stream], &[&t.a]);
        let w = Fixture {
            roots: vec![s(&t.a), s(&t.b)],
            panes: vec![
                ("mixed".into(), s(&t.b.join(".worktrees/feat")), "claude".into()),
                ("mixed".into(), s(&t.a), "zsh".into()),
                ("home".into(), s(&t.a), "zsh".into()),
                ("home".into(), "/".into(), "zsh".into()),
            ],
        };
        let open = |cx: &Call, g: &Grant, name: &str| try_row("term_open", cx, g, json!({ "session": name, "cols": 80, "rows": 24 }), &w);
        assert_eq!(open(&cx, &g, "mixed").unwrap_err().wire(), json!(ERR_NOT_FOUND));
        assert!(open(&cx, &g, "home").is_ok(), "a pane outside every project is no other project's");
        let (con, all) = console();
        assert!(open(&con, &all, "mixed").is_ok(), "the console's scope is every project");
    }

    /// A canonical session whose panes have all `cd`'d away is still its
    /// place's, by name.
    #[test]
    fn a_session_is_found_by_its_canonical_name_when_the_panes_say_nothing() {
        let t = two("sessname");
        let (cx, g) = console();
        let project = worktrees_core::Project::discover(&t.a).unwrap();
        let name = project.session_name("feat");
        let w = Fixture { roots: vec![s(&t.a), s(&t.b)], panes: vec![(name.clone(), "/".into(), "zsh".into())] };
        assert!(try_row("plan_prompt", &cx, &g, json!({ "session": name }), &w).is_ok());
        assert!(try_row("plan_prompt", &cx, &g, json!({ "session": format!("{name}x") }), &w).is_err());
    }

    /// `drop_reference`'s `into_session` must be the RECEIVING place's.
    #[test]
    fn a_bound_session_must_be_its_places() {
        let t = two("bound");
        let (cx, g) = console();
        let w = Fixture {
            roots: vec![s(&t.a), s(&t.b)],
            panes: vec![
                ("into".into(), s(&t.b.join(".worktrees/feat")), "claude".into()),
                ("elsewhere".into(), s(&t.a), "claude".into()),
            ],
        };
        let drop = |sess: &str| {
            try_row("drop_reference", &cx, &g, json!({
                "repo": s(&t.a), "slug": "(main)", "into_repo": s(&t.b), "into_slug": "feat", "into_session": sess,
            }), &w)
        };
        assert!(drop("into").is_ok());
        assert!(drop("elsewhere").is_err(), "a session of another place");
        // (main)'s session is not one whose panes are in .worktrees/.
        let w2 = Fixture { roots: w.roots.clone(), panes: vec![("wt".into(), s(&t.a.join(".worktrees/feat")), "claude".into())] };
        assert!(try_row("close_place", &cx, &g, json!({ "repo": s(&t.a), "slug": "(main)", "yes": true, "session": "wt" }), &w2).is_err());
        assert!(try_row("close_place", &cx, &g, json!({ "repo": s(&t.a), "slug": "feat", "yes": true, "session": "wt" }), &w2).is_ok());
        assert!(try_row("close_place", &cx, &g, json!({ "repo": s(&t.a), "slug": "feat", "yes": true, "session": null }), &w2).is_ok());
    }

    // ── attach(…) and jobs ───────────────────────────────────────────────

    /// gap 16: an attach is its connection's. Another connection naming the
    /// same id gets what a missing id gets.
    #[test]
    fn an_attach_is_only_its_own_connections() {
        let (mine, g) = console();
        let (theirs, _) = console();
        mine.frames.note_term(7, "s".into());
        let w = Fixture::default();
        assert!(try_row("term_write", &mine, &g, json!({ "id": 7, "data": [97] }), &w).is_ok());
        for cmd in ["term_write", "term_wheel", "term_resize"] {
            let e = try_row(cmd, &theirs, &g, json!({ "id": 7, "data": [97], "lines": 1, "cols": 1, "rows": 1 }), &w).unwrap_err();
            assert_eq!(e.kind, RefusalKind::NotFound, "{cmd}");
        }
        assert_eq!(try_row("term_close", &theirs, &g, json!({ "id": 7 }), &w).unwrap_err().kind, RefusalKind::NoopNotOwned);
        mine.frames.forget_term(7);
        assert!(try_row("term_write", &mine, &g, json!({ "id": 7, "data": [97] }), &w).is_err(), "closed is gone");
    }

    /// (main)'s scenario for gap 16 (§9.1): a pane attached on serve A; serve
    /// restarts; on serve B another client's attach got the same id; the
    /// replaced pane closes its OLD id over its NEW socket (#525). The close
    /// must leave B's attach alone, and still answer ok, as a stale close
    /// always did — the page sends it with no `.catch`, and a rejection would
    /// be an error line in serve.log on every reconnect.
    #[test]
    fn a_stale_close_from_a_reconnected_pane_leaves_anothers_attach_alone() {
        let (other, g) = console();
        let (reconnected, _) = console();
        other.frames.note_term(5, "s".into());
        let w = Fixture::default();
        assert_eq!(try_row("term_close", &reconnected, &g, json!({ "id": 5 }), &w).unwrap_err().kind, RefusalKind::NoopNotOwned);
        assert_eq!(super::super::dispatch::call_in(&reconnected, "term_close", &args(json!({ "id": 5 })), &w), Ok(Value::Null));
        assert!(other.frames.owns_term(5), "B's attach is still B's: the body that closes it never ran");
        let e = try_row("term_write", &reconnected, &g, json!({ "id": 5, "data": [97] }), &w).unwrap_err();
        assert_eq!(e.kind, RefusalKind::NotFound, "and nothing else reaches it either");
    }

    /// A clone job's id is namespaced per connection on the way in, so a
    /// cancel from elsewhere names a job that does not exist.
    #[test]
    fn a_clone_job_is_only_its_own_connections() {
        let (mine, g) = console();
        let (theirs, _) = console();
        let w = Fixture::default();
        let started = try_row("clone_project", &mine, &g, json!({ "id": "j1", "url": "u", "parent": "/p" }), &w).unwrap();
        let cancel_mine = try_row("clone_cancel", &mine, &g, json!({ "id": "j1" }), &w).unwrap();
        let cancel_theirs = try_row("clone_cancel", &theirs, &g, json!({ "id": "j1" }), &w).unwrap();
        assert_eq!(started.raw("id"), cancel_mine.raw("id"));
        assert_ne!(started.raw("id"), cancel_theirs.raw("id"));
    }

    // ── exposure, capability, scope ──────────────────────────────────────

    /// Decision 6 and gap 7: a paired device holding EVERYTHING still cannot
    /// reach a console act, a loopback row or the docs viewer's URL.
    #[test]
    fn a_device_with_every_capability_is_still_not_the_console() {
        let t = two("console");
        let (cx, g) = phone(&Capability::ALL, &[&t.a]);
        let w = t.world();
        let e = |cmd: &str, a: Value| try_row(cmd, &cx, &g, a, &w).unwrap_err().wire();
        assert_eq!(e("update_cli", json!({ "tag": "v1" })), json!(ERR_CONSOLE_ONLY));
        assert_eq!(e("save_profile", json!({})), json!(ERR_CONSOLE_ONLY), "gap 2");
        assert_eq!(e("set_project_profile", json!({ "repo": s(&t.a), "id": "p" })), json!(ERR_CONSOLE_ONLY), "gap 2");
        assert_eq!(e("set_default_profile", json!({ "id": "p" })), json!(ERR_CONSOLE_ONLY), "gap 2");
        assert_eq!(e("sync_apply", json!({ "repo": null, "name": "x" })), json!(ERR_CONSOLE_ONLY), "gap 4: the adopt form");
        assert_eq!(e("ui_events_append", json!({ "events": [] })), json!(ERR_LOOPBACK_ONLY));
        assert_eq!(e("copy_text", json!({ "text": "x" })), json!(super::super::wire::CLIENT_LOCAL));
        let viewer = json!({ "repo": s(&t.a), "root": s(&t.a), "slug": "(main)", "path": null, "place": {} });
        assert_eq!(e("open_docs_viewer", viewer), json!(ERR_UNAVAILABLE_REMOTE), "gap 7");
        // The console, on the same rows, passes the resolver.
        let (con, all) = console();
        for (cmd, a) in [("update_cli", json!({})), ("ui_events_append", json!({})), ("sync_apply", json!({ "repo": null }))] {
            assert!(try_row(cmd, &con, &all, a, &w).is_ok(), "{cmd}");
        }
    }

    /// The folder-trust allowances (pi's, kimi's, Codex's) let a repo's own code
    /// run in a lane with no prompt, so granting or revoking one is a console
    /// act even for a device holding everything — and so is naming one for a
    /// repo the device cannot reach. Reading Codex's is an ordinary read.
    #[test]
    fn the_trust_allowances_are_set_from_the_console_only() {
        let t = two("trustrows");
        let (cx, g) = phone(&Capability::ALL, &[&t.a]);
        let w = t.world();
        for cmd in ["set_pi_allowed", "set_kimi_allowed", "set_codex_allowed"] {
            for allow in [true, false] {
                let e = try_row(cmd, &cx, &g, json!({ "repo": s(&t.a), "allow": allow }), &w).unwrap_err();
                assert_eq!((e.kind, e.wire()), (RefusalKind::ConsoleOnly, json!(ERR_CONSOLE_ONLY)), "{cmd} {allow}");
            }
        }
        assert!(try_row("codex_status", &cx, &g, json!({ "repo": s(&t.a) }), &w).is_ok(), "a device may read it");
        let (none, ng) = phone(&[], &[&t.a]);
        assert!(try_row("codex_status", &none, &ng, json!({ "repo": s(&t.a) }), &w).is_err(), "and needs read");
        let (con, all) = console();
        assert!(try_row("set_codex_allowed", &con, &all, json!({ "repo": s(&t.a), "allow": true }), &w).is_ok());
    }

    /// What an agent may do without asking (Codex's and Kimi's permission
    /// modes) is the host's own choice: a device holding every capability is
    /// refused, and reading it is an ordinary read.
    #[test]
    fn agent_permission_modes_are_set_from_the_console_only() {
        let t = two("permrows");
        let (cx, g) = phone(&Capability::ALL, &[&t.a]);
        let w = t.world();
        for (cmd, mode) in [("set_codex_permissions", "full"), ("set_kimi_permissions", "never-ask")] {
            let e = try_row(cmd, &cx, &g, json!({ "mode": mode }), &w).unwrap_err();
            assert_eq!((e.kind, e.wire()), (RefusalKind::ConsoleOnly, json!(ERR_CONSOLE_ONLY)), "{cmd}");
        }
        assert!(try_row("get_kimi_permissions", &cx, &g, json!({}), &w).is_ok(), "a device may read it");
    }

    /// A slot's capacity is how much of THIS machine every lane's gate may
    /// take, so setting it — or removing it — is a console act even for a
    /// device holding everything. Reading it is a `read`/`global` row like
    /// `quota_settings` (its body hands out counts, never a holder).
    #[test]
    fn slot_capacity_is_set_from_the_console_only() {
        let t = two("slots");
        let (cx, g) = phone(&Capability::ALL, &[&t.a]);
        let w = t.world();
        for a in [json!({ "name": "gate", "capacity": 3 }), json!({ "name": "gate", "capacity": null })] {
            let e = try_row("set_slot_capacity", &cx, &g, a.clone(), &w).unwrap_err();
            assert_eq!((e.kind, e.wire()), (RefusalKind::ConsoleOnly, json!(ERR_CONSOLE_ONLY)), "{a}");
        }
        assert!(try_row("slots_settings", &cx, &g, json!({}), &w).is_ok(), "a device may read it");
        let (ro, rg) = phone(&[Capability::Read], &[&t.a]);
        assert!(try_row("slots_settings", &ro, &rg, json!({}), &w).is_ok(), "read is enough");
        let (none, ng) = phone(&[], &[&t.a]);
        assert!(try_row("slots_settings", &none, &ng, json!({}), &w).is_err(), "and needed");
        let (con, all) = console();
        assert!(try_row("set_slot_capacity", &con, &all, json!({ "name": "gate", "capacity": 3 }), &w).is_ok());
    }

    /// §3.4's rule for what the host FETCHES for a device: no local path, no
    /// `file://`, and no host that is the host's own network — so a device
    /// can neither read an unregistered repo on the host's disk nor borrow
    /// the host's network position. The console's clone is unchanged.
    #[test]
    fn a_device_cannot_make_the_host_fetch_from_its_own_network() {
        let t = two("fetch");
        let (cx, g) = phone(&Capability::ALL, &[]);
        let mut reg = Devices::default();
        reg.devices.insert(DeviceId::new("admin"), (PrincipalId::owner(), Grant::everything()));
        let caller = Caller::paired(PrincipalId::owner(), DeviceId::new("admin"));
        let reg: Arc<dyn worktrees_core::authz::Registry> = Arc::new(reg);
        let star = call_as(caller.clone(), reg.clone());
        let sg = authz::effective(&*reg, &caller);
        let w = t.world();
        let clone = |cx: &Call, g: &Grant, url: &str| {
            try_row("clone_project", cx, g, json!({ "id": "j", "url": url, "parent": s(&t.top), "name": null }), &w)
        };
        for url in [
            "file:///Users/me/other", "FILE:///x", "/Users/me/other", "./x", "~/x", "git@localhost:me/x.git",
            "http://127.0.0.1/x.git", "https://[::1]/x.git", "ssh://git@10.0.0.2/x.git", "https://192.168.1.4/x",
            "https://100.64.1.1/x", "https://169.254.169.254/latest", "git://172.16.0.1/x", "https://user@localhost:8443/x",
            "https://[::ffff:127.0.0.1]/x", "https://[fd00::1]/x", "https://0.0.0.0/x", "ext::sh -c x",
        ] {
            let e = clone(&star, &sg, url).unwrap_err();
            assert_eq!((e.kind, e.wire()), (RefusalKind::LocalFetch, json!(ERR_DENIED)), "{url}");
        }
        assert!(clone(&star, &sg, "https://140.82.112.3/o/r.git").is_ok());
        // https only (gap 17): ssh, its scp form, plain http and git:// are
        // refused even to a global address. git or ssh would dial them on its
        // own, where no pin reaches (`worktrees_core::fetchpolicy`).
        for url in [
            "git@140.82.112.3:o/r.git", "ssh://git@140.82.112.3/o/r.git", "git+ssh://git@140.82.112.3/o/r.git",
            "http://140.82.112.3/o/r.git", "git://140.82.112.3/o/r.git",
        ] {
            assert_eq!(clone(&star, &sg, url).unwrap_err().kind, RefusalKind::LocalFetch, "{url}");
        }
        // The resolver's ONE lookup is what the body dials: the pin rides out
        // in `Resolved`, for the body's `Ctx` (`dispatch::call_in`).
        let mut a = args(json!({ "id": "j", "url": "https://140.82.112.3/o/r.git", "parent": s(&t.top), "name": null }));
        let out = authorize(row("clone_project"), &star, &sg, &mut a, &w).unwrap();
        assert_eq!(out.pins.iter().map(|p| p.url.as_str()).collect::<Vec<_>>(), ["https://140.82.112.3/o/r.git"]);
        // …pinned as `clone_project` will hand it to git (`parse_source`
        // lowercases the scheme), or the body would find no pin for it.
        let mut a = args(json!({ "id": "j", "url": "HTTPS://140.82.112.3/o/r.git", "parent": s(&t.top), "name": null }));
        let out = authorize(row("clone_project"), &star, &sg, &mut a, &w).unwrap();
        assert_eq!(out.pins.iter().map(|p| p.url.as_str()).collect::<Vec<_>>(), ["https://140.82.112.3/o/r.git"]);
        // A list-scoped admin device cannot clone at all (`new_path`), nor
        // preview a skill from a URL (`all`): both reach past its projects.
        assert_eq!(clone(&cx, &g, "https://140.82.112.3/o/r.git").unwrap_err().wire(), json!(ERR_DENIED));
        let prev = try_row("skill_preview_git", &cx, &g, json!({ "url": "https://140.82.112.3/o/r.git" }), &w);
        assert_eq!(prev.unwrap_err().wire(), json!(ERR_DENIED));
        assert_eq!(
            try_row("skill_preview_git", &star, &sg, json!({ "url": "file:///etc" }), &w).unwrap_err().kind,
            RefusalKind::LocalFetch
        );
        // The address forms a host can hide behind: 0/8, multicast and the
        // reserved block, documentation and benchmarking ranges, IPv4
        // embedded in IPv6 (compatible, NAT64, 6to4), site-local, multicast v6.
        for url in [
            "https://0.1.2.3/x", "https://224.0.0.1/x", "https://255.255.255.255/x", "https://240.0.0.1/x",
            "https://192.0.2.1/x", "https://198.18.0.1/x", "https://[::127.0.0.1]/x", "https://[64:ff9b::7f00:1]/x",
            "https://[2002:7f00:1::1]/x", "https://[2002:a00:1::1]/x", "https://[fec0::1]/x", "https://[ff02::1]/x",
            "https://[2001:db8::1]/x", "https://[2001::1]/x",
        ] {
            assert_eq!(clone(&star, &sg, url).unwrap_err().kind, RefusalKind::LocalFetch, "{url}");
        }
        assert!(clone(&star, &sg, "https://[2606:4700:4700::1111]/o/r.git").is_ok(), "a global v6 address");
        // The console clones from a folder on its own disk, as it always could.
        let (con, all) = console();
        assert!(clone(&con, &all, "file:///Users/me/other").is_ok());
        assert!(clone(&con, &all, "git@localhost:me/x.git").is_ok(), "the console's ssh");
        let mut a = args(json!({ "id": "j", "url": "https://140.82.112.3/o/r.git", "parent": s(&t.top), "name": null }));
        assert!(authorize(row("clone_project"), &con, &all, &mut a, &w).unwrap().pins.is_empty(), "the console pins nothing");
    }

    /// The capability is the row's, and `denied` names nothing.
    #[test]
    fn an_observe_device_reads_and_does_nothing_else() {
        let t = two("observe");
        let (cx, g) = phone(&[Read], &[&t.a]);
        let w = t.world();
        assert!(try_row("list_places", &cx, &g, json!({ "repo": s(&t.a) }), &w).is_ok());
        for (cmd, a) in [
            ("set_note", json!({ "repo": s(&t.a), "slug": "(main)", "note": "x" })),
            ("shell_open", json!({ "repo": s(&t.a), "slug": "(main)", "index": 0 })),
            ("init_write", json!({ "repo": s(&t.a) })),
            ("probe_dir", json!({ "dir": "/" })),
            ("diagnostics", json!({})),
        ] {
            let e = try_row(cmd, &cx, &g, a, &w).unwrap_err();
            assert_eq!(e.wire(), json!(ERR_DENIED), "{cmd}");
        }
        // gap 14: the arbitrary-path reads need `admin` AND scope "*".
        let (adm, ag) = phone(&[Read, Admin], &[&t.a]);
        assert_eq!(try_row("probe_dir", &adm, &ag, json!({ "dir": "/" }), &w).unwrap_err().wire(), json!(ERR_DENIED));
        assert_eq!(try_row("log_tail", &adm, &ag, json!({}), &w).unwrap_err().wire(), json!(ERR_DENIED));
        assert!(try_row("diagnostics", &adm, &ag, json!({}), &w).is_ok(), "a global admin row needs no scope");
    }

    /// A drop on the chat only asks for words, so a read device may, within
    /// its scope on BOTH ends, and the row that pastes stays out of its reach.
    #[test]
    fn a_reference_for_the_draft_is_a_read_and_keeps_to_the_scope() {
        let t = two("reference");
        let (cx, g) = phone(&[Read], &[&t.a]);
        let w = t.world();
        let ask = |from: &Path, into: &Path| {
            try_row("place_reference", &cx, &g, json!({ "repo": s(from), "slug": "feat", "into_repo": s(into), "into_slug": "(main)" }), &w)
        };
        assert!(ask(&t.a, &t.a).is_ok());
        assert!(ask(&t.b, &t.a).is_err(), "a place outside the scope");
        assert!(ask(&t.a, &t.b).is_err(), "into a place outside the scope");
        let paste = try_row("drop_reference", &cx, &g, json!({
            "repo": s(&t.a), "slug": "feat", "into_repo": s(&t.a), "into_slug": "(main)", "into_session": "x",
        }), &w);
        assert_eq!(paste.unwrap_err().wire(), json!(ERR_DENIED));
    }

    #[test]
    fn updating_a_harness_requires_admin_even_without_a_project() {
        let t = two("harness-update");
        let w = t.world();
        let (reader, rg) = phone(&[Read], &[&t.a]);
        assert_eq!(try_row("update_harness", &reader, &rg, json!({ "tool": "pi" }), &w).unwrap_err().wire(), json!(ERR_DENIED));
        let (admin, ag) = phone(&[Read, Admin], &[&t.a]);
        assert!(try_row("update_harness", &admin, &ag, json!({ "tool": "pi" }), &w).is_ok());
    }

    /// Restarting every agent on the host is admin, as the update is; seeing
    /// which sessions are older is a read.
    #[test]
    fn restarting_agent_sessions_requires_admin_and_listing_them_does_not() {
        let t = two("harness-restart");
        let w = t.world();
        let (reader, rg) = phone(&[Read, Write, Instruct], &[&t.a]);
        let restart = json!({ "tool": "claude", "force": true });
        assert_eq!(try_row("restart_harness_sessions", &reader, &rg, restart.clone(), &w).unwrap_err().wire(), json!(ERR_DENIED));
        assert!(try_row("harness_sessions", &reader, &rg, json!({ "tool": "claude" }), &w).is_ok());
        let (admin, ag) = phone(&[Read, Admin], &[&t.a]);
        assert!(try_row("restart_harness_sessions", &admin, &ag, restart, &w).is_ok());
    }

    /// §2.8's second-principal fixtures, through the resolver: a device grant
    /// wider than its principal's acts as the principal's, and a device of
    /// another principal is not an object, exactly as a missing one is not.
    #[test]
    fn a_second_principals_device_is_held_to_the_principal() {
        let t = two("principal");
        let bob = PrincipalId::new("bob");
        let mut reg = Devices::default();
        reg.principals.insert(bob.clone(), Grant { capabilities: Caps::of(&[Read]), projects: Projects::only([s(&t.a)]) });
        reg.devices.insert(DeviceId::new("bob-phone"), (bob.clone(), Grant::everything()));
        reg.devices.insert(DeviceId::new("my-phone"), (PrincipalId::owner(), Grant::everything()));
        let reg: Arc<dyn worktrees_core::authz::Registry> = Arc::new(reg);
        let caller = Caller::paired(bob.clone(), DeviceId::new("bob-phone"));
        let g = authz::effective(&*reg, &caller);
        let cx = call_as(caller, reg.clone());
        let w = t.world();
        assert!(try_row("list_places", &cx, &g, json!({ "repo": s(&t.a) }), &w).is_ok());
        assert_eq!(try_row("set_note", &cx, &g, json!({ "repo": s(&t.a), "slug": "(main)", "note": "x" }), &w).unwrap_err().wire(), json!(ERR_DENIED));
        assert_eq!(try_row("list_places", &cx, &g, json!({ "repo": s(&t.b) }), &w).unwrap_err().wire(), json!(ERR_NOT_FOUND));
        // `device(id)`: no row names a device until slice 5, so the kind is
        // driven through a row of its own.
        static DEVICE_ROW: Row = Row { name: "device_fixture", exposure: Exposure::Engine, cap: Some(Read), objects: &[Obj::Device("id")] };
        let dev = |cx: &Call, id: &str| authorize(&DEVICE_ROW, cx, &Grant::everything(), &mut args(json!({ "id": id })), &w);
        let me = call_as(Caller::paired(PrincipalId::owner(), DeviceId::new("my-phone")), reg.clone());
        assert!(dev(&me, "my-phone").is_ok());
        let theirs = dev(&me, "bob-phone").unwrap_err();
        let missing = dev(&me, "nobody").unwrap_err();
        assert_eq!(theirs.wire(), missing.wire());
        assert_eq!(theirs.kind, RefusalKind::NotFound);
        assert!(dev(&cx, "my-phone").is_err(), "and the other way round");
    }

    /// A row that needs scope `"*"` needs it on BOTH sides of the pair.
    #[test]
    fn scope_star_means_the_effective_scope() {
        let t = two("star");
        let bob = PrincipalId::new("bob");
        let mut reg = Devices::default();
        reg.principals.insert(bob.clone(), Grant { capabilities: Caps::ALL, projects: Projects::only([s(&t.a)]) });
        reg.devices.insert(DeviceId::new("d"), (bob.clone(), Grant::everything()));
        let reg: Arc<dyn worktrees_core::authz::Registry> = Arc::new(reg);
        let caller = Caller::paired(bob, DeviceId::new("d"));
        let g = authz::effective(&*reg, &caller);
        let cx = call_as(caller, reg);
        let e = try_row("reorder_projects", &cx, &g, json!({ "roots": [s(&t.a)] }), &t.world()).unwrap_err();
        assert_eq!(e.wire(), json!(ERR_DENIED));
    }

    // ── shell_scope(…): a workspace's dock shells ────────────────────────

    /// `cx` over the `workspaces.json` in `top`, which lists one workspace
    /// (made on first use); its id.
    fn with_a_workspace(mut cx: Call, top: &Path) -> (Call, String) {
        let file = top.join("workspaces.json");
        let listed = worktrees_core::workspaces::read_at(&file).unwrap().workspaces.first().map(|w| w.id.clone());
        let id = listed.unwrap_or_else(|| worktrees_core::workspaces::create_at(&file, "Home").unwrap().id);
        cx.ctx = cx.ctx.clone().with_workspaces_file(file);
        (cx, id)
    }

    /// A workspace's shells start in the host's home directory, so they are
    /// the console's: it reaches a workspace `workspaces.json` lists and no
    /// other, and a device holding every capability and scope `"*"` is
    /// refused the scope on every shell row, in the words an out-of-scope
    /// place gets, so it learns nothing of which workspaces exist. A place's
    /// shell is unchanged for both.
    #[test]
    fn a_workspaces_shells_are_the_consoles_alone() {
        let t = two("wsshell");
        let w = t.world();
        let (con, all) = console();
        let (con, id) = with_a_workspace(con, &t.top);
        let mut reg = Devices::default();
        reg.devices.insert(DeviceId::new("admin"), (PrincipalId::owner(), Grant::everything()));
        let caller = Caller::paired(PrincipalId::owner(), DeviceId::new("admin"));
        let reg: Arc<dyn worktrees_core::authz::Registry> = Arc::new(reg);
        let star = authz::effective(&*reg, &caller);
        let (dev, _) = with_a_workspace(call_as(caller, reg), &t.top);
        let shell = |slug: &str| json!({ "repo": "~", "slug": slug, "index": 1, "cols": 80, "rows": 24, "data": [], "gen": 1, "keep_cwd": false });
        let rows = ["list_shell_sessions", "shell_open", "shell_write", "shell_resize", "shell_detach", "close_shell_session"];
        for cmd in rows {
            let a = try_row(cmd, &con, &all, shell(&id), &w).unwrap_or_else(|e| panic!("{cmd}: {e:?}"));
            assert_eq!((a.raw("repo"), a.raw("slug")), (json!("~"), json!(id)), "{cmd}: arrives as sent");
            let e = try_row(cmd, &con, &all, shell("01NOPE"), &w).unwrap_err();
            assert_eq!(e.kind, RefusalKind::NotFound, "{cmd}: a workspace nobody made");
            for slug in [id.as_str(), "01NOPE"] {
                let e = try_row(cmd, &dev, &star, shell(slug), &w).unwrap_err();
                assert_eq!((e.kind, e.wire()), (RefusalKind::NotFound, json!(ERR_NOT_FOUND)), "{cmd} {slug}: a device");
            }
            // A place's shell, as it was.
            let place = json!({ "repo": s(&t.a), "slug": "feat", "index": 1, "cols": 80, "rows": 24, "data": [], "gen": 1, "keep_cwd": false });
            assert!(try_row(cmd, &con, &all, place.clone(), &w).is_ok(), "{cmd}: the console's place shell");
            assert!(try_row(cmd, &dev, &star, place, &w).is_ok(), "{cmd}: a device's place shell");
        }
        // The nested reference of `resolve_term_paths` by the same rule.
        let refs = |cx: &Call, g: &Grant, slug: &str| {
            try_row("resolve_term_paths", cx, g, json!({ "root": s(&t.a), "shell": { "repo": "~", "slug": slug, "index": 1 }, "paths": [] }), &w)
        };
        assert!(refs(&con, &all, &id).is_ok());
        assert_eq!(refs(&con, &all, "01NOPE").unwrap_err().kind, RefusalKind::NotFound);
        assert_eq!(refs(&dev, &star, &id).unwrap_err().wire(), json!(ERR_NOT_FOUND));
    }

    #[test]
    fn nested_and_listed_objects_are_resolved_element_by_element() {
        let t = two("nested");
        let (cx, g) = phone(&[Read, Write], &[&t.a]);
        let w = t.world();
        let prs = |places: Value| try_row("project_prs", &cx, &g, json!({ "repo": s(&t.a), "max_age_secs": 0, "places": places }), &w);
        assert!(prs(json!([{ "slug": "(main)", "branch": "main" }, { "slug": "feat", "branch": "f" }])).is_ok());
        assert!(prs(json!([{ "slug": "feat", "branch": "f" }, { "slug": "../b", "branch": "x" }])).is_err(), "one bad element refuses the whole request");
        let (con, all) = console();
        let a = try_row("reorder_projects", &con, &all, json!({ "roots": [format!("{}/", s(&t.b)), s(&t.a)] }), &w).unwrap();
        assert_eq!(a.raw("roots"), json!([s(&t.b), s(&t.a)]), "each root arrives as its registry key");
        assert!(try_row("reorder_projects", &con, &all, json!({ "roots": [s(&t.a), s(&t.top)] }), &w).is_err());
    }
}
