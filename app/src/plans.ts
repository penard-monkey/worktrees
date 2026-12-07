/** Ideas and their workspaces (idea board phase 4, docs/proposals/
 *  idea-board-phases.md §2.3, §6.1): the RULES both windows follow, pure. No
 *  runtime import: `scripts/plans-check.mjs` loads this file as a `data:`
 *  module and runs every non-drag path through it, since a check cannot drive
 *  a real drag (§6.1).
 *
 *  Every act ends in ONE call built here, the drag and its menu path alike;
 *  that call is the row a later agent's proposal makes too (§7.1).
 *
 *  The file keeps its name from when it held a plan's rules too. Plans
 *  (`kind: plan`, a workspace's `plan` field, the chats' plan tools) still
 *  exist in the engine; the app draws no Plan panel, tab or button since the
 *  owner's decision of 2026-12-06, so their rules and calls left this file. */

// ── what the rows answer ────────────────────────────────────────────────────

/** An idea a workspace links, as core resolves it: `live` is the id it is
 *  now (a merged one names what took it), `null` when it is gone. */
export type PlanIdea = { id: string; live: string | null; title: string | null; merged: boolean };
/** `workspace_overview`'s answer (§9.2), the part the app reads: the linked
 *  ideas. It also carries the workspace's plan, read by no view. */
export type Overview = {
  id: string; name: string;
  ideas: PlanIdea[];
};

/** One row call: its command and its arguments, as `invoke` takes them. */
export type Call = { cmd: string; args: Record<string, unknown> };

// ── the calls (§7.1: one named operation each) ──────────────────────────────

export const linkIdeaCall = (ws: string, idea: string): Call => ({ cmd: "workspace_link_idea", args: { id: ws, idea } });
export const unlinkIdeaCall = (ws: string, idea: string): Call => ({ cmd: "workspace_unlink_idea", args: { id: ws, idea } });

// ── the drop rules (§6.1) ───────────────────────────────────────────────────
// A drop onto something that cannot take it is `null`: no highlight, nothing
// happens. Linking never asks.

export type WsLite = { id: string; ideas: string[] };

/** A workspace that can link an idea. Everything Else (workspaces.ts,
 *  `EVERYTHING_ELSE_ID`, which plans-check.mjs holds this equal to) is derived,
 *  never stored, and takes none. */
const namedWs = (w: WsLite | null): w is WsLite => !!w && w.id !== "everything-else";

/** An idea dropped on a workspace links it, unless it is linked already. */
export function ideaOntoWorkspace(idea: string, onto: WsLite | null): string | null {
  if (!namedWs(onto) || onto.ideas.includes(idea)) return null;
  return onto.id;
}

/** The Ideas window's hand-off to the main one: the workspace to show, written to
 *  localStorage under this key just before it raises that window (`raise_window`),
 *  which reads it on load, on focus and on the `storage` event, and removes it.
 *  Older than `SHOW_TTL_MS` is ignored. A DOCUMENT goes by doc/handoff.ts, either
 *  way, and is answered. */
export const WS_SHOW_KEY = "wt.workspace.show";
/** …and that the Ideas window changed a workspace (linked or unlinked an
 *  idea, made one): no event carries a change of the list, so the other window is told to
 *  read it again. The value is only a time; the `storage` event is the word. */
export const WS_CHANGED_KEY = "wt.workspaces.changed";
export const SHOW_TTL_MS = 60_000;
export function showRequest(raw: string | null, now: number): string | null {
  if (!raw) return null;
  try {
    const v = JSON.parse(raw) as { id?: unknown; at?: unknown };
    if (typeof v.id !== "string" || !/^[0-9A-HJKMNP-TV-Z]{26}$/.test(v.id) || typeof v.at !== "number") return null;
    return now - v.at <= SHOW_TTL_MS && v.at <= now + 5_000 ? v.id : null;
  } catch { return null; }
}
