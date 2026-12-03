/** A workspace's linked ideas' conversations (docs/proposals/ideas-and-workspaces.md,
 *  slice 1): the owner's "reference" decision of 2026-12-01. A conversation
 *  about an idea shows in EVERY workspace that links the idea, beside the
 *  workspace's own chats, with its live state, and opens in the Ideas window,
 *  where it lives. Never copied, never moved; console only.
 *
 *  `workspace_idea_conversations` says which, per workspace; `ideas:sessions`
 *  (the Ideas window's push) says how each stands now. */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke, listen } from "./ipc";
import { stateOf, type ConvState, type DeskEv } from "./desk";

/** One conversation as `workspace_idea_conversations` answers it. */
export type IdeaConvRec = { id: string; title: string; started: string; session: string; state: ConvState; owner: string };
export type WsIdeaRec = { idea: string; held: string; title: string; conversations: IdeaConvRec[] };

/** One row: a conversation of a linked idea, as a workspace lists it. */
export type IdeaConvRow = {
  /** The live idea (what the Ideas window opens) and the record that holds
   *  it (an id merged into the idea, or the idea). */
  idea: string;
  owner: string;
  ideaTitle: string;
  conv: string;
  title: string;
  started: string;
  session: string;
  state: ConvState;
  live: boolean;
};

const RANK: Record<ConvState, number> = { waiting: 0, busy: 1, running: 2, ended: 3 };
const at = (iso: string) => { const t = Date.parse(iso); return Number.isNaN(t) ? 0 : t; };
/** When it started, as epoch seconds: the only time its record keeps. */
export const ideaConvAt = (r: IdeaConvRow): number => Math.floor(at(r.started) / 1000);

/** The rows, what needs a person first, then what runs, then the ended ones;
 *  the newest first within each. A conversation is listed once, by its owner
 *  and id, whichever linked idea named it first. */
export function ideaConvRows(ideas: readonly WsIdeaRec[], ev: DeskEv | null): IdeaConvRow[] {
  const seen = new Set<string>();
  const out: IdeaConvRow[] = [];
  for (const i of ideas) for (const c of i.conversations) {
    const key = `${c.owner}/${c.id}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const state = stateOf(c, ev);
    out.push({ idea: i.idea, owner: c.owner || i.idea, ideaTitle: i.title, conv: c.id, title: c.title, started: c.started, session: c.session, state, live: state !== "ended" });
  }
  return out.sort((a, b) => RANK[a.state] - RANK[b.state] || at(b.started) - at(a.started) || (a.conv < b.conv ? 1 : -1));
}

/** The ended ones a short list keeps beside the live ones (`wschats.ts`'s
 *  CLOSED_SHOWN, for the same reason). */
export const IDEA_CLOSED_SHOWN = 3;
/** What the nav's Chats card and the overview's Chats card list: every live
 *  one, then three ended; with a filter, every one whose idea or title
 *  matches. `rest`: there are more. */
export function ideaNavRows(rows: readonly IdeaConvRow[], q = ""): { rows: IdeaConvRow[]; rest: boolean } {
  if (q) return { rows: rows.filter((r) => ideaConvMatches(r, q)), rest: false };
  const open = rows.filter((r) => r.live), ended = rows.filter((r) => !r.live);
  return { rows: [...open, ...ended.slice(0, IDEA_CLOSED_SHOWN)], rest: ended.length > IDEA_CLOSED_SHOWN };
}
export const ideaConvMatches = (r: IdeaConvRow, q: string): boolean =>
  r.title.toLowerCase().includes(q) || r.ideaTitle.toLowerCase().includes(q);

export const IDEA_STATE_WORDS: Record<ConvState, string> = { running: "open", busy: "working", waiting: "waiting on you", ended: "ended" };
/** A row's tooltip: what it is, how it stands, and where a click takes it. */
export const ideaConvTitle = (r: IdeaConvRow): string =>
  `${r.title} — a conversation about the idea “${r.ideaTitle}” · ${IDEA_STATE_WORDS[r.state]} · opens in the Ideas window`;

/** Counted with a workspace's chats wherever a count stands beside its list:
 *  the header's "N chats live", the nav card's "N live", the Chats tab's
 *  filter and the overview's "All N". The words that add them say so. */
export const liveIdeaConvs = (rows: readonly IdeaConvRow[]): number => rows.filter((r) => r.live).length;

export type IdeaConvsLive = {
  rows(ws: string): IdeaConvRow[];
  /** Whether the workspace's answer is in. */
  has(ws: string): boolean;
  refresh(ws: string): Promise<void>;
};

/** Each workspace's linked ideas' conversations, read when the list of
 *  workspaces (or what they link: `also`) changes, when an idea conversation
 *  starts or ends anywhere (`ideas:sessions`' live set), and on focus. */
export function useIdeaConvs(on: boolean, ids: readonly string[], also: unknown): IdeaConvsLive {
  const [lists, setLists] = useState<Record<string, WsIdeaRec[]>>({});
  const [ev, setEv] = useState<DeskEv | null>(null);
  const seq = useRef<Record<string, number>>({});
  const refresh = useCallback(async (id: string) => {
    const n = (seq.current[id] ?? 0) + 1;
    seq.current[id] = n;
    try {
      const r = await invoke<{ ideas: WsIdeaRec[] }>("workspace_idea_conversations", { id });
      if (seq.current[id] === n) setLists((l) => ({ ...l, [id]: r.ideas }));
    } catch {
      // A workspace removed meanwhile, or an older engine without the row:
      // it lists none. Its own chats say what went wrong with them.
      if (seq.current[id] === n) setLists((l) => ({ ...l, [id]: [] }));
    }
  }, []);
  useEffect(() => {
    if (!on) { setEv(null); setLists({}); return; }
    const un = listen<DeskEv>("ideas:sessions", (e) => { if (e.payload) setEv(e.payload); });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, [on]);
  const key = ids.join(",");
  const liveKey = (ev?.live ?? []).join(",");
  useEffect(() => {
    if (!on) return;
    for (const id of key ? key.split(",") : []) void refresh(id);
  }, [on, key, liveKey, also, refresh]);
  useEffect(() => {
    if (!on) return;
    const again = () => { for (const id of key ? key.split(",") : []) void refresh(id); };
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [on, key, refresh]);
  const rows = useMemo(() => {
    const out: Record<string, IdeaConvRow[]> = {};
    for (const [id, l] of Object.entries(lists)) out[id] = ideaConvRows(l, ev);
    return out;
  }, [lists, ev]);
  return { rows: (id) => (on ? rows[id] ?? [] : []), has: (id) => id in lists, refresh };
}
