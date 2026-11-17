// Checks the named workspaces' RULES — app/src/workspaces.ts — and holds the
// wiring that a drag cannot be checked through:
//
//   1. the pure drop rules (what a project drag means over a group or the
//      switch; reorder and Move up/down);
//   2. serve's six rows are console-only and the page lists them as such
//      (ipc.ts CONSOLE_ROWS), and the mock answers every one;
//   3. App.tsx: every drag has its menu twin, the header ✕ under a workspace
//      takes the project OUT of the workspace (never `confirmRemoveProject`),
//      and the view is the per-viewer `nav_view` setting.
//
//   node app/scripts/workspaces-check.mjs     # exits non-zero on failure
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const read = (p) => fs.readFileSync(at(p), "utf8");
const js = (await transformWithEsbuild(read("../src/workspaces.ts"), "workspaces.ts", { loader: "ts", format: "esm" })).code;
const W = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

let failed = 0;
const eq = (name, got, want) => {
  const g = JSON.stringify(got), w = JSON.stringify(want);
  if (g === w) { console.log(`ok — ${name}`); return; }
  failed++;
  console.log(`not ok — ${name}\n     got: ${g}\n    want: ${w}`);
};
const ok = (name, cond) => eq(name, !!cond, true);

// ── 1. rules ──
const list = {
  workspaces: [
    { id: "A", name: "A", projects: [{ root: "/x", name: "x", registered: true }, { root: "/gone", name: null, registered: false }] },
    { id: "B", name: "B", projects: [{ root: "/y", name: "y", registered: true }] },
  ],
};
const P = (root, ws) => ({ kind: "project", root, ...(ws ? { ws } : {}) });
eq("a project from All projects onto a workspace adds it", W.projectDrop(P("/y"), { kind: "group", id: "A" }, list), { kind: "ws-add", id: "A", root: "/y" });
eq("a project in A onto B adds it there too", W.projectDrop(P("/x", "A"), { kind: "group", id: "B" }, list), { kind: "ws-add", id: "B", root: "/x" });
eq("from All projects onto a workspace that already holds it: nothing", W.projectDrop(P("/x"), { kind: "group", id: "A" }, list), null);
eq("onto a workspace that is gone: nothing", W.projectDrop(P("/x"), { kind: "group", id: "Z" }, list), null);
eq("a project in A onto the All projects switch takes it out of A", W.projectDrop(P("/x", "A"), { kind: "switch", view: "projects" }, list), { kind: "ws-remove", id: "A", root: "/x" });
eq("a project from All projects onto that switch: nothing", W.projectDrop(P("/x"), { kind: "switch", view: "projects" }, list), null);
eq("onto the Workspaces switch: no drop (it springs)", W.projectDrop(P("/x"), { kind: "switch", view: "workspaces" }, list), null);
eq("over nothing: nothing", W.projectDrop(P("/x"), null, list), null);
eq("a workspace is not a project drop", W.projectDrop({ kind: "workspace", id: "A" }, { kind: "group", id: "B" }, list), null);
eq("springs toward Workspaces from All projects", W.springsTo(P("/x"), { kind: "switch", view: "workspaces" }, "projects"), "workspaces");
eq("never springs toward All projects", W.springsTo(P("/x", "A"), { kind: "switch", view: "projects" }, "workspaces"), null);
eq("a workspace drag never springs", W.springsTo({ kind: "workspace", id: "A" }, { kind: "switch", view: "workspaces" }, "projects"), null);
eq("add appends once", W.rootsWith(list.workspaces[0], "/y"), ["/x", "/gone", "/y"]);
eq("add of a held root is the same list", W.rootsWith(list.workspaces[0], "/x"), ["/x", "/gone"]);
eq("remove keeps the unregistered one", W.rootsWithout(list.workspaces[0], "/x"), ["/gone"]);
eq("reorder before", W.idsMoved(["A", "B", "C"], "C", "A"), ["C", "A", "B"]);
eq("reorder to the end", W.idsMoved(["A", "B", "C"], "A", null), ["B", "C", "A"]);
eq("move up", W.idsStepped(["A", "B", "C"], "B", -1), ["B", "A", "C"]);
eq("move down at the end is disabled", W.idsStepped(["A", "B", "C"], "C", 1), null);
// Re-ordering the projects INSIDE one workspace (per workspace: a project in
// several keeps a position in each, and All projects' order is not involved).
const wsOrder = { workspaces: [
  { id: "A", name: "A", projects: ["/p", "/q", "/gone", "/r"].map((root) => ({ root, name: root, registered: root !== "/gone" })) },
  { id: "B", name: "B", projects: [{ root: "/r", name: "r", registered: true }, { root: "/p", name: "p", registered: true }] },
] };
eq("a project in A over A's own group moves, before the row the pointer picked",
  W.projectDrop(P("/r", "A"), { kind: "group", id: "A" }, wsOrder, "/q"), { kind: "ws-move", id: "A", root: "/r", before: "/q" });
eq("…or to the end when no row follows the pointer",
  W.projectDrop(P("/p", "A"), { kind: "group", id: "A" }, wsOrder, null), { kind: "ws-move", id: "A", root: "/p", before: null });
eq("the same project over B, which holds it, is still nothing",
  W.projectDrop(P("/p", "A"), { kind: "group", id: "B" }, wsOrder, "/r"), null);
eq("a project from All projects over a workspace that holds it does not move it",
  W.projectDrop(P("/q"), { kind: "group", id: "A" }, wsOrder, "/p"), null);
eq("over another workspace that lacks it, a drag still adds (the before is ignored)",
  W.projectDrop(P("/q", "A"), { kind: "group", id: "B" }, wsOrder, "/r"), { kind: "ws-add", id: "B", root: "/q" });
eq("the switch still takes it out of A", W.projectDrop(P("/q", "A"), { kind: "switch", view: "projects" }, wsOrder, "/p"), { kind: "ws-remove", id: "A", root: "/q" });
eq("a drag from a workspace the list no longer has: nothing",
  W.projectDrop(P("/q", "Z"), { kind: "group", id: "Z" }, wsOrder, "/p"), null);
eq("moved before: one workspace's list only", W.rootsMoved(wsOrder.workspaces[0], "/r", "/q"), ["/p", "/r", "/q", "/gone"]);
eq("moved to the end", W.rootsMoved(wsOrder.workspaces[0], "/p", null), ["/q", "/gone", "/r", "/p"]);
eq("an unregistered row moves like any other", W.rootsMoved(wsOrder.workspaces[0], "/gone", "/p"), ["/gone", "/p", "/q", "/r"]);
eq("dropped where it already is: the same list", W.rootsMoved(wsOrder.workspaces[0], "/q", "/gone"), ["/p", "/q", "/gone", "/r"]);
eq("moving in A leaves B's list as it was", W.rootsMoved(wsOrder.workspaces[1], "/zzz", null), ["/r", "/p", "/zzz"]);
eq("Move up steps one place", W.rootsStepped(wsOrder.workspaces[0], "/q", -1), ["/q", "/p", "/gone", "/r"]);
eq("Move down steps an unregistered row", W.rootsStepped(wsOrder.workspaces[0], "/gone", 1), ["/p", "/q", "/r", "/gone"]);
eq("Move up on the first is disabled", W.rootsStepped(wsOrder.workspaces[0], "/p", -1), null);
eq("Move down on the last is disabled", W.rootsStepped(wsOrder.workspaces[0], "/r", 1), null);
eq("a project the workspace does not hold cannot step", W.rootsStepped(wsOrder.workspaces[1], "/q", 1), null);
eq("Add to workspace offers the ones that do not hold it",W.addableTo(list, "/x").map((w) => w.id), ["B"]);
eq("the word", W.VIEW_LABEL, { projects: "All projects", workspaces: "Workspaces" });

// A workspace menu's "Add project ▸" and its dialogs' continuation.
const A = list.workspaces[0];
eq("Add project ▸ lists the registered projects the workspace lacks, in order", W.projectsAddable(A, ["/y", "/x", "/z"]), ["/y", "/z"]);
eq("…and nothing when it holds them all", W.projectsAddable(A, ["/x"]), []);
eq("the project a dialog brought is the root the registry gained", W.arrivedRoot(["/x"], ["/x", "/new"], "/elsewhere"), "/new");
eq("an Add existing of a registered project arrives as that project", W.arrivedRoot(["/x", "/y"], ["/x", "/y"], "/y/"), "/y");
eq("…and of a folder inside one, as the deepest root holding it", W.arrivedRoot(["/r", "/r/sub"], ["/r", "/r/sub"], "/r/sub/deep"), "/r/sub");
eq("a prefix is not a parent", W.arrivedRoot(["/r"], ["/r"], "/rx"), null);
eq("nothing new and no folder: nothing arrives", W.arrivedRoot(["/x"], ["/x"], null), null);

// ── 2. rows ──
const ROWS = ["workspaces_list", "workspace_create", "workspace_rename", "workspace_remove", "workspace_set_projects", "workspace_reorder", "workspace_set_color"];
const dispatch = read("../../crates/worktrees-cli/src/serve/dispatch.rs");
const ipc = read("../src/ipc.ts");
const consoleRows = ipc.match(/export const CONSOLE_ROWS[^=]*=\s*\[([\s\S]*?)\];/)?.[1] ?? "";
const mock = read("../src/mock/install.ts");
for (const r of ROWS) {
  ok(`${r} is a bare HostConsole row`, new RegExp(`^\\s+${r}: HostConsole => workspaces::${r}\\(`, "m").test(dispatch));
  ok(`${r} is in CONSOLE_ROWS`, consoleRows.includes(`"${r}"`));
  ok(`the mock answers ${r}`, mock.includes(`case "${r}":`));
}
const mcp = read("../../crates/worktrees-cli/src/mcp.rs");
ok("no MCP tool reaches a workspace", !/workspace_(create|rename|remove|set_projects|reorder|set_color)|workspaces_list/.test(mcp));

// ── 2b. the card colors: ONE palette, by name, in five places ──
// Core's COLORS decides what the file may hold, the page's WS_COLORS what the
// menu offers, the mock's what it accepts; tokens.css gives every theme its
// own shade of each, and App.css maps each name onto the card. A name missing
// from any of them is a swatch that draws nothing, or a card that is refused.
{
  const core = read("../../crates/worktrees-core/src/workspaces.rs");
  const app0 = read("../src/App.tsx");
  const rust = (core.match(/pub const COLORS: &\[&str\] = &\[([^\]]*)\]/)?.[1] ?? "").match(/"[a-z]+"/g)?.map((x) => x.slice(1, -1)) ?? [];
  const page = W.WS_COLORS.map((c) => c.id);
  const mockList = (mock.match(/const MOCK_WS_COLORS = \[([^\]]*)\]/)?.[1] ?? "").match(/"[a-z]+"/g)?.map((x) => x.slice(1, -1)) ?? [];
  eq("core's COLORS and the page's WS_COLORS name the same colors, in order", rust, page);
  eq("…and so does the mock", mockList, page);
  ok("…eight of them", page.length === 8);
  const tokens = read("../src/tokens.css");
  const blocks = [...tokens.matchAll(/(^:root|^:root\[data-theme="([a-z-]+)"\])\s*\{([\s\S]*?)^\}/gm)]
    .filter((m) => /--bg-tree:/.test(m[3]));
  ok(`tokens.css has the eight theme blocks (${blocks.length})`, blocks.length === 8);
  for (const m of blocks) {
    const missing = page.filter((c) => !new RegExp(`--hue-${c}:\\s*#[0-9a-f]{6};`, "i").test(m[3]));
    ok(`${m[2] ?? "tokyo-night (:root)"} defines its own shade of every color${missing.length ? `: missing ${missing}` : ""}`, missing.length === 0);
  }
  const css = read("../src/App.css");
  const unmapped = page.filter((c) => !css.includes(`.ws-group[data-ws-color="${c}"] { --ws-hue: var(--hue-${c}); }`));
  ok(`App.css maps every color onto the card${unmapped.length ? `: missing ${unmapped}` : ""}`, unmapped.length === 0);
  eq("wsColorOf draws a palette name", W.wsColorOf({ color: "teal" }), "teal");
  eq("…and the accent for none or a name it does not know", [W.wsColorOf({ color: null }), W.wsColorOf({}), W.wsColorOf({ color: "pink" })], [null, null, null]);
  ok("the workspace menu offers Color ▸, with Default and every color", /<SubMenu label="Color" testId="ws-color"/.test(app0) && /WS_COLORS\.map\(\(c\) =>/.test(app0) && /wsSetColor\(id, null\)/.test(app0));
  ok("a card carries its color as data-ws-color", /data-ws-color=\{wsColorOf\(w\) \?\? undefined\}/.test(app0));
}

// ── 3. App wiring ──
const app = read("../src/App.tsx");
for (const [what, re] of [
  ["project menu → Add to workspace", /<SubMenu label="Add to workspace" testId="ctx-ws-add"/],
  ["project menu → Remove from workspace", /data-testid="ctx-ws-remove"/],
  ["project menu → Move up / Move down under a workspace", /data-testid="ctx-ws-proj-up"[\s\S]*data-testid="ctx-ws-proj-down"/],
  ["workspace menu → Move up / Move down", /data-testid="ws-move-up"[\s\S]*data-testid="ws-move-down"/],
  ["workspace menu → Rename", /data-testid="ws-rename"/],
  ["workspace menu → Remove workspace", /data-testid="ws-remove"/],
  ["a New workspace button", /data-testid="ws-new"/],
]) ok(`menu twin: ${what}`, re.test(app));
// The workspace menu's add section: the footer's three acts with this
// workspace as their continuation, never a fork of them.
const wsMenuSrc = app.slice(app.indexOf('{ctx?.kind === "ws" && ('), app.indexOf('data-testid="ws-remove"'));
ok("the workspace menu was found", wsMenuSrc.length > 200);
ok("…offers Add project ▸, beside it on hover", /<SubMenu label="Add project" testId="ws-add-project"/.test(wsMenuSrc));
ok("…New project… through the footer's openNewProject", /openNewProject\(w\.id\)/.test(wsMenuSrc));
ok("…Add existing… through addProject, host-only as in the footer", /hostOnly\("Choosing a folder"\)[\s\S]{0,120}addProject\(w\.id\)/.test(wsMenuSrc));
ok("…Clone from URL… through openClone", /openClone\(w\.id\)/.test(wsMenuSrc));
ok("…and not Hubs (a hub import is not one project)", !/openHubs/.test(wsMenuSrc));
ok("the footer menu still opens them with no workspace", /data-testid="add-new"\s+onClick=\{\(\) => openNewProject\(\)\}/.test(app) && /data-testid="add-clone"\s+onClick=\{\(\) => openClone\(\)\}/.test(app));
const subAt = app.indexOf('<SubMenu label="Add project"');
const subSrc = subAt < 0 ? "" : app.slice(subAt, app.indexOf("</SubMenu>", subAt));
ok("Add project ▸ adds through wsAddProject, from projectsAddable", /const addable = projectsAddable\(/.test(wsMenuSrc) && /addable\.map/.test(subSrc) && /wsAddProject\(id, root\)/.test(subSrc));
ok("…and says so when every project is in it", /disabled>every project is in it</.test(subSrc));
// The owner (2026-11-14): a ▸ row opens BESIDE its menu on hover. Until then
// each replaced the whole menu on click, through a Ctx kind of its own.
ok("no ▸ row replaces its menu with a second one", !/kind: "ws-add", x:|kind: "ws-projects"/.test(app));
for (const [fn, call] of [
  ["confirmAdd", /add_project[\s\S]{0,120}await wsArrive\(ask\.into, before, after, ask\.dir\);\s*commitWs\(after\)/],
  ["createProject", /create_project[\s\S]{0,120}await wsArrive\(into, before, after, null\);\s*commitWs\(after\)/],
  ["runClone", /clone_project[\s\S]{0,200}await wsArrive\(into, ws, done\.workspace, done\.root\);\s*commitWs\(done\.workspace\)/],
  ["initRepo", /init_repo[\s\S]{0,120}await wsArrive\(into, before, after, dir\);\s*commitWs\(after\)/],
]) ok(`${fn} puts the project in its workspace before committing the registry`, call.test(app));
ok("wsArrive writes only through workspace_set_projects, from arrivedRoot", /const wsArrive = [\s\S]{0,900}arrivedRoot\([\s\S]{0,600}wsRun\("workspace_set_projects"/.test(app));
ok("the empty workspace offers Add a project, opening the same menu", /data-testid="ws-empty-add"[^>]*onClick=\{\(e\) => wsMenuAt\(e, w\.id\)\}/.test(app) && /const wsMenuAt = [\s\S]{0,300}kind: "ws", x: r\.left/.test(app));
// The hint's WORDS, comments cut: the Workspaces view lists no project to drag
// (the owner, 2026-11-14: "the projects are hidden behind the toggle"), so a
// drag is only ever offered from All projects, by holding over the switch.
{
  const a = app.indexOf('className="empty small ws-drop-hint"');
  const hint = a < 0 ? "" : app.slice(a, app.indexOf('data-testid="ws-empty-add"', a)).replace(/\{\/\*[\s\S]*?\*\/\}/g, "").replace(/\s+/g, " ");
  ok("the empty workspace's hint was found", hint.length > 40);
  ok("…and never asks for a drag from a view that lists no project", !/drag (a|one|the) project here/i.test(hint) && /All projects/.test(hint) && /hold it over Workspaces/.test(hint));
}
// The header ✕ of a project under a workspace. Sliced from the ProjectNode
// header so a match elsewhere cannot stand in for it.
const hdr = app.slice(app.indexOf("const ProjectNode = "), app.indexOf("{open && pv.ok && ("));
ok("ProjectNode was found", hdr.length > 200);
ok("under a workspace the header ✕ takes it out of the workspace", /inWs\s*\?[\s\S]{0,500}wsRemoveProject\(/.test(hdr));
ok("…and never unregisters it", !/inWs[^\n]*confirmRemoveProject/.test(hdr));
ok("the view is the per-viewer nav_view setting", /settings\.nav_view/.test(app) && /updateSettings\(\{\s*nav_view:/.test(app));
ok("a not-registered row is armed for the drag like any other", /<WsGoneRow[\s\S]{0,400}onArm=\{\(e\) => arm\(e, \{ kind: "project", root: p\.root, ws: w\.id \}\)\}/.test(app));
ok("a drop within a workspace writes the whole list through workspace_set_projects", /const wsSetOrder = [\s\S]{0,700}wsRun\("workspace_set_projects", \{ id, roots \}\)/.test(app));
ok("the project drag's order rule is the pure one", /rootsMoved\(w, root, before\)/.test(app) && /rootsStepped\(w, ctx\.root, -1\)/.test(app));
const settings = read("../src/settings.ts");
ok("nav_view is in Settings, defaulting to All projects", /nav_view: "projects" \| "workspaces";/.test(settings) && /nav_view: "projects",/.test(settings));
ok("a junk nav_view loads as All projects", /if \(s\.nav_view !== "workspaces"\) s\.nav_view = "projects";/.test(settings));
const navdrag = read("../src/navdrag.ts");
// The class a drag adds is `dragging-<kind>`; the end removes that same
// class (since phase 3's idea drags reuse the plumbing), so a workspace
// drag's is cleared like every other kind's.
ok("navdrag clears the workspace drag's body class",
  /classList\.add\("dragging", `dragging-\$\{s\.item\.kind\}`\)/.test(navdrag) && /classList\.remove\("dragging", `dragging-\$\{s\.item\.kind\}`\)/.test(navdrag));
ok("still no HTML5 drag-and-drop in the nav", !/draggable=|onDragStart|dataTransfer/.test(app.slice(app.indexOf("const ProjectNode = "), app.indexOf("const DOCK_RAIL"))));

if (failed) { console.log(`\n${failed} failed`); process.exit(1); }
console.log("\nworkspaces-check: all ok");
