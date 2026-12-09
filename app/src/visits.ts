// Where the person is, reported to serve's visit log (`worktrees_core::visits`)
// so "Where you left off" can recap what they were doing. A pure scheduler,
// in the style of returning.ts: the clock, the timers and the send are
// parameters, and visits-check.mjs drives it on a virtual clock.
//
// A stay is reported once it has lasted DWELL_MS (a glance is not work), then
// every REPEAT_MS while it lasts, and once more when it ends (another target,
// Home, or the window hidden). Each report says only how long, never when:
// serve dates it with its own clock. Hidden time does not count.

/** What the person is in: the address a recap entry goes back to. */
export type VisitTarget =
  | { kind: 'place'; repo: string; slug: string }
  | { kind: 'chat'; workspace: string; conv: string }
  | { kind: 'idea'; idea: string; conv: string };

export const DWELL_MS = 15_000;
export const REPEAT_MS = 5 * 60_000;

export const visitKey = (t: VisitTarget | null): string => !t ? '' : t.kind === 'place' ? `p\u0000${t.repo}\u0000${t.slug}` : t.kind === 'chat' ? `c\u0000${t.workspace}\u0000${t.conv}` : `i\u0000${t.idea}\u0000${t.conv}`;

export function createVisits(env: {
  now: () => number;
  send: (target: VisitTarget, dwellSecs: number) => void;
  setTimer: (fn: () => void, ms: number) => number;
  clearTimer: (id: number) => void;
}) {
  let target: VisitTarget | null = null, visible = true;
  let since = 0, timer = 0, sent = false;
  const stop = () => { if (timer) env.clearTimer(timer); timer = 0; };
  /** End the current stay: report it if it lasted, then forget it. */
  const end = () => {
    stop();
    if (target && visible) {
      const dwell = env.now() - since;
      if (sent || dwell >= DWELL_MS) env.send(target, Math.floor(dwell / 1000));
    }
    sent = false;
  };
  const begin = () => {
    since = env.now();
    sent = false;
    if (!target || !visible) return;
    const tick = (ms: number) => {
      timer = env.setTimer(() => {
        if (!target || !visible) return;
        sent = true;
        env.send(target, Math.floor((env.now() - since) / 1000));
        tick(REPEAT_MS);
      }, ms);
    };
    tick(DWELL_MS);
  };
  return {
    target(next: VisitTarget | null) {
      if (visitKey(next) === visitKey(target)) return;
      end();
      target = next;
      begin();
    },
    visible(v: boolean) {
      if (v === visible) return;
      if (!v) { end(); visible = false; } else { visible = true; begin(); }
    },
    dispose() { end(); target = null; },
  };
}
