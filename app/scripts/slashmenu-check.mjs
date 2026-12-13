// The chat composer's slash commands (docs/proposals/chat-slash-commands.md):
// the menu's filtering, the two-press confirm, and the refusals in words —
// `app/src/slash.ts`, run as it is (its only import is a type) — and that
// the words key on the refusals the host actually gives:
//
//   node app/scripts/slashmenu-check.mjs      # exits non-zero on failure
//
// It also holds the composer's shell line (a draft that starts with `!`, sent
// as `agent_command`'s name `!`): `shellDraft`/`shellProblem` against a model
// of `slash::shell_line` built from the Rust, for every code point, and the
// one harness the host runs it for.
//
// SLASHMENU_{SLASH,AGENTS,CORE,HARNESS} point the check at a mutated copy.
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const SRC = {
  slash: process.env.SLASHMENU_SLASH ?? here("../src/slash.ts"),
  agents: process.env.SLASHMENU_AGENTS ?? here("../../crates/worktrees-api/src/agents.rs"),
  core: process.env.SLASHMENU_CORE ?? here("../../crates/worktrees-core/src/slash.rs"),
  harness: process.env.SLASHMENU_HARNESS ?? here("../../crates/worktrees-core/src/harness.rs"),
};
let failed = 0;
const fail = (m) => { failed++; console.log(`FAIL ${m}`); };
const ok = (m) => console.log(`ok   ${m}`);
const eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const check = (what, got, want) => (eq(got, want) ? ok(what) : fail(`${what}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`));
const read = (p) => fs.readFileSync(p, "utf8");

const src = read(SRC.slash);
if (/^import (?!type )/m.test(src)) { fail("slash.ts imports at runtime — it must stay pure"); process.exit(1); }
const js = (await transformWithEsbuild(src, "slash.ts", { loader: "ts", format: "esm" })).code;
const S = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

const cmd = (name, o = {}) => ({ name, description: o.description ?? `${name} it`, source: o.source ?? "built-in", tier: o.tier ?? "normal", args: o.args ?? true, ...o });
const LIST = [
  // `statusline` before `status`, as no alphabet puts them: the exact name
  // must come first by the menu's own order.
  cmd("statusline"), cmd("status", { description: "Show Claude Code status" }), cmd("usage", { description: "Show session cost, plan usage" }),
  cmd("compact"), cmd("context"), cmd("model", { args: false }), cmd("clear", { confirm: "Starts a new conversation." }),
  cmd("login", { tier: "sensitive", why: "account" }), cmd("hello", { source: "project" }), cmd("sub:nested", { source: "project" }),
  cmd("preexec", { source: "project", tier: "sensitive", why: "its file runs a shell command before the model sees it" }),
];
const names = (l) => l.map((c) => c.name);

// ── the draft ────────────────────────────────────────────────────────────────
check("`/status` is a command line", S.slashDraft("/status"), { name: "status", args: null });
check("a space starts its argument", S.slashDraft("/compact keep the facts"), { name: "compact", args: "keep the facts" });
check("a leading space is a message", S.slashDraft(" /status"), null);
check("plain text is a message", S.slashDraft("hello /status"), null);
check("the menu shows while the name is typed", [S.menuFor("/"), S.menuFor("/sta"), S.menuFor("/compact "), S.menuFor("hi")], ["", "sta", null, null]);

// ── the menu's filtering ─────────────────────────────────────────────────────
check("names that start with it, the exact one first", names(S.filterCommands(LIST, "status")), ["status", "statusline"]);
check("then names that contain it, then descriptions", names(S.filterCommands(LIST, "us")), ["usage", "status", "statusline"]);
check("case does not matter", names(S.filterCommands(LIST, "COMP")), ["compact"]);
check("a namespace's part matches", names(S.filterCommands(LIST, "nest")), ["sub:nested"]);
check("a description matches", names(S.filterCommands(LIST, "plan usage")), ["usage"]);
check("not from fewer than three letters: `co` lists only names", names(S.filterCommands(LIST, "co")), ["compact", "context"]);
check("`/` alone lists them all, shortest first", S.filterCommands(LIST, "").length, LIST.length);
check("nothing matches nothing", S.filterCommands(LIST, "zzz"), []);
const many = Array.from({ length: 80 }, (_, i) => cmd(`c${String(i).padStart(2, "0")}`));
check("the menu is capped", S.filterCommands(many, "").length, S.MENU_MAX);
check("sources in words", LIST.filter((c) => ["status", "hello"].includes(c.name)).map(S.sourceWord).concat(S.sourceWord(cmd("x", { source: "plugin", plugin: "worktrees" }))), ["Built-in", "This repository", "Plugin · worktrees"]);

// ── the confirm ──────────────────────────────────────────────────────────────
const by = (n) => LIST.find((c) => c.name === n);
check("a plain command has no confirm", S.confirmWords(by("status")), null);
check("/clear confirms with its own words", S.confirmWords(by("clear")), "Starts a new conversation.");
check("a sensitive command confirms with why", S.confirmWords(by("preexec")), "A sensitive command: its file runs a shell command before the model sees it.");
check("a plain command runs on one press", S.confirmStep(by("status"), "/status", null, 1000), { run: true, armed: null });
const first = S.confirmStep(by("clear"), "/clear", null, 1000);
check("the first press arms", first, { run: false, armed: { line: "/clear", until: 1000 + S.ARM_MS } });
check("the second press of the same line runs", S.confirmStep(by("clear"), "/clear", first.armed, 2000), { run: true, armed: null });
check("a second press too late arms again", S.confirmStep(by("clear"), "/clear", first.armed, 1000 + S.ARM_MS + 1).run, false);
check("a changed line arms again", S.confirmStep(by("login"), "/login", first.armed, 2000).run, false);

// ── the refusals the composer makes before the host is asked ─────────────────
const argProblem = (s) => (/[\u0000-\u001f]/.test(s) ? "Text contains a control character" : null);
check("a listed command with no argument is fine", S.commandProblem(LIST, "/status", argProblem), null);
check("an unknown name", S.commandProblem(LIST, "/nope", argProblem), "/nope is not one of this agent’s commands.");
check("/model takes no argument", S.commandProblem(LIST, "/model sonnet", argProblem)?.startsWith("/model takes no argument from the chat"), true);
check("no @ in an argument", S.commandProblem(LIST, "/compact keep @README", argProblem)?.includes("“@”"), true);
check("the argument's line rule is the message rule", S.commandProblem(LIST, "/compact a\tb", argProblem), "Its argument: text contains a control character");
check("before the list is read", S.commandProblem(null, "/status", argProblem), "Reading the agent’s commands…");
check("a message is no command", S.commandProblem(LIST, "hello", argProblem), null);

// ── the words, and the host's refusals they key on ───────────────────────────
const agents = read(SRC.agents);
const core = read(SRC.core);
const rust = (src, name) => src.match(new RegExp(`pub const ${name}: &str = "([^"]*)";`))?.[1] ?? null;
const HOST = {
  admin: rust(agents, "ERR_NEEDS_ADMIN"), menu: rust(agents, "ERR_MENU_OTHER"), promptUp: rust(agents, "ERR_PROMPT_UP"),
  unknown: rust(core, "ERR_UNKNOWN"), shell: rust(core, "ERR_SHELL"), memory: rust(core, "ERR_MEMORY"), noArgs: rust(core, "ERR_NO_ARGS"),
};
for (const [k, v] of Object.entries(HOST)) if (!v) fail(`the host has no ${k} refusal where this check reads it`);
const said = (err) => S.commandWords(err, "Claude");
check("admin", said(HOST.admin).line.includes("admin permission"), true);
check("unknown", said(`${HOST.unknown} /nope`).line, "Not one of this agent’s commands: /nope.");
check("`!` as a slash name: a host from before shell lines", said(HOST.shell).line.includes("update Worktrees"), true);
check("memory", said(HOST.memory).line.startsWith("“#” writes"), true);
check("no argument", said(`/model ${HOST.noArgs}: pick from what it opens instead`).line.startsWith("/model takes no argument"), true);
check("another name lit: the terminal", said(`${HOST.menu} (/sub:nested) than /nested: nothing was submitted`).terminal, true);
check("a prompt is up", said(HOST.promptUp).prompt, true);
check("an older host", said("unknown command: agent_command").line.includes("update Worktrees"), true);

// ── a shell line ─────────────────────────────────────────────────────────────
const harness = read(SRC.harness);
const rustUsize = (src, name) => Number(src.match(new RegExp(`pub const ${name}: usize = (\\d+);`))?.[1] ?? NaN);
check("SHELL is slash::SHELL", S.SHELL, rust(core, "SHELL"));
check("SHELL_LINE_MAX is slash::SHELL_LINE_MAX", S.SHELL_LINE_MAX, rustUsize(core, "SHELL_LINE_MAX"));
// The body of `fn name(`, to its closing brace at column 0 or 4.
const body = (src, head) => {
  const i = src.indexOf(head);
  if (i < 0) return null;
  const indent = src.lastIndexOf("\n", i) + 1;
  const pad = src.slice(indent, i).match(/^ */)[0];
  const end = src.indexOf(`\n${pad}}\n`, i);
  return end < 0 ? null : src.slice(i, end);
};
// `slash::shell_line` as it reads today, in its order; a rule added or moved
// there fails here until this model and `shellProblem` follow it.
const shellLine = body(core, "pub fn shell_line(") ?? "";
const typedShell = body(harness, "pub fn typed_shell_ok(") ?? "";
const typedChars = body(harness, "fn typed_chars_ok(") ?? "";
const SHAPE = [
  [shellLine, "let command = command.trim();", "the command is trimmed (Unicode White_Space)"],
  [shellLine, "if command.is_empty() {", "then an empty one is refused"],
  [shellLine, 'let line = format!("{SHELL}{command}");', "the line is `!` and the command"],
  [shellLine, "if line.len() > SHELL_LINE_MAX {", "its bound, in bytes, counts the `!`"],
  [shellLine, "crate::harness::typed_shell_ok(command, SHELL_LINE_MAX)", "then the command's characters"],
  [typedShell, "typed_chars_ok(command, max, false)", "typed_shell_ok is the character rule with no line breaks and no leading rule"],
  [typedChars, "text.chars().any(|c| c.is_control() && !(line_breaks && c == '\\n'))", "a control character (Cc) is refused"],
  [typedChars, "text.chars().find(|c| invisible(*c))", "then an INVISIBLE one"],
];
let shapeOk = true;
for (const [src, needle, what] of SHAPE) if (!src.includes(needle)) { shapeOk = false; fail(`the host's shell rule no longer reads \`${needle}\` (${what}): update this model, and shellProblem`); }
const order = ["command.is_empty()", "line.len() > SHELL_LINE_MAX", "typed_shell_ok("].map((n) => shellLine.indexOf(n));
if (order.some((x, i) => x < 0 || (i && x < order[i - 1]))) { shapeOk = false; fail("slash::shell_line's checks are not in the order empty, length, characters"); }
const table = /const INVISIBLE: &\[\(u32, u32\)\] = &\[([\s\S]*?)\];/.exec(harness);
const INVISIBLE = table ? [...table[1].matchAll(/\(0x([0-9A-Fa-f]+),\s*0x([0-9A-Fa-f]+)\)/g)].map((m) => [parseInt(m[1], 16), parseInt(m[2], 16)]) : [];
if (!INVISIBLE.length) { shapeOk = false; fail("harness.rs's INVISIBLE table is not where this check looks"); }
if (shapeOk) ok("slash::shell_line reads as modelled: trimmed, empty, length, control, invisible");
const enc = (t) => new TextEncoder().encode(t).length;
/** What `slash::shell_line` refuses the draft's command for, or null. */
function hostShell(draft) {
  const c = draft.replace(/^\p{White_Space}+/u, "").slice(1).replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
  if (!c) return "empty";
  if (enc(`!${c}`) > S.SHELL_LINE_MAX) return "length";
  const cps = [...c].map((ch) => ch.codePointAt(0));
  if (cps.some((cp) => cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f))) return "control";
  if (cps.some((cp) => INVISIBLE.some(([lo, hi]) => cp >= lo && cp <= hi))) return "invisible";
  return null;
}
/** Which of those `shellProblem`'s words are, for a Claude lane. */
function clientShell(draft) {
  const p = S.shellProblem("claude", "Claude", draft);
  if (p === null) return null;
  if (p.startsWith("Type a shell command")) return "empty";
  if (p.startsWith("Too long for a shell line")) return "length";
  if (p.startsWith("Use one line")) return "control";
  if (p.startsWith("Remove the invisible")) return "invisible";
  return `unknown words: ${p}`;
}
if (shapeOk) {
  const differ = [];
  for (let cp = 0; cp <= 0x10ffff && differ.length < 12; cp++) {
    if (cp >= 0xd800 && cp <= 0xdfff) continue;
    const ch = String.fromCodePoint(cp);
    for (const [draft, where] of [[`!${ch}x`, "heading the command"], [`!x${ch}x`, "inside it"], [`!x${ch}`, "ending it"], [`${ch}!x`, "before the !"]]) {
      if (S.shellDraft(draft) === null) {
        // Only a draft whose first non-space character is `!` is a shell line.
        if (draft.replace(/^\p{White_Space}+/u, "")[0] === "!") differ.push(`U+${cp.toString(16).toUpperCase().padStart(4, "0")} ${where}: not read as a shell line`);
        continue;
      }
      const h = hostShell(draft), c = clientShell(draft);
      if (h !== c) differ.push(`U+${cp.toString(16).toUpperCase().padStart(4, "0")} ${where}: host ${h ?? "takes it"}, shellProblem ${c ?? "takes it"}`);
    }
  }
  if (differ.length) fail("shellProblem and slash::shell_line disagree:\n       " + differ.join("\n       "));
  else ok("shellProblem refuses what slash::shell_line refuses, for every code point, with the same reason");
  for (const [draft, what] of [[`!${"x".repeat(S.SHELL_LINE_MAX - 1)}`, "at the bound"], [`!${"x".repeat(S.SHELL_LINE_MAX)}`, "one byte past it"], [`!  ${"é".repeat(255)} `, "two-byte characters, trimmed"], [`!${"é".repeat(256)}`, "two-byte characters past it"], ["!", "nothing after the !"], ["!   ", "only spaces after it"]]) {
    check(`the bound: ${what}`, clientShell(draft), hostShell(draft));
  }
}
check("a draft is a shell line only when `!` leads it", ["!ls", "  !ls", "ls !x", "/x", "#x"].map((d) => S.shellDraft(d)?.command ?? null), ["ls", "ls", null, null, null]);
check("`/ @ ! #` are the shell's text after the `!`", ["!/clear", "!# note", "!!echo x", "!ls @"].map((d) => S.shellProblem("claude", "Claude", d)), [null, null, null, null]);
// The host runs a shell line for Claude alone, and names any other harness.
const agentsShell = body(agents, "fn shell_line_for(") ?? "";
check("the host's harness rule is Claude's id", agentsShell.includes("if lane.harness != provider::CLAUDE.id {"), true);
check("SHELL_HARNESS is Claude's id", S.SHELL_HARNESS, "claude");
for (const [h, label] of [["codex", "Codex"], ["pi", "pi"], ["kimi", "Kimi"]]) {
  check(`${label}: refused before the host, by name`, S.shellProblem(h, label, "!ls")?.startsWith(`${label}’s “!”`), true);
}
const SHELL_HOST = { needs: rust(agents, "ERR_SHELL_NEEDS"), harness: rust(agents, "ERR_SHELL_HARNESS"), unseen: rust(agents, "ERR_SHELL_UNSEEN") };
for (const [k, v] of Object.entries(SHELL_HOST)) if (!v) fail(`the host has no shell ${k} refusal where this check reads it`);
check("a device without admin and stream", said(SHELL_HOST.needs).line.includes("admin and stream"), true);
check("another harness: its terminal", said(`Codex's ${SHELL_HOST.harness}`), { line: `Codex's ${SHELL_HOST.harness}.`, terminal: true });
check("typed, not seen in shell mode: the terminal", said(SHELL_HOST.unseen).terminal, true);

console.log(failed ? `\nslashmenu-check: ${failed} failure(s)` : "\nslashmenu-check: all good");
process.exit(failed ? 1 : 0);
