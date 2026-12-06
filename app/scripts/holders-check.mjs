// Saving an idea where it is open before an act writes it from elsewhere
// (app/src/doc/holders.ts; review of #757, finding 2), evaluated on a virtual
// clock with several windows over one scripted store.
//   node app/scripts/holders-check.mjs        (from the repo root)
import { readFileSync } from "node:fs";
import { transformWithEsbuild } from "vite";
const src = readFileSync(new URL("../src/doc/holders.ts", import.meta.url), "utf8");
const js = (await transformWithEsbuild(src, "holders.ts", { loader: "ts" })).code;
const H = await import(`data:text/javascript;base64,${Buffer.from(js).toString("base64")}`);
let failed = 0;
const eq = (m, got, want) => { if (JSON.stringify(got) !== JSON.stringify(want)) { failed++; console.log(`not ok — ${m}\n     got: ${JSON.stringify(got)}\n    want: ${JSON.stringify(want)}`); } else console.log(`ok   ${m}`); };
const settle = async () => { for (let i = 0; i < 30; i++) await new Promise((r) => setImmediate(r)); };
const A = "01JC8Z4K3M9QX2T7VB00000901", B = "01JC8Z4K3M9QX2T7VB00000902", C = "01JC8Z4K3M9QX2T7VB00000903";

/** One machine: a store every window shares, and its `storage` events, which
 *  reach every window but the writer's (as a browser's do). */
function machine() {
  const store = new Map(), windows = [];
  let now = 1_000_000, n = 0;
  const win = () => {
    const ears = [], ticks = new Set(), me = { ears, ticks };
    const env = {
      get: (k) => store.get(k) ?? null,
      set: (k, v) => { store.set(k, v); for (const w of windows) if (w !== me) for (const [match, fn] of [...w.ears]) if (match(k)) fn(k); },
      remove: (k) => { store.delete(k); },
      keys: () => [...store.keys()],
      heard: (match, fn) => { const e = [match, fn]; ears.push(e); return () => ears.splice(ears.indexOf(e), 1); },
      every: (_, fn) => { ticks.add(fn); return () => ticks.delete(fn); },
      now: () => now, id: () => `id-${++n}`,
    };
    windows.push(me);
    return { env, holders: H.makeHolders(env), me };
  };
  return { store, win, async tick(ms) { now += ms; for (const w of windows) for (const f of [...w.ticks]) f(); await settle(); } };
}
/** A pane holding `id`: `unsaved` until it is drained; `why` when it cannot be saved. */
const pane = (id, o = {}) => { const p = { id, unsaved: !!o.unsaved, why: o.why ?? null, drained: 0 };
  p.h = { id: () => p.id, drain: async () => { p.drained++; if (p.why) return p.why; p.unsaved = false; return null; } }; return p; };
const go = (h, ids) => { const o = { out: undefined }; void h.drain(ids).then((x) => { o.out = x; }); return o; };

{
  const m = machine(), w = m.win(), b = pane(B, { unsaved: true }), c = pane(C, { unsaved: true });
  w.holders.register(b.h); w.holders.register(c.h);
  const o = go(w.holders, [B]); await settle();
  eq("in this window: the pane holding the idea is saved first, the others are not", [o.out, b.unsaved, b.drained, c.drained], [null, false, 1, 0]);
}
{
  const m = machine(), w = m.win(), b = pane(B, { why: "“B” is open with text that is not saved. Save it, then try again." });
  w.holders.register(b.h);
  const o = go(w.holders, [B]); await settle();
  eq("…one that cannot be saved refuses the act in its own words", o.out, "“B” is open with text that is not saved. Save it, then try again.");
}
{
  const m = machine(), main = m.win(), other = m.win();
  const o = go(main.holders, [B]); await settle();
  eq("no window holds it: nothing is asked and nothing waits", [o.out, m.store.has(H.ASK)], [null, false]);
}
{
  const m = machine(), main = m.win(), paneWin = m.win(), b = pane(B, { unsaved: true });
  const reg = paneWin.holders.register(b.h);
  eq("a window says which ideas it holds", JSON.parse(m.store.get(H.HELD + "id-2") ?? "null")?.ids, [B]);
  const o = go(main.holders, [A, B]); await settle();
  eq("another window holding it saves it and answers: the act may run", [o.out, b.unsaved, b.drained], [null, false, 1]);
  reg.off();
  eq("…and a window holding nothing says nothing", m.store.has(H.HELD + "id-2"), false);
}
{
  const m = machine(), main = m.win(), paneWin = m.win(), b = pane(B, { why: "“B” is open with text that is not saved: keep yours or reload it there. Save it, then try again." });
  paneWin.holders.register(b.h);
  const o = go(main.holders, [B]); await settle();
  eq("another window that cannot save it refuses, in its words", o.out, "“B” is open with text that is not saved: keep yours or reload it there. Save it, then try again.");
}
{
  const m = machine(), main = m.win(), paneWin = m.win(), c = pane(C, { unsaved: true });
  paneWin.holders.register(c.h);
  const o = go(main.holders, [B]); await settle();
  eq("a window holding only other ideas is not asked", [o.out, c.drained, m.store.has(H.ASK)], [null, 0, false]);
}
{
  const m = machine(), main = m.win(), paneWin = m.win(), b = pane(B, { unsaved: true });
  paneWin.holders.register(b.h);
  paneWin.me.ears.length = 0; // it stopped answering (a window whose page is stuck)
  const o = go(main.holders, [B]); await settle();
  eq("a window that holds it and does not answer: still out…", o.out, undefined);
  await m.tick(H.ANSWER_MS);
  eq("…then refused, never run over its text", [o.out !== null && /did not answer/.test(o.out), b.unsaved], [true, true]);
}
{
  const m = machine(), main = m.win(), paneWin = m.win(), b = pane(B, { unsaved: true });
  paneWin.holders.register(b.h);
  paneWin.me.ears.length = 0; paneWin.me.ticks.clear(); // it died: no answer, no beat
  await m.tick(H.STALE_MS + 1);
  const o = go(main.holders, [B]); await settle();
  eq("a window whose list went stale holds nothing (it died), and its list is cleared", [o.out, m.store.has(H.HELD + "id-2")], [null, false]);
}
{
  const m = machine(), main = m.win(), paneWin = m.win(), b = pane(B, { unsaved: true });
  paneWin.holders.register(b.h);
  await m.tick(H.STALE_MS + 1); // its beat kept its list fresh
  const o = go(main.holders, [B]); await settle();
  eq("a live window's beat keeps its list believed", [o.out, b.drained], [null, 1]);
}
{
  const m = machine(), main = m.win(), p1 = m.win(), p2 = m.win();
  const b = pane(B, { unsaved: true }), c = pane(C, { why: "“C” cannot be saved." });
  p1.holders.register(b.h); p2.holders.register(c.h);
  const o = go(main.holders, [B, C]); await settle();
  eq("two windows asked at once: one refusal refuses the act", o.out, "“C” cannot be saved.");
}
{
  const m = machine(), w = m.win(), paneWin = m.win(), b = pane(B, { unsaved: true });
  w.holders.register(b.h);
  m.store.set(H.ASK, JSON.stringify({ ask: "x", ids: [B], from: "id-1", at: 1_000_000 }));
  for (const [match, fn] of w.me.ears) if (match(H.ASK)) fn(H.ASK);
  await settle();
  eq("a window does not answer its own ask", [b.drained, m.store.has(H.ANSWER + "id-1")], [0, false]);
}

console.log(failed ? `\nholders-check: ${failed} failure(s)` : "\nholders-check: all ok");
process.exit(failed ? 1 : 0);
