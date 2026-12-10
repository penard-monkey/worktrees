// "Where you left off": the wiring leftoff-check.mjs (the pure controller)
// cannot see. Two halves:
//
//   1. LeftOffPanel.tsx RUN, bundled with `./ipc` replaced by a recorder and
//      `react` by a small hook runtime (effects run, no DOM): Home asks nothing
//      with the switch off and keeps the resume list until the digest has rows
//      (pending, error, old host, empty); the return hook asks nothing while
//      off, retries a failed return once and settles it; the open panel puts
//      its shrink on the Escape stack.
//   2. App.tsx READ: the one gate (`leftOffBeta` and host-only), the hook's
//      `settingsReady && leftOffOn`, the shown callback's markShown + save, the
//      panel and rail icon under the gate, Home's section under it, and
//      `fetchDigest` as the app's only `digest` call.
//
// Run from the repo root, as CI does:
//   node app/scripts/leftoff-wiring-check.mjs     exits non-zero on failure
// LEFTOFF_APP_SRC / LEFTOFF_PANEL_SRC point it at a mutated copy.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { appSource } from "./app-source.mjs";

const require = createRequire(import.meta.url);
const esbuild = createRequire(require.resolve("vite"))("esbuild");
const APP = new URL("../", import.meta.url).pathname;
const PANEL = process.env.LEFTOFF_PANEL_SRC ?? path.join(APP, "src/LeftOffPanel.tsx");

let failed = 0;
const check = (cond, msg) => { if (!cond) failed++; console.log(`${cond ? "ok" : "not ok"} — ${msg}`); };

// ── 1. the module, run ───────────────────────────────────────────────────────
// A hook runtime just big enough for these components: one component at a
// time, hooks by call order, effects run after the render when deps change.
const RUNTIME = `
  let cur = null;
  const same = (a, b) => a && b && a.length === b.length && a.every((v, i) => Object.is(v, b[i]));
  export function host() { return { hooks: [], i: 0, pending: [], cleanups: [] }; }
  export function render(h, fn, props) {
    cur = h; h.i = 0; h.pending = [];
    const out = fn(props);
    cur = null;
    for (const [slot, effect] of h.pending) { h.cleanups[slot]?.(); const c = effect(); h.cleanups[slot] = typeof c === "function" ? c : undefined; }
    return out;
  }
  export function unmount(h) { for (const c of h.cleanups) c?.(); h.cleanups = []; }
  export function useState(init) {
    const h = cur, slot = h.i++;
    if (!(slot in h.hooks)) h.hooks[slot] = typeof init === "function" ? init() : init;
    return [h.hooks[slot], (v) => { h.hooks[slot] = typeof v === "function" ? v(h.hooks[slot]) : v; }];
  }
  export function useRef(init) { const h = cur, slot = h.i++; if (!(slot in h.hooks)) h.hooks[slot] = { current: init }; return h.hooks[slot]; }
  function effect(fn, deps) { const h = cur, slot = h.i++; const prev = h.hooks[slot]; if (!deps || !same(prev, deps)) { h.hooks[slot] = deps; h.pending.push([slot, fn]); } }
  export const useEffect = effect;
  export const useLayoutEffect = () => { cur.i++; };
  export const Fragment = "Fragment";
  export function jsx(type, props) { return { type, props }; }
  export const jsxs = jsx;
  export function createElement(type, props, ...children) { return { type, props: { ...props, children } }; }
`;
let M = null;
try {
  const out = await esbuild.build({
    stdin: {
      contents: `export * from ${JSON.stringify(PANEL)}; export { host, render, unmount } from "react";`,
      resolveDir: path.join(APP, "src"), loader: "ts",
    },
    plugins: [{
      name: "stubs", setup(b) {
        b.onResolve({ filter: /^(react|react\/jsx-runtime|react\/jsx-dev-runtime)$/ }, () => ({ path: "react", namespace: "stub" }));
        b.onResolve({ filter: /^\.\/(ipc|useEscape|icons)$/ }, (a) => ({ path: a.path.slice(2), namespace: "stub" }));
        b.onResolve({ filter: /^\.\/leftoff$/ }, () => ({ path: path.join(APP, "src/leftoff.ts") }));
        b.onLoad({ filter: /.*/, namespace: "stub" }, (a) => ({
          loader: "js",
          contents: a.path === "react" ? RUNTIME
            : a.path === "ipc" ? "export const invoke = (...a) => globalThis.__invoke(...a);"
            : a.path === "useEscape" ? "export const useEscape = (fn, active = true) => { if (active) globalThis.__escape.push(fn); };"
            : "export const X = () => null; export const ListChecks = () => null;",
        }));
      },
    }],
    bundle: true, write: false, format: "cjs", platform: "node", jsx: "automatic", logLevel: "silent",
  });
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "leftoff-wiring-check-"));
  fs.writeFileSync(path.join(dir, "bundle.cjs"), out.outputFiles[0].text);
  M = require(path.join(dir, "bundle.cjs"));
  fs.rmSync(dir, { recursive: true, force: true });
} catch (e) { check(false, `LeftOffPanel.tsx bundles (${e.message.split("\n")[0]})`); }

const tick = () => new Promise((r) => setTimeout(r, 0));
const row = (i) => ({ project: "p", repo: "/r", slug: `lane-${i}`, title: `Lane ${i}`, reason: "waiting", line: "Waiting", at: 1 });
const page = (n, changed = true) => ({ generated: 2, changed, total: n, rows: Array.from({ length: n }, (_, i) => row(i)), left_out: { private: 0, unreadable: 0 } });
const RESUME = { type: "div", props: { className: "resume", children: "the resume list" } };
let calls = [];
const digests = () => calls.filter(([cmd]) => cmd === "digest");
const isResume = (out) => out?.type === "Fragment" && out.props.children === RESUME;
globalThis.window = { setTimeout: (f, ms) => setTimeout(f, ms === 15_000 ? 5 : ms), clearTimeout, addEventListener() {}, removeEventListener() {}, innerWidth: 1280, innerHeight: 900 };

if (M) {
  // Home, switch off: the resume list, and no digest.
  calls = []; globalThis.__invoke = async (cmd, args) => { calls.push([cmd, args]); return page(3); };
  let h = M.host();
  let out = M.render(h, M.LeftOffHome, { on: false, select() {}, children: RESUME }); await tick();
  out = M.render(h, M.LeftOffHome, { on: false, select() {}, children: RESUME });
  check(isResume(out) && digests().length === 0, "Home with the switch off is the resume list and asks no digest");

  // Home, switch on: the list until rows arrive, then the section.
  calls = []; h = M.host();
  out = M.render(h, M.LeftOffHome, { on: true, select() {}, children: RESUME });
  check(isResume(out) && digests().length === 1 && digests()[0][1].since === undefined, "Home keeps the resume list while the digest is pending, and asks without since");
  await tick(); out = M.render(h, M.LeftOffHome, { on: true, select() {}, children: RESUME });
  check(out?.props?.["data-testid"] === "left-off-home", "Home shows the digest section once it has rows");
  M.unmount(h);

  for (const [what, reply] of [["an error", () => { throw new Error("socket"); }], ["a host from before the row", () => { throw new Error("unknown command: digest"); }], ["an empty answer", () => page(0)]]) {
    calls = []; h = M.host(); globalThis.__invoke = async (cmd, args) => { calls.push([cmd, args]); return cmd === "digest" ? reply() : undefined; };
    M.render(h, M.LeftOffHome, { on: true, select() {}, children: RESUME }); await tick(); await tick();
    out = M.render(h, M.LeftOffHome, { on: true, select() {}, children: RESUME });
    check(isResume(out) && calls.some(([c, a]) => c === "log_event" && a.msg.startsWith("left off:")), `Home keeps the resume list on ${what}, and logs it`);
    M.unmount(h);
  }

  // The return hook.
  const hook = async (on, returned, reply) => {
    calls = []; const seen = { shown: 0, settled: 0 };
    globalThis.__invoke = async (cmd, args) => { calls.push([cmd, args]); return cmd === "digest" ? reply(digests().length) : undefined; };
    const hh = M.host();
    const props = [on, returned, () => seen.shown++, () => {}, () => seen.settled++];
    const run = () => M.render(hh, (p) => M.useLeftOff(...p), props);
    run(); for (let i = 0; i < 6; i++) { await new Promise((r) => setTimeout(r, 4)); run(); }
    M.unmount(hh);
    return seen;
  };
  let seen = await hook(false, { since: 7_000 }, () => page(3));
  check(digests().length === 0 && seen.shown === 0, "the return hook asks nothing while the switch is off");
  seen = await hook(true, { since: 7_000 }, () => page(3));
  check(digests().length === 1 && digests()[0][1].since === 7 && seen.shown === 1 && seen.settled === 1, "a return asks once with since in seconds, shows and settles");
  seen = await hook(true, { since: 7_000 }, (n) => { if (n === 1) throw new Error("socket"); return page(3); });
  check(digests().length === 2 && seen.shown === 1 && seen.settled === 1, "a failed return is asked once more, then settles");
  seen = await hook(true, { since: 7_000 }, () => { throw new Error("socket"); });
  check(digests().length === 2 && seen.shown === 0 && seen.settled === 1, "a return that fails twice is let go (settled, no third ask)");
  seen = await hook(true, { since: 7_000 }, () => page(3, false));
  // The owner, 2026-12-09: a return opens whenever it has anything to say.
  check(digests().length === 1 && seen.shown === 1 && seen.settled === 1, "an unchanged return with rows still shows");

  // The panel takes Escape only while focus is inside it (the owner, 2026-12-06):
  // with focus in a terminal or a composer, Esc is theirs, as the bubble's is.
  let shrunk = 0;
  const controller = { shrink: () => shrunk++, next() {}, more() {}, pick() {} };
  const state = { mode: "open", page: page(2), offset: 0, highlight: -1, exhausted: false, busy: false, day: "d" };
  const ph = M.host(), props = { state, controller, anchor: null, side: "left" };
  const panelRender = () => { globalThis.__escape = []; return M.render(ph, M.LeftOffPanel, props); };
  // A one-element DOM: the section holds focus while document.activeElement is `inside`.
  const inside = { id: "inside" }, outside = { id: "outside" };
  const box = { contains: (n) => n === inside };
  globalThis.document = { activeElement: outside, addEventListener() {}, removeEventListener() {} };
  let tree = panelRender();
  if (tree.props.ref) tree.props.ref.current = box;
  check(globalThis.__escape.length === 0, "the open panel leaves Escape alone while focus is outside it");
  globalThis.document.activeElement = inside;
  tree.props.onFocus?.({ currentTarget: box, target: inside }); tree = panelRender();
  globalThis.__escape.at(-1)?.();
  check(globalThis.__escape.length === 1 && shrunk === 1, "with focus inside, the panel's shrink is on the Escape stack");
  tree.props.onBlur?.({ currentTarget: box, relatedTarget: outside }); globalThis.document.activeElement = outside; tree = panelRender();
  check(globalThis.__escape.length === 0, "focus leaving the panel gives Escape back");
  // Focus lost with NO blur (WebKit, when the focused row is removed): the next
  // render must notice that the panel no longer holds it.
  globalThis.document.activeElement = inside;
  tree.props.onFocus?.({ currentTarget: box, target: inside }); tree = panelRender();
  globalThis.document.activeElement = outside; tree = panelRender(); tree = panelRender();
  check(globalThis.__escape.length === 0, "focus lost with no blur (a removed row) gives Escape back");
}

// ── 2. App.tsx, read ─────────────────────────────────────────────────────────
const app = process.env.LEFTOFF_APP_SRC ? fs.readFileSync(process.env.LEFTOFF_APP_SRC, "utf8") : appSource();
const one = (re) => (app.match(re) ?? []).length === 1;
check(one(/const leftOffOn = leftOffBeta\(settings\) && remoteHost\(\) === null;/), "leftOffOn is the beta switch, on the host's own window only");
const hookAt = app.indexOf("useLeftOff(");
const hookCall = hookAt < 0 ? "" : app.slice(hookAt, app.indexOf("selectSlug", hookAt));
check(hookCall.startsWith("useLeftOff(settingsReady && leftOffOn,"), "the hook is gated on settingsReady && leftOffOn");
check(/markShown\(returningRef\.current/.test(hookCall) && /left_off_shown_day:/.test(hookCall) && /\bsaveSettings\(next\)/.test(hookCall),
  "the shown callback marks the day shown and saves it");
check(one(/<LeftOffHome on=\{leftOffOn\} select=\{selectSlug\} open=\{openRecap\}>/), "Home's section is LeftOffHome under the gate, with selectSlug and the recap's opener");
check(one(/useVisits\(settingsReady && leftOffOn, /), "visits are reported only under the gate");
{
  const panelText = fs.readFileSync(PANEL, "utf8");
  const hook = panelText.slice(panelText.indexOf("export function useVisits"));
  check(/visits\.focused\(document\.hasFocus\(\)\)/.test(hook) && /addEventListener\('focus'/.test(hook) && /addEventListener\('blur'/.test(hook),
    "useVisits tells the scheduler about focus, so an unfocused window sends no repeats");
}
check(one(/\{leftOffOn && leftOff\.state\.mode === "open" && <LeftOffPanel /), "the panel renders only under the gate, while open");
check(one(/\{leftOffOn && leftOff\.state\.mode !== "none" && <button[^\n]*data-testid="left-off-rail"/), "the rail icon renders only under the gate");
const src = path.join(APP, "src");
const digestCalls = [];
for (const f of fs.readdirSync(src, { recursive: true })) {
  if (!/\.tsx?$/.test(f) || f.startsWith("mock")) continue;
  const text = fs.readFileSync(path.join(src, f), "utf8");
  for (const m of text.matchAll(/invoke(?:<[^>]*>)?\(\s*["']digest["']/g)) digestCalls.push(f + ":" + m.index);
}
check(digestCalls.length === 1 && digestCalls[0].startsWith("LeftOffPanel.tsx"), `fetchDigest is the app's only digest call (${digestCalls.join(", ") || "none"})`);

if (failed) { console.log(`\nleftoff-wiring-check: ${failed} failed`); process.exit(1); }
console.log("\nleftoff-wiring-check: all ok");
