// Guards the nav's mark for a lane that finished without reporting.
//
//   node app/scripts/lanemark-check.mjs        # from the repo root, as CI does
//
// The ENGINE decides (`worktrees_core::lanefinish`, carried on a place row as
// `unreported_finish`). The frontend only words and draws it, so what can go
// wrong here is not the rule but the seams:
//   1. the wording (the owner's: "finished X ago and has not reported to Y");
//   2. the field's SHAPE drifting from core's `Mark` (a renamed field draws
//      nothing, with every other check green) — parsed from lanefinish.rs;
//   3. the mark leaking into the afterglow: it must not touch the dot slot
//      (`dotClass`/`dotTitle`), `unreadOf`/`unseenWork`, or the ack, because a
//      VISIT does not clear it and the unread ring is a different fact;
//   4. the hue rule: an accent token is a fill, so the words are --txt-dim.
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const read = (rel) => fs.readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8");
let bad = 0;
const fail = (m) => { console.error(`FAIL ${m}`); bad++; };
const eq = (got, want, what) => { if (JSON.stringify(got) !== JSON.stringify(want)) fail(`${what}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`); };

const js = (await transformWithEsbuild(read("../src/lanemark.ts"), "lanemark.ts", { loader: "ts", format: "esm" })).code;
const M = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
const { hasUnreported, unreportedTitle } = M;

// 1. wording
const idle = { finished: 100, ended: false, ahead: 2, reports_to: "orchestrator" };
eq(unreportedTitle(idle, "12m"), "Finished 12m ago (2 commits ahead) and has not reported to orchestrator", "idle, two commits");
eq(unreportedTitle({ ...idle, ahead: 1 }, "now"), "Finished just now (1 commit ahead) and has not reported to orchestrator", "now, one commit");
eq(unreportedTitle({ ...idle, ended: true, ahead: 0, reports_to: "(main)" }, "3h"), "Its session ended 3h ago and has not reported to (main)", "ended, no commits");
// A failed start (fix/codex-lane-model-errors): Codex's words, and its own label.
const { unreportedLabel } = M;
const why = "Codex stopped with an error: The 'astra' model is not supported";
eq(unreportedTitle({ ...idle, ahead: 0, failed: why, never_started: true }, "2m"), `Did not start 2m ago: ${why}. It has not reported to orchestrator`, "a failed start");
// Codex's real messages end with a period of their own: one, never two.
eq(unreportedTitle({ ...idle, failed: `${why} when using Codex with a ChatGPT account.` }, "now"), `Stopped on an error just now: ${why} when using Codex with a ChatGPT account. It has not reported to orchestrator`, "Codex's own period");
eq(unreportedTitle({ ...idle, failed: why }, "now"), `Stopped on an error just now: ${why}. It has not reported to orchestrator`, "a later failure");
eq([unreportedLabel(idle), unreportedLabel({ ...idle, failed: why }), unreportedLabel({ ...idle, failed: why, never_started: true })], ["unreported", "failed", "did not start"], "the labels");
for (const bad of [undefined, null, {}, { finished: "x", reports_to: "a" }, { finished: 1, reports_to: "" }]) {
  if (hasUnreported(bad)) fail(`hasUnreported accepted ${JSON.stringify(bad)}`);
}
if (!hasUnreported(idle)) fail("hasUnreported refused a whole mark");

// 2. shape: the TS type and core's Mark carry the same fields
const core = read("../../crates/worktrees-core/src/lanefinish.rs");
const rust = /pub struct Mark \{([\s\S]*?)\n\}/.exec(core)?.[1];
if (!rust) fail("could not find `pub struct Mark` in lanefinish.rs");
else {
  const fields = [...rust.matchAll(/pub (\w+):/g)].map((m) => m[1]).sort();
  const ts = (/export type UnreportedFinish = \{([\s\S]*?)\};/.exec(read("../src/lanemark.ts"))?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
  eq([...ts.matchAll(/(\w+)\??:/g)].map((m) => m[1]).sort(), fields, "UnreportedFinish fields vs core's Mark");
  if (/commits|lane\b/.test(rust)) fail("core's Mark carries commit names or a lane: it rides on rows that reach paired devices");
}

// 3. the afterglow stays apart
const app = read("../src/App.tsx");
const fnBody = (name) => {
  const i = app.indexOf(`const ${name} = `);
  if (i < 0) { fail(`App.tsx has no \`const ${name}\``); return ""; }
  const j = app.indexOf("\n  const ", i + 10);
  return app.slice(i, j < 0 ? i + 800 : j);
};
for (const f of ["dotClass", "dotStyle", "dotTitle", "doneOf", "unreadOf", "unseenWork", "activityOf"]) {
  if (/unreported/.test(fnBody(f))) fail(`${f} reads the unreported mark: it belongs beside the dot, never in the afterglow's derivation`);
}
const ack = /const ack = [\s\S]*?\n  \};?\n/.exec(app)?.[0] ?? "";
if (/unreported/.test(ack)) fail("ack reads the unreported mark: a visit must not clear it");
if (!/hasUnreported\(p\.unreported_finish\)/.test(app)) fail("placeRow does not draw p.unreported_finish");
if (/ahead\s*[<>]=?\s*\d[\s\S]{0,40}reports_to|reports_to\s*===/.test(app.replace(/\/\/.*$/gm, ""))) fail("App.tsx decides something from reports_to: the engine decides");

// 4. hue lives in a dot and a tint; words take --txt-dim
const css = read("../src/App.css");
const rule = (sel) => new RegExp(`${sel.replace(/[.]/g, "\\.")}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? "";
const g = rule(".g-unrep");
if (!g) fail(".g-unrep has no rule");
if (!/color:\s*var\(--txt-(hi|dim)\)/.test(g)) fail(".g-unrep words must be --txt-hi or --txt-dim");
if (/(^|[;\s])color:\s*var\(--(warn|danger|accent)/.test(g)) fail(".g-unrep puts an accent token on text");
if (!/background:\s*var\(--warn\)/.test(rule(".g-unrep-dot"))) fail(".g-unrep-dot carries the hue");
if (!/color-mix\([^)]*var\(--warn\)/.test(g)) fail(".g-unrep tint should be a --warn mix over the panel");

if (bad) { console.error(`${bad} failure(s)`); process.exit(1); }
console.log("ok: lanemark");
