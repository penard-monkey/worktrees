// Persisted UI settings. Backed 1:1 by the get_settings/set_settings commands
// (the mock tolerates both; real backend writes ui-state.json in app-config-dir).
// Every visual setting is a CSS custom property, so applying settings is just
// variable assignment — no component re-render logic.
import { invoke } from "./ipc";
import { clampSteps, snapHorizon } from "./afterglow";
import { HARNESSES, isHarness, type Harness } from "./harness";

// Shippable themes: each id is a [data-theme] color map in tokens.css.
// "system" follows macOS appearance using the selected light/dark pair.
export const THEMES = [
  { id: "riverpup-dark", label: "Riverpup", appearance: "dark" },
  { id: "riverpup-light", label: "Riverpup", appearance: "light" },
  { id: "tokyo-night", label: "Tokyo Night", appearance: "dark" },
  { id: "tokyo-day", label: "Tokyo Night Day", appearance: "light" },
  { id: "catppuccin-mocha", label: "Catppuccin Mocha", appearance: "dark" },
  { id: "catppuccin-latte", label: "Catppuccin Latte", appearance: "light" },
  { id: "nord", label: "Nord", appearance: "dark" },
  { id: "gruvbox-dark", label: "Gruvbox Dark", appearance: "dark" },
  { id: "hecaton", label: "Hecaton", appearance: "dark" },
  { id: "hecaton-light", label: "Hecaton Light", appearance: "light" },
] as const;
export type ThemeId = (typeof THEMES)[number]["id"];
export type ThemeSetting = ThemeId | "system";

/** Concrete [data-theme] value for a setting ("system" → macOS appearance,
 * flipping between the user's chosen light/dark pair). */
export function resolveTheme(s: Pick<Settings, "theme" | "theme_light" | "theme_dark">): ThemeId {
  if (s.theme === "system")
    return window.matchMedia("(prefers-color-scheme: light)").matches ? s.theme_light : s.theme_dark;
  return s.theme;
}

/** The panel state a SPACE owns — what is open, which tab, how wide, and how
 *  big its documents read.
 *
 *  The rest of the Files viewer's preferences (`files_layout`,
 *  `files_split_pct`, `files_wrap`, `files_md_source`, `files_show_ignored`)
 *  stay GLOBAL: they are how you like to read a file, not which panel a place
 *  has open. `files_md_zoom` is the exception because it is not a preference
 *  about files in general — it answers "how big does the prose in THIS repo need
 *  to be", and repos differ (wide reference tables want small, a doc you are
 *  writing wants large). The nav stays global for the opposite reason — it is
 *  how you LEAVE a space, so it must not move under you when you arrive
 *  somewhere.
 *
 *  Every key here must also exist as a global in `Settings` (`panelsFor`
 *  returns `{...s, ...p}`), which doubles as the seed for a place that has none
 *  — see `term_tab_active` for the case where that seeding is exactly wrong.
 *  The ONE exception is `agent_view`, which has no global and must never get
 *  one: `panelsFor` leaves it behind, and it is read only through
 *  `agentViewFor` (see the field).
 *
 *  The open FILE is not here either, but it IS remembered now — as
 *  `files_open` below, for the same reason `term_tab_active` lives out here:
 *  every key in this record needs a global twin that doubles as a seed, and a
 *  global "last open file" would hand one place another place's path. The
 *  objection this comment used to record still stands and is answered rather
 *  than dismissed: a remembered path can be deleted, renamed, gitignored or
 *  left behind by a branch switch between visits, and `FileView` routes a
 *  failed read to the app's error banner — so the restore VALIDATES through
 *  `file_readable` (which answers false instead of erroring) and silently
 *  opens nothing when the path is gone. */
export type PlacePanels = {
  dock_open: boolean;
  /** WIDENING ONLY, and that direction matters. A record written by an older
   *  build holds `"files"` or `"terminal"`, both still legal — nothing to
   *  migrate. The reverse is the one to know about: a place left on `"docs"`
   *  (or `"plan"`) and then opened by an older build falls through that
   *  build's ternary and shows the Terminal. Survivable on its own; a tab
   *  that is REMOVED is not, which is why `loadSettings` now sanitises this
   *  key against `DOCK_TABS` (see there).
   *
   *  This union is MIRRORED by `DOCK_RAIL` in App.tsx, and `dockrail-check.mjs`
   *  asserts the two sets are equal — in BOTH places below, since a tab added
   *  to one and not the other type-checks perfectly and then cannot persist.
   *
   *  OPTIONAL, with `dock_width`, since `agent_view`: a place whose only act
   *  was the Chat | Terminal switch has a record with no dock tab or width in
   *  it, and absent means what no record means, the global seed (`panelsFor`
   *  spreads only the keys that are there). */
  dock_tab?: "files" | "terminal" | "docs" | "plan" | "prs" | "workspace";
  dock_width?: number;
  /** Workspace dock selection. Older workspace records only had Terminal. */
  workspace_terminal?: boolean;
  /** Markdown reading size for THIS place. Seeds from the flat last-used value
   *  (unlike `dock_open`, which deliberately does not seed — see `panelsFor`):
   *  a size you just chose is the best guess for the next place's docs, and
   *  unlike an open dock it changes nothing until you are actually reading.
   *
   *  OPTIONAL, and the only optional field here, because absent has to keep
   *  meaning "still inheriting". The other three are written by acts you can
   *  see (opening the dock, dragging it, switching tab); a place would acquire
   *  a *frozen* reading size from any of them, and then hand that stale number
   *  back to the global seed the next time its panels were touched. */
  files_md_zoom?: number;
  /** Show the DIFF rather than the file, for THIS place. Per-place for the same
   *  reason as the zoom: it is not a preference about files in general, it is
   *  what you are doing in this repo right now — reviewing a branch in one
   *  worktree while reading docs in another is the normal case, and a global
   *  flag would drag the diff into the place you went to read.
   *
   *  OPTIONAL, like `files_md_zoom` and for the identical reason: absent has to
   *  keep meaning "still inheriting". Filling it in from `cur` (which falls back
   *  to the global) would freeze the seed into a place on the next dock toggle,
   *  and then spread that stale value back over the global. */
  files_diff?: boolean;
  /** The agent cell's Chat | Terminal choice for THIS place (the chat view,
   *  `chat_view`). Absent uses the agent's default: Chat for Claude/Codex/Kimi,
   *  Terminal for pi.
   *
   *  OPTIONAL, and unlike the two above it has NO global twin, and must never
   *  get one: a place you never switched uses its provider's default, never
   *  whatever the last place used. So `panelsFor` leaves it out of what it
   *  returns, `updatePanels` carries the stored value into the place's record
   *  and never over the globals, and only `withAgentView` writes it.
   *  `loadSettings` drops anything but the two words; an older build ignores
   *  the key, and keeps it until it rewrites this place's record. Kept while
   *  `chat_view` is off, so turning it back on restores each place's view.
   *  `placeview-check.mjs` pins all of that. */
  agent_view?: AgentView;
};

/** The agent cell's two views (`PlacePanels.agent_view`). */
export const AGENT_VIEWS = ["chat", "terminal"] as const;
export type AgentView = (typeof AGENT_VIEWS)[number];
const isAgentView = (v: unknown): v is AgentView =>
  typeof v === "string" && (AGENT_VIEWS as readonly string[]).includes(v);

/** Every tab the dock can show, as a VALUE — the unions above are types and
 *  vanish at runtime. `dockrail-check.mjs` pins it to `DOCK_RAIL` and to both
 *  unions. */
export const DOCK_TABS = ["files", "terminal", "docs", "plan", "prs", "workspace"] as const;
const isDockTab = (t: unknown): t is Settings["dock_tab"] =>
  typeof t === "string" && (DOCK_TABS as readonly string[]).includes(t);

/** Key for the per-place records in `Settings` (`place_panels`,
 *  `term_tab_names`). A place is identified by the PAIR — slugs are only unique
 *  within a project. */
export const placeKey = (repo: string, slug: string) => `${repo}|${slug}`;

/** Settings as they apply to ONE place: the place's own remembered panels win
 *  where present, and a place with no entry starts with the dock CLOSED. */
export function panelsFor(s: Settings, key: string | null): Settings {
  const p = key ? s.place_panels?.[key] : undefined;
  // An entry written before `files_md_zoom` joined the record has no size in it,
  // and `{...s, ...p}` would spread `undefined` OVER the global — every place
  // set up by an older build would read as "no size" rather than inheriting one.
  // `agent_view` stays behind: it has no global (see PlacePanels), and a
  // Settings object carrying it would make one the first time it was spread
  // back into `settings`.
  if (p) {
    const { agent_view: _view, workspace_terminal: _terminal, ...dock } = p;
    return { ...s, ...dock, files_md_zoom: p.files_md_zoom ?? s.files_md_zoom, files_diff: p.files_diff ?? s.files_diff };
  }
  // A place you have never opened the dock in starts CLOSED — the global
  // `dock_open` is NOT a seed.
  //
  // It used to be, on the theory that arriving somewhere new should not
  // rearrange the furniture. In practice that made the dock SPREAD: open it in
  // one place and every place you visited afterwards was already open before
  // you asked for it, which is the same "it changed what I left it in"
  // complaint pointed the other way. "No entry" has to mean "not set up yet",
  // not "whatever the last place was set to".
  //
  // `dock_tab` and `dock_width` still seed from the globals: neither is visible
  // until the dock is open, so inheriting them only decides what the FIRST
  // deliberate open looks like, which is exactly where a last-used value is
  // the right guess.
  return s.dock_open ? { ...s, dock_open: false } : s;
}

/** Which view THIS place's agent cell shows: its own `agent_view`, or the
 *  provider's default for a place that never chose. Read from the record alone,
 *  never from a global (there is none) or through `panelsFor` (which leaves
 *  the field behind). Whether the chat shows at all is `chat_view`'s call;
 *  this answer is kept while that is off. */
export const agentViewFor = (s: Settings, key: string | null, provider: Harness): AgentView => {
  if (!key) return "terminal";
  return s.place_panels?.[key]?.agent_view ?? (provider === "claude" || provider === "codex" || provider === "kimi" ? "chat" : "terminal");
};

/** `s` with THIS place's view set, and nothing else: no other place's record,
 *  no global. `s` itself when the place already shows `view`, so a click on
 *  the view already shown writes nothing and the provider's default in a
 *  place that never chose creates no record.
 *
 *  A place's FIRST record, made by this switch, holds a closed dock and no
 *  other dock field: `dock_tab`/`dock_width` stay absent and keep inheriting
 *  the global seed, as they do with no record. `dock_open: false` is what no
 *  record means, written out because an older build spreads the record over
 *  the globals in `panelsFor`, and an absent `dock_open` would open the dock
 *  here on the global's word. Not the partial record `updatePanels` warns
 *  about: that one held an OPEN dock whose tab then moved with the global.
 *  This dock is closed, and opening it writes the full record. */
export function withAgentView(s: Settings, key: string, view: AgentView, provider: Harness): Settings {
  const cur = s.place_panels?.[key];
  if (agentViewFor(s, key, provider) === view) return s;
  return { ...s, place_panels: { ...(s.place_panels ?? {}), [key]: { ...(cur ?? { dock_open: false }), agent_view: view } } };
}

// Settings → Codex: how much a Worktrees-launched Codex may do without asking.
// The same three strings `worktrees_core::codex::Permissions::parse` accepts.
// HOST policy, like pi's project trust below: neither is a setting of this
// client. The host keeps both (`host-policy.json`, worktrees-api `hostpolicy`),
// the panels read them back from it, and only a Settings click writes them.
// `Settings` carries a copy of each for OLDER builds only (end of the type).
export const CODEX_PERMISSIONS = ["ask", "auto-review", "full"] as const;
export type CodexPermissions = (typeof CODEX_PERMISSIONS)[number];
// Settings → Agent policy → Kimi permissions: kimi's three modes, the strings
// `worktrees_core::kimi::Permissions::parse` accepts. HOST policy too, born
// there: unlike Codex's it has no copy in `Settings` (no older build reads it).
export const KIMI_PERMISSIONS = ["ask", "ask-when-needed", "never-ask"] as const;
export type KimiPermissions = (typeof KIMI_PERMISSIONS)[number];
export const PI_PROJECT_TRUST = ["never", "ask"] as const;
export type PiProjectTrust = (typeof PI_PROJECT_TRUST)[number];

export type Settings = {
  ui_rem: number; // 13–22 — the BASE chrome size (see `app_zoom` for the overall knob)
  // Overall app zoom — WKWebView page zoom, ⌘+ / ⌘− / ⌘0 (see ZOOM_STEPS).
  // Deliberately a DIFFERENT knob from `ui_rem`: `ui_rem` is a typographic
  // preference that leaves the terminal grid alone (tokens.css keeps
  // `--term-size` independent on purpose), while this scales the whole page —
  // chrome, the px-sized icons, the markdown viewer AND the terminal, which then
  // refits and re-cols the tmux pane. It is what makes the app legible on a
  // headset's virtual display, where every base size is simply too small.
  app_zoom: number; // ZOOM_STEPS[0]–ZOOM_STEPS[last]
  term_family: string;
  term_size: number; // 10–24
  theme: ThemeSetting;
  theme_light: ThemeId; // the pair "system" flips between
  theme_dark: ThemeId;
  density: "comfortable" | "compact";
  nav_width: number; // 220–460, further capped by the viewport (see fitLayout)
  quiet_chrome: boolean; // Tuck away secondary Places and place header details.
  nav_guides: boolean; // draw the tree plumb lines in the nav (data-guides on <html>)
  // Settings → Layout → "Show Everything Else in Workspaces" (the owner,
  // 2026-11-25: "All projects holds all projects; the workspaces show only
  // defined workspaces"). Off, the Workspaces view draws no Everything Else
  // group, projects included: they are in All projects, and a waiting or
  // unread place among them marks that side of the switch. With no named
  // workspace the view is then empty, and says so. Default on; a stored value
  // is kept.
  nav_ee_in_workspaces: boolean;
  // ── the afterglow dot's decay ───────────────────────────────────────────
  // How long the purple "Claude finished here" ember stays lit, and in how many
  // discrete brightness steps. The FIRST boundary is not a setting — it is
  // pinned at 15 minutes (afterglow.ts `DONE_FIRST_SECS`), because tier 1 is
  // also what lights the project folder. See `doneBounds` for the geometry.
  done_horizon_secs: number; // a DONE_HORIZONS member — 1h..7d, snapped on load
  done_steps: number; // DONE_STEPS_MIN..DONE_STEPS_MAX (2–6) brightness steps
  // ── the sidebar, as TWO booleans ────────────────────────────────────────
  // Pinned = the nav is a grid column, exactly as it has always been. Unpinned
  // = it is an OVERLAY that covers the terminal instead of taking width from it
  // (`fitLayout` drops the column, App draws `.nav.overlay`), so revealing it
  // never resizes the pty — the whole reason it is not a column any more.
  // `nav_hover_reveal` only means anything while unpinned: it is the pointer
  // trigger alone, so "Hidden" still opens on ⌘B / ⌘2. Settings → Navigation
  // shows the pair as one three-way control (Pinned / Auto-hide / Hidden).
  nav_pinned: boolean;
  nav_hover_reveal: boolean;
  // ── which edge each half of the shell owns ──────────────────────────────
  // "left" is the shape the app shipped with: the Places rail + sidebar on the
  // left. "right" moves the Places rail, the sidebar, its resizer and the
  // overlay's anchor to the right edge. The dock's edge is `dock_side`.
  //
  // A side per HALF rather than per panel, because the two halves are not
  // interchangeable hosts. The nav is a grid column that can lift out into an
  // overlay; the dock is a flex sibling of `main` INSIDE `.space`, so the space
  // header crowns terminal and dock together. Mirroring keeps each panel in the
  // host it was built for — moving Files into the nav's column would cost it
  // that header, and moving Places into the dock would cost it the overlay.
  //
  // Global, like the rest of the nav's state and unlike the dock's: it is how
  // you LEAVE a space, so it must not move under you when you arrive somewhere.
  places_side: "left" | "right";
  // Which edge the dock (user-facing: "Reference panels") sits on, beside the
  // agent. Independent of `places_side` since rev 4, so `nav | dock | agent`
  // — reference left, agent at the window's right edge — is reachable; until
  // then mirroring the nav dragged the dock with it. When both name the SAME
  // edge the two rails merge into one strip (`railsMerged`): Places first, then
  // the dock group. The nav stays at an outer edge in every layout; the dock
  // never leaves `.space`, so the space header still crowns dock + agent.
  //
  // Global for the same reason as `places_side`: a per-place side would move
  // the agent on every nav click.
  dock_side: "left" | "right";
  // ── where account plan usage lives ─────────────────────────────────────
  // They used to be sidebar-only, which the auto-hiding sidebar turned into
  // "usually not on screen". Three hosts now, all of them always visible:
  // "strip" is a row across the bottom of the WINDOW (so it survives ⌘B and is
  // the one placement that also shows on Home), "footer" is the row under the
  // terminal (a selected place only), "rail" is a tile in the left rail.
  // "off" is a real off switch: App stops both provider usage commands,
  // rather than hiding a component that keeps polling.
  usage_place: "strip" | "footer" | "rail" | "off";
  usage_claude: boolean;
  usage_codex: boolean;
  usage_kimi: boolean;
  // Pull requests (docs/proposals/pull-requests.md): the header chip, the dock
  // tab and the rail badge. Off is a REAL off switch, like `usage_place: "off"`:
  // App makes no `project_prs` call at all, so `gh` is never run — not a hidden
  // tab that keeps polling. Projects that do not resolve to GitHub show nothing
  // either way, so there is no per-project switch.
  pull_requests: boolean;
  // The chat view of a place's agent (docs/proposals/chat-session-view.md), a
  // PREVIEW: on by default, each agent cell has a Chat | Terminal switch;
  // Claude/Codex start on Chat, pi/kimi on Terminal. Off, the terminal shows.
  chat_view: boolean;
  // One-time rollout to existing installs. Once present, a user's `chat_view`
  // choice is kept across reloads and relaunches.
  chat_default_v1: boolean;
  dock_open: boolean; // right dock (Files / Terminal) visible for the selected place
  dock_width: number; // ≥240, ceiling is viewport-derived (see dockCeiling)
  dock_tab: "files" | "terminal" | "docs" | "plan" | "prs" | "workspace"; // last-used dock tab
  // The reference column's LOWER slot: a section that stays on screen under
  // whichever tab is showing, instead of being one of the tabs. Only the
  // Terminal can take it — `"terminal" | null` rather than every tab, because
  // each other section owns state and polls of its own, so widening this is a
  // lifecycle job, not a type change. While it is set the Terminal leaves the
  // tab set (no section is ever on screen twice: a pty has ONE size, and two
  // xterms on one shell would SIGWINCH each other) and the upper half shows
  // `dock_tab`, or Files when `dock_tab` is the terminal.
  //
  // Global, like the sides: it is how the person works, not how a repo is
  // laid out, and a per-place slot would re-mount shells on every nav click.
  dock_lower: "terminal" | null;
  // The lower slot's share of the column's height. A FRACTION, not px: the
  // column follows the window, and a px split would need re-clamping on every
  // resize. Clamped to DOCK_LOWER_FRAC_MIN..MAX; written on splitter release.
  dock_lower_frac: number;
  // Files tab: how the tree and the viewer sit relative to each other.
  // "auto" flips to side-by-side once the dock is at least SPLIT_AT wide — a
  // narrow dock has no room for two columns, a wide one wastes half its width
  // stacking. "stack"/"split" pin it.
  files_layout: "auto" | "stack" | "split";
  files_split_pct: number; // 15–85, the tree's WIDTH share when side-by-side
  files_stack_pct: number; // 15–85, the tree's HEIGHT share when stacked
  files_wrap: boolean; // wrap long lines in the source view
  files_md_source: boolean; // markdown/SVG: show source instead of the render
  // Reading size of the RENDERED markdown preview, as a percentage of its
  // normal size (100 = unchanged). Deliberately separate from `ui_rem`: the
  // chrome and a long document are read at different distances, and scaling the
  // whole app to read one README moves every column boundary with it.
  files_md_zoom: number; // MD_ZOOM_MIN–MD_ZOOM_MAX
  files_show_ignored: boolean; // list gitignored entries too (dimmed), .git aside; on by default
  // Show the diff instead of the file. Also a PER-PLACE key (see PlacePanels) —
  // this flat one is only the seed for a place that has never been switched.
  files_diff: boolean;
  // What the diff's "before" is. Global, unlike `files_diff`: it is a question
  // about diffs in general ("what did this branch do" vs "what have I not
  // committed"), and the answer does not change because you walked to another
  // worktree. `base` is the default because it is what the tree's change
  // markers are computed against — a diff that disagreed with the tint that
  // made you click the file would read as a bug in one of them.
  files_diff_base: "base" | "head";
  // Hide anything the branch did not touch: files with no status, directories
  // with a zero count. The tree becomes the branch's diff list. Off by default —
  // a filter you forget you left on looks exactly like a repo that lost its
  // files, which is the trap `files_show_ignored` fell into (see `migrate`).
  files_changed_only: boolean;
  // Dock terminal tab names: `repo|slug` → tab index → user-chosen label.
  // The name persists across restarts; the SHELL never does. A tab with no live
  // shell is seeded back into the strip (see `term_tabs`) and spawns a fresh one
  // when you activate it. Closing a tab explicitly drops its name.
  term_tab_names: Record<string, Record<number, string>>;
  // The dock's shell TAB STRIP per place, `repo|slug` → tab indexes. Shells die
  // with the app, so without this record only NAMED tabs came back — an unnamed
  // tab was remembered exclusively by the accident of having been labelled, and
  // three tabs you had been working in reopened as one. The strip is unioned
  // with whatever shells are actually live, so a tab is never lost by being
  // recorded late.
  //
  // Kept apart from `term_tab_names`: a tab exists whether or not it is named,
  // and the two are edited at different moments. Closing a tab drops it from
  // both.
  term_tabs: Record<string, number[]>;
  // Which dock shell tab was in front, `repo|slug` → tab index. Coming back to
  // a place used to land on the lowest-numbered tab whatever you were last
  // looking at — and since the tab list is rebuilt on every place change, that
  // happened when clicking between places, not only across restarts.
  //
  // Deliberately NOT part of `place_panels`: `panelsFor` returns `{...s, ...p}`,
  // so every key there must also exist as a GLOBAL in `Settings`, and a global
  // would make one place's tab seed another's. Tab 3 in one worktree says
  // nothing about the next. Keyed like `term_tab_names`, and read the same way:
  // a remembered tab that is no longer in the list falls back to the first.
  term_tab_active: Record<string, number>;
  // Which directories are COLLAPSED in the Docs tree, `repo|slug` → paths
  // (`"docs"`, `"docs/adr"`), as `docs::DocEntry::group` spells them.
  //
  // Not a `place_panels` field, and for exactly the reason `term_tab_active`
  // is not: `panelsFor` returns `{...s, ...p}`, so every key there must also
  // exist as a GLOBAL — and "docs/adr is collapsed" is a sentence about one
  // worktree's tree. A global would seed it into places that may not even have
  // that directory on their branch, which is §1.1's premise (seven of eleven
  // places carry a different `docs/` entirely) turned into a settings bug.
  //
  // ⚠ COLLAPSED, not expanded, and the polarity is the design. Absent has to
  // mean "nothing has been collapsed here", i.e. the whole tree is open —
  // which is what the flat list this replaces showed, so no document goes
  // missing by upgrading, and a directory added to the repo tomorrow appears
  // rather than hiding inside a set written before it existed. It also keeps
  // the record empty for every place nobody has customised.
  //
  // Pruned with the other per-place maps when a place goes away (`dropPanels`).
  docs_collapsed: Record<string, string[]>;
  // Which file the Files tab was viewing, per place: `repo|slug` → path.
  // Restored when you come back to a space, so navigating away and returning
  // does not cost you the file you were reading.
  //
  // Out here rather than in `PlacePanels`, for `term_tab_active`'s exact
  // reason: every key there must also exist as a GLOBAL, and a global would
  // seed one place's file into another's. `src/lib.rs` in one worktree says
  // nothing about the next — and unlike a tab index it would be a path that
  // does not even exist over there.
  //
  // Read the same way as `term_tab_active` too: a remembered value that no
  // longer resolves falls back to nothing, silently. `App.tsx` checks the path
  // with `file_readable` before opening it, because a deleted or renamed file
  // would otherwise greet you with an error banner on arrival — the objection
  // that kept this from being stored at all until now.
  //
  // NOT a `| null` and never written empty: absence IS "no file open", and a
  // key whose value is "" would be a path the viewer would try to read.
  files_open: Record<string, string>;
  // Where in that file, when it was opened AT a line — a ⌘-clicked
  // `src/ops.rs:1022` in the terminal, or an agent's `show_doc {line}`. Its own
  // record beside `files_open`, keyed the same way and for the same reason (a
  // line in one place's file means nothing in another's, so no global seed).
  // ABSENT means "no line": opening a file any other way deletes the entry,
  // and so does choosing a view in the viewer, which is what dismisses the
  // marked line. A line past the end of the file is harmless — the viewer marks
  // nothing and stays at the top.
  files_open_at: Record<string, { line: number; col?: number }>;
  // Per-place panel state, keyed `repo|slug` (the same scheme as
  // `term_tab_names`). An entry here means "this place has been SET UP"; its
  // absence means the dock has never been opened there, and such a place starts
  // CLOSED — see `panelsFor`, which deliberately does not let the global
  // `dock_open` seed it. The flat `dock_tab`/`dock_width` DO still seed, since
  // neither is visible until the dock is open. Entries persist across restarts
  // and are pruned when a place or a project goes away.
  place_panels: Record<string, PlacePanels>;
  editor_cmd: string; // "Open in editor" command, e.g. code / cursor / subl
  terminal_cmd: string; // "Open in terminal app" command; {session} → shell-quoted tmux session. "" hides the menu item.
  default_provider: Harness; // app's initial agent
  // The model each harness is preselected on in the new-worktree dialog and the
  // Switch agent sheet. Absent: Claude and Codex use their CLI's default; pi has
  // none worktrees will use, so the first ready model is offered instead.
  default_models: Partial<Record<Harness, string>>;
  /** Each workspace's last New chat pick, by workspace id: what its plain
   *  New chat starts on. Absent: Claude on its default. */
  ws_chat_pick: Record<string, { harness: string; model: string }>;
  ai_auto_resume: boolean; // single-click Enter resumes the selected provider when possible
  // Settings → Agents → Wake (main) for lanes. ON by default (the owner's
  // choice, 2026-12-15): serve's poll types one line into a project's idle
  // (main) Claude when a lane reports to it or a Codex, pi or Kimi lane stops
  // without reporting (`worktrees_api::mainwake`). Serve READS it from this
  // file and never writes it; only an explicit `false` turns the wake off.
  wake_main: boolean;
  update_auto_check: boolean; // poll for releases hourly while visible (manual check always works)
  // The release tag whose update bubble was closed ("" = none). Per VERSION, so
  // a newer release asks again; the gear's dot is not affected (updatepoll.ts).
  update_dismissed: string;
  restore_last: boolean; // on launch, SELECT the place this window was last on (selection-only, never enters)
  // Reopen the window as it was left: size, position, maximized, fullscreen.
  // Read by the BACKEND at launch (winstate.rs), before this file ever runs, so
  // a change takes effect on the next launch. A missing key means ON there too —
  // keep the two defaults in step.
  restore_window: boolean;
  // Sync modal: ferry the Claude transcripts along with the tree. GLOBAL and
  // flat, deliberately not part of `place_panels` — it is a property of how YOU
  // move between two Macs, not of one worktree, and the seed trap `place_panels`
  // documents does not apply to a value with no per-place meaning. It persists
  // because the answer is the same every time for a given person, and re-ticking
  // it on every push is how a checkbox teaches you to ignore it.
  sync_with_sessions: boolean;
  // The folder new projects go in — ONE remembered answer for both "New
  // project…" (its Location) and "Clone from URL…" (its Clone into), written by
  // whichever of them last SUCCEEDED. "" = never chosen: both fall back to the
  // folder the workspace's projects already share, else ~/workspace.
  projects_parent: string;
  collapsed: Record<string, boolean>; // per-project-root collapse
  // The nav's view: All projects (today's nav) or Workspaces (named lists of
  // project references, `workspaces.ts`). Per viewer, like every key here.
  nav_view: "projects" | "workspaces"; // workspaces.ts NavView: settings.ts takes no relative import (settingsmap-check)
  // Workspace view collapse: a workspace by its id, a project under one by
  // `wsProjectKey(id, root)` — apart from `collapsed`, so folding a project in
  // a workspace leaves All projects alone.
  ws_collapsed: Record<string, boolean>;
  // Lanes started by a lane (docs/proposals/lane-children.md §5.1): a row
  // whose lanes are folded away, keyed `<repo>|<slug>`. Absent = open, the
  // default. Per viewer, like the other folds.
  lane_folded: Record<string, boolean>;
  // Settings → General → Beta features → Ideas (the Ideas window, its rail
  // button and ⌘⇧I). Off by default; read ONLY through `beta.ts`
  // (`ideasBeta`), and by the shim at launch (companion.rs `BETA`), which never
  // writes this file. Named workspaces shared this key until they left the
  // beta (2026-11-14); a build from before that still reads it for both, so
  // never retire it. Each beta feature has its OWN `beta_<name>` key.
  beta_ideas: boolean;
  // Settings → General → Beta features → Group chat (sharing a session with a
  // guest, the thread, and the guest's side). Off by default; read ONLY
  // through `beta.ts` (`groupChatBeta`). The engine's rows are never gated.
  beta_group_chat: boolean;
  // Settings → General → Beta features → Workspace chats (a workspace's chats
  // and its memory). Off by default; read ONLY through `beta.ts`
  // (`workspaceChatsBeta`). Its own key, never Ideas'.
  beta_workspace_chats: boolean;
  // Settings → General → Beta features → Where you left off. Off by default;
  // read only through `leftOffBeta`, which gates its listeners and writes.
  beta_left_off: boolean;
  // Settings → General → Beta features → Clean up merged lanes. Off by
  // default; read here only through `autoCleanBeta`, and by serve's poll
  // (`worktrees_api::autoclean::beta_on`), which never writes this file.
  beta_auto_clean: boolean;
  // Where you left off's return rule (returning.ts). Optional so a build with
  // the beta off never introduces these keys into the whole-blob settings save.
  // Absent last activity means a first run, which is deliberately not a return.
  left_off_last_active?: number;
  left_off_shown_day?: string;
  // Group chat's *Use these*: ask once before sending comments with no note
  // (the note is the instruction; without one Codex answered "the plan is
  // unchanged" in the 2026-11-14 rehearsal). False after "Don't ask again".
  use_these_ask_note: boolean;
  hidden_tiers: string[]; // lifecycle tiers hidden in the Places tree (active/idle/dormant)
  sort_mode: "recent" | "alpha" | "manual";
  sort_dir: "asc" | "desc";
  manual_order: Record<string, string[]>; // repo root -> slug order (Manual sort)
  last_seen_version: string; // release-notes gate: "" = fresh install (record silently)
  // §9's init nudge, dismissed per project root. The VALUE is the suggestion's
  // content hash, never a boolean: a repo that later gains a credential file
  // produces a new hash and correctly re-suggests — the file that appears after
  // you dismissed the banner is precisely the one nobody links.
  //
  // ⚠ Two independent dismissal stores exist for this one concept, and that is
  // ACCEPTED rather than accidental (§9 asked for an explicit decision): the CLI
  // keeps its own marker under $XDG_STATE_HOME/worktrees/init-hints/ because
  // ui-state.json lives in the app's config dir and is invisible to it. They
  // gate different surfaces (a `new` hint line vs. this nav banner), they use
  // the same re-suggest rule, and unifying them would mean the CLI reading an
  // app-owned file — a worse dependency than a duplicated boolean-shaped fact.
  init_dismissed: Record<string, string>;
  // Offers silenced by the user, id -> the FINGERPRINT that was dismissed
  // (`offers.ts`). Deliberately the same shape as `init_dismissed` above and not
  // the boolean this replaced: `mcp_nudge_dismissed` was safe only because its
  // one suggestion could never change, which stops being true the moment a
  // second offer exists. A boolean here would silence a question nobody asked.
  //
  // Only ever holds ids that are OFFERS. The states that are problems — a stale
  // or read-only server — are not dismissible and never reach this store.
  offers_dismissed: Record<string, string>;
  // Bumped when a DEFAULT changes in a way that has to reach installs which
  // already persisted the old value. Without it a default flip is invisible to
  // exactly the people who have been running the app — see `migrate`.
  settings_rev: number;
  // The Settings sheet's mode (settings-reorg §4): which sections it DRAWS.
  // Nothing else reads it — a mode hides, it never turns anything off
  // (`settingsMap.ts`, `settingsmap-check.mjs`). Per window, so a phone and a
  // Mac may differ. A fresh install starts in Beginner; a blob from before the
  // key gets Expert (`migrate` rev 5), so nobody who has used the sheet finds a
  // row gone the morning of the release. An older build ignores the key.
  settings_mode: "beginner" | "advanced" | "expert";
  // Lines of scrollback each terminal keeps (xterm's `scrollback`). Floored at
  // what a dock shell's replay needs (`TERM_SCROLLBACK_STEPS[0]`), so a replay
  // is never cut short whatever is chosen; `termresize-check.mjs` pins the
  // floor to the backend's ring.
  term_scrollback: number;
  // Notify while the window is hidden (settings-reorg §6 item 9): "waiting"
  // announces an agent that starts waiting on you; "both" also one that
  // finishes after the window has been away a while (notify.ts). Per window.
  notify_hidden: "off" | "waiting" | "both";
  // NOT settings of this build: a copy of the host's policy (`hostpolicy` in
  // worktrees-api, kept in host-policy.json) for an OLDER one. v0.42.0 and
  // earlier read only this file for Codex permissions and pi project trust,
  // and v0.43 for the auto-fetch cadence and the two dock-shell switches too,
  // so without it a downgrade falls back to the defaults — Auto-review, wider
  // than Ask; Skip; auto-fetch off; scrollback saved — and writes those back.
  // Never read here except by the mirror itself (`hostpolicy-check.mjs` rule
  // 7): every control renders what the HOST answers.
  // Written only after a Settings click the host ACCEPTED, with the value the
  // host then reports, and never at load: the getters answer the EFFECTIVE
  // value, which can come from env or user config while the host holds
  // nothing, and `hostpolicy::migrate_from_ui_state` copies a chosen value
  // from here into a host that lacks the key — so a copy taken at load would
  // turn env or config into host policy. After a click the host has the key,
  // and the migration never copies over one it has. Two edges, accepted: a
  // change made in an older build after a downgrade is ignored on the way
  // back up (the host already has the key), and a host-policy.json deleted by
  // hand gets this copy back at the next boot rather than env and config.
  codex_permissions?: CodexPermissions;
  pi_project_trust?: PiProjectTrust;
  // Background `git fetch origin` cadence in minutes (0 = off, else 5 | 15 | 60).
  fetch_interval_min?: number;
  // Whether a dock shell tab's scrollback is saved and replayed, and whether
  // each tab gets its own command history (`term::PERSIST_SCROLLBACK`,
  // `term::PER_TAB_HISTORY`).
  term_persist_scrollback?: boolean;
  term_per_tab_history?: boolean;
};

/** Current settings revision. Bump ONLY together with a step in `migrate`. */
export const SETTINGS_REV = 5;

/** The scrollback sizes Settings → Terminal offers. The FIRST is the floor:
 *  a dock shell replays up to 256K (`SHELL_RING`), ~3300 lines at 80 columns,
 *  and fewer lines would drop the oldest part of every replay. */
export const TERM_SCROLLBACK_STEPS = [3500, 5000, 10000, 20000, 30000] as const;
/** The nearest offered size; a hand-edited or junk value lands on the default. */
export const clampScrollback = (v: unknown): number => {
  if (typeof v !== "number" || !Number.isFinite(v)) return 5000;
  const min = TERM_SCROLLBACK_STEPS[0];
  const max = TERM_SCROLLBACK_STEPS[TERM_SCROLLBACK_STEPS.length - 1];
  const bound = Math.max(min, Math.min(max, v));
  return TERM_SCROLLBACK_STEPS.reduce((best, s) => (Math.abs(s - bound) < Math.abs(best - bound) ? s : best), min as number);
};

export const DEFAULTS: Settings = {
  ui_rem: 15,
  app_zoom: 1,
  term_family: '"SF Mono", Menlo, Monaco, monospace',
  term_size: 13,
  theme: "riverpup-dark",
  theme_light: "riverpup-light",
  theme_dark: "riverpup-dark",
  density: "comfortable",
  nav_width: 300,
  quiet_chrome: true,
  nav_guides: true,
  nav_ee_in_workspaces: true,
  done_horizon_secs: 12 * 3600,
  done_steps: 3,
  nav_pinned: false,
  nav_hover_reveal: true,
  places_side: "left",
  dock_side: "right",
  usage_place: "strip",
  usage_claude: true,
  usage_codex: true,
  usage_kimi: true,
  pull_requests: true,
  chat_view: true,
  chat_default_v1: true,
  dock_open: false,
  dock_width: 360,
  dock_tab: "files",
  dock_lower: null,
  dock_lower_frac: 0.4,
  files_layout: "auto",
  files_split_pct: 32,
  files_stack_pct: 40,
  files_wrap: false,
  files_md_source: false,
  files_md_zoom: 100,
  files_show_ignored: true,
  files_diff: false,
  files_diff_base: "base",
  files_changed_only: false,
  term_tab_names: {},
  term_tabs: {},
  term_tab_active: {},
  docs_collapsed: {},
  files_open: {},
  files_open_at: {},
  place_panels: {},
  editor_cmd: "code",
  terminal_cmd: "",
  default_provider: "claude",
  default_models: {},
  ai_auto_resume: true,
  wake_main: true,
  update_auto_check: true,
  update_dismissed: "",
  restore_last: true,
  restore_window: true,
  sync_with_sessions: false,
  projects_parent: "",
  collapsed: {},
  nav_view: "projects",
  ws_collapsed: {},
  ws_chat_pick: {},
  lane_folded: {},
  beta_ideas: false,
  beta_group_chat: false,
  beta_workspace_chats: false,
  beta_left_off: false,
  beta_auto_clean: false,
  use_these_ask_note: true,
  hidden_tiers: [],
  sort_mode: "recent",
  sort_dir: "desc",
  manual_order: {},
  last_seen_version: "",
  init_dismissed: {},
  offers_dismissed: {},
  settings_rev: SETTINGS_REV,
  settings_mode: "beginner",
  term_scrollback: 5000,
  notify_hidden: "waiting",
};

/** check_update result — versions the Settings "Version" section renders. */
export type HarnessUpdate = {
  tool: "claude" | "codex" | "kimi" | "pi";
  installed_version: string | null;
  latest_version: string | null;
  install_method: string;
  update_available: boolean;
  update_command: string | null;
  /** The host's by-hand steps for an install it won't update itself. Absent
   *  when the row has an Update button, or the tool is not installed. */
  manual?: HarnessManual;
  /** The folder of another copy of this tool further down PATH. Sent to the
   *  host's own console only: it is a path from that machine. */
  behind_on_path?: string;
};

/** Every string here is fixed on the host, never a path from the machine. */
export type HarnessManual = { why: string; steps: { text: string; command?: string }[] };

export type UpdateInfo = {
  app_version: string;
  cli_version: string | null;
  cli_path: string | null;
  /** Where `cli_path` links to when it is a link (a clone's `make install`). */
  cli_link?: string | null;
  latest: string | null; // release tag, e.g. "v0.2.0"; null offline / no releases
  harnesses: HarnessUpdate[];
};

export const clampRem = (v: number) => Math.max(13, Math.min(22, v));
export const clampTerm = (v: number) => Math.max(10, Math.min(24, v));

// ── app zoom ─────────────────────────────────────────────────────────────
// A STEP TABLE, not a linear range: browser zoom is multiplicative, so a fixed
// +0.1 is a big jump at 0.8 and an invisible one at 3.0. Coarser as it climbs,
// matching what Safari/Chrome do. 1 is always a member so ⌘0 lands on a step.
export const ZOOM_STEPS = [0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3] as const;
const ZOOM_MIN = ZOOM_STEPS[0];
const ZOOM_MAX = ZOOM_STEPS[ZOOM_STEPS.length - 1];

/** Nearest legal zoom step. Also the guard against a garbage persisted value —
 *  a NaN reaching `set_zoom` is a window nobody can zoom back out of. */
export function clampZoom(v: number): number {
  if (!Number.isFinite(v)) return DEFAULTS.app_zoom;
  const bound = Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, v));
  return ZOOM_STEPS.reduce((best, s) => (Math.abs(s - bound) < Math.abs(best - bound) ? s : best), ZOOM_STEPS[0] as number);
}

/** One step up (`dir` 1) or down (-1); saturates at the ends. */
export function stepZoom(v: number, dir: 1 | -1): number {
  const cur = clampZoom(v);
  const i = ZOOM_STEPS.indexOf(cur as (typeof ZOOM_STEPS)[number]);
  return ZOOM_STEPS[Math.max(0, Math.min(ZOOM_STEPS.length - 1, i + dir))];
}

/** Push the zoom to the webview. Unlike `applySettings` this is an IPC round
 *  trip, so it is NOT folded into it: it is called once at startup and again
 *  only when the factor actually CHANGES. Failure is logged, never thrown —
 *  a webview that refuses to zoom must not take the app down with it, and in
 *  the browser harness there is no webview at all. */
/** `keep` is the companion's: the person chose this factor for that window, so
 *  the shim keeps it as the window's own (main's is the `app_zoom` setting). */
let zoomApplied: number | null = null;
export function applyZoom(v: number, keep = false): void {
  const factor = clampZoom(v);
  if (zoomApplied === factor && !keep) return;
  zoomApplied = factor;
  invoke("set_zoom", keep ? { factor, keep } : { factor }).catch(() => {
    /* harness / older backend — the page simply stays at 1 */
  });
}

// ── markdown preview zoom ───────────────────────────────────────────────────
// Discrete stops, not a free number: a reading size is chosen by pressing a key
// until it looks right, and 1%-at-a-time makes that a dozen presses. The steps
// widen as they climb because the difference between 175 and 180 is invisible
// while the difference between 90 and 100 is not.
export const MD_ZOOM_STEPS = [70, 80, 90, 100, 110, 125, 150, 175, 200] as const;
export const MD_ZOOM_MIN = MD_ZOOM_STEPS[0];
export const MD_ZOOM_MAX = MD_ZOOM_STEPS[MD_ZOOM_STEPS.length - 1];
/** Snap to the nearest stop — a persisted value from an older/newer build (or a
 *  hand-edited ui-state.json) must still land on something the buttons can move. */
export const clampMdZoom = (v: number) => {
  if (!Number.isFinite(v)) return DEFAULTS.files_md_zoom;
  const bound = Math.max(MD_ZOOM_MIN, Math.min(MD_ZOOM_MAX, v));
  return MD_ZOOM_STEPS.reduce((best, s) => (Math.abs(s - bound) < Math.abs(best - bound) ? s : best), MD_ZOOM_STEPS[0] as number);
};
/** Next stop up (`+1`) or down (`-1`); returns the same value at either end. */
export function stepMdZoom(v: number, dir: 1 | -1): number {
  const cur = clampMdZoom(v);
  const i = MD_ZOOM_STEPS.indexOf(cur as (typeof MD_ZOOM_STEPS)[number]);
  return MD_ZOOM_STEPS[Math.max(0, Math.min(MD_ZOOM_STEPS.length - 1, i + dir))];
}

// ── column geometry ─────────────────────────────────────────────────────────
// The window is rail + nav + main + dock + rail. Only `main` is elastic, so
// both panels need a ceiling derived from the CURRENT viewport — a flat cap either
// strands space on a big screen (the old dock cap of 680 left ~470px unusable
// when fullscreen) or overflows a small one, which is what made the topbar's
// flex children pile on top of each other.
export const RAIL_W = 44; // keep in sync with --rail-w (tokens.css)
// Both rails are permanent columns — one holds Places, the other picks the
// dock tab — so the elastic center is short two of them. Unless both halves
// share an edge: then they are ONE strip (`railsMerged`) and the center gets
// the second 44px back. Every geometry helper below takes the rail total.
export const RAILS_W = RAIL_W * 2;

/** Places and the dock on the same edge render as one rail. */
export const railsMerged = (s: Pick<Settings, "places_side" | "dock_side">) => s.places_side === s.dock_side;
/** The four layouts Settings → Layout offers: the 2×2 of the two sides, in
 *  the order the tiles show them. GENERATED, not listed, so there is no second
 *  copy of the sides to drift from what App builds; `order` names the regions
 *  left to right for the tile's caption and schematic. */
export type LayoutTile = { places: "left" | "right"; dock: "left" | "right"; name: string; order: ("nav" | "agent" | "reference")[] };
export const LAYOUT_TILES: LayoutTile[] = (["left", "right"] as const).flatMap((places) =>
  ([places === "left" ? "right" : "left", places] as const).map((dock): LayoutTile => {
    const core: LayoutTile["order"] = dock === "left" ? ["reference", "agent"] : ["agent", "reference"];
    return {
      places, dock,
      name: places === "left" ? (dock === "right" ? "Classic" : "Agent right") : (dock === "left" ? "Mirrored" : "Agent left"),
      order: places === "left" ? ["nav", ...core] : [...core, "nav"],
    };
  }));
/** Total rail width for a layout: one strip when merged, two otherwise. */
export const railsWidth = (s: Pick<Settings, "places_side" | "dock_side">) => (railsMerged(s) ? RAIL_W : RAILS_W);
export const MAIN_MIN = 420; // center-pane floor: below it the topbar can't lay out
export const NAV_MIN = 220;
export const NAV_MAX = 460;
export const DOCK_MIN = 240;
// The lower slot's split, and the heights below which the column cannot hold
// both halves (the upper tab needs its header + a usable body, the lower shell
// its strip + five rows at 13px). Under them the Terminal renders as a tab
// again WITHOUT touching the setting — see `lowerFits`.
export const DOCK_LOWER_FRAC_MIN = 0.25;
export const DOCK_LOWER_FRAC_MAX = 0.6;
export const DOCK_UPPER_MIN_H = 160;
export const DOCK_LOWER_MIN_H = 140;
export const clampLowerFrac = (v: number) =>
  Number.isFinite(v) ? Math.min(DOCK_LOWER_FRAC_MAX, Math.max(DOCK_LOWER_FRAC_MIN, v)) : DEFAULTS.dock_lower_frac;
/** The splits at which a column `h` px tall holds both halves, or null when
 *  none does. The splitter is clamped to THIS range, never the global one —
 *  at the 560px window minimum the column is ~490px and 0.25 of it is under
 *  the lower floor, so a drag clamped only to 0.25..0.6 could release onto a
 *  split that turns the slot into a tab, with no control left to undo it. */
export const lowerRange = (h: number): [number, number] | null => {
  if (!(h > 0)) return null;
  const lo = Math.max(DOCK_LOWER_FRAC_MIN, DOCK_LOWER_MIN_H / h);
  const hi = Math.min(DOCK_LOWER_FRAC_MAX, 1 - DOCK_UPPER_MIN_H / h);
  return lo <= hi ? [lo, hi] : null;
};
/** Can a column `h` px tall hold both halves at all? Only the WINDOW can
 *  make this false — a stored split that does not fit is drawn moved into
 *  range (`lowerFracFor`), not turned into a tab. */
export const lowerFits = (h: number) => lowerRange(h) !== null;
/** The split drawn in a column `h` px tall: the stored one, moved into range. */
export const lowerFracFor = (h: number, frac: number) => {
  const f = clampLowerFrac(frac);
  const r = lowerRange(h);
  return r ? Math.min(r[1], Math.max(r[0], f)) : f;
};
/** The tab the UPPER half shows: never the section that has the lower slot. */
export const upperTab = (tab: Settings["dock_tab"], lower: Settings["dock_lower"]): Settings["dock_tab"] =>
  lower !== null && tab === lower ? "files" : tab;

/** Usable width for the columns. clientWidth, not innerWidth: innerWidth counts
 * the scrollbar gutter, which silently eats MAIN_MIN's reserve (~15px) in a
 * browser harness. Single definition — App tracks it in state via this too. */
export const viewportWidth = () =>
  typeof document === "undefined" ? 1440 : document.documentElement.clientWidth || window.innerWidth;
const viewport = viewportWidth;

/** Widest the nav may be while `dockW` of dock is on screen. */
export const navCeiling = (dockW = 0, w = viewport(), railsW = RAILS_W) =>
  Math.max(NAV_MIN, Math.min(NAV_MAX, w - railsW - MAIN_MIN - dockW));
/** Widest the dock may be while `navW` of nav is on screen. */
export const dockCeiling = (navW = 0, w = viewport(), railsW = RAILS_W) =>
  Math.max(DOCK_MIN, w - railsW - navW - MAIN_MIN);

export const clampNav = (v: number, dockW = 0, w = viewport(), railsW = RAILS_W) =>
  Math.max(NAV_MIN, Math.min(navCeiling(dockW, w, railsW), v));
export const clampDock = (v: number, navW = 0, w = viewport(), railsW = RAILS_W) =>
  Math.max(DOCK_MIN, Math.min(dockCeiling(navW, w, railsW), v));

/** What the columns actually render as right now. Preferences in `Settings` are
 * INTENT and are never rewritten by fitting — a window that gets too narrow
 * hides the dock, and growing it back brings the dock back, because `dock_open`
 * still says "open". Degrade order: shrink the dock, then drop it, then let the
 * nav take its own (already viewport-capped) width. */
export type Fit = { navShown: boolean; navW: number; dockShown: boolean; dockW: number; mainW: number; tight: boolean };

/** Below this the topbar can't hold the status badges AND a readable slug, so
 * the badges retire — they're duplicated in the nav row.
 * Measured against the SPACE HEADER's width (main + dock), not `mainW`: the
 * header spans both columns, so a wide dock gives it room the center pane
 * alone does not have. */
export const MAIN_TIGHT = 560;

/** Under this window width a pinned sidebar is drawn as the overlay instead of
 * a column: beside it a phone's page left the chat 82px. Below any width the
 * desktop window can take (900px minimum) short of 150% zoom. `nav_pinned` is
 * intent and is not rewritten, so the host's own window keeps its column. */
export const NAV_COLUMN_MIN = 600;

export function fitLayout(s: Settings, dockEligible: boolean, w = viewport()): Fit {
  const railsW = railsWidth(s);
  // Only a PINNED sidebar is a column. Unpinned it is an overlay App draws
  // over the terminal, so it owns no track and takes no width from anything.
  const navShown = s.nav_pinned && w >= NAV_COLUMN_MIN;
  let dockShown = s.dock_open && dockEligible;
  // reserve the dock's floor while sizing the nav, so the two can't both win
  let navW = navShown ? clampNav(s.nav_width, dockShown ? DOCK_MIN : 0, w, railsW) : 0;
  let dockW = dockShown ? clampDock(s.dock_width, navW, w, railsW) : 0;
  if (dockShown && w - railsW - navW - dockW < MAIN_MIN) {
    // both floors together don't fit (possible at the 900px minWidth) — the
    // dock yields, and the nav reclaims the width it lent to the reservation
    dockShown = false;
    dockW = 0;
    navW = navShown ? clampNav(s.nav_width, 0, w, railsW) : 0;
  }
  const mainW = w - railsW - navW - dockW;
  return { navShown, navW, dockShown, dockW, mainW, tight: mainW + dockW < MAIN_TIGHT };
}

/** Write the visual settings to the DOM as CSS vars / data-attrs. Cheap; safe to call often.
 * Column widths are NOT written here — they depend on the viewport and on
 * whether a place is selected, so App owns them (see the fitLayout effect). */
export function applySettings(s: Settings) {
  const root = document.documentElement;
  root.style.setProperty("--ui-rem", `${clampRem(s.ui_rem)}px`);
  root.style.setProperty("--term-family", s.term_family);
  root.style.setProperty("--term-size", `${clampTerm(s.term_size)}px`);
  root.dataset.theme = resolveTheme(s);
  root.dataset.density = s.density;
  root.dataset.guides = s.nav_guides ? "on" : "off";
  // Normalised to one of the two here rather than passed through: a hand-edited
  // ui-state.json holding anything else would otherwise leave the attribute
  // set to a value no rule matches, which reads as the unmirrored layout but
  // with `settings.places_side` still saying something App.tsx has to guess at.
  root.dataset.placesSide = s.places_side === "right" ? "right" : "left";
  // The dock's border and resizer edge key on this, not on `placesSide`:
  // since rev 4 the two are independent.
  root.dataset.dockSide = s.dock_side === "left" ? "left" : "right";
}

/** What an install from before Riverpup's themes is drawn in when its file names none. */
const LEGACY_THEMES = { theme: "tokyo-night", theme_light: "tokyo-day", theme_dark: "tokyo-night" } as const;
// Older installs can have theme:"dark", no theme, or System without a pair.
// Preserve their original fallback even when the fresh-install defaults change.
function normalizeTheme(t: unknown): ThemeSetting {
  if (t === "system" || THEMES.some((x) => x.id === t)) return t as ThemeSetting;
  return LEGACY_THEMES.theme;
}
// System-pair pickers only accept a theme of the right appearance.
function normalizePair(t: unknown, appearance: "light" | "dark", fallback: ThemeId): ThemeId {
  const hit = THEMES.find((x) => x.id === t && x.appearance === appearance);
  return hit ? hit.id : fallback;
}

/** Re-apply defaults that changed since the persisted revision. Mutates `s`;
 *  returns whether anything moved, which is also whether it must be SAVED —
 *  an unsaved migration re-runs on every launch and would keep overwriting a
 *  deliberate later choice.
 *
 *  rev 1 — `files_show_ignored` flipped to true. A tree that withholds entries
 *  with nothing on screen admitting it does not read as a filter, it reads as a
 *  broken listing: the files a session had just written were simply absent.
 *
 *  rev 2 — the sidebar became pinned/auto-hide/hidden and the lens rail was
 *  retired. EVERYONE lands on the new default (unpinned + hover), deliberately:
 *  auto-hide is the shape the app is now designed around, not a preference an
 *  old install gets to keep. The two dead keys are DELETED rather than left to
 *  rot — `loadSettings` merges the stored blob over DEFAULTS, so anything not
 *  removed here is copied forward into ui-state.json on the next save forever.
 *
 *  rev 4 — `dock_side` split off `places_side`, which used to move BOTH halves.
 *  An install from before it gets the dock opposite its nav, i.e. exactly the
 *  layout it had. Keyed on the REVISION, never on the key being absent: the
 *  stored blob is merged over DEFAULTS before this runs, so `dock_side` is
 *  always present here — a presence test would hand every mirrored install
 *  the default "right", put its dock beside its nav and merge its rails.
 *  `layout-check.mjs` pins that.
 *
 *  rev 5 — Settings gained modes (Beginner / Advanced / Expert). A blob that
 *  existed before the key gets EXPERT, so nobody who has been using the sheet
 *  finds a row gone; a fresh install (no blob at all) keeps the default,
 *  Beginner. The opposite of rev 2, on purpose: hiding is a convenience, not a
 *  shape the app is built around. Keyed on the revision and on `fresh`, never
 *  on the key being absent (it is always present after the DEFAULTS merge). */
function migrate(s: Settings, from: number, fresh: boolean): boolean {
  if (from >= SETTINGS_REV) return false;
  if (from < 1) s.files_show_ignored = DEFAULTS.files_show_ignored;
  if (from < 2) {
    delete (s as Partial<Settings> & { nav_collapsed?: unknown }).nav_collapsed;
    delete (s as Partial<Settings> & { lens?: unknown }).lens;
    s.nav_pinned = DEFAULTS.nav_pinned;
    s.nav_hover_reveal = DEFAULTS.nav_hover_reveal;
  }
  if (from < 3) {
    // A user who silenced the Home card stays silenced: carry the boolean over
    // as the fingerprint the card actually stood for. Dropping it instead would
    // re-ask a question they already answered, on the very release that claims
    // to have fixed how we ask.
    const legacy = (s as Partial<Settings> & { mcp_nudge_dismissed?: unknown }).mcp_nudge_dismissed;
    s.offers_dismissed = { ...DEFAULTS.offers_dismissed, ...(s.offers_dismissed ?? {}) };
    if (legacy === true) s.offers_dismissed["mcp-server"] = "absent";
    delete (s as Partial<Settings> & { mcp_nudge_dismissed?: unknown }).mcp_nudge_dismissed;
  }
  if (from < 4) s.dock_side = s.places_side === "right" ? "left" : "right";
  if (from < 5) s.settings_mode = fresh ? DEFAULTS.settings_mode : "expert";
  s.settings_rev = SETTINGS_REV;
  return true;
}

export async function loadSettings(): Promise<Settings> {
  watchFile();
  const { settings, save } = await readSettings();
  if (save) saveSettings(settings);
  return settings;
}

/** `ui-state.json` as `loadSettings` reads it, and whether a migration changed
 *  it (`save`), WITHOUT writing anything. A pane window (app/src/pane/) reads
 *  settings through this alone: main owns that file whole, and a second
 *  whole-blob writer loses the other's changes (pane-boundary-check.mjs). */
export async function readSettings(): Promise<{ settings: Settings; save: boolean }> {
  try {
    const raw = await invoke<Partial<Settings> | null>("get_settings");
    const file = copy(raw); // before anything below touches it
    // No blob at all: a fresh install (or a remote window's first visit to
    // this client). Only these installs get the new theme defaults.
    const fresh = raw === null || raw === undefined || typeof raw !== "object" || Object.keys(raw).length === 0;
    const s = { ...DEFAULTS, ...(raw ?? {}) };
    // Retired key: the per-project "Agent setup" nav banner's dismissals. The
    // banner became the project's to-do badge (`projectTodos.ts`), which is
    // not dismissible — it leaves when the work is done. An old ui-state.json
    // still carries the key; drop it here so the next whole-blob save stops
    // copying it forward (the merge above would keep it forever otherwise).
    delete (s as Partial<Settings> & { agent_setup_dismissed?: unknown }).agent_setup_dismissed;
    // NOT retired, though this build never reads them: the five host-policy
    // keys (`codex_permissions`, `pi_project_trust`, `fetch_interval_min`,
    // `term_persist_scrollback`, `term_per_tab_history`) stay in the blob,
    // untouched, as an older build's copy of host policy (see the type).
    // Deleting them here made every downgrade reset Codex to Auto-review.
    // `hostpolicy-check.mjs` rule 6 pins it.
    s.usage_claude = typeof s.usage_claude === "boolean" ? s.usage_claude : true;
    s.usage_codex = typeof s.usage_codex === "boolean" ? s.usage_codex : true;
    s.usage_kimi = typeof s.usage_kimi === "boolean" ? s.usage_kimi : true;
    s.pull_requests = typeof s.pull_requests === "boolean" ? s.pull_requests : true;
    // On by default since 2026-11-25. A stored value is kept: every blob saved
    // since #45 holds one (whole-blob saves), and false there may be a choice.
    s.restore_last = typeof s.restore_last === "boolean" ? s.restore_last : true;
    s.nav_ee_in_workspaces = typeof s.nav_ee_in_workspaces === "boolean" ? s.nav_ee_in_workspaces : true;
    // Whole-blob settings give every existing install an explicit false. The
    // marker applies the new default once, then leaves later user choices alone.
    const needsChatDefaultMigration = raw?.chat_default_v1 !== true;
    if (needsChatDefaultMigration) s.chat_view = true;
    else if (typeof s.chat_view !== "boolean") s.chat_view = DEFAULTS.chat_view;
    s.chat_default_v1 = true;
    if (!fresh) {
      s.theme = normalizeTheme(raw.theme);
      s.theme_light = normalizePair(raw.theme_light, "light", LEGACY_THEMES.theme_light);
      s.theme_dark = normalizePair(raw.theme_dark, "dark", LEGACY_THEMES.theme_dark);
    }
    // Same reason as the themes above: these two are read straight into the
    // render (`doneBounds` → an inline opacity), so a hand-edited or truncated
    // ui-state.json must be corrected HERE rather than everywhere they are used.
    s.done_horizon_secs = snapHorizon(s.done_horizon_secs);
    s.done_steps = clampSteps(s.done_steps);
    if (typeof s.projects_parent !== "string") s.projects_parent = "";
    if (s.nav_view !== "workspaces") s.nav_view = "projects";
    if (!s.ws_collapsed || typeof s.ws_collapsed !== "object") s.ws_collapsed = {};
    if (!s.ws_chat_pick || typeof s.ws_chat_pick !== "object") s.ws_chat_pick = {};
    if (!s.lane_folded || typeof s.lane_folded !== "object") s.lane_folded = {};
    if (s.beta_ideas !== true) s.beta_ideas = false;
    if (s.beta_group_chat !== true) s.beta_group_chat = false;
    if (s.beta_workspace_chats !== true) s.beta_workspace_chats = false;
    if (s.beta_left_off !== true) s.beta_left_off = false;
    if (s.beta_auto_clean !== true) s.beta_auto_clean = false;
    // On unless explicitly off: serve reads the same rule (`mainwake::setting_on`).
    if (s.wake_main !== false) s.wake_main = true;
    if (s.left_off_last_active !== undefined
      && (typeof s.left_off_last_active !== "number" || !Number.isFinite(s.left_off_last_active) || s.left_off_last_active < 0))
      delete s.left_off_last_active;
    if (s.left_off_shown_day !== undefined
      && (typeof s.left_off_shown_day !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(s.left_off_shown_day)))
      delete s.left_off_shown_day;
    if (s.use_these_ask_note !== false) s.use_these_ask_note = true;
    if (!isHarness(s.default_provider)) s.default_provider = HARNESSES[0];
    // A tab that no longer exists must land on Files, globally AND per place.
    // Without this, `"automations"` (the tab removed after 0.40.1) persisted in
    // ui-state.json fell through the dock body's ternary to the Terminal with
    // no rail button lit, and `panelsFor` would keep handing it back forever.
    if (!isDockTab(s.dock_tab)) s.dock_tab = "files";
    // Both sides normalised BEFORE `migrate`, whose rev-4 step reads
    // `places_side` to derive `dock_side`: a junk value must not turn into a
    // layout nobody chose.
    if (s.places_side !== "right") s.places_side = "left";
    if (s.dock_side !== "left") s.dock_side = "right";
    // Terminal-only until widened (see `dock_lower`): anything else, including
    // a tab an older or newer build might have written, means "no lower slot".
    if (s.dock_lower !== "terminal") s.dock_lower = null;
    s.dock_lower_frac = clampLowerFrac(s.dock_lower_frac);
    if (s.place_panels && typeof s.place_panels === "object") {
      for (const p of Object.values(s.place_panels)) {
        // Only a value that IS there and is wrong: an absent one is left absent
        // rather than filled in (the seed trap on `place_panels`, CLAUDE.md).
        if (p && typeof p === "object" && p.dock_tab !== undefined && !isDockTab(p.dock_tab)) p.dock_tab = "files";
        // The chat view's choice is one of its two words or nothing. Dropped
        // rather than mapped, since absent uses the provider's default.
        if (p && typeof p === "object" && p.agent_view !== undefined && !isAgentView(p.agent_view)) delete p.agent_view;
      }
    }
    // A hand-edited model string must still be data before it can reach argv.
    // Read into a scroll position and a row index, so it must be numbers.
    s.files_open_at = Object.fromEntries(Object.entries(s.files_open_at && typeof s.files_open_at === "object" ? s.files_open_at : {})
      .filter(([, v]) => !!v && Number.isInteger(v.line) && v.line >= 1 && (v.col == null || (Number.isInteger(v.col) && v.col >= 1))));
    s.default_models = Object.fromEntries(Object.entries(s.default_models && typeof s.default_models === "object" ? s.default_models : {})
      .filter(([h, m]) => isHarness(h) && typeof m === "string" && /^[A-Za-z0-9._/:-]{1,200}$/.test(m) && !m.startsWith("-")));
    const migratedRevision = migrate(s, typeof raw?.settings_rev === "number" ? raw.settings_rev : 0, fresh);
    // After `migrate`, which sets it: a hand-edited or newer-build value that is
    // not one of the three draws as Expert, the mode that hides nothing.
    if (s.settings_mode !== "beginner" && s.settings_mode !== "advanced" && s.settings_mode !== "expert") s.settings_mode = "expert";
    s.term_scrollback = clampScrollback(s.term_scrollback);
    if (s.notify_hidden !== "off" && s.notify_hidden !== "waiting" && s.notify_hidden !== "both") s.notify_hidden = DEFAULTS.notify_hidden;
    const save = needsChatDefaultMigration || !!migratedRevision;
    disk = file;
    // What loading made of the file is not a change of the person's, so it never
    // goes over another window's; a migration is one, and is told from the file.
    mine = save ? file : copy(s);
    return { settings: s, save };
  } catch {
    // The window now draws the defaults, which are no change to anyone's file:
    // told from an earlier load's settings, the next save would write them over it.
    mine = copy(DEFAULTS);
    disk = null;
    return { settings: { ...DEFAULTS }, save: false };
  }
}

// ── saving ────────────────────────────────────────────────────────────────
// The Mac app and every browser hold a copy of this file, loaded once, and a
// save writes the file WHOLE. Written straight from the copy, one that has been
// open since morning put back everything another had changed since. So a save is
// a three-way merge done HERE: what this window changed since its last save,
// laid over the file as it is now. The host only refuses a save made over a file
// that has moved on (`was`), and the merge is made again over the newer one.
// settings-merge-check.mjs runs two windows against one file.
type Blob = Record<string, unknown>;
const isBlob = (v: unknown): v is Blob => typeof v === "object" && v !== null && !Array.isArray(v);
/** As the file would hold it: a copy, with no `undefined` in it. */
const copy = (v: unknown): Blob => { const c: unknown = JSON.parse(JSON.stringify(v ?? {})); return isBlob(c) ? c : {}; };
/** `theirs` with what changed from `base` to `ours`, records key by key (a
 *  place's panels are its own), anything else as one value. Every other key of
 *  `theirs` stays, the ones this build has never heard of included. */
export function mergeSettings(base: Blob, ours: Blob, theirs: Blob): Blob {
  const out = { ...theirs };
  for (const k of new Set([...Object.keys(base), ...Object.keys(ours)])) {
    const was = base[k], now = ours[k], there = theirs[k];
    if (JSON.stringify(was) === JSON.stringify(now)) continue;
    if (!(k in ours)) delete out[k];
    else out[k] = isBlob(now) && isBlob(there) ? mergeSettings(isBlob(was) ? was : {}, now, there) : now;
  }
  return out;
}

/** The host's refusal: the file is not the one this save was made over. */
const SETTINGS_CHANGED = "settings-changed";
const SAVE_TRIES = 5;
/** This window's settings as of its last load or save: what a change is told by. */
let mine: Blob = copy(DEFAULTS);
/** The file as this window last knew it; null when it must be read again. */
let disk: Blob | null = null;
let pending: Settings | null = null;
let saving = false;

async function flush(): Promise<void> {
  if (saving) return; // the one under way takes `pending` when it is done
  saving = true;
  try { await drain(); } finally { saving = false; }
}

async function drain(): Promise<void> {
  while (pending) {
    const s = pending;
    pending = null;
    const ours = copy(s);
    for (let i = 0; i < SAVE_TRIES; i++) {
      try {
        // No await before the write while the file is known: a page that is going
        // away gets one message out, not two (`saveSettingsNow`).
        if (!disk) disk = copy(await invoke("get_settings"));
        const next = mergeSettings(mine, ours, disk);
        // The file has always held every default, and a later build tells an old
        // install from a new one by that. The default, never this window's own
        // value: one another window removed would come back.
        // A file with settings and no theme is an existing install's, which
        // keeps the colours from before Riverpup's were the default.
        const fill = Object.keys(disk).length ? { ...DEFAULTS, ...LEGACY_THEMES } : DEFAULTS;
        for (const [k, v] of Object.entries(copy(fill))) if (!(k in next)) next[k] = v;
        const was = disk;
        await invoke("set_settings", { settings: next, was });
        disk = next;
        mine = ours;
        break;
      } catch (e) {
        // Anything else is a harness or a lost engine: `mine` has not moved, so
        // the next save carries this one's changes too.
        if (!String(e).includes(SETTINGS_CHANGED)) break;
        disk = null;
      }
    }
  }
}

/** Know the file again as the window comes back to the front: a save made as the
 *  page goes away has one try, and one made over an old file is refused. */
async function refresh(): Promise<void> {
  const knew = disk;
  if (!knew || saving) return;
  try {
    const now = copy(await invoke("get_settings"));
    if (disk === knew && !saving) disk = now;
  } catch { /* the next save asks */ }
}
let watching = false;
function watchFile() {
  if (watching || typeof window === "undefined") return;
  watching = true;
  window.addEventListener("focus", () => void refresh());
  document.addEventListener("visibilitychange", () => { if (!document.hidden) void refresh(); });
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;
export function saveSettings(s: Settings) {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => { pending = s; void flush(); }, 250);
}

/** A save that cannot wait out the debounce because the page is going away. */
export function saveSettingsNow(s: Settings) {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  pending = s;
  void flush();
}
