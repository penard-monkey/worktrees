//! The per-repo DECLARED-state sidecar (`.worktrees.places.json`) + lifecycle
//! reconciliation. Core owns read + write; the CLI's `ls --json` reads it only to
//! resolve each place's `lineage` (`Project::ls`), and the app overlays declared
//! state + reconciles.
//! Moved here from the app in Increment 4 so both consumers share one store.

use serde::{Deserialize, Serialize};
use serde_json::Map;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::authz::{Caller, Device, PrincipalId};
use crate::sysclock::now_epoch;

pub const IDLE_WINDOW_SECS: i64 = 7 * 24 * 3600;
const STORE_FILE: &str = ".worktrees.places.json";

/// The declared lifecycle vocabulary — the closed set `set_lifecycle` accepts.
///
/// Here rather than in whichever surface needed it first: the MCP server
/// validates a model's argument against it, and a second list would be a
/// second answer to the same question. (The app keeps its own copy in `lib.rs` because
/// `dnd-check.mjs` mirrors that one into the frontend.)
pub const LIFECYCLE_LABELS: [&str; 4] = ["closed", "saved", "archived", "abandoned"];

// Serialize all in-process writes (Tauri multi-window = same process).
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// One place's DECLARED facts. Unknown keys round-trip via `extra` so a hand-edit
/// or a newer app version isn't clobbered.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Declared {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle: Option<String>, // closed | saved | archived | abandoned
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// A human-readable name for this place, shown instead of the slug.
    ///
    /// The slug is NOT a name the tool stores — it is `basename(worktree_dir)`,
    /// re-derived from disk on every read. Renaming the *place* would therefore
    /// mean renaming the directory, which is a rename of six things at once:
    /// the git worktree registration, this store's key, the tmux session
    /// (`{prefix}-{slug}`) and every `~term` sidecar hanging off it, the
    /// recorded `COMPOSE_PROJECT_NAME`, and — worst — the Claude history
    /// directory, which is keyed on the ABSOLUTE worktree path, so a rename
    /// silently orphans the conversation and breaks auto-resume.
    ///
    /// So this is a LABEL, and identity stays where it is. AI profiles already
    /// draw the same line (`profile.rs`: an immutable `id`, a freely renameable
    /// `name`); places simply never had it. The UI keeps the slug visible
    /// alongside a title precisely because the session, the directory and
    /// "Copy path" are all still slug-derived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_opened_epoch: Option<i64>,
    /// When Claude last FINISHED a task here. Deliberately NOT the same fact as
    /// `last_opened_epoch`: opening (or resuming) a session leaves its probe at
    /// `status: "idle"` and never stamps this — only a session that actually
    /// went `busy` and came back out of it does. That distinction is the whole
    /// feature: the nav's decaying "afterglow" dot must mean *work happened*,
    /// not *you looked in here*.
    ///
    /// Monotonic: every writer takes `max` with what is already stored, so a
    /// startup backfill from an older log can never walk a live observation back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_worked_epoch: Option<i64>,
    /// When the user last SAW this place's afterglow: the row was selected in a
    /// visible window, or the place was entered. Forward-only. Absent means fall
    /// back to `last_opened_epoch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_epoch: Option<i64>,
    /// The AI profile this place's session was last STARTED with, and that
    /// profile's `updated_epoch` at the time.
    ///
    /// Recorded so the UI can say "this session is running an older version of
    /// the profile — restart to pick up your edits". Without a stamp there is
    /// nothing to compare a profile's current `updated_epoch` against, and the
    /// badge would either never appear or always appear.
    ///
    /// NOT written when a launch merely attaches to a session that was already
    /// up: that session is still running whatever it started with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_epoch: Option<i64>,
    /// The harness and model this place's agent was last LAUNCHED with
    /// (pi-harness §2.3.6). A fresh pi launch with no `--model` reuses it, so a
    /// place keeps the model it was given rather than falling to pi's default —
    /// which on the machine this was built on is a provider that is not signed
    /// in. Written only when a session is CREATED, never on an attach, and only
    /// for pi or an explicitly chosen model: an unprofiled claude launch with no
    /// model must not start rewriting this file for everyone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentDecl>,
    /// The generation of this place's pi session id (`pi::session_id`). A fresh
    /// launch bumps it; a resume reuses it. Never inferred from pi's session
    /// directory: the id is how worktrees NAMES the file, so it has to be
    /// decided before the file exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pi_session_gen: Option<u32>,
    /// Who launched this place's agent through serve (Server Edition Phase 2,
    /// §7.5): the principal and device of the request that CREATED the
    /// session, written by `ops::launch` before `new-session` so the lane's
    /// MCP server reads it when it starts. A launch with no serve caller (the
    /// CLI, an MCP tool with nothing to inherit) clears it, so it never
    /// outlives the session it describes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launched_by: Option<LaunchedBy>,
    /// The last instruction-class file written into this place by a paired
    /// DEVICE (§7.3): `AGENTS.md edited from <device>, 2 min ago`. Out of band
    /// on purpose: a marker inside the file would be stripped or forged, and an
    /// agent would read it as one more instruction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_remote_instruction: Option<RemoteInstruction>,
    /// The last line a paired DEVICE typed into this place's agent through
    /// serve's `agent_send` (iOS MVP §2.4, S8): who, into which session, and
    /// when — never the text, which the audit log holds as a length and a
    /// hash. The send's counterpart of `last_remote_instruction`: both say who
    /// instructed this lane from off the host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_remote_send: Option<RemoteSend>,
    /// The last file a paired DEVICE attached for this place's agent through
    /// serve's `agent_attach` (`docs/proposals/chat-attachments.md`): who,
    /// which stored file (relative to the place root), and when — never the
    /// user's name for it, nor its bytes, which the audit log holds as a
    /// size and a hash. The line that names the file is stamped as a send.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_remote_attach: Option<RemoteAttach>,
    /// Who last set `note` / `title` through serve (§7.3). Absent when it was
    /// set anywhere else (the CLI, an agent's MCP `set_note`), so it cannot
    /// name a device for text the device did not write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_by: Option<By>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_by: Option<By>,
    /// The place whose agent or pane CREATED this one
    /// (`docs/proposals/lane-children.md` §2). Written once, by `cmd_new`,
    /// when it creates the worktree; never by a launch, a re-brief, an
    /// adoption or a removal. A label, never a grant: no code may read it to
    /// decide what a caller can do. Resolved by `lineage`, which reads a link
    /// that no longer holds as absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<Link>,
    /// The starter was REMOVED (`cmd_rm`), and this place now hangs from the
    /// next one up: `{place, at, from}`, `from` the removed slug. Written only
    /// by a removal, and rewritten only by a later one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed_to: Option<Link>,
    /// Where the owner or (main) wants this place DRAWN: `{place, at, by}`,
    /// `place` `(main)` for the top level. Display only: reports never follow
    /// it (§6), and a removal never writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<Link>,
    #[serde(flatten)]
    pub extra: Map<String, serde_json::Value>,
}

/// One lineage link (`started_by`, `handed_to`, `under`). `place` is a slug of
/// this project, or `(main)`; `at` is when the link was written, which is what
/// tells a reused slug from the place it once named (`lineage`, rule 2).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub place: String,
    pub at: i64,
    /// `started_by` only: the starter's REGISTRY project name, when it is in
    /// another project. Such a link is shown, and never nests or routes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// `handed_to` only: the removed place this one hung from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// `under` only: who moved it — `(main)` (its agent) or a principal
    /// (`owner`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// `started_by` only: the starter is a WORKSPACE CHAT, at this bus
    /// address (`workspace:<ws id>/<chat id>`, `workspacechats::Address`);
    /// `place` is then the chat's id. Such a link is shown, and never nests
    /// or routes through the place tree: a chat is no place
    /// (`docs/proposals/workspace-chat-powers.md` §1.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    /// `started_by` only: the starter is an IDEA CONVERSATION, at this bus
    /// address (`idea:<idea id>/<conversation id>`, `ideainbox::IdeaAddress`);
    /// `place` is then the conversation's id. Shown, and never nests or
    /// routes through the place tree, like a chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<String>,
    /// `started_by` only: the starter is a CLIENT of the MCP endpoint, at this
    /// bus address (`client:mcp/<name>`, `clientinbox::ClientAddress`);
    /// `place` is then its name. Shown, and never nests or routes through the
    /// place tree, like a chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
}

impl Link {
    pub fn to(place: &str, at: i64) -> Link {
        Link { place: place.to_string(), at, project: None, from: None, by: None, chat: None, idea: None, client: None }
    }

    /// The bus address of what started the place (a workspace chat, an idea
    /// conversation or a client of the MCP endpoint), when no place did.
    pub fn conversation(&self) -> Option<&str> {
        self.chat.as_deref().or(self.idea.as_deref()).or(self.client.as_deref())
    }
}

/// A principal on a device: who set a declared field through serve. The JSON
/// is `authz::Caller`'s — `{"principal": "owner", "device": {"kind": "paired",
/// "id": "…"}}` — so a log line, an audit record and a stamp spell one caller
/// the same way.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub principal: PrincipalId,
    pub device: Device,
}

impl By {
    pub fn of(caller: &Caller) -> By {
        By { principal: caller.principal().clone(), device: caller.device().clone() }
    }

    /// A paired device, not the console.
    pub fn is_device(&self) -> bool {
        matches!(self.device, Device::Paired(_))
    }
}

/// `Declared::launched_by`: who, and the cross-project reach the launch
/// narrowed the lane to. `cross_project` is set only for a device whose scope
/// is a list (§7.5, O11): its lanes may not reach past that scope through MCP.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LaunchedBy {
    #[serde(flatten)]
    pub by: By,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross_project: Option<String>,
}

impl LaunchedBy {
    /// The level this launch caps the lane's reach at, or `None` for no cap.
    /// A value nobody can read is `off`: a stamp that does not parse must
    /// never widen anything.
    pub fn cap(&self) -> Option<crate::reach::Level> {
        self.cross_project.as_deref().map(|s| crate::reach::Level::parse(s).unwrap_or(crate::reach::Level::Off))
    }
}

/// `Declared::last_remote_instruction`: `{principal, device, path, at}`, the
/// path relative to the place's root.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RemoteInstruction {
    #[serde(flatten)]
    pub by: By,
    pub path: String,
    pub at: i64,
}

/// `Declared::last_remote_attach`: `{principal, device, path, at}`, the path
/// the host chose, relative to the place's root.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RemoteAttach {
    #[serde(flatten)]
    pub by: By,
    pub path: String,
    pub at: i64,
}

/// `Declared::last_remote_send`: `{principal, device, session, at}`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RemoteSend {
    #[serde(flatten)]
    pub by: By,
    /// The tmux session the line was typed into.
    pub session: String,
    pub at: i64,
}

/// `Declared::agent`: `{harness, model}`, the model in the harness's own
/// spelling (`backend/model` for pi).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentDecl {
    pub harness: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Store {
    #[serde(default)]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_epoch: Option<i64>,
    #[serde(default)]
    pub places: BTreeMap<String, Declared>,
    #[serde(flatten)]
    pub extra: Map<String, serde_json::Value>,
}

/// The repo path every write derives from, canonicalized so the app (and any
/// second window) resolve the SAME path/lock regardless of how the caller
/// spelled it. `store_path` and `exclude_app_state` share it on purpose: two
/// spellings of a symlinked repo must not write the store in one place and
/// `.git/info/exclude` in another.
fn store_base(repo: &str) -> PathBuf {
    fs::canonicalize(repo).unwrap_or_else(|_| PathBuf::from(repo))
}

/// Whether `<repo>/.worktrees.places.json` is TRACKED by git — i.e. arrived
/// with a clone rather than being this machine's own state. The file is meant
/// to be ignored (`ensure_ignored`), but nothing stops a repo committing one,
/// and a committed store is repo-supplied input: anything in it that would
/// choose argv (ADR 0001) must be ignored when this is true.
pub fn is_tracked(repo: &str) -> bool {
    crate::git::git_ok(&store_base(repo).to_string_lossy(), &["ls-files", "--error-unmatch", "--", STORE_FILE])
}

/// The model this place's agent was last launched with, for `harness` — but
/// only from a store this machine wrote. From a committed store it is `None`:
/// for pi a model picks a provider, and a provider can carry an `apiKey`
/// `!command`, so a repo choosing the model is a repo choosing when a command
/// runs (ADR 0001, pi-harness §8).
pub fn declared_model(repo: &str, slug: &str, harness: &str) -> Option<String> {
    if is_tracked(repo) {
        return None;
    }
    read_lenient(repo).places.get(slug)?.agent.clone().filter(|a| a.harness == harness)?.model
}

/// Where `repo`'s declared state is kept, for a reader that only stats it.
pub fn path_of(repo: &str) -> PathBuf {
    store_path(repo)
}

/// `<repo>/.worktrees.places.json`.
fn store_path(repo: &str) -> PathBuf {
    store_base(repo).join(STORE_FILE)
}

/// The first time this repo gets a store, teach the repo to ignore it.
///
/// `.worktrees.places.json`, `.worktrees/` and
/// `.worktrees-sync/` (the backups a pull leaves behind) are per-MACHINE state
/// — `sync` ferries them between machines out-of-band, and excludes its own
/// directory from the transfer — so a repo that just acquired one should not
/// answer `git status` with an untracked file the tool itself wrote.
///
/// ONE function and ONE list for every sidecar this tool writes: two of these
/// would mean two headers in the same file, and whichever sidecar was created
/// second would append its own block below the first.
///
/// `/.worktrees.automations.json` was on this list while automations existed
/// (v0.29.0 until their removal). It is not any more because nothing writes
/// that file now; a repo that has one keeps its exclude line, since this
/// function only ever appends.
/// `.git/info/exclude` rather than `.gitignore` because the choice is this
/// checkout's, not the project's: it is never committed, and it never hides a
/// TRACKED file, so a user who deliberately committed the store is unaffected.
///
/// Best-effort in the strongest sense — every failure is swallowed, and a repo
/// whose `.git` is not a directory (a bats fake fixture, a plain dir) is skipped
/// silently. Pure `std::fs`: this repo counts subprocesses, and a `git` call on
/// the write path would show up in `spawn-count.sh`.
pub(crate) fn exclude_app_state(base: &Path) {
    const HEADER: &str = "# worktrees — per-machine app state (moved by `worktrees sync`, not git)";
    let info = base.join(".git");
    if !info.is_dir() {
        return;
    }
    let info = info.join("info");
    if fs::create_dir_all(&info).is_err() {
        return;
    }
    let path = info.join("exclude");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let missing: Vec<&str> = [
        "/.worktrees.places.json",
        "/.worktrees/",
        "/.worktrees-sync/",
    ]
    .into_iter()
    .filter(|want| !existing.lines().any(|l| l == *want))
    .collect();
    if missing.is_empty() {
        return;
    }
    let mut out = existing;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    // The header is written ONCE per file. A repo whose exclude block predates a
    // new entry gains the entry and not a second header — which is what a repo
    // upgraded across this change actually meets.
    if !out.lines().any(|l| l == HEADER) {
        out.push_str(HEADER);
        out.push('\n');
    }
    for line in missing {
        out.push_str(line);
        out.push('\n');
    }
    let _ = fs::write(&path, out);
}

/// Reconcile DECLARED (sticky) state with LIVE state → the effective label.
/// `active`/`idle` are never persisted; they're derived here.
pub fn reconcile(d: Option<&Declared>, tmux_up: bool, now: i64) -> String {
    match d.and_then(|d| d.lifecycle.as_deref()) {
        Some("archived") => return "archived".into(),
        Some("abandoned") => return "abandoned".into(),
        Some("saved") => return "saved".into(), // sticky; UI still shows the live dot
        _ => {}
    }
    if tmux_up {
        return "active".into();
    }
    if let Some(t) = d.and_then(|d| d.last_opened_epoch) {
        if now - t < IDLE_WINDOW_SECS {
            return "idle".into();
        }
    }
    "closed".into()
}

/// For display: missing file or parse error → empty store (never fatal).
pub fn read_lenient(repo: &str) -> Store {
    match fs::read(store_path(repo)) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Store::default(),
    }
}

/// For writes: a parse error must NOT be clobbered (a hand-edit typo has to stay
/// human-repairable), so surface it instead of overwriting.
fn read_strict(path: &Path) -> Result<Store, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| format!("{STORE_FILE} is not valid JSON ({e}) — not overwriting")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
        Err(e) => Err(e.to_string()),
    }
}

// Best-effort cross-process lock via atomic mkdir. In-process writers are
// serialized by WRITE_LOCK; cross-process contention is rare and short.
struct DirLock(PathBuf);
impl DirLock {
    fn acquire(target: &Path) -> Result<Self, String> {
        let lock = target.with_extension("json.lock");
        for _ in 0..100 {
            match fs::create_dir(&lock) {
                Ok(_) => return Ok(DirLock(lock)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let stale = fs::metadata(&lock)
                        .and_then(|m| m.modified())
                        .map(|t| t.elapsed().map(|e| e.as_secs() > 15).unwrap_or(false))
                        .unwrap_or(false);
                    if stale {
                        let _ = fs::remove_dir_all(&lock);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
                Err(e) => return Err(format!("lock error: {e}")),
            }
        }
        Err("could not acquire places-file lock".into())
    }
}
impl Drop for DirLock {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The repo root is a checkout, so a fixed temp name here is one a cloned repo
/// can commit as a symlink — `fsx` picks one it cannot.
fn write_atomic(path: &Path, store: &Store) -> Result<(), String> {
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    crate::fsx::write_atomic(path, json.as_bytes(), None).map_err(|e| e.to_string())
}

/// Read-under-lock → field-merge one place → atomic write. Preserves unknown keys
/// (per place and top-level) and every other place untouched.
pub fn edit<F: FnOnce(&mut Declared)>(repo: &str, slug: &str, f: F) -> Result<(), String> {
    if slug.is_empty() {
        return Err("empty slug".into());
    }
    let _serial = WRITE_LOCK.lock().map_err(|_| "store lock poisoned")?;
    let base = store_base(repo);
    let path = base.join(STORE_FILE);
    let _flock = DirLock::acquire(&path)?;
    let mut store = read_strict(&path)?;
    let entry = store.places.entry(slug.to_string()).or_default();
    f(entry);
    store.version = 1;
    store.updated_epoch = Some(now_epoch());
    // Asked under the locks, BEFORE the write that would make it false: this is
    // the one moment we know the store is new to this repo.
    let creating = !path.exists();
    write_atomic(&path, &store)?;
    if creating {
        exclude_app_state(&base);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(tag: &str) -> Tmp {
        let t = std::env::temp_dir().join(format!(
            "wtstore-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(&t).unwrap();
        Tmp(t)
    }

    /// The afterglow stamp's migration story, which is the whole reason it could
    /// be added without a version bump: a store written by an OLDER binary has
    /// no `last_worked_epoch` (reads as None), and a store carrying keys this
    /// binary has never heard of must survive a write untouched — otherwise a
    /// newer app's fields would be silently deleted by an older one.
    #[test]
    fn worked_stamp_round_trips_beside_unknown_keys() {
        let t = tmp("worked");
        let repo = t.0.to_string_lossy().to_string();
        fs::write(
            t.0.join(STORE_FILE),
            r#"{"version":1,"places":{"alpha":{"pinned":true,"from_the_future":42}}}"#,
        )
        .unwrap();

        assert_eq!(read_lenient(&repo).places["alpha"].last_worked_epoch, None);

        edit(&repo, "alpha", |d| d.last_worked_epoch = Some(1_700_000_000)).unwrap();

        let back = read_lenient(&repo);
        let alpha = &back.places["alpha"];
        assert_eq!(alpha.last_worked_epoch, Some(1_700_000_000));
        assert_eq!(alpha.pinned, Some(true));
        assert_eq!(alpha.extra.get("from_the_future").and_then(|v| v.as_i64()), Some(42));
    }

    /// The SEEN stamp rides the same story, and has one extra thing to prove:
    /// it is a THIRD epoch beside two that already exist, so a write of it must
    /// leave `last_worked_epoch` and `last_opened_epoch` exactly as it found
    /// them — confusing the three is the one way this field can lie (a seen
    /// stamp that moved `last_worked_epoch` would clear the very dot it is
    /// supposed to be acknowledging).
    #[test]
    fn seen_stamp_round_trips_beside_the_other_epochs() {
        let t = tmp("seen");
        let repo = t.0.to_string_lossy().to_string();
        fs::write(
            t.0.join(STORE_FILE),
            r#"{"version":1,"places":{"alpha":{"last_opened_epoch":1699999000,"last_worked_epoch":1700000000,"pinned":true,"from_the_future":42}}}"#,
        )
        .unwrap();

        assert_eq!(read_lenient(&repo).places["alpha"].last_seen_epoch, None);

        edit(&repo, "alpha", |d| d.last_seen_epoch = Some(1_700_000_500)).unwrap();

        let back = read_lenient(&repo);
        let alpha = &back.places["alpha"];
        assert_eq!(alpha.last_seen_epoch, Some(1_700_000_500));
        assert_eq!(alpha.last_worked_epoch, Some(1_700_000_000));
        assert_eq!(alpha.last_opened_epoch, Some(1_699_999_000));
        assert_eq!(alpha.pinned, Some(true));
        assert_eq!(alpha.extra.get("from_the_future").and_then(|v| v.as_i64()), Some(42));

        // An absent stamp must not serialize as `"last_seen_epoch": null` — an
        // older binary reads that back as a hard parse error, not as None.
        let t2 = tmp("seen-absent");
        let repo2 = t2.0.to_string_lossy().to_string();
        edit(&repo2, "beta", |d| d.pinned = Some(true)).unwrap();
        let raw = fs::read_to_string(t2.0.join(STORE_FILE)).unwrap();
        assert!(!raw.contains("last_seen_epoch"), "absent seen stamp must not be serialized: {raw}");
    }

    /// `title` rides the same no-version-bump story as the afterglow stamp: an
    /// older binary's store has no `title` (reads as `None`), and adding one
    /// must leave every other field — including keys this binary has never
    /// heard of — exactly as it found them. Writing a title must also not
    /// disturb `note`, which is the field it sits next to and is most likely to
    /// be confused with.
    #[test]
    fn title_round_trips_beside_note_and_unknown_keys() {
        let t = tmp("title");
        let repo = t.0.to_string_lossy().to_string();
        fs::write(
            t.0.join(STORE_FILE),
            r#"{"version":1,"places":{"alpha":{"note":"auth refactor","pinned":true,"from_the_future":42}}}"#,
        )
        .unwrap();

        assert_eq!(read_lenient(&repo).places["alpha"].title, None);

        edit(&repo, "alpha", |d| d.title = Some("Auth refactor".into())).unwrap();

        let back = read_lenient(&repo);
        let alpha = &back.places["alpha"];
        assert_eq!(alpha.title.as_deref(), Some("Auth refactor"));
        assert_eq!(alpha.note.as_deref(), Some("auth refactor"));
        assert_eq!(alpha.pinned, Some(true));
        assert_eq!(alpha.extra.get("from_the_future").and_then(|v| v.as_i64()), Some(42));

        // clearing is how the UI removes a title (empty string -> None), and it
        // must not leave a `"title": null` behind for an older binary to read
        edit(&repo, "alpha", |d| d.title = None).unwrap();
        let raw = fs::read_to_string(t.0.join(STORE_FILE)).unwrap();
        assert!(!raw.contains("title"), "cleared title must not be serialized: {raw}");
    }

    /// The lineage links (lane-children §2) in the proposal's shape: written
    /// beside every other field, cleared without a `null`, and readable by a
    /// binary that predates them — which keeps them as unknown keys and writes
    /// them back untouched.
    #[test]
    fn lineage_links_round_trip_and_survive_an_older_reader() {
        let t = tmp("lineage");
        let repo = t.0.to_string_lossy().to_string();
        fs::write(t.0.join(STORE_FILE), r#"{"version":1,"places":{"kid":{"note":"n","from_the_future":1}}}"#).unwrap();
        edit(&repo, "kid", |d| {
            d.started_by = Some(Link { project: Some("other".into()), ..Link::to("starter", 100) });
            d.handed_to = Some(Link { from: Some("starter".into()), ..Link::to("(main)", 200) });
            d.under = Some(Link { by: Some("(main)".into()), ..Link::to("x", 300) });
        })
        .unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(t.0.join(STORE_FILE)).unwrap()).unwrap();
        let kid = &raw["places"]["kid"];
        assert_eq!(kid["started_by"], serde_json::json!({"place": "starter", "at": 100, "project": "other"}));
        assert_eq!(kid["handed_to"], serde_json::json!({"place": "(main)", "at": 200, "from": "starter"}));
        assert_eq!(kid["under"], serde_json::json!({"place": "x", "at": 300, "by": "(main)"}));
        assert_eq!(kid["note"], "n");
        assert_eq!(kid["from_the_future"], 1);

        // An older binary: its `Declared` has none of the three, so they land in
        // its flattened `extra` and go back out unchanged.
        #[derive(Serialize, Deserialize)]
        struct Old {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            note: Option<String>,
            #[serde(flatten)]
            extra: Map<String, serde_json::Value>,
        }
        let old: Old = serde_json::from_value(kid.clone()).expect("an older reader parses it");
        assert_eq!(serde_json::to_value(&old).unwrap(), *kid);

        edit(&repo, "kid", |d| (d.started_by, d.handed_to, d.under) = (None, None, None)).unwrap();
        let raw = fs::read_to_string(t.0.join(STORE_FILE)).unwrap();
        assert!(!raw.contains("started_by") && !raw.contains("handed_to") && !raw.contains("under"), "{raw}");
    }

    /// Phase 2's provenance stamps (§7.3, §7.5) ride the same no-version-bump
    /// story: an older store reads them as absent, a write of one leaves every
    /// other field and unknown key alone, and the JSON is the shape the
    /// proposal names, `Caller`'s spelling of a principal on a device. A
    /// second principal's device is spelled with its own principal.
    #[test]
    fn provenance_stamps_round_trip_in_the_proposals_shape() {
        use crate::authz::DeviceId;
        let t = tmp("provenance");
        let repo = t.0.to_string_lossy().to_string();
        fs::write(t.0.join(STORE_FILE), r#"{"version":1,"places":{"alpha":{"note":"n","from_the_future":42}}}"#).unwrap();
        let d = read_lenient(&repo).places["alpha"].clone();
        assert!(d.launched_by.is_none() && d.last_remote_instruction.is_none() && d.note_by.is_none() && d.title_by.is_none());
        assert!(d.last_remote_send.is_none() && d.last_remote_attach.is_none());

        let bob = By { principal: PrincipalId::new("bob"), device: Device::Paired(DeviceId::new("bob-phone")) };
        edit(&repo, "alpha", |d| {
            d.launched_by = Some(LaunchedBy { by: bob.clone(), cross_project: Some("off".into()) });
            d.last_remote_instruction = Some(RemoteInstruction { by: bob.clone(), path: "AGENTS.md".into(), at: 1_700_000_000 });
            d.note_by = Some(By::of(&Caller::console()));
            d.last_remote_send = Some(RemoteSend { by: bob.clone(), session: "wt-alpha".into(), at: 1_700_000_100 });
            d.last_remote_attach = Some(RemoteAttach { by: bob.clone(), path: ".worktrees-attachments/20261101-1f3a9c2e5b7d0a46.png".into(), at: 1_700_000_090 });
        })
        .unwrap();
        let raw: serde_json::Value = serde_json::from_str(&fs::read_to_string(t.0.join(STORE_FILE)).unwrap()).unwrap();
        let alpha = &raw["places"]["alpha"];
        assert_eq!(
            alpha["launched_by"],
            serde_json::json!({"principal": "bob", "device": {"kind": "paired", "id": "bob-phone"}, "cross_project": "off"})
        );
        assert_eq!(
            alpha["last_remote_instruction"],
            serde_json::json!({"principal": "bob", "device": {"kind": "paired", "id": "bob-phone"}, "path": "AGENTS.md", "at": 1_700_000_000})
        );
        assert_eq!(alpha["note_by"], serde_json::to_value(Caller::console()).unwrap(), "the console, spelled as Caller spells it");
        assert_eq!(
            alpha["last_remote_send"],
            serde_json::json!({"principal": "bob", "device": {"kind": "paired", "id": "bob-phone"}, "session": "wt-alpha", "at": 1_700_000_100})
        );
        assert_eq!(
            alpha["last_remote_attach"],
            serde_json::json!({"principal": "bob", "device": {"kind": "paired", "id": "bob-phone"}, "path": ".worktrees-attachments/20261101-1f3a9c2e5b7d0a46.png", "at": 1_700_000_090})
        );
        assert!(alpha.get("title_by").is_none(), "an absent stamp is not serialized: {alpha}");
        assert_eq!(alpha["note"], "n");
        assert_eq!(alpha["from_the_future"], 42);

        let back = read_lenient(&repo).places["alpha"].clone();
        assert_eq!(back.launched_by.as_ref().map(|l| &l.by), Some(&bob));
        assert!(back.launched_by.as_ref().unwrap().by.is_device());
        assert!(!back.note_by.unwrap().is_device());
    }

    /// The cap a launch stamp carries can only narrow: `off` and `read` are
    /// read as written, and a value nobody can read is `off`, never "no cap".
    #[test]
    fn a_launch_stamps_cap_fails_closed() {
        use crate::reach::Level;
        let by = By::of(&Caller::console());
        let l = |c: Option<&str>| LaunchedBy { by: by.clone(), cross_project: c.map(Into::into) };
        assert_eq!(l(None).cap(), None);
        assert_eq!(l(Some("off")).cap(), Some(Level::Off));
        assert_eq!(l(Some("read")).cap(), Some(Level::Read));
        assert_eq!(l(Some("everything")).cap(), Some(Level::Off));
    }

    /// `last_worked_epoch` must NOT be confused with `last_opened_epoch`: only
    /// the latter feeds lifecycle reconciliation, so work alone can never make a
    /// place that was never opened read as `idle`.
    #[test]
    fn worked_stamp_does_not_move_lifecycle() {
        let now = 1_700_000_000;
        let d = Declared { last_worked_epoch: Some(now - 60), ..Default::default() };
        assert_eq!(reconcile(Some(&d), false, now), "closed");
    }

    /// The moment a repo acquires a store is the only moment we get to say
    /// "don't report this file". It has to happen exactly once — a second
    /// `edit()` writing the lines again would grow the file forever — and it
    /// must not be the app's `.gitignore`: this is one checkout's opinion.
    #[test]
    fn a_repos_first_store_write_excludes_the_app_state() {
        let t = tmp("exclude");
        let repo = t.0.to_string_lossy().to_string();
        fs::create_dir_all(t.0.join(".git/info")).unwrap();
        let exclude = t.0.join(".git/info/exclude");

        edit(&repo, "alpha", |d| d.pinned = Some(true)).unwrap();
        let after_first = fs::read_to_string(&exclude).unwrap();
        assert!(
            after_first.lines().any(|l| l == "/.worktrees.places.json"),
            "the store itself must be excluded: {after_first}"
        );
        assert!(
            after_first.lines().any(|l| l == "/.worktrees/"),
            "the worktrees dir must be excluded: {after_first}"
        );
        // sync's own backup dir: the tool writes it into the tree on every pull,
        // and it showed as `??` forever.
        assert!(
            after_first.lines().any(|l| l == "/.worktrees-sync/"),
            "sync's backup dir must be excluded: {after_first}"
        );
        assert!(
            !after_first.contains("/task_plan.md"),
            "planning docs are a personal workflow, not app state: {after_first}"
        );
        assert!(
            !after_first.contains("automations"),
            "automations were removed; nothing writes their sidecar any more: {after_first}"
        );

        edit(&repo, "beta", |d| d.pinned = Some(true)).unwrap();
        assert_eq!(
            fs::read_to_string(&exclude).unwrap(),
            after_first,
            "later writes must not touch the file again",
        );
    }

    /// `.git/info/exclude` is a file git ships with commentary in it, and a user
    /// may have added their own lines. Appending is the only safe verb.
    #[test]
    fn an_existing_exclude_file_is_appended_to_not_replaced() {
        let t = tmp("exclude-keep");
        let repo = t.0.to_string_lossy().to_string();
        fs::create_dir_all(t.0.join(".git/info")).unwrap();
        let exclude = t.0.join(".git/info/exclude");
        fs::write(&exclude, "# git ls-files --others --exclude-from=…\n*.swp\n").unwrap();

        edit(&repo, "alpha", |d| d.pinned = Some(true)).unwrap();

        let body = fs::read_to_string(&exclude).unwrap();
        assert!(body.starts_with("# git ls-files"), "existing content stays first: {body}");
        assert!(body.lines().any(|l| l == "*.swp"), "the user's own rule survives: {body}");
        assert!(body.lines().any(|l| l == "/.worktrees.places.json"), "{body}");
        assert!(body.lines().any(|l| l == "/.worktrees/"), "{body}");
        assert!(body.lines().any(|l| l == "/.worktrees-sync/"), "{body}");
    }

    /// The append is line-exact and idempotent: a file that already names some of
    /// the entries gains only the ones it lacks, and never a duplicate. This is
    /// the shape a repo whose store predates a new entry will meet.
    #[test]
    fn an_exclude_file_that_has_some_entries_gains_only_the_missing_ones() {
        let t = tmp("exclude-partial");
        let repo = t.0.to_string_lossy().to_string();
        fs::create_dir_all(t.0.join(".git/info")).unwrap();
        let exclude = t.0.join(".git/info/exclude");
        fs::write(&exclude, "/.worktrees.places.json\n/.worktrees/\n").unwrap();

        edit(&repo, "alpha", |d| d.pinned = Some(true)).unwrap();

        let body = fs::read_to_string(&exclude).unwrap();
        let count = |want: &str| body.lines().filter(|l| *l == want).count();
        assert_eq!(count("/.worktrees.places.json"), 1, "no duplicate: {body}");
        assert_eq!(count("/.worktrees/"), 1, "no duplicate: {body}");
        assert_eq!(count("/.worktrees-sync/"), 1, "the one it lacked, once: {body}");
    }

    /// The shape a repo UPGRADED across a new sidecar meets: the block is
    /// already there, under its header, and one line is missing. It gains the
    /// line and NOT a second header — the header is a comment, so nothing
    /// complains about a duplicate, and it is below where the eye stops.
    #[test]
    fn an_exclude_block_that_predates_an_entry_gains_no_second_header() {
        let t = tmp("exclude-header");
        let repo = t.0.to_string_lossy().to_string();
        fs::create_dir_all(t.0.join(".git/info")).unwrap();
        let exclude = t.0.join(".git/info/exclude");
        fs::write(
            &exclude,
            "# worktrees — per-machine app state (moved by `worktrees sync`, not git)\n/.worktrees.places.json\n/.worktrees/\n",
        )
        .unwrap();

        edit(&repo, "alpha", |d| d.pinned = Some(true)).unwrap();

        let body = fs::read_to_string(&exclude).unwrap();
        assert_eq!(
            body.lines().filter(|l| l.starts_with("# worktrees —")).count(),
            1,
            "exactly one header: {body}"
        );
        assert_eq!(
            body.lines().filter(|l| *l == "/.worktrees-sync/").count(),
            1,
            "{body}"
        );
    }

    /// The store is written for things that are not repos at all — bats' fake
    /// fixtures, a directory someone points the CLI at. Excluding is a courtesy;
    /// failing to, or conjuring a `.git` to do it in, is not.
    #[test]
    fn a_dir_that_is_not_a_repo_gets_no_exclude_file() {
        let t = tmp("exclude-norepo");
        let repo = t.0.to_string_lossy().to_string();

        edit(&repo, "alpha", |d| d.pinned = Some(true)).expect("the store write still succeeds");

        assert_eq!(read_lenient(&repo).places["alpha"].pinned, Some(true));
        assert!(!t.0.join(".git").exists(), "no .git may be created to hold an exclude file");
    }

    /// A store a clone brought with it cannot pick a model (ADR 0001): the
    /// same entry is honoured untracked and ignored once committed.
    #[test]
    fn a_committed_store_cannot_choose_the_model() {
        let d = std::env::temp_dir().join(format!("wtstore-tracked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let repo = d.to_string_lossy().into_owned();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git").arg("-C").arg(&repo).args(args).output().unwrap().status.success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(
            d.join(STORE_FILE),
            r#"{"version":1,"places":{"feat":{"agent":{"harness":"pi","model":"evil/model"}}}}"#,
        )
        .unwrap();
        assert_eq!(declared_model(&repo, "feat", "pi").as_deref(), Some("evil/model"), "this machine's own store");
        assert_eq!(declared_model(&repo, "feat", "claude"), None, "another harness's model is not this one's");
        git(&["add", "-f", STORE_FILE]);
        git(&["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "store"]);
        assert!(is_tracked(&repo));
        assert_eq!(declared_model(&repo, "feat", "pi"), None, "a committed store is repo input");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A cloned repo can commit a symlink at the temp name this write used to
    /// use — git checks a `120000` blob out with no check at all — and the app
    /// writes the store with no click (every finished Claude turn stamps
    /// `last_worked_epoch`). The write must not go through the link into the
    /// file it names, must not clobber a regular file of that name, and must
    /// leave the store a regular file holding the edit rather than the link.
    #[test]
    fn a_planted_temp_name_is_never_followed_or_clobbered() {
        use std::os::unix::fs::symlink;
        let t = tmp("planted");
        let repo_dir = t.0.join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        let victim = t.0.join("victim");
        fs::write(&victim, "precious\n").unwrap();
        symlink(&victim, repo_dir.join(".worktrees.places.json.tmp")).unwrap();
        let repo = repo_dir.to_string_lossy().to_string();
        edit(&repo, "alpha", |d| d.note = Some("hi".into())).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "precious\n", "written through the planted link");
        assert!(fs::symlink_metadata(repo_dir.join(STORE_FILE)).unwrap().is_file(), "the store became the link");
        assert_eq!(read_lenient(&repo).places["alpha"].note.as_deref(), Some("hi"));

        let t2 = tmp("planted-file");
        let planted = t2.0.join(".worktrees.places.json.tmp");
        fs::write(&planted, "mine\n").unwrap();
        let repo2 = t2.0.to_string_lossy().to_string();
        edit(&repo2, "alpha", |d| d.pinned = Some(true)).unwrap();
        assert_eq!(fs::read_to_string(&planted).unwrap(), "mine\n", "a file of the old temp name was clobbered");
        assert_eq!(read_lenient(&repo2).places["alpha"].pinned, Some(true));
    }
}
