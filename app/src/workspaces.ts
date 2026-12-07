/** Named workspaces (idea board phase 2) — the frontend's RULES, pure, checked
 *  by `scripts/workspaces-check.mjs`. The store is core's
 *  (`worktrees_core::workspaces`, `workspaces.json`); the rows are serve's seven
 *  console rows (`workspaces_list`, `workspace_*`), every one answering with
 *  the whole list.
 *
 *  A workspace is a named list of references to registered projects. It never
 *  touches a project: taking one out of a workspace is never unregistering it,
 *  and a project that leaves the registry stays listed as "not registered"
 *  until the user drops it. A workspace shows each of its projects and then
 *  every place of that project, exactly as All projects does (the owner,
 *  2026-11-08: a place belongs to its project; a workspace references
 *  projects). No imports: the check loads this file as a `data:` module. */

export type NavView = "projects" | "workspaces";

/** The word (choice C6). Today's nav — every registered project on this host,
 *  `list_workspace` in code — is "All projects" in the UI; "workspace" means a
 *  named one. One table, so the word flips in one place. */
export const VIEW_LABEL: Record<NavView, string> = {
  projects: "All projects",
  workspaces: "Workspaces",
};

export const isNavView = (v: unknown): v is NavView => v === "projects" || v === "workspaces";

/** A workspace card's colors, by NAME (the owner, 2026-11-14: each workspace
 *  its own color, from a palette the themes draw). Each theme defines its own
 *  shade as `--hue-<id>` in tokens.css, so a card stays readable in every
 *  theme and follows a theme switch. Mirrors core's `workspaces::COLORS`;
 *  workspaces-check.mjs holds the two lists, and every theme's tokens, equal.
 *  Pink is not offered: Nord and Gruvbox have none of their own. */
export const WS_COLORS = [
  { id: "blue", label: "Blue" },
  { id: "purple", label: "Purple" },
  { id: "green", label: "Green" },
  { id: "amber", label: "Amber" },
  { id: "orange", label: "Orange" },
  { id: "red", label: "Red" },
  { id: "teal", label: "Teal" },
  { id: "gray", label: "Gray" },
] as const;
export type WsColor = (typeof WS_COLORS)[number]["id"];
/** The color a card draws: its own when it names one of `WS_COLORS`, else
 *  null (the theme's accent). */
export const wsColorOf = (w: Pick<WsDef, "color">): WsColor | null =>
  WS_COLORS.find((c) => c.id === w.color)?.id ?? null;

export type WsProject = { root: string; name: string | null; registered: boolean; added_by?: { kind: "chat" | "idea"; id: string; title: string; at: string } };
/** `color`: a name from `WS_COLORS`, or null for the theme's accent.
 *  `plan` and `ideas` (phase 4) are ids as stored; `workspace_overview`
 *  resolves them. */
export type WsDef = { id: string; name: string; projects: WsProject[]; color?: string | null; plan?: string | null; ideas?: string[] };
export type WsList = { workspaces: WsDef[] };

/** What a nav drag in the workspace view can carry. A project row under a
 *  workspace carries the workspace it is in (`ws`); one from All projects
 *  carries none. */
export type WsItem =
  | { kind: "project"; root: string; ws?: string }
  | { kind: "workspace"; id: string };

/** What the pointer is over, as data: a workspace group (its header or any
 *  row inside it), or one segment of the view switch. */
export type WsHit = { kind: "group"; id: string } | { kind: "switch"; view: NavView } | null;

export type WsDrop =
  | { kind: "ws-add"; id: string; root: string }
  | { kind: "ws-remove"; id: string; root: string }
  // A project dragged within the workspace it is under: `before` is the root
  // of the row it lands above (null = at the end). Per workspace.
  | { kind: "ws-move"; id: string; root: string; before: string | null };

/** The drop a PROJECT drag means over `hit`, or null when the thing under the
 *  pointer cannot take it — and null shows no highlight and does nothing.
 *
 *  - onto a workspace that does not hold it: add it (from All projects, or
 *    from another workspace — a project can be in many);
 *  - onto the workspace it was dragged OUT of: a move within it, above the
 *    row `before` names (the caller reads that off the pointer; a header or
 *    the space above the first row means the top). A project from All projects
 *    over a workspace that holds it, or one dragged from workspace A over B
 *    which also holds it: nothing;
 *  - a project IN a workspace onto the "All projects" switch: take it out of
 *    that workspace (never out of the registry);
 *  - anything else: nothing. */
export function projectDrop(item: WsItem, hit: WsHit, list: WsList | null, before: string | null = null): WsDrop | null {
  if (item.kind !== "project" || !hit || !list) return null;
  if (hit.kind === "group") {
    const w = list.workspaces.find((x) => x.id === hit.id);
    if (!w) return null;
    if (w.projects.some((p) => p.root === item.root)) {
      return item.ws === w.id ? { kind: "ws-move", id: w.id, root: item.root, before } : null;
    }
    return { kind: "ws-add", id: w.id, root: item.root };
  }
  if (hit.view === "projects" && item.ws) {
    const w = list.workspaces.find((x) => x.id === item.ws);
    if (!w || !w.projects.some((p) => p.root === item.root)) return null;
    return { kind: "ws-remove", id: w.id, root: item.root };
  }
  return null;
}

/** Whether hovering a switch segment during `item`'s drag should flip the nav
 *  to it (spring-load), so a project dragged in All projects can reach a
 *  workspace. Only toward Workspaces, only for a project, only from the other
 *  view: the "All projects" segment is a drop target, not a door. */
export const springsTo = (item: WsItem, hit: WsHit, view: NavView): NavView | null =>
  item.kind === "project" && hit?.kind === "switch" && hit.view === "workspaces" && view !== "workspaces"
    ? "workspaces" : null;

/** The built-in last group of the Workspaces view: every registered project
 *  that is in no named workspace. DERIVED, never stored (`workspaces.json`
 *  holds named workspaces only), so adding a project to a workspace takes it
 *  out and removing it from its last one brings it back, with no write.
 *  The id is reserved: core mints ULIDs (`crate::ulid::new`), which never
 *  contain a hyphen or lowercase, so a user's own "Everything Else" cannot
 *  collide with it. The name is display text only. It is not in
 *  `WsList.workspaces`, so no row, drop rule or menu can address it. */
export const EVERYTHING_ELSE_ID = "everything-else";
export const EVERYTHING_ELSE_NAME = "Everything Else";

/** The group, or null while the list is loading or when it has no members
 *  (hidden). `registered`: the registered roots in All projects' order. */
export function everythingElse(list: WsList | null, registered: string[]): WsDef | null {
  if (!list) return null;
  const held = new Set(list.workspaces.flatMap((w) => w.projects.map((p) => p.root)));
  const projects = registered.filter((r) => !held.has(r)).map((root) => ({ root, name: null, registered: true }));
  return projects.length ? { id: EVERYTHING_ELSE_ID, name: EVERYTHING_ELSE_NAME, projects, color: "gray" } : null;
}

/** The roots `workspace_set_projects` gets for an add: appended, once. */
export const rootsWith = (w: WsDef, root: string): string[] =>
  w.projects.some((p) => p.root === root) ? w.projects.map((p) => p.root) : [...w.projects.map((p) => p.root), root];

/** …and for a removal. */
export const rootsWithout = (w: WsDef, root: string): string[] =>
  w.projects.filter((p) => p.root !== root).map((p) => p.root);

/** …and for a move inside the workspace: `root` above `before` (null = last).
 *  Only this workspace's list; another that holds the project keeps its own. */
export const rootsMoved = (w: WsDef, root: string, before: string | null): string[] =>
  idsMoved(w.projects.map((p) => p.root), root, before);

/** `ids` with `moved` placed before `before` (null = at the end). */
export function idsMoved(ids: string[], moved: string, before: string | null): string[] {
  const out = ids.filter((x) => x !== moved);
  const to = before === null ? -1 : out.indexOf(before);
  out.splice(to < 0 ? out.length : to, 0, moved);
  return out;
}

/** The menu's Move up / Move down: the same act as a drag between groups.
 *  `null` at an edge, where the item is disabled. */
export function idsStepped(ids: string[], id: string, dir: -1 | 1): string[] | null {
  const i = ids.indexOf(id);
  const j = i + dir;
  if (i < 0 || j < 0 || j >= ids.length) return null;
  const out = ids.slice();
  [out[i], out[j]] = [out[j], out[i]];
  return out;
}

/** The project menu's Move up / Move down under a workspace: null at an end
 *  (disabled), or when the workspace does not hold the project. */
export const rootsStepped = (w: WsDef, root: string, dir: -1 | 1): string[] | null =>
  idsStepped(w.projects.map((p) => p.root), root, dir);

/** The workspaces a project's "Add to workspace ▸" offers: the ones that do
 *  not hold it yet. */
export const addableTo = (list: WsList | null, root: string): WsDef[] =>
  (list?.workspaces ?? []).filter((w) => !w.projects.some((p) => p.root === root));

/** The collapse key of a project UNDER a workspace: its own per workspace, so
 *  folding it in one leaves All projects and every other workspace alone. */
export const wsProjectKey = (id: string, root: string) => `${id}|${root}`;

/** A workspace menu's "Add project ▸": the registered projects (`registered`,
 *  in All projects' order) it does not hold yet. */
export const projectsAddable = (w: WsDef, registered: string[]): string[] =>
  registered.filter((r) => !w.projects.some((p) => p.root === r));

/** The project a New project / Add existing / Clone just brought, so a
 *  workspace menu's continuation can put it in that workspace: the root the
 *  registry gained, or — when it already held it (Add existing of a project
 *  that is registered, or of a folder inside one) — the registered root that
 *  is `dir` or holds it, the deepest one. Null when neither: nothing is added. */
export function arrivedRoot(before: string[], after: string[], dir: string | null): string | null {
  const had = new Set(before);
  const fresh = after.find((r) => !had.has(r));
  if (fresh) return fresh;
  if (!dir) return null;
  const d = dir.replace(/\/+$/, "");
  const holds = after.filter((r) => d === r || d.startsWith(r + "/"));
  return holds.sort((a, b) => b.length - a.length)[0] ?? null;
}
