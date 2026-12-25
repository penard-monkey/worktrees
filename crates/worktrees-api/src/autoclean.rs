//! The auto-clean beta's poll half (the rule and the act are core's,
//! `worktrees_core::autoclean`).
//!
//! Each poll tick, with the beta on ([`beta_on`], `beta_auto_clean` in the
//! app's `ui-state.json`, READ only), every registered project whose pull
//! requests the app has fetched is looked at: a place whose branch's PR is
//! MERGED in the cache ([`github::merged_for`]) is a candidate, nothing else
//! is. The cache is `project::PR_CACHE`, which the app's own `project_prs`
//! fills on its own beat; the poll never fetches, so there is no second
//! fetcher and no tighter `gh` cadence.
//!
//! A candidate is proved twice: once cheaply with no lock, and again under
//! the place's lock (`Agents::place_lock`, the one sends and answers hold)
//! with everything read fresh: the flag, the cache, git, the store, tmux, the
//! agents (`activity::place_activity`, the one derivation), the drafts
//! (`ops::scan_drafts`, the app's ✎) and serve's dock terminals. Then core
//! acts, and this half does what `prefs::remove_place` does after a removal
//! (dock shells, the viewer's tree, remembered directories, terminal
//! history), says so in serve.log, emits `places:cleaned` for the app's
//! notice and `places:changed` for the nav, and hands the host a
//! [`CleanNote`] for its audit log.
//!
//! A refusal leaves the place alone and is logged once per place and reason
//! ([`AutoClean`]); a candidate is tried again at most every [`RETRY_MS`].

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use worktrees_core::activity::State;
use worktrees_core::autoclean::{self as core, Cleaned, Kept, Merged, Refusal};
use worktrees_core::github;
use worktrees_core::model::PlaceRef;
use worktrees_core::Project;

use crate::log;
use crate::Ctx;

/// The app's settings key. One flag, one checkbox (`app/src/beta.ts`).
pub const BETA_KEY: &str = "beta_auto_clean";

/// The least time between two tries at one candidate that was refused.
pub const RETRY_MS: i64 = 30_000;

/// Whether the auto-clean beta is on: `beta_auto_clean` in the app's
/// `ui-state.json`, READ only (the frontend owns that file whole).
pub fn beta_on(config_dir: &Path) -> bool {
    std::fs::read(config_dir.join("ui-state.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|v| v.get(BETA_KEY) == Some(&serde_json::Value::Bool(true)))
}

/// What the poll reads beyond git and the store: the seam a test scripts.
pub trait Reader {
    /// The cached pull requests of the project at `main_root`, registered as
    /// `root`: the push owner and the snapshot. `None` when the app has not
    /// fetched them (or they are not GitHub's).
    fn prs(&self, main_root: &str, root: &str) -> Option<(String, github::Snapshot)>;
    /// The place's agents, by the one activity derivation.
    fn agent(&self, p: &Project, slug: &str, path: &str) -> State;
    /// Whether an agent in the place at `path` has an unsent draft. `true`
    /// when it cannot be read.
    fn draft(&self, path: &str) -> bool;
    /// The place's live dock terminals.
    fn terminals(&self, ctx: &Ctx, root: &str, slug: &str) -> usize;
}

/// The engine's own readers.
pub struct Live;

impl Reader for Live {
    fn prs(&self, main_root: &str, root: &str) -> Option<(String, github::Snapshot)> {
        let entries = crate::project::PR_CACHE.entries.lock().unwrap_or_else(|e| e.into_inner());
        let e = entries.get(main_root).or_else(|| entries.get(root))?;
        e.snap.as_ref().map(|(_, s)| (e.push_owner.clone(), s.clone()))
    }

    fn agent(&self, p: &Project, slug: &str, path: &str) -> State {
        worktrees_core::activity::place_activity(p, slug, path).state
    }

    fn draft(&self, path: &str) -> bool {
        let Some(panes) = worktrees_core::tmux::PaneList::fetch() else { return false };
        match crate::ops::scan_drafts(&panes) {
            Ok(drafts) => drafts.iter().any(|d| under(&d.path, path)),
            Err(_) => true,
        }
    }

    fn terminals(&self, ctx: &Ctx, root: &str, slug: &str) -> usize {
        crate::term::list_shell_sessions(root.to_string(), slug.to_string(), &ctx.shells).map_or(0, |t| t.iter().filter(|t| !t.dead).count())
    }
}

fn under(p: &str, dir: &str) -> bool {
    p == dir || p.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
}

/// What the poll remembers between ticks, by (main root, slug). Memory only:
/// a restarted serve logs a standing refusal once more.
#[derive(Default, Debug)]
pub struct AutoClean {
    seen: HashMap<(String, String), Seen>,
}

impl AutoClean {
    /// The refusal last logged for the place, by its key
    /// (`autoclean::Refusal::key`): what kept it, for a test to name.
    pub fn reason(&self, main_root: &str, slug: &str) -> Option<&'static str> {
        self.seen.get(&(main_root.to_string(), slug.to_string())).and_then(|s| s.said)
    }
}

#[derive(Default, Debug)]
struct Seen {
    /// The refusal last logged for the place.
    said: Option<&'static str>,
    /// When it was last tried, ms.
    tried: Option<i64>,
    /// Its removal failed after its session was closed (`Refusal::Remove`):
    /// not tried again while this serve runs, or every retry would end a
    /// session the person may have reopened.
    stuck: bool,
}

/// One cleanup, for the host's audit log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanNote {
    pub repo: String,
    pub slug: String,
    pub branch: String,
    pub pr: u64,
    pub merge: Option<String>,
    /// The message filed in `(main)`'s log, when it was.
    pub message: Option<String>,
    /// Removed with one `--force`, past checked-out submodules.
    pub forced: bool,
}

/// The poll's part: clean what may be cleaned, and answer what was.
pub fn tick(ctx: &Ctx, s: &mut AutoClean, now_ms: i64) -> Vec<CleanNote> {
    tick_with(ctx, s, now_ms, &Live, core::cache_root().as_deref())
}

/// [`tick`] with the readers and the scratch cache given.
pub fn tick_with(ctx: &Ctx, s: &mut AutoClean, now_ms: i64, r: &dyn Reader, cache: Option<&Path>) -> Vec<CleanNote> {
    if !beta_on(&ctx.config_dir) {
        s.seen.clear();
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut alive: HashSet<(String, String)> = HashSet::new();
    for root in crate::projects::read_projects(ctx) {
        let Ok(p) = Project::discover(Path::new(&root)) else { continue };
        let Some((owner, snap)) = r.prs(&p.main_root, &root) else { continue };
        for pl in p.place_index() {
            let Some(m) = pl.branch.as_deref().and_then(|b| github::merged_for(b, &owner, &snap)) else { continue };
            let key = (p.main_root.clone(), pl.slug.clone());
            alive.insert(key.clone());
            let seen = s.seen.entry(key).or_default();
            if !due(seen, now_ms) {
                continue;
            }
            seen.tried = Some(now_ms);
            let at = format!("{}:{}", p.main_root, pl.slug);
            let Some(cache) = cache else {
                say_refusal(seen, &at, "no-home", "there is no HOME to keep its .planning/ under");
                continue;
            };
            match attempt(ctx, r, &p, &root, &pl, Merged::of(m), cache, now_ms, None) {
                Ok(Some(c)) => {
                    seen.said = None;
                    out.push(announce(ctx, &root, &c, None));
                }
                Ok(None) => {}
                Err(refusal) => refused(seen, &at, &refusal),
            }
        }
    }
    s.seen.retain(|k, _| alive.contains(k));
    out
}

/// Whether a candidate is tried this tick: never once its removal failed
/// after its session was closed, else at most every [`RETRY_MS`].
fn due(seen: &Seen, now_ms: i64) -> bool {
    !seen.stuck && seen.tried.is_none_or(|t| now_ms - t >= RETRY_MS)
}

/// A refusal, remembered and logged once per reason. A removal git refused
/// after the session was closed is not tried again while this serve runs.
fn refused(seen: &mut Seen, at: &str, r: &Refusal) {
    if matches!(r, Refusal::Remove(_)) {
        seen.stuck = true;
        say_refusal(seen, at, r.key(), &format!("{}; it is not tried again until serve restarts", r.why()));
    } else {
        say_refusal(seen, at, r.key(), &r.why());
    }
}

fn say_refusal(seen: &mut Seen, at: &str, key: &'static str, why: &str) {
    if seen.said != Some(key) {
        seen.said = Some(key);
        log::info(&format!("auto-clean: left {at} alone: {why}"));
    }
}

/// One candidate: proved without the lock, then again under it, then
/// cleaned. `Ok(None)`: the beta went off or the place went away meanwhile.
/// `asked_by`: a connected app asked ([`finish`]), which the beta is not about.
#[allow(clippy::too_many_arguments)]
fn attempt(ctx: &Ctx, r: &dyn Reader, p: &Project, root: &str, pl: &PlaceRef, merged: Merged, cache: &Path, now_ms: i64, asked_by: Option<&str>) -> Result<Option<Cleaned>, Refusal> {
    // Cheap first: git and the store, no tmux, no lock. Most standing
    // refusals (the tip moved on, a pinned place) stop here.
    core::decide(&core::gather(p, pl, Some(merged), None))?;
    let path = p.place_dir(&pl.slug);
    let lock = ctx.agents.place_lock(&path);
    let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
    // Everything again, now, under the lock.
    if asked_by.is_none() && !beta_on(&ctx.config_dir) {
        return Ok(None);
    }
    let Some(pl) = p.place_index().into_iter().find(|x| x.slug == pl.slug) else { return Ok(None) };
    let merged = r.prs(&p.main_root, root).and_then(|(owner, snap)| pl.branch.as_deref().and_then(|b| github::merged_for(b, &owner, &snap)).map(Merged::of));
    let panes = worktrees_core::tmux::PaneList::fetch();
    let mut f = core::gather(p, &pl, merged, panes.as_ref());
    core::decide(&f)?;
    f.agent = r.agent(p, &pl.slug, &pl.path);
    f.draft = r.draft(&pl.path);
    f.terminals = r.terminals(ctx, root, &pl.slug);
    core::decide(&f)?;
    // Resolved while the tree exists: `canonicalize` needs it.
    let viewer_root = std::fs::canonicalize(&pl.path).ok();
    let mut ui = worktrees_core::ui::CaptureUi::default();
    let c = core::act(p, &mut ui, &f, cache, now_ms.div_euclid(1000), asked_by)?;
    // What `prefs::remove_place` does after a removal.
    crate::term::kill_place_shells(&ctx.shells, root, &pl.slug);
    if let Some(vr) = viewer_root {
        crate::viewer::forget_place(&ctx.viewer, &ctx.config_dir, &pl.slug, &vr);
    }
    crate::term::edit_cwds(ctx, |map| map.remove(&crate::term::cwd_key(root, &pl.slug)).is_some());
    if let Ok(hist) = crate::term::term_hist_dir(ctx) {
        crate::term::forget_place_history(&hist, root, &pl.slug);
    }
    Ok(Some(c))
}

/// The one lane `slug`, which the connected app `asked_by` asked to remove, if
/// its work is proved finished: the poll's own rule and act, with the beta on
/// or off. Or why it is not, in words. `ignored`: the files git ignores that go
/// with it, for the window to say.
pub fn finish(ctx: &Ctx, r: &dyn Reader, root: &str, slug: &str, asked_by: &str, ignored: Option<&str>, cache: &Path, now_ms: i64) -> Result<CleanNote, String> {
    const GONE: &str = "the place went away";
    let p = Project::discover(Path::new(root)).map_err(|e| e.to_string())?;
    let pl = p.place_index().into_iter().find(|x| x.slug == slug).ok_or(GONE)?;
    let (owner, snap) = r.prs(&p.main_root, root).ok_or("its pull requests are not known here")?;
    let merged = pl.branch.as_deref().and_then(|b| github::merged_for(b, &owner, &snap)).map(Merged::of).ok_or_else(|| Refusal::NotMerged.why())?;
    match attempt(ctx, r, &p, root, &pl, merged, cache, now_ms, Some(asked_by)) {
        Ok(Some(c)) => Ok(announce(ctx, root, &c, ignored)),
        Ok(None) => Err(GONE.into()),
        Err(e) => Err(e.why()),
    }
}

/// Log, emit and answer one cleanup.
fn announce(ctx: &Ctx, root: &str, c: &Cleaned, ignored: Option<&str>) -> CleanNote {
    let kept = match &c.kept {
        Kept::At(d) => Some(d.to_string_lossy().into_owned()),
        Kept::Nothing | Kept::Link => None,
    };
    let merge = c.merge.as_deref().map_or(String::new(), |m| format!(" as {}", m.get(..12).unwrap_or(m)));
    let reported = match &c.message {
        Ok(id) => format!("reported to (main) (message {id})"),
        Err(e) => format!("NOT reported to (main): {e}"),
    };
    let warnings = if c.warnings.is_empty() { String::new() } else { format!("; {}", c.warnings.join(" · ")) };
    log::info(&format!(
        "auto-clean{by}: cleaned {root}:{slug} (branch {branch}, PR #{pr} merged{merge}): sessions closed [{sessions}], worktree removed{forced}, branch kept, .planning/ {kept}; {reported}{warnings}",
        forced = if c.forced { " with --force past its checked-out submodules (each proved clean, at its recorded commit, with no commit of its own)" } else { "" },
        by = c.asked_by.as_deref().map_or_else(String::new, |a| format!(" (the connected app {a:?} asked)")),
        slug = c.slug,
        branch = c.branch,
        pr = c.pr,
        sessions = c.sessions.join(", "),
        kept = kept.as_deref().map_or_else(|| "not copied (none, or a link)".to_string(), |k| format!("kept at {k}")),
    ));
    ctx.emit(
        "places:cleaned",
        serde_json::json!({
            "path": c.path,
            "repo": root,
            "slug": c.slug,
            "branch": c.branch,
            "pr": c.pr,
            "merge": c.merge,
            "kept": kept,
            "reported": c.message.is_ok(),
            "forced": c.forced,
            "asked_by": c.asked_by,
            "ignored": ignored,
        }),
    );
    ctx.emit("places:changed", serde_json::Value::Null);
    CleanNote { repo: root.to_string(), slug: c.slug.clone(), branch: c.branch.clone(), pr: c.pr, merge: c.merge.clone(), message: c.message.clone().ok(), forced: c.forced }
}

/// Where a test keeps `.planning/`: never the user's cache.
#[doc(hidden)]
pub fn cache_in(dir: &Path) -> PathBuf {
    dir.join("cache/worktrees")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beta_is_read_from_ui_state_and_off_unless_true() {
        let dir = std::env::temp_dir().join(format!("wt-autoclean-beta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!beta_on(&dir), "no file");
        for (v, want) in [(serde_json::json!(true), true), (serde_json::json!(false), false), (serde_json::json!("true"), false), (serde_json::json!(1), false)] {
            std::fs::write(dir.join("ui-state.json"), serde_json::json!({ BETA_KEY: v }).to_string()).unwrap();
            assert_eq!(beta_on(&dir), want, "{v}");
        }
        std::fs::write(dir.join("ui-state.json"), "{not json").unwrap();
        assert!(!beta_on(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_draft_counts_for_the_place_and_its_subfolders_only() {
        assert!(under("/r/.worktrees/a", "/r/.worktrees/a"));
        assert!(under("/r/.worktrees/a/sub", "/r/.worktrees/a"));
        assert!(!under("/r/.worktrees/ab", "/r/.worktrees/a"));
    }

    /// A removal git refused after the session closed is not tried again:
    /// every retry would end a session the person may have reopened.
    #[test]
    fn a_failed_removal_is_not_retried_and_other_refusals_are_after_the_gap() {
        let mut seen = Seen::default();
        assert!(due(&seen, 0), "never tried");
        refused(&mut seen, "r:a", &Refusal::Dirty { files: 1 });
        seen.tried = Some(0);
        assert!(!due(&seen, RETRY_MS - 1) && due(&seen, RETRY_MS), "the gap");
        refused(&mut seen, "r:a", &Refusal::Remove("git: no".into()));
        assert!(seen.stuck && !due(&seen, 10 * RETRY_MS), "stuck for this serve");
        assert_eq!(seen.said, Some("remove"));
    }

    #[test]
    fn a_refusal_is_logged_once_per_reason() {
        let mut seen = Seen::default();
        say_refusal(&mut seen, "r:a", "dirty", "x");
        assert_eq!(seen.said, Some("dirty"));
        say_refusal(&mut seen, "r:a", "dirty", "x");
        assert_eq!(seen.said, Some("dirty"));
        say_refusal(&mut seen, "r:a", "busy", "y");
        assert_eq!(seen.said, Some("busy"));
    }
}
