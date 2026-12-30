// Rich fixture workspace for the browser design harness (VITE_MOCK=1).
// Mirrors the shapes list_workspace returns so the REAL App.tsx renders against
// it with no code changes. Covers every lifecycle group + pinned + main + a
// dead/broken project, so the design review sees all states at once.

import { HARNESSES, type Harness } from "../harness";
import type { By, LaunchedBy, RemoteInstruction } from "../provenance";
import type { Lineage, Link } from "../lineage";

export type Declared = {
  lifecycle?: string;
  pinned?: boolean;
  title?: string;
  note?: string;
  last_opened_epoch?: number;
  last_worked_epoch?: number;
  /** When the user last SAW the afterglow here (store.rs). A `last_worked_epoch`
   *  newer than this (and than `last_opened_epoch`) is UNREAD. */
  last_seen_epoch?: number;
  /** The cached "Ask Claude" read (`ai_status_report`). Round-trips through the
   *  Rust store's `extra`, so on the wire it is a plain declared key. */
  status_report?: { text: string; epoch: number; verdict?: string } | null;
  /** Phase 2 provenance (store.rs, ../provenance). */
  launched_by?: LaunchedBy;
  last_remote_instruction?: RemoteInstruction;
  note_by?: By;
  title_by?: By;
  /** Lane children (store.rs): the declared links. The mock resolves them
   *  into `Place.lineage` on every list, as core does. */
  started_by?: Link;
  handed_to?: Link;
  under?: Link;
} | null;

export type Place = {
  slug: string;
  path: string;
  is_main: boolean;
  registered: boolean;
  branch: string | null;
  detached: boolean | null;
  dirty: boolean | null;
  dirty_files?: number | null;
  ahead: number | null;
  behind: number | null;
  upstream?: string | null;
  created_epoch?: number | null;
  last_commit_subject?: string | null;
  last_commit_epoch?: number | null;
  tmux_session: { name: string; up: boolean };
  agent_sessions?: Record<Harness, { name: string; up: boolean; model?: string | null }>;
  claude_session_present: boolean;
  profile_name?: string | null;
  profile_stale?: boolean;
  declared: Declared;
  lifecycle_effective: string;
  lineage?: Lineage;
  unreported_finish?: { finished: number; ended: boolean; ahead: number; reports_to: string };
};
export type Stray = { path: string; branch: string | null; slug: string };
export type Snapshot = { repo: string; prefix: string; places: Place[]; unborn?: boolean; strays?: Stray[] };
export type ProjectView = { root: string; ok: boolean; error: string | null; snapshot: Snapshot | null; missing?: boolean; denial?: { area: string; label: string; path: string; pane: string; reset_command: string } | null };
export type Workspace = { projects: ProjectView[] };

/** The fixture workspace's "now" — the WALL CLOCK, never a frozen date. Every
 *  age the app renders is measured against `Date.now()`: the afterglow tiers
 *  (`doneTier`), the row age (`ago`), and the `.row.stale` dim. A pinned epoch
 *  drifts past all three, so the harness boots with no embers, a "40d" on rows
 *  their author wrote as "yesterday", and — since the header calm-down — an
 *  entirely dimmed workspace. It is also what makes the recorded media
 *  deterministic: offsets below are exactly what a reader sees, every run. */
const NOW = Math.floor(Date.now() / 1000);
const DAY = 86400;
const MIN = 60;

/** The canonical tmux session name for a place — `Project::session_name`
 *  (project.rs), including the `.` → `-` replacement tmux needs. Anything that
 *  builds the name by hand drifts the moment a fixture slug has a dot in it. */
export const sessionName = (prefix: string, slug: string) => `${prefix}-${slug}`.replace(/\./g, "-");

/** Every harness's session for a place, keyed like lib.rs's `agent_sessions`:
 *  Claude on the canonical name, every other harness on its `~agent~<id>`
 *  sidecar. `live` is the one that is up (one agent per place), `model` what it
 *  last replied with. */
export function agentSessions(canonical: string, live: Harness | null, model: string | null = null) {
  return Object.fromEntries(HARNESSES.map((h) => [h, {
    name: h === "claude" ? canonical : `${canonical}~agent~${h}`,
    up: h === live,
    model: h === live ? model : null,
  }])) as Record<Harness, { name: string; up: boolean; model: string | null }>;
}

type Opt = Partial<Place> & { slug: string; branch: string | null };
function place(prefix: string, root: string, o: Opt): Place {
  const isMain = o.is_main ?? false;
  const dir = isMain ? root : `${root}/.worktrees/${o.slug}`;
  return {
    slug: o.slug,
    path: o.path ?? dir,
    is_main: isMain,
    registered: o.registered ?? true,
    branch: o.branch,
    detached: o.detached ?? false,
    dirty: o.dirty ?? false,
    dirty_files: o.dirty_files ?? (o.dirty ? 3 : 0),
    ahead: o.ahead ?? 0,
    behind: o.behind ?? 0,
    upstream: o.upstream ?? null,
    last_commit_subject: o.last_commit_subject ?? "wip",
    last_commit_epoch: o.last_commit_epoch ?? NOW - DAY,
    // Defaults to the commit date rather than to `NOW`: `created_epoch` is a rung
    // of the status check's activity max (health.rs), so a fixture that was born
    // "now" would read `active` no matter how old everything else about it is —
    // and the stale verdicts would be unreachable in the harness.
    created_epoch: o.created_epoch ?? o.last_commit_epoch ?? NOW - DAY,
    tmux_session: o.tmux_session ?? { name: sessionName(prefix, o.slug), up: false },
    // lib.rs sets this on EVERY place. Without it the nav's provider mark has
    // nothing to read in the harness; a live `tmux_session` is Claude unless a
    // fixture says codex.
    agent_sessions: o.agent_sessions ?? agentSessions(sessionName(prefix, o.slug), o.tmux_session?.up ? "claude" : null),
    claude_session_present: o.claude_session_present ?? false,
    declared: o.declared ?? null,
    lifecycle_effective: o.lifecycle_effective ?? "closed",
    // Must be listed explicitly: this builder constructs the object field by
    // field rather than spreading `o`, so anything omitted here is silently
    // dropped even though `Opt` accepts it and `Place` declares it optional —
    // type-valid, and a lie. (The profile badge was invisible in the harness
    // for exactly this reason.)
    profile_name: o.profile_name ?? null,
    profile_stale: o.profile_stale ?? false,
    ...(o.lineage ? { lineage: o.lineage } : {}),
    ...(o.unreported_finish ? { unreported_finish: o.unreported_finish } : {}),
  };
}

function cdv(): ProjectView {
  const root = "/Users/demo/workspace/cautious-barnacle";
  const P = "cdv";
  const places: Place[] = [
    place(P, root, {
      // `behind` on MAIN is the one ↓ the app still draws — main's base ref is
      // origin/main, so this is the classic "you have commits to pull". It is
      // also what puts main in the header's attention filter.
      // The old commit date is deliberate too: main sits untouched while the
      // work happens in worktrees, so this is the row that proves `(main)` is
      // exempt from the stale dim rather than merely young enough to escape it.
      slug: "(main)", branch: "main", is_main: true,
      tmux_session: { name: `${P}-(main)`, up: true }, ahead: 0, behind: 2,
      last_commit_epoch: NOW - 45 * DAY,
      last_commit_subject: "chore: bump deps", lifecycle_effective: "active",
      // The topbar profile badge, in its ordinary state.
      profile_name: "Work", profile_stale: false,
    }),
    place(P, root, {
      slug: "messaging", branch: "feat/messaging-sse",
      dirty: true, dirty_files: 4, ahead: 2, behind: 0,
      // An upstream that has SOME of the commits: the status check's third
      // at-risk reason has three faces (no upstream / K unpushed / all pushed
      // but unmerged), and without a tracked fixture the middle one is
      // unreachable from the harness.
      upstream: "origin/feat/messaging-sse",
      tmux_session: { name: `${P}-messaging`, up: true }, claude_session_present: true,
      // …and in its stale state, so "restart to apply" is reachable by clicking
      // rather than only existing in the backend.
      profile_name: "Work", profile_stale: true,
      // The aging pin: nothing has happened here in a month, so the row dims —
      // but it keeps its place at the top of Pinned, because that is what the
      // user asked for. Also the sticky-lifecycle case: "saved" is a declared
      // state, so the header chip still says it even though the session is up.
      last_commit_subject: "wire up SSE reconnect", last_commit_epoch: NOW - 31 * DAY,
      declared: { lifecycle: "saved", pinned: true, note: "auth refactor place", last_opened_epoch: NOW - 31 * DAY },
      lifecycle_effective: "saved",
    }),
    place(P, root, {
      slug: "billing-refactor", branch: "feat/billing-v2",
      ahead: 5, behind: 1, tmux_session: { name: `${P}-billing-refactor~agent~codex`, up: true },
      // The Codex place: its nav row carries the OpenAI mark and its busy turns (the
      // activity cycle in install.ts) light the same dots Claude's do.
      agent_sessions: agentSessions(`${P}-billing-refactor`, "codex", "gpt-6-astra"),
      claude_session_present: false, last_commit_subject: "extract invoice service",
      // Phase 2 provenance: launched from a paired device whose scope is a list
      // (so its reach is off), which then edited AGENTS.md — the header's
      // "edited from" line and the "from <device>" badge.
      declared: {
        last_opened_epoch: NOW - 3600,
        launched_by: { principal: "owner", device: { kind: "paired", id: "d-7f3a" }, device_name: "Bret's iPhone", cross_project: "off" },
        last_remote_instruction: { principal: "owner", device: { kind: "paired", id: "d-7f3a" }, device_name: "Bret's iPhone", path: "AGENTS.md", at: NOW - 2 * MIN },
      },
      lifecycle_effective: "active",
    }),
    place(P, root, {
      slug: "catalog-import", branch: "feat/catalog-import",
      ahead: 1, tmux_session: { name: `${P}-catalog-import~agent~pi`, up: true },
      // The pi place: its dots come from pi's session file (and, while it
      // starts, its trust modal — the amber in install.ts's activity cycle).
      // v0.34.0 shipped pi with no dot at all because nothing here had one.
      agent_sessions: agentSessions(`${P}-catalog-import`, "pi", "lm-studio/qwen3.6-27b"),
      claude_session_present: false, last_commit_subject: "csv importer skeleton",
      declared: { last_opened_epoch: NOW - 1800 }, lifecycle_effective: "active",
    }),
    place(P, root, {
      slug: "ledger-sync", branch: "feat/ledger-sync",
      tmux_session: { name: `${P}-ledger-sync~agent~kimi`, up: true },
      // The kimi place: its dots come from kimi's wire log (an approval it is
      // waiting on is written there), and from its trust modal before then.
      agent_sessions: agentSessions(`${P}-ledger-sync`, "kimi", "kimi-code/k3"),
      claude_session_present: false, last_commit_subject: "ledger sync stub",
      declared: { last_opened_epoch: NOW - 2400 }, lifecycle_effective: "active",
    }),
    place(P, root, {
      slug: "kitchen-sink", branch: null, detached: true,
      dirty: true, dirty_files: 12, ahead: 3, behind: 4,
      // ADOPTED session: the name is not `<prefix>-<slug>`, so this tool did not
      // write it — a session left under a previous prefix (proposal §5), or one
      // started by hand. Closing it needs the user's word; the fixture exists so
      // that two-click arm is drivable headlessly.
      tmux_session: { name: "dev-kitchen-sink", up: true }, claude_session_present: true,
      last_commit_subject: "detached experiment", declared: { last_opened_epoch: NOW - 1200 },
      lifecycle_effective: "active",
    }),
    place(P, root, {
      // Behind-only and clean: the base moved, this worktree did not. Nothing
      // to see — no ↓ glyph, no ↓ in the header, and it stays out of Attention.
      slug: "search-index", branch: "feat/search-opensearch",
      ahead: 0, behind: 3, last_commit_subject: "index mapping draft",
      // afterglow tier 1 — freshest, full ember + halo (4min < the pinned 15m).
      // Also the UNREAD fixture: worked 4 minutes ago, last looked at two days
      // ago, no `last_seen_epoch` at all — so it wears the bigger dot and the
      // second ring until the harness selects it for a second. Its neighbour
      // `perf-budget` below is the same finish already SEEN, so the two ring
      // treatments render side by side in one tier group.
      declared: { last_opened_epoch: NOW - 2 * DAY, last_worked_epoch: NOW - 4 * MIN, note: "waiting on infra ticket" },
      lifecycle_effective: "idle",
    }),
    place(P, root, {
      // The SEEN twin of `search-index`: the same fresh finish, already
      // acknowledged. Tier 1, halo, ordinary 8px dot — the control the unread
      // treatment has to be distinguishable FROM.
      slug: "perf-budget", branch: "chore/perf-budget",
      last_commit_subject: "budget for the nav sweep",
      declared: {
        last_opened_epoch: NOW - 3 * DAY,
        last_worked_epoch: NOW - 5 * MIN,
        last_seen_epoch: NOW - 60,
      },
      lifecycle_effective: "idle",
    }),
    place(P, root, {
      slug: "hotfix-login", branch: "fix/login-loop", dirty: true, dirty_files: 1,
      // afterglow tier 2 — 45min, inside the default curve's 1h44m bound
      last_commit_subject: "guard null session",
      // `last_seen_epoch` is what keeps this fixture MEANING tier 2: without it
      // the 45-minute finish is unread and the unread rule pins it back to 1.
      declared: {
        lifecycle: "closed", last_opened_epoch: NOW - 20 * DAY,
        last_worked_epoch: NOW - 45 * MIN, last_seen_epoch: NOW - 40 * MIN,
      },
      lifecycle_effective: "closed",
    }),
    place(P, root, {
      slug: "legacy-migration", branch: "chore/knex-to-prisma",
      last_commit_epoch: NOW - 40 * DAY,
      last_commit_subject: "migrate users table",
      declared: {
        lifecycle: "archived", note: "resume Q3", last_opened_epoch: NOW - 40 * DAY,
        // The ONE fixture that already has a cached "Ask Claude" read, so the
        // remembered state of that section is reachable without waiting out the
        // deliberately-slow mock spawn — and so a design pass sees the shape a
        // 250-word answer actually makes in the sheet.
        status_report: {
          text:
            "This worktree was cut to move the data layer off Knex and onto Prisma. " +
            "The plan in task_plan.md lists six tables; progress.md has three of them " +
            "checked off, and the last commit (\"migrate users table\") is the third.\n\n" +
            "It ended mid-migration. The schema and the users/sessions/accounts migrations " +
            "are committed and pushed, but the query call sites for the remaining three " +
            "tables were never touched, so the branch does not build against the new client. " +
            "Nothing is uncommitted — the work stopped at a clean point rather than being " +
            "abandoned mid-edit.\n\n" +
            "Recommend: resume. The unfinished half is mechanical and the plan that describes " +
            "it is still in the tree, which is a much cheaper restart than rediscovering the " +
            "schema decisions from the diff.",
          epoch: NOW - 6 * 3600,
          verdict: "cold",
        },
      },
      lifecycle_effective: "archived",
    }),
    place(P, root, {
      slug: "spike-graphql", branch: "spike/graphql",
      last_commit_epoch: NOW - 60 * DAY,
      last_commit_subject: "throwaway resolver", declared: { lifecycle: "abandoned", last_opened_epoch: NOW - 60 * DAY },
      lifecycle_effective: "abandoned",
    }),
  ];
  // The shape found in the real repo on 2026-09-02: a worktree a previous tool
  // (dmux) registered under its own dir. Drives the nav's ⊟ flag + the sheet.
  const strays: Stray[] = [{
    path: `${root}/.dmux/worktrees/dmux-1781998195357`,
    branch: "feature/api-default-deny-auth",
    slug: "feature-api-default-deny-auth",
  }];
  return { root, ok: true, error: null, snapshot: { repo: root, prefix: P, places, strays } };
}

function worktreesRepo(): ProjectView {
  const root = "/Users/demo/workspace/worktrees";
  const P = "worktrees";
  const places: Place[] = [
    place(P, root, {
      slug: "(main)", branch: "main", is_main: true, ahead: 0, behind: 0, upstream: "origin/main",
      tmux_session: { name: `${P}-(main)`, up: false }, last_commit_subject: "docs: readme",
      // main glows too — a session run in the repo root stamps under the `(main)`
      // store key, same as any other place (lib.rs place_key_for)
      declared: { last_worked_epoch: NOW - 30 * MIN, last_seen_epoch: NOW - 25 * MIN },
      lifecycle_effective: "closed",
    }),
    place(P, root, {
      // Pushed (the upstream resolves), so the topbar's remote link is the
      // branch's /tree/ page; random-work and fix-flaky-ci below have none and
      // link to the repo home instead — both shapes on one project.
      slug: "feat-redesign", branch: "feat/ui-redesign", dirty: true, dirty_files: 9, ahead: 7, upstream: "origin/feat/ui-redesign",
      tmux_session: { name: `${P}-feat-redesign`, up: true }, claude_session_present: true,
      last_commit_subject: "design tokens + nav", declared: { pinned: true, last_opened_epoch: NOW - 600 },
      lifecycle_effective: "active",
    }),
    place(P, root, {
      // The RENAMED place, and the only fixture whose branch equals its slug —
      // the shape `worktrees new <branch>` produces. It is what proves the
      // topbar prints the directory once: the title names it, the alias names
      // the directory/session/branch, and there is no branch chip to repeat it.
      slug: "random-work", branch: "random-work",
      tmux_session: { name: `${P}-random-work`, up: true },
      last_commit_subject: "note from standup",
      declared: { pinned: true, title: "standup-and-daily-work", last_opened_epoch: NOW - 2 * 3600 },
      lifecycle_effective: "active",
    }),
    place(P, root, {
      slug: "fix-flaky-ci", branch: "fix/flaky-ci",
      // afterglow tier 3 — 5h, the dimmest of the default 12h / 3-step curve
      last_commit_subject: "retry tmux smoke",
      declared: {
        lifecycle: "closed", last_opened_epoch: NOW - 9 * DAY,
        last_worked_epoch: NOW - 5 * 3600, last_seen_epoch: NOW - 4 * 3600,
      },
      lifecycle_effective: "closed",
    }),
  ];
  return { root, ok: true, error: null, snapshot: { repo: root, prefix: P, places } };
}

// A dead/broken project node — one bad repo should grey out, not blank the app.
function brokenRepo(): ProjectView {
  return {
    root: "/Users/demo/workspace/deleted-thing",
    ok: false,
    error: "not a git repository (or any parent up to mount point)",
    snapshot: null,
    missing: true,
  };
}

/** `?lanes`: a project of lanes started by lanes (lane-children §11 step 7),
 *  for building the nested nav. Only declared links here; the mock resolves
 *  `lineage` on every list (`withLineage` in install.ts). It holds:
 *  - three levels with a closed MIDDLE: orchestrator → view-combined (closed)
 *    → critique → probe-fonts, so critique reports past its closed starter;
 *  - a SPLIT family: design-chats is closed, its two lanes are active (the
 *    ghost-row case, §5.4), and one of them is waiting (the roll-up, §5.5);
 *  - an ADOPTED lane: adopted was started by orchestrator and moved to the
 *    top level by (main);
 *  - a lane whose starter was REMOVED: handed was handed to orchestrator;
 *  - a lane started from ANOTHER project: from-elsewhere, top level;
 *  - a chain six deep: deep-1 … deep-6, the depth stop (§5.2). */
export function laneTreeRepo(): ProjectView {
  const root = "/Users/demo/workspace/lane-tree";
  const P = "lanes";
  const unreported = new URLSearchParams(location.search).has("unreported");
  const T0 = NOW - 3 * DAY;
  const by = (place: string, at = T0 + 3600): Link => ({ place, at });
  const live = (slug: string, harness: Harness = "claude") => ({
    tmux_session: { name: sessionName(P, slug), up: true },
    agent_sessions: agentSessions(sessionName(P, slug), harness, harness === "claude" ? "claude-opus-5-5" : null),
    lifecycle_effective: "active",
  });
  const lane = (slug: string, o: Partial<Place> & { declared?: Declared }, up = true): Place =>
    place(P, root, {
      slug, branch: `lane/${slug}`, created_epoch: T0, last_commit_epoch: NOW - 2 * 3600,
      last_commit_subject: `work in ${slug}`, ahead: 2,
      ...(up ? live(slug) : { lifecycle_effective: "closed" }),
      ...o,
    });
  const places: Place[] = [
    place(P, root, { slug: "(main)", branch: "main", is_main: true, created_epoch: T0 - DAY, ...live("(main)") }),
    lane("orchestrator", { declared: { last_opened_epoch: NOW - 600, last_worked_epoch: NOW - 300 } }),
    // `?unreported` (with `?lanes`): lanes the engine says finished without
    // reporting (`lanefinish`). feat-docs went idle; critique's session ended.
    lane("feat-docs", { declared: { started_by: by("orchestrator") }, ...(unreported ? { unreported_finish: { finished: NOW - 12 * 60, ended: false, ahead: 2, reports_to: "orchestrator" } } : {}) }),
    lane("view-combined", { declared: { started_by: by("orchestrator"), lifecycle: "closed", last_opened_epoch: NOW - 9 * DAY } }, false),
    lane("critique", { declared: { started_by: by("view-combined", T0 + 7200) }, ...(unreported ? { unreported_finish: { finished: NOW - 3 * 3600, ended: true, ahead: 0, reports_to: "(main)" } } : {}) }),
    lane("probe-fonts", { declared: { started_by: by("critique", T0 + 9000) } }),
    lane("view-kimi", { ...live("view-kimi", "kimi"), declared: { started_by: by("orchestrator") } }),
    lane("design-chats", { declared: { lifecycle: "closed", last_opened_epoch: NOW - 9 * DAY } }, false),
    lane("view-fable", { declared: { started_by: by("design-chats") } }),
    lane("view-codex", { ...live("view-codex", "codex"), declared: { started_by: by("design-chats") } }),
    lane("adopted", { declared: { started_by: by("orchestrator"), under: { place: "(main)", at: NOW - DAY, by: "(main)" } } }),
    lane("handed", { declared: { started_by: by("gone-starter"), handed_to: { place: "orchestrator", at: NOW - DAY, from: "gone-starter" } } }),
    lane("from-elsewhere", { declared: { started_by: { place: "feat-redesign", at: T0 + 3600, project: "worktrees" } } }),
    lane("deep-1", {}),
    ...[2, 3, 4, 5, 6].map((n) => lane(`deep-${n}`, { declared: { started_by: by(`deep-${n - 1}`, T0 + n * 600) } })),
  ];
  return { root, ok: true, error: null, snapshot: { repo: root, prefix: P, places } };
}

export function initialWorkspace(): Workspace {
  return { projects: [cdv(), worktreesRepo(), brokenRepo()] };
}
