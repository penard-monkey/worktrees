// Guards the rule that keeps a markdown table's short column readable.
//
//   node app/scripts/md-table-check.mjs        # exits non-zero on failure
//
// Every host of rendered markdown that holds prose sets `overflow-wrap:
// anywhere` on itself (`.chat-bubble`, `.hs-read`, `.plan-lead`), and a table
// cell inherits it. `anywhere` lowers a cell's MIN-CONTENT width to one
// character, so table-layout: auto hands every pixel to the long columns and
// crushes a short one to "Na / me", "He / ca / to / n" (the report of
// 2026-12-06, fix/chat-table-wrap). `.md-table th, .md-table td` takes it back
// with `break-word` (which min-content ignores) and `word-break: normal`, and
// `.md-tablewrap` scrolls the table that is then too wide. The browser half is
// chat-table-browser.mjs; this half reads every sheet, because a later rule
// aimed at cells (`.chat-bubble td { overflow-wrap: anywhere }`) would undo it
// in one host and pass every mock that does not draw that host.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SRC = fileURLToPath(new URL("../src/", import.meta.url));
const sheets = [];
(function walk(dir) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p);
    else if (e.name.endsWith(".css")) sheets.push(p);
  }
})(SRC);

/** Every rule in a sheet as [selector, declarations], comments stripped. */
function rules(css) {
  const out = [];
  const flat = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of flat.matchAll(/([^{}]+)\{([^{}]*)\}/g)) out.push([m[1].trim(), m[2]]);
  return out;
}
const decl = (body, prop) => {
  const all = [...body.matchAll(new RegExp(`(?:^|;)\\s*${prop}\\s*:\\s*([^;]+)`, "g"))];
  return all.length ? all[all.length - 1][1].trim() : null;
};

let failed = 0;
const fail = (msg) => { failed++; console.log(`not ok — ${msg}`); };
const ok = (msg) => console.log(`ok — ${msg}`);

const app = rules(fs.readFileSync(path.join(SRC, "App.css"), "utf8"));
const cell = app.filter(([s]) => s === ".md-table th, .md-table td");
// The last value in source order wins between equal selectors.
let wrap = null, brk = null;
for (const [, body] of cell) {
  wrap = decl(body, "overflow-wrap") ?? wrap;
  brk = decl(body, "word-break") ?? brk;
}
if (wrap === "break-word" || wrap === "normal") ok(`a table cell resets overflow-wrap (${wrap})`);
else fail(`.md-table th, .md-table td must set overflow-wrap to break-word or normal, not ${wrap ?? "nothing"}: the host's \`anywhere\` would reach the cells`);
if (brk === "normal") ok("a table cell resets word-break (normal)");
else fail(`.md-table th, .md-table td must set word-break: normal, not ${brk ?? "nothing"}`);

const tw = app.filter(([s]) => s === ".md-tablewrap").map(([, b]) => decl(b, "overflow-x")).filter(Boolean).pop();
if (tw === "auto" || tw === "scroll") ok(`a too-wide table scrolls in .md-tablewrap (overflow-x: ${tw})`);
else fail(`.md-tablewrap must scroll sideways (overflow-x: auto), not ${tw ?? "nothing"}`);

// No later rule aimed at table cells may loosen them again, in any sheet.
const loose = /^(anywhere|break-all|break-word)$/;
for (const file of sheets) {
  for (const [sel, body] of rules(fs.readFileSync(file, "utf8"))) {
    if (sel === ".md-table th, .md-table td") continue;
    const targetsCell = sel.split(",").some((s) => /(^|[\s>+~])(td|th)\b|md-table\b[^,]*\b(td|th)\b/.test(s.trim()));
    if (!targetsCell) continue;
    const w = decl(body, "overflow-wrap"), b = decl(body, "word-break");
    if (w === "anywhere" || (b && loose.test(b)))
      fail(`${path.relative(SRC, file)}: \`${sel}\` loosens a table cell's wrapping again (${w === "anywhere" ? `overflow-wrap: ${w}` : `word-break: ${b}`})`);
  }
}
if (!failed) ok("no sheet loosens a table cell's wrapping again");
if (failed) { console.log(`${failed} failed`); process.exit(1); }
