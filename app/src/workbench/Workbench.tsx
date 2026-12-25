import { useState } from "react";
import { lowerRange } from "../settings";
import { type Workspace, type Surface, type DockPatch, type Draft } from "./model";
import { TerminalTabs } from "../workbench/TerminalTabs";
import { type PlanUsage } from "../planUsage";
import { HARNESSES, HARNESS_LABEL, type Harness } from "../harness";

import { invoke } from "../ipc";
import { WORKSPACE_SCOPE, wsDockKey } from "../wsdock";

import { RemoteNotice } from "../EngineGate";

import { openUrl } from "@tauri-apps/plugin-opener";

import * as Icons from "../icons";

import { type Grip } from "../arrange";

import { TerminalPane } from "../TerminalPane";

import { AgentViewSwitch, ChatPane } from "../ChatPane";
import { OtherAgents } from "../OtherAgents";
import { LaneShareBar, LaneThread, openShareDialog } from "../LaneShare";

import { DocsPane } from "../DocsPane";
import { PlanPane } from "../PlanPane";
import { FilesPane, FileView } from "../FilesPane";

import { type Offer } from "../offers";

import { cliSkew, type PlanningStatus } from "../PlanningPanel";

import { StatusBody } from "../StatusSheet";

import { fromDevice, instructionLine, clientSendLine, instructionTitle, launchedTitle, deviceLabel } from "../provenance";

import { laneLines } from "../lanetree";
import { type WsTab } from "../navHistory";
import { agentViewFor, lowerFracFor, placeKey, type PlacePanels, type Settings } from "../settings";

import { wsColorOf, type WsDef } from "../workspaces";

import { WorkspaceTopBar } from "../WorkspaceFrame";

import { type ChatPick } from "../wschats";

import { remoteTitle, remoteWebUrl } from "../remote";
import { PrsPane } from "../PrsPane";
import { ageOf, prOfPlace, prSummary } from "../prs";

import { GuestSpace } from "../GuestSession";

import { type DiskScope } from "../diskmodel";

import { Declared, AgentSession, Place, closeKey, EMPTY_PATHS, EMPTY_PLACES, basename, nameOf, RailTab, DockRailItem, NEXT_FILES_LAYOUT } from "./model";
import { DockRailGroup, WorkspaceDockTerminal, OffersRailButton, TmuxBanner } from "./Chrome";
import { TitleEditor, HeaderBranch } from "./BranchControls";
import { UsageMeter } from "./Usage";
import { ClaudeStatusInfo, StatusChip } from "./Status";

export type WorkbenchProps = {
  ord: Record<string, number>;
  tmuxOk: boolean;
  recheckTmux: () => Promise<boolean>;
  groupChatOn: boolean;
  guestOpen: boolean;
  selected: Place | null;
  sel: { repo: string; slug: string; } | null;
  navButtons: React.JSX.Element;
  /** The phone layout's header (PhoneShell.tsx), drawn instead of ours. */
  phoneHeader?: React.ReactNode;
  /** On a phone, the agent views chosen there, in place of the stored ones. */
  phoneViews?: Settings["place_panels"];
  /** A pane window's own controls (Main window, Dock to main), at the right
   *  end of the place's top bar, after ⋯. Main passes none. */
  paneEnd?: React.ReactNode;
  placeWsAll: WsDef[];
  placeWs: WsDef | null;
  backToWs: (id: string) => void;
  setPlaceWsPick: React.Dispatch<React.SetStateAction<{ x: number; y: number; } | null>>;
  renaming: boolean;
  setTitle: (repo: string, slug: string, title: string) => void;
  setRenaming: React.Dispatch<React.SetStateAction<boolean>>;
  showBranch: boolean;
  doSwitch: (branch: string) => Promise<boolean>;
  fail: (e: unknown) => void;
  remoteBase: Record<string, string | null>;
  fit: import("../settings").Fit;
  prs: { reply: import("../prs").PrsReply | null; refresh: (maxAgeSecs: number) => void; };
  prsOn: boolean;
  ws: Workspace | null;
  wsChats: import("../useWsChats").WsChatsLive;
  selectPlace: (repo: string, p: Place) => void;
  enterPlace: (repo: string, p: Place, opts?: { fresh?: boolean; }) => void;
  settings: Settings;
  togglePin: (repo: string, p: Place) => void;
  menu: "more" | null;
  closeMenu: () => void;
  setConfirmRm: React.Dispatch<React.SetStateAction<string | null>>;
  setMenu: React.Dispatch<React.SetStateAction<"more" | null>>;
  shareStart: (repo: string, slug: string) => boolean;
  confirmRm: string | null;
  closeSess: string;
  closeFromMenu: (repo: string, slug: string, armed: boolean) => Promise<void>;
  liveHere: Harness[];
  openSwitch: (to: Harness, repo?: string | undefined, place?: Place | null) => void;
  openStatus: (repo: string, slug: string) => void;
  copyText: (text: string) => void;
  removeSelected: () => void;
  workspaceLabel: { id: string; name: string; color: "blue" | "purple" | "green" | "amber" | "orange" | "red" | "teal" | "gray" | null; counts: string; } | null;
  wsShown: WsDef | null;
  ideaShown: boolean;
  diskOpen: DiskScope | null;
  wsMenuAt: (e: React.MouseEvent, id: string) => void;
  wsChatsOn: boolean;
  wsStart: { ws: string; why: string | null; tidy?: boolean; } | null;
  startChat: (id: string, tidy?: boolean, pick?: ChatPick) => Promise<void>;
  chatMore: (id: string, testid: string) => React.JSX.Element;
  spaceRef: (el: HTMLElement | null) => void;
  requestOpenAgent: (provider: Harness) => void;
  planProvider: Harness;
  selectedAgents: Record<Harness, AgentSession> | null;
  settingsReady: boolean;
  setActiveProvider: React.Dispatch<React.SetStateAction<Harness>>;
  /** Show another of the agents live in this place. */
  showAgent: (h: Harness) => void;
  /** Keep this one and close the others (the app's own window only). */
  keepAgent?: (h: Harness, others: readonly Harness[]) => void;
  dockShown: boolean;
  gripProps: (g: Grip) => { className: string; "data-grip": Grip; title: string; "aria-label": string; onPointerDown: (e: React.PointerEvent<HTMLButtonElement>) => void; onPointerMove: (e: React.PointerEvent<HTMLButtonElement>) => void; onPointerUp: () => void; onPointerCancel: () => void; onClick: (e: React.MouseEvent<HTMLButtonElement>) => void; };
  setChatView: (key: string, provider: Harness, on: boolean) => void;
  /** The place a chat link opened: its chat shows, whatever its own view. */
  linkedChat?: string | null;
  /** What that link opened: at the top of the chat, or of a place with none. */
  linkNote?: React.ReactNode;
  engineGen: number;
  termVersion: number;
  termFocus: number;
  openPathFromTerm: (path: string, line?: number, col?: number) => void;
  findOn: Surface | null;
  findToken: number;
  closeFind: () => void;
  busyPaths: Set<string>;
  waitingBy: Record<string, Set<string>> | null;
  waitingPaths: Set<string>;
  donePaths: Map<string, number>;
  draftPaths: Map<string, Draft>;
  placesToken: number;
  updateSettings: (patch: Partial<Settings> | ((prev: Settings) => Partial<Settings>)) => void;
  statusSheet: { repo: string; slug: string; } | null;
  mutate: (p: Promise<unknown>) => Promise<void>;
  openRemove: (repo: string, slug: string) => void;
  patchDeclared: (repo: string, slug: string, patch: Partial<NonNullable<Declared>>, effective?: string) => void;
  refresh: () => Promise<false | undefined>;
  usage: { info: PlanUsage[] | null; nowSec: number; };
  statusChipHost: "strip" | "footer" | null;
  remoteNoticeHost: "strip" | "footer" | null;
  claudeStatus: ClaudeStatusInfo | null;
  remoteNotice: import("../devices").RemoteStatus | null;
  wsDock: string | null;
  workspacePanelTitle: string | undefined;
  /** A place's dock tab ("plan" is the place's own planning files, PlanPane),
   *  or a workspace's. */
  railTab: "terminal" | "files" | "docs" | "plan" | "prs" | "workspace" | WsTab;
  dockLeft: boolean;
  onDockResize: (e: React.MouseEvent) => void;
  DOCK_RAIL: { key: Settings["dock_tab"]; track: string; icon: React.JSX.Element; title: string; }[];
  shownTab: "plan" | "terminal" | "files" | "docs" | "prs" | "workspace";
  reloadFiles: () => void;
  openDockFile: (path: string, at?: { line?: number; col?: number; }) => void;
  updatePanels: (patch: DockPatch | ((cur: PlacePanels) => DockPatch), workspace?: { id: string; terminal?: boolean; }) => void;
  mainOfSel: Place | null;
  mainSession: string | null;
  mainHarness: Harness | null;
  setNotice: React.Dispatch<React.SetStateAction<string>>;
  selectSlug: (repo: string, slug: string) => void;
  dockWorkspace: () => React.JSX.Element;
  workedAt: (p: Place) => number;
  pageVisible: boolean;
  activityOf: (p: Place) => "busy" | "waiting" | "";
  eff: Settings;
  planning: PlanningStatus | null;
  docsBaseline: (p: Place) => number;
  setDocsCollapsed: (repo: string, slug: string, paths: string[]) => void;
  pickDoc: (repo: string, slug: string, path: string) => void;
  docsPick: Record<string, string>;
  docsKnown: React.RefObject<Record<string, Set<string>>>;
  dockFile: string | null;
  revealToken: number;
  dockAt: import("../CodeView").CodeMark | null;
  clearDockAt: () => void;
  editIn: (path: string) => void;
  setReading: React.Dispatch<React.SetStateAction<boolean>>;
  newTermToken: number;
  hydratedTick: number;
  renameTermTab: (repo: string, slug: string, index: number, name: string | null) => void;
  setTermTabs: (repo: string, slug: string, ids: number[]) => void;
  setTermTab: (repo: string, slug: string, index: number | null) => void;
  navShellGoto: { id: number; seq: number; } | null;
  onTermFront: (repo: string, slug: string, id: number | null | undefined) => void;
  lowerOn: boolean;
  spaceH: number;
  lowerFocus: number;
  setWorkspaceDockBody: React.Dispatch<React.SetStateAction<HTMLDivElement | null>>;
  wsTerminal: boolean;
  wsTerminalAvailable: boolean;
  reading: boolean;
  merged: boolean;
  dockRailItems: DockRailItem[];
  dockLower: "terminal" | null;
  dockWhy: "select a place first" | "window too narrow" | null;
  railMarks: Partial<Record<RailTab, "fresh" | "waits">> | undefined;
  onDockRailPick: (key: RailTab, on: boolean) => void;
  offers: Offer[];
  showReleaseNotes: () => Promise<void>;
  home: React.ReactNode;
  workspace: React.ReactNode;
  diskView: React.ReactNode;
};

export function Workbench({
  ord,
  tmuxOk,
  recheckTmux,
  groupChatOn,
  guestOpen,
  selected,
  sel,
  navButtons,
  phoneHeader,
  phoneViews,
  paneEnd,
  placeWsAll,
  placeWs,
  backToWs,
  setPlaceWsPick,
  renaming,
  setTitle,
  setRenaming,
  showBranch,
  doSwitch,
  fail,
  remoteBase,
  fit,
  prs,
  prsOn,
  ws,
  wsChats,
  selectPlace,
  enterPlace,
  settings,
  togglePin,
  menu,
  closeMenu,
  setConfirmRm,
  setMenu,
  shareStart,
  confirmRm,
  closeSess,
  closeFromMenu,
  liveHere,
  openSwitch,
  openStatus,
  copyText,
  removeSelected,
  workspaceLabel,
  wsShown,
  ideaShown,
  diskOpen,
  wsMenuAt,
  wsChatsOn,
  wsStart,
  startChat,
  chatMore,
  spaceRef,
  requestOpenAgent,
  planProvider,
  selectedAgents,
  settingsReady,
  setActiveProvider,
  showAgent,
  keepAgent,
  dockShown,
  gripProps,
  setChatView,
  linkedChat,
  linkNote,
  engineGen,
  termVersion,
  termFocus,
  openPathFromTerm,
  findOn,
  findToken,
  closeFind,
  busyPaths,
  waitingBy,
  waitingPaths,
  donePaths,
  draftPaths,
  placesToken,
  updateSettings,
  statusSheet,
  mutate,
  openRemove,
  patchDeclared,
  refresh,
  usage,
  statusChipHost,
  remoteNoticeHost,
  claudeStatus,
  remoteNotice,
  wsDock,
  workspacePanelTitle,
  railTab,
  dockLeft,
  onDockResize,
  DOCK_RAIL,
  shownTab,
  reloadFiles,
  openDockFile,
  updatePanels,
  mainOfSel,
  mainSession,
  mainHarness,
  setNotice,
  selectSlug,
  dockWorkspace,
  workedAt,
  pageVisible,
  activityOf,
  eff,
  planning,
  docsBaseline,
  setDocsCollapsed,
  pickDoc,
  docsPick,
  docsKnown,
  dockFile,
  revealToken,
  dockAt,
  clearDockAt,
  editIn,
  setReading,
  newTermToken,
  hydratedTick,
  renameTermTab,
  setTermTabs,
  setTermTab,
  navShellGoto,
  onTermFront,
  lowerOn,
  spaceH,
  lowerFocus,
  setWorkspaceDockBody,
  wsTerminal,
  wsTerminalAvailable,
  reading,
  merged,
  dockRailItems,
  dockLower,
  dockWhy,
  railMarks,
  onDockRailPick,
  offers,
  showReleaseNotes,
  home,
  workspace,
  diskView
}: WorkbenchProps) {
  const [planPath, setPlanPath] = useState<string | null>(null);
  const [askingMain, setAskingMain] = useState(false);
  // ── lower-slot splitter: a GUIDE line follows the pointer and the split is
  //    written once, on release. Live writes would refit the shell per pause
  //    (the 80ms settle coalesces a steady drag, not a hesitant one), and every
  //    distinct grid is a SIGWINCH and a reprinted prompt. ──
  const [lowerGuide, setLowerGuide] = useState<number | null>(null);
  const onLowerSplit = (e: React.MouseEvent) => {
    e.preventDefault();
    const dock = (e.currentTarget as HTMLElement).closest(".dock");
    if (!dock) return;
    const r = dock.getBoundingClientRect();
    // Clamped to what THIS column can hold (`lowerRange`), so a release can
    // never turn the slot into a tab — there is no control to bring it back.
    const range = lowerRange(r.height);
    if (!range) return;
    const fracAt = (y: number) => Math.min(range[1], Math.max(range[0], (r.bottom - y) / r.height));
    const guideAt = (y: number) => setLowerGuide(Math.round(r.height * (1 - fracAt(y))));
    guideAt(e.clientY);
    const move = (ev: MouseEvent) => guideAt(ev.clientY);
    const up = (ev: MouseEvent) => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
      setLowerGuide(null);
      const frac = Math.round(fracAt(ev.clientY) * 100) / 100;
      if (frac !== settings.dock_lower_frac) updateSettings({ dock_lower_frac: frac });
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  return (<>
<div className="space" style={{ order: ord.space }}>
        {/* tmux missing is an APP-level condition, not a per-place one, so it
            stays above the space header rather than under it. */}
        {!tmuxOk && <TmuxBanner onRecheck={recheckTmux} />}
        {/* A share open as a guest covers the workbench rather than replacing
            it: the terminals underneath keep their size, so tmux sees no
            resize, and they are as they were when the share closes. */}
        {groupChatOn && guestOpen && <div className="guest-overlay"><GuestSpace /></div>}

        {phoneHeader}
        {selected && sel && !phoneHeader && (
          <>
            <header className="topbar place-topbar">
              {navButtons}
              <div className="identity">
                {/* Which workspace: where its card was clicked, and the way back. */}
                {placeWsAll.length > 0 && (
                  <span className="wsd-crumb" data-ws-color={placeWs ? wsColorOf(placeWs) ?? undefined : undefined}>
                    <button className="wsf-name" data-testid="place-ws" data-track="topbar.workspace"
                      title={placeWs ? `Back to ${placeWs.name}` : "This project is in several workspaces"}
                      onClick={(e) => { if (placeWs) backToWs(placeWs.id); else { const r = e.currentTarget.getBoundingClientRect(); setPlaceWsPick({ x: r.left, y: r.bottom + 4 }); } }}>
                      <span className="wsd-crumb-in"><Icons.Layers size={13} /><span className="wsf-name-t">{placeWs ? placeWs.name : `${placeWsAll.length} workspaces ▾`}</span></span>
                    </button>
                    <span className="topbar-proj-sep" aria-hidden="true">▸</span>
                  </span>
                )}
                {/* Which project this place belongs to — the same name the nav's
                    project header shows (`basename(root)`). `(main)` named after
                    its own project would read "x / ◆ x", so it says it once.
                    Display only: the separator is a real text node (a `::before`
                    on an ellipsising span dangles) and sits OUTSIDE the name so
                    the name can ellipsise without taking it along. */}
                {!(selected.is_main && nameOf(selected) === basename(sel.repo)) && (
                  <span className="topbar-proj" title={sel.repo} data-track="topbar.project">
                    <span className="topbar-proj-name">{basename(sel.repo)}</span>
                    <span className="topbar-proj-sep" aria-hidden="true">/</span>
                  </span>
                )}
                {renaming ? (
                  <TitleEditor
                    key={sel.repo + "|" + sel.slug}
                    initial={selected.declared?.title ?? ""}
                    slug={selected.slug}
                    onCommit={(v) => setTitle(sel.repo, sel.slug, v)}
                    onCancel={() => setRenaming(false)}
                  />
                ) : (
                  <>
                    <b
                      className="slug"
                      data-track="topbar.name"
                      title={selected.declared?.title ? "Double-click to rename" : "Double-click to name this place"}
                      onDoubleClick={() => setRenaming(true)}
                    >
                      {selected.is_main ? "◆ " : ""}{nameOf(selected)}
                    </b>
                    {/* renamed: the slug still names the directory and the tmux
                        session, so it stays on screen rather than being replaced
                        — and when the branch chip is suppressed (see
                        `showBranch`: the branch equals the slug) it stands for
                        the branch too, which is what its title then says. */}
                    {selected.declared?.title?.trim() ? (
                      <span
                        className="slug-alias"
                        title={
                          showBranch
                            ? "worktree directory and tmux session name"
                            : "worktree directory, tmux session and branch"
                        }
                      >
                        {selected.slug}
                      </span>
                    ) : null}
                  </>
                )}
                {/* On a worktree the chip IS the switcher now. `showBranch` is
                    false whenever the branch equals the slug — the common case,
                    and one that would have left most places with nothing to
                    click — so the button stays and collapses to its icon there,
                    with the name beside it standing for the branch. `(main)`
                    keeps a plain chip: switching the branch under the main
                    checkout is not something this row should offer. */}
                {selected.is_main
                  ? showBranch && <span className="branch">{selected.branch}</span>
                  : (
                    <HeaderBranch
                      key={"branch|" + sel.repo + "|" + sel.slug}
                      repo={sel.repo}
                      slug={sel.slug}
                      branch={selected.branch}
                      showText={showBranch}
                      onSwitch={doSwitch}
                      onError={fail}
                    />
                  )}
                {/* The place on its remote, one click from the branch it names.
                    Rendered only once the base is KNOWN for this repo (see
                    `remoteBase`): a repo with no origin gets no link at all,
                    not a link that apologises. Which page is remote.ts's rule
                    — the branch's tree when it is on origin, the repo home
                    otherwise — and the tooltip says which, as the URL. */}
                {(() => {
                  const base = remoteBase[sel.repo];
                  if (!base) return null;
                  const url = remoteWebUrl(base, selected);
                  return (
                    <button className="icon-btn remote-link" data-track="topbar.remote" data-testid="topbar-remote"
                      title={`Open ${remoteTitle(url)}`}
                      onClick={() => openUrl(url).catch(fail)}>
                      <Icons.ExternalLink size={13} />
                    </button>
                  );
                })()}
                {/* This branch's PR — by the place's LOCAL branch, never its
                    upstream (prs.ts / core `pr_for`). Hue in the DOT only; the
                    words stay --txt-hi/--txt-dim, the status-chip contrast rule.
                    Goes with the other badges in the squeeze. A merged PR stays
                    here until the place is removed: a squash-merge is invisible
                    to git, and this is the one place that says it landed. */}
                {!fit.tight && (() => {
                  const pr = prOfPlace(prs.reply, sel.slug);
                  if (!pr || !prsOn) return null;
                  return (
                    <button className="pr-chip" data-track="topbar.pr" data-testid="topbar-pr"
                      title={`${prSummary(pr)} — open on GitHub`}
                      onClick={() => openUrl(pr.url).catch(fail)}>
                      <span className={"pr-dot " + pr.tone} aria-hidden="true" />
                      <span className="pr-chip-num">#{pr.number}</span>
                      <span className="pr-chip-label">{pr.label}</span>
                    </button>
                  );
                })()}
                {/* squeezed window: the badges go, not the name — every fact
                    here is also in the nav row.
                    No "live" badge here: the controls carry one already (it
                    doubles as the Close affordance), and the header said it
                    twice, a hand's width apart.
                    ↓ is main-only, for the same reason as the nav glyphs: on a
                    worktree "the base moved" is not news. `is_main && behind`
                    also decides whether the badge renders at all, so a clean
                    worktree whose base advanced shows nothing rather than "↑0".
                    The lifecycle chip only speaks when it disagrees with the
                    dot — "active" beside a live session is a label for a fact
                    already on screen. */}
                {!fit.tight && (
                  <span className="status-cluster">
                    {selected.dirty && <span className="s dirty">● {selected.dirty_files ?? ""}</span>}
                    {(!!selected.ahead || (selected.is_main && !!selected.behind)) && (
                      <span className="s ab" title="vs the base branch">
                        {selected.ahead ? `↑${selected.ahead}` : ""}
                        {selected.ahead && selected.is_main && selected.behind ? " " : ""}
                        {selected.is_main && selected.behind ? `↓${selected.behind}` : ""}
                      </span>
                    )}
                    {selected.lifecycle_effective !== "active" && (
                      <span className={"life " + selected.lifecycle_effective}>{selected.lifecycle_effective}</span>
                    )}
                    {/* Its line (lane-children §8): who started it, where it was
                        moved, where its reports go, how many lanes it started.
                        One row here, every line in the tooltip; a click goes to
                        the starter when it is a place of this project. */}
                    {(() => {
                      const here = ws?.projects.find((v) => v.root === sel.repo)?.snapshot?.places ?? [];
                      const lines = laneLines(selected.lineage, (slug) => {
                        const p = here.find((x) => x.slug === slug);
                        return !!p && !p.tmux_session.up;
                      }, (at) => new Date(at * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short" }), (addr) => {
                        // `workspace:<ws>/<chat>`: its title, when this window has its list.
                        const m = /^workspace:([^/]+)\/(.+)$/.exec(addr);
                        return m ? wsChats.of(m[1])?.chats.find((c) => c.id === m[2])?.title ?? null : null;
                      });
                      if (!lines.length) return null;
                      const st = selected.lineage?.starter;
                      const to = st && "place" in st && !st.project && !st.chat && !st.idea && !st.removed ? here.find((x) => x.slug === st.place) ?? null : null;
                      return to ? (
                        <button type="button" className="s lane-line link" data-testid="lane-line" title={lines.join("\n")}
                          onClick={() => selectPlace(sel.repo, to)}>↳ {lines.join(" · ")}</button>
                      ) : <span className="s lane-line" data-testid="lane-line" title={lines.join("\n")}>↳ {lines.join(" · ")}</span>;
                    })()}
                    {/* §7.3: an instruction file a paired device wrote here,
                        marked out of band — never inside the file. */}
                    {fromDevice(selected.declared?.last_remote_instruction) && (
                      <span className="s remote-edit" data-testid="remote-instruction"
                        title={instructionTitle(selected.declared!.last_remote_instruction!)}>
                        <span className="remote-dot" aria-hidden="true" />
                        {instructionLine(selected.declared!.last_remote_instruction!)}
                      </span>
                    )}
                    {clientSendLine(selected.declared?.last_remote_send) && (
                      <span className="s remote-edit" data-testid="client-send">
                        <span className="remote-dot" aria-hidden="true" />
                        {clientSendLine(selected.declared?.last_remote_send)}
                      </span>
                    )}
                  </span>
                )}
              </div>

              <div className="controls">
                {/* the dock toggle moved to the right rail — it lives next to
                    the thing it opens, and no longer collides with the Places ▤ */}
                {selected.tmux_session.up ? (
                  <>
                    <span className="live-badge" title="session live"><span className="status-dot on" /> live</span>
                    {/* Which profile this LIVE session is actually running, and
                        whether it has drifted from the profile as edited since.
                        Deliberately says "rules/model/MCP": skills are symlinked
                        and reach a running session already, so claiming the badge
                        covers them would be a lie. */}
                    {selected.profile_name || selected.profile_stale ? (
                      <span
                        className={"live-badge profile-badge" + (selected.profile_stale ? " stale" : "")}
                        title={
                          !selected.profile_stale
                            ? `AI profile: ${selected.profile_name}`
                            : selected.profile_name
                              ? `This session started with an older version of “${selected.profile_name}”. Restart it to apply your rules/model/MCP edits (skill edits already apply).`
                              // Started before a profile was bound to this repo:
                              // the backend flags it stale with no name, and the
                              // badge used to render nothing at all for it.
                              : "This session started before a profile was bound to this repo. Restart it to apply that profile."
                        }
                      >
                        {selected.profile_name ?? "unprofiled"}
                        {selected.profile_stale ? " · restart to apply" : ""}
                      </span>
                    ) : null}
                    {/* §7.5: this live agent was launched from a paired device. */}
                    {fromDevice(selected.declared?.launched_by) && (
                      <span className="live-badge device-badge" data-testid="launched-by"
                        title={launchedTitle(selected.declared!.launched_by!)}>
                        from {deviceLabel(selected.declared!.launched_by!)}
                      </span>
                    )}
                  </>
                ) : (
                  <button className="enter-btn with-icon" onClick={() => enterPlace(sel.repo, selected)}>Enter <Icons.ChevronRight size={13} /></button>
                )}
                {!settings.quiet_chrome && <button className={"icon-btn" + (selected.declared?.pinned ? " on" : "")} data-track="place.pin" title={selected.declared?.pinned ? "unpin" : "pin"}
                  onClick={() => togglePin(sel.repo, selected)}>
                  <Icons.Pin filled={!!selected.declared?.pinned} />
                </button>}

                {/* Show all restores the original header menu. The row menu
                    holds these actions in both modes. */}
                {!settings.quiet_chrome && <div className="menu-wrap">
                  <button className="ctrl icon-only" title="more actions" onClick={() => (menu === "more" ? closeMenu() : (setConfirmRm(null), setMenu("more")))}><Icons.Ellipsis /></button>
                  {menu === "more" && (
                    <div className="popover right">
                      {groupChatOn && shareStart(sel.repo, sel.slug) && (
                        <button className="pop-item" data-testid="topbar-share" onClick={() => { closeMenu(); openShareDialog(sel.repo, sel.slug); }}>
                          Share this session…
                        </button>
                      )}
                      {selected.tmux_session.up && (
                        confirmRm === closeKey(sel.repo, sel.slug) ? (
                          <button className="pop-item danger armed"
                            data-track="place.close.confirm"
                            title={`${closeSess} was adopted, not opened under this repo's name — killing it takes the WHOLE session, every window and pane in it`}
                            onClick={() => closeFromMenu(sel.repo, sel.slug, true)}>Kill {closeSess} — whole session?</button>
                        ) : (
                          <button className="pop-item" title="end the tmux session — the worktree stays"
                            onClick={() => closeFromMenu(sel.repo, sel.slug, false)}>Close session</button>
                        )
                      )}
                      {liveHere.length === 1 && (
                        <button className="pop-item" data-testid="topbar-switch-agent" onClick={() => {
                          closeMenu();
                          openSwitch(liveHere[0]);
                        }}>
                          Switch agent…
                        </button>
                      )}
                      {/* Live sessions only. A session-less place shows the same
                          check inline in the main window (it is all that is
                          there), so the item would open a sheet over a copy of
                          itself. */}
                      {selected.tmux_session.up && (
                        <button className="pop-item" data-testid="topbar-status"
                          onClick={() => openStatus(sel.repo, sel.slug)}>Status check…</button>
                      )}
                      <button className="pop-item" onClick={() => { closeMenu(); setRenaming(true); }}>
                        {selected.declared?.title ? "Rename…" : "Name this place…"}
                      </button>
                      {selected.declared?.title && (
                        <button className="pop-item" onClick={() => { closeMenu(); setTitle(sel.repo, sel.slug, ""); }}>
                          Clear name (show <code>{selected.slug}</code>)
                        </button>
                      )}
                      <button className="pop-item" onClick={() => copyText(selected.path)}>Copy path</button>
                      {!selected.is_main && (
                        <button className="pop-item danger" data-testid="topbar-remove" onClick={removeSelected}>
                          Remove worktree…
                        </button>
                      )}
                    </div>
                  )}
                </div>}
                {paneEnd}
              </div>
            </header>
          </>
        )}

        {/* ── space body: terminal and dock, side by side under the header ──
            `position: relative` lives here now (it used to be on `.main`) so it
            anchors the reading overlay — which therefore reaches across the
            dock for free, instead of needing a negative inline offset. */}
        {workspaceLabel && wsShown && !diskOpen && (
          <WorkspaceTopBar ws={workspaceLabel} navButtons={navButtons} onMenu={(e) => wsMenuAt(e, wsShown.id)}
            newChat={wsChatsOn && (wsChats.of(wsShown.id)?.chats.length ?? 0) > 0 ? {
              busy: wsStart?.ws === wsShown.id && wsStart.why === null,
              run: () => void startChat(wsShown.id), more: chatMore(wsShown.id, "ws-frame-new-chat-more"),
            } : null} />
        )}
        <div className="space-body" ref={spaceRef}>
          <main className="main">
            {diskOpen ? (
              diskView
            ) : selected && sel ? (
              <>
                {liveHere.length === 0 && linkNote}
                {liveHere.length === 0 && !selected.tmux_session.up && (
                  <div className="agent-actions" aria-label="Agents in this place">
                    {HARNESSES.map((provider) => (
                      <button key={provider} className="ctrl sm" onClick={() => requestOpenAgent(provider)}>
                        Open {HARNESS_LABEL[provider]}
                      </button>
                    ))}
                  </div>
                )}
                {liveHere.length > 0 ? (
                  <div className="agent-grid">
                    {([planProvider] as const).filter((provider) => selectedAgents?.[provider].up).map((provider) => {
                      const viewKey = sel.repo + "|" + sel.slug;
                      const chatOn = settingsReady && (linkedChat === viewKey || (settings.chat_view && agentViewFor(phoneViews ? { ...settings, place_panels: phoneViews } : settings, viewKey, provider) === "chat"));
                      return (
                      <div className="agent-cell" key={provider} onFocusCapture={() => setActiveProvider(provider)}>
                        <div className="agent-label">
                          {/* Only beside an open reference column: with it closed there
                              is nothing to be left or right of, and a drop would move
                              something nobody can see. */}
                          {dockShown && <button {...gripProps("agent")}><Icons.GripVertical size={12} /></button>}
                          <span className="agent-name">
                            {HARNESS_LABEL[provider]}
                            {selectedAgents?.[provider].model && (
                              <span className="agent-model" title="the model this session last replied with">
                                {selectedAgents[provider].model}
                              </span>
                            )}
                          </span>
                          {settingsReady && (settings.chat_view || chatOn) && <AgentViewSwitch chat={chatOn} onChat={(on) => setChatView(viewKey, provider, on)} />}
                        </div>
                        <OtherAgents place={`${sel.repo}|${sel.slug}`} shown={provider} live={liveHere} onShow={showAgent} onKeep={keepAgent}
                          waits={(h) => !!waitingBy?.[h]?.has(selected.path)} />
                        {groupChatOn && <LaneShareBar repo={sel.repo} slug={sel.slug} harness={provider} up={!!selectedAgents?.[provider].up} />}
                        <div className="agent-row">
                        {/* The terminal stays mounted under the chat — hidden and
                            inert, at its own size — so no resize reaches the pty
                            and the way back keeps its scrollback. */}
                        <div className={"agent-body" + (chatOn ? " chatting" : "")}>
                          <div className="agent-term" inert={chatOn || undefined}>
                            <TerminalPane key={selectedAgents![provider].name + ":" + engineGen} provider={provider} session={selectedAgents![provider].name}
                              termVersion={termVersion} focusToken={termFocus} focusEnabled={provider === planProvider && !chatOn}
                              root={selected.path} onOpenPath={openPathFromTerm} onError={fail}
                              findOpen={findOn === "main" && !chatOn} findToken={findToken} onFindClose={closeFind} />
                          </div>
                          {chatOn && (
                            <ChatPane key={viewKey} linkNote={linkNote} repo={sel.repo} slug={sel.slug} path={selected.path}
                              provider={provider} session={selectedAgents![provider].name}
                              activity={busyPaths.has(selected.path) ? "busy"
                                : (waitingBy ? !!waitingBy[provider]?.has(selected.path) : waitingPaths.has(selected.path)) ? "waiting" : ""}
                              doneAt={donePaths.get(selected.path) ?? 0}
                              paneDraft={draftPaths.get(selected.path) ?? null}
                              uiRem={settings.ui_rem}
                              onTerminal={() => setChatView(viewKey, provider, false)}
                              onOpenPath={(path, at) => openPathFromTerm(path, at.line, at.col)}
                              reloadToken={placesToken} onError={fail} />
                          )}
                        </div>
                        {groupChatOn && <LaneThread repo={sel.repo} slug={sel.slug} session={selectedAgents![provider].name} up={!!selectedAgents?.[provider].up}
                          askNote={settings.use_these_ask_note} onNeverAsk={() => updateSettings({ use_these_ask_note: false })} />}
                        </div>
                      </div>
                      );
                    })}
                  </div>
                ) : selected.tmux_session.up ? (
                  /* A session with no agent in it: the launch stopped in the
                     shell before the agent ran (an rc file's question, such as
                     oh-my-zsh's update prompt, 2026-11-26). The snapshot's
                     agent rows count agent panes only, so this used to fall
                     through to "No live session" with no terminal, and nothing
                     the user typed could reach the question. */
                  <div className="agent-grid">
                    <div className="agent-cell" data-testid="place-no-agent">
                      <p className="agent-stalled" role="status">
                        <b>The agent did not start here.</b> Its terminal is below. The shell may be waiting on a question, such as an update prompt. Answer it there.
                      </p>
                      <div className="agent-row">
                        <div className="agent-body">
                          <div className="agent-term">
                            <TerminalPane key={selected.tmux_session.name + ":" + engineGen} session={selected.tmux_session.name}
                              termVersion={termVersion} focusToken={termFocus}
                              root={selected.path} onOpenPath={openPathFromTerm} onError={fail}
                              findOpen={findOn === "main"} findToken={findToken} onFindClose={closeFind} />
                          </div>
                        </div>
                      </div>
                    </div>
                  </div>
                ) : (
                  /* No session, so nothing is competing for this space — and the
                     one question a place with no session raises is whether it is
                     still worth having. So the whole status check lives here,
                     under the Enter hero, rather than behind a menu item: this
                     IS the check, so the menu item that would open a second copy
                     of it drops out (the topbar ⋯, and the nav/Home right-click
                     menu — the latter only for THIS place, since that menu also
                     opens over places whose check is nowhere on screen). Places
                     WITH a session keep the sheet, which is right when the
                     terminal owns the window. */
                  /* `term-empty-scroll` is the modifier that turns `.term-empty`
                     into a scroller. The base class is shared with the dock's
                     two shell empty-states, where the card must stay small and
                     centred on both axes — so the scrolling belongs to this
                     instance, not to the class. */
                  <div className="term-empty term-empty-scroll">
                    {/* Keyed by place: switching selection remounts the body, so
                        its per-place state (report, the read it fetched) can
                        never be carried over onto a different worktree. Same
                        trick as the StatusSheet's key below. */}
                    <div className="term-status" key={sel.repo + "|" + sel.slug}>
                      <div className="term-empty-card">
                        <div className="te-title">No live session for <b>{selected.slug}</b></div>
                        <button className="enter-btn big with-icon" onClick={() => enterPlace(sel.repo, selected)}>Enter <Icons.ChevronRight size={13} /> to start</button>
                      </div>
                      {/* ONE StatusBody on screen at a time, and the sheet wins
                          while it is open. `statusSheet` is tied to neither the
                          selection nor session liveness, so it can be up over
                          this host — the sheet's own place lost its session
                          under it, or it was opened from another place's
                          right-click menu — and two mounted bodies mean every
                          `status-*` testid twice (the harness selects on them),
                          two concurrent place_health fan-outs and two Ask
                          Claude buttons for one place. Suppressing THIS one is
                          the cheap half: it is behind a scrim and unreadable
                          anyway, it remounts from `healthCache` the instant the
                          sheet closes, and an "Ask Claude" it had in flight is
                          not lost — `ai_status_report` writes the read to the
                          store, so the next sweep returns it as `declared`. */}
                      {!statusSheet && <StatusBody
                        repo={sel.repo}
                        slug={sel.slug}
                        // The hero above is Enter; the act-on-it row drops its own.
                        hideEnter
                        onEnter={() => enterPlace(sel.repo, selected)}
                        // ⚠ set_lifecycle, never patchDeclared: `lifecycle_effective`
                        // is reconciled server-side, so an optimistic patch here would
                        // show a label the backend may not agree with. Same rule as the
                        // sheet below and the ctx menu.
                        onLifecycle={(label) => {
                          mutate(invoke("set_lifecycle", { repo: sel.repo, slug: sel.slug, label }));
                        }}
                        onRemove={() => openRemove(sel.repo, sel.slug)}
                        onCopy={copyText}
                        declared={selected.declared ?? null}
                        // patchDeclared FIRST, refresh second — the ordering is
                        // load-bearing for the same reason it is at the sheet's render
                        // site below: the patch is what stops a `list_workspace` sweep
                        // that was already in flight when the backend wrote the store
                        // from landing afterwards with pre-write declared state and
                        // blanking the report for a poll.
                        onReport={(r) => {
                          patchDeclared(sel.repo, sel.slug, { status_report: r });
                          refresh();
                        }}
                      />}
                    </div>
                  </div>
                )}

                {/* What is left of the status bar. The branch switcher moved
                    into the header chip (where it is reachable from Home-less
                    places and from every usage placement), and the tmux facts
                    were deleted outright — "up" is the nav dot, "pane0 claude"
                    is the agent dot, and the session name is the prefix plus the
                    slug already in the header. So the row exists only when it
                    is the usage meter's host: the meter, when there is usage to
                    show, and the status chip and the remote-access notice, which
                    follow the meter here (`statusChipHost`, `remoteNoticeHost`).
                    The chip and the notice share the far end (`.bar-end`), the
                    notice last: the chip comes and goes with Claude's health,
                    and the notice stays put while remote access is on. */}
                {((settings.usage_place === "footer" && usage.info) || statusChipHost === "footer" || remoteNoticeHost === "footer") && (
                  <footer className="statusbar">
                    {settings.usage_place === "footer" && usage.info && (
                      <UsageMeter info={usage.info} nowSec={usage.nowSec} shape="line" side="up" />
                    )}
                    {((statusChipHost === "footer" && claudeStatus) || remoteNoticeHost === "footer") && (
                      <span className="bar-end">
                        {statusChipHost === "footer" && claudeStatus && (
                          <StatusChip info={claudeStatus} side="up" onError={fail} />
                        )}
                        {remoteNoticeHost === "footer" && remoteNotice && <RemoteNotice st={remoteNotice} />}
                      </span>
                    )}
                  </footer>
                )}
              </>
            ) : wsShown || ideaShown ? null : (
              home
            )}
            {workspace}
          </main>

          {/* ── right dock: Files (browse + edit) / Terminal (embedded shell) ──
              A flex sibling of `main` inside the space body — no longer a grid
              column of its own. That is what puts it under the space header
              instead of beside it.

              And it is why `dock_side` reaches it with an `order` of its own
              rather than through `shell` above: that array orders the GRID's
              children, and the dock is not one of them. `.reading` is
              `position: absolute; inset: 0` against `.space-body`, so it keeps
              covering terminal and dock together either way round. */}
          {(wsDock || (dockShown && selected && sel)) && (
            <aside className={wsDock ? "dock ws-dock wsf" : "dock"} id={wsDock ? "workspace-dock" : undefined}
              aria-label={wsDock ? workspacePanelTitle : undefined} data-ws-color={wsDock ? workspaceLabel?.color ?? undefined : undefined}
              data-testid={wsDock ? "ws-dock" : undefined} data-panel={wsDock ? railTab : undefined}
              hidden={!dockShown} style={{ order: dockLeft ? -1 : 0, flex: `0 0 ${fit.dockW}px` }}>
              <div className="dock-resizer" onMouseDown={onDockResize} />
              {selected && sel && <>
              <div className="dock-tabs">
                <button {...gripProps("reference")}><Icons.GripVertical size={13} /></button>
                <span className="dock-title">{DOCK_RAIL.find((d) => d.key === shownTab)?.title ?? "Files"}</span>
                <span className="dock-spacer" />
                {shownTab === "files" && (
                  <>
                    <button
                      className="ctrl sm icon-only"
                      aria-label="Refresh the file tree"
                      title="Re-list files from disk"
                      onClick={reloadFiles}
                    >
                      ↻
                    </button>
                    <button
                      className={"ctrl sm icon-only" + (settings.files_show_ignored ? " on" : "")}
                      aria-label={`Gitignored files: ${settings.files_show_ignored ? "shown" : "hidden"}. Click to toggle.`}
                      aria-pressed={settings.files_show_ignored}
                      data-track="files.ignored"
                      title={settings.files_show_ignored
                        ? "Hide gitignored files"
                        : "Show gitignored files (build output, working notes)"}
                      onClick={() => updateSettings({ files_show_ignored: !settings.files_show_ignored })}
                    >
                      {/* Filled when nothing is being withheld. The `on` class alone
                          is a tint, and a tint is not enough to notice that a tree
                          IS hiding entries — which is the state that misleads. */}
                      {settings.files_show_ignored ? "◉" : "◌"}
                    </button>
                    {/* Beside show-ignored because they are the same kind of
                        control — both decide what the listing WITHHOLDS — and
                        both say so with a filled/hollow glyph rather than a
                        tint, because a tree that is hiding entries looks
                        identical to a tree that has none.
                        Their POLARITY is deliberately opposite, though: this one
                        fills when the filter is ON, show-ignored fills when it
                        is withholding NOTHING. Each glyph is filled in the state
                        its own label describes — "changed files only" is a thing
                        you switch on, "gitignored files shown" is a thing you
                        switch off — and filling both on "withholding" would make
                        this one read as inactive exactly when it is doing most. */}
                    <button
                      className={"ctrl sm icon-only" + (settings.files_changed_only ? " on" : "")}
                      aria-label={`Changed files only: ${settings.files_changed_only ? "on" : "off"}. Click to toggle.`}
                      aria-pressed={settings.files_changed_only}
                      data-track="files.changed"
                      title={settings.files_changed_only
                        ? "Show every file again"
                        : "Show only what this branch changed"}
                      onClick={() => updateSettings({ files_changed_only: !settings.files_changed_only })}
                    >
                      {settings.files_changed_only ? "◆" : "◇"}
                    </button>
                    <button
                      className="ctrl sm icon-only"
                      aria-label={`Files layout: ${settings.files_layout}. Click to cycle.`}
                      data-track="files.layout"
                      title={`Layout: ${settings.files_layout} — click to cycle (auto → stacked → side by side)`}
                      onClick={() => updateSettings({ files_layout: NEXT_FILES_LAYOUT[settings.files_layout] })}
                    >
                      {settings.files_layout === "auto" ? "A" : settings.files_layout === "stack" ? "▤" : "▥"}
                    </button>
                  </>
                )}
                {shownTab === "docs" && (
                  <button
                    className="ctrl sm icon-only"
                    aria-label="Refresh the documentation index"
                    title="Re-walk this place for documents"
                    data-track="docs.refresh"
                    onClick={reloadFiles}
                  >
                    ↻
                  </button>
                )}
                {shownTab === "prs" && prs.reply?.state === "ok" && (
                  <button
                    className="ctrl sm prs-refresh"
                    aria-label="Refresh pull requests"
                    title={prs.reply.fetched_at
                      ? `Fetched ${new Date(prs.reply.fetched_at).toLocaleTimeString()} — click to refresh`
                      : "Refresh"}
                    data-track="dock.prs.refresh"
                    onClick={() => prs.refresh(0)}
                  >
                    ↻ {prs.reply.fetched_at ? ageOf(new Date(prs.reply.fetched_at).toISOString()) : ""}
                  </button>
                )}
                {shownTab === "plan" && (
                  <>
                    {planPath && (
                      <button
                        className="ctrl sm icon-only"
                        aria-label="Open the plan in the Files tab"
                        title="Open this file in the Files tab"
                        data-track="dock.plan.open"
                        onClick={() => { openDockFile(planPath); updatePanels({ dock_tab: "files", dock_open: true }); }}
                      >
                        {/* The Files tab's own rail icon: it says WHERE this goes. */}
                        <Icons.Folder size={13} />
                      </button>
                    )}
                    {planPath && mainOfSel && (
                      <button
                        className="ctrl sm"
                        data-track="dock.plan.ask_main"
                        disabled={!mainSession || askingMain}
                        title={mainSession && mainHarness
                          ? `Put a fixed prompt at (main)'s ${HARNESS_LABEL[mainHarness]} prompt asking it to review this place's progress and update its brief and plan. Switches to (main); nothing is sent until you press Enter there.`
                          : mainOfSel.tmux_session.up
                            ? "(main)'s session is up but no agent is running in it — start an agent session in (main) first"
                            : "(main) has no session — open it first"}
                        onClick={() => {
                          if (!mainSession || askingMain) return;
                          setAskingMain(true);
                          const repo = sel.repo;
                          invoke("plan_ask_main", { root: selected.path, session: mainSession, provider: mainHarness })
                            .then(() => {
                              setNotice("Prompt pasted into (main) — press Enter there to send it.");
                              selectSlug(repo, mainOfSel.slug);
                            })
                            .catch(fail)
                            .finally(() => setAskingMain(false));
                        }}
                      >
                        Ask (main)
                      </button>
                    )}
                    <button
                      className="ctrl sm icon-only"
                      aria-label="Refresh the plan"
                      title="Re-read this place's plan"
                      data-track="dock.plan.refresh"
                      onClick={reloadFiles}
                    >
                      ↻
                    </button>
                  </>
                )}
              </div>
              <div className="dock-body">
                {shownTab === "workspace" ? dockWorkspace() : shownTab === "prs" ? (
                  // Keyed on the project: the list is the project's, the same
                  // from any of its places, so a place switch keeps its open
                  // groups.
                  prs.reply && prsOn && settings.pull_requests ? (
                    <PrsPane
                      key={sel.repo}
                      reply={prs.reply}
                      slug={sel.slug}
                      placeName={(slug) => {
                        const pl = (ws?.projects.find((pv) => pv.root === sel.repo)?.snapshot?.places ?? EMPTY_PLACES).find((x) => x.slug === slug);
                        return pl ? nameOf(pl) : slug;
                      }}
                      onSelectPlace={(slug) => selectSlug(sel.repo, slug)}
                      onError={fail}
                    />
                  ) : (
                    // only until the effect beside `prsGone` moves this place
                    // to Files, or the first answer for this project lands
                    <div className="prs-empty" data-testid="prs-empty" data-state="none" />
                  )
                ) : shownTab === "plan" ? (
                  // Keyed on the place like DocsPane: a switch remounts, so no
                  // previous place's plan can paint under the new place's name.
                  <PlanPane
                    key={sel.repo + "|" + sel.slug}
                    root={selected.path}
                    repo={sel.repo}
                    slug={sel.slug}
                    place={selected}
                    agentSession={selectedAgents?.[planProvider].up ? selectedAgents[planProvider].name : null}
                    agentProvider={planProvider}
                    workedEpoch={workedAt(selected)}
                    reloadToken={placesToken}
                    pageVisible={pageVisible}
                    activity={activityOf(selected)}
                    draft={draftPaths.get(selected.path)?.text}
                    mdZoom={eff.files_md_zoom}
                    onOpen={(p, at) => { openDockFile(p, at); updatePanels({ dock_tab: "files", dock_open: true }); }}
                    onPlanPath={setPlanPath}
                    cliSkew={cliSkew(planning)}
                    onError={fail}
                  />
                ) : shownTab === "docs" ? (
                  // Keyed on the place: the index, the filter and the selection
                  // are all per place, and remounting is cheaper than five
                  // reset effects that each have to remember to exist.
                  <DocsPane
                    key={sel.repo + "|" + sel.slug}
                    root={selected.path}
                    repo={sel.repo}
                    slug={sel.slug}
                    place={selected}
                    reloadToken={placesToken}
                    pageVisible={pageVisible}
                    seenEpoch={docsBaseline(selected)}
                    // The tree's collapsed directories, per place. Its own
                    // record rather than a `place_panels` field — a set of
                    // directory paths from one worktree means nothing in
                    // another, and `panelsFor` would make it a seed (the note
                    // on `docs_collapsed` in settings.ts has the long version).
                    collapsed={(settings.docs_collapsed ?? {})[placeKey(sel.repo, sel.slug)] ?? EMPTY_PATHS}
                    onCollapsed={(paths) => setDocsCollapsed(sel.repo, sel.slug, paths)}
                    // Phase 1's Read action: the file goes to the Files tab's
                    // renderer, which has done markdown since v0.8.0. The dock
                    // is controlled from here (`dockFile`), so this needs no
                    // new plumbing — it sets the same state a tree row does.
                    // Choosing a document is a step of its own: the list's
                    // entry is amended to name it (Back comes back to it
                    // chosen), then the file opens in Files, a new entry.
                    onOpen={(p) => { pickDoc(sel.repo, sel.slug, p); openDockFile(p); updatePanels({ dock_tab: "files", dock_open: true }); }}
                    sel={docsPick[placeKey(sel.repo, sel.slug)] ?? null}
                    onIndex={(paths) => { docsKnown.current[placeKey(sel.repo, sel.slug)] = new Set(paths); }}
                    onError={fail}
                    findOpen={findOn === "dock"}
                    findToken={findToken}
                    onFindClose={closeFind}
                  />
                ) : shownTab === "files" ? (
                  <FilesPane
                    root={selected.path}
                    openPath={dockFile}
                    revealToken={revealToken}
                    at={dockAt}
                    onAtClear={clearDockAt}
                    dockW={fit.dockW}
                    layout={settings.files_layout}
                    splitPct={settings.files_split_pct}
                    stackPct={settings.files_stack_pct}
                    onSplitPct={(v, o) => updateSettings(o === "split" ? { files_split_pct: v } : { files_stack_pct: v })}
                    showIgnored={settings.files_show_ignored}
                    changedOnly={settings.files_changed_only}
                    reloadToken={placesToken}
                    onOpen={openDockFile}
                    onOpenEditor={editIn}
                    onError={fail}
                    wrap={settings.files_wrap}
                    onWrap={(v) => updateSettings({ files_wrap: v })}
                    mdSource={settings.files_md_source}
                    onMdSource={(v) => updateSettings({ files_md_source: v })}
                    mdZoom={eff.files_md_zoom}
                    onMdZoom={(v) => updatePanels({ files_md_zoom: v })}
                    diff={eff.files_diff}
                    onDiff={(v) => updatePanels({ files_diff: v })}
                    diffBase={settings.files_diff_base}
                    onDiffBase={(v) => updateSettings({ files_diff_base: v })}
                    expanded={false}
                    onExpand={(v) => setReading(v)}
                    findOpen={findOn === "dock"}
                    findToken={findToken}
                    onFindClose={closeFind}
                  />
                ) : (
                  <TerminalTabs key={sel.repo + "|" + sel.slug}
                    repo={sel.repo} slug={sel.slug} sessionUp={selected.tmux_session.up}
                    termVersion={termVersion} focusToken={termFocus} addToken={newTermToken}
                    hydratedTick={hydratedTick}
                    names={(settings.term_tab_names ?? {})[sel.repo + "|" + sel.slug] ?? {}}
                    onRename={(index, name) => renameTermTab(sel.repo, sel.slug, index, name)}
                    tabs={(settings.term_tabs ?? {})[sel.repo + "|" + sel.slug] ?? []}
                    onTabs={(ids) => setTermTabs(sel.repo, sel.slug, ids)}
                    activeTab={(settings.term_tab_active ?? {})[sel.repo + "|" + sel.slug] ?? null}
                    onActiveTab={(index) => setTermTab(sel.repo, sel.slug, index)}
                    goto={navShellGoto}
                    onFront={onTermFront}
                    onError={fail}
                    root={selected.path} onOpenPath={openPathFromTerm}
                    findOpen={findOn === "dock"} findToken={findToken} onFindClose={closeFind} />
                )}
              </div>

              {/* ── the lower slot: the SAME shells as the Terminal tab (same
                  repo/slug, same backend sessions and rings), never a second
                  instance — a pty has one size, and two xterms on one shell
                  would SIGWINCH each other. Moving the Terminal between tab and
                  slot is an unmount + mount, i.e. one ring replay: what a tab
                  click has always cost. The agent's box is untouched by any of
                  it; the splitter resizes the SHELL, once, on release. */}
              {lowerOn && (
                <>
                  <div className="dock-lower-split" role="separator" aria-orientation="horizontal"
                    aria-label="Resize the terminal below the panel" onMouseDown={onLowerSplit} />
                  {lowerGuide !== null && <div className="dock-lower-guide" style={{ top: lowerGuide }} />}
                  <div className="dock-lower" style={{ flexBasis: `${lowerFracFor(spaceH, settings.dock_lower_frac) * 100}%` }}>
                    {/* Over the strip's empty right end rather than a row of
                        its own: the slot is already short. */}
                    <button {...gripProps("terminal")}><Icons.GripVertical size={12} /></button>
                      <TerminalTabs key={sel.repo + "|" + sel.slug}
                        repo={sel.repo} slug={sel.slug} sessionUp={selected.tmux_session.up}
                        termVersion={termVersion} focusToken={termFocus + lowerFocus} addToken={newTermToken}
                        hydratedTick={hydratedTick}
                        names={(settings.term_tab_names ?? {})[sel.repo + "|" + sel.slug] ?? {}}
                        onRename={(index, name) => renameTermTab(sel.repo, sel.slug, index, name)}
                        tabs={(settings.term_tabs ?? {})[sel.repo + "|" + sel.slug] ?? []}
                        onTabs={(ids) => setTermTabs(sel.repo, sel.slug, ids)}
                        activeTab={(settings.term_tab_active ?? {})[sel.repo + "|" + sel.slug] ?? null}
                        onActiveTab={(index) => setTermTab(sel.repo, sel.slug, index)}
                        goto={navShellGoto}
                        onFront={onTermFront}
                        onError={fail}
                        root={selected.path} onOpenPath={openPathFromTerm}
                        findOpen={findOn === "lower"} findToken={findToken} onFindClose={closeFind} />
                  </div>
                </>
              )}
              </>}
              {wsDock && <>
              <div className="dock-tabs">
                <span className="dock-title">{workspacePanelTitle}</span>
                <span className="dock-spacer" />
                <button className="icon-btn" data-testid="ws-dock-close" data-track="workspace.dock.close"
                  title="Close panel (⌘J)" aria-label="Close panel" onClick={() => {
                    updatePanels({ dock_open: false });
                    document.querySelector<HTMLButtonElement>(`[data-workspace-panel="${railTab}"]`)?.focus();
                  }}><Icons.X size={14} /></button>
              </div>
              <div className="dock-body ws-dock-content" ref={setWorkspaceDockBody} hidden={wsTerminal} />
              {wsTerminalAvailable && <WorkspaceDockTerminal key={wsDock} shown={dockShown && wsTerminal}>
                <TerminalTabs key={wsDockKey(wsDock)}
                  repo={WORKSPACE_SCOPE} slug={wsDock} sessionUp
                  termVersion={termVersion} focusToken={termFocus} addToken={newTermToken}
                  hydratedTick={hydratedTick}
                  names={(settings.term_tab_names ?? {})[wsDockKey(wsDock)] ?? {}}
                  onRename={(index, name) => renameTermTab(WORKSPACE_SCOPE, wsDock, index, name)}
                  tabs={(settings.term_tabs ?? {})[wsDockKey(wsDock)] ?? []}
                  onTabs={(ids) => setTermTabs(WORKSPACE_SCOPE, wsDock, ids)}
                  activeTab={(settings.term_tab_active ?? {})[wsDockKey(wsDock)] ?? null}
                  onActiveTab={(index) => setTermTab(WORKSPACE_SCOPE, wsDock, index)}
                  onFront={onTermFront}
                  onError={fail}
                  root=""
                  findOpen={wsTerminal && findOn === "dock"} findToken={findToken} onFindClose={closeFind} />
              </WorkspaceDockTerminal>}
              </>}
            </aside>
          )}

          {/* ── reading mode (⌘⇧E): the dock's open file over the whole space
              body. The terminal stays MOUNTED underneath (hidden, not
              unmounted) — unmounting would drop the xterm and its scrollback;
              TerminalPane refits when it is revealed again.
              It reaches across the dock because it is anchored to
              `.space-body`, which is exactly as wide as terminal + dock. The
              old negative-right offset compensated for an overlay trapped
              inside `main`; there is nothing left to compensate for. */}
          {reading && dockFile && selected && (
            <div className="reading" role="dialog" aria-label="File reader">
              <FileView
                key={dockFile}
                path={dockFile}
                root={selected.path}
                at={dockAt}
                onAtClear={clearDockAt}
                reloadToken={placesToken}
                onOpen={openDockFile}
                onOpenEditor={editIn}
                onError={fail}
                wrap={settings.files_wrap}
                onWrap={(v) => updateSettings({ files_wrap: v })}
                mdSource={settings.files_md_source}
                onMdSource={(v) => updateSettings({ files_md_source: v })}
                mdZoom={eff.files_md_zoom}
                onMdZoom={(v) => updatePanels({ files_md_zoom: v })}
                diff={eff.files_diff}
                onDiff={(v) => updatePanels({ files_diff: v })}
                diffBase={settings.files_diff_base}
                onDiffBase={(v) => updateSettings({ files_diff_base: v })}
                expanded
                onExpand={(v) => setReading(v)}
                findOpen={findOn === "read"}
                findToken={findToken}
                onFindClose={closeFind}
              />
            </div>
          )}
        </div>
      </div>

      {/* ── the dock's rail: mirrors the Places one. Permanent while the two
          halves sit on opposite edges, so the dock always has a visible
          affordance; the active icon collapses the dock. Disabled with no
          place selected — Files/Terminal both need a worktree. On the SAME
          edge it is not rendered: its buttons are in `.rail` above. */}
      {!merged && (
        <nav className="rail rail-right" style={{ order: ord.railRight }}>
          <DockRailGroup items={dockRailItems} shown={dockShown} tab={railTab} lower={dockLower} why={dockWhy} marks={railMarks}
            prsView={prs.reply?.view} onPick={onDockRailPick} />
          {/* Offers at the foot of the dock rail, because that end is empty in
              every layout. Gated on the offers and nothing else. */}
          {offers.length > 0 && (
            <>
              <div className="rail-spacer" />
              <OffersRailButton count={offers.length} onOpen={showReleaseNotes} />
            </>
          )}
        </nav>
      )}
  </>);
}
