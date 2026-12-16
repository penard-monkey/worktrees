// A workspace's chats: the pure rules (app/src/wschats.ts on desk.ts), run, and
// the one table of the two desk kinds' rows (app/src/chat.ts).
//
//   node app/scripts/wschats-check.mjs     # exits non-zero on failure
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const read = (rel) => fs.readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8");
let failed = 0;
const eq = (name, got, want) => {
  const g = JSON.stringify(got), w = JSON.stringify(want);
  if (g === w) return;
  failed++;
  console.log(`not ok — ${name}\n     got: ${g}\n    want: ${w}`);
};
const strip = (s) => s.replace(/^import .*$/gm, "");
const js = (await transformWithEsbuild(strip(read("../src/desk.ts")) + strip(read("../src/wschats.ts")), "x.ts", { loader: "ts", format: "esm" })).code;
const W = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

const iso = (min) => new Date(Date.UTC(2026, 10, 24, 12, 0) - min * 60_000).toISOString();
const chat = (id, over = {}) => ({ id, harness: "claude", session_id: "s", title: `Chat ${id}`, started: iso(1000), last_activity: iso(10), note: "", session: `s~${id}`, state: "ended", note_exists: false, ...over });
const ev = (over = {}) => ({ live: [], busy: [], waiting: [], chat_of: {}, fold: {}, ...over });

// ── Tidy…: when it can start, said before the press (core's `may_tidy_at`) ──
{
  const quiet = W.chatRows([chat("a"), chat("t", { tidy: true })], ev());
  eq("nothing folds and no tidy chat runs: it starts", W.tidyBar(quiet, ev()), { why: null, open: null });
  const folding = ev({ live: ["s~a"], fold: { "s~a": { state: "folding" } } });
  eq("a fold runs: it waits, and says so", W.tidyBar(W.chatRows([chat("a")], folding), folding).why, "A chat is folding into this memory. Tidy… once it is done.");
  const checking = ev({ live: ["s~a"], fold: { "s~a": { state: "checking" } } });
  eq("a fold being looked at is one that runs", W.tidyBar(W.chatRows([chat("a")], checking), checking).why !== null, true);
  const failed = ev({ fold: { "s~a": { state: "failed" } } });
  eq("a fold that failed holds nothing", W.tidyBar(W.chatRows([chat("a")], failed), failed), { why: null, open: null });
  const live = ev({ live: ["s~t", "s~a"] });
  eq("a tidy chat runs: open that one", W.tidyBar(W.chatRows([chat("a"), chat("t", { tidy: true })], live), live), { why: "A tidy chat is running.", open: "t" });
  const plain = ev({ live: ["s~a"] });
  eq("a plain chat that runs is no bar", W.tidyBar(W.chatRows([chat("a"), chat("t", { tidy: true })], plain), plain), { why: null, open: null });
  eq("the words say what it does, and that it can be undone", [/topic files/.test(W.TIDY_WHAT), /delete nothing/.test(W.TIDY_WHAT), /History, where you can undo it/.test(W.TIDY_WHAT), /^Tidy/.test(W.TIDY_WHAT)], [true, true, true, true]);
}

// ── the order, and what the nav keeps ──
const chats = [
  chat("idle", { last_activity: iso(1) }), chat("busy", { last_activity: iso(500) }), chat("wait", { last_activity: iso(900) }),
  chat("fold", { last_activity: iso(2) }), chat("bad", { last_activity: iso(3) }),
  chat("c1", { last_activity: iso(100) }), chat("c2", { last_activity: iso(50) }), chat("c3", { last_activity: iso(200) }), chat("c4", { last_activity: iso(5) }),
];
const now = ev({ live: ["s~idle", "s~busy", "s~wait", "s~fold"], busy: ["s~busy"], waiting: ["s~wait"], fold: { "s~fold": { state: "folding" }, "s~bad": { state: "failed" } } });
const rows = W.chatRows(chats, now);
eq("waiting, then a failed fold, working, folding, open, closed (the newest first)", rows.map((r) => r.chat.id), ["wait", "bad", "busy", "fold", "idle", "c4", "c2", "c1", "c3"]);
eq("their states", rows.slice(0, 6).map((r) => r.state), ["waiting", "fold-failed", "busy", "folding", "running", "ended"]);
eq("the nav: all live, three closed, and a way to the rest", [W.navRows(rows).rows.map((r) => r.chat.id), W.navRows(rows).rest], [["wait", "bad", "busy", "fold", "idle", "c4", "c2", "c1"], true]);
eq("three closed are all of them", W.navRows(W.chatRows(chats.slice(5, 8), ev())).rest, false);
eq("a filter is every title that matches, closed or not", W.navRows(rows, "chat c").rows.map((r) => r.chat.id), ["c4", "c2", "c1", "c3"]);
eq("a fold that waits on the person is waiting", W.rowOf(chat("x"), ev({ live: ["s~x"], fold: { "s~x": { state: "waiting" } } }), null).state, "waiting");
eq("an unknown fold word changes nothing", W.rowOf(chat("x"), ev({ live: ["s~x"], fold: { "s~x": { state: "compacting" } } }), null).state, "running");
eq("the push wins over the list", W.rowOf(chat("x", { state: "busy" }), ev(), null).state, "ended");
eq("before any push the list is it", W.rowOf(chat("x", { state: "busy" }), null, null).state, "busy");
eq("…except for what this window just did", [W.rowOf(chat("x"), ev(), { conv: "x", live: true }).state, W.rowOf(chat("x"), ev({ live: ["s~x"] }), { conv: "x", live: false }).state], ["running", "ended"]);

// ── words ──
const r = (state, fold) => ({ chat: chat("x", fold ? { fold } : {}), state, live: state !== "ended" });
eq("the age gains a word when it needs somebody", ["waiting", "fold-failed", "folding", "busy", "ended"].map((s) => W.ageWords(r(s), "12m").text), ["waiting 12m", "fold failed", "folding…", "12m", "12m"]);
eq("…and reads strong then", ["waiting", "busy"].map((s) => W.ageWords(r(s), "1m").strong), [true, false]);
eq("closed, by its fold", [undefined, { state: "done", commit: "a", reverted: false }, { state: "done", reverted: false }, { state: "done", commit: "a", reverted: true }, { state: "failed", reverted: false }, { state: "???", reverted: false }].map((f) => W.stateWords(r("ended", f))),
  ["closed, not folded", "closed · folded into memory", "closed · no memory changes", "closed · its fold was undone", "closed, not folded", "closed, not folded"]);
const p = (reads, why) => ({ root: "/r", name: "r", registered: true, private: false, reads, ...(why ? { why } : {}) });
eq("what it reads", [W.readsWords([p("yes"), p("yes"), p("no", "private")]), W.readsWords([])], ["reads 2 of 3", "reads no project"]);
eq("the first line", [W.introWords([p("yes"), p("no")]), W.introWords([p("yes")]), W.introWords([])], [
  "It reads the memory index first, and it can read 1 of 2 projects. It is told not to write in a project. Claude's file tools are blocked there; programs it runs are not.",
  "It reads the memory index first, and it can read its project. It is told not to write in a project. Claude's file tools are blocked there; programs it runs are not.",
  "It reads the memory index first, and the workspace has no projects to read. It is told not to write in a project. Claude's file tools are blocked there; programs it runs are not."]);
eq("a read the engine does not call `yes` is not one", W.readsCount([p("partly")]).read, 0);

// ── the fold ──
const fc = (fold, fold_now) => chat("x", { ...(fold ? { fold } : {}), ...(fold_now !== undefined ? { fold_now } : {}) });
const evFold = ev({ live: ["s~x"], fold: { "s~x": { state: "folding" } } });
eq("the list's live word is drawn from first, the push's when it has none", [W.foldOf(fc(null, { state: "waiting", why: null }), evFold)?.state, W.foldOf(fc(null, null), evFold), W.foldOf(fc(), evFold)?.state], ["waiting", null, "folding"]);
eq("what runs", ["folding", "waiting", "checking", "failed"].map((s) => W.foldRuns({ state: s, why: null })).concat(W.foldRuns(null)), [true, true, true, false, false]);
eq("a checking one is said so", [W.rowOf(fc(null, { state: "checking", why: null }), ev({ live: ["s~x"] }), null).state, W.ageWords(r("checking"), "1m").text], ["checking", "checking…"]);
const end = (fold, gone = false) => { const e = W.endedLine(fc(fold), gone); return [e.text, e.foldNow, e.resume]; };
eq("an ended chat's line, Fold now and Resume", [end(null), end({ state: "done", commit: "a", reverted: false }), end({ state: "done", reverted: false }), end({ state: "done", commit: "a", reverted: true }), end({ state: "none", reverted: false }), end({ state: "failed", reverted: false }), end({ state: "done", commit: "a", reverted: false }, true)], [
  ["Closed, not folded.", true, true], ["Closed and folded into memory.", false, true], ["Closed. No memory changes.", false, true], ["Closed. Its fold was undone.", true, true],
  ["Closed, not folded.", true, true], ["Closed, not folded.", true, true], ["Closed. Its transcript is gone.", false, false]]);
eq("a failed fold is the engine's words, and no more", [W.failedWords({ state: "failed", why: "it wrote no note in five minutes. Memory is unchanged." }), W.failedWords({ state: "failed", why: "its Claude exited" })], ["The fold did not finish: it wrote no note in five minutes. Memory is unchanged.", "The fold did not finish: its Claude exited."]);
eq("a transcript that is gone, in the engine's words", [W.transcriptGone("this conversation's transcript is no longer on disk"), W.transcriptGone("this conversation has written no transcript yet"), W.transcriptGone(undefined)], [true, false, false]);

// ── its acts: the header and a row's right-click menu read one list ──
{
  const acts = (state, fold, running = false, gone = false, other = null) => W.chatActs(r(state, fold), running, gone, other).map((a) => a.why ? `${a.label} (${a.why})` : a.label);
  eq("a live chat: Close, Close without folding, Delete", acts("running"), ["Close", "Close without folding", "Delete"]);
  eq("…folding, Close is refused and says why", acts("folding", null, true), ["Close (It is folding into memory.)", "Close without folding", "Delete"]);
  eq("…another chat folding, the engine would refuse its fold", acts("busy", null, false, false, "Naming"), ["Close (“Naming” is folding. Close this one after.)", "Close without folding", "Delete"]);
  eq("an ended chat not folded: Fold now, Resume, Delete", acts("ended"), ["Fold now", "Resume", "Delete"]);
  eq("…folded: Resume, Delete", acts("ended", { state: "done", commit: "a", reverted: false }), ["Resume", "Delete"]);
  eq("…its transcript gone: both refused, with the reason", acts("ended", null, false, true), ["Fold now (Its transcript is gone.)", "Resume (Its transcript is gone.)", "Delete"]);
  eq("…another chat folding", acts("ended", null, false, false, "Naming"), ["Fold now (“Naming” is folding. Close this one after.)", "Resume (A chat of this workspace is folding. Resume it after.)", "Delete"]);
}

// ── its name ──
eq("the engine's own names", ["Chat 3", "Chat three", "Chat 3b", "Release order"].map(W.isDefaultTitle), [true, false, false, false]);
eq("from the first line, whole", W.titleFrom("\n  Which   ships first?\nand why"), "Which ships first?");
eq("cut at a word", W.titleFrom("What order should we ship the Jellyfin role and the config repository in, please?"), "What order should we ship the Jellyfin…");
eq("forty characters is whole", W.titleFrom("x".repeat(40)).length, 40);
const OPENER = "Read /Users/d/.local/share/worktrees/workspaces/01M/chats/c1/fold.md and do what it says. This is fold 01JDWSFOLD0000000000000001.";
eq("a turn the engine sent is a quiet line, whatever its words", [{ user: OPENER, engine: "fold" }, { user: "Anything", engine: "start" }, { user: OPENER }, { user: "Hello" }].map(W.quietLine), ["The chat was asked to fold into memory.", "The chat was started.", null, null]);
eq("the folder-trust question", [W.asksTrust(["Accessing workspace:", "/x/workspaces/01M", "Yes, I trust this folder"]), W.asksTrust(["Edit file", "memory/MEMORY.md"]), W.asksTrust(undefined)], [true, false, false]);
eq("a blank message names nothing", W.titleFrom(" \n "), null);
const t = (user, notice) => ({ user, ...(notice ? { notice } : {}) });
eq("the person's first: not the engine's, not Claude's notice, not a turn of its own", W.firstMessage([t(null), { user: "Read chats/c1/start.md and begin.", engine: "start" }, t("x", { kind: "task" }), { user: OPENER, engine: "fold" }, t("Hello"), t("Later")]), "Hello");
eq("the same words from a person are theirs", W.firstMessage([{ user: OPENER, engine: "fold" }, t(OPENER)]), OPENER);
eq("nothing said yet", W.firstMessage([{ user: "Read chats/c1/start.md and begin.", engine: "start" }]), null);

// ── the desk rows: two kinds, the same acts, and no place's row in either ──
const chatTs = read("../src/chat.ts");
const table = chatTs.slice(chatTs.indexOf("const DESK_ROWS = {"), chatTs.indexOf("} as const;", chatTs.indexOf("const DESK_ROWS = {")));
const kind = (k) => [...(table.match(new RegExp(`${k}: \\{([\\s\\S]*?)\\}`))?.[1] ?? "").matchAll(/(\w+): "(\w+)"/g)].map((m) => [m[1], m[2]]);
eq("both kinds name the same acts", kind("idea").map((x) => x[0]), kind("ws").map((x) => x[0]));
eq("…each on its own rows", [kind("idea").every(([a, row]) => row === `idea_${a}`), kind("ws").every(([a, row]) => row === `workspace_${a}`), kind("ws").length], [true, true, 10]);
const dispatch = read("../../crates/worktrees-cli/src/serve/dispatch.rs");
for (const [target, object] of [["ws", "workspace_chat"], ["idea", "idea_conv"]]) {
  for (const [, row] of kind(target)) eq(`${row} is a console-only row on its conversation`, new RegExp(`^\\s+${row}: HostConsole \\[console, ${object}\\(conv, id\\)\\]`, "m").test(dispatch), true);
}
eq("no other idea_* or workspace_* chat row is invoked from chat.ts", (chatTs.replace(table, "").match(/"(idea|workspace)_[a-z_]+"/g) ?? []), []);
for (const name of ["loadCommands", "sendCommand"]) {
  const body = chatTs.split(`export async function ${name}(`)[1]?.split("\n}")[0] ?? "";
  eq(`${name} skips desk chats`, /if \(isDesk\(t\)\) return/.test(body), true);
}

// ── its rules ──
eq("the intro's limits are the engine's words", W.introWords([], "The rules are set when the chat starts."), "It reads the memory index first, and the workspace has no projects to read. It is told not to write in a project. The rules are set when the chat starts.");
const chg = (kind, change, name = "valleos", path = "/w/valleos") => W.accessWords({ kind, name, path, change });
eq("what changed since it started", ["private", "removed", "unregistered", "unreadable", "readable", "added"].map((c) => chg("project", c)), ["valleos is private now", "valleos was taken out of the workspace", "valleos is not registered any more", "valleos cannot be read any more", "valleos can be read now", "valleos was added"]);
eq("…a document, the rules, and what this build does not know", [...["unlinked", "gone", "moved", "linked"].map((c) => chg("document", c, "Plan")), chg("rules", "other", "", ""), chg("project", "frozen"), chg("project", "added", "")], ["“Plan” is not linked any more", "“Plan” is gone", "“Plan” was moved", "“Plan” was linked", "its other rules changed", "valleos: frozen", "valleos was added"]);
{
  const c = { id: "C", session: "s", title: "t", started: "", last_activity: "", state: "running", note: "n", note_exists: true, fold_now: null };
  const done = { state: "done", commit: "abc", reverted: false };
  eq("a fold that landed and is ending its session is drawn as landed", [W.rowOf({ ...c, fold: { ...done, closing: true } }, null, null), W.rowOf({ ...c, fold: done }, null, null), W.rowOf({ ...c, fold: { ...done, closing: true }, fold_now: { state: "folding", why: null } }, null, null)].map((r) => [r.state, r.live]), [["ended", false], ["running", true], ["folding", true]]);
}

// ── the model in the header ──
{
  const c = chat("m", { session: "s~m" });
  eq("a live chat names the push's model", W.modelOf(c, ev({ live: ["s~m"], model: { "s~m": "Opus 5.5" } }), true), "Opus 5.5");
  eq("…an ended one names none, nor does a push without one, nor an older engine's", [W.modelOf(c, ev({ model: { "s~m": "Opus 5.5" } }), false), W.modelOf(c, ev({ live: ["s~m"], model: {} }), true), W.modelOf(c, ev({ live: ["s~m"] }), true), W.modelOf(c, null, true)], [null, null, null, null]);
}

// ── what needs a person, told when the window is away (notify.ts decides once) ──
{
  const of = { "s~a": { workspace: "W1", chat: "a" }, "s~b": { workspace: "W1", chat: "b" }, "s~c": { workspace: "W2", chat: "c" } };
  const e = ev({ live: ["s~a", "s~b", "s~c"], busy: ["s~b"], waiting: ["s~a", "s~c"], chat_of: of,
    fold: { "s~c": { workspace: "W2", chat: "c", state: "waiting", why: null }, "s~d": { workspace: "W2", chat: "d", state: "failed", why: "no note in five minutes" }, "s~b": { workspace: "W1", chat: "b", state: "folding", why: null } } });
  eq("every waiting chat, a fold on a prompt, and a failed fold; a busy or folding one is no news", W.needsYouKeys(e), ["failed|s~d", "waiting|s~a", "waiting|s~c"]);
  eq("a fold that says waiting before the session set does is waiting", W.needsYouKeys(ev({ fold: { "s~x": { workspace: "W", chat: "x", state: "waiting", why: null } } })), ["waiting|s~x"]);
  eq("nothing waits: nothing", [W.needsYouKeys(ev({ live: ["s~a"], busy: ["s~a"] })), W.needsYouKeys(null)], [[], []]);
  const names = (ws, conv) => ({ ws: ws === "W1" ? "Jellyfin" : ws === "W2" ? "Homelab" : null, chat: conv === "a" ? "Who can see what" : conv === "c" ? "Release order" : conv === "d" ? "Storage" : null });
  eq("a waiting chat, in its words", W.needsYouWords("waiting|s~a", e, names), { title: "A workspace chat is waiting for you", body: "“Who can see what” in Jellyfin stopped on a question." });
  eq("a fold on a prompt says it is the fold", W.needsYouWords("waiting|s~c", e, names), { title: "A workspace chat is waiting for you", body: "The fold of “Release order” in Homelab stopped on a question." });
  eq("a failed fold, in the engine's words", W.needsYouWords("failed|s~d", e, names), { title: "A fold did not finish", body: "“Storage” in Homelab: no note in five minutes." });
  eq("a chat this window has not read yet is still told", W.needsYouWords("waiting|s~z", ev({ waiting: ["s~z"], chat_of: { "s~z": { workspace: "W9", chat: "z" } } }), names), { title: "A workspace chat is waiting for you", body: "A chat of a workspace stopped on a question." });
}

// ── a lane's report waiting in a live chat's inbox (workspace-chat-powers §10) ──
{
  const live = ev({ live: ["s~a"], unread: { "s~a": 2, "s~b": 1 } });
  const rows = W.chatRows([chat("a"), chat("b")], live);
  eq("a live chat carries its unread count; an ended one shows none", rows.map((r) => [r.chat.id, r.unread]), [["a", 2], ["b", 0]]);
  eq("an older engine's push has none", W.chatRows([chat("a")], ev({ live: ["s~a"] }))[0].unread, 0);
  eq("the mark's words", W.unreadWords(1), "1 message from workers, not read yet. The chat reads them when it checks its messages.");
}

// ── a chat with no worktrees MCP server says so ──
{
  const words = (state, bin) => { const w = W.mcpWords({ state, worktrees_bin: bin }); return w === null ? null : w.split(":")[0]; };
  eq("with a CLI to point at, every chat has its own server: nothing said, whatever Claude's config holds", ["absent", "stale", "foreign", "read-only", "installed", "cli-missing"].map((s) => words(s, "/u/bin/worktrees")), [null, null, null, null, null, null]);
  eq("no CLI: said, unless the user's own server still runs", ["cli-missing", "stale", "foreign", "absent", "read-only", "installed", "renamed", "elsewhere", "not-applicable"].map((s) => words(s, null)), ["No Riverpup tools", "No Riverpup tools", "No Riverpup tools", "No Riverpup tools", "Read-only Riverpup tools", null, null, null, null]);
  eq("no status yet: nothing", [W.mcpWords(null), W.mcpWords(undefined)], [null, null]);
  eq("the words name the fix", /Settings → Updates/.test(W.mcpWords({ state: "cli-missing", worktrees_bin: null })) && /resume/.test(W.mcpWords({ state: "cli-missing", worktrees_bin: null })), true);
}

// ── a dragged chat row's reference (workspace-chat-powers §3) ──
{
  const ws = "01JC90A1000000000000000000", conv = "01JC90A1000000000000000001";
  const r = W.chatReference(ws, conv, "Release order");
  eq("it carries the chat's bus address and how to read it", [r.includes(`workspace:${ws}/${conv}`), /place_status/.test(r), /read_chat/.test(r), /“Release order”/.test(r)], [true, true, true, true]);
  eq("a title cannot close the reference or break the line", W.chatReference(ws, conv, "a]b\nc[d"), `[workspace chat “a b c d” · workspace:${ws}/${conv} · its state: place_status; what it said: read_chat; message it: report]`);
  eq("no title: still named", /“a workspace chat”/.test(W.chatReference(ws, conv, "  ")), true);
}

// ── which harness a chat starts on (workspace-chat-provider.md) ──
{
  const core = read("../../crates/worktrees-core/src/workspacechats.rs");
  const fn = core.slice(core.indexOf("pub fn harness_refusal"), core.indexOf("pub fn pick("));
  const words = Object.fromEntries([...fn.matchAll(/"(\w+)" => Some\("([^"]+)"\)/g)].map((m) => [m[1], m[2]]));
  eq("core refuses codex, kimi and pi in words", Object.keys(words), ["codex", "kimi", "pi"]);
  const mock = read("../src/mock/install.ts");
  const table = mock.slice(mock.indexOf("const MOCK_CHAT_REFUSAL"), mock.indexOf("};", mock.indexOf("const MOCK_CHAT_REFUSAL")));
  for (const [h, w] of Object.entries(words)) eq(`the mock says core's words for ${h}`, table.includes(`${h}: "${w}"`), true);
  eq("the last pick, while its harness can start", W.pickFor({ harness: "claude", model: "opus" }, [{ id: "claude", label: "Claude" }]), { harness: "claude", model: "opus" });
  eq("…a pick whose harness is refused now falls back to Claude's default", W.pickFor({ harness: "codex", model: "x" }, [{ id: "codex", label: "Codex", why: "no" }]), { harness: "claude", model: "" });
  eq("…none: Claude's default", [W.pickFor(undefined, undefined), W.pickFor({ harness: "codex", model: "" }, undefined)], [W.DEFAULT_PICK, W.DEFAULT_PICK]);
  const c = chat("m", { session: "s~m", model: "claude-sonnet-5-5" });
  eq("the header names the started model until it replies, then the reply's", [W.modelWords(c, ev({ live: ["s~m"] }), true), W.modelWords(c, ev({ live: ["s~m"], model: { "s~m": "Opus 5.5" } }), true), W.modelWords(chat("n"), null, false)], ["claude-sonnet-5-5", "Opus 5.5", null]);
}

if (failed) { console.log(`\nwschats-check: ${failed} failed`); process.exit(1); }
console.log("wschats-check: all ok");
