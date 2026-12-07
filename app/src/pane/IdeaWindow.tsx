// An idea (or a plan) popped out of main (docs/proposals/ideas-in-main-window.md
// §3.2, §4, step 6 slice D): the same IdeaView main draws, its document
// (MainDocument) and, beside it, a conversation of the idea (#755's IdeaChat).
//
// - ONE owner of the file: while the idea is out, main never mounts its editor
//   (App's `ideaOut`), and main's editor saved before the window opened.
// - A conversation link opens beside the document HERE, never in the Ideas
//   window. A link to anything else (another idea, a workspace) opens in main
//   and brings it forward (§4.11).
// - Closing (§4.9): the document flushes on `pagehide` as the Ideas window's
//   does. While its text can be saved NOWHERE (MainDocument's `stuck`: a
//   conflict, the idea removed under it) the window holds its close
//   (`pane_hold`): the shim then refuses closing it, Dock, main's Bring it
//   back, main's close and quitting, and the window says why (`pane:held`).
// - Dock to main saves first (`leave`), so main opens what is on disk.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke, listen, listenShim } from "../ipc";
import { useEngine } from "../EngineGate";
import { IdeaView } from "../ideas/IdeaView";
import type { IdeaTalk } from "../ideas/IdeaChat";
import type { Quote } from "../ideas/ideaquote";
import { MainDocument, type MainDocApi } from "../doc/MainDocument";
import { ideaDocs as ideaSource, type DocTarget } from "../doc/source";
import type { DocLite } from "../WorkspaceOverview";
import type { WsList } from "../workspaces";
import * as Icons from "../icons";
import { usePaneSettings } from "./usePaneSettings";
import { MAIN_ASK_KEY } from "../plans";
import { ideaPaneKey, ideaWindowTitle } from "./keys";
import { ideasBeta } from "../beta";
import { ACT_ASK_KEY, readActAsk } from "../ideas/actrules";
import type { IdeaActRequest } from "../ideas/useIdeaActs";

type Listing = { ideas: { id: string | null; title: string; kind?: "idea" | "plan"; problem?: string }[] };

export function IdeaWindow({ id }: { id: string }) {
  const { settings } = usePaneSettings();
  const gen = useEngine().gen;
  const [err, setErr] = useState("");
  const fail = useCallback((e: unknown) => {
    const m = String(e instanceof Error ? e.message : e);
    setErr(m);
    invoke("log_event", { level: "error", msg: `pane: ${m}` }).catch(() => {});
  }, []);

  // ── what main reads for an idea: the ideas' titles and the workspaces ──
  const [rows, setRows] = useState<DocLite[] | null>(null);
  const [list, setList] = useState<WsList | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let alive = true;
    invoke<Listing>("ideas_list")
      .then((l) => { if (alive) setRows(l.ideas.filter((d) => d.id && !d.problem).map((d) => ({ id: d.id!, title: d.title, kind: d.kind === "plan" ? "plan" : "idea" }))); })
      .catch((e) => { if (alive) fail(e); });
    invoke<WsList>("workspaces_list").then((l) => { if (alive) setList(l); }).catch(() => {});
    return () => { alive = false; };
  }, [tick, gen, fail]);
  useEffect(() => {
    const un = listen("ideas:changed", () => setTick((n) => n + 1));
    const again = () => setTick((n) => n + 1);
    window.addEventListener("focus", again);
    return () => { un.then((f) => f()).catch(() => {}); window.removeEventListener("focus", again); };
  }, []);

  // Its window title follows a rename (main named it at the open).
  const idea = rows?.find((d) => d.id === id) ?? null;
  const title = idea ? ideaWindowTitle(idea.title, idea.kind) : null;
  useEffect(() => { if (title) invoke("pane_retitle", { title }).catch(() => {}); }, [title]);

  // ── the document, and its hold on the window's close ──
  const api = useRef<MainDocApi | null>(null);
  const target = useMemo<DocTarget>(() => ({ source: ideaSource, name: id }), [id]);
  const [stuck, setStuck] = useState<string | null>(null);
  const [held, setHeld] = useState<string | null>(null);
  const [history, setHistory] = useState(0);
  useEffect(() => { invoke("pane_hold", { why: stuck }).catch(fail); }, [stuck, fail]);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let un: Promise<() => void> | null = null, gone = false;
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => {
      if (!gone) un = listenShim<string>(getCurrentWindow().label, "pane:held", (why) => setHeld(why));
    });
    return () => { gone = true; un?.then((f) => f()).catch(() => {}); };
  }, []);
  useEffect(() => { if (stuck === null) setHeld(null); }, [stuck]);

  // ── ⌘F: the document is the one thing here to search ──
  // A plain window keydown, not useEscape, as main's (App.tsx): the bar must not
  // own Escape while a terminal has the keyboard, which useEscape's capture
  // listener would take from the pty. A dialog's useEscape still wins: it stops
  // the key in capture, before this hears it.
  const [find, setFind] = useState({ open: false, token: 0 });
  const findOpen = useRef(false);
  findOpen.current = find.open;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || document.querySelector(".modal-scrim, .scrim, [data-dialog-open]")) return;
      if (e.key === "Escape" && findOpen.current && !(e.target instanceof Element && e.target.closest(".term-host"))) {
        e.preventDefault();
        setFind((f) => ({ ...f, open: false }));
        return;
      }
      if (e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setFind((f) => ({ open: true, token: f.token + 1 }));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // ── its conversation, beside the document (#755) ──
  const [talk, setTalk] = useState<IdeaTalk | null>(null);
  const seq = useRef(0);
  const [quote, setQuote] = useState<Quote | null>(null);

  // Relate or Merge asked from main's drawer for this idea: its picker opens here.
  const [request, setRequest] = useState<IdeaActRequest | null>(null);
  useEffect(() => {
    const take = (raw: string | null) => { const a = readActAsk(raw, Date.now()); if (a?.id === id) setRequest(a); };
    const on = (e: StorageEvent) => { if (e.key === ACT_ASK_KEY) take(e.newValue); };
    window.addEventListener("storage", on);
    return () => window.removeEventListener("storage", on);
  }, [id]);
  // The acts are the Ideas beta's: switched off, this window keeps the
  // document and offers none (main gates its own the same way).
  const actsOn = ideasBeta(settings);

  const showInMain = (key: string) => { invoke("pane_show_in_main", { key }).catch(fail); };
  const dock = async () => {
    if (api.current && !(await api.current.leave())) return; // stuck: the hold says why
    invoke("pane_dock", { act: null }).catch(fail);
  };
  const end = (
    <span className="pane-ctl" role="group" aria-label="This window">
      <button className="icon-btn" data-testid="pane-main" title="Main window" aria-label="Main window"
        onClick={() => { invoke("raise_window").catch(fail); }}><Icons.AppWindow size={14} /></button>
      <button className="icon-btn" data-testid="pane-dock" title="Dock to main" aria-label="Dock to main"
        onClick={() => void dock()}><Icons.DockToMain size={14} /></button>
    </span>
  );

  /** The idea was removed while it was out, and nothing of it waits unsaved. */
  const gone = rows !== null && !rows.some((d) => d.id === id) && stuck === null;
  if (gone) {
    return (
      <div className="appwrap pane-window" data-testid="pane-window">
        <div className="pane-gone" role="alert" data-testid="pane-gone">
          <div className="te-title"><b>This idea</b> is gone.</div>
          <div className="pane-gone-why">It was removed. Its versions stay in History.</div>
          <button className="enter-btn" data-testid="pane-gone-close"
            onClick={() => { invoke("pane_close", { key: ideaPaneKey(id) }).catch(fail); }}>Close</button>
        </div>
      </div>
    );
  }

  return (
    <div className="appwrap pane-window pane-idea" data-testid="pane-window">
      {err && <div className="pane-banner err" role="alert" onClick={() => setErr("")}><span>{err}</span></div>}
      {held !== null && (
        <div className="pane-banner err" role="alert" data-testid="pane-held">
          <span>“{held}” has text that is saved nowhere, so this window stays open. Copy it or save it first.</span>
        </div>
      )}
      <div className="pane-idea-body">
        <IdeaView active id={id} rows={rows ?? []} workspaces={list?.workspaces ?? []} navButtons={<></>} end={end}
          documentId={actsOn ? id : null} documentOpen={(other) => { if (other !== id) showInMain(ideaPaneKey(other)); }}
          actions={{ api, request, consumed: (n) => setRequest((r) => r?.n === n ? null : r), defaults: { provider: settings.default_provider, models: settings.default_models }, changed: () => setTick(n => n + 1),
            ask: (a) => { try { window.localStorage.setItem(MAIN_ASK_KEY, JSON.stringify({ ...a, at: Date.now() })); invoke("raise_window").catch(fail); } catch (e) { fail(e); } },
          }}
          rename={() => api.current?.rename()}
          open={(other) => { if (other !== id) showInMain(ideaPaneKey(other)); }}
          workspace={(ws) => showInMain(`ws:${ws}`)}
          history={() => setHistory((n) => n + 1)} tick={tick}
          // A conversation of THIS idea opens beside its document here.
          conversation={(idea, conv) => {
            if (idea === id) setTalk({ id, conv, n: ++seq.current, start: false });
            else showInMain(ideaPaneKey(idea));
          }}
          talk={talk} startTalk={(start) => setTalk({ id, conv: null, n: ++seq.current, start })} closeTalk={() => setTalk(null)}
          selected={(conv) => setTalk((t) => t && t.conv !== conv ? { ...t, conv } : t)}
          removed={(idea, conv) => setTalk((t) => t?.id === idea && t.conv === conv ? null : t)}
          chatPrefs={{ dockSide: settings.dock_side, terminalCmd: settings.terminal_cmd, uiRem: settings.ui_rem, gen }}
          quote={quote} beforeStart={async () => !api.current || await api.current.leave()}>
          {(tools) => <MainDocument acts={tools.acts} strips={tools.strips} target={target} shown rows={rows ?? []} api={api}
            find={{ ...find, close: () => setFind((f) => ({ ...f, open: false })) }}
            quoteEnabled={!!talk} quoted={setQuote}
            // A merged id landed on another idea: that one is main's to show.
            opened={(to) => { if (to.name !== id) showInMain(ideaPaneKey(to.name)); }}
            refused={() => {}}
            follow={(to) => { if (to.source === ideaSource && to.name !== id) showInMain(ideaPaneKey(to.name)); }}
            stuck={setStuck}
            waits={() => {}}
            closed={() => { invoke("pane_close", { key: ideaPaneKey(id) }).catch(fail); }}
            historyAsk={history}
            historyShown={(open) => { if (!open) setHistory(0); }} />}
        </IdeaView>
      </div>
    </div>
  );
}
