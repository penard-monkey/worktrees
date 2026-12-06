// The selection keys a pane window is known by (pane.rs's map, §4.3 of
// docs/proposals/ideas-in-main-window.md). Shared by main and the pane page;
// imports nothing, so main reaching it reaches nothing of the pane's.

/** A place's key: `place:<repo>/<slug>`. The repo is an absolute path and a
 *  slug holds no `/`, so the LAST `/` splits them. */
export const placePaneKey = (repo: string, slug: string): string => `place:${repo}/${slug}`;

/** The place a key names, or null for any other key. */
export function placeOfPaneKey(key: string): { repo: string; slug: string } | null {
  if (!key.startsWith("place:")) return null;
  const rest = key.slice("place:".length);
  const i = rest.lastIndexOf("/");
  if (i <= 0 || i === rest.length - 1 || !rest.startsWith("/")) return null;
  return { repo: rest.slice(0, i), slug: rest.slice(i + 1) };
}

/** A workspace chat's key: `wschat:<ws>/<conv>`, two ids with no `/`. */
export const wsChatPaneKey = (ws: string, conv: string): string => `wschat:${ws}/${conv}`;

/** The workspace chat a key names, or null for any other key. The same ids
 *  pane.rs's `parse_key` takes. */
export function wsChatOfPaneKey(key: string): { ws: string; conv: string } | null {
  const m = /^wschat:([A-Za-z0-9_-]{1,64})\/([A-Za-z0-9_-]{1,64})$/.exec(key);
  return m ? { ws: m[1], conv: m[2] } : null;
}

/** An idea's (or a plan's) key: `idea:<id>`. */
export const ideaPaneKey = (id: string): string => `idea:${id}`;

/** A popped idea's window title, in the shape of a place's `<slug> · <project>`. */
export const ideaWindowTitle = (title: string, kind?: "idea" | "plan"): string =>
  `${title.trim() || "Untitled"} · ${kind === "plan" ? "Plan" : "Idea"}`;

/** The idea a key names, or null for any other key. */
export function ideaOfPaneKey(key: string): string | null {
  return /^idea:([A-Za-z0-9_-]{1,64})$/.exec(key)?.[1] ?? null;
}

/** What a pane window asks main to do after Dock to main, for the acts whose
 *  dialog lives in main (remove, switch agent, status check, enter). */
export type PaneAct = "enter" | "remove" | "status" | `open:${string}` | `switch:${string}`;

/** Its payload: the key, and the act if one rides along. */
export type PaneDock = { key: string; act?: PaneAct | null };

/** A pane act's shape, as the shim checks it too. */
export const paneActOk = (a: string): a is PaneAct => /^(enter|remove|status|(open|switch):[a-z]{1,16})$/.test(a);
