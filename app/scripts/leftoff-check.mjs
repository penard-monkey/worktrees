// Runs the real panel state machine with controlled replies and no DOM.
import fs from 'node:fs';
import { transformWithEsbuild } from 'vite';
let L, loadError;
try {
  const src = fs.readFileSync(process.env.LEFTOFF_SRC ?? new URL('../src/leftoff.ts', import.meta.url), 'utf8');
  const { code } = await transformWithEsbuild(src, 'leftoff.ts', { loader: 'ts', format: 'esm' });
  L = await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
} catch (e) { loadError = e; }
let bad = 0;
const assert = (ok, why) => { if (!ok) throw new Error(why); };
async function test(name, fn) {
  try { if (loadError) throw loadError; await fn(); console.log('ok — ' + name); }
  catch (e) { bad++; console.log('not ok — ' + name + ': ' + e.message); }
}
const row = i => ({ project: 'project', repo: '/repo', slug: `lane-${i}`, title: `Lane ${i}`, reason: 'waiting', line: 'Waiting', at: 100 });
const answer = (offset = 0) => ({ generated: 200, changed: true, total: 7, rows: Array.from({length: Math.min(5, 7-offset)}, (_, i) => row(offset+i)), left_out: { private: 2, unreadable: 1 } });
function rig(reply = args => answer(args.offset ?? 0)) {
  let today = '2026-11-27', state = L.emptyLeftOff(), selection = 'original', shown = 0;
  const calls = [], logs = [];
  const c = L.createLeftOff({ day: () => today, fetch: async args => { calls.push(args); return reply(args); }, log: s => logs.push(s), change: s => { state = s; }, shown: () => shown++, select: r => { selection = r.slug; } });
  return { c, calls, logs, state: () => state, selection: () => selection, shown: () => shown, day: d => { today = d; c.expire(); } };
}
await test('switch off makes no request or panel', async () => { const r = rig(); await r.c.returned(123456); assert(!r.calls.length && r.state().mode === 'none', 'off gate'); });
for (const kind of ['empty', 'old host', 'error']) await test(kind + ' stays quiet and logs once without marking shown', async () => {
  const r = rig(() => { if (kind === 'old host' || kind === 'error') throw new Error(kind); return {...answer(), changed: kind !== 'unchanged', rows: kind === 'empty' ? [] : answer().rows}; });
  r.c.enable(true); await r.c.returned(123456); assert(r.state().mode === 'none' && r.shown() === 0 && r.logs.length === 1, 'quiet rejection');
});
// The owner, 2026-12-09: a return showed nothing because every finish
// predated the last activity. It is a recap now: it opens whenever it has
// anything to say, changed or not.
await test('a return opens with nothing new since the person left', async () => {
  const r = rig(() => ({ ...answer(), changed: false })); r.c.enable(true); const got = await r.c.returned(123456);
  assert(got === 'opened' && r.state().mode === 'open' && r.shown() === 1, `unchanged return: ${got}`);
});
await test('a recap with no ranked rows still opens; neither is quiet', async () => {
  const recap = [{ kind: 'chat', workspace: 'w', conv: 'c', where: 'Workspace W', title: 'T', here: 100, state: 'idle', lines: [] }];
  const r = rig(() => ({ ...answer(), rows: [], total: 0, changed: false, recap, away: { finished: 0, waiting: 0, pr: 0 } }));
  r.c.enable(true); assert(await r.c.returned(1) === 'opened' && r.state().page.recap.length === 1, 'recap-only return');
  const q = rig(() => ({ ...answer(), rows: [], total: 0, recap: [] })); q.c.enable(true); assert(await q.c.returned(1) === 'quiet', 'nothing at all is quiet');
});
await test('a recap entry is opened through go, never select, and only while open', async () => {
  const recap = [{ kind: 'idea', idea: 'i', conv: 'c', where: 'Idea', title: 'T', here: 100, state: 'idle', lines: [] }];
  const went = []; let state = L.emptyLeftOff();
  const c = L.createLeftOff({ day: () => 'd', fetch: async () => ({ ...answer(), recap }), log: () => {}, change: s => { state = s; }, shown: () => {}, select: () => { throw new Error('select'); }, go: e => went.push(e) });
  c.pickRecap(recap[0]); assert(!went.length, 'closed panel opened something');
  c.enable(true); await c.returned(1); c.pickRecap(recap[0]); assert(went.length === 1 && went[0].idea === 'i' && state.mode === 'open', 'go');
});
await test('open converts milliseconds, caps at five, preserves selection and marks only shown', async () => {
  // Seven rows in one answer: only the slice can bring it down to five.
  const r = rig(() => ({ ...answer(), rows: Array.from({ length: 7 }, (_, i) => row(i)) })); r.c.enable(true); await r.c.returned(123456); assert(r.calls[0].since === 123 && r.calls[0].limit === 5 && r.state().page.rows.length === 5 && r.selection() === 'original' && r.shown() === 1, 'open contract');
});
await test('next advances highlight and selects; row picks leave the panel open', async () => {
  const r = rig(); r.c.enable(true); await r.c.returned(1); r.c.next(); assert(r.state().highlight === 0 && r.selection() === 'lane-0', 'first next'); r.c.next(); assert(r.state().highlight === 1 && r.selection() === 'lane-1', 'second next'); r.c.pick(4); r.c.next(); assert(r.state().highlight === 0 && r.state().mode === 'open', 'wrap');
});
await test('what else pages by offset, reports exhaustion, then wraps on request', async () => {
  const r = rig(); r.c.enable(true); await r.c.returned(1); await r.c.more(); assert(r.calls[1].offset === 5 && r.calls[1].since === undefined && r.state().page.rows[0].slug === 'lane-5' && r.state().exhausted, 'second page'); await r.c.more(); assert(r.calls[2].offset === 0 && r.state().page.rows[0].slug === 'lane-0' && r.selection() === 'original', 'first page again');
});
await test('shrink and reopen fetch fresh without since, preserve selection', async () => {
  const r = rig(); r.c.enable(true); await r.c.returned(1); r.c.shrink(); assert(r.state().mode === 'shrunk', 'shrink'); await r.c.reopen(); assert(r.state().mode === 'open' && !('since' in r.calls[1]) && r.selection() === 'original' && r.shown() === 1, 'fresh reopen');
});
await test('icon expires next local day or when reopened list is empty', async () => {
  const r = rig(); r.c.enable(true); await r.c.returned(1); r.c.shrink(); r.day('2026-11-28'); assert(r.state().mode === 'none', 'day expiry');
  let empty = false; const e = rig(() => empty ? {...answer(), rows: [], total: 0} : answer()); e.c.enable(true); await e.c.returned(1); e.c.shrink(); empty = true; await e.c.reopen(); assert(e.state().mode === 'none', 'empty expiry');
});
await test('late replies cannot resurrect a disabled panel or undo a shrink', async () => {
  let resolve; const r = rig(() => new Promise(r => { resolve = r; })); r.c.enable(true); const pending = r.c.returned(1); r.c.enable(false); resolve(answer()); await pending; assert(r.state().mode === 'none' && !r.shown(), 'disabled late reply');
  let finish; let slow = false; const s = rig(() => slow ? new Promise(r => { finish = r; }) : answer()); s.c.enable(true); await s.c.returned(1); slow = true; const more = s.c.more(); s.c.shrink(); finish(answer(5)); await more; assert(s.state().mode === 'shrunk' && !s.state().busy && s.state().offset === 0, 'late page cannot undo shrink');
});
await test('an empty LATER page keeps the rows and says it is everything', async () => {
  // Six rows when page one was read; the sixth stopped qualifying before What else.
  const r = rig(args => (args.offset ?? 0) === 0 ? { ...answer(), total: 6 } : { ...answer(), rows: [], total: 5 });
  r.c.enable(true); await r.c.returned(1); await r.c.more();
  assert(r.state().mode === 'open' && r.state().page.rows.length === 5 && r.state().page.rows[0].slug === 'lane-0' && r.state().exhausted && !r.state().busy, 'later empty page closed the panel');
  await r.c.more(); assert(r.calls.at(-1).offset === 0 && r.state().mode === 'open', 'first page again after an empty later page');
});
await test('a return reports how it settled, so a failure can be retried', async () => {
  for (const [kind, want] of [['open', 'opened'], ['unchanged', 'opened'], ['empty', 'quiet'], ['error', 'error']]) {
    const r = rig(() => { if (kind === 'error') throw new Error('socket'); return { ...answer(), changed: kind !== 'unchanged', rows: kind === 'empty' ? [] : answer().rows }; });
    r.c.enable(true); const got = await r.c.returned(1); assert(got === want, `${kind}: ${got}`);
  }
  let resolve; const late = rig(() => new Promise(r => { resolve = r; })); late.c.enable(true); const p = late.c.returned(1); late.c.enable(false); resolve(answer());
  assert(await p === 'stale', 'a fenced reply is stale');
});
if (bad) process.exit(1);
console.log('\nleftoff-check: all ok');
