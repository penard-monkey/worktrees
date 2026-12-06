/** Actions for an idea document, independent of the window hosting it. The
 * host owns the document and navigation; every write first saves that owner. */
import { useCallback, useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { invoke, listen, remoteHost } from "../ipc";
import type { MainDocApi } from "../doc/MainDocument";
import type { Doc as SourceDoc } from "../doc/source";
import { ideaHolders } from "../doc/holders";
import { readUndo, splitStale, undoIds, undoRefusal, UNDO_KEY, type UndoRecord } from "./actrules";
import type { DocAct } from "../doc/DocParts";
import type { DocLite } from "../WorkspaceOverview";
import { relateCall, mergeCall, combineCall, splitCall, type Call } from "../doc/ideasrelate";
import { addIdeasCall, addProjectCall, agentFor, fromPlanCall, itemPlace, launchCall, linkIdeaCall, linkPlaceCall, makePlanCall, missingPlaces, placeOntoItem, projectOntoPlan, removeIdeaCall, setPlanCall, startCall, unlinkIdeaCall, WS_CHANGED_KEY, type Activity, type MainAsk, type PlanView, type Snap, type StartDone, type WorkItem } from "../plans";
import { StartReview, PickPlace } from "../StartWork";
import { useNavDrag } from "../navdrag";
import { useArmed } from "../useArmed";
import { useGone } from "../useGone";
import { CombineAsk, PickIdea, RelatedStrip, SplitAsk, type Relation } from "./IdeaRelate";
import { PickProject, PickWorkspace, PlanPanel, PlanStrip, type LinkedWs, type RegProject, type WsOption } from "./PlanPanel";

type Doc = SourceDoc & { kind: string };
type Selection = NonNullable<ReturnType<MainDocApi["selection"]>>;
export type IdeaDocTools = { acts: readonly DocAct[]; strips: ReactNode; dialogs: ReactNode };
export type IdeaActRequest = { id: string; act: "relate" | "merge"; n: number };
export type IdeaActsHost = {
  request?: IdeaActRequest | null;
  consumed?(n: number): void;
  api: RefObject<MainDocApi | null>;
  defaults: { provider: string; models: Record<string, string | undefined> };
  ask(a: MainAsk): void;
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
  const [pick, setPick] = useState<"relate" | "merge" | "combine" | "add" | null>(null);
  const consumed = useRef(0);
  const [combine, setCombine] = useState<string[] | null>(null);
  const [split, setSplit] = useState<Selection | null>(null);
  const [projects, setProjects] = useState<RegProject[] | null>(null);
  const [wsPick, setWsPick] = useState<WsOption[] | null>(null);
  const [review, setReview] = useState<WorkItem | null>(null);
  const [place, setPlace] = useState<WorkItem | null>(null);
  const [data, setData] = useState<{ id: string; related: Relation[]; linked: LinkedWs[]; plan: PlanView | null } | null>(null);
  const [snap, setSnap] = useState<Snap>(null);
  const [activity, setActivity] = useState<Activity>({ busy: new Set(), waiting: new Set() });
  const seq = useRef(0);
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
  useEffect(() => { setPick(null); setCombine(null); setSplit(null); setProjects(null); setWsPick(null); setReview(null); setPlace(null); setNotice(carry.current); carry.current = null; removeArm.disarm(); }, [id]);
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
      .then(async ([doc, related, linked]) => {
        const plan = doc.kind === "plan" ? await invoke<PlanView>("plan_read", { id }) : null;
        if (!gone) setData({ id, related, linked: linked.workspaces, plan });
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
  const plan = here?.plan ?? null;
  const listPlaces = useCallback(async () => {
    const n = ++seq.current;
    const s = await invoke<Snap>("list_workspace");
    if (n === seq.current) setSnap(s);
  }, []);
  useEffect(() => {
    if (!plan) { ++seq.current; setSnap(null); return; }
    void listPlaces().catch(e => setNotice(String(e)));
    const offs = [listen("places:changed", () => { void listPlaces().catch(() => {}); }),
      listen<{ busy: string[]; waiting: string[] }>("sessions:busy", e => setActivity({ busy: new Set(e.payload.busy), waiting: new Set(e.payload.waiting) }))];
    return () => { ++seq.current; for (const off of offs) void off.then(f => f()).catch(() => {}); };
  }, [!!plan, id, listPlaces]);
  const gone = useGone(plan ? missingPlaces(plan.work, plan.work_states, snap) : [], listPlaces);
  const navigate = (key: string) => { if (at.current.id === id) { moved.current = true; (at.current.landed ?? at.current.open)(key); } };
  const wsChanged = () => { try { window.localStorage.setItem(WS_CHANGED_KEY, String(Date.now())); } catch { /* host refresh below */ } refresh(); };
  const freshItem = async (item: WorkItem) => {
    const v = await invoke<PlanView>("plan_read", { id });
    const fresh = v.work?.find(w => w.line === item.line && w.title === item.title);
    if (!fresh || JSON.stringify(fresh) !== JSON.stringify(item)) throw new Error("This work item changed. Close this dialog and review it again.");
    return v;
  };
  const mutatePlan = (f: (mtime: number) => Call) => work(async () => { const d = await read(id!); await call(f(d.mtime_ms)); });
  const assign = (w: string) => work(async () => { await call(plan ? setPlanCall(w, id) : linkIdeaCall(w, id!)); wsChanged(); setWsPick(null); });
  const pickWs = () => { void invoke<{ workspaces: WsOption[] }>("workspaces_list").then(v => { if (at.current.id === id) setWsPick(v.workspaces); }).catch(e => setNotice(String(e))); };
  const pickProject = () => { void invoke<{ projects: RegProject[] }>("cross_project_status").then(v => { if (at.current.id === id) setProjects(v.projects); }).catch(e => setNotice(String(e))); };
  type PlanDrag = { kind: "project"; root: string } | { kind: "place"; root: string; slug: string };
  type PlanDrop = { kind: "project"; root: string } | { kind: "work"; item: WorkItem; root: string; slug: string };
  const scrollRef = useRef<HTMLElement | null>(null);
  const { drag, arm } = useNavDrag<PlanDrop, PlanDrag>({
    scrollRef,
    resolve: (item, x, y) => {
      if (!plan || busy) return null;
      const el = document.elementFromPoint(x, y);
      if (item.kind === "project") return el?.closest(`[data-drop-plan-projects="${id}"]`) && projectOntoPlan(item.root, plan) ? item : null;
      const line = Number(el?.closest<HTMLElement>("[data-drop-work]")?.dataset.dropWork);
      const w = plan.work?.find(w => w.line === line), state = plan.work_states.find(w => w.line === line);
      return w && placeOntoItem(item.root, item.slug, w, itemPlace(w, state, snap, activity, gone), snap) ? { kind: "work", item: w, root: item.root, slug: item.slug } : null;
    },
    commit: (_, target) => {
      if (!target) return;
      if (target.kind === "project") { setProjects(null); void mutatePlan(m => addProjectCall(id!, target.root, m)); }
      else { setPlace(null); void work(async () => { const fresh = await freshItem(target.item); await call(linkPlaceCall(id!, target.item, target.root, target.slug, fresh.doc.mtime_ms)); }); }
    },
  });
  const actOther = (other: string) => {
    const chosen = pick; setPick(null);
    if (chosen === "combine") { setCombine([id!, other]); return; }
    void work(async () => {
      if (chosen === "add") { const d = await read(id!); await call(addIdeasCall(id!, [other], d.mtime_ms)); }
      else if (chosen === "relate") await call(relateCall(id!, other));
      else {
        const [into, from] = await Promise.all([read(other), read(id!)]);
        const d = await call<Doc>(mergeCall(other, id!, { into: into.mtime_ms, from: from.mtime_ms }));
        await offerThenGo(d, [id!, other], [], d.id);
      }
    }, { others: chosen === "merge" ? [other] : [] });
  };
  const makePlan = () => { void work(async () => { const d = await call<Doc>(makePlanCall([id!])); navigate(d.id); }); };
  const acts: DocAct[] = id ? [
    { label: "Relate…", testId: "ideas-relate", first: true, disabled: busy, run: () => setPick("relate") },
    { label: "Merge into…", testId: "ideas-merge", first: true, disabled: busy, run: () => setPick("merge") },
    { label: "Split selection…", testId: "ideas-split", first: true, keeps: true, disabled: busy, run: () => { const s = p.api.current?.selection(); if (s?.id === id) setSplit(s); else setNotice("Select text in Edit to split it into an idea."); } },
    { label: "Combine with…", testId: "ideas-combine", disabled: busy, run: () => setPick("combine") },
    ...(!plan ? [{ label: "Make a plan", testId: "idea-action-plan", disabled: busy, run: makePlan }] : []),
    { label: removeArmed ? "Remove this idea? Its text stays in History" : "Remove…", testId: "idea-action-remove", disabled: busy, stays: true, armed: removeArmed, run: () => {
      removeArm.confirm(id, () => { void work(async () => { await invoke("idea_remove", { id }); }); });
    } },
    { label: "Link to workspace…", testId: "ideas-link", disabled: busy, run: pickWs },
  ] : [];
  const panel = plan && <PlanPanel view={plan} busy={busy} projectsHot={drag?.target?.kind === "project"} ideasHot={false} workHot={drag?.target?.kind === "work" ? drag.target.item.line : null} snap={snap} activity={activity} gone={gone}
    bringProject={name => { void work(async () => { p.ask({ act: "project", plan: id!, name }); }); }}
    review={setReview} linkPlace={setPlace} showPlace={(root, slug) => p.ask({ act: "place", root, slug })}
    openIdea={p.open} removeIdea={idea => { void mutatePlan(mtime => removeIdeaCall(id!, idea, mtime)); }} addIdea={() => setPick("add")} addProject={pickProject}
    makeWorkspace={() => { void work(async () => { const v = await call<{ id: string }>(fromPlanCall(id!)); wsChanged(); if (at.current.id === id) p.workspace(v.id); }); }}
    openWorkspace={p.workspace} linkWorkspace={pickWs} gotoLine={line => p.api.current?.gotoLine(line)} />;
  const strips = id && <>
    {notice && <div className="ix-notice" role="status" data-testid="idea-act-notice">{notice}</div>}
    {undo?.id === id && <div className="ix-notice"><button className="ix-btn" data-testid="ideas-undo" disabled={busy} onClick={() => void work(async () => {
      const why = await undoRefusal(undo, key => read(key).then(d => ({ id: d.id, mtime: d.mtime_ms, title: d.title }), () => null));
      if (why !== null) throw new Error(why);
      for (const key of undo.remove) await invoke("idea_remove", { id: key, expectedMtime: undo.expected.find(d => d.id === key)?.mtime });
      for (const v of undo.restore) await invoke("idea_restore", { id: v.id, version: v.version, expectedMtime: undo.expected.find(d => d.id === v.id)?.mtime });
      setUndo(null); if (undo.restore[0] && undo.restore[0].id !== id) navigate(undo.restore[0].id);
    }, { others: undoIds(undo) })}>Undo</button></div>}
    <RelatedStrip rels={here?.related.filter(r => r.how !== "planned-in" && r.how !== "plan-of") ?? []} open={p.open} />
    {panel || <PlanStrip plans={here?.related.filter(r => r.how === "planned-in") ?? []} sources={1} busy={busy} open={p.open}
      make={makePlan}
      link={pickWs} workspaces={here?.linked ?? null} showWs={p.workspace} unlinkWs={w => { void work(async () => { await call(unlinkIdeaCall(w.id, w.held)); wsChanged(); }); }} />}
  </>;
  const dialogs = <>
    {pick && id && <PickIdea key={`${id}/${pick}`} title={pick === "add" ? "Add an idea to the plan" : pick === "merge" ? "Merge this idea into…" : pick === "combine" ? "Combine with…" : "Relate to…"}
      rows={p.rows.filter(r => pick !== "add" || (r.kind !== "plan" && !plan?.ideas.some(i => i.id === r.id)))} exclude={id}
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
    {projects && plan && <PickProject rows={projects} skip={plan.project_states.flatMap(x => x.root ? [x.root] : [])} close={() => setProjects(null)} arm={(e, root) => arm(e, { kind: "project", root })} act={root => { setProjects(null); void mutatePlan(m => addProjectCall(id!, root, m)); }} />}
    {wsPick && <PickWorkspace title={plan ? "Link this plan to a workspace" : "Link to workspace"} rows={wsPick} close={() => setWsPick(null)}
      status={w => plan ? w.plan === id ? "Already its plan" : w.plan ? "Has a plan" : null : w.ideas.includes(id!) ? "Already linked" : null}
      act={w => { void assign(w); }} create={async name => { await work(async () => {
        const v = await invoke<{ created_id: string }>("workspace_create", { name });
        await call(plan ? setPlanCall(v.created_id, id) : linkIdeaCall(v.created_id, id!)); wsChanged();
      }); }} />}
    {review && plan && <StartReview key={`${id}/${review.line}`} item={review} state={plan.work_states.find(x => x.line === review.line)} at={itemPlace(review, plan.work_states.find(x => x.line === review.line), snap, activity, gone)} snap={snap} agent={agentFor(review, p.defaults)}
      close={() => setReview(null)} edit={() => p.api.current?.gotoLine(review.line)} show={(root, slug) => p.ask({ act: "place", root, slug })}
      start={async brief => {
        const d = await work(async () => { const fresh = await freshItem(review); const out = await call<StartDone>(startCall(id!, review, fresh.work_states.find(x => x.line === review.line)?.root ?? "", brief, agentFor(review, p.defaults), fresh.doc.mtime_ms)); void listPlaces(); return out; }, { rethrow: true });
        if (!d) throw new Error("Another action is running, or this plan is no longer open. Start was not sent."); return d;
      }} launch={(root, slug) => call(launchCall(root, slug, agentFor(review, p.defaults)))} />}
    {place && plan && <PickPlace title={`Link a place to ${place.title}`} snap={snap} arm={(e, root, slug) => arm(e, { kind: "place", root, slug })} root={plan.work_states.find(x => x.line === place.line)?.root} close={() => setPlace(null)} act={(root, slug) => { const item = place; setPlace(null); void work(async () => { const fresh = await freshItem(item); await call(linkPlaceCall(id!, item, root, slug, fresh.doc.mtime_ms)); }); }} />}
  </>;
  return { acts, strips, dialogs };
}
