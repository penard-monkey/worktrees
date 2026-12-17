// Panel lifecycle, independent of React and the transport. Reads never select;
// only pick/next may navigate. A generation fences late host replies.
export type DigestRow = {
  project: string; repo: string; slug: string; title: string;
  reason: 'waiting' | 'finished' | 'pr' | 'draft' | 'at-risk' | 'recent';
  line: string; at: number;
};
/** One thing the person was doing before they left: a place, a workspace
 *  chat or an idea conversation, with two or three short reminders the
 *  engine wrote by template (`worktrees_core::recap`). */
export type RecapEntry = {
  kind: 'place' | 'chat' | 'idea';
  /** Where a click goes: a place's (repo, slug), a chat's (workspace, conv),
   *  an idea's (idea, conv). */
  repo?: string; slug?: string; workspace?: string; idea?: string; conv?: string;
  /** `worktrees · Fix the thing`, `Workspace Server · Remote pairing`. */
  where: string; title: string;
  /** When the person was last there (epoch secs). */
  here: number;
  state: 'waiting' | 'finished' | 'failed' | 'busy' | 'idle';
  lines: { kind: 'asked' | 'agent' | 'plan' | 'needs'; text: string }[];
};
/** What happened in places the recap does not show, after `since`. */
export type Away = { finished: number; waiting: number; pr: number };
export type Digest = {
  generated: number; changed: boolean; total: number; rows: DigestRow[];
  left_out: { private: number; unreadable: number };
  /** Absent from a host before the recap: the panel shows `rows` alone. */
  recap?: RecapEntry[]; away?: Away;
};
export type DigestArgs = { since?: number; limit: number; offset?: number };
export type LeftOffState = {
  mode: 'none' | 'open' | 'shrunk'; page: Digest | null;
  offset: number; highlight: number; exhausted: boolean; busy: boolean; day: string | null;
};
export const emptyLeftOff = (): LeftOffState => ({ mode: 'none', page: null, offset: 0, highlight: -1, exhausted: false, busy: false, day: null });
export function createLeftOff(env: {
  day: () => string; fetch: (args: DigestArgs) => Promise<Digest>;
  log: (message: string) => void; change: (state: LeftOffState) => void;
  shown: () => void; select: (row: DigestRow) => void;
  /** A recap entry's destination: a place, a workspace chat, an idea conversation. */
  go?: (entry: RecapEntry) => void;
}) {
  let state = emptyLeftOff(), enabled = false, generation = 0;
  const set = (next: LeftOffState) => { state = next; env.change(state); };
  const clear = () => { generation++; set(emptyLeftOff()); };
  const expire = () => { if (state.day && state.day !== env.day()) clear(); };
  /** How a load settled: `stale` when a later act fenced it off, `error` when
   *  the host could not answer (the caller may retry a return), `quiet` when
   *  there was nothing to show. */
  async function load(offset: number, since?: number, returning = false): Promise<'opened' | 'kept' | 'quiet' | 'error' | 'stale'> {
    expire();
    if (!enabled) return 'stale';
    const ticket = ++generation, day = env.day();
    set({ ...state, busy: true });
    try {
      const page = await env.fetch({ limit: 5, offset, ...(since === undefined ? {} : { since }) });
      if (ticket !== generation || !enabled || env.day() !== day) return 'stale';
      // A later page can come back empty when a row stopped qualifying after
      // page one was read: the list is not empty, the rows on screen stay.
      if (!page.rows.length && offset > 0 && state.page) {
        env.log('empty later page');
        set({ ...state, exhausted: true, busy: false });
        return 'kept';
      }
      // A return opens whenever the recap or the list has anything to say
      // (the owner, 2026-12-09): `changed` no longer gates it.
      if (!page.rows.length && !page.recap?.length) {
        env.log('empty digest');
        clear();
        return 'quiet';
      }
      set({ mode: 'open', page: { ...page, rows: page.rows.slice(0, 5) }, offset, highlight: -1,
        exhausted: offset + page.rows.length >= page.total, busy: false, day });
      if (returning) env.shown();
      return 'opened';
    } catch (error) {
      if (ticket !== generation || !enabled) return 'stale';
      env.log(String(error));
      // No error UI. A failed page read leaves the previous page available.
      set({ ...state, busy: false });
      return 'error';
    } finally {
      if (ticket === generation && state.busy) set({ ...state, busy: false });
    }
  }
  const pick = (index: number) => {
    const row = state.page?.rows[index];
    if (!enabled || state.mode !== 'open' || !row) return;
    set({ ...state, highlight: index });
    env.select(row);
  };
  const pickRecap = (entry: RecapEntry) => { if (enabled && state.mode === 'open') env.go?.(entry); };
  return {
    pickRecap,
    enable(on: boolean) { enabled = on; if (!on) clear(); },
    returned(sinceMs: number) { return load(0, Math.floor(sinceMs / 1000), true); },
    reopen() { return load(0); },
    more() { return state.busy ? Promise.resolve('stale' as const) : load(state.exhausted ? 0 : state.offset + (state.page?.rows.length ?? 0)); },
    shrink() { if (state.mode === 'open') { generation++; set({ ...state, mode: 'shrunk', busy: false }); } },
    next() { if (state.page?.rows.length) pick((state.highlight + 1) % state.page.rows.length); },
    pick, expire,
    dispose() { enabled = false; generation++; },
  };
}

export const localDay = (date = new Date()): string => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
/** `While you were away: 3 places finished · 1 waiting on you · 2 pull requests need you`,
 *  or '' when nothing happened elsewhere. */
export function awayText(a: Away | undefined): string {
  if (!a) return '';
  const n = (k: number, one: string, many: string) => k ? `${k} ${k === 1 ? one : many}` : '';
  const parts = [n(a.finished, 'worker finished', 'workers finished'), n(a.waiting, 'waiting on you', 'waiting on you'),
    n(a.pr, 'pull request needs you', 'pull requests need you')].filter(Boolean);
  return parts.length ? `While you were away, elsewhere: ${parts.join(' · ')}` : '';
}
export function leftOutText(left: Digest['left_out']): string {
  return [left.private ? `${left.private} private project${left.private === 1 ? '' : 's'} left out` : '',
    left.unreadable ? `${left.unreadable} unreadable project${left.unreadable === 1 ? '' : 's'} left out` : ''].filter(Boolean).join(' · ');
}
