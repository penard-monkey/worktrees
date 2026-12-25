// The host a pane window draws the workbench in (docs/proposals/
// ideas-in-main-window.md §4.1, §4.2): ONE selection, the top bar, the centre
// and the full right rail, with no nav and no left rail: a place here, a
// workspace chat in ChatWindow.tsx (slice C), an idea in IdeaWindow.tsx (D).
//
// `WorkbenchProps` is a render contract (app/src/workbench/README.md), so this
// file is the second host of it, beside App, and supplies each prop for one
// place. The pieces it needs that App writes inline are restated here, small,
// rather than lifted out of App.tsx while another lane edits it (task_plan.md
// slice G names the extraction):
//
// - Settings are READ once (`readSettings`, which writes nothing) and changes
//   stay in this window, forgotten on close: main owns `ui-state.json` whole
//   (pane-boundary-check.mjs holds it).
// - The snapshot is `list_places` for the one project, re-read on
//   `places:changed`; activity is the same three `sessions:*` listeners main has.
// - No poll of App's runs here: no usage, no claude status, no update poll,
//   no offers, no group chat (its guest connection is main's).
// - Anything that leaves this place goes to MAIN (§4.11): another place named
//   in the window is shown there (`pane_show_in_main`), and an act whose dialog
//   is main's (remove, switch agent, status check, enter, open an agent) docks
//   the place back with the act (`pane_dock`).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke, listen } from "../ipc";
import { copyToClipboard } from "../clipboard";
import { HARNESSES, liveHarness, type Harness } from "../harness";
import { useProjectPrs, prsShown, TAB_MAX_AGE_S } from "../prs";
import {
  applySettings, clampDock, fitLayout, lowerFits, panelsFor, placeKey,
  railsWidth, upperTab, viewportWidth, withAgentView, type PlacePanels, type Settings,
} from "../settings";
import { placeActivity } from "../wsview";
import { Workbench } from "../workbench/Workbench";
import { findTarget, surfaceOf } from "../workbench/findtarget";
import { type AgentSession, type DockPatch, type DockRailItem, type Draft, type Place, type RailTab, type Snapshot, type Surface, type Workspace, closeKey, EMPTY_PLACES, nameOf } from "../workbench/model";
import * as Icons from "../icons";
import { ideaOfPaneKey, placeOfPaneKey, placePaneKey, wsChatOfPaneKey, type PaneAct } from "./keys";
import { ChatWindow } from "./ChatWindow";
import { IdeaWindow } from "./IdeaWindow";
import { usePaneSettings } from "./usePaneSettings";
import { useEngine } from "../EngineGate";
import "../tokens.css";
import "../App.css";
import "./pane.css";

const NOOP = () => {};
const EMPTY: never[] = [];

/** Older snapshots report the Claude session in the legacy tmux field (App's
 *  `agentsOf`, restated). */
function agentsOf(p: Place): NonNullable<Place["agent_sessions"]> {
  return p.agent_sessions ?? Object.fromEntries(HARNESSES.map((h) => [h, h === "claude" ? p.tmux_session
    : { name: `${p.tmux_session.name}~agent~${h}`, up: false }])) as Record<Harness, AgentSession>;
}

/** The dock's tabs, as App's `DOCK_RAIL`. */
const DOCK_RAIL: { key: Settings["dock_tab"]; track: string; icon: React.JSX.Element; title: string }[] = [
  { key: "files", track: "dock.files", icon: <Icons.Folder size={17} />, title: "Files" },
  { key: "terminal", track: "dock.terminal", icon: <Icons.SquareTerminal size={17} />, title: "Terminal" },
  { key: "docs", track: "dock.docs", icon: <Icons.BookText size={17} />, title: "Docs" },
  { key: "plan", track: "dock.plan", icon: <Icons.ListChecks size={17} />, title: "Plan" },
  { key: "prs", track: "dock.prs", icon: <Icons.GitPullRequest size={17} />, title: "Pull requests" },
];

/** The pane's key, from the shim (its map) or, in the harness, the mock. */
function usePaneKey(): string | null | undefined {
  const [key, setKey] = useState<string | null | undefined>(undefined);
  useEffect(() => {
    invoke<string | null>("pane_self").then((k) => setKey(k ?? null)).catch(() => setKey(null));
  }, []);
  return key;
}

export function PaneHost() {
  const key = usePaneKey();
  const place = key ? placeOfPaneKey(key) : null;
  const chat = key ? wsChatOfPaneKey(key) : null;
  if (key === undefined) return null;
  if (chat) return <ChatWindow ws={chat.ws} conv={chat.conv} />;
  const idea = key ? ideaOfPaneKey(key) : null;
  if (idea) return <IdeaWindow id={idea} />;
  if (!place) {
    return <div className="pane-lost" role="alert">This window has nothing to show. Close it and pop out again from the main window.</div>;
  }
  return <PlaceWindow repo={place.repo} slug={place.slug} />;
}

function PlaceWindow({ repo, slug }: { repo: string; slug: string }) {
  const sel = useMemo(() => ({ repo, slug }), [repo, slug]);
  const viewKey = placeKey(repo, slug);
  const [err, setErr] = useState("");
  const [notice, setNotice] = useState("");
  const fail = useCallback((e: unknown) => {
    const m = String(e instanceof Error ? e.message : e);
    setErr(m);
    invoke("log_event", { level: "error", msg: `pane: ${m}` }).catch(() => {});
  }, []);

  const { settings, setSettings, settingsReady, hydratedTick, updateSettings } = usePaneSettings();
  /** App's `updatePanels` for a place, on the window's own copy: the same seed
   *  rules (`files_md_zoom`, `files_diff` are carried only when stored). */
  const updatePanels = useCallback((patch: DockPatch | ((cur: PlacePanels) => DockPatch)) => {
    setSettings((prev) => {
      const cur = panelsFor(prev, viewKey);
      const p = typeof patch === "function" ? patch(cur) : patch;
      const stored = prev.place_panels?.[viewKey];
      const zoom = p.files_md_zoom ?? stored?.files_md_zoom;
      const dif = p.files_diff ?? stored?.files_diff;
      const panels: PlacePanels = {
        dock_open: p.dock_open ?? cur.dock_open,
        dock_tab: p.dock_tab ?? cur.dock_tab,
        dock_width: p.dock_width ?? cur.dock_width,
        ...(zoom !== undefined ? { files_md_zoom: zoom } : null),
        ...(dif !== undefined ? { files_diff: dif } : null),
      };
      const view = stored?.agent_view;
      const next: Settings = {
        ...prev,
        place_panels: { ...(prev.place_panels ?? {}), [viewKey]: view !== undefined ? { ...panels, agent_view: view } : panels },
      };
      applySettings(next);
      return next;
    });
  }, [viewKey]);
  const eff = panelsFor(settings, viewKey);

  // ── the snapshot: this one project ──
  const [ws, setWs] = useState<Workspace | null>(null);
  const [placesToken, setPlacesToken] = useState(0);
  /** The place went away while popped out: removed (CLI, MCP, main), or its
   *  project unregistered or moved (a moved folder is a new key). The window
   *  then says so and offers Close, and attaches nothing. */
  const [gone, setGone] = useState<null | "place" | "project">(null);
  const lastSnap = useRef("");
  const refresh = useCallback(async () => {
    try {
      const snap = await invoke<Snapshot | null>("list_places", { repo });
      setGone(!snap ? "project" : snap.places.some((p) => p.slug === slug) ? null : "place");
      const w: Workspace = { projects: [{ root: repo, ok: !!snap, error: snap ? null : "not a registered project", snapshot: snap }] };
      const s = JSON.stringify(w);
      if (s === lastSnap.current) return;
      lastSnap.current = s;
      setWs(w);
    } catch (e) {
      // serve's resolver refuses a project the registry no longer has.
      if (/not a registered project/i.test(String(e))) { setGone("project"); return false; }
      fail(e);
      return false;
    }
  }, [repo, slug, fail]);
  useEffect(() => {
    void refresh();
    const un = listen("places:changed", () => { void refresh(); setPlacesToken((v) => v + 1); });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, [refresh]);
  // A new serve (main restarted it, or this window reconnected): catch up
  // once per connection, as main does; the terminals re-attach on their own
  // through the `gen` they carry in their keys (EngineGate.tsx).
  const engineGen = useEngine().gen;
  const caughtUp = useRef(engineGen);
  useEffect(() => {
    if (engineGen === caughtUp.current) return;
    caughtUp.current = engineGen;
    if (engineGen > 1) { void refresh(); setPlacesToken((v) => v + 1); }
  }, [engineGen, refresh]);
  const mutate = useCallback(async (p: Promise<unknown>) => {
    try { await p; } catch (e) { fail(e); }
    await refresh();
  }, [fail, refresh]);
  const places = ws?.projects[0]?.snapshot?.places ?? EMPTY_PLACES;
  const selected = places.find((p) => p.slug === slug) ?? null;
  const patchDeclared = useCallback((r: string, s: string, patch: Partial<NonNullable<Place["declared"]>>) => {
    setWs((w) => w && ({
      projects: w.projects.map((pv) => pv.root !== r || !pv.snapshot ? pv : {
        ...pv, snapshot: { ...pv.snapshot, places: pv.snapshot.places.map((p) => p.slug === s ? { ...p, declared: { ...(p.declared ?? {}), ...patch } } : p) },
      }),
    }));
  }, []);

  // ── activity: the same events main hears ──
  const [busyPaths, setBusyPaths] = useState<Set<string>>(new Set());
  const [waitingPaths, setWaitingPaths] = useState<Set<string>>(new Set());
  const [waitingBy, setWaitingBy] = useState<Record<string, Set<string>> | null>(null);
  const [donePaths, setDonePaths] = useState<Map<string, number>>(new Map());
  const [draftPaths, setDraftPaths] = useState<Map<string, Draft>>(new Map());
  useEffect(() => {
    const unBusy = listen<{ busy: string[]; waiting: string[]; waiting_by?: Record<string, string[]> }>("sessions:busy", (e) => {
      setBusyPaths(new Set(e.payload.busy));
      setWaitingPaths(new Set(e.payload.waiting));
      setWaitingBy(e.payload.waiting_by ? Object.fromEntries(Object.entries(e.payload.waiting_by).map(([k, v]) => [k, new Set(v)])) : null);
    });
    const applyDrafts = (d: Draft[]) => setDraftPaths(new Map(d.map((x) => [x.path, x])));
    invoke<Draft[]>("list_drafts").then(applyDrafts).catch(() => {});
    const unDrafts = listen<{ drafts: Draft[] }>("sessions:drafts", (e) => applyDrafts(e.payload.drafts));
    const unDone = listen<{ path: string; epoch: number }>("sessions:done", (e) => {
      setDonePaths((m) => new Map(m).set(e.payload.path, Math.max(m.get(e.payload.path) ?? 0, e.payload.epoch)));
    });
    return () => { for (const u of [unBusy, unDrafts, unDone]) u.then((f) => f()).catch(() => {}); };
  }, []);
  const activityOf = (p: Place) => placeActivity(busyPaths, waitingPaths, p.path);
  const workedAt = (p: Place) => Math.max(p.declared?.last_worked_epoch ?? 0, donePaths.get(p.path) ?? 0);

  // ── page and layout ──
  const [pageVisible, setPageVisible] = useState(() => document.visibilityState !== "hidden");
  useEffect(() => {
    const on = () => setPageVisible(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  const [vw, setVw] = useState(viewportWidth);
  useEffect(() => {
    let raf = 0;
    const on = () => { cancelAnimationFrame(raf); raf = requestAnimationFrame(() => setVw(viewportWidth())); };
    window.addEventListener("resize", on);
    return () => { cancelAnimationFrame(raf); window.removeEventListener("resize", on); };
  }, []);
  const dockLeft = settings.dock_side === "left";
  // One rail, no nav: the layout main would have with the nav hidden and the
  // two rails on one edge (`railsWidth` then counts one).
  const layout: Settings = { ...eff, nav_pinned: false, places_side: settings.dock_side };
  const fit = fitLayout(layout, !!selected, vw);
  const dockShown = fit.dockShown;
  const [spaceH, setSpaceH] = useState(0);
  const spaceRO = useRef<ResizeObserver | null>(null);
  const spaceRef = useCallback((el: HTMLElement | null) => {
    spaceRO.current?.disconnect();
    spaceRO.current = null;
    if (!el) return;
    const ro = new ResizeObserver(() => setSpaceH(el.clientHeight));
    ro.observe(el);
    spaceRO.current = ro;
    setSpaceH(el.clientHeight);
  }, []);
  const lowerOn = settings.dock_lower === "terminal" && dockShown && !!selected?.tmux_session.up && lowerFits(spaceH);
  const dockLower: Settings["dock_lower"] = lowerOn ? "terminal" : null;
  const shownTab = upperTab(eff.dock_tab === "workspace" ? "files" : eff.dock_tab, dockLower);
  const onDockResize = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX, startW = eff.dock_width;
    const move = (ev: MouseEvent) => updatePanels({
      dock_width: clampDock(startW + (dockLeft ? ev.clientX - startX : startX - ev.clientX), 0, window.innerWidth, railsWidth(layout)),
    });
    const up = () => { window.removeEventListener("mousemove", move); window.removeEventListener("mouseup", up); };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  // ── the dock's own state, in memory ──
  const [dockFile, setDockFile] = useState<string | null>(null);
  const [dockAt, setDockAt] = useState<{ line: number; col?: number; seq: number } | null>(null);
  const dockAtSeq = useRef(0);
  const [revealToken, setRevealToken] = useState(0);
  const [reading, setReading] = useState(false);
  const [docsPick, setDocsPick] = useState<Record<string, string>>({});
  const docsKnown = useRef<Record<string, Set<string>>>({});
  // ⌘F, by main's rule (workbench/findtarget.ts): the surface last touched.
  const [findOn, setFindOn] = useState<Surface | null>(null);
  const [findToken, setFindToken] = useState(0);
  const lastSurface = useRef<Surface>("main");
  useEffect(() => {
    const mark = (e: Event) => { const at = surfaceOf(e.target); if (at) lastSurface.current = at; };
    window.addEventListener("pointerdown", mark, true);
    window.addEventListener("keydown", mark, true);
    return () => { window.removeEventListener("pointerdown", mark, true); window.removeEventListener("keydown", mark, true); };
  }, []);
  const [termVersion] = useState(0);
  const [termFocus, setTermFocus] = useState(0);
  const [lowerFocus, setLowerFocus] = useState(0);
  // Restore the file main last had open here (read, never written back).
  useEffect(() => {
    if (!settingsReady) return;
    const f = settings.files_open?.[viewKey];
    if (f) setDockFile(f);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settingsReady]);
  const openDockFile = useCallback((path: string, at?: { line?: number; col?: number }) => {
    setDockFile(path);
    setRevealToken((t) => t + 1);
    setDockAt(at?.line ? { line: at.line, col: at.col, seq: ++dockAtSeq.current } : null);
  }, []);
  const openPathFromTerm = useCallback((path: string, line?: number, col?: number) => {
    openDockFile(path, { line, col });
    updatePanels({ dock_tab: "files", dock_open: true });
  }, [openDockFile, updatePanels]);
  const filesShown = !!selected && eff.dock_open && shownTab === "files";
  useEffect(() => { if (!filesShown) setReading(false); }, [filesShown]);
  const onDockRailPick = (k: RailTab, on: boolean) => {
    const tab = k as Settings["dock_tab"];
    if (k === "prs" && !on) prs.refresh(TAB_MAX_AGE_S);
    if (tab === settings.dock_lower && (!dockShown || lowerOn)) {
      if (!eff.dock_open) updatePanels({ dock_open: true });
      setLowerFocus((v) => v + 1);
      return;
    }
    updatePanels(eff.dock_open && shownTab === tab ? { dock_open: false } : { dock_tab: tab, dock_open: true });
  };

  // ── agents ──
  const selectedAgents = selected ? agentsOf(selected) : null;
  const liveHere = HARNESSES.filter((h) => selectedAgents?.[h]?.up);
  const [activeProvider, setActiveProvider] = useState<Harness>(HARNESSES[0]);
  const [shownAgent, setShownAgent] = useState<Harness | null>(null);
  const planProvider: Harness = (shownAgent && liveHere.includes(shownAgent) ? shownAgent : liveHarness(selectedAgents)) ?? activeProvider;
  const mainOfSel = selected && !selected.is_main ? places.find((p) => p.is_main) ?? null : null;
  const mainHarness: Harness | null = mainOfSel ? (mainOfSel.agent_sessions ? liveHarness(mainOfSel.agent_sessions) : mainOfSel.tmux_session.up ? HARNESSES[0] : null) : null;
  const mainSession = mainOfSel && mainHarness ? mainOfSel.agent_sessions?.[mainHarness].name ?? mainOfSel.tmux_session.name : null;
  const setChatView = useCallback((k: string, provider: Harness, on: boolean) => {
    setSettings((prev) => withAgentView(prev, k, on ? "chat" : "terminal", provider));
    if (on) {
      const a = document.activeElement;
      if (a instanceof HTMLElement && a.closest(".agent-term")) a.blur();
    } else setTermFocus((v) => v + 1);
  }, []);

  // ── PRs: the one project's ──
  const prPlaces = useMemo(() => places.filter((p) => !!p.branch).map((p) => ({ slug: p.slug, branch: p.branch! })), [places]);
  const prs = useProjectPrs(settingsReady && settings.pull_requests, repo, prPlaces, pageVisible, fail);
  const prsOn = prsShown(prs.reply);
  const [remoteBase, setRemoteBase] = useState<Record<string, string | null>>({});
  useEffect(() => {
    invoke<string | null>("remote_url", { repo }).then((b) => setRemoteBase({ [repo]: b })).catch(() => {});
  }, [repo]);
  // No usage poll here: the meter is main's.
  const usage = { info: null, nowSec: 0 };

  // ── the top bar's acts ──
  const [renaming, setRenaming] = useState(false);
  const [menu, setMenu] = useState<"more" | null>(null);
  const [confirmRm, setConfirmRm] = useState<string | null>(null);
  const [closeSess, setCloseSess] = useState("");
  const closeMenu = useCallback(() => { setMenu(null); setConfirmRm(null); }, []);
  /** Back to main with an act whose dialog is main's. */
  const dockWith = (act: PaneAct | null) => { invoke("pane_dock", { act }).catch(fail); };
  const showInMain = (r: string, s: string) => { invoke("pane_show_in_main", { key: placePaneKey(r, s) }).catch(fail); };
  const setTitle = (r: string, s: string, title: string) => { setRenaming(false); void mutate(invoke("set_title", { repo: r, slug: s, title })); };
  const togglePin = (r: string, p: Place) => {
    const on = !p.declared?.pinned;
    patchDeclared(r, p.slug, { pinned: on });
    void mutate(invoke("set_pin", { repo: r, slug: p.slug, on }));
  };
  const copyText = (text: string) => { closeMenu(); copyToClipboard(text).catch(fail); };
  /** App's `doClose`, restated: one click for the place's own session, a
   *  second armed one naming an adopted session. */
  const closeFromMenu = async (r: string, s: string, armed: boolean) => {
    const expect = armed ? closeSess : "";
    try {
      const res = await invoke<{ ok: boolean; code: number; output: string; needs_confirm?: string | null }>("close_place", { repo: r, slug: s, yes: armed, session: expect || null });
      await refresh();
      if (res.needs_confirm) {
        if (expect && res.needs_confirm !== expect) setNotice(`${expect} is gone. ${res.needs_confirm} is in this place now. Nothing was killed.`);
        setCloseSess(res.needs_confirm);
        setConfirmRm(closeKey(r, s));
        return;
      }
      if (!res.ok && !res.needs_confirm && res.output) setErr(res.output);
      closeMenu();
    } catch (e) { fail(e); }
  };
  const doSwitch = async (branch: string) => {
    try {
      const b = branch.trim();
      if (!b) return false;
      const r = await invoke<{ ok: boolean; output: string }>("switch_place", { repo, slug, branch: b, base: null });
      await refresh();
      if (!r.ok) { setErr(r.output || "Could not switch the branch."); return false; }
      return true;
    } catch (e) { fail(e); return false; }
  };
  const editIn = (path: string) => { invoke("open_editor", { path, cmd: settings.editor_cmd }).catch(fail); };
  const setTermMap = <K extends "term_tab_names" | "term_tabs" | "term_tab_active">(field: K, r: string, s: string, v: NonNullable<Settings[K]>[string] | null) => {
    updateSettings((prev) => {
      const all = { ...((prev[field] ?? {}) as Record<string, unknown>) };
      if (v === null) delete all[`${r}|${s}`]; else all[`${r}|${s}`] = v;
      return { [field]: all } as Partial<Settings>;
    });
  };

  // No Back/Forward: a pane window has no history of its own yet, and it
  // never drives main's (§4.5). Draw none rather than two dead buttons.
  const navButtons = <></>;
  const paneEnd = (
    <span className="pane-ctl" role="group" aria-label="This window">
      <button className="icon-btn" data-testid="pane-main" title="Main window" aria-label="Main window"
        onClick={() => { invoke("raise_window").catch(fail); }}><Icons.AppWindow size={14} /></button>
      <button className="icon-btn" data-testid="pane-dock" title="Dock to main" aria-label="Dock to main"
        onClick={() => dockWith(null)}><Icons.DockToMain size={14} /></button>
    </span>
  );

  // The grid: the space and its one rail, on the dock's side.
  const shell: [string, string][] = dockLeft
    ? [["railRight", "var(--rail-w)"], ["space", "minmax(0, 1fr)"]]
    : [["space", "minmax(0, 1fr)"], ["railRight", "var(--rail-w)"]];
  const ord = Object.fromEntries(shell.map(([k], i) => [k, i + 1])) as Record<string, number>;
  // What ⌘F reads, live (the handler is wired once).
  const findRef = useRef({ reading: false, dockFile: null as string | null, dockShown: false, dockTab: null as Settings["dock_tab"] | null, mainTermUp: false, lowerUp: false, findOn: null as Surface | null });
  findRef.current = { reading, dockFile, dockShown, dockTab: shownTab, mainTermUp: !!selected?.tmux_session.up, lowerUp: lowerOn, findOn };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || document.querySelector(".modal-scrim, .scrim, [data-dialog-open]")) return;
      // Escape closes the bar, but never from a terminal, where it is the user's.
      if (e.key === "Escape" && findRef.current.findOn && !(e.target instanceof Element && e.target.closest(".term-host"))) {
        e.preventDefault();
        setFindOn(null);
        return;
      }
      if (e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        const target = findTarget({ ...findRef.current, last: lastSurface.current });
        if (!target) return;
        setFindOn(target);
        setFindToken((v) => v + 1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  // A bar never outlives what it searches (main's rules).
  useEffect(() => { if (!dockShown) setFindOn((f) => (f === "dock" || f === "lower" ? null : f)); }, [dockShown]);
  useEffect(() => { setFindOn((f) => (f === "dock" ? null : f)); }, [shownTab]);
  useEffect(() => { if (!lowerOn) setFindOn((f) => (f === "lower" ? null : f)); }, [lowerOn]);
  useEffect(() => { if (!reading) setFindOn((f) => (f === "read" ? null : f)); }, [reading]);
  useEffect(() => { if (!selected?.tmux_session.up) setFindOn((f) => (f === "main" ? null : f)); }, [selected?.tmux_session.up]);

  const dockRailItems: DockRailItem[] = DOCK_RAIL.filter((d) => d.key !== "prs" || prsOn);
  const showBranch = !!selected?.branch && selected.branch !== selected.slug;

  useEffect(() => {
    if (selected) document.title = `${nameOf(selected)} · ${repo.replace(/\/+$/, "").split("/").pop()}`;
  }, [selected, repo]);

  if (gone) {
    const closeSelf = () => { invoke("pane_close", { key: placePaneKey(repo, slug) }).catch(fail); };
    return (
      <div className="appwrap pane-window" data-testid="pane-window">
        <div className="pane-gone" data-testid="pane-gone" role="alert">
          <p><b>{slug}</b> is gone.</p>
          <p className="pane-gone-why">{gone === "place"
            ? "It was removed from its project."
            : "Its project was removed, or its folder was moved or renamed."}</p>
          <button className="enter-btn" data-testid="pane-gone-close" onClick={closeSelf}>Close</button>
        </div>
      </div>
    );
  }

  return (
    <div className="appwrap pane-window" data-testid="pane-window">
      {(err || notice) && (
        <div className={"pane-banner" + (err ? " err" : "")} role={err ? "alert" : "status"}>
          <span>{err || notice}</span>
          <button className="icon-btn" aria-label="Dismiss" onClick={() => { setErr(""); setNotice(""); }}><Icons.X size={13} /></button>
        </div>
      )}
      <div className="app" data-quiet-chrome={settings.quiet_chrome || undefined} style={{ gridTemplateColumns: shell.map(([, t]) => t).join(" ") }}>
        <Workbench
          ord={ord} tmuxOk recheckTmux={async () => true} groupChatOn={false} guestOpen={false}
          selected={selected} sel={selected ? sel : null} navButtons={navButtons} paneEnd={paneEnd}
          placeWsAll={EMPTY} placeWs={null} backToWs={NOOP} setPlaceWsPick={NOOP}
          renaming={renaming} setTitle={setTitle} setRenaming={setRenaming}
          showBranch={showBranch} doSwitch={doSwitch} fail={fail} remoteBase={remoteBase} fit={fit}
          prs={prs} prsOn={prsOn} ws={ws} wsChats={NO_WS_CHATS}
          selectPlace={(r, p) => showInMain(r, p.slug)}
          enterPlace={() => dockWith("enter")}
          settings={settings} togglePin={togglePin} menu={menu} closeMenu={closeMenu}
          setConfirmRm={setConfirmRm} setMenu={setMenu} shareStart={() => false}
          confirmRm={confirmRm} closeSess={closeSess} closeFromMenu={closeFromMenu}
          liveHere={liveHere} openSwitch={(to) => dockWith(`switch:${to}`)}
          openStatus={() => dockWith("status")} copyText={copyText} removeSelected={() => dockWith("remove")}
          workspaceLabel={null} wsShown={null} ideaShown={false} diskOpen={null} wsMenuAt={NOOP}
          wsChatsOn={false} wsStart={null} startChat={async () => {}} chatMore={() => <></>}
          spaceRef={spaceRef} requestOpenAgent={(h) => dockWith(`open:${h}`)} planProvider={planProvider}
          selectedAgents={selectedAgents} settingsReady={settingsReady} setActiveProvider={setActiveProvider} showAgent={(h) => { setShownAgent(h); setActiveProvider(h); }}
          dockShown={dockShown} gripProps={inertGrip} setChatView={setChatView}
          engineGen={0} termVersion={termVersion} termFocus={termFocus} openPathFromTerm={openPathFromTerm}
          findOn={findOn} findToken={findToken} closeFind={() => setFindOn(null)}
          busyPaths={busyPaths} waitingBy={waitingBy} waitingPaths={waitingPaths} donePaths={donePaths} draftPaths={draftPaths}
          placesToken={placesToken} updateSettings={updateSettings} statusSheet={null} mutate={mutate}
          openRemove={() => dockWith("remove")} patchDeclared={patchDeclared} refresh={refresh}
          usage={usage} statusChipHost={null} remoteNoticeHost={null} claudeStatus={null} remoteNotice={null}
          wsDock={null} workspacePanelTitle={undefined} railTab={shownTab} dockLeft={dockLeft} onDockResize={onDockResize}
          DOCK_RAIL={DOCK_RAIL} shownTab={shownTab} reloadFiles={() => { void refresh(); setPlacesToken((v) => v + 1); }}
          openDockFile={openDockFile} updatePanels={updatePanels}
          mainOfSel={mainOfSel} mainSession={mainSession} mainHarness={mainHarness} setNotice={setNotice}
          selectSlug={(r, s) => showInMain(r, s)} dockWorkspace={() => <></>}
          workedAt={workedAt} pageVisible={pageVisible} activityOf={activityOf} eff={eff} planning={null}
          docsBaseline={workedAt} setDocsCollapsed={(r, s, paths) => updateSettings((prev) => ({ docs_collapsed: { ...(prev.docs_collapsed ?? {}), [placeKey(r, s)]: paths } }))}
          pickDoc={(r, s, path) => setDocsPick((p) => ({ ...p, [placeKey(r, s)]: path }))} docsPick={docsPick} docsKnown={docsKnown}
          dockFile={dockFile} revealToken={revealToken} dockAt={dockAt} clearDockAt={() => setDockAt(null)}
          editIn={editIn} setReading={setReading} newTermToken={0} hydratedTick={hydratedTick}
          renameTermTab={(r, s, index, name) => updateSettings((prev) => {
            const k = `${r}|${s}`;
            const names = { ...((prev.term_tab_names ?? {})[k] ?? {}) };
            if (name === null) delete names[index]; else names[index] = name;
            return { term_tab_names: { ...(prev.term_tab_names ?? {}), [k]: names } };
          })}
          setTermTabs={(r, s, ids) => setTermMap("term_tabs", r, s, ids)}
          setTermTab={(r, s, index) => setTermMap("term_tab_active", r, s, index)}
          navShellGoto={null} onTermFront={NOOP}
          lowerOn={lowerOn} spaceH={spaceH} lowerFocus={lowerFocus} setWorkspaceDockBody={NOOP}
          wsTerminal={false} wsTerminalAvailable={false} reading={reading} merged={false}
          dockRailItems={dockRailItems} dockLower={dockLower} dockWhy={selected ? (dockShown || !eff.dock_open ? null : "window too narrow") : "select a place first"}
          railMarks={undefined} onDockRailPick={onDockRailPick} offers={EMPTY} showReleaseNotes={async () => {}}
          home={null} workspace={null} diskView={null}
        />
      </div>
      {menu && <div className="menu-catch" onClick={closeMenu} />}
    </div>
  );
}

/** The arrangement grips are main's (they write the layout to ui-state.json),
 *  so in a pane window they are drawn and do nothing. */
function inertGrip(): ReturnType<import("../workbench/Workbench").WorkbenchProps["gripProps"]> {
  return {
    className: "grip", "data-grip": "agent", title: "Arrange the layout in the main window", "aria-label": "Arrange the layout in the main window",
    onPointerDown: NOOP, onPointerMove: NOOP, onPointerUp: NOOP, onPointerCancel: NOOP, onClick: NOOP,
  };
}

/** No workspace chats in a place's pane window (slice A): an empty live list. */
const NO_WS_CHATS = {
  sessions: null, of: () => undefined, error: () => null, rows: () => EMPTY, refresh: async () => {},
} as unknown as import("../useWsChats").WsChatsLive;
