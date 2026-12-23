// Holds Settings → Profiles to what its list must let a person do WITHOUT
// scrolling: tell the entries apart, see which is the default, and delete one.
// The owner's screen of 2026-12-23: two rows both named "New profile", each
// with an orange NEEDS SIGN-IN, "New profile" and "Clear default" under them,
// and Delete only at the very bottom of the editor, below the fold. It read as
// "profiles can't be deleted".
//
//   node app/scripts/profiles-check.mjs     # exits non-zero on failure
//
// The name rule is the real `profileNames.ts`, loaded and run. The panel is
// read as source: the row that the list maps over, cut out by its braces.
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const here = (rel) => fileURLToPath(new URL(rel, import.meta.url));
let bad = 0;
const ok = (cond, m) => { if (cond) console.log(`ok   ${m}`); else { console.log(`not ok  ${m}`); bad++; } };

// ── 1. a new profile never takes a name the list already shows ──
let names = null;
try {
  const src = fs.readFileSync(here("../src/profileNames.ts"), "utf8");
  const js = (await transformWithEsbuild(src, "profileNames.ts", { loader: "ts", format: "esm" })).code;
  names = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
} catch (e) {
  ok(false, `profileNames.ts loads (${String(e).split("\n")[0]})`);
}
if (names) {
  const f = names.freshProfileName;
  ok(f([]) === "New profile", "the first is `New profile`");
  ok(f(["New profile"]) === "New profile 2", "a second is `New profile 2`");
  ok(f(["New profile", "New profile 2"]) === "New profile 3", "a third is `New profile 3`");
  ok(f(["New profile 2"]) === "New profile", "a freed plain name is used again");
  ok(f(["new PROFILE ", "Work"]) === "New profile 2", "taken is judged without case or outer spaces");
  ok(f(["New profile", "New profile 3"]) === "New profile 2", "the lowest free number");
  const d = names.duplicateNames;
  ok(d(["a", "A ", "b"]).has("a") && !d(["a", "A ", "b"]).has("b"), "duplicateNames finds names shown twice");
}

// ── 2. the panel ──
const panel = fs.readFileSync(here("../src/ProfilesPanel.tsx"), "utf8");
ok(/freshProfileName\(/.test(panel) && !/const name = "New profile";/.test(panel), "create() asks freshProfileName, not a fixed name");

// The row: from `profiles.map((p) => (` to the paren that closes it.
const at = panel.indexOf("profiles.map((p) => (");
let row = "";
if (at >= 0) {
  let depth = 0, i = panel.indexOf("(", at + "profiles.map".length);
  for (let j = i; j < panel.length; j++) {
    if (panel[j] === "(") depth++;
    else if (panel[j] === ")" && --depth === 0) { row = panel.slice(i, j + 1); break; }
  }
}
ok(row.length > 0, "the list's row is found");
ok(/arm\.confirm\("profile:" \+ p\.id, \(\) => void remove\(p\.id\)\)/.test(row), "each ROW has its own two-click Delete");
ok(/Really delete\?/.test(row), "the row's Delete says `Really delete?` once armed");
ok(/className="profile-id"[^>]*>\{p\.id\}/.test(row), "each row shows the profile's identifier, which is what tells two same-named ones apart");
ok(!/className="upd-tag warn"[^>]*>\s*needs sign-in/.test(row) && /className="upd-tag quiet"[^>]*>\s*signs in on first launch/.test(row), "an unused profile says it signs in on first launch, and not as a warning");
ok(/data-testid="profiles-default-line"/.test(panel), "the section says which profile is the default, or that none is");
// Deleting a row that is not the one being edited must leave the editor alone.
const rm = panel.match(/const remove = async \(id: string\) => \{[\s\S]*?\n  \};/)?.[0] ?? "";
ok(/if \(sel === id\)/.test(rm), "remove() clears the editor only when it deleted the profile being edited");

if (bad) { console.log(`profiles-check: ${bad} failure(s)`); process.exit(1); }
console.log("profiles-check: all ok");
