// Who holds an idea open, and saving it there before an act writes it from
// elsewhere (review of #757, finding 2). A Merge or a Combine writes the OTHER
// idea too, and an Undo writes every idea it touched. If one of them is open in
// another document pane, in this window or in another, with text not yet
// saved, its next save meets the act's text as a conflict, and "Keep mine"
// there writes the act away. So before such an act, every pane holding one of
// those ideas saves first, and the act is refused, in that pane's words, when
// one cannot.
//
// - In THIS window: every idea document (useDoc) registers a holder, and is
//   drained directly. Main holds several at once (hidden workspace tabs).
// - In ANOTHER window (the Ideas window, an idea popped out in a pane window):
//   each window publishes the ideas it holds under its own key, and answers an
//   ask on another key. A window that holds one and does not answer refuses
//   the act; one that holds none is not waited for.
//
// No import at runtime: holders-check.mjs loads it as a `data:` module, on a
// virtual clock, with windows over one scripted store.

/** One open idea document. `drain`: save it; `null` when nothing of it is
 *  unsaved, else why not, for a person. */
export type Holder = { id(): string | null; drain(): Promise<string | null> };

export type HoldEnv = {
  get(key: string): string | null;
  set(key: string, value: string): void;
  remove(key: string): void;
  keys(): string[];
  /** Another window may have written a key `match` accepts. Returns the off. */
  heard(match: (key: string) => boolean, fn: (key: string) => void): () => void;
  every(ms: number, fn: () => void): () => void;
  now(): number;
  id(): string;
};

export const HELD = "wt.ideas.held.";
export const ASK = "wt.ideas.drain";
export const ANSWER = "wt.ideas.drained.";
/** A window's list is refreshed this often while it holds one… */
export const BEAT_MS = 5_000;
/** …and not believed past this: a window that died does not hold anything. */
export const STALE_MS = 15_000;
/** How long an act waits for a window that holds one of its ideas. */
export const ANSWER_MS = 5_000;
const LOOK_MS = 100;

const parse = (raw: string | null): Record<string, unknown> | null => {
  try {
    const v = JSON.parse(raw ?? "null") as unknown;
    return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null;
  } catch { return null; }
};
const strings = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);
const NOT_ANSWERED = "Another window has one of these ideas open and did not answer. Save it there, then try again.";

export function makeHolders(env: HoldEnv) {
  const self = env.id();
  const local = new Set<Holder>();
  let beat: (() => void) | null = null;

  const held = (): string[] => [...new Set([...local].map((h) => h.id()).filter((x): x is string => !!x))];
  /** Say which ideas this window holds; nothing when it holds none. */
  const publish = () => {
    const ids = held();
    try {
      if (ids.length) env.set(HELD + self, JSON.stringify({ ids, at: env.now() }));
      else env.remove(HELD + self);
    } catch { /* the others then do not wait for this window */ }
    if (ids.length && !beat) beat = env.every(BEAT_MS, publish);
    else if (!ids.length && beat) { beat(); beat = null; }
  };

  /** Save every holder here of one of `ids`: `null`, or the first why not. */
  const drainHere = async (ids: readonly string[]): Promise<string | null> => {
    for (const h of [...local]) {
      const id = h.id();
      if (!id || !ids.includes(id)) continue;
      const why = await h.drain();
      if (why !== null) return why;
    }
    return null;
  };

  // Answer another window's ask, for the ideas held here.
  const offAsk = env.heard((k) => k === ASK, () => {
    const a = parse(safe(() => env.get(ASK)));
    if (!a || typeof a.ask !== "string" || a.from === self || typeof a.at !== "number" || env.now() - a.at > ANSWER_MS) return;
    const ids = strings(a.ids);
    if (!held().some((id) => ids.includes(id))) return;
    void drainHere(ids).then((why) => {
      try { env.set(ANSWER + self, JSON.stringify({ ask: a.ask, at: env.now(), why })); } catch { /* the asker refuses on no answer */ }
    });
  });

  /** The other windows that hold one of `ids` now. */
  const holdersElsewhere = (ids: readonly string[]): string[] => {
    const out: string[] = [];
    for (const k of safe(() => env.keys()) ?? []) {
      if (!k.startsWith(HELD) || k === HELD + self) continue;
      const v = parse(safe(() => env.get(k)));
      if (!v || typeof v.at !== "number") continue;
      if (env.now() - v.at > STALE_MS) { try { env.remove(k); } catch { /* stale anyway */ } continue; }
      if (strings(v.ids).some((id) => ids.includes(id))) out.push(k.slice(HELD.length));
    }
    return out;
  };

  return {
    /** A document holds an idea (or none yet). Call `changed` when its id
     *  moves, `off` when it closes. */
    register(h: Holder): { changed(): void; off(): void } {
      local.add(h);
      publish();
      return { changed: publish, off: () => { local.delete(h); publish(); } };
    },
    /** Save every pane, here and in the other windows, that holds one of
     *  `ids`. `null`: done (or none holds one); else why the act must not run. */
    async drain(ids: readonly string[]): Promise<string | null> {
      const here = await drainHere(ids);
      if (here !== null) return here;
      const windows = holdersElsewhere(ids);
      if (!windows.length) return null;
      const ask = env.id();
      try { env.set(ASK, JSON.stringify({ ask, ids: [...ids], from: self, at: env.now() })); }
      catch { return NOT_ANSWERED; }
      const end = env.now() + ANSWER_MS;
      return new Promise((done) => {
        const answers = new Map<string, string | null>();
        let over = false;
        const offs: (() => void)[] = [];
        const finish = (why: string | null) => { if (over) return; over = true; for (const off of offs) off(); done(why); };
        const look = () => {
          if (over) return;
          for (const w of windows) {
            if (answers.has(w)) continue;
            const a = parse(safe(() => env.get(ANSWER + w)));
            if (a && a.ask === ask) answers.set(w, typeof a.why === "string" ? a.why : null);
          }
          const refused = [...answers.values()].find((x) => x !== null);
          if (refused) finish(refused);
          else if (answers.size === windows.length) finish(null);
          else if (env.now() >= end) finish(NOT_ANSWERED);
        };
        offs.push(env.heard((k) => k.startsWith(ANSWER), look), env.every(LOOK_MS, look));
        look();
      });
    },
    /** This window holds nothing more (its page is going). */
    close() { offAsk(); local.clear(); publish(); },
  };
}
export type Holders = ReturnType<typeof makeHolders>;

function safe<T>(f: () => T): T | null { try { return f(); } catch { return null; } }

/** A real window's. */
export const windowHoldEnv = (): HoldEnv => ({
  get: (k) => window.localStorage.getItem(k),
  set: (k, v) => window.localStorage.setItem(k, v),
  remove: (k) => window.localStorage.removeItem(k),
  keys: () => Array.from({ length: window.localStorage.length }, (_, i) => window.localStorage.key(i)).filter((k): k is string => k !== null),
  heard: (match, fn) => {
    const on = (e: StorageEvent) => { if (e.key && match(e.key)) fn(e.key); };
    window.addEventListener("storage", on);
    return () => window.removeEventListener("storage", on);
  },
  every: (ms, fn) => { const h = window.setInterval(fn, ms); return () => window.clearInterval(h); },
  now: () => Date.now(),
  id: () => crypto.randomUUID(),
});

let one: Holders | null = null;
/** This window's holders (none outside a page). */
export function ideaHolders(): Holders | null {
  if (typeof window === "undefined") return null;
  if (!one) {
    one = makeHolders(windowHoldEnv());
    const h = one;
    window.addEventListener("pagehide", () => h.close());
  }
  return one;
}
