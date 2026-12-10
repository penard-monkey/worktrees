// Runs the real visit scheduler (app/src/visits.ts) on a virtual clock: a
// glance is not a visit, a stay is reported after DWELL_MS, then every
// REPEAT_MS, then once as it ends; hidden time never counts.
import fs from 'node:fs';
import { transformWithEsbuild } from 'vite';
let V, loadError;
try {
  const src = fs.readFileSync(process.env.VISITS_SRC ?? new URL('../src/visits.ts', import.meta.url), 'utf8');
  const { code } = await transformWithEsbuild(src, 'visits.ts', { loader: 'ts', format: 'esm' });
  V = await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
} catch (e) { loadError = e; }
let bad = 0;
const assert = (ok, why) => { if (!ok) throw new Error(why); };
function test(name, fn) {
  try { if (loadError) throw loadError; fn(); console.log('ok — ' + name); }
  catch (e) { bad++; console.log('not ok — ' + name + ': ' + e.message); }
}
function rig() {
  let t = 0, seq = 0; const timers = new Map(), sent = [];
  const v = V.createVisits({ now: () => t, send: (target, dwell) => sent.push([target.slug ?? target.conv, dwell]),
    setTimer: (fn, ms) => { timers.set(++seq, [t + ms, fn]); return seq; }, clearTimer: id => timers.delete(id) });
  const advance = ms => {
    const end = t + ms;
    for (;;) {
      const due = [...timers.entries()].filter(([, [at]]) => at <= end).sort((a, b) => a[1][0] - b[1][0])[0];
      if (!due) break;
      timers.delete(due[0]); t = due[1][0]; due[1][1]();
    }
    t = end;
  };
  return { v, sent, advance };
}
const place = slug => ({ kind: 'place', repo: '/r', slug });
test('a glance is not a visit', () => {
  const r = rig(); r.v.target(place('a')); r.advance(V.DWELL_MS - 1000); r.v.target(place('b'));
  assert(r.sent.length === 0, JSON.stringify(r.sent));
});
test('a stay is reported after the dwell, then every few minutes, then as it ends', () => {
  const r = rig(); r.v.target(place('a')); r.advance(V.DWELL_MS);
  assert(JSON.stringify(r.sent) === JSON.stringify([['a', 15]]), 'after the dwell: ' + JSON.stringify(r.sent));
  r.advance(V.REPEAT_MS); assert(r.sent.length === 2 && r.sent[1][1] === 315, 'repeat: ' + JSON.stringify(r.sent));
  r.advance(60_000); r.v.target(null); assert(r.sent.length === 3 && r.sent[2][0] === 'a' && r.sent[2][1] === 375, 'end: ' + JSON.stringify(r.sent));
  r.advance(V.REPEAT_MS * 3); assert(r.sent.length === 3, 'nothing after the stay ended');
});
test('the same target again is the same stay', () => {
  const r = rig(); r.v.target(place('a')); r.advance(10_000); r.v.target(place('a')); r.advance(5_000);
  assert(r.sent.length === 1 && r.sent[0][1] === 15, JSON.stringify(r.sent));
});
test('hidden time does not count, and a stay resumes on return', () => {
  const r = rig(); r.v.target(place('a')); r.advance(20_000); r.v.visible(false);
  assert(r.sent.length === 2 && r.sent[1][1] === 20, 'ends on hide: ' + JSON.stringify(r.sent));
  r.advance(3 * 3600_000); assert(r.sent.length === 2, 'nothing while hidden');
  r.v.visible(true); r.advance(V.DWELL_MS); assert(r.sent.length === 3 && r.sent[2][1] === 15, 'a new stay: ' + JSON.stringify(r.sent));
});
test('no repeat while the window lacks focus; the stay still ends with its length', () => {
  const r = rig(); r.v.target(place('a')); r.advance(V.DWELL_MS); r.v.focused(false);
  r.advance(V.REPEAT_MS * 12);
  assert(r.sent.length === 1, 'an unfocused window sends no repeats: ' + JSON.stringify(r.sent));
  r.v.focused(true); r.advance(V.REPEAT_MS);
  assert(r.sent.length === 2, 'repeats resume on focus: ' + JSON.stringify(r.sent));
  r.v.target(null);
  assert(r.sent.length === 3 && r.sent[2][1] === (V.DWELL_MS + V.REPEAT_MS * 13) / 1000, 'the end says the whole stay: ' + JSON.stringify(r.sent));
});
test('a stay begun without focus sends its first report once focused', () => {
  const r = rig(); r.v.focused(false); r.v.target(place('a')); r.advance(V.DWELL_MS * 4);
  assert(r.sent.length === 0, 'nothing while unfocused: ' + JSON.stringify(r.sent));
  r.v.focused(true); r.advance(0);
  assert(r.sent.length === 1 && r.sent[0][1] === 60, 'the dwell already passed: ' + JSON.stringify(r.sent));
});
test('a chat and an idea conversation are targets of their own', () => {
  assert(V.visitKey({ kind: 'chat', workspace: 'w', conv: 'c' }) !== V.visitKey({ kind: 'idea', idea: 'w', conv: 'c' }), 'keys collide');
  assert(V.visitKey(null) === '', 'null');
});
console.log(bad ? `visits-check: ${bad} failing` : 'visits-check: all ok');
process.exit(bad ? 1 : 0);
