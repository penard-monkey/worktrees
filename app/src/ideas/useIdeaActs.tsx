/** Actions for an idea document, independent of the window hosting it. The
 * host owns the document and navigation; every write first saves that owner. */
import { useCallback, useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { invoke, listen, remoteHost } from "../ipc";
import type { MainDocApi } from "../doc/MainDocument";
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

type Doc = { id: string; content: string; mtime_ms: number; kind: string };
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
}): IdeaDocTools {
  const id = remoteHost() === null ? p.id : null;
  const at = useRef(p); at.current = p;
  const [tick, setTick] = useState(0);
  const removeArm = useArmed<string>();
  const removeArmed = removeArm.armed === id && id !== null;
  const [busy, setBusy] = useState(false);
  const lock = useRef(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [undo, setUndo] = useState<{ id: string; restore: { id: string; version: string }[]; remove: string[]; expected: { id: string; mtime: number }[] } | null>(null);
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
    setUndo({ id: target.id, restore: versions, remove: remove.map(d => d.id), expected });
  };
  const call = <T,>(c: Call) => invoke<T>(c.cmd, c.args);
  const work = async <T,>(f: () => Promise<T>): Promise<T | undefined> => {
    if (!id || lock.current) return;
    lock.current = true; setBusy(true); setNotice(null);
    try {
      if (at.current.api.current && !(await at.current.api.current.leave())) throw new Error("Save the document before this action.");
      if (at.current.id !== id) return;
      const out = await f(); refresh(); return out;
    } catch (e) { if (at.current.id === id) setNotice(String(e)); }
    finally { lock.current = false; setBusy(false); }
  };
  useEffect(() => { setPick(null); setCombine(null); setSplit(null); setProjects(null); setWsPick(null); setReview(null); setPlace(null); setNotice(null); removeArm.disarm(); }, [id]);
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
  const navigate = (key: string) => { if (at.current.id === id) at.current.open(key); };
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
        await offerUndo(d, [id!, other], []); navigate(d.id);
      }
    });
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
      for (const expected of undo.expected) {
        const d = await read(expected.id);
        if (d.mtime_ms !== expected.mtime) throw new Error("The idea changed after this action. Use History to restore a version.");
      }
      for (const key of undo.remove) await invoke("idea_remove", { id: key, expectedMtime: undo.expected.find(d => d.id === key)?.mtime });
      for (const v of undo.restore) await invoke("idea_restore", { id: v.id, version: v.version, expectedMtime: undo.expected.find(d => d.id === v.id)?.mtime });
      setUndo(null); if (undo.restore[0]) navigate(undo.restore[0].id);
    })}>Undo</button></div>}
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
      const d = await call<Doc>(combineCall(ids, title)); await offerUndo(d, ids, [d]); navigate(d.id);
    }); }} />}
    {split && <SplitAsk preview={split.text} close={() => setSplit(null)} act={o => { const s = split; setSplit(null); void work(async () => {
      const d = await read(id!);
      if (s.id !== id || s.document !== d.content) throw new Error("The document changed. Select the text again before splitting.");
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
        const d = await work(async () => { const fresh = await freshItem(review); const out = await call<StartDone>(startCall(id!, review, fresh.work_states.find(x => x.line === review.line)?.root ?? "", brief, agentFor(review, p.defaults), fresh.doc.mtime_ms)); void listPlaces(); return out; });
        if (!d) throw new Error("The document could not be saved. Start was not sent."); return d;
      }} launch={(root, slug) => call(launchCall(root, slug, agentFor(review, p.defaults)))} />}
    {place && plan && <PickPlace title={`Link a place to ${place.title}`} snap={snap} arm={(e, root, slug) => arm(e, { kind: "place", root, slug })} root={plan.work_states.find(x => x.line === place.line)?.root} close={() => setPlace(null)} act={(root, slug) => { const item = place; setPlace(null); void work(async () => { const fresh = await freshItem(item); await call(linkPlaceCall(id!, item, root, slug, fresh.doc.mtime_ms)); }); }} />}
  </>;
  return { acts, strips, dialogs };
}
