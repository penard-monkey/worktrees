/** Actions for an idea document, independent of the window hosting it. The
 * host owns the document and navigation; every write first saves that owner. */
import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { invoke, listen, remoteHost } from "../ipc";
import type { MainDocApi } from "../doc/MainDocument";
import type { Doc as SourceDoc } from "../doc/source";
import { ideaHolders } from "../doc/holders";
import { readUndo, splitStale, undoIds, undoRefusal, UNDO_KEY, type UndoRecord } from "./actrules";
import type { DocAct } from "../doc/DocParts";
import type { DocLite } from "../WorkspaceOverview";
import { relateCall, mergeCall, combineCall, splitCall, type Call } from "../doc/ideasrelate";
import { linkIdeaCall, unlinkIdeaCall, WS_CHANGED_KEY } from "../plans";
import { useArmed } from "../useArmed";
import { CombineAsk, PickIdea, RelatedStrip, SplitAsk, type Relation } from "./IdeaRelate";
import { PickWorkspace, WorkspaceStrip, type LinkedWs, type WsOption } from "./IdeaWorkspaces";

type Doc = SourceDoc & { kind: string };
type Selection = NonNullable<ReturnType<MainDocApi["selection"]>>;
export type IdeaDocTools = { acts: readonly DocAct[]; strips: ReactNode; dialogs: ReactNode };
export type IdeaActRequest = { id: string; act: "relate" | "merge"; n: number };
export type IdeaActsHost = {
  request?: IdeaActRequest | null;
  consumed?(n: number): void;
  api: RefObject<MainDocApi | null>;
  changed(): void;
};
export function useIdeaActs(p: IdeaActsHost & {
  id: string | null; rows: readonly DocLite[]; tick: number;
  open(id: string): void; workspace(id: string): void;
  /** An act left the person on `id`: as `open` where not given. */
  landed?(id: string): void;
}): IdeaDocTools {
  const id = remoteHost() === null ? p.id : null;
  const at = useRef(p); at.current = p;
  const [tick, setTick] = useState(0);
  const removeArm = useArmed<string>();
  const removeArmed = removeArm.armed === id && id !== null;
  const [busy, setBusy] = useState(false);
  const lock = useRef(false);
  const [notice, setNotice] = useState<string | null>(null);
  // The last act's Undo, shared with this machine's other windows (actrules.ts).
  const [undo, setUndoState] = useState<UndoRecord | null>(() => { try { return readUndo(window.localStorage.getItem(UNDO_KEY), Date.now()); } catch { return null; } });
  const setUndo = (u: UndoRecord | null) => {
    setUndoState(u);
    try { if (u) window.localStorage.setItem(UNDO_KEY, JSON.stringify(u)); else window.localStorage.removeItem(UNDO_KEY); } catch { /* this window still offers it */ }
  };
  /** A notice that outlives the move an act made (the [id] effect clears one). */
  const carry = useRef<string | null>(null);
  /** The act sent the host elsewhere: its own document is not re-read. */
  const moved = useRef(false);
  const [pick, setPick] = useState<"relate" | "merge" | "combine" | null>(null);
  const consumed = useRef(0);
  const [combine, setCombine] = useState<string[] | null>(null);
  const [split, setSplit] = useState<Selection | null>(null);
  const [wsPick, setWsPick] = useState<WsOption[] | null>(null);
  /** `plan`: a plan document (`kind: plan`). It reads and edits as any
   *  document; a workspace holds one as its plan, never as a linked idea. */
  const [data, setData] = useState<{ id: string; related: Relation[]; linked: LinkedWs[]; plan: boolean } | null>(null);
  const refresh = () => { setTick(n => n + 1); at.current.changed(); };
  const read = (key: string) => invoke<Doc>("idea_read", { id: key });
  const offerUndo = async (target: Doc, restore: string[], remove: Doc[]) => {
    const versions = await Promise.all(restore.map(async key => {
      const v = await invoke<{ version: string }[]>("idea_versions", { id: key });
      if (!v[0]) throw new Error("The saved version is missing. Use History to inspect this action.");
      return { id: key, version: v[0].version };
    }));
    const expected = [target, ...remove].map(d => ({ id: d.id, mtime: d.mtime_ms }));
    setUndo({ id: target.id, restore: versions, remove: remove.map(d => d.id), expected, at: Date.now() });
  };
  /** Offer Undo, then go to `to`: a failure to record the Undo says so there,
   *  and does not keep the person on an idea the act removed. */
  const offerThenGo = async (target: Doc, restore: string[], remove: Doc[], to: string) => {
    try { await offerUndo(target, restore, remove); } catch (e) { carry.current = String(e); }
    navigate(to);
    // Not moved (a pane window sends the survivor to main): say it here.
    if (carry.current && !moved.current) { setNotice(carry.current); carry.current = null; }
  };
  const call = <T,>(c: Call) => invoke<T>(c.cmd, c.args);
  /** Run an act: save this document first, and every pane, here or in another
   *  window, that holds one of `others` (holders.ts); then show what the act
   *  wrote into this document at once (MainDocApi.adopt). `rethrow`: the
   *  caller says the failure (a dialog), not the strip behind it. */
  const work = async <T,>(f: () => Promise<T>, o: { others?: readonly string[]; rethrow?: boolean } = {}): Promise<T | undefined> => {
    if (!id || lock.current) return;
    lock.current = true; setBusy(true); setNotice(null);
    try {
      if (at.current.api.current && !(await at.current.api.current.leave())) throw new Error("Save the document before this action.");
      const others = (o.others ?? []).filter(k => k !== id);
      if (others.length) { const why = await ideaHolders()?.drain(others) ?? null; if (why !== null) throw new Error(why); }
      if (at.current.id !== id) return;
      moved.current = false;
      const out = await f();
      if (!moved.current && at.current.id === id) {
        try { const d = await read(id); if (d.id === id) at.current.api.current?.adopt(d); } catch { /* removed: nothing to show */ }
      }
      refresh(); return out;
    } catch (e) { if (o.rethrow) throw e; if (at.current.id === id) setNotice(String(e)); }
    finally { lock.current = false; setBusy(false); }
  };
  useEffect(() => { setPick(null); setCombine(null); setSplit(null); setWsPick(null); setNotice(carry.current); carry.current = null; removeArm.disarm(); }, [id]);
  // Another window's act may offer its Undo here (a Merge done in a pane lands
  // on the idea this window shows).
  useEffect(() => {
    const on = (e: StorageEvent) => { if (e.key === UNDO_KEY) setUndoState(readUndo(e.newValue, Date.now())); };
    window.addEventListener("storage", on);
    return () => window.removeEventListener("storage", on);
  }, []);
  useEffect(() => { const r = p.request; if (id && r?.id === id && r.n !== consumed.current) { consumed.current = r.n; setPick(r.act); at.current.consumed?.(r.n); } }, [id, p.request]);
  useEffect(() => {
    if (!id) return;
    let gone = false;
    void Promise.all([read(id), invoke<Relation[]>("idea_related", { id }), invoke<{ workspaces: LinkedWs[] }>("idea_workspaces", { id })])
      .then(([doc, related, linked]) => {
        if (!gone) setData({ id, related, linked: linked.workspaces, plan: doc.kind === "plan" });
      }).catch(e => { if (!gone) setNotice(String(e)); });
    return () => { gone = true; };
  }, [id, tick, p.tick]);
  useEffect(() => {
    if (!id) return;
    const again = () => setTick(n => n + 1);
    const off = listen("ideas:changed", again);
    const storage = (e: StorageEvent) => { if (e.key === WS_CHANGED_KEY) again(); };
    window.addEventListener("focus", again); window.addEventListener("storage", storage);
    return () => { void off.then(f => f()).catch(() => {}); window.removeEventListener("focus", again); window.removeEventListener("storage", storage); };
  }, [id]);
  const here = data?.id === id ? data : null;
  const plan = here?.plan ?? false;
  const navigate = (key: string) => { if (at.current.id === id) { moved.current = true; (at.current.landed ?? at.current.open)(key); } };
  const wsChanged = () => { try { window.localStorage.setItem(WS_CHANGED_KEY, String(Date.now())); } catch { /* host refresh below */ } refresh(); };
  const assign = (w: string) => work(async () => { await call(linkIdeaCall(w, id!)); wsChanged(); setWsPick(null); });
  const pickWs = () => { void invoke<{ workspaces: WsOption[] }>("workspaces_list").then(v => { if (at.current.id === id) setWsPick(v.workspaces); }).catch(e => setNotice(String(e))); };
  const actOther = (other: string) => {
    const chosen = pick; setPick(null);
    if (chosen === "combine") { setCombine([id!, other]); return; }
    void work(async () => {
      if (chosen === "relate") await call(relateCall(id!, other));
      else {
        const [into, from] = await Promise.all([read(other), read(id!)]);
        const d = await call<Doc>(mergeCall(other, id!, { into: into.mtime_ms, from: from.mtime_ms }));
        await offerThenGo(d, [id!, other], [], d.id);
      }
    }, { others: chosen === "merge" ? [other] : [] });
  };
  const acts: DocAct[] = id ? [
    { label: "Relate…", testId: "ideas-relate", first: true, disabled: busy, run: () => setPick("relate") },
    { label: "Merge into…", testId: "ideas-merge", first: true, disabled: busy, run: () => setPick("merge") },
    { label: "Split selection…", testId: "ideas-split", first: true, keeps: true, disabled: busy, run: () => { const s = p.api.current?.selection(); if (s?.id === id) setSplit(s); else setNotice("Select text in Edit to split it into an idea."); } },
    { label: "Combine with…", testId: "ideas-combine", disabled: busy, run: () => setPick("combine") },
    { label: removeArmed ? "Remove this idea? Its text stays in History" : "Remove…", testId: "idea-action-remove", disabled: busy, stays: true, armed: removeArmed, run: () => {
      removeArm.confirm(id, () => { void work(async () => { await invoke("idea_remove", { id }); }); });
    } },
    ...(!plan ? [{ label: "Link to workspace…", testId: "ideas-link", disabled: busy, run: pickWs }] : []),
  ] : [];
  const strips = id && <>
    {notice && <div className="ix-notice" role="status" data-testid="idea-act-notice">{notice}</div>}
    {undo?.id === id && <div className="ix-notice"><button className="ix-btn" data-testid="ideas-undo" disabled={busy} onClick={() => void work(async () => {
      const why = await undoRefusal(undo, key => read(key).then(d => ({ id: d.id, mtime: d.mtime_ms, title: d.title }), () => null));
      if (why !== null) throw new Error(why);
      for (const key of undo.remove) await invoke("idea_remove", { id: key, expectedMtime: undo.expected.find(d => d.id === key)?.mtime });
      for (const v of undo.restore) await invoke("idea_restore", { id: v.id, version: v.version, expectedMtime: undo.expected.find(d => d.id === v.id)?.mtime });
      setUndo(null); if (undo.restore[0] && undo.restore[0].id !== id) navigate(undo.restore[0].id);
    }, { others: undoIds(undo) })}>Undo</button></div>}
    <RelatedStrip rels={here?.related ?? []} open={p.open} />
    {here && !plan && <WorkspaceStrip busy={busy} link={pickWs} workspaces={here.linked} showWs={p.workspace}
      unlinkWs={w => { void work(async () => { await call(unlinkIdeaCall(w.id, w.held)); wsChanged(); }); }} />}
  </>;
  const dialogs = <>
    {pick && id && <PickIdea key={`${id}/${pick}`} title={pick === "merge" ? "Merge this idea into…" : pick === "combine" ? "Combine with…" : "Relate to…"}
      rows={p.rows} exclude={id}
      confirm={pick === "merge" ? r => `“${p.rows.find(x => x.id === id)?.title}” leaves the list and is merged into “${r.title}”. Both versions are kept in History.` : undefined}
      act={r => actOther(r.id!)} close={() => setPick(null)} />}
    {combine && <CombineAsk titles={combine.map(key => p.rows.find(r => r.id === key)?.title ?? "Untitled")} close={() => setCombine(null)} act={title => { const ids = combine; setCombine(null); void work(async () => {
      const d = await call<Doc>(combineCall(ids, title)); await offerThenGo(d, ids, [d], d.id);
    }, { others: ids }); }} />}
    {split && <SplitAsk preview={split.text} close={() => setSplit(null)} act={o => { const s = split; setSplit(null); void work(async () => {
      const d = await read(id!);
      const stale = splitStale(s, id!, d.content); if (stale) throw new Error(stale);
      const out = await call<{ new: Doc; source: Doc }>(splitCall(id!, s.start, s.end, o.extract, d.mtime_ms, o.title));
      await offerUndo(out.source, o.extract ? [] : [id!], [out.new]);
    }); }} />}
    {wsPick && <PickWorkspace title="Link to workspace" rows={wsPick} close={() => setWsPick(null)}
      status={w => w.ideas.includes(id!) ? "Already linked" : null}
      act={w => { void assign(w); }} create={async name => { await work(async () => {
        const v = await invoke<{ created_id: string }>("workspace_create", { name });
        await call(linkIdeaCall(v.created_id, id!)); wsChanged();
      }); }} />}
  </>;
  return { acts, strips, dialogs };
}
