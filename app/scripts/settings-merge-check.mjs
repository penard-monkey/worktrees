// Two windows on one host must not undo each other's settings.
//
//   node app/scripts/settings-merge-check.mjs     # exits non-zero on failure
//
// The Mac app and every browser load `ui-state.json` once and save it whole.
// Until 2026-12-24 a save was the window's own copy, so one open since morning
// put back every setting another had changed since. A save is now this window's
// changes merged over the file as it is, and the host refuses one made over an
// older file (`was`, ops.rs, tested in headless.rs).
//
// It loads the REAL settings.ts once per window, as data: modules of their own,
// against one fake host that keeps ops.rs's rule. Evaluated, not grepped.
import fs from "node:fs";
import { execFileSync } from "node:child_process";
import { isDeepStrictEqual } from "node:util";
import { transformWithEsbuild } from "vite";

const url = (rel) => new URL(rel, import.meta.url);
const read = (rel) => fs.readFileSync(url(rel), "utf8");
let bad = 0;
const eq = (name, got, want) => { const y = isDeepStrictEqual(got, want); if (!y) bad++; console.log(y ? `ok   ${name}` : `not ok  ${name}\n     got ${JSON.stringify(got)}\n    want ${JSON.stringify(want)}`); };

const host = { file: null, calls: [], down: false, before: null };
globalThis.__host = async (cmd, a) => {
  host.calls.push(cmd);
  if (cmd === "set_settings" && host.before) { const f = host.before; host.before = null; f(); }
  if (host.down) throw new Error("engine gone");
  if (cmd === "get_settings") return structuredClone(host.file);
  if (cmd !== "set_settings") return null;
  if (a.was && host.file && !isDeepStrictEqual(a.was, host.file)) throw "settings-changed";
  host.file = structuredClone(a.settings);
  return null;
};
// What the page's window is to settings.ts: something that gets the focus.
const heard = [];
globalThis.window = { addEventListener: (e, f) => e === "focus" && heard.push(f) };
globalThis.document = { addEventListener: () => {}, hidden: false };
let n = 0;
const load = async (settings, after, harness) => {
  const inline = (s) => s.replace(/^export /gm, "") + "\n";
  const src = inline(after) + inline(harness) + settings
    .replace(/^import \{[^}]*\} from "\.\/(afterglow|harness)";$/gm, "")
    .replace(/^import \{ invoke \}.*$/m, "const invoke = (cmd, a) => globalThis.__host(cmd, a);");
  const { code } = await transformWithEsbuild(src, "settings.ts", { loader: "ts", format: "esm" });
  return import("data:text/javascript;base64," + Buffer.from(`${code}\n// window ${n++}`).toString("base64"));
};
const mod = () => load(read("../src/settings.ts"), read("../src/afterglow.ts"), read("../src/harness.ts"));
/** A window: loads as App does, then `set` patches its own copy and saves it. */
const open = async (m = null) => {
  const S = m ?? await mod();
  const w = { s: await S.loadSettings(), S };
  w.set = async (patch, now = false) => { w.s = { ...w.s, ...patch }; (now ? S.saveSettingsNow : S.saveSettings)(w.s); await wait(); };
  return w;
};
const wait = () => new Promise((r) => setTimeout(r, 320)); // the save debounces 250 ms
const pick = (...k) => Object.fromEntries(k.map((x) => [x, host.file[x]]));

const seed = async () => { host.file = null; const w = await open(); await w.set({ theme: "nord", term_size: 13, a_newer_builds_key: { x: 1 } }); };

for (const order of ["Mac first", "phone first"]) {
  await seed();
  const mac = await open(), phone = await open();
  const acts = [() => mac.set({ theme: "gruvbox-dark" }), () => phone.set({ term_size: 17 })];
  for (const act of order === "Mac first" ? acts : acts.reverse()) await act();
  eq(`different settings from two windows both stay (${order})`, pick("theme", "term_size"), { theme: "gruvbox-dark", term_size: 17 });
}
{
  await seed();
  const mac = await open(), phone = await open();
  await phone.set({ term_size: 17 });
  await phone.set({ theme: "tokyo-day" });
  await mac.set({ restore_last: false });
  eq("a window open since morning saves late: only its own change lands", pick("theme", "term_size", "restore_last"), { theme: "tokyo-day", term_size: 17, restore_last: false });
  await mac.set({ dock_width: 444 });
  eq("…and its next save does not put its old copy back either", pick("theme", "term_size", "dock_width"), { theme: "tokyo-day", term_size: 17, dock_width: 444 });
  await phone.set({ restore_last: false, term_size: 18 });
  await mac.set({ term_size: 20 });
  eq("the same setting in both: the last one wins", pick("term_size"), { term_size: 20 });
  eq("a key no build here knows survives every save", host.file.a_newer_builds_key, { x: 1 });
}
{
  await seed();
  const first = await open();
  await first.set({ left_off_shown_day: "2026-12-24", manual_order: { "/r": ["a"], "/q": ["b"] } });
  const mac = await open(), phone = await open();
  await mac.set({ theme: mac.S.DEFAULTS.theme, left_off_shown_day: undefined, manual_order: { "/q": ["b"] } });
  await phone.set({ term_size: 15 });
  eq("a setting put back to its default, one removed, and one entry removed all travel, and stay so",
    [host.file.theme === mac.S.DEFAULTS.theme, "left_off_shown_day" in host.file, host.file.manual_order, host.file.term_size], [true, false, { "/q": ["b"] }, 15]);
}
{
  await seed();
  const mac = await open(), phone = await open();
  const at = (w, k, v) => w.set({ place_panels: { ...w.s.place_panels, [k]: { ...(w.s.place_panels?.[k] ?? { dock_open: false }), ...v } } });
  await at(mac, "/r|a", { dock_tab: "docs", dock_open: true });
  await at(phone, "/r|b", { files_md_zoom: 1.5 });
  await at(phone, "/r|a", { files_md_zoom: 1.2 });
  eq("two places' panels, and two fields of one place, both stay", host.file.place_panels,
    { "/r|a": { dock_open: false, dock_tab: "docs", files_md_zoom: 1.2 }, "/r|b": { dock_open: false, files_md_zoom: 1.5 } });
}
{
  await seed();
  const mac = await open(), phone = await open();
  host.before = () => { host.file = { ...host.file, term_size: 19 }; };
  await mac.set({ theme: "tokyo-day" });
  eq("a file that changes between the read and the write is merged over again", pick("theme", "term_size"), { theme: "tokyo-day", term_size: 19 });
  host.down = true;
  await phone.set({ dock_width: 401 });
  host.down = false;
  await phone.set({ nav_pinned: false });
  eq("a save that failed goes with the next one", pick("dock_width", "nav_pinned", "theme"), { dock_width: 401, nav_pinned: false, theme: "tokyo-day" });
}
{
  await seed();
  const mac = await open();
  await mac.set({ theme: "nord" });
  host.calls.length = 0;
  mac.S.saveSettingsNow({ ...mac.s, theme: "tokyo-day" });
  eq("a page going away sends its write at once, with no read first", host.calls, ["set_settings"]);
  await wait();
}
{
  await seed();
  heard.length = 0;
  const mac = await open(), phone = await open();
  await phone.set({ term_size: 18 });
  heard[0]?.();
  await wait();
  host.calls.length = 0;
  mac.S.saveSettingsNow({ ...mac.s, left_off_last_active: 42 });
  await wait();
  eq("a quit after another window saved lands on its first try, once this one had the focus", [host.file.left_off_last_active, host.file.term_size, host.calls], [42, 18, ["set_settings"]]);
  host.down = true;
  await mac.set({ dock_width: 410 });
  host.down = false;
  host.calls.length = 0;
  mac.S.saveSettingsNow({ ...mac.s, dock_width: 411 });
  eq("a quit after a failed save still sends its write at once", host.calls, ["set_settings"]);
  await wait();
}
{
  await seed();
  const w = await open();
  host.down = true;
  w.s = await w.S.loadSettings();
  host.down = false;
  const before = structuredClone(host.file);
  await wait();
  eq("a second load that fails sends nothing itself", host.file, before);
  await w.set({ dock_width: 420 });
  eq("…and the next save writes no defaults over the file", host.file, { ...before, dock_width: 420 });
}
{
  await seed();
  const w = await open();
  const loop = { ...w.s }; loop.self = loop;
  const quiet = () => {};
  process.once("unhandledRejection", quiet);
  w.S.saveSettingsNow(loop);
  await wait();
  process.off("unhandledRejection", quiet);
  await w.set({ term_size: 12 });
  eq("a save that cannot be written down does not stop the next one", host.file.term_size, 12);
}
{
  // A new install is Riverpup's colours. One that has settings and no theme in
  // them is an existing one, and a save must not write the new default into it.
  host.file = null;
  const fresh = await open();
  await fresh.set({ term_size: 15 });
  eq("a new install's file has Riverpup's themes", pick("theme", "theme_light", "theme_dark"), { theme: "riverpup-dark", theme_light: "riverpup-light", theme_dark: "riverpup-dark" });
  for (const k of ["theme", "theme_light", "theme_dark"]) delete host.file[k];
  const w = await open();
  const drawn = Object.fromEntries(["theme", "theme_light", "theme_dark"].map((k) => [k, w.s[k]]));
  await w.set({ term_size: 16 });
  eq("an existing install with no theme written down keeps the one it is drawn in", pick("theme", "theme_light", "theme_dark"), drawn);
}
{
  // Down to an older build and back: its loader is run on what this one wrote.
  // 0.63.0's source where the tag is here (a CI checkout has none).
  const old = (f) => { try { return execFileSync("git", ["show", `v0.63.0:app/src/${f}`], { cwd: url("."), encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }); } catch { return null; } };
  const files = ["settings.ts", "afterglow.ts", "harness.ts"].map(old);
  await seed();
  const now = await open();
  await now.set({ theme: "gruvbox-dark", term_size: 16 });
  const missing = Object.entries(now.S.DEFAULTS).filter(([k, v]) => v !== undefined && !(k in host.file)).map(([k]) => k);
  eq("the file still holds every setting, defaults included", missing, []);
  if (files.every(Boolean)) {
    const before = structuredClone(host.file);
    const older = await open(await load(...files));
    // Riverpup's own themes it has never heard of: it draws its own pair instead.
    const read = (k) => [older.s[k], before[k]].map((v) => JSON.parse(JSON.stringify(v ?? null)));
    eq("0.63.0 reads it: every key it knows has the value written, but Riverpup's themes", Object.keys(older.S.DEFAULTS).filter((k) => k in before && !isDeepStrictEqual(...read(k))).map((k) => [k, ...read(k)]),
      [["theme_light", "tokyo-day", "riverpup-light"], ["theme_dark", "tokyo-night", "riverpup-dark"]]);
    await older.set({ term_size: 11 });
    const back = await open();
    eq("…and what it saves reads back here", [back.s.term_size, back.s.theme, back.s.a_newer_builds_key], [11, "gruvbox-dark", { x: 1 }]);
    // An old window writes its whole copy, as it always did: the host cannot tell.
    // What a window of this build set comes back only if it is set again; what it
    // saves next is still its own change alone.
    await now.set({ dock_width: 402 });
    await back.set({ theme: "tokyo-day" });
    await older.set({ nav_pinned: false });
    eq("a stale 0.63.0 window still undoes others' changes", [host.file.theme, host.file.nav_pinned], ["gruvbox-dark", false]);
    await back.set({ term_size: 12 });
    eq("…and this build's next save beside it changes only its own", [host.file.theme, host.file.nav_pinned, host.file.term_size], ["gruvbox-dark", false, 12]);
  } else console.log("skip 0.63.0's own loader: the tag is not in this checkout");
}
console.log(bad ? `\n${bad} failed` : "\nall passed");
process.exit(bad ? 1 : 0);
