/** Ideas live over the nav, never in its grid track. Main owns the selection;
 * this module owns the list, its menus and the requests behind their buttons. */
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { invoke, listen } from "../ipc";
import { CtxMenu } from "../CtxMenu";
import { useEscape } from "../useEscape";
import { IdeaGlyph } from "../IdeaConv";
import { stateOf, type ConvState, type DeskEv } from "../desk";
import type { DragItem } from "../navdrag";
import type { WsDef, WsList } from "../workspaces";
import { WS_CHANGED_KEY, ideaOntoWorkspace, linkIdeaCall } from "../plans";
import { combineCall, nextSelection } from "../doc/ideasrelate";
import { openTo } from "./opento";
import type { Doc } from "../doc/source";
import "./drawer.css";

type Problem = "no-id" | "bad-id" | "duplicate-id" | "too-large" | "not-text" | "unreadable";
type Idea = { id: string | null; title: string; file: string; mtime_ms: number; kind?: "idea" | "plan"; problem?: Problem };
type Listing = { ideas: Idea[]; skipped: string[]; dir?: string };
type Sessions = DeskEv & { idea_of?: Record<string, string> };
const problems: Record<Problem, string> = {
  "no-id": "Made by hand. Adopt it to open it here.", "bad-id": "Its id is not valid. Fix or remove the id line by hand.",
  "duplicate-id": "Another file carries this id. Fix one copy by hand.", "too-large": "Too large to open (over 8 MB).",
  "not-text": "Not UTF-8 text.", unreadable: "Could not be read.",
};
const age = (ms: number) => {
  const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
  return s < 60 ? "now" : s < 3600 ? `${Math.floor(s / 60)}m` : s < 86400 ? `${Math.floor(s / 3600)}h` : `${Math.floor(s / 86400)}d`;
};

type Props = {
  style: CSSProperties;
  workspaces: readonly WsDef[];
  workspacesRead(list: WsList): void;
  action(id: string, act: "relate" | "merge"): void;
  openId: string | null;
  close(): void;
  create: boolean;
  consumed(): void;
  /** Drain the one editor before a mutation; no id means any open document. */
  ready(id?: string): Promise<boolean>;
  /** Open a document: in workspace `ws` (its Ideas tab) when given, else on
   *  its own. */
  open(id: string, startIn?: "edit" | "title", ws?: string): Promise<boolean>;
  /** Workspace ids, the most recently shown first. */
  recent?(): readonly string[];
  window(id: string): Promise<string | null>;
  arm(e: React.PointerEvent, item: DragItem): void;
  /** Pop the idea out into a window of its own (pane.rs), or bring its window
   *  forward when it is out; false when it could not (the open idea is not
   *  saved). Absent: no pop-out (the beta, a paired host). */
  popOut?(id: string): Promise<boolean>;
  /** Is the idea out in a window of its own? */
  popped?(id: string): boolean;
};

/** A named action field inside the drawer; it owns Escape above the drawer. */
function NameAsk(props: { label: string; initial: string; busy: boolean; close(): void; submit(title: string): void }) {
  const [name, setName] = useState(props.initial);
  const input = useRef<HTMLInputElement>(null);
  useEscape(props.close);
  useEffect(() => { input.current?.focus({ preventScroll: true }); input.current?.select(); }, []);
  return <form className="idraw-ask" aria-label={props.label} onSubmit={(e) => { e.preventDefault(); props.submit(name); }}>
    <label>{props.label}<input ref={input} data-testid="drawer-name-input" value={name} onChange={(e) => setName(e.target.value)} disabled={props.busy} /></label>
    {props.label.startsWith("Combine") && <p>The selected ideas become one. Their original versions stay in History.</p>}
    <div><button className="ctrl sm" type="button" onClick={props.close} disabled={props.busy}>Cancel</button><button className="ctrl sm" disabled={props.busy} type="submit">{props.label.startsWith("Combine") ? "Combine" : "Rename"}</button></div>
  </form>;
}

export function IdeasDrawer(props: Props) {
  const root = useRef<HTMLElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const at = useRef(props); at.current = props;
  const [listing, setListing] = useState<Listing | null>(null);
  const [sessions, setSessions] = useState<Sessions | null>(null);
  const [query, setQuery] = useState("");
  const [all, setAll] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const acting = useRef(false);
  const mounted = useRef(true);
  const [selected, setSelected] = useState<string[]>([]);
  const [menu, setMenu] = useState<{ idea: Idea; x: number; y: number; link: boolean; remove: boolean } | null>(null);
  const [ask, setAsk] = useState<{ kind: "rename"; idea: Idea } | { kind: "combine"; ids: string[] } | null>(null);
  const refreshSeq = useRef(0);
  const refresh = useCallback(async () => {
    const n = ++refreshSeq.current;
    try {
      const [list, workspaces] = await Promise.all([invoke<Listing>("ideas_list"), invoke<WsList>("workspaces_list")]);
      if (!mounted.current || n !== refreshSeq.current) return;
      setListing(list); at.current.workspacesRead(workspaces);
      setSelected((cur) => cur.filter((id) => list.ideas.some((i) => i.id === id && !i.problem)));
    } catch (e) { if (mounted.current && n === refreshSeq.current) setNotice(`Could not list ideas: ${String(e)}`); }
  }, []);
  useEscape(props.close);
  useEffect(() => {
    mounted.current = true;
    void refresh();
    search.current?.focus({ preventScroll: true });
    const changed = listen("ideas:changed", () => void refresh());
    const state = listen<Sessions>("ideas:sessions", (e) => { if (e.payload) setSessions(e.payload); });
    const focus = () => void refresh();
    const storage = (e: StorageEvent) => { if (e.key === WS_CHANGED_KEY) void refresh(); };
    const outside = (e: PointerEvent) => {
      if (e.target instanceof Element && !root.current?.contains(e.target) && !e.target.closest('[data-testid="ideas-rail"], .ctxmenu, .menu-catch')) at.current.close();
    };
    window.addEventListener("focus", focus); window.addEventListener("storage", storage);
    document.addEventListener("pointerdown", outside, true);
    return () => {
      mounted.current = false;
      changed.then((f) => f()).catch(() => {}); state.then((f) => f()).catch(() => {});
      window.removeEventListener("focus", focus); window.removeEventListener("storage", storage);
      document.removeEventListener("pointerdown", outside, true);
    };
  }, [refresh]);
  const act = async (run: () => Promise<void>) => {
    if (acting.current) return;
    acting.current = true; setBusy(true); setNotice(null);
    try { await run(); }
    catch (e) { if (mounted.current) setNotice(String(e)); }
    finally { acting.current = false; if (mounted.current) { setBusy(false); void refresh(); } }
  };
  const pick = async (id: string, keep: boolean, startIn?: "edit" | "title", ws?: string) => {
    if (await at.current.open(id, startIn, ws)) { if (!keep) at.current.close(); }
    else if (mounted.current) setNotice("The open document has text that is not saved. Keep yours or reload it first.");
  };
  /** Where a row goes (opento.ts): into its workspace, the list closing as
   *  the person goes there (⌥ keeps it); linked to none, on its own, and the
   *  list stays until the person closes it. */
  const home = (i: Idea) => i.id ? openTo(i.id, props.workspaces, props.recent?.() ?? []) : null;
  const go = (i: Idea, alt: boolean) => { const to = home(i); return pick(i.id!, !to || alt, undefined, to?.ws); };
  const make = () => act(async () => {
    if (!(await at.current.ready())) { setNotice("Save or reload the open document first."); return; }
    const d = await invoke<Doc>("idea_create", { title: null });
    setQuery(""); await pick(d.id, true, "title");
  });
  const auto = useRef(false);
  useEffect(() => {
    if (!props.create) { auto.current = false; return; }
    if (auto.current) return;
    auto.current = true; at.current.consumed(); void make();
    // The request, not refreshed props, triggers one creation.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.create]);
  const opensIn = (i: Idea) => {
    const to = home(i), name = to && props.workspaces.find((w) => w.id === to.ws)?.name;
    return name ? `Open it in ${name}${to.also ? ` (of ${to.also + 1} linked: the one used last, else the first)` : ""}; ⌥ keeps the list open` : "Open it; the list stays open";
  };
  const linked = (i: Idea) => props.workspaces.filter((w) => !!i.id && (w.plan === i.id || w.ideas?.includes(i.id)));
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return [...(listing?.ideas ?? [])].sort((a, b) => b.mtime_ms - a.mtime_ms).filter((i) => !q || i.title.toLowerCase().includes(q));
  }, [listing, query]);
  const dots = useMemo(() => {
    const out = new Map<string, ConvState>(), rank: Record<ConvState, number> = { ended: 0, running: 1, busy: 2, waiting: 3 };
    for (const [session, idea] of Object.entries(sessions?.idea_of ?? {})) {
      const state = stateOf({ session, state: "ended" }, sessions);
      if (rank[state] > rank[out.get(idea) ?? "ended"]) out.set(idea, state);
    }
    return out;
  }, [sessions]);
  const menuAt = (i: Idea, x: number, y: number) => setMenu({ idea: i, x, y, link: false, remove: false });
  const rows = (items: Idea[], scope: string) => <ul data-scope={scope}>
    {items.map((i) => <li key={i.file} data-testid="drawer-idea" data-idea={i.id ?? undefined} data-problem={i.problem} className={i.id && i.id === props.openId ? "on" : selected.includes(i.id ?? "") ? "selected" : ""}
      onContextMenu={(e) => { if (i.id && !i.problem) { e.preventDefault(); menuAt(i, e.clientX, e.clientY); } }}>
      <div className="idraw-row">
        {i.id && !i.problem ? <button className="idraw-open" data-testid="drawer-row-open" data-drag-handle="" title={`${opensIn(i)}${i.kind === "plan" ? "" : "; drag onto a workspace to link"}. ⌘/Shift selects.`}
          // A plan document is not linked as an idea: it opens, and does not drag.
          onPointerDown={i.kind === "plan" ? undefined : (e) => props.arm(e, { kind: "idea", id: i.id!, title: i.title })}
          onClick={(e) => {
            if (e.metaKey || e.ctrlKey || e.shiftKey) setSelected((cur) => nextSelection(cur, i.id!, { toggle: e.metaKey || e.ctrlKey, range: e.shiftKey }, items.flatMap((x) => x.id && !x.problem ? [x.id] : []), cur[cur.length - 1] ?? props.openId));
            else { setSelected([]); void go(i, e.altKey); }
          }}>
          <span className="idraw-open-in"><IdeaGlyph state={dots.get(i.id) ?? "ended"} /><span className="idraw-title">{i.title || "Untitled"}</span>{i.id && props.popped?.(i.id) && <span className="row-popped" data-testid="drawer-idea-popped" title="In its own window" aria-label="in its own window">⇱</span>}{i.kind === "plan" && <span className="idraw-meta">plan</span>}<span className="idraw-age">{age(i.mtime_ms)}</span></span>
        </button> : <div className="idraw-open"><span className="idraw-open-in"><span className="idraw-title">{i.title || i.file}</span><span className="idraw-age">{age(i.mtime_ms)}</span></span></div>}
        {i.id && !i.problem && <button className="icon-btn" data-testid="drawer-row-menu" title="Idea menu" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); menuAt(i, r.right, r.bottom); }}>⋯</button>}
      </div>
      {linked(i).length > 0 && <p className="idraw-linked">{linked(i).map((w, n) => <span key={w.id}>{n > 0 && " · "}{w.id === home(i)?.ws && linked(i).length > 1
        ? <span className="idraw-opens" data-testid="drawer-opens-in" data-ws={w.id} title="Opens here: of its workspaces, the one used last, else the first">{w.name} ←</span> : w.name}</span>)}</p>}
      {i.problem && <div className="idraw-problem"><span>{problems[i.problem]}</span>{i.problem === "no-id" && <button className="ctrl sm" disabled={busy} onClick={() => void act(async () => {
        if (!(await at.current.ready())) { setNotice("Save or reload the open document first."); return; }
        const d = await invoke<Doc>("idea_adopt", { file: i.file, expectedMtime: i.mtime_ms }); await pick(d.id, true);
      })}>Adopt</button>}</div>}
    </li>)}
  </ul>;
  const wsLite = props.workspaces.map((w) => ({ id: w.id, ideas: w.ideas ?? [] }));
  return <aside ref={root} className="ideas-drawer" style={props.style} data-testid="ideas-drawer" aria-label="Ideas">
    <header><h2>Ideas</h2><button className="ctrl sm" data-testid="drawer-new" disabled={busy} onClick={() => void make()}>New idea</button><button className="icon-btn" aria-label="Close Ideas" onClick={props.close}>×</button></header>
    <input ref={search} className="idraw-search" data-testid="drawer-search" type="search" placeholder="Search ideas…" value={query} onChange={(e) => setQuery(e.target.value)} />
    {notice && <p className="idraw-notice" role="status">{notice}</p>}
    {selected.length > 0 && <div className="idraw-selection"><span>{selected.length} selected</span>{selected.length > 1 && <button className="ctrl sm" disabled={busy} onClick={() => setAsk({ kind: "combine", ids: selected })}>Combine…</button>}<button className="ctrl sm" onClick={() => setSelected([])}>Clear</button></div>}
    {ask && <NameAsk key={ask.kind === "rename" ? ask.idea.id : "combine"} label={ask.kind === "combine" ? `Combine ${ask.ids.length} ideas` : "Rename idea"} initial={ask.kind === "rename" ? ask.idea.title : "Combined idea"} busy={busy} close={() => setAsk(null)} submit={(title) => void act(async () => {
      if (!(await at.current.ready())) { setNotice("Save or reload the open document first."); return; }
      if (ask.kind === "rename") { const d = await invoke<Doc>("idea_read", { id: ask.idea.id }); await invoke("idea_rename", { id: d.id, title, expectedMtime: d.mtime_ms }); }
      else { const c = combineCall(ask.ids, title); const d = await invoke<Doc>(c.cmd, c.args); setSelected([]); await pick(d.id, true); }
      setAsk(null);
    })} />}
    <div className="idraw-scroll">
      <h3>Not linked</h3>
      {!listing ? <p className="idraw-empty">Reading ideas…</p> : shown.filter((i) => linked(i).length === 0).length === 0 ? <p className="idraw-empty">{query ? "No unlinked idea matches." : "No unlinked ideas."}</p> : rows(shown.filter((i) => linked(i).length === 0), "unlinked")}
      <button className="idraw-all" data-testid="drawer-all" aria-expanded={all || !!query} onClick={() => setAll((v) => !v)}>All ideas{listing ? ` (${listing.ideas.length})` : ""} {all || query ? "▾" : "▸"}</button>
      {(all || !!query) && rows(shown, "all")}
      {listing?.skipped.length ? <p className="idraw-empty">Not documents: {listing.skipped.join(", ")}</p> : null}
    </div>
    {menu && createPortal(<CtxMenu x={menu.x} y={menu.y} onClose={() => setMenu(null)}>
      {menu.link ? <>
        <p className="idraw-menu-head">Link to workspace</p>
        {props.workspaces.map((w) => {
          const onto = wsLite.find((x) => x.id === w.id) ?? null;
          const allowed = ideaOntoWorkspace(menu.idea.id!, onto);
          return <button key={w.id} className="pop-item" data-testid="drawer-link-workspace" disabled={!allowed || busy} onClick={() => void act(async () => {
            const c = linkIdeaCall(w.id, menu.idea.id!); await invoke(c.cmd, c.args);
            try { localStorage.setItem(WS_CHANGED_KEY, String(Date.now())); } catch {}
            setMenu(null);
          })}>{w.name}{!allowed ? " · linked or unavailable" : ""}</button>;
        })}
      </> : <>
        <button className="pop-item" data-testid="drawer-menu-open" onClick={() => { void go(menu.idea, false); setMenu(null); }}>{home(menu.idea) ? `Open in ${props.workspaces.find((w) => w.id === home(menu.idea)?.ws)?.name ?? "its workspace"}` : "Open"}</button>
        {props.popOut && <button className="pop-item" data-testid="drawer-menu-pop-out" title="Open this idea in a window of its own"
          // As a pick: the drawer closes once it is out.
          onClick={() => { const id = menu.idea.id!; setMenu(null); void at.current.popOut?.(id).then((ok) => { if (ok) at.current.close(); else if (mounted.current) setNotice("The open document has text that is not saved. Keep yours or reload it first."); }); }}>{props.popped?.(menu.idea.id!) ? "Show its window" : "Pop out"}</button>}
        <button className="pop-item" data-testid="drawer-menu-rename" onClick={() => { setAsk({ kind: "rename", idea: menu.idea }); setMenu(null); }}>Rename…</button>
        <button className="pop-item" data-testid="drawer-menu-relate" onClick={() => { const id = menu.idea.id!; setMenu(null); props.action(id, "relate"); }}>Relate…</button>
        <button className="pop-item" data-testid="drawer-menu-merge" onClick={() => { const id = menu.idea.id!; setMenu(null); props.action(id, "merge"); }}>Merge into…</button>
        {menu.idea.kind !== "plan" && <button className="pop-item" data-testid="drawer-menu-link" onClick={() => setMenu({ ...menu, link: true })}>Link to workspace…</button>}
        <button className="pop-item" onClick={() => void act(async () => { if (!(await at.current.ready(menu.idea.id!))) return; const why = await at.current.window(menu.idea.id!); if (why) setNotice(why); setMenu(null); })}>Open in Ideas window</button>
        <button className="pop-item" data-testid={menu.remove ? "drawer-confirm-remove" : "drawer-menu-remove"} disabled={busy} onClick={() => {
          if (!menu.remove) { setMenu({ ...menu, remove: true }); return; }
          void act(async () => { if (!(await at.current.ready(menu.idea.id!))) { setNotice("Save or reload the open idea first."); return; } const d = await invoke<Doc>("idea_read", { id: menu.idea.id }); await invoke("idea_remove", { id: d.id, expectedMtime: d.mtime_ms }); setMenu(null); });
        }}>{menu.remove ? "Remove — original stays in History" : "Remove…"}</button>
      </>}
    </CtxMenu>, document.body)}
  </aside>;
}
