// The pane window's boundary (docs/proposals/ideas-in-main-window.md §4.2,
// §4.4, §8). A pane window (`app/pane.html`, `app/src/pane/main.tsx`) hosts
// the same workbench main draws for ONE selection. Three rules hold it to
// being a reader beside main, never a second main:
//
//   1. It never WRITES `ui-state.json`. Main owns that file whole (settings.ts
//      saves the whole blob), and two whole-blob writers lose each other's
//      changes. So nothing reachable from the pane's entry may import
//      `saveSettings`, `saveSettingsNow` or `loadSettings` (which saves on a
//      migration), nor send `set_settings` itself. It reads with
//      `readSettings`, which writes nothing.
//   2. It never LISTENS for a one-shot event (serve's `scope::ONE_SHOT`, read
//      from scope.rs): serve hands such an event to every socket that declared
//      it, so a `worktrees show` would land in a pane window instead of main.
//   3. It never reaches App.tsx: App mounts every poll, the nav and the
//      whole-blob writer. The pane reaches the workbench, and the check says
//      so, so rule 1 and 2 are not passing on an empty graph.
//
// Also: main's vite build has `pane.html` as an input, so the page ships.
//
// A real import-graph walk from the pane's entry (relative imports, static
// and dynamic), as viewer-boundary-check.mjs does. Run from the repo root.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const APP = fileURLToPath(new URL("..", import.meta.url));
const ROOT = path.resolve(APP, "..");
let failed = 0;
const fail = (m) => { failed++; console.log(`not ok — ${m}`); };
const ok = (m) => console.log(`ok — ${m}`);

function resolveRel(fromFile, spec) {
  const base = path.resolve(path.dirname(fromFile), spec);
  const tries = [base, `${base}.ts`, `${base}.tsx`, `${base}.js`, `${base}.jsx`,
                 path.join(base, "index.ts"), path.join(base, "index.tsx")];
  return tries.find((p) => fs.existsSync(p) && fs.statSync(p).isFile()) ?? null;
}

/** Every source file reachable from `entry` through relative imports. */
function reachable(entry) {
  const seen = new Set();
  const queue = [entry];
  const RE = /(?:^|\n)\s*(?:import|export)[\s\S]{0,400}?from\s*["']([^"']+)["']|(?:^|[^.\w])import\s*\(\s*["']([^"']+)["']\s*\)|(?:^|\n)\s*import\s+["']([^"']+)["']/g;
  while (queue.length) {
    const file = queue.pop();
    if (!file || seen.has(file)) continue;
    seen.add(file);
    if (!/\.(t|j)sx?$/.test(file)) continue;
    const src = fs.readFileSync(file, "utf8");
    for (const m of src.matchAll(RE)) {
      const spec = (m[1] ?? m[2] ?? m[3] ?? "").split("?")[0];
      if (spec.startsWith(".")) {
        const next = resolveRel(file, spec);
        if (next) queue.push(next);
      }
    }
  }
  return seen;
}

/** Code without comments, so a doc line naming a function is not a call. */
const code = (src) => src.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`])\/\/.*$/gm, "$1");

const entry = path.join(APP, "src/pane/main.tsx");
if (!fs.existsSync(entry)) {
  fail("app/src/pane/main.tsx not found — the pane window's entry is missing");
} else {
  const files = reachable(entry);
  const rel = (f) => path.relative(ROOT, f);
  const settingsFile = path.join(APP, "src/settings.ts");
  // The harness's fake backend ANSWERS `set_settings` (it is the engine's
  // side), and a built app never loads it (`VITE_MOCK` is false there).
  const mockDir = path.join(APP, "src/mock") + path.sep;

  // 3 first: what the walk covers.
  const app = [...files].find((f) => f === path.join(APP, "src/App.tsx"));
  if (app) fail("the pane reaches App.tsx — every poll, the nav and the whole-blob settings writer with it");
  else ok("the pane does not reach App.tsx");
  if (![...files].some((f) => f.endsWith(`${path.sep}workbench${path.sep}Workbench.tsx`))) {
    fail(`the pane does not reach workbench/Workbench.tsx — the rules below would hold on an empty graph (${files.size} files)`);
  } else ok(`the pane reaches the workbench (${files.size} files walked)`);

  // 1. No settings writer.
  const WRITERS = ["saveSettings", "saveSettingsNow", "loadSettings"];
  const writers = [];
  for (const f of files) {
    if (f === settingsFile || f.startsWith(mockDir) || !/\.(t|j)sx?$/.test(f)) continue;
    const src = code(fs.readFileSync(f, "utf8"));
    for (const m of src.matchAll(/import\s*(?:type\s*)?\{([^}]*)\}\s*from\s*["']([^"']+)["']/g)) {
      const names = m[1].split(",").map((x) => x.trim().split(/\s+as\s+/)[0].replace(/^type\s+/, ""));
      for (const n of names) if (WRITERS.includes(n)) writers.push(`${rel(f)} imports ${n}`);
    }
    if (/["']set_settings["']/.test(src)) writers.push(`${rel(f)} sends set_settings`);
  }
  if (writers.length) fail(`the pane can write ui-state.json: ${writers.join("; ")}`);
  else ok("nothing the pane reaches writes ui-state.json (no saveSettings, saveSettingsNow, loadSettings or set_settings)");

  // 2. No one-shot listen.
  const scope = fs.readFileSync(path.join(ROOT, "crates/worktrees-cli/src/serve/scope.rs"), "utf8");
  const oneShot = /pub const ONE_SHOT: &\[&str\] = &\[([^\]]*)\]/.exec(scope);
  const names = oneShot ? [...oneShot[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]) : [];
  if (!names.length) fail("scope.rs's ONE_SHOT not found or empty — rule 2 would hold on nothing");
  else {
    const hits = [];
    for (const f of files) {
      if (!/\.(t|j)sx?$/.test(f)) continue;
      const src = code(fs.readFileSync(f, "utf8"));
      for (const n of names) if (new RegExp(`listen\\s*(?:<[^>]*>)?\\s*\\(\\s*["'\`]${n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}["'\`]`).test(src)) hits.push(`${rel(f)} listens for ${n}`);
    }
    if (hits.length) fail(`the pane listens for a one-shot event, which could take a show from main: ${hits.join("; ")}`);
    else ok(`the pane listens for no one-shot event (${names.join(", ")})`);
  }
}

// The page ships: main's build has it as an input.
const vite = fs.readFileSync(path.join(APP, "vite.config.ts"), "utf8");
if (!fs.existsSync(path.join(APP, "pane.html"))) fail("app/pane.html not found");
else if (!/pane\.html/.test(vite)) fail("vite.config.ts does not build pane.html — the window would open on a missing page in a release");
else ok("pane.html is an input of main's vite build");

if (failed) {
  console.log(`pane-boundary-check: ${failed} failure(s)`);
  process.exit(1);
}
console.log("pane-boundary-check: ok");
