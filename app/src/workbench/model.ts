import type { Denial } from "../PrivacyCard";
import type { DocTarget } from "../doc/source";
import { type Harness } from "../harness";
import { type UnreportedFinish } from "../lanemark";
import { type ComponentType } from "react";

import * as Icons from "../icons";

import { type StatusReport } from "../StatusSheet";
import { type By, type LaunchedBy, type RemoteInstruction, type RemoteSend } from "../provenance";
import type { Elsewhere, Lineage, Link } from "../lineage";
import { type WsTab } from "../navHistory";
import { type PlacePanels, type Settings } from "../settings";

export type Declared = {
  lifecycle?: string;
  pinned?: boolean;
  /// Display name. The slug stays the identity (see store.rs) — this only
  /// changes what a place is CALLED. Use `nameOf(place)` to render either.
  title?: string;
  note?: string;
  last_opened_epoch?: number;
  /// When Claude last FINISHED a task here (see store.rs). Opening a session
  /// never sets it — only work does.
  last_worked_epoch?: number;
  /// When the user last SAW this place's afterglow (see store.rs): selected in a
  /// visible window for a dwell, or entered. Forward-only, and absent falls back
  /// to `last_opened_epoch` — see `seenEpoch`. A finish newer than this is
  /// UNREAD and holds tier 1 however old it is.
  last_seen_epoch?: number;
  /// The cached "Ask Claude" read of this place (`ai_status_report`, lib.rs).
  /// Not a known key of `Declared` in Rust — it round-trips through `extra`,
  /// which is why it shows up here as a plain key on the declared JSON.
  status_report?: StatusReport | null;
  /// Server Edition Phase 2 provenance (store.rs, ./provenance): who launched
  /// the agent through serve, the last instruction file a paired DEVICE wrote
  /// here, and who set the note and title through serve.
  launched_by?: LaunchedBy;
  last_remote_instruction?: RemoteInstruction;
  last_remote_send?: RemoteSend;
  note_by?: By;
  title_by?: By;
  /// Lane children (store.rs, ./lineage): read through `Place.lineage`, which
  /// core resolves — never from these links directly.
  started_by?: Link | Elsewhere;
  handed_to?: Link;
  under?: Link;
} | null;

export type AgentSession = { name: string; up: boolean; model?: string | null };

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
  /// All three are already in the backend's `ls --json` (model.rs) and were
  /// simply dropped at the TS boundary. The status check reads them, and a row
  /// that has them can render a commit subject without a second round trip.
  upstream?: string | null;
  created_epoch?: number | null;
  last_commit_subject?: string | null;
  tmux_session: { name: string; up: boolean };
  /** `model`: what the live agent last replied with, display-named (`Opus 5.5`,
   *  or codex's id verbatim); null before its first reply. */
  agent_sessions?: Record<Harness, AgentSession>;
  last_commit_epoch?: number | null;
  claude_session_present: boolean;
  /// The AI profile the LIVE session was started with, and whether that profile
  /// has been edited since. Both come from the launch stamp, so a place with no
  /// stamp simply has no badge.
  profile_name?: string | null;
  profile_stale?: boolean;
  declared: Declared;
  lifecycle_effective: string;
  /// Who started this place and where it hangs, resolved by core
  /// (`lineage::Lineage`). The nav's tree is `lineage.parent` alone.
  lineage?: Lineage;
  /// A lane that finished and never reported to the place its reports go to,
  /// from the engine (`lanefinish`). Display only: see `lanemark.ts`.
  unreported_finish?: UnreportedFinish;
};

// Arm keys for the topbar Close (bare control) and the ctx-menu "Close session"
// (popover). Namespaced so they never collide with the PROJECT remove arms
// (`hdr|`, `proj|`) sharing `confirmRm` — removing a worktree is a dialog now
// (RemoveDialog) and holds no arm at all. The menu's own dismissal clears
// `closectx|` too, but it is not the only thing that may — see isBareArm.
export const closeKey = (repo: string, slug: string) => `close|${repo}|${slug}`;

/** The "nothing collapsed" answer for a place with no `docs_collapsed` entry,
 *  which is most of them. One frozen array rather than a fresh `[]` per render:
 *  `DocsPane` derives a `Set` from it with `useMemo`, and a new identity every
 *  render would rebuild that set on every keystroke in the filter box. */
export const EMPTY_PATHS: string[] = [];

/** The same frozen-empty trick for a project whose snapshot has not arrived,
 *  so a lookup against it allocates nothing per render. */
export const EMPTY_PLACES: Place[] = [];

export const basename = (p: string) => p.replace(/\/+$/, "").split("/").pop() || p;

/** What a place is CALLED. The slug remains its identity — the directory, the
 *  tmux session and "Copy path" are all still slug-derived — so anywhere this
 *  is rendered the slug must stay reachable rather than be replaced outright. */
export const nameOf = (p: { slug: string; declared?: Declared }) => p.declared?.title?.trim() || p.slug;

/** One entry of `DOCK_RAIL` (declared inside App, which owns the icons). */
export type RailTab = Settings["dock_tab"] | WsTab;

export type DockRailItem = { key: RailTab; track: string; icon: React.ReactNode; title: string };

export function ago(epoch?: number): string {
  if (!epoch) return "";
  const s = Math.floor(Date.now() / 1000) - epoch;
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}

/** The nav row's provider mark: the Claude spark or the OpenAI blossom (Codex),
 *  nothing when no agent is live. The SVG is aria-hidden, so the span carries
 *  the label; `title` is the hover. Sized in `em` by `.g-agent svg`, so it
 *  follows the glyph cluster's font (and `--ui-rem`), not a fixed px. */
export const HARNESS_MARK: Record<Harness, ComponentType<{ size?: number }>> = {
  claude: Icons.ClaudeMark,
  codex: Icons.OpenAIMark,
  pi: Icons.PiMark,
  kimi: Icons.KimiMark,
};

// ── right dock: files + embedded terminal ───────────────────────────────────
// The Files tab (tree, viewers, split layout) lives in FilesPane.tsx. Both are
// at MODULE scope — components defined inside App() remount every render.

// Files-tab layout cycle for the dock header button.
export const NEXT_FILES_LAYOUT: Record<Settings["files_layout"], Settings["files_layout"]> = {
  auto: "stack", stack: "split", split: "auto",
};

export type Stray = { path: string; branch: string | null; slug: string };

export type Snapshot = { repo: string; prefix: string; places: Place[]; unborn?: boolean; strays?: Stray[] };

export type ProjectView = { root: string; ok: boolean; error: string | null; snapshot: Snapshot | null; name?: string | null; private?: boolean;
  /** With `ok: false`: the folder is not there. Absent, it could not be opened (or the host is too old to say which). */
  missing?: boolean;
  /** With `ok: false`: macOS refuses the folder (`macprivacy::Denial`). */
  denial?: Denial | null };

export type Workspace = { projects: ProjectView[] };

export type Surface = "main" | "dock" | "read" | "lower";

export type DockPatch = Partial<Omit<PlacePanels, "agent_view" | "workspace_terminal">>;

export type Draft = { path: string; text: string; queued: boolean };

export type MainDoc = DocTarget & ({ ws: string; tab: "ideas" | "memory" } | { ws: null; tab: "idea" }) & { startIn?: "edit" | "title" };
