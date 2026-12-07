// Ideas and their workspaces, the non-drag paths (app/src/plans.ts, idea
// board phase 4, §6.1): a check cannot drive a real drag (navdrag.ts's
// header), so it holds the rules every path goes through, the calls they end
// in, and that the windows draw no plan surface.
//
//   node app/scripts/plans-check.mjs     # from the repo root; exits non-zero on failure
//
// It loads the REAL module (as a `data:` module, which is why plans.ts may
// have no runtime import) and holds:
//   - the drop rule left in phase 4: an idea onto a workspace links it, unless
//     it is linked there; Everything Else (derived, never stored) is no target;
//   - every call names a console row serve has (dispatch.rs), with arguments
//     its body reads — so a drag, its menu path and a later agent's proposal
//     are one call (§7.1);
//   - the Plan button, panel, tab and cards are gone (the owner, 2026-12-06):
//     no window invokes a plan row, and no plan component is left; plans stay
//     in the engine, so the rows stay in serve, CONSOLE_ROWS and the mock,
//     for the workspace chats' plan tools;
//   - in the windows, each drop and its menu path end in the same function;
//   - the mock answers every row the windows still call (it must track every
//     command);
//   - the cross-window hand-off keys: a request is taken once, and a stale
//     or malformed one is ignored.
//
// Override, so a mutation can be shown red without touching the tree:
//   PLANS_SRC=<copy of plans.ts>  COMPANION_SRC=<copy of Companion.tsx>  APP_SRC=<copy of App.tsx>
//   OVERVIEW_SRC=<copy of WorkspaceOverview.tsx>
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const SRC = process.env.PLANS_SRC ?? here("../src/plans.ts");
const COMP = process.env.COMPANION_SRC ?? here("../companion/Companion.tsx");
const APP = process.env.APP_SRC ?? here("../src/App.tsx");
const OVERVIEW = process.env.OVERVIEW_SRC ?? here("../src/WorkspaceOverview.tsx");
let failed = 0;
const check = (c, m) => { if (!c) failed++; console.log(`${c ? "ok" : "not ok"} — ${m}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const src = fs.readFileSync(SRC, "utf8");
check(!/^\s*import\s(?!type\b)/m.test(src), "plans.ts has no runtime import (this check loads it as a data: module)");
const js = (await transformWithEsbuild(src, "plans.ts", { loader: "ts" })).code;
const P = await import(`data:text/javascript;base64,${Buffer.from(js).toString("base64")}`);

const A = "01JC8Z4K3M9QX2T7VBN5R6WYHA", B = "01JC8Z4K3M9QX2T7VBN5R6WYHB";
const W1 = "01MOCK00000000000000000001", W2 = "01MOCK00000000000000000002";

// ── the drop rule (§6.1) ────────────────────────────────────────────────────
const ws = [{ id: W1, ideas: [] }, { id: W2, ideas: [A] }];
check(P.ideaOntoWorkspace(B, ws[1]) === W2 && P.ideaOntoWorkspace(A, ws[1]) === null && P.ideaOntoWorkspace(A, null) === null,
  "an idea onto a workspace links it, unless it is linked there already");
// Everything Else: the reserved group is not a workspace to link to (#684).
const { EVERYTHING_ELSE_ID: EE } = await import(`data:text/javascript;base64,${Buffer.from((await transformWithEsbuild(fs.readFileSync(here("../src/workspaces.ts"), "utf8"), "workspaces.ts", { loader: "ts" })).code).toString("base64")}`);
const ee = { id: EE, ideas: [] };
check(typeof EE === "string" && EE.length > 0, "workspaces.ts names the reserved id");
check(P.ideaOntoWorkspace(B, ee) === null, "an idea onto Everything Else is no target");
check(P.showRequest(JSON.stringify({ id: EE, at: 1000 }), 1000) === null, "the Ideas window cannot ask to show Everything Else");

// ── each call is a console row, with arguments its body reads ───────────────
const dispatch = fs.readFileSync(here("../../crates/worktrees-cli/src/serve/dispatch.rs"), "utf8");
const camel = (k) => k.replace(/_([a-z])/g, (_, c) => c.toUpperCase());
const rowLine = (cmd) => dispatch.split("\n").find((l) => l.trimStart().startsWith(`${cmd}: `)) ?? null;
const rowArgs = (cmd) => { const l = rowLine(cmd); return l ? [...l.matchAll(/a\.get\("([a-z_]+)"\)/g)].map((m) => camel(m[1])) : null; };
const calls = { link: P.linkIdeaCall(W1, A), unlink: P.unlinkIdeaCall(W1, A) };
for (const [name, c] of Object.entries(calls)) {
  const want = rowArgs(c.cmd);
  const extra = want ? Object.keys(c.args).filter((k) => !want.includes(k)) : null;
  check(want && extra.length === 0, `${name}: ${c.cmd} is a row, and reads every argument the page sends (${want ? (extra.length ? `unread: ${extra}` : Object.keys(c.args).join(", ")) : "no such row"})`);
  check(/HostConsole/.test(rowLine(c.cmd) ?? ""), `${c.cmd} is a console row (desktop only)`);
}
check(/HostConsole/.test(rowLine("workspace_overview") ?? ""), "workspace_overview is a console row");

// ── no plan surface (the owner, 2026-12-06) ─────────────────────────────────
// The rows a plan's UI called. They stay in the engine for the workspace
// chats' plan tools; no window calls them, by builder or by name.
const PLAN_ROWS = ["plan_read", "plan_make", "plan_add_ideas", "plan_remove_idea", "plan_add_project", "plan_set_project", "plan_start", "plan_link_place", "workspace_from_plan", "workspace_set_plan"];
const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => e.isDirectory() ? walk(`${d}/${e.name}`) : /\.tsx?$/.test(e.name) ? [`${d}/${e.name}`] : []);
const ui = [...walk(here("../src")), ...walk(here("../companion"))].filter((f) => !/\/mock\//.test(f) && !/\/ipc\.ts$/.test(f));
const callers = PLAN_ROWS.flatMap((cmd) => ui.filter((f) => fs.readFileSync(f, "utf8").includes(`"${cmd}"`)).map((f) => `${cmd} in ${f.slice(f.indexOf("/app/") + 5)}`));
check(callers.length === 0, `no window invokes a plan row (${callers.join("; ") || "none"})`);
check(!/plan_|Plan\b/.test(src.slice(src.indexOf("// ── the calls"))), "plans.ts builds no plan call and holds no plan rule");
for (const f of ["../src/ideas/PlanPanel.tsx", "../src/StartWork.tsx", "../src/useGone.ts"]) check(!fs.existsSync(here(f)), `${f.slice(7)} is gone`);
const comp = fs.readFileSync(COMP, "utf8");
const app = fs.readFileSync(APP, "utf8");
const over = fs.readFileSync(OVERVIEW, "utf8") + fs.readFileSync(here("../src/WorkspaceFrame.tsx"), "utf8");
check(!/Make a plan|"plans-make"|<PlanPanel|<StartReview|<PickPlace\b|<PickProject/.test(comp + app + fs.readFileSync(here("../src/ideas/useIdeaActs.tsx"), "utf8") + fs.readFileSync(here("../src/ideas/IdeasDrawer.tsx"), "utf8")),
  "no Make a plan button or menu item, no plan panel, review or place picker, in either window");
check(!/WorkCard|PlanPicker|NoPlan|"ws-ov-card-(work|plan)"|PlanSide/.test(over), "the overview has no Work or Plan card, and the view no plan side");
check(!/"plan"/.test(fs.readFileSync(here("../src/wsview.ts"), "utf8").replace(/v\?\.tab === "plan"/, "")), "a workspace has no Plan tab (wsview.ts names it only to send an old saved view to the Overview)");
check(!/workspace\.dock\.plan|kind: "ws-plan"|kind: "work"|data-drop="work"/.test(app), "no Plan in a workspace's dock, and no plan or work-item drop target");
check(!/kind: "plan"/.test(fs.readFileSync(here("../src/navdrag.ts"), "utf8")), "a plan is not dragged");
const mock = fs.readFileSync(here("../src/mock/install.ts"), "utf8");
const ipc = fs.readFileSync(here("../src/ipc.ts"), "utf8");
const consoleRows = ipc.slice(ipc.indexOf("export const CONSOLE_ROWS"), ipc.indexOf("];", ipc.indexOf("export const CONSOLE_ROWS")));
for (const cmd of PLAN_ROWS) check(mock.includes(`case "${cmd}":`) && consoleRows.includes(`"${cmd}"`) && /HostConsole/.test(rowLine(cmd) ?? ""), `${cmd} stays a console row, in CONSOLE_ROWS and the mock (the engine keeps plans)`);

// ── the windows: one function per act, no second door ──────────────────────
for (const cmd of ["workspace_link_idea", "workspace_unlink_idea"]) {
  check(!comp.includes(`"${cmd}"`) && !app.includes(`"${cmd}"`), `neither window invokes ${cmd} except through plans.ts's builder`);
}
check(/if \(target\.kind === "ws-idea"\) \{ void wsCall\(linkIdeaCall\(target\.id, target\.idea\)\)/.test(app) && /linkIdea: \(id\) => void wsCall\(linkIdeaCall\(wsHere, id\)\),/.test(app),
  "an idea dropped on a workspace and the overview's Link an idea ▸ end in the same call");
check(/ideaOntoWorkspace\(item\.id, onto\)/.test(app), "the main window's drop resolves through plans.ts's rule");
const eeHead = app.slice(app.indexOf("function EverythingElseHeader("), app.indexOf("function WsGoneRow("));
const eeGroup = app.slice(app.indexOf('"ws-group ee"'), app.indexOf("})()}", app.indexOf('"ws-group ee"')));
check(eeHead.length > 100 && !/onOpen|openWsOverview|onMenu/.test(eeHead) && eeGroup.length > 100 && !/openWsOverview|onOpen|data-ws-id/.test(eeGroup),
  "Everything Else has no overview to open, no menu, and no data-ws-id a drop could find");
check(/const wsLite = \(\) => \(wsList\?\.workspaces \?\? \[\]\)\.map/.test(app) && /invoke<\{ workspaces: WsOption\[\] \}>\("workspaces_list"\)/.test(comp),
  "what a drop or a Link picker can name is the stored list, which Everything Else is never in");
check(!/clone_project|create_project/.test(comp + over), "no second clone or create path: neither the Ideas window nor the overview has one");
check((app.match(/"clone_project"/g) ?? []).length === 1 && (app.match(/"create_project"/g) ?? []).length === 1, "the main window's dialogs stay the one door to each");
check(/<PrivacyNote path=\{full\} \/>/.test(app) && /<PrivacyNote path=\{`\$\{trimmedParent\}\/\$\{folder\}`\} \/>/.test(app), "both dialogs warn on a guarded folder");
{
  const V = await import(`data:text/javascript;base64,${Buffer.from((await transformWithEsbuild(fs.readFileSync(here("../src/privacypaths.ts"), "utf8"), "privacypaths.ts", { loader: "ts" })).code).toString("base64")}`);
  check(V.privacyArea("~/Documents/x", true) === "Documents" && V.privacyArea("/Users/d/Desktop", true) === "Desktop" && V.privacyArea("/Users/d/downloads/x", true) === "Downloads", "Documents, Desktop and Downloads are warned about");
  check(!V.privacyArea("~/workspace/Documents/x", true) && !V.privacyArea("/Users/d/DocumentsX/x", true) && !V.privacyArea("~/Documents/x", false), "…and nowhere else, and only on a Mac");
}

// ── a press can START each drag, and Home leaves the overview ───────────────
// `arm` (navdrag.ts) refuses a press inside a button that is not marked
// `data-drag-handle`, so a chip without it drags nothing and says nothing.
check(/closest\("button,input,textarea,select,a"\);\s*if \(ctl && !ctl\.hasAttribute\("data-drag-handle"\)\) return;/.test(fs.readFileSync(here("../src/navdrag.ts"), "utf8")),
  "navdrag: a press in a button arms a drag only when the button is a data-drag-handle");
for (const [file, text, want] of [
  ["WorkspaceOverview.tsx", fs.readFileSync(OVERVIEW, "utf8"), 2],
  ["WorkspaceFrame.tsx", fs.readFileSync(here("../src/WorkspaceFrame.tsx"), "utf8"), 1],
]) {
  const tags = [...text.matchAll(/onPointerDown=\{\(e\) => props\.arm(?:\?\.)?\(/g)].map((m) => text.slice(text.lastIndexOf("<button", m.index), m.index));
  check(tags.length === want, `${file}: ${want} drag source(s) (${tags.length})`);
  tags.forEach((t, i) => check(/^<button\b/.test(t) && /\sdata-drag-handle=""/.test(t), `${file}: drag source ${i + 1} is a data-drag-handle`));
}
const homeItem = app.match(/<button className=\{"home-item"[^\n]*/)?.[0] ?? "";
check(/setSel\(null\);/.test(homeItem) && /setWsOpen\(null\);/.test(homeItem), "Home in the nav leaves an open overview, not only a place");
const homeChord = app.match(/if \(target === "home"\) \{[^\n]*\}/)?.[0] ?? "";
check(/setSel\(null\);/.test(homeChord) && /setWsOpen\(null\);/.test(homeChord), "…and so does ⌘1");

// ── the mock answers every row the windows call ─────────────────────────────
for (const cmd of ["workspace_link_idea", "workspace_unlink_idea", "workspace_overview"]) check(mock.includes(`case "${cmd}":`) && consoleRows.includes(`"${cmd}"`), `the mock answers ${cmd}, and it is in ipc.ts's CONSOLE_ROWS`);

// ── the hand-off between the windows ────────────────────────────────────────
const now = 1_800_000_000_000;
check(P.showRequest(JSON.stringify({ id: A, at: now - 1000 }), now) === A, "a fresh request names its document");
check(P.showRequest(JSON.stringify({ id: A, at: now - P.SHOW_TTL_MS - 1 }), now) === null, "a request older than a minute is ignored");
check(P.showRequest(JSON.stringify({ id: "../x", at: now }), now) === null && P.showRequest("{", now) === null && P.showRequest(null, now) === null,
  "a malformed request is ignored");
check(!/MAIN_ASK_KEY|mainAsk/.test(app + comp + src), "no main-window ask is left (only the plan panel asked one)");
check(/take\(windowEnv\(\), FLOAT\)/.test(comp) && /take\(windowEnv\(\), DOCK\)/.test(app) && /window\.localStorage\.removeItem\(WS_SHOW_KEY\)/.test(app),
  "each window takes a request once (removes the key it read)");

// Main's shared host must also work in an idea pane, with no App singleton or
// second settings writer. The browser gate drives its real mutations.
const ideaActs = fs.readFileSync(process.env.MAIN_IDEA_ACTS_SRC ?? here("../src/ideas/useIdeaActs.tsx"), "utf8");
check(!/from ["'][^"']*App["']/.test(ideaActs) && !/saveSettings|loadSettings/.test(ideaActs), "shared idea actions have no App import or settings ownership");
check(/remoteHost\(\) === null/.test(ideaActs), "shared idea actions refuse a paired host");
// Which builder each act calls is not matched here (a match passes with the
// call in dead code, review of #757): ideas-acts-main-browser.mjs drives them.

console.log(failed ? `\nplans-check: ${failed} failure(s)` : "\nplans-check: all ok");
process.exit(failed ? 1 : 0);
