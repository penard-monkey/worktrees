/** Where a row of the Ideas list opens (the owner, 2026-12-06), pure. No
 *  imports: a check may load this file alone.
 *
 *  - An idea linked to a workspace, or a plan that is a workspace's plan,
 *    opens IN that workspace, on its Ideas tab.
 *  - Linked to several: the one most recently shown in this window, else the
 *    first in the workspaces' own order. `also` counts the others, so the row
 *    can say which one it picked.
 *  - Linked to none: null, and it opens on its own, as before. */

export type WsLinks = { id: string; plan?: string | null; ideas?: readonly string[] };
export type OpenTo = { ws: string; also: number } | null;

export const linksOf = (id: string, workspaces: readonly WsLinks[]): WsLinks[] =>
  workspaces.filter((w) => w.plan === id || !!w.ideas?.includes(id));

/** `recent`: workspace ids, the most recently shown first. */
export function openTo(id: string, workspaces: readonly WsLinks[], recent: readonly string[]): OpenTo {
  const links = linksOf(id, workspaces);
  if (links.length === 0) return null;
  const ws = recent.find((r) => links.some((w) => w.id === r)) ?? links[0].id;
  return { ws, also: links.length - 1 };
}

/** The recency list after workspace `id` is shown. */
export const shownWs = (recent: readonly string[], id: string): string[] => [id, ...recent.filter((r) => r !== id)].slice(0, 50);
