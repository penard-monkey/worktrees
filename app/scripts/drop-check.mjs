// Guards the nav drag's TERMINAL drop — what dropping a place onto an agent's
// pane types, and when it refuses (cross-project proposal §6).
//
//   node app/scripts/drop-check.mjs        # exits non-zero on failure
//
// `dnd.ts::mentionPlan` is the frontend's half of core's `reach::plan_drop`
// (crates/worktrees-core/src/reach.rs): it words the drag chip and the refusal
// BEFORE the drop, and the backend decides again on drop. A frontend that
// mirrors a core decision lies quietly unless something compares the two
// (AGENTS.md), so this runs the REAL `mentionPlan` (same slice-the-source
// shape as dnd-check.mjs) over the cases core's own unit test pins, and fails
// if that test stops pinning them.
//
// It also pins the wiring that made the old drop Claude-only and same-project
// only: every harness's pane is a drop target, and the drop passes the
// receiving project and the pane's provider to `drop_reference`.

import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const read = (rel) => fs.readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8");
let bad = 0;
const fail = (m) => { console.error(`FAIL ${m}`); bad++; };
const ok = (m) => console.log(`ok   ${m}`);

const js = (await transformWithEsbuild(read("../src/dnd.ts"), "dnd.ts", { loader: "ts", format: "esm" })).code;
const { mentionPlan, referenceInDraft, REFERENCE_LEAD } = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

// A base input: alpha → alpha, Claude up, reach off, both registered.
const base = {
  fromRepo: "/w/alpha", intoRepo: "/w/alpha", provider: "claude", agentUp: true, reach: "off",
  fromPrivate: false, intoPrivate: false, fromRegistered: true, intoRegistered: true, waiting: false,
};
const plan = (p) => mentionPlan({ ...base, ...p });
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// ── 1. the cases core's `a_drop_is_a_token_only_within_a_project_into_claude` pins ──
const cases = [
  ["same project into Claude → the @-token, no reach needed", {}, { ok: true, foreign: false, token: true }],
  ["same project into Codex → an address, no reach needed", { provider: "codex" }, { ok: true, foreign: false, token: false }],
  ["same project into pi, unregistered → an address", { provider: "pi", fromRegistered: false, intoRegistered: false }, { ok: true, foreign: false, token: false }],
  ...["claude", "codex", "pi"].map((h) => [`another project into ${h}, reach on → an address`, { fromRepo: "/w/beta", provider: h, reach: "read" }, { ok: true, foreign: true, token: false }]),
];
for (const [name, p, want] of cases) {
  const got = plan(p);
  if (!same(got, want)) fail(`${name}: got ${JSON.stringify(got)}`);
  else ok(name);
}
const refusals = [
  ["reach off", { fromRepo: "/w/beta" }, /Settings/],
  ["dragged project private", { fromRepo: "/w/client", reach: "read", fromPrivate: true }, /private/],
  ["receiving project private", { fromRepo: "/w/beta", reach: "read", intoPrivate: true }, /private/],
  ["dragged project unregistered", { fromRepo: "/w/nope", reach: "read", fromRegistered: false }, /not registered/],
  ["receiving project unregistered", { fromRepo: "/w/beta", reach: "read", intoRegistered: false }, /not registered/],
];
for (const [name, p, re] of refusals) {
  const got = plan(p);
  if (!got || got.ok || !re.test(got.hint)) fail(`refuse when ${name}: got ${JSON.stringify(got)}`);
  else ok(`refuses when ${name}`);
}
// Core must still pin the same rule, or this table is testing a memory.
const core = read("../../crates/worktrees-core/src/reach.rs");
const t = core.slice(core.indexOf("fn a_drop_is_a_token_only_within_a_project_into_claude"));
if (!t || !/Drop::Token/.test(t) || !/"codex"\)\.unwrap\(\), Drop::Address/.test(t) || !/for h in \["claude", "codex", "pi"\]/.test(t)) {
  fail("reach.rs no longer pins the token/address rule this table mirrors (a_drop_is_a_token_only_within_a_project_into_claude)");
} else ok("core's plan_drop test still pins the rule mirrored here");
for (const [needle, what] of [["Level::Off", "reach off"], ["from.private", "dragged project private"], ["into.private", "receiving project private"]]) {
  const body = core.slice(core.indexOf("pub fn plan_drop"), core.indexOf("#[derive", core.indexOf("pub fn plan_drop")));
  if (!body.includes(needle)) fail(`core plan_drop no longer refuses on ${what} — the mirror would refuse a drop the backend allows`);
}

// ── 2. the waiting-pane refusal: Codex and pi only ─────────────────────────
for (const h of ["codex", "pi"]) {
  const got = plan({ provider: h, waiting: true });
  if (!got || got.ok || !/waiting/.test(got.hint)) fail(`a waiting ${h} pane must refuse: ${JSON.stringify(got)}`);
  else ok(`a waiting ${h} pane refuses the drop`);
}
if (!same(plan({ waiting: true }), { ok: true, foreign: false, token: true })) fail("a waiting CLAUDE pane must still take the drop (its prompt ignores a bracketed paste)");
else ok("a waiting Claude pane still takes it");
if (plan({ agentUp: false }) !== null) fail("no agent in that pane → not a drop target");
else ok("no agent up → not a drop target");
if (plan({ fromRepo: "/w/beta", reach: null }) !== null) fail("reach not read yet → no promise either way");
else ok("reach unknown → no promise");
// `drop_reference` moved to the command layer with every other mutating verb;
// the app keeps a wrapper that would satisfy neither pattern below. Slice the
// real body, and refuse to pass on a slice that found nothing — an empty
// string matches no regex, so without this the check would go quiet exactly
// when the function it guards had been renamed out from under it.
const lib = read("../../crates/worktrees-api/src/ops.rs");
const from = lib.indexOf("pub fn drop_reference(");
const to = lib.indexOf("fn drop_token(", from);
if (from < 0 || to < 0) fail("drop_reference / drop_token are not where this check looks (worktrees-api/src/ops.rs)");
const dr = lib.slice(from, to);
if (!/State::Waiting/.test(dr) || !/prov\.id != worktrees_core::provider::CLAUDE\.id/.test(dr)) {
  fail("drop_reference no longer refuses a waiting Codex/pi pane itself — the frontend's refusal is advice, the backend's is the gate");
} else ok("drop_reference refuses a waiting Codex/pi pane itself");

// ── 3. the wiring ──────────────────────────────────────────────────────────
const term = read("../src/TerminalPane.tsx");
if (/drop=\{provider === "claude"/.test(term) || !/dropProvider=\{provider\}/.test(term)) {
  fail("TerminalPane must make EVERY harness's pane a drop target and say which harness it is");
} else ok("every harness's pane is a drop target, labelled with its provider");
const app = read("../src/App.tsx");
if (!/mentionPlan\(\{/.test(app)) fail("resolveDrop no longer asks mentionPlan");
else ok("resolveDrop asks mentionPlan");
const call = app.match(/invoke<string>\("drop_reference", \{([^}]*)\}/);
if (!call || !/intoRepo/.test(call[1]) || !/provider/.test(call[1])) {
  fail("commitDrop must pass intoRepo and provider to drop_reference — the server name is the RECEIVING project's");
} else ok("drop_reference gets the receiving project and the pane's provider");
{
  const rd = app.slice(app.indexOf("const termEl = el?.closest"), app.indexOf('const zone = el?.closest<HTMLElement>("[data-tier]")'));
  // The waiting refusal keys on the RECEIVING harness, as drop_reference does
  // per provider — the merged set refused a Codex drop because a Claude in the
  // same place was waiting.
  if (!/waitingBy\s*\?\s*!!waitingBy\[provider\]\?\.has\(selected\.path\)/.test(rd)) fail("the drop's waiting check is not keyed on the receiving harness (waiting_by)");
  else ok("the waiting check keys on the receiving harness");
  // The chip shows what will be PASTED (mention::address), not a bare slug.
  if (!/label: from \? `lane \$\{from\}:\$\{item\.slug\}` : `lane \$\{item\.slug\}`/.test(rd) || !/format!\("lane \{p\}:\{slug\}"\)/.test(fs.readFileSync(new URL("../../crates/worktrees-core/src/mention.rs", import.meta.url), "utf8"))) fail("the drag chip no longer shows the address that will be pasted");
  else ok("the drag chip shows the exact address that will be pasted");
  // Names and `private` from the registry as last read, not the workspace snapshot.
  if (!/const pv = \(root: string\) => crossProject\?\.projects/.test(rd)) fail("the drop reads names/private from ws rather than crossProject");
  else ok("names and private come from crossProject");
}

// ── 4. a drop on the chat: into the draft, never the pane ───────────────────
const TOKEN = "@worktrees:place://x";
for (const [name, [d, s, e, ref], want, caretAfter] of [
  ["an empty draft takes the lead-in", ["", 0, 0, TOKEN], `${REFERENCE_LEAD}${TOKEN} `, TOKEN],
  ["whitespace alone still starts the message", ["  ", 2, 2, TOKEN], `  ${REFERENCE_LEAD}${TOKEN} `, TOKEN],
  ["the start of a draft takes the lead-in", ["why", 0, 0, TOKEN], `${REFERENCE_LEAD}${TOKEN} why`, TOKEN],
  ["mid-draft: the reference alone, spaced", ["ab cd", 2, 2, TOKEN], `ab ${TOKEN} cd`, TOKEN],
  ["after a space: no second space", ["ab ", 3, 3, TOKEN], `ab ${TOKEN} `, TOKEN],
  ["a selection is replaced", ["ab cd ef", 3, 5, TOKEN], `ab ${TOKEN} ef`, TOKEN],
  ["an address needs no lead-in", ["", 0, 0, "place a:b"], "place a:b ", "place a:b"],
]) {
  const got = referenceInDraft(d, s, e, ref);
  if (got.draft !== want) fail(`${name}: got ${JSON.stringify(got.draft)}`);
  else if (!got.draft.slice(0, got.caret).endsWith(caretAfter)) fail(`${name}: the caret is not after the reference (${got.caret})`);
  else ok(name);
}
// The lead-in exists because of this refusal; if it goes, so should the lead-in.
const harness = read("../../crates/worktrees-core/src/harness.rs");
if (!/matches!\(c, '\/' \| '@' \| '!' \| '#'\)/.test(harness)) fail("typed_line_ok no longer refuses a leading / @ ! #, which is what the chat's lead-in answers");
else ok("the lead-in still answers typed_line_ok's refusal of a leading @");
const chatPane = read("../src/ChatPane.tsx");
if (!/className="chat"[^>]*data-drop="mention"[^>]*data-drop-into="chat"/.test(chatPane)) fail("the whole chat, transcript included, must be the drop target");
else ok("the whole chat is the drop target");
const commit = app.slice(app.indexOf("const commitDrop ="), app.indexOf('invoke<string>("drop_reference"'));
if (!/target\.intoPath[\s\S]*invoke<string>\("place_reference"[\s\S]*insertReference\(/.test(commit)) fail("a drop on the chat must ask place_reference and fill the draft, before drop_reference can paste");
else ok("a drop on the chat asks place_reference and never reaches drop_reference");
{
  // The DECISION, not only its mechanism: with `intoPath: null` every drop on
  // the chat falls through to `drop_reference` and pastes into the pane, the
  // behaviour this replaces, and all the wiring above still reads right.
  const rd = app.slice(app.indexOf("const termEl = el?.closest"), app.indexOf('const zone = el?.closest<HTMLElement>("[data-tier]")'));
  if (!/const intoChat = termEl\.dataset\.dropInto === "chat"/.test(rd)) fail("resolveDrop must read data-drop-into off the element it hit-tested");
  else if (!/intoPath: intoChat \? selected\?\.path/.test(rd)) fail("resolveDrop must set intoPath from that: without it a drop on the chat pastes into the pane");
  else ok("a drop on the chat is told apart by what the pointer hit");
}
// Escape in a live drag cancels the drag and nothing else. In a bubble listener
// it never arrives: the chat stops it to stop the turn, and xterm to send it to
// the pty, so "cancel" interrupted the agent and the drop still landed.
{
  const nav = read("../src/navdrag.ts");
  const key = nav.match(/const key = \(e: KeyboardEvent\) => \{[\s\S]*?\n    \};/)?.[0] ?? "";
  if (!/window\.addEventListener\("keydown", key, true\)/.test(nav)) fail("the drag's Escape must listen in the capture phase");
  else if (!/g\.current\?\.live/.test(key) || !/stopImmediatePropagation\(\)/.test(key)) fail("the drag's Escape must own the key, and only while a gesture is live");
  else ok("a live drag owns Escape");
}
if (!/waiting: !intoChat &&/.test(app)) fail("a waiting agent must not refuse a drop into the draft: nothing reaches its pane");
else ok("a waiting agent does not refuse a drop into the draft");

if (/a session can only reference worktrees from its own project/.test(app)) fail("the old blanket refusal is back");
else ok("the old same-project-only refusal is gone");

console.log(bad ? `\n${bad} failure(s)` : "\nall good");
process.exit(bad ? 1 : 0);
