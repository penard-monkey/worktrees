// Where the person is, reported to serve's visit log (`worktrees_core::visits`)
// so "Where you left off" can recap what they were doing. A pure scheduler,
// in the style of returning.ts: the clock, the timers and the send are
// parameters, and visits-check.mjs drives it on a virtual clock.
//
// A stay is reported once it has lasted DWELL_MS (a glance is not work), then
// every REPEAT_MS while it lasts, and once more when it ends (another target,
// Home, or the window hidden). Each report says only how long, never when:
// serve dates it with its own clock. Hidden time does not count. A visible
// window without focus is still being read, so its stay goes on, but it
// sends nothing until focus comes back (a window left open all day would
// otherwise report every few minutes); the end still reports the whole stay.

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
  let target: VisitTarget | null = null, visible = true, focused = true;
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
    arm();
  };
  /** Schedule the next report: the first once the dwell has passed, then the
   * repeats. Nothing is scheduled without focus. */
  const arm = () => {
    stop();
    if (!target || !visible || !focused) return;
    const ms = sent ? REPEAT_MS : Math.max(0, DWELL_MS - (env.now() - since));
    timer = env.setTimer(() => {
      timer = 0;
      if (!target || !visible || !focused) return;
      sent = true;
      env.send(target, Math.floor((env.now() - since) / 1000));
      arm();
    }, ms);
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
    focused(f: boolean) {
      if (f === focused) return;
      focused = f;
      if (f) arm(); else stop();
    },
    dispose() { end(); target = null; },
  };
}
