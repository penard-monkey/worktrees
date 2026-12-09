// A workspace chat popped out of main (docs/proposals/ideas-in-main-window.md
// §4.1, step 6 slice C): the workspace's top bar, the ONE conversation's
// column (`WorkspaceChatColumn`, the same component main draws in its middle)
// and a right rail with the workspace's Terminal.
//
// INTERIM, owed before this ships: the proposal's popped chat is "the
// workspace view with the chat open", with the workspace's whole rail
// (Memory, Ideas, Overview beside the chat; D9, "the whole right rail goes
// with it"). That view is App's WorkspaceContent, about 90 props of App-local
// state, so it waits for slice G (the workbench lifted out of App.tsx). Until
// then a link out of the chat (a memory note, a change, "open memory") opens
// in MAIN and brings it forward (§4.11), never beside the chat here.
//
// What it shares with a place's pane window (PaneHost.tsx): settings read
// once and never written (`usePaneSettings`), its own zoom and menu, the
// loopback door that never starts serve, Main window and Dock to main.
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "../ipc";
import { useEngine } from "../EngineGate";
import { WorkspaceChatColumn } from "../WorkspaceChat";
import { useWsChats } from "../useWsChats";
import { mcpWords } from "../wschats";
import { nameAt } from "../wsmemory";
import { wsColorOf, type WsList } from "../workspaces";
import { WORKSPACE_SCOPE, wsDockKey } from "../wsdock";
import { TerminalTabs } from "../workbench/TerminalTabs";
import { ago } from "../workbench/model";
import * as Icons from "../icons";
import { usePaneSettings } from "./usePaneSettings";
import { wsChatPaneKey } from "./keys";

const NOOP = () => {};

export function ChatWindow({ ws, conv }: { ws: string; conv: string }) {
  const { settings, hydratedTick, updateSettings } = usePaneSettings();
  const [err, setErr] = useState("");
  const fail = useCallback((e: unknown) => {
    const m = String(e instanceof Error ? e.message : e);
    setErr(m);
    invoke("log_event", { level: "error", msg: `pane: ${m}` }).catch(() => {});
  }, []);
  const gen = useEngine().gen;

  // ── the workspace: its name and colour (`workspaces_list`, console-shaped
  // like main's), read again on a new engine and when the window comes back ──
  const [list, setList] = useState<WsList | null>(null);
  const read = useCallback(() => {
    invoke<WsList>("workspaces_list").then((l) => setList((cur) => JSON.stringify(cur) === JSON.stringify(l) ? cur : l)).catch(fail);
  }, [fail]);
  useEffect(() => { read(); }, [read, gen]);
  useEffect(() => {
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [read]);
  const def = list?.workspaces.find((w) => w.id === ws) ?? null;

  // ── its chats: the one workspace's list and the sessions push, as main ──
  const live = useWsChats(true, useRef([ws]).current, list);
  useEffect(() => { void live.refresh(ws); /* a new engine */ }, [gen]); // eslint-disable-line react-hooks/exhaustive-deps
  const info = live.of(ws);
  const rows = live.rows(ws);
  const row = rows.find((r) => r.chat.id === conv) ?? null;
  /** The workspace was removed, or the chat deleted, while it was out. */
  const gone: null | "workspace" | "chat" = list && !def ? "workspace" : info && !row ? "chat" : null;

  // Why this chat has no worktrees tools, as main says it.
  const [mcp, setMcp] = useState<string | null>(null);
  useEffect(() => {
    invoke<{ state?: string; worktrees_bin?: string | null } | null>("mcp_status", { repo: null }).then((s) => setMcp(mcpWords(s))).catch(() => setMcp(null));
  }, []);

  // ── the right rail: the workspace's Terminal, in this window's own state ──
  const [termOpen, setTermOpen] = useState(false);
  const dk = wsDockKey(ws);
  const setTermMap = (field: "term_tabs" | "term_tab_active", v: unknown) =>
    updateSettings((prev) => ({ [field]: { ...((prev[field] as Record<string, unknown>) ?? {}), [dk]: v } }));

  // ── links out: to main (§4.11) ──
  const showInMain = (memory: string | null, change: string | null) => {
    invoke("pane_show_in_main", { key: `ws:${ws}`, ...(memory !== null ? { memory } : {}), ...(change !== null ? { change } : {}) }).catch(fail);
  };
  const ctl = (
    <span className="pane-ctl" role="group" aria-label="This window">
      <button className="icon-btn" data-testid="pane-main" title="Main window" aria-label="Main window"
        onClick={() => { invoke("raise_window").catch(fail); }}><Icons.AppWindow size={14} /></button>
      <button className="icon-btn" data-testid="pane-dock" title="Dock to main" aria-label="Dock to main"
        onClick={() => { invoke("pane_dock", { act: null }).catch(fail); }}><Icons.DockToMain size={14} /></button>
    </span>
  );

  if (gone) {
    return (
      <div className="appwrap pane-window" data-testid="pane-window">
      <div className="pane-gone" role="alert" data-testid="pane-gone">
        <div className="te-title"><b>{gone === "workspace" ? "This workspace" : "This chat"}</b> is gone.</div>
        <div className="pane-gone-why">{gone === "workspace" ? "The workspace was removed." : "The chat was deleted."}</div>
        <button className="enter-btn" data-testid="pane-gone-close"
          onClick={() => { invoke("pane_close", { key: wsChatPaneKey(ws, conv) }).catch(fail); }}>Close</button>
      </div>
      </div>
    );
  }

  return (
    <div className="appwrap pane-window" data-testid="pane-window">
      {err && <div className="pane-banner" role="alert" onClick={() => setErr("")}>{err}</div>}
      <div className="app pane-chat" data-testid="pane-chat" style={{ gridTemplateColumns: "minmax(0, 1fr) var(--rail-w)" }}>
      <div className="pane-chat-body">
        <div className="pane-chat-main wsf" data-ws-color={def ? wsColorOf(def) ?? undefined : undefined}>
          <header className="topbar wsf wsf-top" data-testid="pane-chat-top">
            <span className="wsf-name" data-testid="ws-frame-name" title={def?.name}><Icons.Layers size={13} /><span className="wsf-name-t">{def?.name ?? "Workspace"}</span></span>
            <span className="controls">{ctl}</span>
          </header>
          <div className="wsf-mid" data-testid="ws-mid">
            {info && row ? (
              <WorkspaceChatColumn ws={{ id: ws, name: def?.name ?? "" }} info={info} rows={rows} conv={conv} live={live} ago={ago}
                terminalCmd={settings.terminal_cmd} uiRem={settings.ui_rem} gen={gen}
                // Another chat of the workspace (its menu lists them): main shows it.
                open={(c) => { if (c !== conv) invoke("pane_show_in_main", { key: wsChatPaneKey(ws, c) }).catch(fail); }}
                away={() => { invoke("pane_close", { key: wsChatPaneKey(ws, conv) }).catch(fail); }}
                landed={NOOP}
                showChange={(commit) => showInMain(null, commit)}
                openMemory={(path) => showInMain(path ?? "MEMORY.md", null)}
                nameOf={(p) => nameAt(null, p)}
                // No document of the workspace is open in this window to save.
                ready={async () => true}
                memoryTick={0} memoryChanged={NOOP}
                openTerminalApp={(session) => { invoke("open_terminal", { cmd: settings.terminal_cmd, session }).catch(fail); }}
                mcp={mcp ? { words: mcp, setUp: () => invoke("raise_window").catch(fail) } : null}
                onError={fail} />
            ) : (
              <div className="term-empty"><div className="term-empty-card"><div className="te-title">{live.error(ws) ?? "Reading the chat…"}</div></div></div>
            )}
          </div>
        </div>
        {termOpen && (
          <aside className="dock ws-dock wsf" data-testid="ws-dock" data-panel="terminal" style={{ flex: "0 0 420px" }}>
            <div className="dock-tabs">
              <span className="dock-title">Terminal</span>
              <span className="dock-spacer" />
              <button className="icon-btn" data-testid="ws-dock-close" title="Close panel" aria-label="Close panel" onClick={() => setTermOpen(false)}><Icons.X size={14} /></button>
            </div>
            <div className="dock-body">
              <TerminalTabs key={dk} repo={WORKSPACE_SCOPE} slug={ws} sessionUp
                termVersion={gen} focusToken={0} addToken={0} hydratedTick={hydratedTick}
                names={(settings.term_tab_names ?? {})[dk] ?? {}}
                onRename={(index, name) => updateSettings((prev) => {
                  const names = { ...((prev.term_tab_names ?? {})[dk] ?? {}) };
                  if (name === null) delete names[index]; else names[index] = name;
                  return { term_tab_names: { ...(prev.term_tab_names ?? {}), [dk]: names } };
                })}
                tabs={(settings.term_tabs ?? {})[dk] ?? []} onTabs={(ids) => setTermMap("term_tabs", ids)}
                activeTab={(settings.term_tab_active ?? {})[dk] ?? null} onActiveTab={(i) => setTermMap("term_tab_active", i)}
                onError={fail} root="" />
            </div>
          </aside>
        )}
      </div>
        <nav className="rail rail-right">
          {/* The workspace's Memory, Ideas and Overview join this rail with
              slice G (see the head of this file). */}
          <button className={"rail-icon" + (termOpen ? " active" : "")} data-dock-tab="terminal" data-testid="pane-chat-terminal"
            aria-pressed={termOpen} aria-label="Terminal" title={termOpen ? "hide terminal" : "Terminal"}
            onClick={() => setTermOpen((v) => !v)}><Icons.SquareTerminal size={17} /></button>
        </nav>
      </div>
    </div>
  );
}
