//! Structured findings — the `doctor` channel (proposal §7).
//!
//! Deliberately NOT `WtError`: that type is a single fatal error carrying an
//! exit code, and widening it would make every op's error path pay for a
//! diagnostic report it never produces. A `Report` is many non-fatal facts; a
//! `WtError` is one fatal one. They stay separate types.
//!
//! Serialization follows `model.rs`: explicit field order, and every nullable
//! field is `Option<T>` that is NOT skipped, so `None` emits `null` rather than
//! vanishing — a consumer reading `doctor --json` sees the same key set every
//! time.

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

/// Exit code when any finding is an `Error` (§7). `0` clean / `1` usage-or-guard
/// (`WtError`'s existing convention) / `2` findings present — `1` is reserved so
/// CI can tell "doctor broke" from "doctor found problems".
pub const EXIT_FINDINGS: i32 = 2;

/// The op stopped short because it had a DESTRUCTIVE question and the caller
/// cannot answer one (`Ui::can_confirm` is false — the app's `CaptureUi`, or
/// `WORKTREES_NO_PROMPT=1`). Distinct from `0` (which includes a human who
/// answered "no" — an answer is not an error) and from `1` (nothing broke).
///
/// Also returned when an answer ARRIVED but was about something else: `close
/// --session <name>` names the session the caller's prompt showed, and if that
/// is not what resolves at execution time the consent does not transfer — the
/// caller is sent back to ask again about the session that is actually there.
///
/// `3` is skipped: it is `WtError::not_found`'s code, so the codes stay a single
/// flat namespace across both channels — `0` clean / `1` usage-or-guard / `2`
/// findings / `3` target not found / `4` needs confirmation.
pub const EXIT_NEEDS_CONFIRM: i32 = 4;

/// A harness refused to START because its model host did not answer (pi's
/// reachability probe): the worktree and its brief exist, only the agent is
/// not running. Distinct from `1` so a caller can offer "launch anyway" —
/// the app's button, the CLI's `--force` — for exactly this and nothing else. A
/// harness that CANNOT run (pi missing, node below its floor) is a plain `1`:
/// forcing it would only start something broken.
pub const EXIT_LAUNCH_REFUSED: i32 = 5;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warn,
    Error,
}

/// The CLOSED set of finding slugs. An enum rather than free strings so a typo
/// is a compile error and the JSON vocabulary can't drift between the CLI and
/// the app; serializes as the kebab slug the proposal names.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Code {
    // §7 — file/link drift
    /// A declared source file is absent from the main checkout.
    MissingSource,
    /// A declared file is not materialized in this place at all. ⚠ NOT in §7's
    /// slug list, and it has to be: "the worktree is simply missing the file" is
    /// the exact silent failure §1.2 describes, and none of the listed slugs
    /// names it (`missing-source` is about MAIN, not about the place).
    NotLinked,
    /// A Layer B (§4) violation: the source's parent, or the source itself,
    /// resolves outside the main checkout; the source is not a regular file or is
    /// over the copy cap; or a destination ancestor is a symlink we did not
    /// create. ⚠ Also not in §7's slug list — which has no code for "the config
    /// pointed somewhere it may not point", the whole point of Layer B.
    UnsafePath,
    /// A real file sits where a declared link belongs — report, never overwrite.
    Shadowed,
    /// A link exists but its target is gone.
    DanglingLink,
    /// Declared `link` but found a copy (or the reverse).
    WrongMode,
    /// A declared path is not gitignored, so `git add -A` would commit it.
    NotGitignored,
    /// A copy differs from its source and the SOURCE is newer.
    CopyStale,
    /// A gitignored, untracked file sits in the main checkout that NO `[[file]]`
    /// entry declares. ⚠ Not in §7's slug list, and the gap it closes is the one
    /// the whole feature exists for: every other code here is judged against the
    /// config, so a config that stopped being true is invisible to all of them.
    /// Detection ran exactly once, at `init` — `hint_init` is on `cmd_new`'s
    /// no-config branch and `cmd_init` refuses to re-run over an existing file —
    /// so the day after the config is written, a new `.env` is undetectable and
    /// every worktree silently lacks it. That is §1.2 again, displaced from "no
    /// config" to "stale config", which is the steady state of any repo older
    /// than a month.
    ///
    /// Repo-scoped: `place` is always `None`. Warn for a credential, Info for
    /// `.env*` — the same split `hint_init` uses (§12), because a missing `.env`
    /// breaks loudly on the next command while a missing `google-services.json`
    /// builds fine and dies on a device days later.
    ///
    /// ⚠ `--strict` promotes only the WARN half, i.e. credentials. An undeclared
    /// `.env*` is Info and can never fail a run — the same asymmetry `--strict`
    /// already has with `CopyStale`, which it promotes from Warn and leaves alone
    /// at Info. Do not read "`--strict` promotes undeclared" as covering `.env*`.
    Undeclared,
    // §6 — port slots
    /// Two places claim the same `WORKTREE_SLOT`.
    SlotConflict,
    /// No free slot in `1..=max_slots` — or, on a place, no slot AT ALL. ⚠ The
    /// second reading is the important one and is not obvious from §7's list: a
    /// worktree in a `[ports]` project with no `.worktree.env` is not "portless",
    /// it is DESTRUCTIVE (§1.1), because the consumer's dev script reads the
    /// file's absence as "not a worktree" and takes the branch that `pkill -9`s
    /// the main checkout's stack. It is an Error for that reason alone.
    NoSlot,
    /// A place's `.worktree.env` has a slot but does not declare every port
    /// `[ports].base` names. ⚠ Not in §7's slug list: the slot checks answer
    /// "does this place have a unique slot?", and a file written before a port
    /// joined the map passes both while the service it forgot binds MAIN's port
    /// (§1.1's hazard, arriving by drift rather than by absence). Warn, not
    /// Error: the file is real and the remedy is one `provision` away.
    MissingPort,
    /// A port this place's slot owns is bound by something else. ⚠ Not in §7's
    /// slug list; the port checks need a third code because "busy" is neither a
    /// conflict nor a missing slot. Info, never Error: the overwhelmingly likely
    /// binder is this place's OWN running stack, which is the healthy state.
    PortBusy,
    /// The `COMPOSE_PROJECT_NAME` a place RECORDS differs from what `[compose]
    /// project` would render today. ⚠ Not in §7's slug list, and not in the spec
    /// at all: the recorded name is what the RUNNING containers are named, so
    /// `provision` keeps it (only `--reallocate` may move it) — which means the
    /// disagreement has to be visible somewhere, or `rm` quietly downs a project
    /// nobody started while the real stack keeps the ports.
    ComposeDrift,
    // §5 — config policy
    /// A key `.worktrees.toml` does not understand; ignored, same forward-compat
    /// discipline as `store.rs`'s `#[serde(flatten)] extra`.
    UnknownKey,
    /// `.worktree-prefix` and `[project] prefix` disagree. Not an error: §5 fixes
    /// the order (the legacy file wins), so the tool knows what to do — the user
    /// is the one who cannot tell by reading the repo.
    PrefixMismatch,
    /// A place's LIVE tmux session is not named what the current prefix would
    /// render. ⚠ Not in §7's slug list: it exists because `[project] prefix`
    /// makes the session name config-dependent, so a repo can rename every
    /// session by committing a file. The sessions are still found (by pane cwd,
    /// see `ops::live_session`) — this is the finding that stops that adoption
    /// from being invisible magic.
    SessionDrift,
    // sync — the tree you are standing in
    /// This checkout is a COPY that rode in on a sync hub (`sync::hub_copy_of`):
    /// the manifest beside it names another machine's path as the project's home.
    /// Its `.git` registers worktrees at paths that exist only there, so mutating
    /// it can act on the wrong repo — every mutating command refuses, and this is
    /// how `doctor` says why. ⚠ Not in §7's slug list: §7 predates `sync`, and
    /// every other code here is about drift WITHIN a repo, while this one is
    /// about which repo you are in. Error, not Warn: there is nothing to route
    /// around, and a clean report would read as "fine to work here".
    HubCopy,
    /// Tracked files that match sync's "rebuildable bulk" exclude set are absent
    /// from the working tree — the damage a transfer leaves when a repo COMMITS
    /// something the transfer skips (`docs/sessions/*/planning.tar.gz`). ⚠ Not in
    /// §7's slug list either, and it exists because the repair is edge-triggered:
    /// `sync`'s heal runs on a sync, so damage in a tree nobody has synced since
    /// sits there indefinitely, and the only symptom is a wall of `deleted:` in
    /// `git status` that reads as lost work.
    ///
    /// Warn, not Error: the blobs rode along inside `.git`, so nothing is lost
    /// and the tree still functions — and the fix is automatic on the next
    /// `sync push`/`sync pull` of the project, which is what the message says.
    SyncSkippedFiles,
    // registry — worktrees this tool cannot see
    /// A worktree git registers for this repo lives outside `.worktrees/` (made
    /// by hand, or by another tool: `.dmux/worktrees/…`). Every command here is
    /// keyed on the place dir, so it is invisible to `ls`/`open`/`rm`, to the
    /// per-place checks above and to the app — while holding a branch and
    /// possibly uncommitted work. ⚠ Not in §7's slug list: §7 is about drift
    /// within a place, and this is a place that does not exist. Warn, never
    /// Error, and never promoted by `--strict`: nothing is broken, the tree is
    /// simply unmanaged — and the remedy (`git worktree move` into the place
    /// root) is in the message. `ls --json` carries the same list as `strays`,
    /// which is how the app flags it without running doctor.
    StrayWorktree,
    /// This repo's registry entry lies inside another registered project's
    /// tree, or another entry lies inside this one — a repo checked out under
    /// another repo's ignored directory. Nothing is broken: a session's project
    /// is still the one `Project::discover` finds where it was launched, and
    /// the registry entry it is matched to is the one whose root EQUALS that
    /// project's root, never the nearest enclosing one (cross-project §2.2).
    /// Warn, because a person reading the nav does not expect one project to
    /// contain another.
    NestedProject,
    /// Another registered project resolves to the SAME session prefix, so the
    /// two share one tmux namespace: `<prefix>-<slug>` can name a session of
    /// either, and Claude's `--name` (the full session name) collides with it.
    /// Addressing across projects is unaffected (it uses registry names), but
    /// `close`, `send` and a peer's `SendMessage` can reach the wrong repo's
    /// session. Warn; the fix is a prefix for one of them.
    PrefixCollision,
    /// Agent guidance was not delivered to a harness that is installed (today:
    /// Codex, when the user set their own `developer_instructions`, or when it
    /// could not tell). Info only — the user's own text winning is the design.
    GuidanceSkipped,
    /// Full planning: `task_plan.md`, `findings.md` or `progress.md` sits at a
    /// place's root, untracked and NOT ignored, so `git add -A` would commit
    /// it. The planning-with-files skill's own default layout; worktrees keeps
    /// a place's plan in `.planning/<topic>/`. Warn; the fix is a move.
    PlanFilesNotIgnored,
    /// An invariant this tool is supposed to guarantee did not hold. ⚠ Not in
    /// §7's slug list either: it exists so an internal inconsistency is REPORTED
    /// rather than turned into a silent skip, which is the failure class the
    /// whole feature is a fix for (§1.2).
    Internal,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Finding {
    pub severity: Severity,
    pub code: Code,
    /// Slug of the place this is about, or `null` for a project-wide finding.
    pub place: Option<String>,
    /// Repo-relative path this is about, or `null`.
    pub path: Option<String>,
    pub message: String,
}

impl Finding {
    pub fn new(severity: Severity, code: Code, message: impl Into<String>) -> Self {
        Finding { severity, code, place: None, path: None, message: message.into() }
    }
    pub fn info(code: Code, message: impl Into<String>) -> Self {
        Finding::new(Severity::Info, code, message)
    }
    pub fn warn(code: Code, message: impl Into<String>) -> Self {
        Finding::new(Severity::Warn, code, message)
    }
    pub fn error(code: Code, message: impl Into<String>) -> Self {
        Finding::new(Severity::Error, code, message)
    }
    /// Builder: attach the place slug.
    pub fn at_place(mut self, place: impl Into<String>) -> Self {
        self.place = Some(place.into());
        self
    }
    /// Builder: attach the repo-relative path.
    pub fn at_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Report {
    pub schema_version: u32,
    pub findings: Vec<Finding>,
}

impl Default for Report {
    fn default() -> Self {
        Report { schema_version: SCHEMA_VERSION, findings: Vec::new() }
    }
}

impl Report {
    pub fn new(findings: Vec<Finding>) -> Self {
        Report { schema_version: SCHEMA_VERSION, findings }
    }
    pub fn push(&mut self, f: Finding) {
        self.findings.push(f);
    }
    pub fn is_empty(&self) -> bool {
        self.findings.is_empty()
    }
    /// Any `Error` → `2`, otherwise `0`. Warnings never fail a run on their own
    /// (§7: drift is the expected steady state); `1` is never returned here
    /// because it belongs to `WtError`.
    pub fn exit_code(&self) -> i32 {
        if self.findings.iter().any(|f| f.severity == Severity::Error) {
            EXIT_FINDINGS
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_is_two_only_when_an_error_is_present() {
        assert_eq!(Report::default().exit_code(), 0);
        let warns = Report::new(vec![
            Finding::info(Code::CopyStale, "drifted"),
            Finding::warn(Code::UnknownKey, "unknown key"),
        ]);
        assert_eq!(warns.exit_code(), 0);
        let errs = Report::new(vec![
            Finding::warn(Code::UnknownKey, "unknown key"),
            Finding::error(Code::Shadowed, "shadowed"),
        ]);
        assert_eq!(errs.exit_code(), 2);
    }

    #[test]
    fn codes_serialize_as_the_kebab_slugs_the_proposal_names() {
        let f = Finding::error(Code::NotGitignored, "m").at_place("feat").at_path("apps/.env");
        let j = serde_json::to_string(&Report::new(vec![f])).unwrap();
        assert_eq!(
            j,
            r#"{"schema_version":1,"findings":[{"severity":"error","code":"not-gitignored","place":"feat","path":"apps/.env","message":"m"}]}"#
        );
        for (c, s) in [
            (Code::MissingSource, "missing-source"),
            (Code::StrayWorktree, "stray-worktree"),
            (Code::NestedProject, "nested-project"),
            (Code::PrefixCollision, "prefix-collision"),
            (Code::GuidanceSkipped, "guidance-skipped"),
            (Code::PlanFilesNotIgnored, "plan-files-not-ignored"),
            (Code::NotLinked, "not-linked"),
            (Code::UnsafePath, "unsafe-path"),
            (Code::Shadowed, "shadowed"),
            (Code::DanglingLink, "dangling-link"),
            (Code::WrongMode, "wrong-mode"),
            (Code::NotGitignored, "not-gitignored"),
            (Code::SlotConflict, "slot-conflict"),
            (Code::NoSlot, "no-slot"),
            (Code::MissingPort, "missing-port"),
            (Code::PortBusy, "port-busy"),
            (Code::ComposeDrift, "compose-drift"),
            (Code::CopyStale, "copy-stale"),
            (Code::Undeclared, "undeclared"),
            (Code::UnknownKey, "unknown-key"),
            (Code::PrefixMismatch, "prefix-mismatch"),
            (Code::SessionDrift, "session-drift"),
            (Code::HubCopy, "hub-copy"),
            (Code::SyncSkippedFiles, "sync-skipped-files"),
            (Code::Internal, "internal"),
        ] {
            assert_eq!(serde_json::to_string(&c).unwrap(), format!("\"{s}\""));
        }
    }

    #[test]
    fn nullable_fields_serialize_as_explicit_null() {
        // model.rs's rule: no `skip_serializing_if`, so the key set is stable.
        let j = serde_json::to_string(&Finding::warn(Code::UnknownKey, "m")).unwrap();
        assert_eq!(j, r#"{"severity":"warn","code":"unknown-key","place":null,"path":null,"message":"m"}"#);
    }
}
