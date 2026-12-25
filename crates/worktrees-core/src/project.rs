//! A Project = one opened git repo. Discovery + the read path (`ls`, `ls --json`)
//! ported 1:1 from the bash `cmd_ls`/`emit_*`. git/tmux are shelled out so the
//! stale-dir trap and output match exactly.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::config::{legacy_prefix_from, resolve_prefix_from};
use crate::error::{Result, WtError};
use crate::model::{LsJson, Place, PlaceRef, Stray, TmuxSession, SCHEMA_VERSION};
use crate::projcfg;
use crate::render::{self, Row};
use crate::sysclock::{now_epoch, SysClock};
use crate::{git, tmux};

#[derive(Clone)]
pub struct Project {
    pub main_root: String,
    pub git_common: String,
    pub wt_root: String,
    pub prefix: String,
    clock: SysClock,
}

/// What one `git status --porcelain=v2 --branch` tells us — see `status_v2`.
struct StatusV2 {
    /// None when detached OR unborn (matches the old `rev-parse` behaviour).
    branch: Option<String>,
    detached: bool,
    dirty_files: u32,
    upstream: Option<String>,
}

fn canon(p: PathBuf) -> Option<String> {
    std::fs::canonicalize(p).ok().map(|c| c.to_string_lossy().into_owned())
}

fn basename(p: &str) -> String {
    Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string())
}

/// Recency sort key for a place: last-commit epoch, else creation epoch — the
/// same key the human `ls` used, read from the epochs already inside the Place.
fn recency_key(p: &Place) -> i64 {
    match p.last_commit_epoch {
        Some(c) if c > 0 => c,
        _ => p.created_epoch.unwrap_or(0),
    }
}

impl Project {
    /// git guards + roots + prefix, from `cwd`. Mirrors the top-of-script setup.
    pub fn discover(cwd: &Path) -> Result<Project> {
        if !git::have_git() {
            return Err(WtError::new("git not found"));
        }
        if !git::git_ok(&cwd.to_string_lossy(), &["rev-parse", "--is-inside-work-tree"]) {
            return Err(WtError::new("Not inside a git repository."));
        }
        let cwd_s = cwd.to_string_lossy().into_owned();
        let raw = git::git_out(&cwd_s, &["rev-parse", "--git-common-dir"])
            .ok_or_else(|| WtError::new("cannot resolve --git-common-dir"))?;
        let abs = {
            let p = PathBuf::from(&raw);
            if p.is_absolute() { p } else { cwd.join(p) }
        };
        let git_common = canon(abs).ok_or_else(|| WtError::new("cannot canonicalize git dir"))?;
        let main_root = canon(PathBuf::from(&git_common).join(".."))
            .ok_or_else(|| WtError::new("cannot resolve main checkout"))?;
        let wt_root = format!("{main_root}/.worktrees");
        let (prefix, legacy) = resolve_prefix(&main_root);
        let p = Project { main_root, git_common, wt_root, prefix, clock: SysClock::detect() };
        if let Some(old) = legacy {
            p.rename_legacy_sessions(&old);
        }
        Ok(p)
    }

    /// A `Project` for tests that need one only to pass it along — the paths
    /// are derived, nothing on disk is touched. `clock` is private, so a
    /// struct literal is not available outside this module and `discover`
    /// wants a real repository.
    #[cfg(test)]
    pub(crate) fn for_test(main_root: &str) -> Project {
        Project {
            main_root: main_root.to_string(),
            git_common: format!("{main_root}/.git"),
            wt_root: format!("{main_root}/.worktrees"),
            prefix: crate::config::sanitize_prefix(
                Path::new(main_root).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default().as_str(),
            ),
            clock: SysClock::detect(),
        }
    }

    pub fn session_name(&self, slug: &str) -> String {
        session_name_under(&self.prefix, slug)
    }

    /// The tmux session actually LIVING in place `slug` (directory `dir`),
    /// whatever it is named, per the snapshot `panes`: the canonical name when
    /// it exists and is not `PaneList::elsewhere` (another repo's session of
    /// the same name), else any session with a pane cwd'd there (`PaneList::
    /// session_in`, preferring the AI pane `ai_word` names).
    ///
    /// THE rule, and the only copy: `ops::live_session` (`close`, `rm`,
    /// `doctor`), the snapshot (`place_json`) and serve's agent rows all call
    /// it, so a session the nav shows as a place's is the session `close`
    /// kills and the one `agent_turns` reads. The rows once looked up the
    /// canonical name alone, and a project whose folder was renamed (its
    /// prefix with it) showed a live Claude in the nav while every row
    /// answered "no agent is running in this place".
    ///
    /// `(main)` excludes `.worktrees/`: worktree dirs nest under the main
    /// root, so without it main would adopt (and `close`/`rm` would kill) a
    /// worktree's session.
    pub fn live_session_in(&self, slug: &str, dir: &str, panes: &tmux::PaneList, ai_word: &str) -> Option<String> {
        let canonical = self.session_name(slug);
        let exclude = self.place_exclude(slug);
        if panes.has_session(&canonical) && !panes.elsewhere(&canonical, dir, exclude) {
            return Some(canonical);
        }
        panes.session_in(dir, ai_word, exclude)
    }

    /// What lies under `(main)` and is not it: `.worktrees/`, whose places nest
    /// in the main root. Nothing for any other place.
    pub fn place_exclude(&self, slug: &str) -> Option<&str> {
        (slug == "(main)").then_some(self.wt_root.as_str())
    }

    /// `panes` without another repo's sessions that carry this place's names
    /// (`PaneList::for_place`): what any lookup by canonical or sidecar name
    /// for `slug` must read.
    pub fn place_panes<'a>(&self, slug: &str, panes: &'a tmux::PaneList) -> std::borrow::Cow<'a, tmux::PaneList> {
        panes.for_place(&self.session_name(slug), &self.place_dir(slug), self.place_exclude(slug))
    }

    /// The live session named exactly `name`, when it is this place's.
    pub fn owns_session(&self, slug: &str, name: &str, panes: &tmux::PaneList) -> bool {
        panes.has_session(name) && !panes.elsewhere(name, &self.place_dir(slug), self.place_exclude(slug))
    }

    /// Gap 8's other half: a session an older binary named under `legacy`, the
    /// prefix the rule before gap 8 made (`config::legacy_prefix_from`), is
    /// renamed to the name the current prefix renders, once per process per
    /// repo, the first time the repo is discovered. Only a prefix the change
    /// touched gets here (it began with `-`, or with a character the
    /// allow-list maps to one, as `.dotfiles` does), so every other repo pays
    /// nothing, not even the `list-sessions`.
    ///
    /// Only this repo's EXACT names move (`legacy_renames`): the slugs are the
    /// directories under `.worktrees/` plus `(main)`, the same set
    /// `place_index` lists, read without a git call.
    ///
    /// Renamed rather than left to adoption by pane cwd (`ops::live_session`),
    /// which would find the place's own session but not its provider sidecars:
    /// codex, pi and kimi activity look those up by the CANONICAL name. A pane
    /// attached to the session stays attached (tmux attaches the session, not
    /// the name), and a claude in it keeps the `--name` it was launched with,
    /// which is what claude's messaging addresses and what `place_status`
    /// reports.
    ///
    /// Once per process because the app's poll discovers every project every
    /// few seconds. A session an older binary still running makes AFTER the
    /// sweep is adopted by pane cwd, and swept by the next process that
    /// discovers the repo.
    fn rename_legacy_sessions(&self, legacy: &str) {
        static SWEPT: std::sync::Mutex<std::collections::BTreeSet<String>> =
            std::sync::Mutex::new(std::collections::BTreeSet::new());
        if !SWEPT.lock().map(|mut s| s.insert(self.main_root.clone())).unwrap_or(false) {
            return;
        }
        let Some(panes) = tmux::PaneList::fetch_unnamed() else { return };
        let live = panes.session_list();
        let head = format!("{legacy}-");
        if !live.iter().any(|s| s.starts_with(&head)) {
            return;
        }
        let slugs: Vec<String> = std::iter::once("(main)".to_string())
            .chain(self.worktree_dirs().iter().map(|d| basename(d)))
            .collect();
        for (old, new) in legacy_renames(legacy, &self.prefix, &slugs, &live) {
            // Another repo's session can carry the old name too.
            let theirs = slugs
                .iter()
                .find(|s| old.strip_prefix(&session_name_under(legacy, s)).is_some_and(|r| r.is_empty() || r.starts_with('~')))
                .is_some_and(|s| panes.elsewhere(&old, &self.place_dir(s), self.place_exclude(s)));
            if !theirs {
                tmux::rename_session(&old, &new);
            }
        }
    }

    /// The claude config dir in effect for THIS repo — the bound profile's, or
    /// `~/.claude`. Every probe of claude's on-disk state goes through here;
    /// see `profile::claude_config_dir_for_repo` for why that matters.
    pub fn claude_config_root(&self) -> PathBuf {
        crate::profile::claude_config_dir_for_repo(&self.main_root)
    }

    /// True if `dir` already has a Claude Code conversation under this repo's
    /// effective config root — the app's auto-resume test.
    pub fn claude_session_present(&self, dir: &str) -> bool {
        claude_session_present_in(&self.claude_config_root(), dir)
    }

    /// Every worktree git registers for this repo, as `git worktree list
    /// --porcelain` reports it: `(path, branch)`, branch `None` when detached
    /// (or bare). ONE spawn; `registrations` and `stray_worktrees` are both
    /// views of it, and `ls()` takes both from a single call.
    fn worktree_list(&self) -> Vec<(String, Option<String>)> {
        git::git_out(&self.main_root, &["worktree", "list", "--porcelain"])
            .map(|s| parse_worktree_list(&s))
            .unwrap_or_default()
    }

    fn registrations(&self) -> HashSet<String> {
        self.worktree_list().into_iter().map(|(p, _)| p).collect()
    }

    /// Registered worktrees this tool cannot see — see `model::Stray`.
    pub fn stray_worktrees(&self) -> Vec<Stray> {
        strays_from(&self.worktree_list(), &self.main_root, &self.wt_root)
    }

    /// Every place as `(slug, path)`: `(main)` first, then each directory of
    /// `.worktrees/` — `place_index`'s places without its `git worktree list`,
    /// for a caller that only needs to know where agents can run.
    pub fn place_dirs(&self) -> Vec<(String, String)> {
        std::iter::once(("(main)".to_string(), self.main_root.clone()))
            .chain(self.worktree_dirs().into_iter().map(|d| (basename(&d), d)))
            .collect()
    }

    /// Sorted (glob-order) worktree subdirs of `.worktrees/`.
    pub fn worktree_dirs(&self) -> Vec<String> {
        let mut dirs: Vec<String> = match std::fs::read_dir(&self.wt_root) {
            Ok(rd) => rd
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| format!("{}/{}", self.wt_root, e.file_name().to_string_lossy()))
                .collect(),
            Err(_) => Vec::new(),
        };
        dirs.sort();
        dirs
    }

    fn branch_raw(&self, dir: &str) -> String {
        git::git_out(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default()
    }
    fn dirty(&self, dir: &str) -> bool {
        git::git_out(dir, &["status", "--porcelain"]).map(|s| !s.is_empty()).unwrap_or(false)
    }
    fn commit_epoch(&self, dir: &str) -> i64 {
        git::git_out(dir, &["log", "-1", "--format=%ct"]).and_then(|s| s.parse().ok()).unwrap_or(0)
    }
    /// Branch, dirty count and upstream from ONE `git status --porcelain=v2
    /// --branch`, replacing three spawns every place paid every poll:
    /// `rev-parse --abbrev-ref HEAD`, `status --porcelain`, `rev-parse @{u}`.
    ///
    /// Semantics are pinned to what those three returned, ugly corners included:
    ///
    /// * **unborn HEAD** — `rev-parse --abbrev-ref HEAD` FAILS on a repo with no
    ///   commits, so the old code saw empty and called it detached. v2 helpfully
    ///   reports the branch-to-be via `# branch.head`; we deliberately throw that
    ///   away (keyed off `# branch.oid (initial)`) so the answer doesn't change.
    ///   `init_repo`/`create_initial_commit` make this a state the app really sees.
    /// * **detached** — v2 says `# branch.head (detached)`, the old call said
    ///   `HEAD`. Both mean "not a branch name".
    /// * **upstream** — subtler than it looks, and caught by diffing `ls --json`
    ///   against v0.9.0. `rev-parse @{u}` reports only an upstream that RESOLVES;
    ///   v2's `# branch.upstream` reports the CONFIGURED one even when its
    ///   remote-tracking ref is gone (branch deleted on origin, never fetched),
    ///   which silently turned `null` into `origin/<branch>` for such a place.
    ///   `# branch.ab` is the free discriminator: git emits it only when the
    ///   upstream resolves well enough to count ahead/behind. Gate on it and the
    ///   old answer is preserved without paying for the extra spawn.
    ///   ONE known divergence, accepted: on an UNBORN HEAD whose upstream does
    ///   resolve (`git init` + a fetched `origin/main`), git omits `branch.ab`
    ///   because the branch is initial, not because the upstream is bad — so
    ///   this reports None where `rev-parse @{u}` reported the ref. Widening the
    ///   gate to `has_ab || unborn` only trades it for the opposite error on an
    ///   unborn branch with an unresolvable upstream, which is the commoner
    ///   state. `Place::upstream` has no consumer today (it is `ls --json`/MCP
    ///   surface, "informational" per the note below), so neither corner is
    ///   worth code — but it is worth writing down.
    /// * **not a repo / git failed** — empty output → detached, clean, no upstream,
    ///   exactly as the three separate failures produced.
    ///
    /// Dirty count is the non-header lines (`1`/`2`/`u`/`?`) — the same set v1
    /// listed one per line, with the same untracked defaults, so counts match.
    fn status_v2(&self, dir: &str) -> StatusV2 {
        let text = git::git_out(dir, &["status", "--porcelain=v2", "--branch"]).unwrap_or_default();
        let (mut head, mut oid, mut upstream) = (String::new(), String::new(), None);
        let (mut has_ab, mut dirty_files) = (false, 0u32);
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("# branch.head ") {
                head = rest.to_string();
            } else if let Some(rest) = line.strip_prefix("# branch.oid ") {
                oid = rest.to_string();
            } else if let Some(rest) = line.strip_prefix("# branch.upstream ") {
                upstream = Some(rest.to_string());
            } else if line.starts_with("# branch.ab ") {
                has_ab = true;
            } else if !line.is_empty() && !line.starts_with('#') {
                dirty_files += 1;
            }
        }
        let detached = oid == "(initial)" || head.is_empty() || head == "(detached)";
        StatusV2 {
            branch: if detached { None } else { Some(head) },
            detached,
            dirty_files,
            // no branch.ab ⇒ the upstream does not resolve ⇒ what `rev-parse @{u}` called None
            upstream: upstream.filter(|s| !s.is_empty() && has_ab),
        }
    }

    /// Epoch AND subject of the last commit in ONE `git log`. `place_json` wants
    /// both and used to spawn git twice for them; a snapshot pays this per place,
    /// every poll. Tab-joined because a subject can contain anything but a
    /// newline — `splitn(2)` keeps a subject that itself contains tabs intact.
    fn last_commit(&self, dir: &str) -> (i64, Option<String>) {
        let Some(line) = git::git_out(dir, &["log", "-1", "--format=%ct%x09%s"]) else {
            return (0, None);
        };
        let mut it = line.splitn(2, '\t');
        let epoch = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let subj = it.next().filter(|s| !s.is_empty()).map(|s| s.to_string());
        (epoch, subj)
    }

    // ── human `ls` ──────────────────────────────────────────────────────────
    pub fn ls_human(&self) -> String {
        if !Path::new(&self.wt_root).is_dir() {
            return render::info_line("No worktrees (.worktrees/ is empty).");
        }
        let dirs = self.worktree_dirs();
        if dirs.is_empty() {
            return render::info_line("No worktrees (.worktrees/ is empty).");
        }
        let now = now_epoch();
        let reg = self.registrations();
        let panes = tmux::PaneList::fetch_unnamed().unwrap_or_default();
        let ai_word = adopt_ai_word();
        let mut rows = Vec::new();
        for d in &dirs {
            let slug = basename(d);
            let bepoch = self.clock.stat_birth(d);
            let created = self.clock.fmt_date(bepoch);
            if !reg.contains(d) {
                rows.push(Row {
                    slug: slug.clone(),
                    btext: format!("(rm {slug})"),
                    bcol: render::YELLOW,
                    created,
                    age: "-".to_string(),
                    tmux_cell: "○".to_string(),
                    git_cell: format!("{}stale{}", render::YELLOW, render::NC),
                    key: bepoch,
                });
            } else {
                let raw = self.branch_raw(d);
                let mut branch = if raw == "HEAD" { "(detached)".to_string() } else { raw };
                if branch.is_empty() {
                    branch = "?".to_string();
                }
                let cepoch = self.commit_epoch(d);
                let age = if cepoch > 0 { self.clock.ago(cepoch, now) } else { "-".to_string() };
                let bcol = if branch.replace('/', "-") != slug { render::CYAN } else { "" };
                let tmux_cell = if self.place_session(&slug, d, Some(&panes), &ai_word).1 {
                    format!("{}●{}", render::GREEN, render::NC)
                } else {
                    "○".to_string()
                };
                let git_cell = if self.dirty(d) {
                    format!("{}dirty{}", render::YELLOW, render::NC)
                } else {
                    "clean".to_string()
                };
                let key = if cepoch > 0 { cepoch } else { bepoch };
                rows.push(Row { slug, btext: branch, bcol, created, age, tmux_cell, git_cell, key });
            }
        }
        render::table(rows)
    }

    // ── `ls --json` (live-only: declared=null, lifecycle active|closed) ──────
    /// Typed snapshot — the app consumes this directly (core-as-lib); the CLI
    /// serializes it via `ls_json`.
    pub fn ls(&self) -> LsJson {
        let list = self.worktree_list();
        let reg: HashSet<String> = list.iter().map(|(p, _)| p.clone()).collect();
        let strays = strays_from(&list, &self.main_root, &self.wt_root);
        // Prefetch the live tmux panes ONCE per snapshot (one `list-panes -a`),
        // so place_json can detect an ADOPTED (foreign-named) session per place
        // without shelling out per place — the app polls this every ~3s.
        let panes = tmux::PaneList::fetch();
        let ai_word = adopt_ai_word();
        // Which claude config dir this repo's places actually use — `~/.claude`,
        // or the bound profile's dir. Resolved once per snapshot alongside
        // `ai_word` (it reads profiles.json) rather than per place.
        let claude_root = self.claude_config_root();
        // Resolved once per snapshot, not per place — it's a couple of git
        // ref lookups and every place divergence-checks against the same ref.
        let base_ref = self.base_ref();
        // Build every place's snapshot in parallel — each place shells out to git
        // (status/divergence/log), and summed serially this froze the app on big
        // repos. Main first, then worktrees; recency-sort the worktrees afterwards
        // from the epochs already inside each Place (no second git pass for the key).
        let tasks: Vec<(String, bool)> = std::iter::once((self.main_root.clone(), true))
            .chain(self.worktree_dirs().into_iter().map(|d| (d, false)))
            .collect();
        let mut computed = self.place_json_par(&tasks, &reg, panes.as_ref(), &ai_word, &base_ref, &claude_root);
        let main = computed.remove(0);
        computed.sort_by(|a, b| recency_key(b).cmp(&recency_key(a))); // stable desc, glob-order ties
        let mut places = Vec::with_capacity(computed.len() + 1);
        places.push(main);
        places.extend(computed);
        self.add_lineage(&mut places, panes.as_ref());
        LsJson {
            schema_version: SCHEMA_VERSION,
            repo: self.main_root.clone(),
            prefix: self.prefix.clone(),
            places_file: format!("{}/.worktrees.places.json", self.main_root),
            places,
            strays,
        }
    }

    /// `lineage` on every row (lane-children §2, §6). One store read; an
    /// agent's liveness is asked only for places on someone's report chain,
    /// through `place_status`'s own reader (`activity::place_answer`), so a
    /// repo whose places record no lineage pays nothing here.
    fn add_lineage(&self, places: &mut [Place], panes: Option<&tmux::PaneList>) {
        let store = crate::store::read_lenient(&self.main_root);
        let paths: HashMap<String, String> = places.iter().map(|p| (p.slug.clone(), p.path.clone())).collect();
        let index = crate::lineage::Index::new(places.iter().map(|p| (p.slug.as_str(), p.created_epoch)), &store.places);
        let probes = std::cell::OnceCell::new();
        let live = |slug: &str| -> bool {
            if crate::workspacechats::Address::claims(slug) {
                let probes = probes.get_or_init(|| crate::agent::live_probes_in(panes));
                return crate::workspacechats::takes_reports(&self.main_root, slug, probes);
            }
            if crate::ideainbox::IdeaAddress::claims(slug) {
                let probes = probes.get_or_init(|| crate::agent::live_probes_in(panes));
                return crate::ideainbox::takes_reports(&self.main_root, slug, probes);
            }
            if crate::clientinbox::ClientAddress::claims(slug) {
                return crate::clientinbox::takes_reports(&self.main_root, slug);
            }
            let Some(path) = paths.get(slug) else { return false };
            let probes = probes.get_or_init(|| crate::agent::live_probes_in(panes));
            self.agent_running(slug, path, probes, panes)
        };
        let mut all = index.resolve_all(&live);
        for p in places.iter_mut() {
            p.lineage = all.remove(&p.slug);
        }
    }

    /// Whether an agent runs in a place, by `place_status`'s reader: its
    /// answer is busy, waiting or idle (`lineage::counts_as_live`).
    pub fn agent_running(&self, slug: &str, path: &str, probes: &[crate::agent::ClaudeProbe], panes: Option<&tmux::PaneList>) -> bool {
        let scan = crate::harness::Scan { probes, panes };
        let readings = crate::harness::place_activities(self, slug, path, &scan);
        let here = panes.map(|p| self.place_panes(slug, p));
        let answer = crate::activity::place_answer(readings.into_iter().map(|(_, x)| x), here.as_deref(), &self.session_name(slug));
        crate::lineage::counts_as_live(answer.state)
    }

    pub fn ls_json(&self) -> String {
        // serde_json compact = same shape/order as the bash emitter; add the
        // trailing newline the bash `printf ']}\n'` produced.
        format!("{}\n", serde_json::to_string(&self.ls()).unwrap_or_default())
    }

    /// The place's tmux session and whether it is up: what `ls --json`'s
    /// `tmux_session` and the table's TMUX column both say. Up means a
    /// session EXISTS for the place (it is open), not that an agent runs in
    /// it (`agent_sessions.*.up` answers that).
    ///
    /// Canonical name first, else any session with a pane cwd'd in this dir
    /// — the SAME session `open` reuses (`live_session_in`, the one rule).
    /// Without the adoption an adopted (foreign-named) session read as
    /// "down", the app never mounted its terminal, and Enter looked dead.
    ///
    /// Answered from the prefetched pane list — zero per-place tmux
    /// shell-outs. The canonical check used `session_exists`, which is its
    /// own `list-sessions`, so an N-place snapshot paid N of them every
    /// poll. `has_session` is exact-match over the same snapshot and every
    /// live session has at least one pane, so `list-panes -a` names them all.
    ///
    /// Else a provider's `~agent~<id>` sidecar, the only session a kimi or
    /// Codex lane may have: the table once asked for the canonical name
    /// alone and drew such a lane `○` while `--json` called it up.
    pub fn place_session(&self, slug: &str, dir: &str, panes: Option<&tmux::PaneList>, ai_word: &str) -> (String, bool) {
        let canonical = self.session_name(slug);
        let panes = panes.map(|pl| pl.for_place(&canonical, dir, self.place_exclude(slug)));
        let panes = panes.as_deref();
        if let Some(live) = panes.and_then(|pl| self.live_session_in(slug, dir, pl, ai_word)) {
            return (live, true);
        }
        let sidecar = crate::provider::PROVIDERS.iter().map(|p| p.sidecar_name(&canonical))
            .find(|name| panes.is_some_and(|pl| pl.has_session(name)));
        match sidecar {
            Some(sidecar) => (sidecar, true),
            None => (canonical, false),
        }
    }

    fn place_json(&self, dir: &str, is_main: bool, reg: &HashSet<String>, panes: Option<&tmux::PaneList>, ai_word: &str, base_ref: &str, claude_root: &Path) -> Place {
        let slug = if is_main { "(main)".to_string() } else { basename(dir) };
        let (session, tmux_up) = self.place_session(&slug, dir, panes, ai_word);
        let cdir = claude_dir_in(claude_root, dir);
        let cpresent = claude_has_session(&cdir);
        let bepoch = self.clock.stat_birth(dir);
        let created = self.clock.fmt_date(bepoch);
        let life = if tmux_up { "active" } else { "closed" }.to_string();

        let base = Place {
            schema_version: SCHEMA_VERSION,
            slug,
            path: dir.to_string(),
            is_main,
            registered: true,
            branch: None,
            detached: None,
            dirty: None,
            dirty_files: None,
            ahead: None,
            behind: None,
            upstream: None,
            created: Some(created),
            created_epoch: Some(bepoch),
            last_commit_epoch: None,
            last_commit_subject: None,
            tmux_session: TmuxSession { name: session, up: tmux_up },
            claude_session_present: cpresent,
            claude_session_dir: Some(cdir),
            install_cmd: None,
            stack: None,
            declared: None,
            lifecycle_effective: life,
            lineage: None,
        };

        if !is_main && !reg.contains(dir) {
            return Place { registered: false, ..base };
        }

        let StatusV2 { branch, detached, dirty_files, upstream } = self.status_v2(dir);
        let dirty = dirty_files > 0;
        // Divergence vs the repo's BASE branch, not @{u}. Work flows through
        // worktrees toward main, and that's the question ↑↓ answers on sight:
        // "how far from main". Upstream told a different story — a branch that
        // just merged origin/main in showed ↑hundreds (the merged commits are
        // unpushed) exactly when the user had brought it in sync. It also lit
        // no arrows at all on branches with no upstream, which is most local
        // branches. (main) degenerates to the classic pull counter, since its
        // base ref IS origin/main. The `upstream` field stays informational.
        let (behind, ahead) = match git::git_out(dir, &["rev-list", "--left-right", "--count", &format!("{base_ref}...HEAD")]) {
            Some(ab) if !ab.is_empty() => {
                let mut it = ab.split_whitespace();
                (it.next().and_then(|x| x.parse().ok()), it.next().and_then(|x| x.parse().ok()))
            }
            _ => (None, None),
        };
        let (cepoch, csubj) = self.last_commit(dir);
        let install = detect_install_cmd(dir);

        Place {
            branch,
            detached: Some(detached),
            dirty: Some(dirty),
            dirty_files: Some(dirty_files),
            ahead,
            behind,
            upstream,
            last_commit_epoch: if cepoch > 0 { Some(cepoch) } else { None },
            last_commit_subject: csubj,
            install_cmd: install,
            ..base
        }
    }

    /// Compute many places with bounded fan-out. Each place shells out to git
    /// (status / divergence / last-commit); running them concurrently turns a
    /// sum-of-latencies into ~max. `LANES` caps concurrent git processes so a repo
    /// with many worktrees can't thrash. Order is preserved (caller keeps main first).
    fn place_json_par(&self, tasks: &[(String, bool)], reg: &HashSet<String>, panes: Option<&tmux::PaneList>, ai_word: &str, base_ref: &str, claude_root: &Path) -> Vec<Place> {
        const LANES: usize = 16;
        let mut out = Vec::with_capacity(tasks.len());
        for chunk in tasks.chunks(LANES) {
            std::thread::scope(|s| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|(dir, is_main)| {
                        let is_main = *is_main;
                        s.spawn(move || self.place_json(dir, is_main, reg, panes, ai_word, base_ref, claude_root))
                    })
                    .collect();
                for h in handles {
                    out.push(h.join().unwrap());
                }
            });
        }
        out
    }

    /// Every place's slug and birth epoch — what `lineage`'s rules need to
    /// know about places, for one `git worktree list` and a stat per place,
    /// no per-place git. `ls` has these already; a removal or a report that
    /// has no snapshot reads them here.
    pub fn place_births(&self) -> Vec<(String, Option<i64>)> {
        self.births_of(&self.place_index())
    }

    /// [`Self::place_births`] for a `place_index` already in hand.
    pub fn births_of(&self, places: &[PlaceRef]) -> Vec<(String, Option<i64>)> {
        places.iter().map(|r| (r.slug.clone(), Some(self.clock.stat_birth(&r.path)))).collect()
    }

    /// The place `here` lies in — the deepest, since places nest under the
    /// main checkout. `.worktrees/` itself is the container, not a place.
    pub fn place_containing(&self, here: &Path) -> std::result::Result<PlaceRef, String> {
        let here = std::fs::canonicalize(here).unwrap_or_else(|_| here.to_path_buf());
        let found = self.place_index().into_iter().filter(|p| here.starts_with(&p.path)).max_by_key(|p| p.path.len());
        match found {
            Some(p) if p.is_main && here.starts_with(self.wt_root_dir()) => {
                Err(format!("{} is not inside any place of this project", here.display()))
            }
            Some(p) => Ok(p),
            None => Err(format!("{} is not inside any place of this project", here.display())),
        }
    }

    /// Every place, named and located, for ONE `git worktree list --porcelain`
    /// plus one `read_dir` — no per-place git, no tmux, no session probing.
    ///
    /// The ordering is `ls`'s minus the recency sort: main first, then
    /// `.worktrees/` in glob order. Callers that derive a stable identifier per
    /// place (the MCP resource uris) depend on that being deterministic, so it
    /// must not become recency-sorted the way `ls` is.
    pub fn place_index(&self) -> Vec<PlaceRef> {
        let branches: HashMap<String, Option<String>> = self.worktree_list().into_iter().collect();
        std::iter::once((self.main_root.clone(), true))
            .chain(self.worktree_dirs().into_iter().map(|d| (d, false)))
            .map(|(path, is_main)| PlaceRef {
                slug: if is_main { "(main)".to_string() } else { basename(&path) },
                branch: branches.get(&path).cloned().flatten(),
                registered: branches.contains_key(&path),
                is_main,
                path,
            })
            .collect()
    }

    /// The full `Place` snapshot for ONE place, without paying for the others.
    ///
    /// `ls` computes every place because it is asked for every place. A caller
    /// that wants one — an MCP resource read, where the client fans several
    /// mentions out concurrently — would otherwise trigger a whole fan-out per
    /// mention. The per-snapshot prefetches (tmux panes, the AI word, the base
    /// ref, the claude config root) are the same ones `ls` makes; what is saved
    /// is the per-place git work for every OTHER place.
    ///
    /// Takes a `PlaceRef` rather than a slug so the caller's existing
    /// `place_index()` is not repeated as a second `git worktree list`.
    pub fn place_one(&self, p: &PlaceRef) -> Place {
        // `place_json` only ever asks `reg.contains(dir)`, so the registered set
        // for a single place is exactly that one answer.
        let mut reg = HashSet::new();
        if p.registered {
            reg.insert(p.path.clone());
        }
        self.place_json(
            &p.path,
            p.is_main,
            &reg,
            tmux::PaneList::fetch().as_ref(),
            &adopt_ai_word(),
            &self.base_ref(),
            &self.claude_config_root(),
        )
    }

    /// Physical dir for a place slug; `(main)` → the main checkout.
    pub fn place_dir(&self, slug: &str) -> String {
        if slug == "(main)" {
            self.main_root.clone()
        } else {
            format!("{}/{}", self.wt_root, slug)
        }
    }
}

// ── helpers used by the write ops (Increment 2) ──────────────────────────────
impl Project {
    pub fn is_registered(&self, dir: &str) -> bool {
        self.registrations().contains(dir)
    }

    /// Whether the worktree at `dir` is registered with no branch checked out.
    /// Read from the registration, which a place with a broken `.git` file
    /// still has.
    pub fn is_detached(&self, dir: &str) -> bool {
        self.worktree_list().iter().any(|(p, b)| p == dir && b.is_none())
    }

    /// Branch names a place could switch to: every local head, plus every
    /// `origin/*` that has no local counterpart (switching to one of those makes
    /// git track it — see `do_switch`). Sorted, deduped, remotes stripped of the
    /// `origin/` prefix because that is the name `switch` takes.
    ///
    /// A branch already checked out in another worktree is still listed: git
    /// refuses the switch with its own, better message, and hiding the name
    /// would just look like the branch doesn't exist.
    pub fn branch_names(&self) -> Vec<String> {
        let local = git::git_out(
            &self.main_root,
            &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
        )
        .unwrap_or_default();
        let mut names: Vec<String> = local.lines().filter(|l| !l.is_empty()).map(String::from).collect();
        let seen: std::collections::HashSet<String> = names.iter().cloned().collect();

        let remote = git::git_out(
            &self.main_root,
            &["for-each-ref", "--format=%(refname:short)", "refs/remotes/origin"],
        )
        .unwrap_or_default();
        for line in remote.lines() {
            // `origin/HEAD` is a symref to the default branch, not a branch
            let Some(short) = line.strip_prefix("origin/") else { continue };
            if short.is_empty() || short == "HEAD" || seen.contains(short) {
                continue;
            }
            names.push(short.to_string());
        }
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Dir of the `.worktrees/` worktree currently ON `refs/heads/<branch>`.
    pub fn wt_for_branch(&self, branch: &str) -> Option<String> {
        let out = git::git_out(&self.main_root, &["worktree", "list", "--porcelain"])?;
        let target = format!("refs/heads/{branch}");
        let root = format!("{}/", self.wt_root);
        let mut wt = String::new();
        for line in out.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                wt = p.to_string();
            } else if let Some(b) = line.strip_prefix("branch ") {
                if b == target && wt.starts_with(&root) {
                    return Some(wt);
                }
            }
        }
        None
    }

    /// The FINAL slug `cmd_new` will land a new place on — the single source of
    /// truth for the app, which otherwise re-derives it and guesses wrong.
    /// Mirrors `cmd_new`: `slugify(name || strip_origin(branch))`, but when no
    /// explicit `name` is given and the branch already lives in another worktree,
    /// `cmd_new` REUSES that holder's slug (only if its dir doesn't already exist
    /// under the derived slug). Same conditions as `cmd_new` so they can't diverge.
    pub fn resolve_new_slug(&self, branch: &str, name: Option<&str>) -> String {
        let strip_origin = |s: &str| s.strip_prefix("origin/").unwrap_or(s).to_string();
        let slugify = |s: &str| s.replace('/', "-");
        let branch = strip_origin(branch);
        let mut slug = slugify(name.unwrap_or(&branch));
        let wt = format!("{}/{}", self.wt_root, slug);
        if !Path::new(&wt).exists() && name.is_none() {
            if let Some(holder) = self.wt_for_branch(&branch) {
                slug = basename(&holder);
            }
        }
        slug
    }

    /// Default base for a NEW branch: main, else master, else current HEAD.
    pub fn default_base(&self) -> String {
        for cand in ["main", "master"] {
            if git::git_ok(&self.main_root, &["show-ref", "--verify", "-q", &format!("refs/heads/{cand}")])
                || git::git_ok(&self.main_root, &["show-ref", "--verify", "-q", &format!("refs/remotes/origin/{cand}")])
            {
                return cand.to_string();
            }
        }
        git::git_out(&self.main_root, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_else(|| "main".into())
    }

    /// The ref every place's ↑↓ divergence is measured against: the remote's
    /// view of the default base when a fetch has brought one (origin/main moves
    /// on fetch — exactly what "am I behind?" should track), else the local
    /// base branch (no-remote repos).
    pub fn base_ref(&self) -> String {
        let base = self.default_base();
        if git::git_ok(&self.main_root, &["show-ref", "--verify", "-q", &format!("refs/remotes/origin/{base}")]) {
            format!("origin/{base}")
        } else {
            base
        }
    }

    /// Branch of worktree `dir`; `(detached)` on a detached HEAD.
    pub fn wt_branch(&self, dir: &str) -> String {
        let b = git::git_out(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
        if b == "HEAD" { "(detached)".to_string() } else { b }
    }

    pub fn wt_dirty(&self, dir: &str) -> String {
        git::git_out(dir, &["status", "--porcelain"]).unwrap_or_default()
    }

    /// Exclude `.worktrees/`, the app sidecar, and the per-worktree port file in
    /// THIS repo (all local, all untracked).
    ///
    /// ⚠ `.worktree.env` is not optional polish (§8). It is untracked, so
    /// `git status --porcelain` reports it `??`, so `wt_dirty` is true forever,
    /// so `switch` (ops.rs:96-102) AND `rm` (ops.rs:642-647) refuse without
    /// `--force` — and the GUI never passes `--force` to switch, which would
    /// leave the app stuck with no remedy. `info/exclude` lives in the git COMMON
    /// dir, so one line here covers every worktree.
    pub fn ensure_excluded(&self) {
        let excl = format!("{}/info/exclude", self.git_common);
        if !Path::new(&excl).exists() {
            let _ = std::fs::File::create(&excl);
        }
        for p in [".worktrees/", ".worktrees.places.json", ".worktree.env"] {
            if git::git_ok(&self.main_root, &["check-ignore", "-q", p]) {
                continue;
            }
            let existing = std::fs::read_to_string(&excl).unwrap_or_default();
            if existing.lines().any(|l| l == p) {
                continue;
            }
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&excl) {
                use std::io::Write;
                let _ = writeln!(f, "{p}");
            }
        }
        // The chat's images (`feat/chat-images`): an agent saves a picture under
        // `.worktrees-attachments/` on the skill's word, before any upload has
        // made the folder or its exclusion, and `git add -A` must not take it.
        let _ = crate::attach::ensure_excluded(Path::new(&self.git_common));
    }

    pub fn wt_root_dir(&self) -> &str {
        &self.wt_root
    }
}

/// Live prefix resolution — the impure half of `config::resolve_prefix_from`,
/// which owns the order and the sanitization. Second: the prefix an older
/// binary made of the same inputs, when gap 8 changed it
/// (`config::legacy_prefix_from`).
pub(crate) fn resolve_prefix(main_root: &str) -> (String, Option<String>) {
    let env = std::env::var("WORKTREES_PREFIX").ok();
    let file = prefix_file(main_root);
    let project = projcfg::project_prefix(Path::new(main_root));
    // `user_cfg`, not the raw `cfg_get`: `~/.config/worktrees/config.toml` is a
    // tier of the user rung too, and reading only the legacy kv file here was
    // why `prefix` in `config.toml` silently did nothing.
    let cfg = crate::config::user_cfg("prefix");
    let fallback = basename(main_root);
    let (e, f, p, c) = (env.as_deref(), file.as_deref(), project.as_deref(), cfg.as_deref());
    (resolve_prefix_from(e, f, p, c, &fallback), legacy_prefix_from(e, f, p, c, &fallback))
}

/// A place's session name under `prefix`: `<prefix>-<slug>`, `.` → `-`.
pub(crate) fn session_name_under(prefix: &str, slug: &str) -> String {
    format!("{prefix}-{slug}").replace('.', "-")
}

/// Which of the `live` sessions to rename, as `(old, new)`. PURE.
///
/// A session moves only if its name is EXACTLY one this repo would have made
/// under `legacy`: a place's session `<legacy>-<slug>` for one of `slugs`, or
/// that name with a provider sidecar suffix (`~agent~<id>`, for a provider this
/// build knows) or a dock-shell one (`~term`, `~term~<n>`). Anything else that
/// merely starts with `<legacy>-` is not ours: another tool's session, or a
/// place that no longer exists. A taken new name is left alone, since two
/// sessions cannot share one and the old one is still found by pane cwd.
fn legacy_renames(legacy: &str, prefix: &str, slugs: &[String], live: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for slug in slugs {
        let (old, new) = (session_name_under(legacy, slug), session_name_under(prefix, slug));
        for name in live {
            let Some(rest) = name.strip_prefix(&old) else { continue };
            let ours = rest.is_empty()
                || crate::provider::PROVIDERS.iter().any(|p| rest == p.sidecar_suffix)
                || tmux::shell_sidecar_index(&old, name).is_some();
            let target = format!("{new}{rest}");
            if ours && !live.contains(&target) {
                out.push((name.clone(), target));
            }
        }
    }
    out
}

/// First line of `<main_root>/.worktree-prefix`, whitespace stripped; a file
/// that holds only whitespace is ABSENT, not a prefix of `""`.
///
/// The one reader of that file, on purpose: `init` transcribes it into
/// `[project] prefix` through THIS function (`init::probe`), so the config it
/// writes says what the resolver would produce rather than what the bytes look
/// like — `doctor` comparing the two must not find a mismatch `init` created.
pub(crate) fn prefix_file(main_root: &str) -> Option<String> {
    std::fs::read_to_string(format!("{main_root}/{}", crate::init::PREFIX_FILE))
        .ok()
        .and_then(|c| c.lines().next().map(|l| l.chars().filter(|c| !c.is_whitespace()).collect::<String>()))
        .filter(|s| !s.is_empty())
}

/// The AI-command word used to PREFER an adopted session's AI pane.
///
/// The derivation itself lives in `profile::ai_word_of` — it used to be
/// copy-pasted here, in `ops::launch` and in the app, and `tmux::session_in`
/// SUBSTRING-matches the result against `pane_current_command`. One shared
/// function is what keeps a profiled launch (which prefixes env onto the shell
/// line) from quietly turning the match word into `CLAUDE_CONFIG_DIR=…` and
/// degrading adoption to "first pane in the worktree".
pub fn adopt_ai_word() -> String {
    crate::profile::ai_word_of(&crate::config::resolve_ai_cmd(None))
}

fn detect_install_cmd(dir: &str) -> Option<String> {
    let has = |f: &str| Path::new(&format!("{dir}/{f}")).exists();
    if has("pnpm-lock.yaml") {
        Some("pnpm install".into())
    } else if has("bun.lockb") || has("bun.lock") {
        Some("bun install".into())
    } else if has("yarn.lock") {
        Some("yarn".into())
    } else if has("package-lock.json") || has("npm-shrinkwrap.json") {
        Some("npm install".into())
    } else {
        None
    }
}

/// True if a Claude Code conversation history already exists for this working
/// dir UNDER `claude_root` — drives the app's auto-resume (`-r`). Same detection
/// as the per-place `claude_session_present` field.
///
/// `claude_root` is the config dir actually in effect (`~/.claude`, or the bound
/// profile's dir). Passing the wrong one is a silent failure: the app decides
/// there is no history, launches cold, and the user's conversation appears lost.
pub fn claude_session_present_in(claude_root: &Path, dir: &str) -> bool {
    claude_has_session(&claude_dir_in(claude_root, dir))
}

pub fn claude_dir_in(claude_root: &Path, dir: &str) -> String {
    // Claude Code names a project dir by replacing EVERY non-alphanumeric char
    // with '-' (not just '/' and '.') — match it or paths with '_' etc. miss.
    let mangled: String = dir.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    claude_root.join("projects").join(mangled).to_string_lossy().into_owned()
}

fn claude_has_session(cdir: &str) -> bool {
    let p = Path::new(cdir);
    if !p.is_dir() {
        return false;
    }
    std::fs::read_dir(p)
        .map(|rd| rd.filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().ends_with(".jsonl")))
        .unwrap_or(false)
}

/// Parse `git worktree list --porcelain`: one stanza per worktree, blank-line
/// separated — `worktree <path>`, `HEAD <sha>`, then `branch refs/heads/<b>` or
/// `detached`, or `bare` for a bare main. Pure, so the shapes are testable
/// without a repo.
pub fn parse_worktree_list(text: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, Option<String>)> = None;
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            if let Some(c) = cur.take() {
                out.push(c);
            }
            cur = Some((p.to_string(), None));
        } else if let Some(b) = line.strip_prefix("branch ") {
            if let Some(c) = cur.as_mut() {
                c.1 = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
            }
        }
    }
    if let Some(c) = cur {
        out.push(c);
    }
    out
}

/// The registered worktrees that are neither MAIN nor under `<wt_root>/`.
/// Pure form of `Project::stray_worktrees`.
pub fn strays_from(list: &[(String, Option<String>)], main_root: &str, wt_root: &str) -> Vec<Stray> {
    let under = format!("{}/", wt_root.trim_end_matches('/'));
    list.iter()
        .filter(|(p, _)| p != main_root && !p.starts_with(&under))
        .map(|(p, b)| Stray {
            path: p.clone(),
            branch: b.clone(),
            // Same rule as `cmd_new`: a branch's `/` becomes `-`; a detached
            // tree has only its directory name to go by.
            slug: match b {
                Some(b) => b.replace('/', "-"),
                None => basename(p),
            },
        })
        .collect()
}

#[cfg(test)]
mod stray_tests {
    use super::*;

    const PORCELAIN: &str = "worktree /w/repo\nHEAD aaa\nbranch refs/heads/main\n\n\
worktree /w/repo/.worktrees/feat-x\nHEAD bbb\nbranch refs/heads/feat/x\n\n\
worktree /w/repo/.dmux/worktrees/dmux-1781998195357\nHEAD ccc\nbranch refs/heads/feature/api-default-deny-auth\n\n\
worktree /w/repo-design-skills\nHEAD ddd\ndetached\n";

    #[test]
    fn porcelain_parses_branches_and_detached_heads() {
        let l = parse_worktree_list(PORCELAIN);
        assert_eq!(l.len(), 4);
        assert_eq!(l[0], ("/w/repo".to_string(), Some("main".to_string())));
        assert_eq!(l[1].1.as_deref(), Some("feat/x"));
        assert_eq!(l[3], ("/w/repo-design-skills".to_string(), None));
        assert!(parse_worktree_list("").is_empty());
        // a bare main: no branch line at all
        assert_eq!(parse_worktree_list("worktree /w/bare.git\nbare\n"), vec![("/w/bare.git".to_string(), None)]);
    }

    /// Main and everything under `.worktrees/` are places; the dmux tree and
    /// the sibling checkout are strays — and `/w/repo-design-skills` must NOT be
    /// mistaken for something under `/w/repo` by a prefix test without the `/`.
    #[test]
    fn strays_are_the_registered_worktrees_outside_the_place_root() {
        let l = parse_worktree_list(PORCELAIN);
        let s = strays_from(&l, "/w/repo", "/w/repo/.worktrees");
        assert_eq!(
            s,
            vec![
                Stray {
                    path: "/w/repo/.dmux/worktrees/dmux-1781998195357".into(),
                    branch: Some("feature/api-default-deny-auth".into()),
                    slug: "feature-api-default-deny-auth".into(),
                },
                Stray { path: "/w/repo-design-skills".into(), branch: None, slug: "repo-design-skills".into() },
            ]
        );
        // a trailing slash on wt_root changes nothing
        assert_eq!(strays_from(&l, "/w/repo", "/w/repo/.worktrees/").len(), 2);
        // nothing registered beyond main + places → empty, never a phantom
        assert!(strays_from(&l[..2], "/w/repo", "/w/repo/.worktrees").is_empty());
    }
}

#[cfg(test)]
mod prefix_tests {
    use super::*;

    /// Gap 8: a session an older binary named under the `-`-led prefix is given
    /// the name the current one renders: a place's own session, `(main)`'s,
    /// and their provider and dock-shell sidecars. Only EXACT names of this
    /// repo's places move. A session that merely starts with `<old>-` (someone
    /// else's `-dot-unrelated`, a place that no longer exists) is not ours, and
    /// one whose new name is already taken is left for adoption by pane cwd.
    #[test]
    fn only_this_repos_exact_session_names_are_planned_onto_the_new_prefix() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let slugs = s(&["(main)", "feat", "feat.v2", "x"]);
        let live = s(&[
            "-dot-(main)",
            "-dot-feat",
            "-dot-feat~agent~codex",
            "-dot-feat~term",
            "-dot-feat~term~3",
            "-dot-feat-v2",
            "-dot-x",
            "_dot-x",
            "-dot-unrelated",
            "-dot-feat-extra",
            "-dot-feat~agent~nope",
            "-dotty-feat",
            "work",
        ]);
        let got = legacy_renames("-dot", "_dot", &slugs, &live);
        let want = s(&[
            "-dot-(main)",
            "-dot-feat",
            "-dot-feat~agent~codex",
            "-dot-feat~term",
            "-dot-feat~term~3",
            "-dot-feat-v2",
        ]);
        let want: Vec<(String, String)> = want.into_iter().map(|o| (o.clone(), format!("_{}", &o[1..]))).collect();
        let mut got_sorted = got.clone();
        got_sorted.sort();
        let mut want_sorted = want.clone();
        want_sorted.sort();
        assert_eq!(got_sorted, want_sorted);
        assert!(legacy_renames("-dot", "_dot", &slugs, &[]).is_empty());
        assert!(legacy_renames("-dot", "_dot", &[], &live).is_empty(), "no places, nothing is ours");
    }
}
