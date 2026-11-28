// Panel lifecycle, independent of React and the transport. Reads never select;
// only pick/next may navigate. A generation fences late host replies.
export type DigestRow = {
  project: string; repo: string; slug: string; title: string;
  reason: 'waiting' | 'finished' | 'pr' | 'draft' | 'at-risk' | 'recent';
  line: string; at: number;
};
export type Digest = {
  generated: number; changed: boolean; total: number; rows: DigestRow[];
  left_out: { private: number; unreadable: number };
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
}) {
  let state = emptyLeftOff(), enabled = false, generation = 0;
  const set = (next: LeftOffState) => { state = next; env.change(state); };
  const clear = () => { generation++; set(emptyLeftOff()); };
  const expire = () => { if (state.day && state.day !== env.day()) clear(); };
  async function load(offset: number, since?: number, returning = false) {
    expire();
    if (!enabled) return;
    const ticket = ++generation, day = env.day();
    set({ ...state, busy: true });
    try {
      const page = await env.fetch({ limit: 5, offset, ...(since === undefined ? {} : { since }) });
      if (ticket !== generation || !enabled || env.day() !== day) return;
      if (!page.rows.length || (returning && !page.changed)) {
        env.log(!page.rows.length ? 'empty digest' : 'unchanged digest');
        clear();
        return;
      }
      set({ mode: 'open', page: { ...page, rows: page.rows.slice(0, 5) }, offset, highlight: -1,
        exhausted: offset + page.rows.length >= page.total, busy: false, day });
      if (returning) env.shown();
    } catch (error) {
      if (ticket !== generation || !enabled) return;
      env.log(String(error));
      // No error UI. A failed page read leaves the previous page available.
      set({ ...state, busy: false });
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
  return {
    enable(on: boolean) { enabled = on; if (!on) clear(); },
    returned(sinceMs: number) { return load(0, Math.floor(sinceMs / 1000), true); },
    reopen() { return load(0); },
    more() { if (!state.busy) return load(state.exhausted ? 0 : state.offset + (state.page?.rows.length ?? 0)); },
    shrink() { if (state.mode === 'open') { generation++; set({ ...state, mode: 'shrunk', busy: false }); } },
    next() { if (state.page?.rows.length) pick((state.highlight + 1) % state.page.rows.length); },
    pick, expire,
    dispose() { enabled = false; generation++; },
  };
}

export const localDay = (date = new Date()): string => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
export function leftOutText(left: Digest['left_out']): string {
  return [left.private ? `${left.private} private project${left.private === 1 ? '' : 's'} left out` : '',
    left.unreadable ? `${left.unreadable} unreadable project${left.unreadable === 1 ? '' : 's'} left out` : ''].filter(Boolean).join(' · ');
}
