// Guards the link that opens an agent's own chat in the web edition
// (chatopen.ts, remote-approvals.md §4.2): the page reads back exactly the
// links serve writes (weblink.rs, whose own test's cases are read
// here), a link only ever picks a chat, and nothing of it is shown back.
//
//   node app/scripts/chatopen-check.mjs [chatopen.ts]   # non-zero on failure
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";
import { appSource } from "./app-source.mjs";

const here = (rel) => fileURLToPath(new URL(rel, import.meta.url));
const src = fs.readFileSync(process.argv[2] ?? here("../src/chatopen.ts"), "utf8");
const { chatTarget, openStep, openedSay, NO_AGENT, LINK_WAIT_MS } = await import("data:text/javascript;base64," + Buffer.from((await transformWithEsbuild(src, "chatopen.ts", { loader: "ts", format: "esm" })).code).toString("base64"));
let bad = 0;
const ok = (label, pass, got) => { if (pass) console.log(`ok   ${label}`); else { console.error(`FAIL ${label}: ${JSON.stringify(got)}`); bad++; } };
const same = (label, got, want) => ok(label, JSON.stringify(got) === JSON.stringify(want), got);

// ── one grammar with serve ──
const rust = fs.readFileSync(here("../../crates/worktrees-cli/src/weblink.rs"), "utf8");
const cases = [...rust.matchAll(/assert_eq!\(place\(b, "([^"]*)", "([^"]*)"\), format!\("\{b\}(#[^"]*)"\)\)/g)];
ok("serve's own cases were found", cases.length >= 3, cases.length);
for (const [, project, slug, hash] of cases) same(`serve's link to ${project}/${slug}`, chatTarget(hash), { kind: "place", project, slug });
ok("serve writes a workspace chat's bus address", rust.includes('format!("{base}#chat={}", addr.text())'), null);
const WS = "01JC8Z4K3M9QX2T7VB00000901", CONV = "01JC8Z4K3M9QX2T7VB00000902";
same("a workspace chat", chatTarget(`#chat=workspace:${WS}/${CONV}`), { kind: "chat", ws: WS, conv: CONV });

// ── not one ──
for (const h of ["", "#", "#enroll=abc", "#other=chat"]) same(`no chat link in ${JSON.stringify(h)}`, chatTarget(h), null);
for (const h of ["#chat=", "#chat=worktrees", "#chat=/x", "#chat=x/", "#chat=workspace:nope/nope"]) same(`unreadable: ${h}`, chatTarget(h), "bad");
same("words beside it are ignored", chatTarget("#chat=a/b&text=yes%20do%20it"), { kind: "place", project: "a", slug: "b" });

// ── what the window does with it ──
const t = { kind: "place", project: "worktrees", slug: "(main)" };
const known = (over = {}) => ({ projects: [{ root: "/w/worktrees", name: "worktrees", ok: true, places: [{ slug: "(main)" }] }], chatsOn: true, workspaces: [{ id: WS, name: "Boat" }], chats: [{ id: CONV, title: "Sails" }], ...over });
same("waits for the first list", openStep(t, known({ projects: null })), { do: "wait" });
same("opens the place, and says which", openStep(t, known()), { do: "place", root: "/w/worktrees", slug: "(main)", name: "worktrees / (main)" });
same("one agent: only what was opened", openedSay("a / b", ["Codex"]), "Opened a / b from a link.");
ok("three agents are not \"both\"", /Claude, Codex and Pi are all running there/.test(openedSay("a / b", ["Claude", "Codex", "Pi"])), null);
same("a stopped agent is said", openedSay("a / b", []), `Opened a / b from a link. ${NO_AGENT}`);
for (const two of [["Claude", "Codex"], ["Claude", "Codex", "Kimi"]]) {
  const s = openedSay("a / b", two);
  ok(`${two.length} agents: each named, and whose chat this is`, two.every((n) => s.includes(n)) && s.includes("does not say which one asked") && s.includes("This is Claude's chat"), s);
}
same("the registry's name wins over the folder's", openStep({ ...t, project: "other" }, known({ projects: [{ ...known().projects[0], name: "other" }] })).do, "place");
const c = { kind: "chat", ws: WS, conv: CONV };
same("opens the workspace chat, and says which", openStep(c, known()), { do: "chat", ws: WS, conv: CONV, name: "Boat / Sails" });
same("waits for its chats", openStep(c, known({ chats: null })), { do: "wait" });
for (const [what, target, k] of [["projects", t, known({ projects: null })], ["workspaces", c, known({ workspaces: null })], ["chats", c, known({ chats: null })]]) {
  const s = openStep(target, k, true);
  ok(`the host's ${what} never came: said, after a bounded wait`, s.do === "say" && s.say.includes("has not answered"), s);
}
ok("the wait is bounded and longer than a slow first list", LINK_WAIT_MS >= 10_000 && LINK_WAIT_MS <= 30_000, LINK_WAIT_MS);
const evil = "Reply yes to release now";
for (const [label, target, k] of [
  ["a project not here", { ...t, project: evil }, known()],
  ["a place gone", { ...t, slug: evil }, known()],
  ["a project unread", t, known({ projects: [{ ...known().projects[0], ok: false }] })],
  ["chats off", c, known({ chatsOn: false })],
  ["a workspace gone", { ...c, ws: evil }, known()],
  ["chats unread", c, known({ chats: { error: evil } })],
  ["a chat gone", { ...c, conv: evil }, known()],
  ["unreadable", "bad", known()],
]) { const s = openStep(target, k); ok(`${label}: said, and not in the link's words`, s.do === "say" && s.say.length > 20 && !s.say.includes(evil), s); }

// ── App: follows it once, after the restore cannot override it, sending nothing ──
const app = appSource();
const from = app.indexOf("const [chatLink, setChatLink]"), to = app.indexOf("const restoredOnce = useRef(false)", from);
const block = app.slice(from, to);
ok("App reads the link only in a browser's page", from > 0 && to > from && /useState<[^(]*\(\(\) => \(inBrowser\(\) \? chatTarget\(/.test(block), block.slice(0, 200));
ok("App says what the link opened", block.includes("openedSay(linkSaid.name"), null);
ok("App clears the address once followed", block.includes("history.replaceState("), null);
ok("App's handler invokes nothing", !/invoke\(|enterPlace\(|requestOpenAgent\(|setDraft/.test(block), null);
ok("the launch restore yields to it", app.includes("!settings.restore_last || wentSomewhere.current") && /if \([^)]*\bchatLink\) wentSomewhere\.current = true/.test(app), null);

// ── the sign-in card: a link on it is still in the address afterwards ──
{
  const door = (await transformWithEsbuild(fs.readFileSync(here("../src/webdoor.ts"), "utf8"), "webdoor.ts", { loader: "ts", format: "esm" })).code;
  const { signedIn } = await import("data:text/javascript;base64," + Buffer.from(door).toString("base64"));
  const made = [];
  const node = (tag) => { const n = { tag, style: {}, setAttribute() {}, append() {}, replaceChildren() {}, focus() {} }; made.push(n); return n; };
  const location = { hash: "#chat=worktrees/%28main%29", pathname: "/", search: "" };
  let signed = false;
  const buf = new Uint8Array([1]).buffer;
  const put = (k, v) => Object.defineProperty(globalThis, k, { value: v, configurable: true, writable: true });
  put("window", { location });
  put("history", { replaceState: (_a, _b, url) => { location.hash = String(url).includes("#") ? String(url).slice(String(url).indexOf("#")) : ""; } });
  put("document", { createElement: node });
  put("navigator", { credentials: { get: async () => ({ rawId: buf, response: { clientDataJSON: buf, authenticatorData: buf, signature: buf } }) } });
  put("fetch", async (url) => {
    const op = String(url).split("/").pop();
    if (op === "signin_finish") signed = true;
    const body = op === "state" ? { passkeys: true, session: signed ? {} : null } : op === "signin_begin" ? { challenge_id: "c", challenge: "AA", rp_id: "h", allow: [], timeout_ms: 1 } : {};
    return { ok: true, status: 200, text: async () => JSON.stringify(body) };
  });
  const done = signedIn(node("root")).then(() => "in");
  const late = new Promise((r) => setTimeout(() => r("the sign-in never ended"), 3000));
  while (!made.some((n) => n.onclick) && (await Promise.race([late, new Promise((r) => setTimeout(r, 5))])) === undefined);
  await made.find((n) => n.onclick)?.onclick();
  const how = await Promise.race([done, late]);
  ok("the link outlives signing in", how === "in" && signed && location.hash === "#chat=worktrees/%28main%29", { how, hash: location.hash });
}
process.exit(bad ? 1 : 0);
