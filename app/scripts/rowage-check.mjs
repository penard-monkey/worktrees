// A nav row's age (`.row-age`, its last-worked time) is shown at rest.
//
// v0.56.0's quiet chrome (#728) put `.row-age` in the list of details hidden
// until a row is hovered, focused or selected, so every lane row in the nav,
// All projects and Workspaces alike, showed no age, while the selected row and
// the workspace chat rows did (owner's report, 2026-12-04). The age is what
// the nav sorts by and what a stale row's dim is explained by; it is not a
// secondary detail.
//
// The rule: no App.css rule may hide `.row-age` (visibility: hidden,
// display: none, opacity: 0) unless its selector REQUIRES an interaction
// state (`:hover`, `:focus…`, `.sel`) outside a `:not(…)`. Those are the
// enter-button swap, which puts the ▸ where the age was on the row you are
// pointing at. Run from the repo root: node app/scripts/rowage-check.mjs
import { readFileSync } from "node:fs";

const css = readFileSync(process.argv[2] ?? "app/src/App.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** Innermost `selector { body }` blocks, @media bodies descended into. */
function rules(text) {
  const out = [];
  const re = /([^{};]*)\{([^{}]*)\}/g;
  let m;
  while ((m = re.exec(text))) out.push({ selector: m[1].trim(), body: m[2] });
  return out;
}

/** Drop every `:not(…)`, balanced, so what is left is what the selector requires. */
function required(sel) {
  let s = sel;
  for (;;) {
    const i = s.indexOf(":not(");
    if (i < 0) return s;
    let depth = 0, j = i + 4;
    for (; j < s.length; j++) {
      if (s[j] === "(") depth++;
      else if (s[j] === ")" && --depth === 0) break;
    }
    s = s.slice(0, i) + s.slice(j + 1);
  }
}

/** Split a selector list on top-level commas. */
function list(sel) {
  const parts = [];
  let depth = 0, cur = "";
  for (const ch of sel) {
    if (ch === "(") depth++;
    if (ch === ")") depth--;
    if (ch === "," && depth === 0) { parts.push(cur); cur = ""; } else cur += ch;
  }
  parts.push(cur);
  return parts.map((p) => p.trim()).filter(Boolean);
}

const hides = /visibility\s*:\s*hidden|display\s*:\s*none|opacity\s*:\s*0(?![.\d])/;
const failures = [];
let seen = 0;
for (const { selector, body } of rules(css)) {
  if (!selector.includes("row-age") || selector.startsWith("@")) continue;
  seen++;
  if (!hides.test(body)) continue;
  for (const one of list(selector)) {
    if (!one.includes("row-age")) continue;
    if (/:hover|:focus|\.sel\b/.test(required(one))) continue;
    failures.push(one.replace(/\s+/g, " "));
  }
}

if (seen === 0) {
  console.log("not ok - no App.css rule names .row-age; the check is reading the wrong file");
  process.exit(1);
}
if (failures.length) {
  for (const f of failures) console.log(`not ok - a resting row hides its age: ${f}`);
  process.exit(1);
}
console.log(`ok - ${seen} rules name .row-age, none hides it on a resting row`);
