import { adaptClaude, adaptCodex, adaptKimi, checking, compactUsage, detailMessage, expired, stateLabel, stripLimits, summaryLimit, viewUsage, type ClaudeUsage, type CodexUsage, type KimiUsage, type PlanUsage } from "./planUsage";
import { HARNESSES, HARNESS_LABEL, NEEDS_MODEL, liveHarness, type Harness } from "./harness";
import { hasUnreported, unreportedTitle, type UnreportedFinish } from "./lanemark";
import { ModelPicker, defaultModel, modelOk, useAgentModels, type PiStatus } from "./ModelPicker";
import { Fragment, useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ComponentType } from "react";
import { Channel, engineState, grantHas, invoke, listen, remoteHost } from "./ipc";
import { WORKSPACE_SCOPE, workspaceTerminalSelected, wsDockKey, wsOfDockKey } from "./wsdock";
import { hostOnly, pickDirForHost, revealOnHost } from "./onhost";
import { RemoteNotice, useEngine, useRemoteNotice } from "./EngineGate";
import { copyToClipboard } from "./clipboard";
import { openUrl } from "@tauri-apps/plugin-opener";
import { safeHref } from "./markdown";
import { clampSteps, doneBounds, doneOpacity, doneTierSeen, isUnread, seenEpoch } from "./afterglow";
import * as Icons from "./icons";
import { SubMenu } from "./SubMenu";
import { CtxMenu } from "./CtxMenu";
import { useEscape } from "./useEscape";
import { RowNameField } from "./RowNameField";
import { isRenameKey, laneChange, namedChange } from "./rowname";
import { batchJobs, bytes, changedSincePush, chosenIds, connectedHubs, defaultPushHubs, holders, newestHub, projectNames, type HubDash, type SyncItem, type SyncJob } from "./hubs";
import { destAt, destinations, GRIP_LABEL, isCurrent, resetPatch, undoOf, zoneOf, type Dest, type Geometry, type Grip, type LayoutPatch } from "./arrange";
import { cloneSource, dirNameProblem, isCloneError, type CloneProgress } from "./clone";
import { setTermScrollback, ShellPane, TerminalPane } from "./TerminalPane";
import { newNotifier, onDone, onVisibility, onWaitingSnapshot, type NotifyMode } from "./notify";
import { notify } from "./notifyhost";
import { AgentViewSwitch, ChatPane } from "./ChatPane";
import { LaneShareBar, LaneThread, openShareDialog, ShareDialogHost, useShareStart } from "./LaneShare";
import { JoinDialog } from "./JoinHost";
import { insertReference } from "./chat";
import { DocsPane } from "./DocsPane";
import { PlanPane } from "./PlanPane";
import { FilesPane, FileView, type DockAt } from "./FilesPane";
import { FeedbackRailButton } from "./FeedbackSection";
import { KeepAwakeRailButton } from "./KeepAwake";
import { RELEASES_URL, SettingsSheet } from "./SettingsSheet";
import { type McpStatus } from "./McpPanel";
import { dismissPatch, offersTitle, pendingOffers, type Offer } from "./offers";
import { browserPollEnv, startUpdatePoll, updateNews } from "./updatepoll";
import { UpdateBubble } from "./UpdateBubble";
import type { CatId } from "./SettingsSheet";
import {
  driftedSlugs, InitBanner, issueCount, ProjectSheet, remedies, reportFailed, StrayBanner,
  type DoctorReport, type InitSuggestion,
} from "./ProjectSheet";
import type { AgentSetupStatus, UserSkill } from "./AgentSetup";
import type { CodexMcpStatus } from "./CodexMcpPanel";
import type { PiMcpStatus } from "./PiMcpPanel";
import type { KimiMcpStatus, KimiStatus } from "./KimiPanel";
import type { GuidanceStatus } from "./GuidancePanel";
import type { CrossProjectStatus } from "./CrossProjectPanel";
import { cliSkew, initialPick, pickToWrite, PlanningChoice, type PlanningPick, type PlanningStatus } from "./PlanningPanel";
import { needsRepair, projectTodos, todoCount, type Remedies } from "./projectTodos";
import { StatusBody, StatusSheet, type StatusReport } from "./StatusSheet";
import { installUsage, setSurface, trackChord } from "./usage";
import { fileInfo } from "./filekind";
import { fromDevice, instructionLine, instructionTitle, launchedTitle, deviceLabel, type By, type LaunchedBy, type RemoteInstruction } from "./provenance";
import type { Elsewhere, Lineage, Link } from "./lineage";
import { handoffLine, indentOf, laneLines, laneTree, siblingSlot, subtreeOf as laneSubtree, type LaneItem } from "./lanetree";
import { canStep as canStepNav, empty as emptyHistory, goTo as goToNav, label as labelNav, locKey, prune as pruneNav, reachable as reachableNav, record as recordNav, whereKey, WS_TAB_LABEL, type History as NavHistory, type Loc, type WsTab } from "./navHistory";
import { agentViewFor, applySettings, applyZoom, clampDock, clampMdZoom, clampNav, clampZoom, DEFAULTS, fitLayout, loadSettings, lowerFits, lowerFracFor, lowerRange, panelsFor, placeKey, railsMerged, railsWidth, saveSettings, saveSettingsNow, stepMdZoom, stepZoom, upperTab, viewportWidth, withAgentView, type PlacePanels, type Settings, type UpdateInfo } from "./settings";
import {
  alphaIndex, dropIntent, landingNote, moveBefore, naturalTop, pointerIndex,
  predictTier, recentIndex, spliceOrder, TIER_LABEL, type DeclPatch, type Tier,
  mentionPlan,
} from "./dnd";
import { useNavDrag, type DragItem } from "./navdrag";
import {
  VIEW_LABEL, WS_COLORS, addableTo, arrivedRoot, idsMoved, idsStepped, projectDrop, projectsAddable, rootsMoved, rootsStepped, rootsWith, rootsWithout, springsTo, wsColorOf, wsProjectKey,
  type NavView, type WsColor, type WsDef, type WsHit, type WsList,
  EVERYTHING_ELSE_ID, everythingElse,
} from "./workspaces";
import { groupChatBeta, ideasBeta, leftOffBeta, workspaceChatsBeta } from "./beta";
import { reduceReturning, type ReturnEvent, type ReturningState } from "./returning";
import { wireMenu } from "./menu";
import { zoomDir } from "./zoomkeys";
import { publishGroupChat } from "./betaLive";
import { publishLanes } from "./laneLive";
import {
  agentFor, ideaOntoWorkspace, itemPlace, launchCall, linkIdeaCall, linkPlaceCall, mainAsk, MAIN_ASK_KEY, makePlanCall, missingPlaces, newPath, placeOntoItem, planOntoWorkspace, problemLine,
  setPlanCall, setProjectCall, showRequest, startCall, unlinkIdeaCall, WS_CHANGED_KEY, WS_SHOW_KEY,
  type ItemRef, type Overview, type PlanView, type ProjectSet, type ProjectState, type StartDone, type WorkItem,
} from "./plans";
import { privacyArea, privacyWords } from "./privacypaths";
import { PickPlace, StartReview } from "./StartWork";
import { useGone } from "./useGone";
import { NoMemory, WorkspaceOverview, type DocLite, type WsParts } from "./WorkspaceOverview";
import { WorkspaceFrame, WorkspaceTopBar } from "./WorkspaceFrame";
import { ChatDot, ChatLines, ChatsTab, NavChats, NewChatMore, RefusedStart, StartingChat, WorkspaceChatColumn, type ChatActsHost } from "./WorkspaceChat";
import { IdeaConvLines, IdeaConvSection, NavIdeaConvs } from "./IdeaConv";
import { ProjectRequestsCard, useProjectRequests, type ProjReq } from "./ProjectRequests";
import { ideaConvMatches, ideaNavRows, liveIdeaConvs, useIdeaConvs, type IdeaConvRow } from "./ideaconvs";
import { PickPlaceWs, WorkspaceDock, type DockDoc } from "./WorkspaceDock";
import { useWsChats } from "./useWsChats";
import { keepFiles, MemoryCard, MemoryFiles, MemoryHistory, MemoryPreview, MemoryStrips, MemoryUnread } from "./WorkspaceMemory";
import { useWsMemory } from "./useWsMemory";
import { fileOf, longIndex, memoryPicks, nameAt, sizeWords, trailStart, trailStep, trailTo, type Trail } from "./wsmemory";
import { memoryDocs, type MemoryView } from "./doc/memory";
import { linkTo, memoryLink } from "./doc/memorypath";
import { chatReference, mcpWords, navRows, needsYouKeys, needsYouWords, pickFor, tidyBar, type ChatPick, type ChatRow } from "./wschats";
import { attentionOf, chatActivity, placeActivity, docChips, LAST_VIEW_KEY, lastView, placeWorkspace, placeWorkspaces, PLACE_WS_KEY, placeWsRead, placeWsSet, rollupOf, tabsWith, tabOr, wsCounts, wsFrameOn, wsTabs, type LastView, type Rollup } from "./wsview";
import { answer, ask, DOCK, FLOAT, take, windowEnv, type Ask, type HandDoc } from "./doc/handoff";
import { IdeaView } from "./ideas/IdeaView";
import { MainDocument, type MainDocApi } from "./doc/MainDocument";
import { ideaDocs as ideaSource, ideaHand, sameDoc, type DocTarget } from "./doc/source";
import { remoteHostLabel, remoteTitle, remoteWebUrl } from "./remote";
import { PrsPane } from "./PrsPane";
import { ageOf, prOfPlace, prsShown, prSummary, TAB_MAX_AGE_S, useProjectPrs } from "./prs";
import { setSettingsOpener, useDeviceList } from "./remoteStore";
import { GuestToasts, GuestUnder, SharedWithMe } from "./GuestNav";
import { GuestSpace } from "./GuestSession";
import { closeShare, useGuests } from "./guest";
import { DiskView, useDisk } from "./DiskView";
import { gb, ownTotal, type DiskScope } from "./diskmodel";
import logoUrl from "./assets/logo.png";
import "./tokens.css";
import "./App.css";

const CODEX_INSTALL_URL = "https://developers.openai.com/codex/cli/";

function CodexInstallDialog({ onClose, onReport }: { onClose: () => void; onReport: (message: string) => void }) {
  useEscape(onClose);
  return <div className="scrim scrim-center" onClick={onClose}>
    <div className="sync-modal rm-modal" role="dialog" aria-modal="true" aria-label="Install Codex CLI"
      onClick={(e) => e.stopPropagation()}>
      <header className="sync-h"><b>Install Codex CLI</b></header>
      <div className="sync-body">
        <div>Worktrees could not find the Codex CLI. Install it to open a Codex session here, or add an existing installation to your PATH.</div>
        <div>Run this in a terminal:</div>
        <code className="codex-install-command">curl -fsSL https://chatgpt.com/codex/install.sh | sh</code>
        <div>Then run <code>codex login</code> and sign in with your ChatGPT account. Open Codex in Worktrees again after installation.</div>
      </div>
      <footer className="sync-foot">
        <button className="ctrl" onClick={onClose}>Later</button>
        <button className="enter-btn" autoFocus onClick={() => openUrl(CODEX_INSTALL_URL).catch((e) => onReport(String(e)))}>Open installation guide</button>
      </footer>
    </div>
  </div>;
}

/** Under a pi choice: what pi will load of the repo's own. An allowed repo
 *  launches with --approve, and its `.pi/` extensions run inside pi — the user
 *  granted that, and should see it at the moment it takes effect (§8 item 5). */
function PiTrustNote({ status }: { status: PiStatus | null }) {
  if (!status) return null;
  if (status.repo_allowed) {
    return <span className="np-hint warn" data-testid="pi-trust-note">This repo is allowed: pi loads its .pi/ and .agents/skills, and runs its extensions.</span>;
  }
  return <span className="np-hint" data-testid="pi-trust-note">
    {status.trust === "ask"
      ? "pi asks before loading this repo's .pi/ and .agents/skills."
      : "pi skips this repo's own .pi/ and .agents/skills (AGENTS.md and CLAUDE.md still load)."}
  </span>;
}

/** What a kimi lane in this repo will meet, said where the agent is chosen. */
function KimiTrustNote({ status }: { status: KimiStatus | null }) {
  if (!status) return null;
  if (status.launch?.source === "allowance") {
    return <span className="np-hint warn" data-testid="kimi-trust-note">This repo is allowed: kimi starts trusted and runs its .mcp.json servers.</span>;
  }
  return <span className="np-hint" data-testid="kimi-trust-note">
    kimi asks to trust this new folder first — answer it in the terminal; the brief is typed in after.
  </span>;
}

/** `kimi_status` for `repo`, read while `on`. */
function useKimiStatus(repo: string, on: boolean): KimiStatus | null {
  const [st, setSt] = useState<KimiStatus | null>(null);
  useEffect(() => {
    if (!on) return;
    let alive = true;
    // No note is the fallback, but the failure still reaches app.log.
    invoke<KimiStatus>("kimi_status", { repo }).then((v) => { if (alive) setSt(v); })
      .catch((e) => { invoke("log_event", { level: "warn", msg: `kimi_status ${repo}: ${String(e)}` }).catch(() => {}); });
    return () => { alive = false; };
  }, [repo, on]);
  return on ? st : null;
}

/** `pi_status` for `repo`, read while `on`. */
function usePiStatus(repo: string, on: boolean): PiStatus | null {
  const [st, setSt] = useState<PiStatus | null>(null);
  useEffect(() => {
    if (!on) return;
    let alive = true;
    // No note is the fallback, but the failure still reaches app.log.
    invoke<PiStatus>("pi_status", { repo }).then((v) => { if (alive) setSt(v); })
      .catch((e) => { invoke("log_event", { level: "warn", msg: `pi_status ${repo}: ${String(e)}` }).catch(() => {}); });
    return () => { alive = false; };
  }, [repo, on]);
  return on ? st : null;
}

/** "Switch agent…" (pi-harness §2.4): one sheet choosing harness AND model,
 *  instead of an N×M list of menu items. `live` is what is running now, if
 *  anything; the confirm text names both the outgoing and the incoming choice. */
type AgentSwitch = {
  repo: string;
  slug: string;
  placeName: string;
  live: { harness: Harness; session: string; model: string | null } | null;
  /** The harness the sheet opens on. */
  to: Harness;
};

function AgentSwitchSheet({ pending, defaultModels, onClose, onConfirm, onError }: {
  pending: AgentSwitch;
  defaultModels: Partial<Record<Harness, string>>;
  onClose: () => void;
  onConfirm: (to: Harness, model: string) => void;
  onError: (e: unknown) => void;
}) {
  useEscape(onClose);
  const [to, setTo] = useState<Harness>(pending.to);
  const models = useAgentModels(to, onError);
  const piStatus = usePiStatus(pending.repo, to === "pi");
  const kimiStatus = useKimiStatus(pending.repo, to === "kimi");
  const [pick, setPick] = useState<{ h: Harness; m: string } | null>(null);
  const model = pick?.h === to ? pick.m : defaultModel(models, defaultModels[to], to);
  const live = pending.live;
  const from = live ? agentLabel(live.harness, live.model) : null;
  const incoming = model ? `${HARNESS_LABEL[to]} · ${model}` : HARNESS_LABEL[to];
  // Same harness, same model: nothing would change. Same harness, another
  // model: the session is closed and relaunched fresh, since a resume keeps
  // its own model by design.
  const same = !!live && live.harness === to && (!model || model === live.model);
  const ok = !same && !(NEEDS_MODEL[to] && !model) && (!model || modelOk(model));
  return <div className="scrim scrim-center" onClick={onClose}>
    <div className="sync-modal nw-modal" role="dialog" aria-modal="true"
      aria-label="Switch agent" data-testid="agent-switch-sheet"
      onClick={(e) => e.stopPropagation()}>
      <header className="sync-h"><b>{live ? "Switch agent" : "Open an agent"}</b><span className="sync-hub">{pending.placeName}</span></header>
      <div className="sync-body nw-body">
        <div className="np-field">
          <span className="np-label">Agent</span>
          <div className="seg" role="group" aria-label="Agent provider">
            {HARNESSES.map((h) => (
              <button key={h} type="button" data-testid={`switch-harness-${h}`}
                className={to === h ? "on" : ""} aria-pressed={to === h}
                onClick={() => setTo(h)}>{HARNESS_LABEL[h]}</button>
            ))}
          </div>
        </div>
        <div className="np-field">
          <span className="np-label">Model</span>
          <ModelPicker harness={to} value={model} options={models} testid="switch-model"
            onChange={(m) => setPick({ h: to, m })} />
          {to === "pi" && <PiTrustNote status={piStatus} />}
          {to === "kimi" && <KimiTrustNote status={kimiStatus} />}
        </div>
        {live && !same && (
          <div className="sync-live" data-testid="agent-switch-effect">
            Closes {from} (<code>{live.session}</code>) and opens {incoming}. Any work still
            running in that session stops; the worktree and its files stay.
          </div>
        )}
        {same && <div className="np-hint">That is what is running now.</div>}
      </div>
      <footer className="sync-foot">
        <button className="ctrl" autoFocus onClick={onClose}>{live ? `Keep ${from}` : "Cancel"}</button>
        <button className="enter-btn" data-testid="agent-switch-confirm" disabled={!ok}
          onClick={() => onConfirm(to, model)}>
          {live && !same ? `Close ${HARNESS_LABEL[live.harness]} and open ${incoming}` : `Open ${incoming}`}
        </button>
      </footer>
    </div>
  </div>;
}

/** A launch core refused on an advisory (`diag::EXIT_LAUNCH_REFUSED`: pi's
 *  model host did not answer, a Claude/Codex plan window is nearly spent): the
 *  place exists, the agent does not. The user — and only the user — may launch
 *  anyway. */
type LaunchRefused = { repo: string; slug: string; provider: Harness; model: string; reason: string };

/** The one line of an op's output that IS the refusal: `new` reports every
 *  step it took before the launch was refused (the worktree, the brief), and
 *  those are not the reason. Core's refusal line says "not started"; failing
 *  that, the last line is the one core wrote last. The "to launch anyway: …"
 *  tail is the CLI's instruction — the dialog's button is this surface's. */
function refusalLine(output: string): string {
  const lines = output.split("\n").map((l) => l.trim()).filter(Boolean);
  const line = lines.find((l) => l.toLowerCase().includes("not started")) ?? lines[lines.length - 1] ?? "";
  // "Ask the user before overriding" is core speaking to an AGENT caller; in
  // this dialog the reader is the user, and the button is the asking.
  return line.split(". The place is ready")[0].split(" Ask the user before overriding")[0].replace(/\.$/, "");
}

function LaunchRefusedDialog({ refused, onClose, onForce }: {
  refused: LaunchRefused; onClose: () => void; onForce: () => void;
}) {
  useEscape(onClose);
  return <div className="scrim scrim-center" onClick={onClose}>
    <div className="sync-modal rm-modal" role="dialog" aria-modal="true" aria-label="Agent not started"
      data-testid="launch-refused" onClick={(e) => e.stopPropagation()}>
      <header className="sync-h"><b>{HARNESS_LABEL[refused.provider]} was not started</b></header>
      <div className="sync-body">
        <div data-testid="launch-refused-reason">{refused.reason}.</div>
        <div className="sync-live">The worktree and its brief are ready. Launch anyway starts
          {" "}{HARNESS_LABEL[refused.provider]} now, despite the reason above.</div>
      </div>
      <footer className="sync-foot">
        <button className="ctrl" autoFocus onClick={onClose}>Not now</button>
        <button className="enter-btn" data-testid="launch-anyway" onClick={onForce}>Launch anyway</button>
      </footer>
    </div>
  </div>;
}

type Declared = {
  lifecycle?: string;
  pinned?: boolean;
  /// Display name. The slug stays the identity (see store.rs) — this only
  /// changes what a place is CALLED. Use `nameOf(place)` to render either.
  title?: string;
  note?: string;
  last_opened_epoch?: number;
  /// When Claude last FINISHED a task here (see store.rs). Opening a session
  /// never sets it — only work does.
  last_worked_epoch?: number;
  /// When the user last SAW this place's afterglow (see store.rs): selected in a
  /// visible window for a dwell, or entered. Forward-only, and absent falls back
  /// to `last_opened_epoch` — see `seenEpoch`. A finish newer than this is
  /// UNREAD and holds tier 1 however old it is.
  last_seen_epoch?: number;
  /// The cached "Ask Claude" read of this place (`ai_status_report`, lib.rs).
  /// Not a known key of `Declared` in Rust — it round-trips through `extra`,
  /// which is why it shows up here as a plain key on the declared JSON.
  status_report?: StatusReport | null;
  /// Server Edition Phase 2 provenance (store.rs, ./provenance): who launched
  /// the agent through serve, the last instruction file a paired DEVICE wrote
  /// here, and who set the note and title through serve.
  launched_by?: LaunchedBy;
  last_remote_instruction?: RemoteInstruction;
  note_by?: By;
  title_by?: By;
  /// Lane children (store.rs, ./lineage): read through `Place.lineage`, which
  /// core resolves — never from these links directly.
  started_by?: Link | Elsewhere;
  handed_to?: Link;
  under?: Link;
} | null;

type AgentSession = { name: string; up: boolean; model?: string | null };
type Place = {
  slug: string;
  path: string;
  is_main: boolean;
  registered: boolean;
  branch: string | null;
  detached: boolean | null;
  dirty: boolean | null;
  dirty_files?: number | null;
  ahead: number | null;
  behind: number | null;
  /// All three are already in the backend's `ls --json` (model.rs) and were
  /// simply dropped at the TS boundary. The status check reads them, and a row
  /// that has them can render a commit subject without a second round trip.
  upstream?: string | null;
  created_epoch?: number | null;
  last_commit_subject?: string | null;
  tmux_session: { name: string; up: boolean };
  /** `model`: what the live agent last replied with, display-named (`Opus 5.5`,
   *  or codex's id verbatim); null before its first reply. */
  agent_sessions?: Record<Harness, AgentSession>;
  last_commit_epoch?: number | null;
  claude_session_present: boolean;
  /// The AI profile the LIVE session was started with, and whether that profile
  /// has been edited since. Both come from the launch stamp, so a place with no
  /// stamp simply has no badge.
  profile_name?: string | null;
  profile_stale?: boolean;
  declared: Declared;
  lifecycle_effective: string;
  /// Who started this place and where it hangs, resolved by core
  /// (`lineage::Lineage`). The nav's tree is `lineage.parent` alone.
  lineage?: Lineage;
  /// A lane that finished and never reported to the place its reports go to,
  /// from the engine (`lanefinish`). Display only: see `lanemark.ts`.
  unreported_finish?: UnreportedFinish;
};
/** `unborn`: the repo was `git init`ed but has no commits — it lists fine, yet
 *  no worktree can be created off an unborn branch. The nav offers the first
 *  commit rather than letting `new_place` fail on an invalid object name. */
/** A worktree git registers outside `.worktrees/` — `model::Stray`. */
type Stray = { path: string; branch: string | null; slug: string };
/** `app:open-doc` — a session's `show_doc` / `worktrees show`, validated by the
 *  backend's inbox drain. `line`/`col` are absent from an older CLI's ask. */
type OpenDocEvent = { repo: string; slug: string; path: string; line?: number | null; col?: number | null };
/** A per-place record with `key` set to `v`, or removed when `v` is null —
 *  never written as `null`, because absence is what every reader means by
 *  "nothing here". */
function withEntry<T>(rec: Record<string, T>, key: string, v: T | null): Record<string, T> {
  if (v != null) return { ...rec, [key]: v };
  if (!(key in rec)) return rec;
  const { [key]: _gone, ...rest } = rec;
  return rest;
}
type Snapshot = { repo: string; prefix: string; places: Place[]; unborn?: boolean; strays?: Stray[] };
/** `name`/`private` are the registry's (`worktrees projects`): the name an
 *  agent in another project addresses this one by. Optional so a snapshot
 *  from an older backend still type-checks. */
type ProjectView = { root: string; ok: boolean; error: string | null; snapshot: Snapshot | null; name?: string | null; private?: boolean };
type Workspace = { projects: ProjectView[] };
/** `needs_confirm` (close only): core stopped because killing this session needs
 *  the user's word, and the string is the session that would die. Not a failure
 *  — a question, so it must never reach the error banner. */
type DirProbe = { exists: boolean; is_git: boolean; has_commits: boolean; plan_suggested?: boolean };
type CmdResult = { ok: boolean; code: number; output: string; slug?: string | null; needs_confirm?: string | null; warnings?: string[] };
/** Last known `doctor` state for one project root. `slugs` decorates rows,
 * `issues` is the project-level count (placeless findings included, so it equals
 * the sheet's Health badge), `error` means the last run did not produce a report
 * at all — in which case the other two are the last measurement, not this one. */
type ProjectHealth = { slugs: Set<string>; issues: number; error: string | null; remedies: Remedies };

// Arm keys for the topbar Close (bare control) and the ctx-menu "Close session"
// (popover). Namespaced so they never collide with the PROJECT remove arms
// (`hdr|`, `proj|`) sharing `confirmRm` — removing a worktree is a dialog now
// (RemoveDialog) and holds no arm at all. The menu's own dismissal clears
// `closectx|` too, but it is not the only thing that may — see isBareArm.
const closeKey = (repo: string, slug: string) => `close|${repo}|${slug}`;
const closeCtxKey = (repo: string, slug: string) => `closectx|${repo}|${slug}`;
/** Arms that TIME OUT rather than waiting to be dismissed. The header ✕ has no
 *  popover to dismiss it at all. Both close arms are here for a second reason:
 *  an armed kill of a WHOLE tmux session must not outlive the moment it was
 *  offered, and "the menu is still open" is not a moment — it has no upper
 *  bound, and the session the label names can be replaced under it (core
 *  refuses the mismatch, but the stale offer is still a lie). */
const isBareArm = (k: string | null) =>
  !!k && (k.startsWith("hdr|") || k.startsWith("close|") || k.startsWith("closectx|"));
/** core's `diag::EXIT_NEEDS_CONFIRM` — "I stopped to ask", never a failure. */
const EXIT_NEEDS_CONFIRM = 4;
/** `diag::EXIT_LAUNCH_REFUSED`: an advisory refused the launch (a dead model
 *  host, a nearly spent plan window); offer "Launch anyway". */
const EXIT_LAUNCH_REFUSED = 5;
/** The "nothing collapsed" answer for a place with no `docs_collapsed` entry,
 *  which is most of them. One frozen array rather than a fresh `[]` per render:
 *  `DocsPane` derives a `Set` from it with `useMemo`, and a new identity every
 *  render would rebuild that set on every keystroke in the filter box. */
const EMPTY_PATHS: string[] = [];
/** The same frozen-empty trick for a project whose snapshot has not arrived,
 *  so a lookup against it allocates nothing per render. */
const EMPTY_PLACES: Place[] = [];

// ⌘1..N nav targets, in the nav's displayed top-to-bottom order. Two entries
// now — Home and Places — so ⌘3/⌘4 are dead keys rather than shortcuts to the
// Recent/Attention lenses, which no longer exist. Module scope = stable.
const NAV_CHORDS = ["home", "places"] as const;

/** How long the pointer must be off BOTH the rail and the sidebar before an
 *  unpinned sidebar closes. Long enough to cross the seam between the two
 *  elements (they are separate boxes, so a diagonal exit fires `pointerleave`
 *  on one before `pointerenter` on the other), short enough not to feel stuck. */
const NAV_HIDE_MS = 300;

/** Is a dialog on top of the app? One DOM query, not a mirror of React state:
 *  every overlay paints a `.modal-scrim` (Settings, What's new) or a `.scrim`
 *  (the Project and Status sheets, the ⌘K palette and the `.scrim-center`
 *  dialogs), so a dialog written next year is covered without anyone
 *  remembering to add a flag. The sidebar's `.menu-catch` check is the same
 *  idea; `.menu-catch` itself is NOT included, because a context menu is
 *  dismissed by the very act of pressing a chord elsewhere.
 *
 *  `[data-dialog-open]` is the exception the rule needed: a dialog rendered in
 *  a SHADOW ROOT (the Orfis feedback form) paints its backdrop where no
 *  light-DOM class can be found, so it marks its host instead. That marker
 *  must stay style-free — adding `.modal-scrim` to it instead, which is what
 *  this did first, paints a second full-screen scrim over the dialog's own. */
const DIALOG_OPEN = ".modal-scrim, .scrim, [data-dialog-open]";
const modalOpen = () => !!document.querySelector(DIALOG_OPEN);
/** …and is that dialog Settings, alone? ⌘, is the one chord allowed through the
 *  guard, and only because it CLOSES what is on top. With anything stacked over
 *  Settings (What's new) or any other dialog up, it must do nothing rather than
 *  pull a surface out from under the one being read. */
const onlySettingsOpen = () =>
  document.querySelectorAll(DIALOG_OPEN).length === 1 &&
  !!document.querySelector(".settings-modal");

/** Where ⌘F lands. Follows the surface the user last TOUCHED, not the one that
 *  holds DOM focus: the file tree's rows are plain divs, so clicking a file to
 *  read it leaves `document.activeElement` on `<body>` and a focus-based rule
 *  would send ⌘F to the terminal while the user is looking at the file.
 *
 *  The reader wins outright when it is up (it covers everything else), and the
 *  place's own terminal is the fallback. A dock showing Files with nothing open
 *  is NOT a target — that viewer renders a hint, not a file. */
function findTarget(s: {
  reading: boolean; dockFile: string | null; dockShown: boolean;
  dockTab: Settings["dock_tab"] | null; mainTermUp: boolean; last: Surface;
  /** The Terminal is in the dock's LOWER slot (Settings → Layout), on screen. */
  lowerUp: boolean;
  /** The dock's Terminal tab has shells: the place's session is up, or the
   *  dock is a workspace's (whose shells need no session). Absent: `mainTermUp`. */
  dockTermUp?: boolean;
}): null | Surface {
  if (s.reading && s.dockFile) return "read";
  // The Terminal tab renders NO shell when the place's session is down (dock
  // shells are swept with it), and a target that mounts no bar is worse than
  // no target: every further ⌘F picks it again and the main pane is
  // unreachable from the keyboard.
  //
  //  Docs is unconditional where the other two are not: its find surface is its
  //  own name filter, which is always mounted. Files needs an open FILE (its
  //  viewer renders a hint otherwise) and Terminal needs a live session.
  //  Plan is NEVER a target: it mounts no find bar, and a target that mounts
  //  none is worse than no target (above) — ⌘F there goes to the terminal.
  const dockOk =
    s.dockShown &&
    (s.dockTab === "terminal" ? s.dockTermUp ?? s.mainTermUp
      : s.dockTab === "docs" ? true
      : s.dockTab === "plan" || s.dockTab === null ? false
      : !!s.dockFile);
  // The lower slot's shells live and die with the session, like the tab's.
  const lowerOk = s.lowerUp && s.mainTermUp;
  if (s.last === "lower" && lowerOk) return "lower";
  if (s.last === "dock" && dockOk) return "dock";
  if (s.mainTermUp) return "main";
  return dockOk ? "dock" : null;
}

/** Where a find bar can open. "lower" is the dock's lower slot: inside `.dock`
 *  but a surface of its own, since the upper tab is ALSO on screen. */
type Surface = "main" | "dock" | "read" | "lower";

const LIVE_TIERS = ["pinned", "active", "idle"] as const;
const DORMANT_TIERS = ["saved", "closed", "archived", "abandoned"] as const;
const GROUP_LABEL: Record<string, string> = {
  pinned: "Pinned", active: "Active", idle: "Idle",
  saved: "Saved", closed: "Closed", archived: "Archived", abandoned: "Abandoned",
};
const SETTABLE = [
  { label: "Close", value: "closed" },
  { label: "Save", value: "saved" },
  { label: "Archive", value: "archived" },
  { label: "Abandon", value: "abandoned" },
];
const basename = (p: string) => p.replace(/\/+$/, "").split("/").pop() || p;
/** What a place is CALLED. The slug remains its identity — the directory, the
 *  tmux session and "Copy path" are all still slug-derived — so anywhere this
 *  is rendered the slug must stay reachable rather than be replaced outright. */
const nameOf = (p: { slug: string; declared?: Declared }) => p.declared?.title?.trim() || p.slug;

/** Is this keydown's target a field where ⌘← / ⌘→ mean line start / end?
 *  Text inputs, textareas, selects and contenteditable — but NOT xterm's focus
 *  sink, which is a `<textarea>` too: xterm sends no bytes for ⌘← / ⌘→
 *  (`Keyboard.ts`: `if (ev.metaKey) break;`), so in a terminal they do nothing
 *  today and history may have them. */
const isTextField = (t: EventTarget | null) =>
  t instanceof Element && !t.classList.contains("xterm-helper-textarea")
  && !!t.closest('textarea, select, [contenteditable]:not([contenteditable="false"]), input:not([type="checkbox"]):not([type="radio"]):not([type="button"]):not([type="submit"]):not([type="range"]):not([type="color"]):not([type="file"])');
/** How many entries the ‹ / › right-click list offers. */
const NAV_MENU_MAX = 12;
/** Which way a keydown moves through navigation history, if it is a history
 *  chord at all. ⌘[ / ⌘] everywhere (Safari, Finder, Xcode), matched on the
 *  key with the PHYSICAL key as fallback — a layout that puts `[` behind ⌥
 *  still has a BracketLeft. ⌘← / ⌘→ only outside a text field. */
const navChordDir = (e: KeyboardEvent): -1 | 1 | undefined => {
  if (!e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return undefined;
  if (e.key === "[" || e.code === "BracketLeft") return -1;
  if (e.key === "]" || e.code === "BracketRight") return 1;
  if (isTextField(e.target)) return undefined;
  if (e.key === "ArrowLeft") return -1;
  if (e.key === "ArrowRight") return 1;
  return undefined;
};

/** ‹ › — back / forward through what the panes showed. Module scope: a
 *  component defined inside App would remount every render. The tooltip names
 *  where each one goes. */
function NavButtons({ canBack, canForward, backTitle, forwardTitle, onStep, onList }: {
  canBack: boolean; canForward: boolean; backTitle: string; forwardTitle: string; onStep: (dir: -1 | 1) => void;
  /** Right-click: the entries that way, to jump more than one step. */
  onList: (dir: -1 | 1, x: number, y: number) => void;
}) {
  const list = (dir: -1 | 1) => (e: React.MouseEvent) => {
    e.preventDefault();
    const r = e.currentTarget.getBoundingClientRect();
    onList(dir, r.left, r.bottom + 4);
  };
  return (
    <span className="navhist" role="group" aria-label="Navigation history">
      <button className="icon-btn" data-testid="nav-back" data-track="nav.back" disabled={!canBack}
        title={backTitle} aria-label={backTitle} onClick={() => onStep(-1)} onContextMenu={list(-1)}>
        <Icons.ChevronLeft size={15} />
      </button>
      <button className="icon-btn" data-testid="nav-forward" data-track="nav.forward" disabled={!canForward}
        title={forwardTitle} aria-label={forwardTitle} onClick={() => onStep(1)} onContextMenu={list(1)}>
        <Icons.ChevronRight size={15} />
      </button>
    </span>
  );
}
/** What `updatePanels` may write: a place's panels less `agent_view`, which
 *  has no global and is written by `withAgentView` alone (see PlacePanels). */
type DockPatch = Partial<Omit<PlacePanels, "agent_view" | "workspace_terminal">>;
/** Why a link in the memory file `from` goes nowhere, when it does. */
const memNote = (v: MemoryView | undefined, from: string, href: string): string | null => {
  if (/^#?idea:/.test(href)) return null;
  const l = memoryLink(from, href);
  if (l.kind === "none") return l.why;
  return l.kind === "file" && v && !v.truncated && !fileOf(v, l.path) ? `There is no ${l.path} in this memory.` : null;
};
const EMPTY_WS: WsDef[] = [];
/** The document the main window has open, and where (a workspace's tab). */
type MainDoc = DocTarget & ({ ws: string; tab: "plan" | "ideas" | "memory" } | { ws: null; tab: "idea" }) & { startIn?: "edit" | "title" };
/** One entry of `DOCK_RAIL` (declared inside App, which owns the icons). */
type RailTab = Settings["dock_tab"] | WsTab;
type DockRailItem = { key: RailTab; track: string; icon: React.ReactNode; title: string };

/** The dock's tab buttons. Module scope because it renders in ONE of two hosts
 *  — its own `.rail-right`, or the Places rail when both halves share an edge
 *  (`railsMerged`) — and a component defined inside App would remount on every
 *  render. `layout-check.mjs` pins that App renders it exactly twice, under
 *  complementary `merged` conditions. */
function DockRailGroup({ items, shown, tab, lower, why, prsView, marks, onPick }: {
  items: DockRailItem[];
  /** The dock is on screen (`fit.dockShown`), so the current tab's icon is lit. */
  shown: boolean;
  tab: RailTab;
  /** The section in the lower slot, ON SCREEN — lit with the column, and its
   *  click focuses it rather than collapsing anything. */
  lower: Settings["dock_lower"];
  /** Why the rail is disabled, or null when its buttons are live. */
  why: string | null;
  marks?: Partial<Record<RailTab, "fresh" | "waits">>;
  prsView: { attention_count: number; open_count: number } | null | undefined;
  /** `on`: the button was lit when pressed, i.e. the press collapses the dock. */
  onPick: (key: RailTab, on: boolean) => void;
}) {
  return (
    <>
      {items.map((d) => {
        const off = why;
        const below = shown && lower === d.key;
        const on = shown && (tab === d.key || below);
        return (
          <button
            key={d.key}
            className={"rail-icon" + (on ? " active" : "")}
            disabled={!!off}
            // The entry's own key, not an either/or over two of them: a
            // ternary here files any tab it does not name under another
            // tab's key, silently. See `DOCK_RAIL`.
            data-track={d.track}
            data-dock-tab={d.key}
            data-workspace-panel={marks ? d.key : undefined}
            aria-pressed={on}
            aria-controls={marks ? "workspace-dock" : undefined}
            aria-label={d.title}
            title={off ? `${d.title} — ${off}` : below ? `${d.title} — below the panel; click to focus it` : on ? `hide ${d.title.toLowerCase()} (⌘J)` : `${d.title} (⌘J)`}
            onClick={() => onPick(d.key, on)}
            onKeyDown={marks ? (e) => {
              if (e.altKey || e.ctrlKey || e.metaKey) return;
              const buttons = [...(e.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>("[data-workspace-panel]") ?? [])];
              const at = buttons.indexOf(e.currentTarget);
              const last = buttons.length - 1;
              const next = e.key === "ArrowDown" ? (at + 1) % buttons.length
                : e.key === "ArrowUp" ? (at + last) % buttons.length
                : e.key === "Home" ? 0 : e.key === "End" ? last : null;
              if (next === null) return;
              e.preventDefault();
              buttons[next]?.focus();
            } : undefined}
          >
            {d.icon}
            {marks?.[d.key] === "waits" && <span className="wsf-rail-dot" title="Text that is not saved" aria-label="Text that is not saved" />}
            {marks?.[d.key] === "fresh" && <span className="wsf-rail-dot new" data-testid="memory-fresh" title="Changed since you looked" aria-label="Changed since you looked" />}
            {/* Open PRs, dim; red and counting only the ones that NEED you
                (failing, changes requested, conflicting, merged while its
                place exists) once any do. On the icon, not the nav rows:
                the nav's dot is agent activity, and a second dot there would
                have to be read by colour alone (proposal §7). */}
            {d.key === "prs" && prsView && (prsView.attention_count > 0 || prsView.open_count > 0) && (
              <span
                className={"rail-count prs-count" + (prsView.attention_count > 0 ? " attn" : "")}
                data-testid="prs-count"
              >
                {prsView.attention_count > 0 ? prsView.attention_count : prsView.open_count}
              </span>
            )}
          </button>
        );
      })}
    </>
  );
}

function WorkspaceDockTerminal({ shown, children }: { shown: boolean; children: React.ReactNode }) {
  const [opened, setOpened] = useState(shown);
  if (shown && !opened) setOpened(true);
  return opened || shown ? <div className="dock-body" hidden={!shown}>{children}</div> : null;
}

/** Pending setup offers — the way BACK to the release notes' band, and the
 *  only mark offers make anywhere outside it. It travels with the dock group
 *  (foot of the dock rail, or of the merged strip), and the CALLER gates it on
 *  `offers.length > 0` and nothing else (offers-check.mjs): no place, no
 *  project, no screen, which is the v0.25.0 lesson. */
function OffersRailButton({ count, onOpen }: { count: number; onOpen: () => void }) {
  return (
    <button className="rail-icon rail-offers" data-track="offers" title={offersTitle(count)}
      onClick={() => onOpen()}>
      <Icons.Sparkles size={17} />
      <span className="rail-count">{count}</span>
    </button>
  );
}

/** Drag to arrange: the drop zones, painted over the window while a grip is
 *  held. NOTHING moves until the drop — no live reflow, so no pane is resized
 *  mid-drag (every distinct grid is a SIGWINCH). Pointer-transparent: the grip
 *  holds pointer capture, and App hit-tests the zones itself (`destAt`), so
 *  nothing underneath — an xterm, the nav overlay — can steal the gesture. */
function ArrangeOverlay({ grip, geo, hover, current }: {
  grip: Grip; geo: Geometry; hover: string | null; current: (d: Dest) => boolean;
}) {
  return (
    <div className="arrange-catch" data-testid="arrange-overlay" aria-hidden="true">
      {destinations(grip).map((d) => {
        const r = zoneOf(d.id, geo);
        if (!r) return null;
        const here = current(d);
        return (
          <div key={d.id} data-zone={d.id}
            className={"arrange-zone" + (here ? " here" : hover === d.id ? " hover" : "")}
            style={{ left: r.left, top: r.top, width: r.right - r.left, height: r.bottom - r.top }}>
            <span className="arrange-zone-label">{here ? `${d.label} — already here` : d.label}</span>
          </div>
        );
      })}
    </div>
  );
}

const bucketOf = (p: Place) => (p.declared?.pinned ? "pinned" : p.lifecycle_effective);
/** Worth a look. `behind` counts only for `(main)`, where the base ref IS
 *  origin/main and ↓ means "pull" — on a worktree it only says the base moved
 *  under you, which is not something the worktree did wrong and not something
 *  the attention filter should collect. `dirty` and `ahead` are work that
 *  exists nowhere else yet; those are the signals. */
const hasAttention = (p: Place) => !!p.dirty || !!p.ahead || (p.is_main && !!p.behind);

// nav icons live in ./icons now — inline SVG, inheriting currentColor per theme
const FolderIcon = Icons.Folder16;
const HomeIcon = Icons.Home;

function ago(epoch?: number): string {
  if (!epoch) return "";
  const s = Math.floor(Date.now() / 1000) - epoch;
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}

// ── afterglow: "Claude finished a task here", decaying ───────────────────────
// The busy dot vanishing used to be the end of all visibility. These tiers keep
// a place lit after its work lands and dim it out over the horizon, so the nav
// answers "what moved recently" at a glance.
//
// The MATH lives in ./afterglow — how many tiers there are and how far they
// reach is Settings → Navigation → Afterglow (`done_horizon_secs` /
// `done_steps`, geometrically spaced from a pinned 15-minute first boundary),
// so nothing here may hardcode a boundary. `bounds` is derived once per render
// and both the nav row and the Resume list read the same one.
//
// Still DISCRETE, not a continuous fade, and the three reasons outlive the
// tiers becoming configurable: absolute opacity is unreadable on its own (only
// the contrast BETWEEN rows carries), a CSS animation long enough to cover a
// horizon of hours is frozen at frame 0 by `prefers-reduced-motion`
// (tokens.css) — full brightness forever, the exact inverse of the signal — and
// steps are assertable with getComputedStyle instead of racing an in-flight
// animation. Only tier 1 is a CLASS (`.t1`, the ring); the dimmer tiers are an
// inline opacity, because the step count is no longer known to the stylesheet.
/// "When did I last USE this place" — opened or worked, whichever is newer.
///
/// ONE consumer left: the restore-on-launch target. Every list a user reads —
/// the nav tree, ⌘K, the home Resume list — orders and labels by `activityAt`
/// instead, so the age printed on a row is the reason it sits where it does.
/// Three lists that agreed on nothing were three different answers to "what did
/// I touch last".
///
/// Restore keeps THIS key because it deliberately has no commit-epoch fallback.
/// A worktree created from the CLI and never touched has a commit from
/// yesterday and no user history at all; `activityAt` would rank it above a
/// place actually opened last week, and the app would launch itself into a
/// place the user has never seen. A list can survive being wrong about that —
/// it shows the next row too. The restore target can't.
const usedEpoch = (p: Place) =>
  Math.max(p.declared?.last_opened_epoch ?? 0, p.declared?.last_worked_epoch ?? 0);

// fixed-order signal glyphs; geometry (3-col row grid) guarantees no collision.
//
// Drift (proposal §10) is a GLYPH, not a dot: `.status-dot.waiting` is already
// amber = "Claude needs input", the app's highest-value signal, and a second
// amber dot would be indistinguishable from it. It goes FIRST because the
// overflow below truncates at MAX — and drift is the one signal here that names
// a broken worktree rather than ordinary work in progress.
function glyphs(p: Place, drift?: boolean) {
  const g: { cls: string; text: string; title: string }[] = [];
  if (drift) g.push({ cls: "g-drift", text: "⚑", title: "config drift — right-click the project → Project settings…" });
  if (p.dirty) g.push({ cls: "g-dirty", text: `●${p.dirty_files ?? ""}`, title: `${p.dirty_files ?? "dirty"} uncommitted` });
  if (p.ahead) g.push({ cls: "g-ahead", text: `↑${p.ahead}`, title: `${p.ahead} ahead of the base branch` });
  // ↓ is main-only. For `(main)` the base ref IS origin/main, so behind is the
  // app's one honest "you need to pull". On a worktree the same number means
  // "the base moved" — true, unactionable, and printed on nearly every row once
  // main advances, which is what made the nav read as a wall of alarm.
  if (p.is_main && p.behind) g.push({ cls: "g-behind", text: `↓${p.behind}`, title: `${p.behind} to pull` });
  if (p.detached) g.push({ cls: "g-det", text: "⑂", title: "detached HEAD" });
  const MAX = 4;
  if (g.length > MAX) return [...g.slice(0, MAX), { cls: "g-more", text: `+${g.length - MAX}`, title: "more" }];
  return g;
}

/** How long a place may sit untouched before its row dims. Two weeks is the
 *  same horizon `crates/worktrees-core`'s health checking will mirror as
 *  `STALE_SECS` — keep the two in sync; the nav and a `worktrees status`
 *  verdict disagreeing about what "stale" means would be worse than either
 *  number being wrong. Aging is a DIM, never a reorder: a pinned place keeps
 *  the spot you put it in and just stops pretending it is current. */
const STALE_DAYS = 14;

type Ctx =
  | { kind: "place"; x: number; y: number; repo: string; slug: string }
  // `ws`: opened on the project's row UNDER a named workspace (workspaces.ts),
  // which adds "Remove from workspace".
  | { kind: "project"; x: number; y: number; root: string; ws?: string }
  // A named workspace's header menu. Its "Add project ▸" and a project's
  // "Add to workspace ▸" are not menus of their own: each is a SubMenu that
  // opens beside its row on hover (SubMenu.tsx).
  | { kind: "ws"; x: number; y: number; id: string }
  // The ⇄ popover. Same state machine as the right-click menus on purpose: only
  // one of them can be open, and every dismissal path already clears it.
  | { kind: "sync"; x: number; y: number; root: string }
  // The nav footer's add menu. A project can arrive three ways now — created,
  // added from disk, imported off the hub — and three footer buttons would be
  // three permanent rows of chrome for an act performed a handful of times.
  | { kind: "add"; x: number; y: number };

// Single-quote for pasting into a shell (the main session name carries parens).
const shq = (s: string) => `'${s.replace(/'/g, "'\\''")}'`;

// "v0.2.1" vs "0.2.0" — numeric per-component version compare (a > b).
const vparts = (s: string) => s.replace(/^v/, "").split(".").map((n) => parseInt(n, 10) || 0);
const vnewer = (a: string, b: string) => {
  const x = vparts(a), y = vparts(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
};

// Sections of the embedded CHANGELOG strictly newer than `seen`, up to `current`.
function changelogBetween(changelog: string, seen: string, current: string): string {
  const sections = changelog.split(/^## /m).slice(1);
  const out: string[] = [];
  for (const sec of sections) {
    const m = sec.match(/^\[([0-9][^\]]*)\]/);
    if (!m) continue;
    const v = m[1];
    if (vnewer(v, seen) && !vnewer(v, current)) out.push("## " + sec.trimEnd());
  }
  return out.join("\n\n");
}

// keepachangelog markdown → typed sections, so "What's new" renders formatted
// notes instead of raw markdown. Hard-wrapped bullet continuations are unwrapped.
type NotesItem = { lead: string; rest: string };
type NotesGroup = { name: string; items: NotesItem[] };
type NotesSection = { version: string; date: string; groups: NotesGroup[] };

// A changelog entry reads as a headline plus its explanation: house style opens
// each bullet with a bolded lead sentence. Peeling that off is what lets the
// notes show the headlines and keep the paragraphs one click away.
//
// `[^*]+` rather than a lazy `.+?` — the same shape INLINE's own strong arm
// uses, and for the same reason: `**a** and **b**` must lead with `a`, never
// swallow through to the second run. It also means a lead can hold `code` but
// not nested *em*, which is exactly what renderInline already assumes.
//
// Older entries (roughly the first half of the file) have no bolded lead at
// all. Those are all lead and have nothing to open — the parser adapts to the
// file, not the other way round.
function splitItem(raw: string): NotesItem {
  const m = raw.match(/^\*\*([^*]+)\*\*\s*/);
  if (!m) return { lead: raw, rest: "" };
  return { lead: m[1].trim(), rest: raw.slice(m[0].length).trim() };
}

function parseNotes(md: string): NotesSection[] {
  // Parsed RAW first — a hard-wrapped bullet is only whole once its
  // continuation lines have been appended, so the lead/rest split runs after
  // the loop rather than inside it.
  type RawGroup = { name: string; items: string[] };
  type RawSection = { version: string; date: string; groups: RawGroup[] };
  const sections: RawSection[] = [];
  let sec: RawSection | null = null;
  let group: RawGroup | null = null;
  for (const line of md.split("\n")) {
    const h2 = line.match(/^## \[([^\]]+)\](?:\s*-\s*(.*))?/);
    if (h2) {
      sec = { version: h2[1], date: (h2[2] ?? "").trim(), groups: [] };
      sections.push(sec);
      group = null;
      continue;
    }
    const h3 = line.match(/^### (.+)/);
    if (h3 && sec) {
      group = { name: h3[1].trim(), items: [] };
      sec.groups.push(group);
      continue;
    }
    const li = line.match(/^[-*] (.+)/);
    if (li && group) { group.items.push(li[1].trim()); continue; }
    if (line.trim() && group && group.items.length) {
      group.items[group.items.length - 1] += " " + line.trim();
    }
  }
  return sections
    .filter((s) => s.groups.some((g) => g.items.length))
    .map((s) => ({
      version: s.version,
      date: s.date,
      groups: s.groups.map((g) => ({ name: g.name, items: g.items.map(splitItem) })),
    }));
}

// `code` / **strong** / *em* / [text](url) — the inline markup the changelog
// uses. One alternation, code first, so a `**` inside a code span stays literal.
// The inner text of a match can never re-match its own delimiter (each arm
// forbids it), so the recursion below bottoms out after a few levels.
const INLINE = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*\s][^*]*\*|\[[^\]]+\]\([^()\s]+\))/;
const INLINE_LINK = /^\[([^\]]+)\]\(([^()\s]+)\)$/;
function renderInline(s: string, onError: (e: unknown) => void): React.ReactNode[] {
  return s.split(INLINE).map((part, i) => {
    if (i % 2 === 0) return part;
    if (part.startsWith("`")) return <code key={i}>{part.slice(1, -1)}</code>;
    if (part.startsWith("**")) return <strong key={i}>{renderInline(part.slice(2, -2), onError)}</strong>;
    const link = INLINE_LINK.exec(part);
    if (link) return renderLink(link[1], link[2], i, onError);
    return <em key={i}>{renderInline(part.slice(1, -1), onError)}</em>;
  });
}

/** A release note's link. `safeHref` vets the target, and only an http(s) one
 *  is a link at all: the notes have no document to resolve a relative path or
 *  an `#anchor` against. Both `click` and `auxclick` are ours, because a
 *  middle-click fires no `click` and the WebView would follow the `href`. */
function renderLink(label: string, target: string, key: number, onError: (e: unknown) => void): React.ReactNode {
  const href = safeHref(target);
  if (!href || !/^https?:/i.test(href)) return <span key={key} title={target}>{renderInline(label, onError)}</span>;
  const go = (e: React.MouseEvent) => {
    e.preventDefault();
    // A link in a headline sits in the button that opens the entry.
    e.stopPropagation();
    if (e.button > 1) return; // auxclick is the right button too
    openUrl(href).catch((err) => onError(`open ${href}: ${String(err)}`));
  };
  return <a key={key} className="md-link" href={href} title={href} onClick={go} onAuxClick={go}>{renderInline(label, onError)}</a>;
}

function ReleaseNotes({ sections, notes, open, onToggle, onError }: {
  sections: NotesSection[];
  notes: string;
  open: Set<string>;
  onToggle: (id: string) => void;
  /** A link that could not be opened. */
  onError: (e: unknown) => void;
}) {
  if (!sections.length) return <pre className="notes">{notes}</pre>;
  return (
    <div className="relnotes">
      {sections.map((sec, si) => (
        <section key={sec.version}>
          <div className="rel-head">
            {sections.length > 1 && <b className="rel-v">v{sec.version}</b>}
            {sec.date && <span className="rel-date">{sec.date}</span>}
          </div>
          {sec.groups.map((g, gi) => (
            <div key={g.name} className="rel-group">
              <span className={`rel-tag rel-${g.name.toLowerCase()}`}>{g.name}</span>
              <ul>
                {g.items.map((it, i) => {
                  const id = `${si}:${gi}:${i}`;
                  const on = open.has(id);
                  return (
                    <li key={i} className="rel-item">
                      {/* The whole row is the target, not just the chevron. An
                          item with no paragraph behind it still reads as a
                          headline, but it is not a button: it has nothing to
                          open, and a link inside a disabled button cannot be
                          pressed. */}
                      {it.rest ? (
                        <button
                          className={"rel-lead" + (on ? " on" : "")}
                          aria-expanded={on}
                          onClick={() => onToggle(id)}
                        >
                          <span className="rel-chev"><Icons.ChevronRight size={12} /></span>
                          <span>{renderInline(it.lead, onError)}</span>
                        </button>
                      ) : (
                        <div className="rel-lead flat">
                          <span className="rel-chev" />
                          <span>{renderInline(it.lead, onError)}</span>
                        </div>
                      )}
                      {on && it.rest && <p className="rel-body">{renderInline(it.rest, onError)}</p>}
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}

// "What's new" — the release notes, on first launch after an update and from
// Settings → Updates. MODULE SCOPE and self-contained: the per-item open set
// and the header's Show/Hide details toggle are one piece of state that nothing
// outside the modal reads, and a component defined inside App() would be
// re-created (and reset) by the 3s poll.
function WhatsNewModal({ version, notes, manual, offers, onTakeOffer, onSilenceOffer, onClose, onError }: {
  version: string;
  notes: string;
  manual: boolean;
  /// Pending offers, pinned above the notes — in the MANUAL view too. That one
  /// used to get none ("the reader is already in Settings"), which left no way
  /// back to the band once one offer had been taken: taking closes these notes,
  /// so the other rows went with them until the next release.
  offers: Offer[];
  onTakeOffer: (o: Offer) => void;
  onSilenceOffer: (o: Offer) => void;
  onClose: () => void;
  onError: (e: unknown) => void;
}) {
  const sections = useMemo(() => parseNotes(notes), [notes]);
  const [open, setOpen] = useState<Set<string>>(() => new Set());
  // Escape closes the notes, and only the notes — this opens FROM Settings and
  // so sits above it on the Escape stack (see useEscape).
  useEscape(onClose);
  // Only entries that HAVE a paragraph can open, so "Show details" is measured
  // against those — otherwise the label would flip to "Hide details" for a set
  // of notes where nothing ever opened.
  const openable = useMemo(() => {
    const ids: string[] = [];
    sections.forEach((sec, si) => sec.groups.forEach((g, gi) => g.items.forEach((it, i) => {
      if (it.rest) ids.push(`${si}:${gi}:${i}`);
    })));
    return ids;
  }, [sections]);
  // Derived, never a second boolean: opening every row by hand and pressing the
  // header toggle must not both mean "show details".
  const allOpen = openable.length > 0 && openable.every((id) => open.has(id));
  const toggle = (id: string) => setOpen((prev) => {
    const next = new Set(prev);
    if (!next.delete(id)) next.add(id);
    return next;
  });
  return (
    <div className="modal-scrim stacked" onClick={onClose}>
      <aside className="modal whatsnew-modal" onClick={(e) => e.stopPropagation()}>
        <header className="settings-h">
          <b>{manual ? "Release notes" : `What's new — v${version}`}</b>
          {openable.length > 0 && (
            <button className="icon-btn" onClick={() => setOpen(allOpen ? new Set() : new Set(openable))}>
              {allOpen ? "Hide details" : "Show details"}
            </button>
          )}
          <button className="icon-btn" title="close" onClick={onClose}><Icons.X size={13} /></button>
        </header>
        {offers.length > 0 && (
          /* ABOVE the notes and outside `.settings-body`, which is the only
             part of this modal that scrolls — so the band is pinned and a long
             changelog cannot push it under a fold. It sat below the notes once;
             the entry it replaced sat fourth of six INSIDE them. Both were
             missed by the person who wrote them, which is three variations of
             the same mistake: the thing to DO was placed after the thing to
             read.

             Deliberately not a card. The body below is full of bordered
             entries, so another bordered box would read as one more of them —
             a full-bleed band is a different KIND of object at a glance. The
             tint is `--ai`, because purple already means claude everywhere in
             this app (see tokens.css), which also keeps it distinct from
             `--accent`, the generic interactive hue.

             It is NOT the only way to reach the offer, and must not be: the
             automatic view appears once per version and never at all on a
             fresh install. The dock rail's sparkles button reopens THIS band
             for as long as anything is pending, Settings → Updates → Release
             notes shows it too, and each destination panel carries the same
             dismissal on demand. */
          <div className="wn-offers">
            {offers.length > 1 && (
              <div className="wn-offers-h">{offers.length} things to set up</div>
            )}
            {offers.map((o) => (
              <div className="wn-offer" key={o.id}>
                <Icons.SquareTerminal size={15} />
                <div className="wn-offer-txt">
                  <div className="wn-offer-t">{o.title}</div>
                  <div className="wn-offer-b">{o.body}</div>
                </div>
                <div className="wn-offer-acts">
                  {/* The one FILLED button in this modal. Everything else here
                      is text, so the single accent fill is unambiguous. */}
                  <button className="enter-btn sm" onClick={() => onTakeOffer(o)}>{o.cta}</button>
                  <button className="mcp-dismiss" onClick={() => onSilenceOffer(o)}>Don't show again</button>
                </div>
              </div>
            ))}
          </div>
        )}
        <div className="settings-body">
          <ReleaseNotes sections={sections} notes={notes} open={open} onToggle={toggle} onError={onError} />
        </div>
        <div className="modal-foot">Full changelog · Settings → Updates</div>
      </aside>
    </div>
  );
}

// Rename-in-place for the space header's name.
//
// ⚠ MODULE SCOPE, and it has to be: a component defined inside App() gets a new
// identity on every render, so React would unmount and recreate this input —
// and the 3s poll renders App constantly. It would lose focus, the caret, and
// any partial edit, roughly once per keystroke's worth of polling.
//
// Uncontrolled + committed on blur, matching the note strip. Enter commits,
// Escape reverts; both blur, so `done` guards against the blur handler firing a
// second commit after the key already handled it.
function TitleEditor({ initial, slug, onCommit, onCancel }: {
  initial: string;
  slug: string;
  onCommit: (v: string) => void;
  onCancel: () => void;
}) {
  const done = useRef(false);
  return (
    <input
      className="title-input"
      defaultValue={initial}
      autoFocus
      spellCheck={false}
      aria-label={`Name for ${slug}`}
      placeholder={slug}
      onFocus={(e) => e.currentTarget.select()}
      onBlur={(e) => { if (!done.current) { done.current = true; onCommit(e.currentTarget.value); } }}
      onKeyDown={(e) => {
        if (e.key === "Enter") { done.current = true; onCommit(e.currentTarget.value); }
        else if (e.key === "Escape") { done.current = true; onCancel(); }
        else return;
        e.preventDefault();
        e.stopPropagation(); // never let Enter/Escape reach the global keydown
      }}
    />
  );
}

// ── named workspaces (idea board phase 2): the nav's pieces, module scope ──

/** The switch at the top of the nav: Workspaces | All projects (Workspaces
 *  first, the owner's order of 2026-11-14). During a drag
 *  each segment is a drop zone (`data-ws-switch`): a project held over
 *  "Workspaces" flips the view to it (spring-load), and a project dragged out
 *  of a workspace onto "All projects" is taken out of that workspace. */
function NavViewSwitch({ view, onPick, dropOn, waits, needs }: {
  /** A workspace's chat waits on the person (an amber dot on Workspaces). */
  waits: boolean;
  /** What a project the Workspaces view does not show needs (Everything Else
   *  hidden): a dot on All projects, amber for waiting, purple for unread. */
  needs: Rollup;
  view: NavView;
  onPick: (v: NavView) => void;
  /** The segment the drag in flight would drop on, lit. */
  dropOn: NavView | null;
}) {
  return (
    <div className="nav-view" role="tablist" aria-label="nav view">
      {(["workspaces", "projects"] as const).map((v) => (
        <button
          key={v}
          role="tab"
          aria-selected={view === v}
          className={"nav-view-seg" + (view === v ? " on" : "") + (dropOn === v ? " drop-on" : "")}
          data-drop="ws-switch"
          data-ws-switch={v}
          data-testid={`nav-view-${v}`}
          data-track={v === "projects" ? "nav.view.projects" : "nav.view.workspaces"}
          onClick={() => onPick(v)}
        >{VIEW_LABEL[v]}{v === "workspaces" && waits && <span className="wsc-dot waiting" data-testid="nav-ws-waits" title="a workspace chat is waiting on you" />}{v === "projects" && needs && <span className={"wsc-dot " + needs} data-testid="nav-all-needs" title={needs === "waiting" ? "a project in no workspace is waiting on you" : "a project in no workspace has work you have not seen"} />}</button>
      ))}
    </div>
  );
}

/** A workspace's name, typed inline: in its header (rename) or at the foot of
 *  the list (new). Enter or blur commits, Escape cancels; an empty name is a
 *  cancel, never an error. */
function WsNameField({ initial, onCommit, onCancel }: {
  initial: string;
  onCommit: (v: string) => void;
  onCancel: () => void;
}) {
  const done = useRef(false);
  const commit = (v: string) => {
    if (done.current) return;
    done.current = true;
    if (v.trim() && v.trim() !== initial) onCommit(v.trim()); else onCancel();
  };
  return (
    <input
      className="title-input ws-name-input"
      data-testid="ws-name-input"
      defaultValue={initial}
      autoFocus
      spellCheck={false}
      maxLength={80}
      aria-label="Workspace name"
      placeholder="workspace name"
      onFocus={(e) => e.currentTarget.select()}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      onBlur={(e) => commit(e.currentTarget.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit(e.currentTarget.value);
        else if (e.key === "Escape") { done.current = true; onCancel(); }
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
    />
  );
}

/** A named workspace's header row. A drag handle for reordering, a drop zone
 *  for a project (`data-ws-id` on the group around it), and its menu. */
function WorkspaceHeader({ w, open, naming, rollup, active, onOpen, onToggle, onMenu, onArm, onRename, onRenameCancel }: {
  w: WsDef;
  open: boolean;
  /** Its overview is what the main area shows (phase 4). */
  active: boolean;
  /** Show its overview. Absent with Ideas off: the name folds the card. */
  onOpen?: () => void;
  naming: boolean;
  rollup: Rollup;
  onToggle: () => void;
  onMenu: (e: React.MouseEvent) => void;
  onArm: (e: React.PointerEvent) => void;
  onRename: (name: string) => void;
  onRenameCancel: () => void;
}) {
  return (
    <div
      className={"ws-h" + (active ? " on" : "")}
      data-testid="ws-header"
      data-track="nav.workspace"
      onContextMenu={onMenu}
      onPointerDown={naming ? undefined : onArm}
    >
      <span className="caret" onClick={onToggle}>{open ? <Icons.ChevronDown size={11} /> : <Icons.ChevronRight size={11} />}</span>
      <span className={"ws-icon" + (rollup ? " " + rollup : "")}><Icons.Layers size={13} /></span>
      {naming
        ? <RowNameField key={w.id} initial={w.name} label="Workspace name" testid="ws-name-input" className="ws-name-input"
            onSave={(typed) => { const c = namedChange(typed, w.name); if (c.kind === "set") onRename(c.title); else onRenameCancel(); }} onCancel={onRenameCancel} />
        // Rename is the menu's Rename… and F2, never a double-click (the
        // owner, 2026-11-27): a double-click here is two clicks, nothing more.
        : <span className="ws-name" data-testid="ws-name" title={onOpen ? "Click for its overview. Right-click to rename." : "Right-click to rename."} onClick={onOpen ?? onToggle}>{w.name}</span>}
      <span className="pcount">{w.projects.length}</span>
      <button className="mini" title="workspace menu" data-testid="ws-menu" data-track="nav.workspace.menu"
        onClick={(e) => onMenu(e)}><Icons.Ellipsis size={13} /></button>
    </div>
  );
}

/** The built-in "Everything Else" header: a workspace header with nothing to
 *  change. No menu, no rename, no drag handle, and it is not a drop target
 *  (it carries no `data-ws-id`). Only the fold. */
function EverythingElseHeader({ w, open, rollup, onToggle }: {
  w: WsDef;
  open: boolean;
  rollup: Rollup;
  onToggle: () => void;
}) {
  return (
    <div className="ws-h fixed" data-testid="ee-header" data-track="nav.everything-else">
      <span className="caret" onClick={onToggle}>{open ? <Icons.ChevronDown size={11} /> : <Icons.ChevronRight size={11} />}</span>
      <span className={"ws-icon" + (rollup ? " " + rollup : "")}><Icons.Layers size={13} /></span>
      <span className="ws-name" onClick={onToggle}>{w.name}</span>
      <span className="pcount">{w.projects.length}</span>
    </div>
  );
}

/** A referenced project that is no longer registered. Kept, never dropped for
 *  the user: they take it out by hand (✕ or the menu). */
function WsGoneRow({ root, onRemove, onMenu, onArm }: {
  root: string;
  onRemove: () => void;
  onMenu: (e: React.MouseEvent) => void;
  onArm: (e: React.PointerEvent) => void;
}) {
  return (
    <div className="project ws-gone" data-testid="ws-gone" data-ws-row={root} onContextMenu={onMenu}>
      <div className="project-h" data-track="nav.project" onPointerDown={onArm}>
        <span className="rollup broken" title="not registered">⊘</span>
        <span className="pname" title={root}>{basename(root)}</span>
        <span className="pgone">not registered</span>
        <button className="mini" title="take it out of this workspace" data-testid="ws-gone-remove"
          data-track="nav.workspace.gone.remove" onClick={onRemove}><Icons.X size={13} /></button>
      </div>
    </div>
  );
}

// A place that does not exist yet — `new` is still running. It stands in the
// nav where the real row will land, so the seconds of git fetch / worktree add /
// tmux read as work in progress instead of a dead app. Deliberately inert: no
// click, no context menu, no drag — there is nothing behind it to act on yet.
// Module scope, like every other stateless row.
function PendingRow({ label }: { label: string }) {
  return (
    <li className="row pending" title={`creating ${label}…`} aria-busy="true">
      <span className="status-dot pending" />
      <span className="row-id"><span className="row-name">{label}</span></span>
      <span className="glyphs"><span className="row-age">creating…</span></span>
    </li>
  );
}

// A picked folder that isn't a git repo. Offering `git init` here is the whole
// point — the old path just said "Not inside a git repository." and stopped.
// The empty first commit rides along because a repo without one cannot host a
// worktree at all (git: "not a valid object name"), so init-only would just
// move the dead end one click later. Module scope: keeps its busy flag across
// App's re-renders.
function InitRepoPrompt({ dir, into, onInit, onCancel }: {
  dir: string;
  /** The workspace it then goes into, by name (`wsArrive`), if any. */
  into?: string | null;
  onInit: (dir: string) => Promise<void>;
  onCancel: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const run = async () => {
    setBusy(true);
    await onInit(dir);
    setBusy(false);
  };
  // On the Escape stack like a popover: it holds the overlay nav open
  // (`navSticky`) until it is answered, and nothing in it takes focus, so the
  // terminal usually still has the keyboard. Swallowed, not passed on, mid-init.
  useEscape(() => { if (!busy) onCancel(); });
  return (
    <div className="newform nav-newform">
      <div className="newform-h">
        Not a git repo · <b>{basename(dir)}</b>
        <button className="mini" title="cancel" disabled={busy} onClick={onCancel}><Icons.X size={13} /></button>
      </div>
      <p className="newform-note">
        <code>{dir}</code> isn't a git repository. Initialize it with an empty first commit?
      </p>
      {into && <p className="newform-note" data-testid="dialog-into">then adds it to <b>{into}</b></p>}
      <button disabled={busy} onClick={run}>{busy ? "Initializing…" : "git init + first commit"}</button>
    </div>
  );
}

// ── ⌘K quick-switcher ──
// Fuzzy SUBSEQUENCE match over a composite key (slug + branch + project basename
// + note). A place matches if the query chars appear IN ORDER (case-insensitive);
// score prefers a contiguous substring hit over a scattered subsequence, an
// earlier hit over a later one, and a slug hit over a branch/project hit.
//
// `rank` (desc) breaks ties, and IS the order when the query is empty — the
// instant "recent places" list, which is the common case. It arrives as a prop
// because it is the NAV's clock (`activityAt`, which closes over App state) and
// the two must not drift: the empty-query list and the tree behind the palette
// show the same places, so any disagreement reads as one of them being broken.
// Each row prints that clock, for the same reason nav rows do.
type SwitchItem = { pv: ProjectView; p: Place };
/** What ⌘K offers beside places: a workspace's chat or document. */
type SwitchMore = { key: string; name: string; where: string; what: string; dot: React.ReactNode; go: () => void };
const SWITCH_CAP = 50; // rendered-list cap for big workspaces (perf; query narrows it)

// subsequence test + a small score; higher is better, -1 = no match.
function fuzzyScore(query: string, hay: string): number {
  if (!query) return 0;
  const q = query, h = hay;
  // strong signal: contiguous substring (and where it lands)
  const sub = h.indexOf(q);
  if (sub >= 0) return 1000 - sub; // earlier = better
  // fall back to in-order subsequence walk
  let hi = 0, gaps = 0, first = -1;
  for (let qi = 0; qi < q.length; qi++) {
    const c = q[qi];
    const found = h.indexOf(c, hi);
    if (found < 0) return -1;
    if (first < 0) first = found;
    if (qi > 0 && found > hi) gaps++;
    hi = found + 1;
  }
  return 400 - first - gaps * 5; // scattered: below any substring hit
}

/** One place's unsent prompt (lib.rs `Draft`). `queued` = the session is
 *  mid-turn, so claude will send this text when the turn ends. */
type Draft = { path: string; text: string; queued: boolean };

/** The one sentence a draft gets, in all three places it is shown. */
const draftTitle = (d: Draft) =>
  (d.queued ? "queued behind the running turn: " : "unsent: ") + d.text;

/** …and the one way it is shortened for a row that already has columns. */
const DRAFT_LEAD = 48;
const draftLead = (d: Draft) =>
  d.text.length > DRAFT_LEAD ? d.text.slice(0, DRAFT_LEAD) + "…" : d.text;

/** The harness whose session is live in `p`, or null. One harness runs per
 *  place; if a stray pair is ever up at once, the first in registry order
 *  (Claude) is named, matching the snapshot, which keeps `tmux_session` on
 *  Claude's in that case. */
function liveAgent(p: Place): Harness | null {
  return liveHarness(p.agent_sessions);
}

/** Every harness live in `a`, in registry order. */
function liveAgents(a: Place["agent_sessions"] | null | undefined): Harness[] {
  return HARNESSES.filter((h) => a?.[h]?.up);
}

/** Older snapshots report the Claude session in the legacy tmux field. */
function agentsOf(p: Place): NonNullable<Place["agent_sessions"]> {
  return p.agent_sessions ?? Object.fromEntries(HARNESSES.map((h) => [h, h === "claude" ? p.tmux_session
    : { name: `${p.tmux_session.name}~agent~${h}`, up: false }])) as Record<Harness, AgentSession>;
}

/** The nav row's provider mark: the Claude spark or the OpenAI blossom (Codex),
 *  nothing when no agent is live. The SVG is aria-hidden, so the span carries
 *  the label; `title` is the hover. Sized in `em` by `.g-agent svg`, so it
 *  follows the glyph cluster's font (and `--ui-rem`), not a fixed px. */
const HARNESS_MARK: Record<Harness, ComponentType<{ size?: number }>> = {
  claude: Icons.ClaudeMark,
  codex: Icons.OpenAIMark,
  pi: Icons.PiMark,
  kimi: Icons.KimiMark,
};

/** How a live agent is named on a row: the harness, and for pi the model too —
 *  a pi lane is defined by which model it runs (`pi · qwen3.6-27b`), where
 *  Claude's and Codex's model is a detail. */
function agentLabel(agent: Harness, model?: string | null): string {
  if (agent === "pi" && model) return `pi · ${model.includes("/") ? model.slice(model.indexOf("/") + 1) : model}`;
  return HARNESS_LABEL[agent];
}

function AgentMark({ agent, model }: { agent: Harness | null; model?: string | null }) {
  if (!agent) return null;
  const label = `${agentLabel(agent, model)} session live`;
  const Mark = HARNESS_MARK[agent];
  return (
    <span className={"g g-agent g-agent-" + agent} title={label} aria-label={label} role="img">
      <Mark />
    </span>
  );
}

function QuickSwitch({ open, items, more, rank, busyPaths, waitingPaths, draftPaths, onPick, onClose }: {
  open: boolean;
  /** A workspace's chats and documents, offered once something is typed. */
  more: SwitchMore[];
  items: SwitchItem[];
  rank: (p: Place) => number;
  busyPaths: Set<string>;
  waitingPaths: Set<string>;
  draftPaths: Map<string, Draft>;
  onPick: (root: string, p: Place) => void;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const [hi, setHi] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);

  const results = useMemo((): (SwitchItem | SwitchMore)[] => {
    const q = query.trim().toLowerCase();
    if (!q) {
      return [...items]
        .sort((a, b) => rank(b.p) - rank(a.p))
        .slice(0, SWITCH_CAP);
    }
    const scored: { it: SwitchItem | SwitchMore; score: number; at: number }[] = [];
    for (const m of more) {
      const name = m.name.toLowerCase(), where = m.where.toLowerCase();
      if (fuzzyScore(q, `${name} ${where}`) < 0 && fuzzyScore(q, `${where} ${name}`) < 0) continue;
      scored.push({ it: m, score: Math.max(fuzzyScore(q, name) + 200, fuzzyScore(q, where), fuzzyScore(q, `${where} ${name}`)), at: 0 });
    }
    for (const it of items) {
      const { pv, p } = it;
      const slug = p.slug.toLowerCase();
      // A renamed place must be findable by the name actually on screen —
      // otherwise ⌘K is the one place a title makes you WORSE off.
      const title = (p.declared?.title ?? "").toLowerCase();
      const branch = (p.branch ?? "").toLowerCase();
      const proj = basename(pv.root).toLowerCase();
      const note = (p.declared?.note ?? "").toLowerCase();
      const composite = `${slug} ${title} ${branch} ${proj} ${note}`;
      // reject early: must match the whole composite as a subsequence
      if (fuzzyScore(q, composite) < 0) continue;
      // rank on the best field, biased toward whatever NAMES the place — the
      // title carries the slug's bias because it is what the user sees
      const s = Math.max(
        fuzzyScore(q, slug) + 200, // slug hits win
        title ? fuzzyScore(q, title) + 200 : -1,
        fuzzyScore(q, branch),
        fuzzyScore(q, proj),
        fuzzyScore(q, note),
      );
      scored.push({ it, score: s, at: rank(p) });
    }
    scored.sort((a, b) => (b.score - a.score) || (b.at - a.at));
    return scored.slice(0, SWITCH_CAP).map((x) => x.it);
  }, [items, more, query, rank]);

  // fresh mount per open (App renders <QuickSwitch> only when open) → autofocus
  // fires and query/highlight reset. Focus the input on mount as a belt-and-braces
  // (autoFocus can miss when the node mounts inside a portal-less overlay).
  useEffect(() => {
    if (open) inputRef.current?.focus();
  }, [open]);
  // On the window, not the input: focus can wander to a row, and the terminal
  // underneath must not get the key either way.
  useEscape(onClose, open);

  // keep the highlighted row in view as Arrow keys move it
  useEffect(() => {
    listRef.current?.querySelector<HTMLElement>(".qs-row.hi")?.scrollIntoView({ block: "nearest" });
  }, [hi]);

  if (!open) return null;

  const pick = (it: SwitchItem | SwitchMore) => { if ("go" in it) { onClose(); it.go(); } else onPick(it.pv.root, it.p); };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setHi((i) => (results.length ? Math.min(i + 1, results.length - 1) : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setHi((i) => Math.max(i - 1, 0));
    } else if (e.key === "Home") {
      e.preventDefault();
      setHi(0);
    } else if (e.key === "End") {
      e.preventDefault();
      setHi(Math.max(results.length - 1, 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const it = results[hi];
      if (it) pick(it);
    }
  };

  return (
    <div className="scrim scrim-center" onClick={onClose}>
      <div className="qs-panel" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Quick switch">
        <input
          ref={inputRef}
          className="qs-input"
          placeholder="Jump to a place…"
          value={query}
          autoFocus
          spellCheck={false}
          onChange={(e) => { setQuery(e.currentTarget.value); setHi(0); }}
          onKeyDown={onKey}
        />
        <div className="qs-list" ref={listRef}>
          {results.length === 0 ? (
            <div className="qs-empty">{more.length ? "Nothing matches" : "No places match"}</div>
          ) : (
            results.map((it, i) => {
              if ("go" in it) {
                return (
                  <div key={it.key} className={"qs-row" + (i === hi ? " hi" : "")} data-track="switch.row" data-testid="switch-more" data-key={it.key}
                    onMouseEnter={() => setHi(i)} onMouseDown={(e) => { e.preventDefault(); pick(it); }}>
                    {it.dot}
                    <span className="qs-slug">{it.name}</span>
                    <span className="qs-proj">{it.where}</span>
                    <span className="qs-age">{it.what}</span>
                  </div>
                );
              }
              const { pv, p } = it;
              const act = placeActivity(busyPaths, waitingPaths, p.path);
              const draft = draftPaths.get(p.path);
              return (
                <div
                  key={`${pv.root}::${p.slug}`}
                  className={"qs-row" + (i === hi ? " hi" : "")}
                  data-track="switch.row"
                  onMouseEnter={() => setHi(i)}
                  onMouseDown={(e) => { e.preventDefault(); pick(it); }} // mousedown: fire before the input blurs
                >
                  <span
                    className={"status-dot" + (act ? " " + act : "")}
                    title={act === "busy" ? "Claude working" : act === "waiting" ? "Claude needs input" : undefined}
                  />
                  <span className="qs-slug">
                    {p.declared?.pinned ? "★ " : p.is_main ? "◆ " : ""}{nameOf(p)}
                  </span>
                  {nameOf(p) !== p.slug && <span className="qs-alias">{p.slug}</span>}
                  <span className="qs-proj">{basename(pv.root)}</span>
                  {p.branch && p.branch !== p.slug && <span className="qs-branch">{p.branch}</span>}
                  <span className={"life " + p.lifecycle_effective}>{p.lifecycle_effective}</span>
                  {/* The first words of an unsent prompt. ⌘K is where you
                      decide WHICH place to go to, so "this one is waiting on
                      you" belongs on the row rather than one hover away. */}
                  {draft && (
                    <span className="qs-draft" title={draftTitle(draft)}>✎ {draftLead(draft)}</span>
                  )}
                  <span className="qs-age">{ago(rank(p))}</span>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}

// ── right dock: files + embedded terminal ───────────────────────────────────
// The Files tab (tree, viewers, split layout) lives in FilesPane.tsx. Both are
// at MODULE scope — components defined inside App() remount every render.

// Files-tab layout cycle for the dock header button.
const NEXT_FILES_LAYOUT: Record<Settings["files_layout"], Settings["files_layout"]> = {
  auto: "stack", stack: "split", split: "auto",
};

// A dock shell is just a ShellPane now — the backend spawns-or-reattaches on
// open, keyed by repo+slug+index (the webview never names one), so there's no
// separate "create the session first" round trip to wait on.

// Terminal tab: several shells per place. Tabs are restored from the shells the
// backend still has running — within a session that survives dock closes and
// place switches, but NOT an app restart (the PTYs are ours, nothing outlives
// the process). A live place defaults to one shell, a closed place to none.
// Only the active shell is mounted; the rest keep running detached, and their
// output is replayed from the backend's ring buffer when you flip back.
// `addToken` bumps → add a tab (⌘⇧T from the global handler).
//
// Inline tab-rename box. Module scope with props, per CLAUDE.md: defined inside
// TerminalTabs it would get a new identity on every render and lose focus after
// the first keystroke. Enter / blur commit, Esc cancels; keys are stopped from
// reaching the global shortcut handler (Esc there closes sheets).
function TermTabRename({ initial, onCommit, onCancel }: {
  initial: string; onCommit: (name: string) => void; onCancel: () => void;
}) {
  const [text, setText] = useState(initial);
  const ref = useRef<HTMLInputElement | null>(null);
  const settled = useRef(false); // Esc unmounts → don't let a trailing blur commit
  useEffect(() => { ref.current?.focus(); ref.current?.select(); }, []);
  const commit = () => { if (settled.current) return; settled.current = true; onCommit(text.trim()); };
  return (
    <input
      ref={ref} className="termtab-rename" value={text} spellCheck={false}
      onChange={(e) => setText(e.currentTarget.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") { e.preventDefault(); commit(); }
        else if (e.key === "Escape") { e.preventDefault(); settled.current = true; onCancel(); }
      }}
    />
  );
}

function TerminalTabs({ repo, slug, sessionUp, termVersion, focusToken, addToken, hydratedTick, names, onRename, tabs, onTabs, activeTab, onActiveTab, goto, onFront, onError, root, onOpenPath, findOpen, findToken, onFindClose }: {
  repo: string; slug: string; sessionUp: boolean; termVersion: number; focusToken: number; addToken: number;
  /** ⌘-clickable paths in the shells (see `TermLinks`). No `onOpenPath`, no
   *  links: a workspace's shells have no Files tab to open one in. */
  root: string; onOpenPath?: (path: string, line?: number, col?: number) => void;
  /** Bumped once, when persisted settings land — see the restore below. */
  hydratedTick: number;
  names: Record<number, string>; onRename: (index: number, name: string | null) => void;
  tabs: number[]; onTabs: (ids: number[]) => void;
  activeTab: number | null; onActiveTab: (index: number | null) => void;
  /** Navigation history putting a tab back in front. `seq` makes a repeat a new
   *  request. A tab that is gone is not resurrected: the front tab stays. */
  goto?: { id: number; seq: number } | null;
  /** The tab actually in front, every time it changes — restore and fallback
   *  included, which `onActiveTab` deliberately is not. What history records.
   *  `undefined` = not known yet (restoring, or unmounted); `null` = no tab. */
  onFront?: (repo: string, slug: string, id: number | null | undefined) => void;
  onError: (e: unknown) => void;
  /** ⌘F goes to whichever shell tab is showing — only that one is mounted */
  findOpen?: boolean; findToken?: number; onFindClose?: () => void;
}) {
  const [ids, setIds] = useState<number[] | null>(null); // null = restoring
  const [active, setActive] = useState<number | null>(null);
  // exited-but-kept tabs (see the shell:exit listener below) — declared here so
  // the restore can seed it: the exit EVENT is transient and a shell that died
  // while the dock was closed had no listener, so liveness rides on the restore
  const [dead, setDead] = useState<number[]>([]);
  // Bumped when the place's session comes back UP, to re-run the restore below
  // (see the effect that watches `sessionUp`).
  const [upToken, setUpToken] = useState(0);
  const idsRef = useRef<number[]>([]);
  idsRef.current = ids ?? [];
  // Read by the restore and by the stable callbacks below, which must NOT be
  // rebuilt when the remembered tab changes — same reason `names` has a ref.
  const activeTabRef = useRef(activeTab);
  activeTabRef.current = activeTab;
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;
  const onTabsRef = useRef(onTabs);
  onTabsRef.current = onTabs;
  /** Change the tab strip AND remember it, so the tabs you opened are still
   *  there after a restart. Only deliberate edits go through here: the restore
   *  must not write, or a place visited while its session is down would record
   *  the empty strip it is correctly showing.
   *
   *  `shown` and `remembered` are separate because they legitimately differ. A
   *  place whose session is down shows NO tabs — remembered ones are gated out,
   *  since resurrecting tabs for a dead session would be a lie — so if a
   *  deliberate edit wrote the visible strip, the first "+ new terminal" there
   *  would record `[1]` over the `[1,2,3]` you actually have. Callers pass what
   *  to display and, separately, what the record should become. */
  const commitIds = useCallback((shown: number[], remembered: number[]) => {
    setIds(shown);
    onTabsRef.current(remembered);
  }, []);
  /** Sorted union — the record must never lose a tab it already knew about. */
  const withRemembered = (list: number[]) =>
    [...new Set([...tabsRef.current, ...list])].sort((a, b) => a - b);
  const onActiveTabRef = useRef(onActiveTab);
  onActiveTabRef.current = onActiveTab;
  /** Change tabs AND remember it. Every path that moves the front tab goes
   *  through here, so "what I was looking at" is whatever the user last did. */
  const pick = useCallback((id: number | null) => {
    setActive(id);
    onActiveTabRef.current(id);
  }, []);
  const restoringRef = useRef(true);
  const onFrontRef = useRef(onFront);
  onFrontRef.current = onFront;
  const front = ids === null ? undefined : active;
  useEffect(() => {
    onFrontRef.current?.(repo, slug, front);
    // Unmounting (the dock left the Terminal tab) makes it unknown again, or the
    // next mount's first render would read the old front as already restored.
    return () => onFrontRef.current?.(repo, slug, undefined);
  }, [repo, slug, front]);
  // While the restore is in flight there is nothing to pick from — it reads
  // `activeTab`, which history has already written, so it lands there itself.
  useEffect(() => {
    if (!goto || restoringRef.current) return;
    if (idsRef.current.includes(goto.id)) pick(goto.id);
  }, [goto?.seq, pick]);
  // names is read by the restore, which must NOT re-run on every rename
  const namesRef = useRef(names);
  namesRef.current = names;
  const [editing, setEditing] = useState<number | null>(null);
  const labelOf = (id: number) => names[id] || `sh ${id}`;

  // Restore tabs from the live shell registry on mount / place change, UNIONed
  // with the strip this place had last time. Shells do not outlive the app, so
  // that remembered strip is what brings a tab back at all: activating it
  // mounts ShellPane, which spawns a fresh shell — in the tab's LAST directory,
  // which the backend remembers separately (shell-cwds.json). The union is
  // gated on a live session, so a closed place still shows nothing.
  //
  // `names` is unioned in as well, purely for installs that predate the strip
  // being remembered: their only record of a tab is the fact it was named.
  useEffect(() => {
    let alive = true;
    restoringRef.current = true;
    setIds(null); setActive(null); setDead([]); setEditing(null);
    invoke<{ index: number; dead: boolean }[]>("list_shell_sessions", { repo, slug })
      .then((existing) => {
        if (!alive) return;
        const isTab = (n: number) => Number.isInteger(n) && n > 0;
        const remembered = sessionUp
          ? [...tabsRef.current.filter(isTab), ...Object.keys(namesRef.current).map(Number).filter(isTab)]
          : [];
        const union = [...new Set([...existing.map((t) => t.index), ...remembered])].sort((a, b) => a - b);
        const list = union.length ? union : (sessionUp ? [1] : []);
        setDead(existing.filter((t) => t.dead).map((t) => t.index));
        // The remembered tab, if it is still one of the tabs — it can have been
        // closed, or belong to a session that is now down. Restoring does NOT
        // write the fallback back: a place whose remembered tab is temporarily
        // absent should find it again next time, not have it overwritten.
        const want = activeTabRef.current;
        setIds(list); setActive(want != null && list.includes(want) ? want : list[0] ?? null);
        restoringRef.current = false;
      })
      .catch((e) => {
        if (!alive) return;
        setIds(sessionUp ? [1] : []); setActive(sessionUp ? 1 : null); restoringRef.current = false; onError(e);
      });
    return () => { alive = false; };
    // sessionUp intentionally excluded — its transitions are handled below so a
    // flip doesn't clobber the user's tabs mid-session. `upToken` is that
    // handling for down→up: a fresh restore, rather than the raw flip.
    //
    // `hydratedTick` is here for the reason the Files viewer's restore already
    // depends on it: the settings layout effect AWAITS an invoke, so a place
    // entered before it resolves reads DEFAULTS' empty `term_tabs`/
    // `term_tab_names`. The union is then empty and the restore falls back to a
    // single unnamed `sh 1` — while the real strip sits untouched on disk,
    // because the restore deliberately never writes its fallback back. Nothing
    // else re-runs it, so the tabs stay gone until you leave the place and
    // return. Re-running on hydration is safe: the union includes the live
    // shells, so a tab added in that window survives it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repo, slug, upToken, hydratedTick]);

  // When the place's session goes DOWN, Close swept its dock shells too (same
  // rule as the tmux era: scratch shells die with the place) — clear the tabs so
  // the dock reflects reality instead of resurrecting dead ones.
  const prevUp = useRef(sessionUp);
  useEffect(() => {
    if (prevUp.current && !sessionUp) { setIds([]); setActive(null); }
    // …and the other direction, which nothing used to handle: this component is
    // keyed on the PLACE, so entering a place whose session was down does not
    // remount it and the mount-only restore never runs again. The strip stayed
    // empty until you switched places — with the remembered tabs sitting right
    // there in ui-state.json, which reads as the feature being broken.
    if (!prevUp.current && sessionUp) setUpToken((t) => t + 1);
    prevUp.current = sessionUp;
  }, [sessionUp]);

  // A shell that exits on its own (you typed `exit`, or it died) keeps its tab
  // and says so — a tab that silently vanished would look like a bug, and the
  // scrollback is often the thing you wanted to read. (`dead` state lives above,
  // next to `ids`, because the restore seeds it too.)
  useEffect(() => {
    const un = listen<{ repo: string; slug: string; index: number }>("shell:exit", (e) => {
      if (e.payload.repo !== repo || e.payload.slug !== slug) return;
      setDead((d) => (d.includes(e.payload.index) ? d : [...d, e.payload.index]));
    });
    return () => { un.then((f) => f()); };
  }, [repo, slug]);

  const restartTab = (id: number) => {
    // keepCwd — this closes the DEAD shell to make room for a new one in the
    // same tab, so the tab keeps the directory it was last in.
    invoke("close_shell_session", { repo, slug, index: id, keepCwd: true }).catch(onError);
    setDead((d) => d.filter((x) => x !== id));
    setRestartToken((t) => t + 1); // remount the pane → shell_open spawns afresh
  };
  const [restartToken, setRestartToken] = useState(0);
  // A new connection to the engine re-attaches the shell (its key carries it):
  // the same remount a restart uses, and the ring replays behind its seam.
  const engineGen = useEngine().gen;

  const addTab = useCallback(() => {
    if (restoringRef.current) return; // don't add a tab the restore is about to overwrite
    // Numbered above every index this place KNOWS about, not just the ones on
    // screen. With the session down the strip is empty by design while the
    // record still holds [1,2,3], and picking `max(shown)+1` handed the new tab
    // index 1 — so it appeared already wearing tab 1's name and its shell
    // opened in tab 1's remembered directory. A brand-new tab impersonating a
    // tab you cannot see reads as the app being haunted.
    const known = withRemembered(idsRef.current);
    const cur = idsRef.current;
    const next = (known.length ? Math.max(...known) : 0) + 1;
    const shown = [...cur, next];
    commitIds(shown, withRemembered(shown));
    pick(next);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [commitIds, pick]);

  // ⌘T / ⌘⇧T → add a tab. Skip the initial token value so mounting doesn't add
  // one — which is also what lets ⌘T bump the token in the same render that
  // MOUNTS this component (opening the dock on the Terminal tab) without the
  // restore and the bump both producing a tab.
  const firstTok = useRef(true);
  useEffect(() => {
    if (firstTok.current) { firstTok.current = false; return; }
    addTab();
  }, [addToken, addTab]);

  const closeTab = (id: number) => {
    // the tab is going away, so the backend drops its remembered directory too
    // (the counterpart of dropping its name, just below)
    invoke("close_shell_session", { repo, slug, index: id, keepCwd: false }).catch(onError);
    onRename(id, null); // an explicitly closed tab drops its name — otherwise it
                        // would be seeded straight back on the next restore
    const remaining = idsRef.current.filter((x) => x !== id);
    commitIds(remaining, withRemembered(remaining).filter((x) => x !== id));
    if (active === id) pick(remaining.length ? remaining[remaining.length - 1] : null);
  };

  if (ids === null) return <div className="tree-note">…</div>;

  return (
    <div className="termtabs">
      <div className="termtab-strip">
        {ids.map((id) => (
          <span key={id} className={"termtab" + (active === id ? " on" : "") + (dead.includes(id) ? " dead" : "")}>
            {editing === id ? (
              <TermTabRename
                initial={labelOf(id)}
                onCommit={(name) => { onRename(id, name && name !== `sh ${id}` ? name : null); setEditing(null); }}
                onCancel={() => setEditing(null)}
              />
            ) : (
              <button className="termtab-label" data-track="dock.term.tab" title={dead.includes(id) ? "process exited" : "double-click to rename"}
                onClick={() => pick(id)} onDoubleClick={() => setEditing(id)}>{labelOf(id)}</button>
            )}
            <button className="termtab-x" title="close shell" onClick={() => closeTab(id)}><Icons.X size={11} /></button>
          </span>
        ))}
        <button className="termtab-add" title="new terminal (⌘T)" onClick={addTab}><Icons.Plus size={13} /></button>
      </div>
      {active != null ? (
        dead.includes(active) ? (
          <div className="term-empty">
            <div className="term-empty-card">
              <div className="te-title">{labelOf(active)} — process exited</div>
              <button className="enter-btn" onClick={() => restartTab(active)}>Restart shell</button>
            </div>
          </div>
        ) : (
          <ShellPane key={repo + "|" + slug + ":" + active + ":" + restartToken + ":" + engineGen} repo={repo} slug={slug}
            index={active} termVersion={termVersion} focusToken={focusToken}
            root={root} onOpenPath={onOpenPath} onError={onError}
            findOpen={findOpen} findToken={findToken} onFindClose={onFindClose} />
        )
      ) : (
        <div className="term-empty">
          <div className="term-empty-card">
            <div className="te-title">No shells</div>
            <button className="enter-btn with-icon" onClick={addTab}><Icons.Plus size={13} /> new terminal</button>
          </div>
        </div>
      )}
    </div>
  );
}

// ── branch combobox ──
//
// A combobox, NOT a <select>: `switch` is DWIM — local branch → switch,
// remote-only → track it, anything else → create it off the default base — so a
// picker that only offered existing branches would delete the create path.
// Typing stays first-class; the list just means you no longer have to remember
// the name.
//
// The ▾ is not decoration. Without it this is an input with a placeholder and
// nothing anywhere says a list exists — the popover opened on FOCUS, which you
// can only discover by clicking into a box you believe you have to type into.
//
// Module scope with props, per CLAUDE.md: it holds local state and input focus,
// both of which a component defined inside App() would lose on every render.
// The TEXT is deliberately the parent's: the switcher clears it only on a
// SUCCESSFUL switch, which is knowledge this component does not have.
type BranchList = { branches: string[]; current: string; default_base: string };

function BranchCombo({
  value, data, placeholder, exclude, inputClass, ariaLabel, testid,
  drop = "up", allowCreate = true, disabled = false, autoFocus = false, openOnFocus = true,
  onChange, onOpen, onCommit,
}: {
  value: string;
  /** null = not loaded yet (the pop says so). The PARENT owns the fetch: one
   *  list can back two fields, and only the parent knows when to invalidate. */
  data: BranchList | null;
  placeholder: string;
  /** A branch to drop from the list — the switcher hides the one you are on. */
  exclude?: string;
  inputClass: string;
  ariaLabel: string;
  testid?: string;
  /** Which way the popover grows. "up" for the status bar (last row of the
   *  window); "down" inside a dialog, where up would leave the box off-screen. */
  drop?: "up" | "down";
  /** The DWIM "create X off base" row. Off for a field that must name something
   *  that ALREADY resolves — a base is a start point, not a thing to invent. */
  allowCreate?: boolean;
  disabled?: boolean;
  autoFocus?: boolean;
  /** Whether merely focusing the field opens the list. True in the status bar,
   *  where the field exists to be typed in and the pop has empty space above it.
   *  False in a dialog: the branch field autofocuses on open, and a list dropped
   *  over the fields below it before you have typed anything hides the very
   *  things the dialog was built to show. Typing and the ▾ still open it. */
  openOnFocus?: boolean;
  onChange: (v: string) => void;
  /** First open / first keystroke — the parent's cue to fetch lazily. */
  onOpen: () => void;
  /** Enter, or a row picked with the mouse. */
  onCommit: (v: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [hi, setHi] = useState(0);
  const boxRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  // Per-INSTANCE ids: two combos can be on screen at once (the dialog's Branch
  // and Base), and a duplicated id would point every input's activedescendant
  // at the same list.
  const uid = useId();
  const listId = `${uid}-list`;
  const optId = (i: number) => `${uid}-opt-${i}`;

  const q = value.trim();
  const matches = (data?.branches ?? [])
    .filter((b) => b !== exclude && b.toLowerCase().includes(q.toLowerCase()))
    .slice(0, 50);
  const exact = matches.some((b) => b === q);
  const creating = allowCreate && q.length > 0 && !exact;
  // the create row is last, so ↓ from the top walks real branches first
  const options: { branch: string; create: boolean }[] = [
    ...matches.map((b) => ({ branch: b, create: false })),
    ...(creating ? [{ branch: q, create: true }] : []),
  ];
  // The highlighted row. `hi` is where the arrows and the pointer left it, and
  // the list can shrink under it (a re-read of the branches), so every index
  // into `options` uses `at`: the row drawn lit, the row announced and the row
  // Enter commits are one row, and it exists. -1 = no rows.
  const at = Math.min(hi, options.length - 1);

  // One row, and it is the exact thing already typed: there is nothing to pick.
  // Left visible it would cover whatever sits under the field — in the dialog
  // that is the verdict line, i.e. the answer you typed the branch to get.
  const useless = options.length === 1 && !options[0].create && options[0].branch === q;
  const showPop = open && !useless;
  // Only a VISIBLE pop owns Escape: while it shows, it is above the dialog
  // hosting this field on the Escape stack, so one press closes the list and
  // not the dialog; once it is gone the dialog gets the next press.
  useEscape(() => setOpen(false), showPop);

  const commit = (branch: string) => {
    const b = branch.trim();
    if (!b) return;
    setOpen(false);
    onCommit(b);
  };

  const show = () => { setOpen(true); onOpen(); };

  // click-away — the popover floats over the terminal, so it must not linger
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!boxRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  // ⚠ Every branch below tests `showPop`, NEVER `open`. The suppression above
  // leaves `open` true while nothing is on screen, and a key handler that
  // believed `open` would let an INVISIBLE popover eat the keypress: Enter on
  // the sole exact match (i.e. checking out an existing branch, the common
  // case) silently committed the value it already had and swallowed the submit,
  // and Escape closed a popover the user could not see instead of the dialog.
  // Both then needed a second press that looked like the first had been ignored.
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!showPop) { show(); return; }
      const d = e.key === "ArrowDown" ? 1 : -1;
      // From the row on screen, not from a stale index past the end of the list.
      const n = options.length;
      setHi((i) => (n ? (Math.min(i, n - 1) + d + n) % n : 0));
      return;
    }
    if (e.key === "Enter") {
      // A highlighted row wins; otherwise the raw text does, so Enter still
      // works exactly as it did before the list existed.
      commit(showPop && at >= 0 ? options[at].branch : value);
      // Picking from a VISIBLE list is the whole keypress. Without this the
      // dialog hosting the field would also read it as "submit", so choosing a
      // branch would create the worktree before you had touched base or name.
      // No visible list lets it through, which is what makes Enter still submit.
      if (showPop) e.stopPropagation();
    }
  };

  return (
    <div className={"combo" + (drop === "down" ? " down" : "") + (disabled ? " off" : "")} ref={boxRef}>
      <input
        ref={inputRef}
        className={inputClass}
        placeholder={placeholder}
        value={value}
        role="combobox"
        aria-expanded={showPop}
        aria-label={ariaLabel}
        aria-autocomplete="list"
        aria-controls={showPop ? listId : undefined}
        // Focus never leaves the input, so WITHOUT this the arrow keys are
        // silent to a screen reader and Enter commits a row it never announced.
        aria-activedescendant={showPop && at >= 0 ? optId(at) : undefined}
        data-testid={testid}
        spellCheck={false}
        autoCapitalize="off"
        autoCorrect="off"
        disabled={disabled}
        autoFocus={autoFocus}
        onFocus={() => { if (openOnFocus) show(); else onOpen(); }}
        onChange={(e) => { onChange(e.currentTarget.value); setHi(0); show(); }}
        onKeyDown={onKey}
      />
      <button
        className="combo-caret"
        type="button"
        tabIndex={-1}
        disabled={disabled}
        title="show branches"
        aria-label="show branches"
        // Never let the caret take focus off the field — a click that blurs the
        // input while opening its own popover reads as the list flickering.
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => { if (open) { setOpen(false); return; } show(); inputRef.current?.focus(); }}
      >
        <Icons.ChevronDown size={12} />
      </button>
      {showPop && (
        // The notes sit OUTSIDE the listbox: a `role="listbox"` may only contain
        // options, and "loading branches…" is not one.
        <div className="combo-pop">
          {data === null && <div className="combo-note">loading branches…</div>}
          {data !== null && options.length === 0 && (
            <div className="combo-note">{data.branches.length ? "no branch matches" : "no other branches"}</div>
          )}
          <div role="listbox" id={listId} aria-label={ariaLabel}>
            {options.map((o, i) => (
              <button
                key={(o.create ? "new:" : "b:") + o.branch}
                id={optId(i)}
                className={"combo-item" + (i === at ? " hi" : "") + (o.create ? " create" : "")}
                role="option"
                aria-selected={i === at}
                // mousedown, not click: the input's blur would tear the row out
                // from under the click
                onMouseDown={(e) => { e.preventDefault(); commit(o.branch); }}
                onMouseEnter={() => setHi(i)}
              >
                {o.create ? (
                  <>create <b>{o.branch}</b> off {data?.default_base}</>
                ) : (
                  o.branch
                )}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

// Status-bar branch switcher — the combo above plus the one thing it cannot
// know: whether the switch it just asked for actually landed (the text is
// cleared only if it did).
/** The branch chip in the place header, which is also the branch SWITCHER.
 *
 *  It used to be a combobox parked in the status bar under the terminal. That
 *  row is gone unless it is hosting the usage meter, and a control you can only
 *  reach in one of four Appearance settings is not a control — so the chip that
 *  already names the branch became the thing you click to change it.
 *
 *  `showText` is the header's `showBranch`: false when the branch equals the
 *  slug, which is most worktrees. The button stays either way and drops to the
 *  icon alone there, because the name beside it is already the branch's name. */
function HeaderBranch({ repo, slug, branch, showText, onSwitch, onError }: {
  repo: string; slug: string;
  branch: string | null;
  showText: boolean;
  onSwitch: (branch: string) => Promise<boolean>;
  onError: (e: unknown) => void;
}) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [data, setData] = useState<BranchList | null>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);
  // In flight, so `data` is still null — without this the first open can fire
  // TWO `git for-each-ref`: the click calls load(), and the combo's autofocus
  // re-enters onOpen before the first invoke has resolved. Cleared in `finally`
  // so a FAILED read is retried on the next open.
  const loading = useRef(false);

  // FIXED, not absolute, and focused with `preventScroll`. Both halves are load-
  // bearing, and both were found by hit-testing rather than by looking:
  //
  //  · `.identity` is `overflow: hidden`, so an absolutely-positioned popover
  //    anchored inside it is CLIPPED to a 17px-tall strip — the combo's own
  //    branch list dropped clean out of the box, invisible and unclickable,
  //    while `getBoundingClientRect` still reported a perfectly sensible box.
  //  · focusing the input then made the browser scroll `.identity` (hidden is
  //    still programmatically scrollable) to reveal it, which pushed the place
  //    NAME off the left of the header. `preventScroll` is what stops that.
  useLayoutEffect(() => {
    if (!open) { setPos(null); return; }
    const place = () => {
      const w = wrapRef.current, p = popRef.current;
      if (!w || !p) return;
      const wr = w.getBoundingClientRect();
      const pw = p.offsetWidth;
      const m = 8;
      setPos({
        left: Math.max(m, Math.min(wr.left, window.innerWidth - pw - m)),
        top: wr.bottom + 6,
      });
    };
    place();
    const ro = new ResizeObserver(place);
    if (popRef.current) ro.observe(popRef.current);
    window.addEventListener("resize", place);
    popRef.current?.querySelector("input")?.focus({ preventScroll: true });
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", place);
    };
  }, [open]);
  // The combo owns Escape while its LIST is showing (it sits above this entry
  // on the Escape stack); the next press reaches here and closes the popover.
  // Two presses with the list open, one without — and never a bare field left
  // behind with no key to dismiss it.
  useEscape(() => setOpen(false), open);

  // Reset when the place changes — a half-typed branch belongs to the place it
  // was typed in. (App also keys this component by place, so this is the belt;
  // the key is the braces.)
  useEffect(() => { setText(""); setData(null); setOpen(false); }, [repo, slug]);

  // Lazy: one `git for-each-ref` when the switcher is first opened, not on every
  // place selection.
  const load = () => {
    if (data || loading.current) return;
    loading.current = true;
    invoke<BranchList>("list_branches", { repo, slug })
      .then(setData)
      .catch(onError)
      .finally(() => { loading.current = false; });
  };

  return (
    <div className="branch-wrap" ref={wrapRef}>
      <button
        type="button"
        className={"branch btn" + (showText ? " hi" : "")}
        data-testid="branch-chip"
        aria-label="switch branch"
        aria-expanded={open}
        title={`on ${branch ?? "?"} — click to switch branch`}
        onClick={() => { if (!open) load(); setOpen((v) => !v); }}
      >
        <Icons.GitBranch size={12} />
        {showText && <span className="branch-name">{branch}</span>}
        <span className="branch-caret">▾</span>
      </button>
      {open && (
        <>
          {/* The app's own outside-click catcher, so this popover closes the way
              every other one does. `body.dragging` neutralises it. */}
          <div className="menu-catch" onClick={() => setOpen(false)} />
          <div
            className="branch-pop"
            ref={popRef}
            // Off-screen until the first measurement lands, so it is never
            // painted at 0,0 for a frame on its way to the chip.
            style={pos ? { left: pos.left, top: pos.top } : { left: -9999, top: -9999 }}
          >
            <BranchCombo
              value={text}
              data={data}
              placeholder="switch branch…"
              exclude={data?.current}
              inputClass="switchto"
              ariaLabel="switch branch"
              testid="switch-branch"
              // "down", not the status bar's "up": the header is the FIRST row of
              // the window, and a list opening upward from here has nowhere to go.
              drop="down"
              onChange={setText}
              onOpen={load}
              onCommit={async (b) => {
                if (!(await onSwitch(b))) return;
                setText("");
                // The list is now stale in the one way that shows: `current` still
                // names the branch we just LEFT, so reopening would hide it and
                // offer the branch we are on. Drop it and let the next open re-read.
                setData(null);
                setOpen(false);
              }}
            />
          </div>
        </>
      )}
    </div>
  );
}

/** What is wrong with the folder a new worktree would land in.
 *
 *  NOT `nameProblem` — that one guards a PROJECT directory and rejects `/`,
 *  which would be wrong here: core slugifies the name exactly as it slugifies
 *  the branch, so `feat/x` is a fine name that becomes `feat-x`. What is left is
 *  what the filesystem and the app's own selection model refuse. */
function slugProblem(slug: string): string {
  if (!slug) return "";
  if (slug === "." || slug === "..") return "'.' and '..' are not names";
  if (slug.startsWith(".")) return "a name starting with '.' would make a hidden folder";
  if (slug === "(main)") return "'(main)' is the name of the main checkout";
  // eslint-disable-next-line no-control-regex -- control chars are exactly what this rejects
  if (/[\s\u0000-\u001f\u007f]/.test(slug)) return "a name cannot contain spaces or control characters";
  return "";
}

/** What `new` is about to DO, said before it does it.
 *
 *  `outcome` is not decoration: it drives the Base field (live only where core
 *  reads it) and the preview (which must not promise a path in a case that
 *  reuses an existing one, or creates nothing at all). `at` is the place core
 *  will actually land in, which for a reuse is NOT the derived slug.
 *  `blocking` marks a case core refuses outright — Create is disabled rather
 *  than letting the op fail into the error banner. */
type Verdict = {
  tone: "info" | "warn" | "error";
  text: string;
  /** create = a new directory · reuse/switch = an existing one · none = refused
   *  · unknown = the branch list has not landed yet, so do not claim either. */
  outcome: "create" | "reuse" | "switch" | "none" | "unknown";
  blocking?: boolean;
  usesBase?: boolean;
  /** The existing place this resolves to — its real path and tmux session. */
  at?: Place;
  openSlug?: string;
};

/** "New worktree" — the `+` on a project header.
 *
 *  This was a card pinned to the TOP of the nav, which is not where the project
 *  you clicked lives: with several projects on screen the only thing tying the
 *  form to one of them was a line of 11px text, and it shoved the whole tree
 *  down for as long as it was up. A dialog carries the project in its title,
 *  dismisses by clicking away, and — the actual point — has room for the thing
 *  the card could never fit: what this is going to do. `new` is DWIM (branch
 *  exists → check it out, remote-only → track it, unknown → create it off a
 *  base, already in another worktree → reuse that worktree), and none of that
 *  was visible in three bare inputs whose base placeholder said "default: main"
 *  on a repo whose default base is `master`.
 *
 *  Module scope (CLAUDE.md): it owns its fields, and App re-renders on the 3s
 *  poll — defined inside App() it would remount and drop focus per keystroke. */
function NewPlaceDialog({
  project, prefix, places, unborn, initial, initialBase, defaultProvider, defaultModels, choices, onPickProject,
  onCreate, onClose, onOpenPlace, onInitialCommit, onError,
}: {
  project: string;
  prefix: string;
  /** This project's places. The live snapshot is the only thing that knows which
   *  worktree already holds a branch and which slugs are taken — no Rust rule is
   *  reimplemented here, it is read. */
  places: Place[];
  unborn: boolean;
  /** A REJECTED create, handed back so a typo costs one edit and not a retype. */
  initial: { branch: string; name: string; base: string; provider: Harness; model?: string } | null;
  /** ctx-menu "New worktree from this branch…" — a base, nothing else. */
  initialBase: string;
  defaultProvider: Harness;
  defaultModels: Partial<Record<Harness, string>>;
  /** ⌘N with no current project: the projects to pick from, shown in the header.
   *  Picking one re-keys the dialog (the caller's `key` carries the project), so
   *  places/prefix/unborn and the branch list are all read afresh. */
  choices?: { root: string; name: string }[];
  onPickProject?: (root: string) => void;
  onCreate: (branch: string, name: string, base: string, provider: Harness, model: string) => void;
  onClose: () => void;
  onOpenPlace: (slug: string) => void;
  onInitialCommit: (repo: string) => Promise<void>;
  onError: (e: unknown) => void;
}) {
  const [branch, setBranch] = useState(initial?.branch ?? "");
  const [base, setBase] = useState(initial?.base || initialBase);
  const [name, setName] = useState(initial?.name ?? "");
  const [provider, setProvider] = useState<Harness>(initial?.provider ?? defaultProvider);
  const [available, setAvailable] = useState<Record<Harness, boolean> | null>(null);
  const models = useAgentModels(provider, onError);
  const piStatus = usePiStatus(project, provider === "pi");
  const kimiStatus = useKimiStatus(project, provider === "kimi");
  // "" until the user picks: the effective model is then the harness's default
  // (Settings), or pi's first ready one. A choice survives a harness flip only
  // if the user made it for THAT harness.
  const [modelPick, setModelPick] = useState<{ h: Harness; m: string } | null>(
    initial?.model !== undefined ? { h: initial.provider, m: initial.model } : null);
  const model = modelPick?.h === provider ? modelPick.m : defaultModel(models, defaultModels[provider], provider);
  // Until this flips, the folder name MIRRORS the branch. Emptying the field
  // hands it back — which is what the hint under it says.
  const [touched, setTouched] = useState(!!initial?.name);
  const [data, setData] = useState<BranchList | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    // Which agents the host has. The Claude and Codex answers come from
    // admin-only rows: a device paired without admin offers both, and the
    // host says so at launch if one is missing — never an error at open.
    const admin = grantHas("admin");
    Promise.all([
      admin ? invoke<McpStatus>("mcp_status", { repo: project }) : Promise.resolve(null),
      admin ? invoke<{ codex_bin: string | null }>("codex_mcp_status") : Promise.resolve(null),
      invoke<PiStatus>("pi_status", { repo: project }).catch(() => null),
      invoke<{ kimi_bin: string | null }>("kimi_status", { repo: project }).catch(() => null),
    ]).then(([claude, codex, pi, kimi]) => {
      if (!alive) return;
      const next: Record<Harness, boolean> = {
        claude: claude ? !!claude.claude_bin : true, codex: codex ? !!codex.codex_bin : true, pi: !!pi?.preflight.pi_path, kimi: !!kimi?.kimi_bin,
      };
      setAvailable(next);
      // A rejected create reopens with the user's exact choice, even if CLI
      // availability changed while the operation was running.
      const installed = HARNESSES.filter((h) => next[h]);
      if (!initial && installed.length === 1) setProvider(installed[0]);
    }).catch((e) => { if (alive) onError(e); });
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one read per open
  }, [project]);

  useEffect(() => {
    let alive = true;
    // "(main)" resolves to the main checkout (project.rs `place_dir`), which is
    // how a PROJECT-level branch list is asked for — there is no place yet.
    invoke<BranchList>("list_branches", { repo: project, slug: "(main)" })
      .then((d) => {
        if (!alive) return;
        setData(d);
        // Seed the base ONCE, and only into an empty field: the real default is
        // main → master → HEAD, which the old placeholder merely guessed at.
        setBase((b) => b || d.default_base);
      })
      .catch((e) => { if (alive) onError(e); });
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one read per open
  }, [project]);

  useEscape(() => { if (!busy) onClose(); });

  // core strips a leading origin/ before anything else (ops.rs `strip_origin`)
  const b = branch.trim().replace(/^origin\//, "");
  const mirrored = b.replace(/\//g, "-");
  const typed = touched ? name.trim() : "";
  // ⚠ Send a name ONLY when it differs from what core would derive anyway. WITH
  // a name core refuses a branch that already lives in another worktree; without
  // one it reuses that worktree. A mirrored name sent unconditionally would
  // silently turn the second case into the first (ops.rs:417-428).
  const sendName = typed && typed !== mirrored ? typed : "";
  const shownName = touched ? name : mirrored;
  const slug = (sendName || b).replace(/\//g, "-");
  const baseShown = base.trim() || data?.default_base || "";

  // ⚠ The ORDER below is core's order, and it is not the obvious one.
  // `cmd_new` reaches its holder logic only when the derived directory does NOT
  // exist (ops.rs:417) — so an existing worktree at this slug decides the
  // outcome BEFORE "who currently holds the branch" is even asked.
  //
  // `wt_for_branch` also looks only under `.worktrees/` (project.rs:468), so the
  // MAIN checkout sitting on the branch is not a holder. It is not harmless
  // either: core sails past its own pre-check and dies in `git worktree add`
  // ("already checked out"), which is why it gets a verdict of its own.
  const holder = places.find((p) => !p.is_main && p.branch === b);
  const mainHolder = places.find((p) => p.is_main && p.branch === b);
  const taken = places.find((p) => p.slug === slug);
  const known = !!data?.branches.includes(b);
  const problem = slugProblem(slug);

  const verdict: Verdict | null =
    !b ? null
    : problem ? { tone: "error", text: problem, blocking: true, outcome: "none" }
    // ── the slug's directory already exists: core never reaches holder logic ──
    : taken && !taken.registered
      ? {
          tone: "error", blocking: true, outcome: "none",
          text: `${slug} exists but is not a registered worktree — core refuses to touch it. Remove it or pick another folder name.`,
        }
    : taken && taken.branch === b
      ? { tone: "warn", outcome: "reuse", at: taken, openSlug: taken.slug,
          text: `${slug} already exists and is already on '${b}' — it will be reused as-is.` }
    : taken && holder
      ? {
          tone: "error", blocking: true, outcome: "none", openSlug: holder.slug,
          text: `${slug} already exists${taken.branch ? ` on '${taken.branch}'` : ""}, so it would be switched to '${b}' — but '${b}' is checked out in ${holder.slug}, and git refuses to check a branch out twice.`,
        }
    : taken
      // do_switch creates the branch off `base` when it does not exist yet
      // (ops.rs:320-333), so base is live here — the one case that used to be
      // greyed out under a hint saying base did not apply.
      ? { tone: "warn", outcome: "switch", at: taken, usesBase: true, openSlug: taken.slug,
          // A place with no branch is detached, not unknown — "on '?'" reads
          // like the app failed to look.
          text: taken.branch
            ? `${slug} already exists on '${taken.branch}' — it will be switched to '${b}'.`
            : `${slug} already exists with no branch checked out — it will be switched to '${b}'.` }
    // ── the directory does not exist: now the branch's current home matters ──
    : holder && sendName
      ? {
          tone: "error", blocking: true, outcome: "none", openSlug: holder.slug,
          text: `'${b}' is already checked out in ${holder.slug}, so it cannot also go in ${slug}. Clear the folder name to reuse ${holder.slug}.`,
        }
    : holder
      // core lands in the HOLDER's directory and session, not the derived slug
      ? { tone: "warn", outcome: "reuse", at: holder, openSlug: holder.slug,
          text: `${holder.slug} is already on '${b}' — creating here reuses that worktree.` }
    : mainHolder
      ? {
          tone: "error", blocking: true, outcome: "none", openSlug: mainHolder.slug,
          text: `the main checkout is on '${b}', and git cannot check one branch out twice. Switch main off it first, or pick another branch.`,
        }
    // ⚠ Only the last two lines depend on the branch LIST, and until it lands
    // `known` is false — which reads as "this branch is new" for a branch that
    // exists. The mock answers in a microtask so that window is invisible there;
    // the real read is a `git for-each-ref` fan-out. Say "still reading" instead
    // of asserting the wrong one of the two (CLAUDE.md's mock-timing rule).
    : data === null
      ? { tone: "info", outcome: "unknown", text: `reading this project's branches…` }
    : known
      ? { tone: "info", outcome: "create", text: `'${b}' already exists — it will be checked out here.` }
      : { tone: "info", outcome: "create", usesBase: true,
          text: `'${b}' will be created off ${baseShown || "the default base"}.` };

  // Base is consulted only where core actually reads it — which the verdict now
  // knows, because it is the same decision. An EMPTY branch counts as used:
  // nothing has been decided yet, and a field greyed out before you have typed
  // anything reads as broken, not as inert.
  const baseUsed = !b || !verdict || !!verdict.usesBase || verdict.outcome === "unknown";
  const modelMissing = NEEDS_MODEL[provider] && !model;
  const ready = !!b && !verdict?.blocking && !busy && !modelMissing && (!model || modelOk(model));
  const submit = () => { if (ready) onCreate(b, sendName, base.trim(), provider, model); };

  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal nw-modal" role="dialog" aria-label="New worktree" data-testid="new-place-dialog"
        onClick={(e) => e.stopPropagation()}
        // ⚠ Enter is taken at the DIALOG so it works from any field — but a
        // keydown on a focused BUTTON bubbles here too, and Enter on a button
        // already activates that button. Without this guard, tabbing to Cancel
        // and pressing Enter created the worktree on the way out.
        onKeyDown={(e) => {
          if (e.key !== "Enter") return;
          if ((e.target as HTMLElement).tagName === "BUTTON") return;
          submit();
        }}>
        <header className="sync-h">
          <b>New worktree</b>
          {choices && onPickProject ? (
            <select className="np-input nw-project" aria-label="project for the new worktree" data-testid="nw-project"
              value={project} onChange={(e) => onPickProject(e.target.value)}>
              {choices.map((c) => <option key={c.root} value={c.root}>{c.name}</option>)}
            </select>
          ) : (
            <span className="sync-hub">{basename(project)}</span>
          )}
        </header>

        {unborn ? (
          // `new` cannot work here at all — git will not branch off an unborn
          // HEAD — so the fields give way to the one act that unblocks them.
          <>
            <div className="sync-body nw-body">
              <div className="np-path" data-testid="nw-unborn">
                <code>{project}</code> has no commits yet. git can't create a worktree off an
                unborn HEAD — make the first commit, then create worktrees.
              </div>
            </div>
            <footer className="sync-foot">
              <button className="ctrl" onClick={onClose} disabled={busy}>Cancel</button>
              <button className="enter-btn" data-testid="nw-commit" disabled={busy}
                onClick={async () => { setBusy(true); await onInitialCommit(project); setBusy(false); }}>
                {busy ? "Committing…" : "Create initial commit"}
              </button>
            </footer>
          </>
        ) : (
          <>
            <div className="sync-body nw-body">
              <label className="np-field">
                <span className="np-label">Branch</span>
                <BranchCombo
                  value={branch}
                  data={data}
                  placeholder="feat/checkout"
                  inputClass="np-input"
                  ariaLabel="branch for the new worktree"
                  testid="nw-branch"
                  drop="down"
                  openOnFocus={false}
                  autoFocus
                  onChange={setBranch}
                  onOpen={() => {}}
                  onCommit={setBranch}
                />
              </label>
              {verdict && (
                <div className={"nw-verdict " + verdict.tone} data-testid="nw-verdict">
                  <span>{verdict.text}</span>
                  {verdict.openSlug && (
                    <button className="ctrl sm" data-testid="nw-open-holder"
                      onClick={() => onOpenPlace(verdict.openSlug!)}>Open {verdict.openSlug}</button>
                  )}
                </div>
              )}

              <label className="np-field">
                <span className="np-label">Base</span>
                <BranchCombo
                  value={base}
                  data={data}
                  placeholder={data?.default_base ?? "main"}
                  inputClass="np-input"
                  ariaLabel="base branch"
                  testid="nw-base"
                  drop="down"
                  openOnFocus={false}
                  allowCreate={false}
                  disabled={!baseUsed}
                  onChange={setBase}
                  onOpen={() => {}}
                  onCommit={setBase}
                />
                <span className="np-hint">
                  {baseUsed
                    ? "start point for the new branch — a branch, tag or commit"
                    : "only used when the branch has to be created"}
                </span>
              </label>

              <label className="np-field">
                <span className="np-label">Folder name</span>
                <input className="np-input" data-testid="nw-name" value={shownName} disabled={busy}
                  spellCheck={false} autoCapitalize="off" autoCorrect="off"
                  onChange={(e) => {
                    const v = e.currentTarget.value;
                    setName(v);
                    // Emptying it re-links the mirror; that is the way back.
                    setTouched(v !== "");
                  }} />
                <span className="np-hint">
                  {touched ? "clear this field to follow the branch again" : "follows the branch — edit to pin it"}
                </span>
              </label>

              {HARNESSES.filter((h) => available?.[h]).length > 1 && (
                <div className="np-field">
                  <span className="np-label">Start with</span>
                  <div className="seg" role="group" aria-label="Agent provider">
                    {HARNESSES.filter((h) => available?.[h]).map((choice) => (
                      <button key={choice} type="button" data-testid={`nw-provider-${choice}`}
                        className={provider === choice ? "on" : ""} aria-pressed={provider === choice}
                        onClick={() => setProvider(choice)}>{HARNESS_LABEL[choice]}</button>
                    ))}
                  </div>
                  <span className="np-hint">You can switch agents later; the current session closes first.</span>
                </div>
              )}

              <div className="np-field">
                <span className="np-label">Model</span>
                <ModelPicker harness={provider} value={model} options={models} testid="nw-model"
                  disabled={busy} onChange={(m) => setModelPick({ h: provider, m })} />
                <span className="np-hint">
                  {NEEDS_MODEL[provider]
                    ? "pi starts on the model named here — never on pi's own default"
                    : `leave on the CLI's default, or name one for this place's ${HARNESS_LABEL[provider]}`}
                </span>
                {provider === "pi" && <PiTrustNote status={piStatus} />}
                {provider === "kimi" && <KimiTrustNote status={kimiStatus} />}
              </div>

              {/* The preview follows the VERDICT, not the fields. Saying "will
                  create <derived slug>" under a verdict that says an existing
                  worktree gets reused names a directory and a tmux session that
                  will never exist — core lands in the holder's. */}
              <div className="np-path" data-testid="nw-preview">
                {verdict?.outcome === "none" ? (
                  <i>nothing will be created until the above is resolved</i>
                ) : verdict?.at ? (
                  <>
                    {verdict.outcome === "switch" ? "will switch" : "will use"}{" "}
                    <code>{verdict.at.path}</code>
                    <br />
                    tmux session <code>{verdict.at.tmux_session.name}</code>
                  </>
                ) : (
                  <>
                    {verdict?.outcome === "unknown" ? "target" : "will create"}{" "}
                    <code>{project}/.worktrees/{slug || "…"}</code>
                    <br />
                    tmux session <code>{`${prefix}-${slug || "…"}`.replace(/\./g, "-")}</code>
                  </>
                )}
              </div>
            </div>
            <footer className="sync-foot">
              <button className="ctrl" onClick={onClose} disabled={busy}>Cancel</button>
              <button className="enter-btn" data-testid="nw-create" disabled={!ready} onClick={submit}>Create</button>
            </footer>
          </>
        )}
      </div>
    </div>
  );
}

// tmux is missing: every place's session is unreachable, and nothing in the UI
// said so — it just looked like everything was dead. Module scope (not inside
// App) so the "checking…" state survives App's re-renders.
function TmuxBanner({ onRecheck }: { onRecheck: () => Promise<boolean> }) {
  const [busy, setBusy] = useState(false);
  const [stillMissing, setStillMissing] = useState(false);
  const recheck = async () => {
    setBusy(true);
    setStillMissing(false);
    const ok = await onRecheck();
    setBusy(false);
    // `ok` retires the whole banner from App — only the miss needs saying here.
    if (!ok) setStillMissing(true);
  };
  return (
    <div className="tmux-banner">
      <Icons.TriangleAlert size={14} />
      <span className="tmux-banner-txt">
        tmux is not installed — sessions need it. macOS: <code>brew install tmux</code>
      </span>
      {stillMissing && <span className="tmux-banner-miss">still not found</span>}
      <button className="tmux-banner-btn" disabled={busy} onClick={recheck}>
        {busy ? "Checking…" : "Re-check"}
      </button>
    </div>
  );
}

/** Place a floating panel beside its trigger and keep it on screen.
 *
 *  Extracted from UsageMeter the moment the status popover became its second
 *  caller: two copies of this would be two answers to "where does the panel
 *  go", and the half that is easy to leave out of the second copy is the one
 *  that matters — the panel-RESIZE observer. Clamping runs on open, on window
 *  resize AND on a resize of the panel itself, because a panel that grows after
 *  opening (a plan with a fourth bucket, an incident with a long update) keeps
 *  the `top` computed for its old height and pushes its last row off the bottom
 *  edge, unreachable (the CtxMenu lesson, same shape, same fix).
 *
 *  `side` is where the panel goes RELATIVE TO THE TRIGGER, not which edge of
 *  the window it ends up near — "right" and "left" are the two ways a rail tile
 *  can open beside itself, and which one the rail wants flips with
 *  `places_side`. Opening a mirrored rail's panel to the "right" would not just
 *  look wrong: the clamp below would shove it back over the rail it came from,
 *  because there is no window left on that side, so it would land ON the rail. */
function usePopPos(shown: boolean, side: "up" | "right" | "left") {
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const trigRef = useRef<HTMLButtonElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);

  useLayoutEffect(() => {
    if (!shown) { setPos(null); return; }
    const place = () => {
      const t = trigRef.current, p = popRef.current;
      if (!t || !p) return;
      const tr = t.getBoundingClientRect();
      // offsetWidth/Height, not getBoundingClientRect: the rect is the PAINTED
      // box and would be read through any transform the panel is wearing.
      const pw = p.offsetWidth, ph = p.offsetHeight;
      const m = 8;
      const left = side === "right" ? tr.right + m : side === "left" ? tr.left - pw - m : tr.left;
      // Both beside-sides align with the trigger's top; only "up" stacks above.
      const top = side === "up" ? tr.top - ph - m : tr.top;
      setPos({
        left: Math.max(m, Math.min(left, window.innerWidth - pw - m)),
        top: Math.max(m, Math.min(top, window.innerHeight - ph - m)),
      });
    };
    place();
    const ro = new ResizeObserver(place);
    if (popRef.current) ro.observe(popRef.current);
    window.addEventListener("resize", place);
    return () => { ro.disconnect(); window.removeEventListener("resize", place); };
  }, [shown, side]);

  // Off-screen until the first measurement lands, so the panel is never painted
  // at 0,0 for a frame on its way to where it belongs.
  const style = pos ? { left: pos.left, top: pos.top } : { left: -9999, top: -9999 };
  return { trigRef, popRef, style };
}

// ── Account plan usage ────────────────────────────────────────────────────
// Account scope: place changes never select a different meter. Each provider
// owns its request lifecycle; expected failures stay visible in its own slot.
const USAGE_POLL_MS = 180_000;
/// Afterglow re-tier cadence. Boundaries then land within ±60s of true, which is
/// invisible at 15m/2h/12h — and it is a pure recompute, no I/O.
const DECAY_TICK_MS = 60_000;
/// How long a place must stay selected, in a visible window, before its unread
/// finish counts as SEEN. Arrowing down the nav passes through every row in far
/// less than this; landing on one and reading it does not. Without the dwell,
/// walking past an unread place would silently spend its signal.
const SEEN_DWELL_MS = 1000;
// The countdown ticks off the LOCAL clock, not off a poll: `resets_at` is
// absolute, so a 15s tick keeps the minute display honest without touching the
// rate-limited endpoint (polling harder to animate a clock would be absurd).
const USAGE_TICK_MS = 15_000;

/** Seconds-until-reset → two units, biggest first: "2d 5h", "3h 02m", "42m",
 *  "<1m". Empty once the window has rolled over — a window whose reset is in the
 *  past (the statusline snapshot is often that stale) shows no countdown rather
 *  than a negative one. Minutes are zero-padded so the column can't jitter. */
function fmtEta(secs: number): string {
  if (secs <= 0) return "";
  if (secs < 60) return "<1m";
  const mins = Math.floor(secs / 60);
  if (mins < 60) return `${mins}m`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return `${hours}h ${String(mins % 60).padStart(2, "0")}m`;
  const days = Math.floor(hours / 24);
  // "3d 0h" reads as noise — at day scale the zero hour carries nothing
  return hours % 24 === 0 ? `${days}d` : `${days}d ${hours % 24}h`;
}

/** Is anyone actually looking at this window?
 *
 * `document.visibilityState` — WebKit drives it off
 * `NSWindowDidChangeOcclusionState`, so it catches minimize, ⌘H, a Space switch
 * and FULL occlusion. It deliberately does NOT catch plain focus loss: a visible
 * but unfocused window is a dashboard someone is still reading, and freezing it
 * would be a bug, not a saving.
 *
 * This hook tracks visibility ONLY. Cursor blink is the one thing that follows
 * window FOCUS, and it lives in TerminalPane with its own listeners — keeping a
 * focus boolean here too would re-render the whole App tree on every ⌘-Tab to
 * store something nobody reads, which is the exact cost this file is trying to
 * remove.
 *
 * Every transition is logged, because whether WKWebView really fires
 * `visibilitychange` for occlusion is the one thing in this whole effort that
 * the test suite cannot answer — read app.log (Settings → Logs) to confirm on a
 * real build before trusting the gate.
 */
function useWindowAwake(onVisibility: (visible: boolean) => void = () => {}) {
  const [pageVisible, setPageVisible] = useState(() => document.visibilityState !== "hidden");
  useEffect(() => {
    const onVis = () => {
      const v = document.visibilityState !== "hidden";
      setPageVisible(v);
      onVisibility(v);
      invoke("log_event", { level: "info", msg: `window ${v ? "visible" : "hidden"}` }).catch(() => {});
    };
    document.addEventListener("visibilitychange", onVis);
    return () => document.removeEventListener("visibilitychange", onVis);
  }, []);
  return { pageVisible };
}

/** How long the pointer must rest on the meter before the detail opens. Short
 *  enough to feel like a tooltip, long enough that crossing the strip on the way
 *  somewhere else does not flash a panel. */
const USAGE_HOVER_MS = 140;

/** Where each harness's plan usage comes from. A harness with none (pi: a
 *  local model has no plan, §6) has no entry and is never polled. */
const USAGE_READ: Partial<Record<Harness, () => Promise<PlanUsage>>> = {
  claude: () => invoke<ClaudeUsage>("claude_usage").then(adaptClaude),
  codex: () => invoke<CodexUsage>("codex_usage").then(adaptCodex),
  kimi: () => invoke<KimiUsage>("kimi_usage").then(adaptKimi),
};

/** Provider reads settle independently. Hidden windows do not fetch, and late
 * replies cannot overwrite a newer request or repopulate a disabled provider. */
function useProviderUsage(provider: Harness, enabled: boolean, pageVisible: boolean, onError: (e: unknown) => void) {
  const [info, setInfo] = useState<PlanUsage>(() => checking(provider));
  useEffect(() => {
    setInfo(checking(provider));
  }, [provider, enabled]);
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    let generation = 0;
    const pull = () => {
      if (document.visibilityState === "hidden") return;
      const request = ++generation;
      const read = USAGE_READ[provider];
      if (!read) return;
      const result = read();
      result.then(value => { if (alive && request === generation) setInfo(value); })
        .catch(error => {
          if (!alive || request !== generation) return;
          setInfo({ ...checking(provider), state: "unavailable" });
          onError(error);
        });
    };
    if (pageVisible) pull();
    const timer = pageVisible ? setInterval(pull, USAGE_POLL_MS) : null;
    window.addEventListener("focus", pull);
    return () => { alive = false; if (timer) clearInterval(timer); window.removeEventListener("focus", pull); };
  }, [provider, enabled, pageVisible, onError]);
  return info;
}

function useUsage(enabled: boolean, claude: boolean, codex: boolean, kimi: boolean, pageVisible: boolean, onError: (e: unknown) => void) {
  const c = useProviderUsage("claude", enabled && claude, pageVisible, onError);
  const x = useProviderUsage("codex", enabled && codex, pageVisible, onError);
  const k = useProviderUsage("kimi", enabled && kimi, pageVisible, onError);
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    if (!enabled || (!claude && !codex && !kimi) || !pageVisible) return;
    const tick = () => setNowSec(Math.floor(Date.now() / 1000));
    tick();
    const timer = setInterval(tick, USAGE_TICK_MS);
    window.addEventListener("focus", tick);
    return () => { clearInterval(timer); window.removeEventListener("focus", tick); };
  }, [enabled, claude, codex, kimi, pageVisible]);
  // A reading is stamped when its reader FINISHES, after the focus tick above;
  // re-reading the clock as it lands keeps `fetched_at` from sitting in the
  // future, so `FUTURE_SLACK_SECS` only has real skew left to cover.
  useEffect(() => setNowSec(Math.floor(Date.now() / 1000)), [c, x, k]);
  const info = enabled ? [...(claude ? [c] : []), ...(codex ? [x] : []), ...(kimi ? [k] : [])].map(i => viewUsage(i, nowSec)) : [];
  return { info: info.length ? info : null, nowSec };
}

function UsageRows({ info, nowSec }: { info: PlanUsage; nowSec: number }) {
  return <div className="usage">
    {info.limits.map((l, index) => {
      const past = expired(info, l, nowSec);
      const pct = Math.round(l.percent);
      const eta = l.resets_at ? fmtEta(l.resets_at - nowSec) : "";
      const bucketHeading = info.provider === "codex" && l.bucket !== "codex" && info.limits[index - 1]?.bucket !== l.bucket;
      return <Fragment key={l.id}>
        {bucketHeading && <div className="usage-bucket" title={l.bucketLabel}>{l.bucketLabel}</div>}
        <div className={"usage-row" + (l.severity === "warning" ? " warn" : l.severity === "over" ? " over" : "")}
          title={`${l.bucketLabel} ${l.label}${past ? " — awaiting update" : ` — ${pct}% used`}${l.resets_at ? `, resets ${new Date(l.resets_at * 1000).toLocaleString()}` : ""}`}>
          <span className="usage-label">{l.label}</span>
          {past ? <span className="usage-awaiting">Awaiting update</span> : <>
            <span className="usage-bar"><i style={{ width: `${Math.max(0, Math.min(100, l.percent))}%` }} /></span>
            <span className="usage-pct">{pct}%</span>
            <span className="usage-eta">{l.resets_at === null ? "Reset unknown" : eta ? `in ${eta}` : ""}</span>
          </>}
        </div>
      </Fragment>;
    })}
  </div>;
}

/** The harness logo before a provider's name in the usage strip and panel —
 *  the nav row's marks and sizes (`.g-agent-*`), not `AgentMark`, whose label
 *  says a session is live. Decorative: the trigger's aria-label names it. */
function UsageMark({ provider }: { provider: Harness }) {
  const Mark = HARNESS_MARK[provider];
  return <span className={"g-agent g-agent-" + provider} aria-hidden="true"><Mark /></span>;
}

/** The rail tile's tint: the worst severity across every window the strip
 *  would show, so the 32px tile still says "near a limit" without a number. */
function tileSeverity(info: PlanUsage[], nowSec: number): string {
  const all = info.flatMap(i => stripLimits(i, nowSec).map(l => l.severity));
  return all.includes("over") ? "over" : all.includes("warning") ? "warning" : "normal";
}

function UsageMeter({ info, nowSec, shape, side, status, onError }: {
  info: PlanUsage[]; nowSec: number; shape: "line" | "tile"; side: "up" | "right" | "left";
  status?: ClaudeStatusInfo | null; onError?: (e: unknown) => void;
}) {
  const [hovering, setHovering] = useState(false);
  const [pinned, setPinned] = useState(false);
  const armed = useRef<number | null>(null);
  const shown = hovering || pinned;
  const { trigRef, popRef, style: popStyle } = usePopPos(shown, side);
  const close = () => { setPinned(false); setHovering(false); };
  useEscape(close, pinned);
  useEffect(() => () => { if (armed.current) window.clearTimeout(armed.current); }, []);
  useEffect(() => {
    if (!pinned) return;
    const onDown = (e: PointerEvent) => {
      if (trigRef.current?.contains(e.target as Node) || popRef.current?.contains(e.target as Node)) return;
      setPinned(false); setHovering(false);
    };
    window.addEventListener("pointerdown", onDown, true);
    return () => window.removeEventListener("pointerdown", onDown, true);
  }, [pinned]);
  const compact = compactUsage(info);
  const names = compact.map(i => HARNESS_LABEL[i.provider]).join(" and ") || "Account";
  const label = compact.map(i => {
    const l = summaryLimit(i, nowSec);
    const bucket = l && l.bucketLabel !== HARNESS_LABEL[i.provider] ? `${l.bucketLabel} ` : "";
    return `${HARNESS_LABEL[i.provider]} ${l ? `${bucket}${l.label} ${Math.round(l.percent)}% used${i.state === "stale" ? ", stale" : ""}` : stateLabel(i)}`;
  }).join("; ") || "Usage details";
  return <>
    <button ref={trigRef} type="button" data-testid="usage-meter" data-track="plan_usage"
      className={"usage-trig " + shape + (pinned ? " pinned" : "")} aria-label={`${names} plan usage: ${label}`}
      aria-expanded={shown} title={`${label} · click to keep open`}
      onPointerEnter={() => { if (armed.current) clearTimeout(armed.current); armed.current = window.setTimeout(() => setHovering(true), USAGE_HOVER_MS); }}
      onPointerLeave={() => { if (armed.current) clearTimeout(armed.current); setHovering(false); }}
      onFocus={() => setHovering(true)} onBlur={() => setHovering(false)} onClick={() => setPinned(v => !v)}>
      <span className={"usage-shape " + shape}>
        {shape === "tile" ? <span className={"usage-tile-icon " + tileSeverity(compact, nowSec)}><Icons.ChartColumn size={16} /></span> : <>
          <span className={"usage-minimal" + (!compact.length ? " only" : "")} aria-hidden="true">Usage ▾</span>
          {compact.map(i => {
            const limits = stripLimits(i, nowSec);
            const summary = summaryLimit({ ...i, limits }, nowSec);
            const worst = summary ?? limits.reduce<typeof limits[number] | undefined>((a, b) => !a || b.percent > a.percent ? b : a, undefined);
            return <span key={i.provider} className={"usage-provider-summary" + (i.state === "stale" ? " stale" : "")}>
              <span className="usage-provider-name"><UsageMark provider={i.provider} /><span className="usage-provider-text">{HARNESS_LABEL[i.provider]}</span></span>
              {limits.map(l => <span key={l.id} className={"usage-window" + (l === worst ? " worst" : "")}>
                <span className="usage-window-label">{l.bucket !== i.provider ? `${l.bucketLabel} ` : ""}{l.label}</span>
                <span className={"usage-bar " + l.severity}><i style={{ width: `${Math.max(0, Math.min(100, l.percent))}%` }} /></span>
                <span className="usage-pct">{Math.round(l.percent)}%</span>
              </span>)}
              {(!limits.length || i.state === "stale") && <span className="usage-state">{stateLabel(i)}</span>}
            </span>;
          })}
        </>}
      </span>
      {status && <span className="usage-badge" aria-hidden="true" />}
    </button>
    {shown && <div ref={popRef} className={"usage-pop" + (pinned ? " pinned" : "")} style={popStyle}
      aria-label="Plan usage" role="region" tabIndex={pinned ? 0 : undefined}>
      {status && <div className={"status-band" + (status.severity === "down" ? " down" : "")}>
        <div className="status-band-head"><span className="status-chip-dot" />Claude service status: {statusLabel(status)}</div>
        <StatusDetail info={status} onError={onError ?? (() => {})} />
      </div>}
      <div className="usage-pop-head"><span>Plan usage</span><span>Account limits · used %</span></div>
      {info.map(i => i.provider === "codex" && i.state === "missing_cli"
        ? <p key={i.provider} className="usage-message" data-provider="codex">Codex CLI was not found.</p>
        : <section className={"usage-provider-detail" + (i.state === "stale" ? " stale" : "")} key={i.provider} data-provider={i.provider}>
        <div className="usage-provider-head"><strong><UsageMark provider={i.provider} />{HARNESS_LABEL[i.provider]}</strong>
          <span>{i.state === "stale" ? "Stale" : i.state === "ready" ? "Updated" : stateLabel(i)}
            {i.fetched_at !== null && <time title={new Date(i.fetched_at * 1000).toLocaleString()}> · {Math.max(0, Math.floor((nowSec - i.fetched_at) / 60))} min ago</time>}
          </span>
        </div>
        {detailMessage(i) && <p className="usage-message">{detailMessage(i)}</p>}
        <UsageRows info={i} nowSec={nowSec} />
      </section>)}
    </div>}
  </>;
}

// ── Claude service status (status.claude.com) ───────────────────────────────
// Backend `claude_status` (lib.rs) answers a severity computed from the two
// components this app actually depends on — Claude Code and the API — and never
// from the status page's own six-component verdict. `useClaudeStatus` returns
// null unless one of those two is unwell, so every host below is written as
// "render nothing when there is nothing to say": on a normal day this feature
// does not exist on screen, which is the whole brief.
//
// WHERE it lands follows `usage_place`, because that setting already answers
// "where does Claude's chrome live in this window":
//
//   strip / footer → the chip, inline with the usage bars
//   rail           → a corner dot on the 32px tile (no room for a chip), with
//                    the detail in the popover the tile ALREADY opens: "the API
//                    is degraded" and "your weekly is at 38%" are two answers to
//                    the same question, and they belong on one surface
//   off            → nothing. The user turned Claude's chrome off; an outage is
//                    not a licence to turn it back on.
//
// The strip is the fallback host when the named one is not on screen — rail
// mode with no usage data has no tile to badge, and a chip with nowhere to live
// would just be silence.
//
// The one live collision to know about: the tile's chart bars carry plan
// usage (`.usage-tile-icon`), so at 92% weekly the tile is ALREADY amber. That
// is why `.usage-badge` is only ever `--danger` red, and why the bars stop at
// amber even for an over-limit window: on the tile, red means the service and
// nothing else. Degraded vs. down, and near vs. over, are distinctions the
// popover makes in words; two colours 4px apart meaning unrelated things are
// not a distinction anyone can read.

type StatusComponent = { name: string; status: string };
type StatusIncident = {
  name: string;
  status: string;
  body: string | null;
  updated_at: number | null;
  url: string | null;
};
export type ClaudeStatusInfo = {
  source: string;   // live | unavailable
  fetched_at: number;
  severity: string; // none | degraded | down
  components: StatusComponent[];
  total: number;
  incident: StatusIncident | null;
  page_url: string;
};

// 300s. Longer than the usage meter's 180s on purpose: an incident is minutes
// old before it is posted, so a tighter poll buys nothing and this is a request
// nobody asked for. The backend caps real fetches at one per 240s regardless.
const STATUS_POLL_MS = 300_000;

/** "Claude API (api.anthropic.com)" → "Claude API". The parenthetical is the
 *  hostname, which is the page's disambiguation for a reader who has six
 *  components in front of them; here there are two. */
function shortName(n: string): string {
  const i = n.indexOf(" (");
  return i < 0 ? n : n.slice(0, i);
}

/** Worst first, so the chip names the component that is most broken. */
function statusRank(s: string): number {
  return s === "operational" ? 0 : s === "major_outage" ? 2 : 1;
}

/** The chip's text: the unwell component, or "Claude" when every watched one
 *  is — naming one of two outages would be a half-truth in the four words the
 *  chip gets. */
function statusLabel(info: ClaudeStatusInfo): string {
  const bad = info.components
    .filter((c) => c.status !== "operational")
    .sort((a, b) => statusRank(b.status) - statusRank(a.status));
  const who = bad.length === 0 ? "Claude"
    : bad.length === info.components.length ? "Claude"
      : shortName(bad[0].name);
  return `${who} · ${info.severity === "down" ? "down" : "degraded"}`;
}

function useClaudeStatus(enabled: boolean, pageVisible: boolean, onError: (e: unknown) => void) {
  const [info, setInfo] = useState<ClaudeStatusInfo | null>(null);

  useEffect(() => {
    if (!enabled) { setInfo(null); return; }
    let alive = true;
    const pull = () => {
      invoke<ClaudeStatusInfo>("claude_status")
        .then((s) => { if (alive) setInfo(s); })
        .catch((e) => { if (alive) onError(e); });
    };
    // Hidden → no pull and no interval, same as the usage poll: this effect
    // re-runs on the hidden edge, and fetching there spends a request on the
    // transition into going quiet.
    if (pageVisible) pull();
    const id = pageVisible ? setInterval(pull, STATUS_POLL_MS) : null;
    // Coming back to the window is exactly when "why is Claude not answering"
    // gets asked, and the backend's TTL makes the extra pull free.
    window.addEventListener("focus", pull);
    return () => {
      alive = false;
      if (id) clearInterval(id);
      window.removeEventListener("focus", pull);
    };
  }, [enabled, onError, pageVisible]);

  // THE gate, for every host: nothing renders unless a watched component is
  // actually unwell. An `unavailable` answer (no network, page moved, shape
  // changed) is silence, not a badge that says we cannot tell.
  return info && info.source === "live" && info.severity !== "none" ? info : null;
}

/** The reading: which components, what the incident says, and the way out to
 *  the page itself. One rendering, two hosts — the chip's popover and the rail
 *  tile's — for the same reason StatusSheet has one body: two copies would
 *  drift the moment one of them grew a row. */
function StatusDetail({ info, onError }: { info: ClaudeStatusInfo; onError: (e: unknown) => void }) {
  const inc = info.incident;
  return (
    <div className="status-detail">
      {info.components.map((c) => {
        const tone = c.status === "operational" ? "ok" : c.status === "major_outage" ? "down" : "deg";
        return (
          <div className={"status-row " + tone} key={c.name}>
            <span className="status-row-dot" />
            <span className="status-row-name">{shortName(c.name)}</span>
            {/* Statuspage's own word, underscores opened up: "degraded
                performance" is what the page says, and a user comparing the two
                should not have to translate ours back into theirs. */}
            <span className="status-row-state">{c.status.replace(/_/g, " ")}</span>
          </div>
        );
      })}
      {inc && (
        <div className="status-inc">
          <div className="status-inc-name">{inc.name}</div>
          {inc.body && <div className="status-inc-body">{inc.body}</div>}
          <div className="status-inc-when">
            {inc.status}
            {inc.updated_at ? ` · updated ${ago(inc.updated_at)} ago` : ""}
          </div>
        </div>
      )}
      <div className="status-foot">
        {/* The incident's own shortlink when there is one — it lands on the
            update you are reading rather than on the page's front door. */}
        <button className="status-link" onClick={() => openUrl(inc?.url ?? info.page_url).catch(onError)}>
          status.claude.com <Icons.ExternalLink size={11} />
        </button>
        <span className="status-scope">watching {info.components.length} of {info.total}</span>
      </div>
    </div>
  );
}

/** The chip: the whole indicator for the strip and footer hosts. Click, not
 *  hover — the panel carries a link, so it has to accept the pointer, and a
 *  hover panel you can move into is a hover panel that never closes. */
function StatusChip({ info, side, onError }: {
  info: ClaudeStatusInfo;
  side: "up" | "right";
  onError: (e: unknown) => void;
}) {
  const [open, setOpen] = useState(false);
  const { trigRef, popRef, style } = usePopPos(open, side);
  // CLAUDE.md: every popover goes through useEscape. A `window` keydown
  // listener of its own would never hear the key while the terminal has focus.
  useEscape(() => setOpen(false), open);

  useEffect(() => {
    if (!open) return;
    const off = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!trigRef.current?.contains(t) && !popRef.current?.contains(t)) setOpen(false);
    };
    // Capture, so a click that lands on something which stops propagation
    // still closes this.
    window.addEventListener("pointerdown", off, true);
    return () => window.removeEventListener("pointerdown", off, true);
  }, [open, trigRef, popRef]);

  return (
    <>
      <button
        ref={trigRef}
        type="button"
        className={"status-chip" + (info.severity === "down" ? " down" : "")}
        data-testid="claude-status-chip"
        aria-expanded={open}
        title={`Claude service status — ${statusLabel(info)} · click for detail`}
        onClick={() => setOpen((v) => !v)}
      >
        {/* The flex container is this SPAN, never the button. WebKit
            shrink-wraps a `<button>` that is itself a flex container without
            counting every child, and the usage meter lost its labels to
            exactly that — in the real app only, after the harness passed.
            `.usage-trig` / `.usage-shape` is the shape that survived it. */}
        <span className="status-chip-inner">
          <span className="status-chip-dot" />
          {statusLabel(info)}
        </span>
      </button>
      {open && (
        <div ref={popRef} className="status-pop" style={style}>
          <StatusDetail info={info} onError={onError} />
        </div>
      )}
    </>
  );
}

// ── sync (courier sync of a project through a mounted hub) ──────────────────
// Backend: lib.rs `sync_status` / `sync_preview` / `sync_apply` over
// worktrees_core::sync. A preview you answer, a live bar while it runs, and a
// result you can read. The bar is rsync's own `--info=progress2,name1` relayed
// over a Channel (the `term_open` mechanism): an 8.5G first push is minutes
// long, and a button frozen on "Pushing…" for four of them reads as a hang.

type SyncStatusView = {
  scope: string;
  name: string | null;
  local_root: string | null;
  hub: string | null;
  hub_error: string | null;
  branch: string | null;
  dirty: number | null;
  pushed_at: number | null;
  pushed_host: string | null;
  /** Non-null ⇒ this checkout arrived on a hub. Every sync item is disabled and
   *  this message is the reason. */
  hub_copy: string | null;
};
type SyncDir = "push" | "pull";
/** An import in flight: the project being adopted and where it will land. Held
 *  by App (not derived from the preview) so the modal can name the destination
 *  from the first frame — before the preview returns, and even if it fails. */
type Adopt = { name: string; dest: string };
type SyncPreview = {
  name: string;
  direction: SyncDir;
  hub: string;
  src: string;
  dst: string;
  plan: { sends: number; deletes: number; delete_paths: string[] };
  skipped: [string, number][];
  /** rsync 3.x. Doubles as "this transfer can report progress": the openrsync
   *  fallback has neither the hiding report nor `--info=progress2`, so the bar
   *  stays indeterminate there rather than pretending to know. */
  skipped_available: boolean;
  live_sessions: string[];
  with_sessions: boolean;
  /** The user's registered rebuild for this project, or null. Only a pull can
   *  run it, and only if asked. */
  install_cmd: string | null;
  /** This machine has no tree for the project yet — `dst` is about to become
   *  one. Set only for an import (adoption). */
  adopting: boolean;
  warnings: string[];
};
/** One sample from the Channel while an apply runs (core's `SyncProgress`). */
type SyncProgressEvt = { percent: number | null; rate: string | null; current: string | null };
/** `sync_batch_preview`: one row per job, a preview or the reason there is none. */
type BatchRow = { index: number; hub: string; preview: SyncPreview | null; error: string | null };
/** What `sync_batch_apply`'s Channel carries (api's `BatchEvent`). */
type BatchEvt = { index: number; state: "running" | "done" | "failed"; progress?: SyncProgressEvt; result?: CmdResult };
/** "3d ago" / "just now". */
const agoText = (epoch: number) => { const a = ago(epoch); return a === "now" ? "just now" : `${a} ago`; };

/** Middle-truncate a path: the head says which project, the tail says which
 *  file, and the modal's width must not move when either grows. */
function midTrunc(s: string, max = 52): string {
  if (s.length <= max) return s;
  const head = Math.ceil((max - 1) / 2);
  return `${s.slice(0, head)}…${s.slice(-(max - 1 - head))}`;
}

/** The apply's live state. Determinate as soon as rsync has reported a
 *  percentage AND this rsync can report one at all; indeterminate before the
 *  first event and for the whole run on openrsync — an empty bar that never
 *  moves is a worse lie than an honest "working". */
function SyncBar({ progress, determinate, verb }: {
  progress: SyncProgressEvt | null;
  determinate: boolean;
  verb: string;
}) {
  const pct = determinate && progress?.percent != null
    ? Math.max(0, Math.min(100, Math.round(progress.percent)))
    : null;
  return (
    <div className="sync-prog" data-testid="sync-prog">
      {pct === null ? (
        <>
          <div className="sync-bar indet" data-testid="sync-bar-indet"><div className="sync-bar-fill" /></div>
          <div className="sync-prog-line"><span>{verb}ing…</span></div>
        </>
      ) : (
        <>
          <div className="sync-bar" data-testid="sync-bar">
            <div className="sync-bar-fill" data-testid="sync-bar-fill" data-pct={pct} style={{ width: `${pct}%` }} />
          </div>
          <div className="sync-prog-line">
            <span data-testid="sync-pct" data-pct={pct}>{pct}%</span>
            {progress?.rate && <span className="sync-rate" data-testid="sync-rate">{progress.rate}</span>}
          </div>
        </>
      )}
      {progress?.current && (
        <div className="sync-file" data-testid="sync-file" title={progress.current}>{midTrunc(progress.current)}</div>
      )}
    </div>
  );
}

/** The two sync actions, shared VERBATIM by the ⇄ popover and the project
 *  context menu — one definition, so the two surfaces cannot come to disagree
 *  about what the hub is or when the actions are unusable. */
function SyncMenuItems({ status, root, onOpen }: {
  status: SyncStatusView | undefined;
  root: string;
  onOpen: (root: string, dir: SyncDir) => void;
}) {
  // The hub's basename is the name the user knows the drive by. While the status
  // is still in flight the items say "hub" and stay LIVE: the preview is where a
  // missing hub would be reported anyway, and a menu that greys itself out for a
  // moment reads as broken.
  const hub = status?.hub ? basename(status.hub) : "hub";
  const why = status?.hub_copy ?? status?.hub_error ?? "";
  const off = !!status && (!!status.hub_copy || !status.hub);
  return (
    <>
      <button className="pop-item" disabled={off} title={why} data-testid="sync-push"
        onClick={() => onOpen(root, "push")}>Push to {hub}…</button>
      <button className="pop-item" disabled={off} title={why} data-testid="sync-pull"
        onClick={() => onOpen(root, "pull")}>Pull from {hub}…</button>
    </>
  );
}

/** The ⇄ popover: where this project syncs, the two actions, and when it last
 *  went anywhere. The last-push line is the question the drive itself cannot
 *  answer — "did I already push this from the other Mac?" */
function SyncPopover({ status, root, onOpen, onHubs }: {
  status: SyncStatusView | undefined;
  root: string;
  onOpen: (root: string, dir: SyncDir) => void;
  /** The hub dashboard: every hub, and another one to sync with. */
  onHubs: () => void;
}) {
  const head = status?.hub_copy ? "hub copy" : status?.hub ? basename(status.hub) : status ? "no hub" : "sync";
  const why = status?.hub_copy ?? status?.hub_error ?? "";
  const when = status?.pushed_at ? ago(status.pushed_at) : "";
  return (
    <>
      <div className="pop-hint">{head}</div>
      {why && <div className="pop-note warn" data-testid="sync-pop-why">{why}</div>}
      <SyncMenuItems status={status} root={root} onOpen={onOpen} />
      <div className="pop-note" data-testid="sync-pop-last">
        {status?.pushed_at
          ? `last push: ${when === "now" ? "just now" : `${when} ago`} from ${status.pushed_host || "?"}`
          : "never pushed"}
      </div>
      <button className="pop-item" data-testid="sync-all-hubs" onClick={onHubs}>All hubs…</button>
    </>
  );
}

/** "Remove worktree" — the one confirmation for the one destructive command.
 *
 *  Replaces the armed two-button pair that both the nav's right-click menu and
 *  the topbar ⋯ used to render inline. Two reasons it is a dialog now: an armed
 *  pair inside a menu can be pushed off the bottom of the window by its own
 *  growth (the bug this fixes — see CtxMenu's clamp), and "remove" deserves to
 *  say what it is about to destroy rather than being one twitchy click from a
 *  menu item.
 *
 *  What it says comes from the `Place` the caller already holds — no extra git
 *  fan-out. Both modifiers are CHECKBOXES rather than extra danger buttons: one
 *  act, two flags.
 *
 *  Every line here is pinned to what `ops.rs::remove_one` ACTUALLY does, which
 *  is both narrower and wider than "remove destroys everything":
 *
 *  - **dirty** (ops.rs:1014) — core REFUSES a dirty tree unless `--force`. So
 *    uncommitted changes are not "lost" by a plain remove; the remove does not
 *    happen. Saying "will be lost" there would be crying wolf, and it would also
 *    hide the only thing the user needs to know: they have to tick force.
 *  - **`force` is OVERLOADED, and this is the trap** (ops.rs:1055:
 *    `let flag = if force { "-D" } else { "-d" }`). One flag means both "remove
 *    a dirty tree" AND "force-delete the branch". So force+branch together run
 *    `git branch -D` and WILL strand unmerged commits. The old inline arm was
 *    immune only because it hardcoded `force: false`; adding a force checkbox
 *    is what put this in reach, so the branch label and the commits note both
 *    change wording under `force` instead of promising `-d` semantics.
 *  - **ahead** (project.rs:359-373) — divergence from the repo's BASE ref, NOT
 *    `@{u}`. A fully-pushed unmerged branch still counts, so "not pushed to
 *    origin" would be false; it says "not in the base branch".
 *  - **no branch** (detached) — nothing holds those commits once the tree goes,
 *    so the reassurance flips to a warning. `ops.rs:999` clears the branch for a
 *    detached tree, and `del_branch` then no-ops (ops.rs:1054 needs a name).
 *  - **live tmux session** (ops.rs:1040) — genuinely killed. That one is a ⚠.
 *
 *  Module scope (CLAUDE.md): App re-renders on every 3s refresh tick, and a
 *  component defined inside it would remount — resetting the checkboxes
 *  mid-read, including a `force` the user had just ticked. */
function RemoveDialog({ place, busy, error, onConfirm, onClose }: {
  place: Place;
  busy: boolean;
  /** The backend's refusal, verbatim. Stays on screen with the dialog open. */
  error: string;
  onConfirm: (opts: { delBranch: boolean; force: boolean }) => void;
  onClose: () => void;
}) {
  const [delBranch, setDelBranch] = useState(false);
  const [force, setForce] = useState(false);
  useEscape(() => { if (!busy) onClose(); });
  // The force checkbox only RENDERS while the place is dirty, but `force` is
  // this component's state and the component stays mounted across refresh ticks
  // — so a tree that gets committed underneath an open dialog would hide the
  // checkbox while keeping the flag set, unturnoffable, and (with the branch box
  // also ticked) silently upgrade `git branch -d` to `-D`. Clearing it with the
  // control that expresses it keeps the two in step. If the tree goes dirty
  // again the box comes back UNCHECKED, which is the honest default for files
  // it was never ticked for.
  useEffect(() => { if (!place.dirty) setForce(false); }, [place.dirty]);
  const dirtyN = place.dirty ? (place.dirty_files ?? 0) : 0;
  const files = dirtyN > 0 ? `${dirtyN} uncommitted ${dirtyN === 1 ? "file" : "files"}` : "uncommitted changes";
  const ahead = place.ahead ?? 0;
  // force+branch is `git branch -D` (ops.rs:1055) — the one combination that can
  // destroy commits. It changes what the branch checkbox and the commits note
  // are allowed to claim, so it is named once here rather than re-derived.
  const forceDeletesBranch = force && delBranch && !!place.branch;
  // `place.dirty` is this refresh tick's answer, up to 3s old — so it decides
  // what to SAY, never whether the button works. The backend is the authority
  // on a refusal, and disabling here would block a tree the user just committed.
  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal rm-modal" role="dialog" aria-label={`Remove worktree ${nameOf(place)}`}
        data-testid="remove-dialog" onClick={(e) => e.stopPropagation()}>
        <header className="sync-h"><b>Remove worktree</b></header>
        <div className="sync-body">
          <div className="rm-id">
            <div className="rm-name">{nameOf(place)}</div>
            <div className="rm-path">{place.path}</div>
            {place.branch && <div className="rm-branch">↗ {place.branch}</div>}
          </div>
          {/* Only what is TRUE for this place is drawn — a clean, sessionless
              tree gets no warning block at all, which is the honest answer. */}
          {(place.dirty || place.tmux_session.up) && (
            <div className="sync-live" data-testid="rm-risks">
              {place.dirty && (
                <div>⚠ {files} — the remove is refused unless you discard them.</div>
              )}
              {place.tmux_session.up && (
                <div>⚠ tmux session <code>{place.tmux_session.name}</code> is running — it will be killed.</div>
              )}
            </div>
          )}
          {/* Three different truths about the same `ahead` count, because what
              holds those commits after the remove differs: a branch that
              survives, a branch about to be -D'd, or (detached) nothing. */}
          {ahead > 0 && (
            !place.branch ? (
              <div className="sync-live" data-testid="rm-note">
                ⚠ {ahead} {ahead === 1 ? "commit is" : "commits are"} not in the base branch, and this
                worktree is on a detached HEAD — no branch keeps them once it is removed.
              </div>
            ) : forceDeletesBranch ? (
              <div className="sync-live" data-testid="rm-note">
                ⚠ {ahead} {ahead === 1 ? "commit is" : "commits are"} not in the base branch. Force-deleting
                <> <code>{place.branch}</code></> discards {ahead === 1 ? "it" : "them"}.
              </div>
            ) : (
              <div className="rm-note" data-testid="rm-note">
                {ahead} {ahead === 1 ? "commit is" : "commits are"} not in the base branch. They stay on
                <> <code>{place.branch}</code></>, which this does not delete.
              </div>
            )
          )}
          {/* What happens to its lanes (lane-children §7), in `rm`'s words:
              they move up a level; nothing cascades. */}
          {(() => {
            const line = handoffLine(place.lineage?.lanes ?? [], place.lineage?.up ?? "(main)");
            return line ? <div className="rm-note" data-testid="rm-lanes">{line}</div> : null;
          })()}
          <div className="rm-warn" data-testid="rm-warn">
            This deletes the worktree directory from disk. <b>It cannot be undone.</b>
          </div>
          {place.dirty && (
            <label className="sync-opt">
              <input type="checkbox" data-testid="rm-force" checked={force} disabled={busy}
                onChange={(e) => setForce(e.currentTarget.checked)} />
              discard {files} <span className="rm-opt-note">(--force)</span>
            </label>
          )}
          {place.branch && (
            <label className="sync-opt">
              <input type="checkbox" data-testid="rm-del-branch" checked={delBranch} disabled={busy}
                onChange={(e) => setDelBranch(e.currentTarget.checked)} />
              also delete branch <code className="sync-cmd">{place.branch}</code>
              {/* The SAME --force that discards the files also turns `branch -d`
                  into `-D`. Ticking discard rewrites this note rather than
                  leaving "(only if merged)" standing next to a -D. */}
              <span className={"rm-opt-note" + (force ? " danger" : "")}>
                {force ? "(force-deleted, merged or not)" : "(only if merged)"}
              </span>
            </label>
          )}
          {error && <div className="sync-err" data-testid="rm-error">{error}</div>}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" data-testid="rm-cancel" onClick={onClose} disabled={busy}>Cancel</button>
          <button className="enter-btn danger" data-testid="rm-confirm" disabled={busy}
            onClick={() => onConfirm({ delBranch, force })}>
            {busy ? "Removing…"
              : `${force ? "Discard + remove" : "Remove"}${delBranch && place.branch ? " + branch" : ""}`}
          </button>
        </footer>
      </div>
    </div>
  );
}

/** One live session of a project's places, as serve's `project_sessions`
 *  (and `remove_project`'s `left_running`) lists it: `ops::live_places`. */
type LiveSession = { slug: string; session: string; agent: Harness | null };

/** Removing a project whose places have LIVE sessions. Unregistering closes
 *  nothing, so without this the sessions — an agent mid-turn included — kept
 *  running with nothing left to show them. Shown only when there are some
 *  (the arm alone still removes a project with none); the list is core's
 *  (`project_sessions`), never re-derived from the snapshot here.
 *
 *  "Close them" goes through `close_place`, place by place, bound to the
 *  session shown (`session`): the existing close path, with its consent rule.
 *  Module scope (CLAUDE.md): App re-renders on every refresh tick. */
function RemoveProjectDialog({ name, root, sessions, busy, error, onClose, onKeep, onCloseAll }: {
  name: string;
  root: string;
  sessions: LiveSession[];
  busy: boolean;
  /** Why closing stopped, verbatim. The project stays registered then. */
  error: string;
  onClose: () => void;
  onKeep: () => void;
  onCloseAll: () => void;
}) {
  useEscape(() => { if (!busy) onClose(); });
  const agents = sessions.filter((s) => s.agent).length;
  const n = sessions.length;
  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal rm-modal" role="dialog" aria-label={`Remove project ${name}`}
        data-testid="rmproj-dialog" onClick={(e) => e.stopPropagation()}>
        <header className="sync-h"><b>Remove project</b></header>
        <div className="sync-body">
          <div className="rm-id">
            <div className="rm-name">{name}</div>
            <div className="rm-path">{root}</div>
          </div>
          <div className="sync-live rmproj-live" data-testid="rmproj-sessions">
            <div>
              <span className="rmproj-warn">⚠</span> {n} live {n === 1 ? "session" : "sessions"}
              {agents > 0 && <>, {agents} running an agent</>}. Removing the project closes nothing, and
              worktrees will no longer show {n === 1 ? "it" : "them"}:
            </div>
            {sessions.map((s) => (
              <div key={s.session} className="rmproj-row">
                <code>{s.session}</code> in {s.slug}
                {s.agent && <span className="rm-opt-note"> · {HARNESS_LABEL[s.agent] ?? s.agent} running</span>}
              </div>
            ))}
          </div>
          <div className="rm-note">Nothing on disk changes either way: the repository and its worktrees stay.</div>
          {error && <div className="sync-err" data-testid="rmproj-error">{error}</div>}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" data-testid="rmproj-cancel" onClick={onClose} disabled={busy}>Cancel</button>
          <button className="ctrl" data-testid="rmproj-keep" onClick={onKeep} disabled={busy}>Keep them running</button>
          <button className="enter-btn danger" data-testid="rmproj-close" onClick={onCloseAll} disabled={busy}>
            {busy ? "Closing…" : `Close ${n === 1 ? "it" : "them"} + remove`}
          </button>
        </footer>
      </div>
    </div>
  );
}

/** The name rule, mirrored from `lib.rs::valid_project_name` for the inline
 *  hint. The BACKEND decides — it re-validates every field it is handed — so a
 *  drift here can only make this message worse, never let a bad name through. */
function nameProblem(n: string): string {
  if (!n) return "";
  if (n === "." || n === "..") return "'.' and '..' are not names";
  if (n.startsWith(".")) return "a name starting with '.' would make a hidden folder";
  if (n.includes("/")) return "a name cannot contain '/' — the folder above it goes in Location";
  // eslint-disable-next-line no-control-regex -- control chars are exactly what this rejects
  if (/[\s\u0000-\u001f\u007f]/.test(n)) return "a name cannot contain spaces or control characters";
  return "";
}

/** "New project…" — a name, a place to put it, and the path that makes.
 *
 *  A native folder picker cannot express this: it can only choose something
 *  that ALREADY exists, so creating meant making the folder in Finder first and
 *  then pointing the app at it. Here the path is assembled in front of you and
 *  the backend creates it, `git init`s it and adds it in one act.
 *
 *  Module scope (CLAUDE.md): this component owns two text inputs — inside App()
 *  it would be a new identity on every 3s refresh tick, and typing would lose
 *  both its state and the focus ring. */
/** "Add existing…" after the folder pick: the repo is on disk, so this is the
 *  one dialog that can pre-set planning from the repo's own `[plan]` section
 *  (owned-planning §2.3). The suggestion pre-sets the choice and says why; it
 *  never applies itself. Module scope (CLAUDE.md): it owns a text input. */
function AddProjectDialog({ dir, suggested, planningDefault, into, ask, onAdd, onClose }: {
  dir: string;
  /** A workspace chat's request this answers, in words. */
  ask?: string | null;
  /** The workspace it then goes into, by name (`wsArrive`), if any. */
  into?: string | null;
  suggested: boolean;
  planningDefault: PlanningStatus["default"] | undefined;
  onAdd: (pick: PlanningPick) => void;
  onClose: () => void;
}) {
  const [pick, setPick] = useState<PlanningPick>(() => initialPick(planningDefault, suggested));
  const goRef = useRef<HTMLButtonElement | null>(null);
  // preventScroll: `.sync-modal` hides its overflow (AGENTS.md).
  useEffect(() => { goRef.current?.focus({ preventScroll: true }); }, []);
  useEscape(onClose);
  const ready = pick.level !== "show" || !!pick.path.trim();
  return (
    <div className="scrim scrim-center" onClick={onClose}>
      <div className="sync-modal" role="dialog" aria-label="Add project" data-testid="add-project-dialog"
        onClick={(e) => e.stopPropagation()}>
        <header className="sync-h"><b>Add project</b></header>
        <div className="sync-body">
          <div className="np-path" data-testid="add-path">will add <code>{dir}</code></div>
          <AskedLine ask={ask} />
          {into && <div className="np-path" data-testid="dialog-into">then adds it to <b>{into}</b></div>}
          <PlanningChoice value={pick} onChange={setPick} dflt={planningDefault} suggested={suggested} />
        </div>
        <footer className="sync-foot">
          <button className="ctrl" onClick={onClose}>Cancel</button>
          <button ref={goRef} className="enter-btn" data-testid="add-go" disabled={!ready} onClick={() => ready && onAdd(pick)}>Add</button>
        </footer>
      </div>
    </div>
  );
}

/** A plan's project on its way in (idea board phase 5): which line of which
 *  plan, and the dialog's fields. The person still reads and presses the
 *  dialog's own button. */
type PlanSeed = { plan: string; name: string; url?: string; location?: string; folder?: string; ask?: string };
/** Said in a dialog opened from a workspace chat's project request. */
function AskedLine({ ask }: { ask?: string | null }) {
  return ask ? <div className="np-path" data-testid="dialog-request">asked by <b>{ask}</b></div> : null;
}
const ON_MAC = /Mac|iPhone|iPad/.test(navigator.platform);
/** Said before a project is written somewhere macOS guards. */
function PrivacyNote({ path }: { path: string }) {
  const area = privacyArea(path, ON_MAC);
  return area ? <div className="sync-skipped" data-testid="dialog-privacy">{privacyWords(area)}</div> : null;
}

function NewProjectDialog({ defaultLocation, seed, planningDefault, busy, error, into, onBrowse, onCreate, onClose }: {
  defaultLocation: string;
  seed?: PlanSeed | null;
  /** The workspace it then goes into, by name (`wsArrive`), if any. */
  into?: string | null;
  /** The global planning default the choice starts from. A fresh `git init`
   *  has no `.worktrees.toml`, so there is no repo suggestion to read here. */
  planningDefault: PlanningStatus["default"] | undefined;
  busy: boolean;
  /** The backend's refusal, verbatim (exists / not a name / mkdir failed). */
  error: string;
  /** Browse… fills the FIELD rather than submitting: the pick is one way to
   *  answer the question, not a second way to ask it. */
  onBrowse: () => Promise<string | null>;
  onCreate: (location: string, name: string, pick: PlanningPick) => void;
  onClose: () => void;
}) {
  const [name, setName] = useState(seed?.folder ?? "");
  const [loc, setLoc] = useState(seed?.location || defaultLocation);
  const [pick, setPick] = useState<PlanningPick>(() => initialPick(planningDefault, false));
  const nameRef = useRef<HTMLInputElement | null>(null);
  useEffect(() => { nameRef.current?.focus(); }, []);
  useEscape(() => { if (!busy) onClose(); });
  const trimmedName = name.trim();
  const trimmedLoc = loc.trim().replace(/\/+$/, "");
  const problem = nameProblem(trimmedName);
  const ready = !!trimmedName && !!trimmedLoc && !problem && !busy && (pick.level !== "show" || !!pick.path.trim());
  const full = `${trimmedLoc || "…"}/${trimmedName || "…"}`;
  const submit = () => { if (ready) onCreate(trimmedLoc, trimmedName, pick); };
  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal" role="dialog" aria-label="New project" data-testid="new-project-dialog"
        onClick={(e) => e.stopPropagation()}>
        <header className="sync-h"><b>New project</b></header>
        <div className="sync-body">
          <label className="np-field">
            <span className="np-label">Project name</span>
            <input ref={nameRef} className="np-input" data-testid="np-name" value={name} disabled={busy}
              placeholder="my-project" spellCheck={false} autoCapitalize="off" autoCorrect="off"
              onChange={(e) => setName(e.currentTarget.value)}
              onKeyDown={(e) => { if (e.key === "Enter") submit(); }} />
          </label>
          <label className="np-field">
            <span className="np-label">Location</span>
            <div className="np-row">
              <input className="np-input" data-testid="np-location" value={loc} disabled={busy}
                spellCheck={false} autoCapitalize="off" autoCorrect="off"
                onChange={(e) => setLoc(e.currentTarget.value)}
                onKeyDown={(e) => { if (e.key === "Enter") submit(); }} />
              <button className="ctrl" data-testid="np-browse" disabled={busy} {...hostOnly("Choosing a folder")}
                onClick={async () => { const d = await onBrowse(); if (d) setLoc(d); }}>Browse…</button>
            </div>
          </label>
          {/* The path is the point: two fields, one folder, said out loud
              before anything is written. */}
          <div className="np-path" data-testid="np-path">
            will create <code>{full}</code>
          </div>
          <PrivacyNote path={full} />
          {seed?.plan && <div className="np-path" data-testid="dialog-plan">then marks <b>{seed.name}</b> registered in its plan</div>}
          <AskedLine ask={seed?.ask} />
          {into && <div className="np-path" data-testid="dialog-into">then adds it to <b>{into}</b></div>}
          <PlanningChoice value={pick} onChange={setPick} dflt={planningDefault} disabled={busy} />
          {problem && <div className="sync-err" data-testid="np-error">{problem}</div>}
          {!problem && error && <div className="sync-err" data-testid="np-error">{error}</div>}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" onClick={onClose} disabled={busy}>Cancel</button>
          <button className="enter-btn" data-testid="np-create" disabled={!ready} onClick={submit}>
            {busy ? "Creating…" : "Create"}
          </button>
        </footer>
      </div>
    </div>
  );
}

/** "Clone from URL…" — a URL, the folder it goes in, and the path that makes.
 *
 *  Core does the clone (`worktrees_core::clone`, the CLI's `worktrees clone`
 *  too); this owns the fields and says out loud, before anything is written,
 *  which folder will be created. The preview's name comes from `cloneSource`,
 *  a mirror of core's parser that `clone-check.mjs` pins to core's own table.
 *
 *  While a clone runs, the dialog cannot be dismissed by Escape or the scrim:
 *  the only way out is the Cancel button, which cancels the CLONE (and core
 *  removes the folder it had started) — a closed dialog over a clone still
 *  running would be a clone nobody can stop.
 *
 *  Module scope (CLAUDE.md): it owns three text inputs, and App re-renders on
 *  every refresh tick. */
function CloneDialog({ defaultParent, seed, planningDefault, running, cancelling, progress, error, note, into, onBrowse, onClone, onCancel, onClose }: {
  defaultParent: string;
  seed?: PlanSeed | null;
  /** The workspace it then goes into, by name (`wsArrive`), if any. */
  into?: string | null;
  /** The global planning default only: the repo does not exist until the
   *  clone finishes, so a `[plan]` suggestion becomes a post-clone line. */
  planningDefault: PlanningStatus["default"] | undefined;
  running: boolean;
  cancelling: boolean;
  progress: CloneProgress | null;
  /** The backend's refusal or git's failure, already worded by core. */
  error: string;
  /** A non-error outcome to say (a cancelled clone). */
  note: string;
  onBrowse: () => Promise<string | null>;
  onClone: (url: string, parent: string, name: string, pick: PlanningPick) => void;
  onCancel: () => void;
  onClose: () => void;
}) {
  const [url, setUrl] = useState(seed?.url ?? "");
  const [pick, setPick] = useState<PlanningPick>(() => initialPick(planningDefault, false));
  const [parent, setParent] = useState(defaultParent);
  const [name, setName] = useState(seed?.folder ?? "");
  const urlRef = useRef<HTMLInputElement | null>(null);
  // preventScroll: `.sync-modal` hides its overflow, and a plain focus() may
  // scroll that box to reveal the input (AGENTS.md: never autofocus inside an
  // overflow-hidden ancestor without it).
  useEffect(() => { urlRef.current?.focus({ preventScroll: true }); }, []);
  useEscape(() => { if (!running) onClose(); });
  const src = cloneSource(url);
  const srcOk = "url" in src;
  const folder = name.trim() || (srcOk ? src.name : "");
  const nameBad = name.trim() ? dirNameProblem(name.trim()) : "";
  const trimmedParent = parent.trim().replace(/\/+$/, "");
  // Only once something is typed: an empty field is a question, not an error.
  const problem = url.trim() && !srcOk ? src.error : nameBad;
  const ready = srcOk && !!trimmedParent && !nameBad && !running && (pick.level !== "show" || !!pick.path.trim());
  const submit = () => { if (ready) onClone(src.url, trimmedParent, name.trim(), pick); };
  const pct = progress?.percent ?? null;
  return (
    <div className="scrim scrim-center" onClick={() => !running && onClose()}>
      <div className="sync-modal nw-modal" role="dialog" aria-label="Clone from URL" data-testid="clone-dialog"
        onClick={(e) => e.stopPropagation()}>
        <header className="sync-h"><b>Clone from URL</b></header>
        <div className="sync-body">
          <label className="np-field">
            <span className="np-label">Repository URL</span>
            <input ref={urlRef} className="np-input" data-testid="clone-url" value={url} disabled={running}
              placeholder="https://github.com/owner/repo, git@host:owner/repo.git or owner/repo"
              spellCheck={false} autoCapitalize="off" autoCorrect="off"
              onChange={(e) => setUrl(e.currentTarget.value)}
              onKeyDown={(e) => { if (e.key === "Enter") submit(); }} />
          </label>
          <label className="np-field">
            <span className="np-label">Clone into</span>
            <div className="np-row">
              <input className="np-input" data-testid="clone-parent" value={parent} disabled={running}
                spellCheck={false} autoCapitalize="off" autoCorrect="off"
                onChange={(e) => setParent(e.currentTarget.value)}
                onKeyDown={(e) => { if (e.key === "Enter") submit(); }} />
              <button className="ctrl" data-testid="clone-browse" disabled={running} {...hostOnly("Choosing a folder")}
                onClick={async () => { const d = await onBrowse(); if (d) setParent(d); }}>Change…</button>
            </div>
          </label>
          <label className="np-field">
            <span className="np-label">Folder name</span>
            <input className="np-input" data-testid="clone-name" value={name} disabled={running}
              placeholder={srcOk ? src.name : "from the URL"}
              spellCheck={false} autoCapitalize="off" autoCorrect="off"
              onChange={(e) => setName(e.currentTarget.value)}
              onKeyDown={(e) => { if (e.key === "Enter") submit(); }} />
          </label>
          <div className="np-path" data-testid="clone-path">
            will create <code>{`${trimmedParent || "…"}/${folder || "…"}`}</code>
          </div>
          <PrivacyNote path={`${trimmedParent}/${folder}`} />
          {seed?.plan && <div className="np-path" data-testid="dialog-plan">then marks <b>{seed.name}</b> registered in its plan</div>}
          <AskedLine ask={seed?.ask} />
          {into && <div className="np-path" data-testid="dialog-into">then adds it to <b>{into}</b></div>}
          <PlanningChoice value={pick} onChange={setPick} dflt={planningDefault} disabled={running} />
          {problem && <div className="sync-err" data-testid="clone-problem">{problem}</div>}
          {running && (
            <div className="sync-prog" data-testid="clone-prog">
              {pct === null ? (
                <div className="sync-bar indet"><div className="sync-bar-fill" /></div>
              ) : (
                <div className="sync-bar">
                  <div className="sync-bar-fill" data-testid="clone-bar-fill" data-pct={pct} style={{ width: `${pct}%` }} />
                </div>
              )}
              <div className="sync-prog-line">
                <span data-testid="clone-phase">
                  {cancelling ? "Cancelling…" : progress?.phase ? `${progress.phase}${pct !== null ? ` ${pct}%` : ""}` : "Connecting…"}
                </span>
                {!cancelling && progress?.detail && <span className="sync-rate">{progress.detail}</span>}
              </div>
            </div>
          )}
          {!running && error && <div className="sync-err" data-testid="clone-error">{error}</div>}
          {!running && !error && note && <div className="sync-skipped" data-testid="clone-note">{note}</div>}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" data-testid="clone-cancel" disabled={cancelling}
            onClick={running ? onCancel : onClose}>Cancel</button>
          <button className="enter-btn" data-testid="clone-go" disabled={!ready} onClick={submit}>
            {running ? "Cloning…" : "Clone"}
          </button>
        </footer>
      </div>
    </div>
  );
}

/** "Hubs…" — every hub, what each holds, and how this Mac's projects compare.
 *
 *  Replaces the "Import from hub" picker and keeps its two promises: it is
 *  reachable with ZERO projects (Home, the add-project menu), and a project
 *  that is only on a hub is imported from here (a row action, the same
 *  preview/confirm modal every pull goes through). It adds the hub list — kind,
 *  free space, which are CHOSEN (a push's default targets; the first is the
 *  primary the CLI uses) — and a project × hub grid you can multi-select and
 *  push or pull in one go.
 *
 *  Module scope (CLAUDE.md) — App re-renders on every 3s refresh tick. */
function HubsDashboard({ dash, loading, error, sel, onSel, onChoose, onForget, onPush, onPull, onImport, onClose }: {
  dash: HubDash | null;
  loading: boolean;
  error: string;
  sel: Set<string>;
  onSel: (name: string, on: boolean) => void;
  /** The whole chosen list, in order. */
  onChoose: (ids: string[]) => void;
  onForget: (id: string) => void;
  onPush: (items: SyncItem[]) => void;
  onPull: (items: SyncItem[]) => void;
  onImport: (name: string, hub: string, dest: string) => void;
  onClose: () => void;
}) {
  useEscape(onClose);
  const hubs = dash?.hubs ?? [];
  const conn = connectedHubs(dash);
  const chosen = chosenIds(dash);
  const names = projectNames(dash);
  const local = (n: string) => dash?.local.find((l) => l.name === n) ?? null;
  const canPush = (n: string) => { const l = local(n); return !!l && !l.hub_copy && conn.length > 0; };
  // Only a project that is HERE joins a batch pull. One that is only on a hub
  // is an import, whose destination (a folder the hub's manifest names) is
  // shown in the single import modal — the row's "import" link.
  const canPull = (n: string) => { const l = local(n); return !!l && !l.hub_copy && holders(dash, n).length > 0; };
  const picked = names.filter((n) => sel.has(n));
  const items: SyncItem[] = picked.map((n) => ({ name: n, repo: local(n)?.root ?? null }));
  const pushOk = picked.length > 0 && picked.every(canPush);
  const pullOk = picked.length > 0 && picked.every(canPull);
  const toggleChosen = (id: string, on: boolean) => onChoose(on ? [...chosen, id] : chosen.filter((c) => c !== id));
  const makePrimary = (id: string) => onChoose([id, ...chosen.filter((c) => c !== id)]);
  return (
    <div className="scrim scrim-center" onClick={onClose}>
      <div className="sync-modal hubs-modal" role="dialog" aria-label="Hubs" data-testid="hubs-dash"
        onClick={(e) => e.stopPropagation()}>
        <header className="sync-h">
          <b>Hubs</b>
          <span className="sync-hub">drives and shares that projects sync through</span>
        </header>
        <div className="sync-body">
          {loading && !dash && <div className="sync-pending" data-testid="hubs-loading">Reading the hubs…</div>}
          {error && <div className="sync-err" data-testid="hubs-error">{error}</div>}
          {dash && hubs.length === 0 && (
            <div className="sync-skipped" data-testid="hubs-none">
              {dash.default_error || "no hub connected — plug in a drive or mount a share"}
            </div>
          )}
          {hubs.length > 0 && (
            <section className="hubs-list" data-testid="hubs-list">
              {hubs.map((h) => (
                <div key={h.id} className={"hub-row" + (h.connected ? "" : " off")} data-testid="hub-row" data-id={h.id}
                  data-connected={h.connected ? "1" : "0"} data-chosen={h.chosen ?? ""}>
                  <input type="checkbox" checked={h.chosen !== null} data-testid="hub-chosen"
                    title="push to this hub by default — the first chosen is the primary, the hub the CLI uses (a pull here takes the newest copy)"
                    onChange={(e) => toggleChosen(h.id, e.currentTarget.checked)} />
                  <Icons.HardDrive size={14} />
                  <span className="hub-name">{h.name}</span>
                  <span className="hub-kind">{h.kind}</span>
                  <span className="hub-where" title={h.path ?? h.id}>
                    {h.connected && h.slow
                      ? <span data-testid="hub-slow">not answering — showing what it held last time</span>
                      : h.connected
                      ? <>{h.free_bytes != null ? `${bytes(h.free_bytes)} free` : h.path}</>
                      : <>not connected{h.last_seen ? ` · seen ${agoText(h.last_seen)}` : ""}</>}
                  </span>
                  <span className="hub-tags">
                    {h.chosen === 0 && <span className="import-tag" data-testid="hub-primary">primary</span>}
                    {h.chosen !== null && h.chosen > 0 && (
                      <button className="hub-link" data-testid="hub-make-primary" onClick={() => makePrimary(h.id)}>make primary</button>
                    )}
                    {h.configured && <span className="import-tag" title="[sync] hub / $WORKTREES_SYNC_HUB outranks the choice">configured</span>}
                    {!h.connected && (
                      <button className="hub-link" data-testid="hub-forget" onClick={() => onForget(h.id)}
                        title="forget this hub (its drive is not touched)">forget</button>
                    )}
                  </span>
                </div>
              ))}
              {dash?.default_error && <div className="sync-warn" data-testid="hubs-default-error">{dash.default_error}</div>}
            </section>
          )}
          {dash && names.length > 0 && (
            <div className="hubs-grid-wrap">
              <table className="hubs-grid" data-testid="hubs-grid">
                <thead>
                  <tr>
                    <th />
                    <th className="hg-name">project</th>
                    {hubs.map((h) => (
                      <th key={h.id} className={h.connected ? "" : "off"} title={h.connected ? h.path ?? "" : "not connected — last known"}>{h.name}</th>
                    ))}
                    <th>this Mac</th>
                  </tr>
                </thead>
                <tbody>
                  {names.map((n) => {
                    const l = local(n);
                    const usable = canPush(n) || canPull(n);
                    const changed = l ? changedSincePush(dash, l) : null;
                    const newest = holders(dash, n)[0];
                    return (
                      <tr key={n} data-testid="hubs-proj" data-name={n} className={sel.has(n) ? "sel" : ""}>
                        <td>
                          <input type="checkbox" data-testid="hubs-proj-sel" disabled={!usable} checked={sel.has(n)}
                            onChange={(e) => onSel(n, e.currentTarget.checked)} />
                        </td>
                        <td className="hg-name">{n}</td>
                        {hubs.map((h) => {
                          const p = h.projects.find((x) => x.name === n);
                          return (
                            <td key={h.id} className={"hg-cell" + (h.connected ? "" : " off")} data-testid="hubs-cell"
                              title={p ? `pushed ${new Date(p.pushed_at * 1000).toLocaleString()} from ${p.host || "?"}` : "not on this hub"}>
                              {p ? <>{agoText(p.pushed_at)}<span className="hg-host"> · {p.host || "?"}</span></> : <span className="hg-none">—</span>}
                            </td>
                          );
                        })}
                        <td className="hg-here" data-testid="hubs-here">
                          {l ? (
                            l.hub_copy ? <span className="hg-none" title={l.hub_copy}>hub copy</span> : (
                              <>
                                {l.branch ?? "?"}
                                {(l.dirty ?? 0) > 0 && <span className="hg-dirty"> · {l.dirty} dirty</span>}
                                {changed === true && <> · <span className="hg-changed" data-testid="hubs-changed" title="changed here since the newest push">changed</span></>}
                                {changed === null && <span className="hg-none"> · never pushed</span>}
                              </>
                            )
                          ) : newest ? (
                            <button className="hub-link" data-testid="hubs-import"
                              title={`import into ${newest.p.local_root} from ${newest.hub.name}`}
                              onClick={() => onImport(n, newest.hub.id, newest.p.local_root)}>import</button>
                          ) : <span className="hg-none">not here</span>}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
        <footer className="sync-foot">
          <span className="hubs-count" data-testid="hubs-count">{picked.length ? `${picked.length} selected` : "select projects to sync several at once"}</span>
          <button className="ctrl" onClick={onClose}>Close</button>
          <button className="ctrl" data-testid="hubs-pull" disabled={!pullOk} onClick={() => onPull(items)}>Pull…</button>
          <button className="enter-btn" data-testid="hubs-push" disabled={!pushOk} onClick={() => onPush(items)}>Push…</button>
        </footer>
      </div>
    </div>
  );
}

/** One preview row's label: where it goes. */
function jobLabel(dir: SyncDir, name: string, hub: string) {
  return dir === "push" ? <>{name} <span className="sync-arrow">→</span> {hub}</> : <>{hub} <span className="sync-arrow">→</span> {name}</>;
}

/** Many projects × many hubs: ONE combined preview, one confirm, then the
 *  transfers run one at a time (the backend's `sync_batch_apply`), each row
 *  showing its own bar and then its own outcome. A row whose preview failed is
 *  shown with its reason and is not sent. Push ticks hubs (all of them get the
 *  latest copy); pull picks ONE hub per project, the newest by default. */
function BatchSyncModal({ dir, items, dash, jobs, pushHubs, onPushHubs, pullFrom, onPullFrom, rows, loading, busy, states, done, error, sessions, onSessions, onConfirm, onClose }: {
  dir: SyncDir;
  items: SyncItem[];
  dash: HubDash | null;
  jobs: SyncJob[];
  pushHubs: string[];
  onPushHubs: (ids: string[]) => void;
  pullFrom: Record<string, string>;
  onPullFrom: (name: string, hub: string) => void;
  /** Previews in job order (null while loading). */
  rows: BatchRow[] | null;
  loading: boolean;
  busy: boolean;
  /** By job index: the run's latest event. */
  states: Record<number, BatchEvt>;
  done: boolean;
  error: string;
  sessions: boolean;
  onSessions: (on: boolean) => void;
  onConfirm: () => void;
  onClose: () => void;
}) {
  useEscape(() => { if (!busy) onClose(); });
  const conn = connectedHubs(dash);
  const hubName = (id: string) => dash?.hubs.find((h) => h.id === id)?.name ?? id;
  const runnable = (rows ?? []).filter((r) => r.preview);
  const deletes = runnable.reduce((n, r) => n + (r.preview?.plan.deletes ?? 0), 0);
  const live = runnable.flatMap((r) => r.preview?.live_sessions ?? []);
  const verb = dir === "push" ? "Push" : "Pull";
  const locked = busy || done;
  const failed = Object.values(states).filter((s) => s.state === "failed").length;
  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal hubs-modal" role="dialog" aria-label={`${verb} ${items.length} projects`} data-testid="batch-modal"
        onClick={(e) => e.stopPropagation()}>
        <header className="sync-h">
          <b>{verb} {items.length === 1 ? items[0].name : `${items.length} projects`}</b>
          <span className="sync-hub">{jobs.length} transfer{jobs.length === 1 ? "" : "s"}, one at a time</span>
        </header>
        <div className="sync-body">
          {dir === "push" ? (
            <div className="batch-hubs" data-testid="batch-hubs">
              <span className="sync-dest-l">to</span>
              {conn.length === 0 && <span className="sync-warn">no hub connected</span>}
              {conn.length > 0 && pushHubs.length === 0 && dash?.default_error && (
                <span className="sync-warn" data-testid="batch-hub-why">{dash.default_error} — tick a hub to push to</span>
              )}
              {conn.map((h) => (
                <label key={h.id} className="sync-opt">
                  <input type="checkbox" data-testid="batch-hub" data-id={h.id} disabled={locked} checked={pushHubs.includes(h.id)}
                    onChange={(e) => onPushHubs(e.currentTarget.checked ? [...pushHubs, h.id] : pushHubs.filter((x) => x !== h.id))} />
                  {h.name} <span className="hub-kind">{h.kind}</span>
                </label>
              ))}
            </div>
          ) : (
            <div className="batch-hubs" data-testid="batch-sources">
              {items.map((it) => {
                const hs = holders(dash, it.name);
                return (
                  <label key={it.name} className="sync-opt">
                    <span className="hg-name">{it.name}</span> from
                    {hs.length <= 1
                      ? <span data-testid="batch-source">{hs[0] ? `${hs[0].hub.name} (${agoText(hs[0].p.pushed_at)})` : "no hub holds it"}</span>
                      : (
                        <select data-testid="batch-source" disabled={locked} value={pullFrom[it.name] ?? ""}
                          onChange={(e) => onPullFrom(it.name, e.currentTarget.value)}>
                          {hs.map(({ hub, p }, i) => (
                            <option key={hub.id} value={hub.id}>
                              {hub.name} — pushed {agoText(p.pushed_at)} from {p.host || "?"}{i === 0 ? " (newest)" : ""}
                            </option>
                          ))}
                        </select>
                      )}
                  </label>
                );
              })}
            </div>
          )}
          {loading && <div className="sync-pending" data-testid="batch-pending">Previewing…</div>}
          {error && <div className="sync-err" data-testid="batch-error">{error}</div>}
          {rows && rows.map((r) => {
            const j = jobs[r.index];
            if (!j) return null;
            const name = j.repo ? basename(j.repo) : j.name ?? "?";
            const st = states[r.index];
            const plan = r.preview?.plan;
            return (
              <div key={`${r.index}-${r.hub}`} className="batch-row" data-testid="batch-row" data-state={st?.state ?? (r.error ? "error" : "ready")}>
                <div className="batch-row-h">
                  <span className="batch-label">{jobLabel(dir, name, hubName(r.hub))}</span>
                  {plan && (
                    <span className="sync-counts" data-testid="batch-counts">
                      <b>{plan.sends}</b> to send{plan.deletes > 0 && <> · <b className="sync-del">{plan.deletes}</b> to delete</>}
                    </span>
                  )}
                  {st?.state === "done" && <span className="batch-ok" data-testid="batch-ok">✓</span>}
                  {st?.state === "failed" && <span className="sync-del" data-testid="batch-failed">✗</span>}
                </div>
                {r.error && <div className="sync-err" data-testid="batch-row-error">{r.error} — skipped</div>}
                {plan && plan.delete_paths.length > 0 && !st && (
                  <ul className="sync-dels">
                    {plan.delete_paths.map((p) => <li key={p}>{p}</li>)}
                    {plan.deletes > plan.delete_paths.length && <li className="sync-more">… and {plan.deletes - plan.delete_paths.length} more</li>}
                  </ul>
                )}
                {r.preview && r.preview.live_sessions.length > 0 && !st && (
                  <div className="sync-live">
                    <b>{r.preview.live_sessions.length} live tmux session{r.preview.live_sessions.length > 1 ? "s" : ""} in {r.preview.dst}</b>
                    <ul>{r.preview.live_sessions.map((s) => <li key={s}>● {s}</li>)}</ul>
                  </div>
                )}
                {st?.state === "running" && (
                  <SyncBar progress={st.progress ?? null} determinate={!!r.preview?.skipped_available} verb={verb} />
                )}
                {st?.result && (
                  <div className={st.result.ok ? "sync-done" : "sync-err"} data-testid="batch-result">{st.result.output}</div>
                )}
              </div>
            );
          })}
          {!locked && live.length > 0 && (
            <div className="sync-warn">A pull mirrors with --delete over the trees those sessions are using.</div>
          )}
          {dir === "pull" && !done && (
            <div className="sync-skipped" data-testid="batch-no-install">
              A registered rebuild is not run in a batch — pull one project on its own to run it.
            </div>
          )}
          {!done && (
            <label className="sync-opt">
              <input type="checkbox" checked={sessions} disabled={locked} onChange={(e) => onSessions(e.currentTarget.checked)} />
              Include Claude sessions (additive — never deletes the other Mac's history)
            </label>
          )}
          {done && (
            <div className={failed ? "sync-warn" : "sync-done"} data-testid="batch-summary">
              {failed ? `${failed} of ${Object.keys(states).length} transfers failed — the others finished.` : "all transfers finished."}
            </div>
          )}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" onClick={onClose} disabled={busy}>{done ? "Close" : "Cancel"}</button>
          {!done && (
            <button className={"enter-btn" + (deletes > 0 ? " danger" : "")} data-testid="batch-go"
              disabled={busy || loading || runnable.length === 0} onClick={onConfirm}>
              {busy ? `${verb}ing…` : `${verb} ${runnable.length} transfer${runnable.length === 1 ? "" : "s"}`}
            </button>
          )}
        </footer>
      </div>
    </div>
  );
}

/** The single sync's hub selector. One hub: a label. A push lists every
 *  connected hub as a tick box, the current one ticked — ticking a second
 *  hands the push to the combined preview (one copy per hub). A pull picks ONE
 *  source among the hubs that hold the project, each with its age, newest
 *  first. A remembered hub that is not connected is never offered here. */
function HubPick({ dir, name, dash, hubId, locked, shown, onHub, onMulti }: {
  dir: SyncDir;
  /** The modal's own error line: the reason is not said twice. */
  shown: string;
  name: string;
  dash: HubDash | null;
  hubId: string | null;
  locked: boolean;
  onHub: (id: string) => void;
  onMulti: (ids: string[]) => void;
}) {
  if (!dash) return null;
  const conn = connectedHubs(dash);
  const named = hubId ? dash.hubs.find((h) => h.id === hubId) : undefined;
  // No hub picked: the chosen one is unplugged (or there is no default). Say
  // why, and let the user tick a drive themselves — the app never picks a
  // replacement on its own (hubs-check.mjs).
  const why = !hubId && dash.default_error && dash.default_error !== shown
    ? <div className="sync-warn" data-testid="sync-hub-why">{dash.default_error}</div>
    : null;
  if (dir === "push") {
    if (conn.length === 0) return why;
    if (named && conn.length === 1) {
      return <div className="sync-hubpick" data-testid="sync-hubpick"><span className="sync-dest-l">to</span>
        <span data-testid="sync-hub-label">{named.name}</span></div>;
    }
    return (
      <>
        {why}
        <div className="sync-hubpick" data-testid="sync-hubpick">
          <span className="sync-dest-l">to</span>
          {conn.map((h) => (
            <label key={h.id} className="sync-opt">
              <input type="checkbox" data-testid="sync-hub" data-id={h.id} disabled={locked} checked={h.id === hubId}
                onChange={(e) => {
                  if (!e.currentTarget.checked) return; // the one ticked hub stays: untick it in the combined preview
                  if (hubId) onMulti([hubId, h.id]); else onHub(h.id);
                }} />
              {h.name} <span className="hub-kind">{h.kind}</span>
            </label>
          ))}
        </div>
      </>
    );
  }
  const hs = holders(dash, name);
  if (hs.length === 0) return null;
  if (hs.length === 1) {
    return <div className="sync-hubpick" data-testid="sync-hubpick"><span className="sync-dest-l">from</span>
      <span data-testid="sync-hub-label">{hs[0].hub.name} — pushed {agoText(hs[0].p.pushed_at)} from {hs[0].p.host || "?"}</span></div>;
  }
  return (
    <div className="sync-hubpick" data-testid="sync-hubpick">
      <span className="sync-dest-l">from</span>
      <select data-testid="sync-hub-select" disabled={locked} value={hubId ?? ""} onChange={(e) => onHub(e.currentTarget.value)}>
        {hs.map(({ hub, p }, i) => (
          <option key={hub.id} value={hub.id}>
            {hub.name} — pushed {agoText(p.pushed_at)} from {p.host || "?"}{i === 0 ? " (newest)" : ""}
          </option>
        ))}
      </select>
    </div>
  );
}

// Module scope with props (CLAUDE.md): a component defined inside App() is a new
// identity every render, so the checkbox below would lose its state — and the
// modal re-renders on every refresh tick while an apply runs.
function SyncModal({ dir, project, adopt, dash, hubId, onHub, onMulti, preview, loading, busy, error, live, done, sessions, onSessions, install, onInstall, progress, onConfirm, onClose }: {
  dir: SyncDir;
  project: string;
  /** The hubs (`sync_hubs`), for the selector; null until it has loaded. */
  dash: HubDash | null;
  /** The hub this sync goes to / comes from, by id (null = the backend's
   *  default chain). */
  hubId: string | null;
  onHub: (id: string) => void;
  /** Push only: a second hub ticked — hand off to the combined preview. */
  onMulti: (ids: string[]) => void;
  /** Non-null ⇒ this is an IMPORT: the project has no tree here, and `dest` is
   *  the path the transfer is about to create. Known from the picker, so it is
   *  on screen before the preview returns. */
  adopt: Adopt | null;
  preview: SyncPreview | null;
  loading: boolean;
  busy: boolean;
  error: string;
  /** Live tmux sessions in the destination — from the preview, then REPLACED by
   *  the fresher list an apply answers with when one appeared in between. */
  live: string[];
  done: string;
  sessions: boolean;
  onSessions: (on: boolean) => void;
  /** Pull only: run the user's registered rebuild afterwards. */
  install: boolean;
  onInstall: (on: boolean) => void;
  /** Latest Channel sample, or null before the first one. Owned by App so a
   *  refresh tick (every 3s, mid-transfer) cannot reset the bar — this
   *  component is at module scope for the same reason. */
  progress: SyncProgressEvt | null;
  onConfirm: () => void;
  onClose: () => void;
}) {
  // Esc cannot cancel a transfer that is already running — the rsync is not
  // ours to stop, and a modal that vanishes mid-apply hides what happened. The
  // key is still SWALLOWED (the entry stays on the stack), so it does not fall
  // through to a sheet underneath.
  useEscape(() => { if (!busy) onClose(); });

  const plan = preview?.plan;
  const deletes = plan?.deletes ?? 0;
  const verb = adopt ? "Import" : dir === "push" ? "Push" : "Pull";
  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal" role="dialog" aria-label={adopt ? `Import ${adopt.name}` : `Sync ${dir}`}
        data-testid={adopt ? "import-modal" : "sync-modal"} onClick={(e) => e.stopPropagation()}>
        <header className="sync-h">
          <b>{adopt ? `Import ${adopt.name}` : `Sync ${dir} — ${project}`}</b>
          {preview && <span className="sync-hub">{preview.hub}</span>}
        </header>
        <div className="sync-body">
          <HubPick dir={dir} name={adopt ? adopt.name : project} dash={dash} hubId={hubId} locked={busy || !!done} shown={error}
            onHub={onHub} onMulti={onMulti} />
          {/* The destination is the WHOLE of what an import asks consent for:
              a folder this Mac has never had, about to be created and filled
              from a drive. It leads the modal, it is on screen from the first
              frame (the picker knew it), and the preview only confirms it. */}
          {adopt && (
            <div className="sync-dest" data-testid="sync-dest">
              <span className="sync-dest-l">will be created at</span>
              <code className="sync-dest-p" data-testid="sync-dest-path">{preview?.dst || adopt.dest}</code>
            </div>
          )}
          {loading && <div className="sync-pending" data-testid="sync-pending">Previewing…</div>}
          {error && <div className="sync-err" data-testid="sync-error">{error}</div>}
          {done && <div className="sync-done" data-testid="sync-done">{done}</div>}
          {busy && (
            <SyncBar progress={progress} determinate={!!preview?.skipped_available} verb={verb} />
          )}
          {preview && !done && (
            <>
              <div className="sync-route" title={`${preview.src} → ${preview.dst}`}>
                <span>{preview.src}</span>
                <span className="sync-arrow">→</span>
                <span>{preview.dst}</span>
              </div>
              <div className="sync-counts" data-testid="sync-counts">
                <b>{plan!.sends}</b> to send/update
                {deletes > 0 && <> · <b className="sync-del">{deletes}</b> to delete</>}
              </div>
              {plan!.delete_paths.length > 0 && (
                <ul className="sync-dels">
                  {plan!.delete_paths.map((p) => <li key={p}>{p}</li>)}
                  {deletes > plan!.delete_paths.length && (
                    <li className="sync-more">… and {deletes - plan!.delete_paths.length} more</li>
                  )}
                </ul>
              )}
              <div className="sync-skipped">
                {!preview.skipped_available
                  ? "skipped report unavailable (openrsync)"
                  : preview.skipped.length === 0
                    ? "excluded: nothing matched"
                    : `excluded (rebuild locally): ${preview.skipped.map(([p, n]) => `${p} ×${n}`).join("  ")}`}
              </div>
              {preview.warnings.map((w) => <div className="sync-warn" key={w}>{w}</div>)}
              {live.length > 0 && (
                <div className="sync-live" data-testid="sync-live">
                  <b>{live.length} live tmux session{live.length > 1 ? "s" : ""} in the destination</b>
                  <ul>{live.map((s) => <li key={s}>● {s}</li>)}</ul>
                  A pull mirrors with --delete over the tree they are using.
                </div>
              )}
              <label className="sync-opt">
                <input type="checkbox" checked={sessions} disabled={busy}
                  onChange={(e) => onSessions(e.currentTarget.checked)} />
                Include Claude sessions (additive — never deletes the other Mac's history)
              </label>
              {/* Only when a rebuild is REGISTERED, and it names what it would
                  run: an offer to execute something the user cannot see is the
                  shape ADR 0001 exists to prevent. The command is the user's own
                  config (never the hub manifest's hint, which rode in on the
                  drive and is printed only). */}
              {dir === "pull" && preview.install_cmd && (
                <label className="sync-opt" data-testid="sync-install-opt">
                  <input type="checkbox" data-testid="sync-install" checked={install} disabled={busy}
                    onChange={(e) => onInstall(e.currentTarget.checked)} />
                  Run rebuild after pull: <code className="sync-cmd">{preview.install_cmd}</code>
                </label>
              )}
            </>
          )}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" onClick={onClose} disabled={busy}>{done ? "Close" : "Cancel"}</button>
          {!done && (
            <button
              className={"enter-btn" + (deletes > 0 ? " danger" : "")}
              data-testid="sync-go"
              disabled={busy || loading || !preview}
              onClick={onConfirm}
            >
              {busy ? `${verb}ing…` : verb}
            </button>
          )}
        </footer>
      </div>
    </div>
  );
}

function App() {
  const [ws, setWs] = useState<Workspace | null>(null);
  const [err, setErr] = useState("");
  const [sel, setSel] = useState<{ repo: string; slug: string } | null>(null);
  // A share open as a guest (group chat §7) stands in for a place.
  const guestOpen = useGuests().open !== null;
  const [filter, setFilter] = useState("");
  // The sidebar's TRANSIENT half: is the unpinned overlay on screen right now.
  // Never persisted — a reveal is a peek, and an app that reopened holding one
  // would be showing a panel nobody asked for.
  const [navRevealed, setNavRevealed] = useState(false);
  // Attention as a FILTER rather than a lens: transient too, because it is a
  // question you ask ("what needs me?"), not a mode you live in.
  const [attnOnly, setAttnOnly] = useState(false);
  const [newFor, setNewFor] = useState<string | null>(null);
  /** The dialog was opened by ⌘N with no current project, so it carries a picker. */
  const [newChoose, setNewChoose] = useState(false);
  useEffect(() => { if (!newFor) setNewChoose(false); }, [newFor]);
  const [newBase, setNewBase] = useState("");
  // What a REJECTED create had typed in it, so reopening the form restores the
  // fields instead of handing back three empty boxes. Null for a fresh form.
  const [newDraft, setNewDraft] = useState<{ branch: string; name: string; base: string; provider: Harness; model?: string } | null>(null);
  // Places whose `new` is still running. Creating one takes seconds of network
  // and disk (git fetch, worktree add, materialize, tmux) and the nav had NO
  // representation of it, so the app read as hung — the whole complaint. Each
  // entry is one in-flight op; the id keeps two concurrent creates from
  // retiring each other's row, since the slug is only a guess until core
  // answers with the real one.
  const [pendingNew, setPendingNew] = useState<{ id: number; repo: string; label: string }[]>([]);
  const pendingSeq = useRef(0);
  // A picked folder that is not a repo yet, awaiting the `git init` offer.
  const [initAsk, setInitAsk] = useState<string | null>(null);
  /** The workspace a project arriving through a dialog goes into once it is
   *  registered — set only when the dialog was opened from that workspace's
   *  menu (`wsArrive`), null from the nav footer. One per dialog, so a clone
   *  still running is not retargeted by a dialog opened beside it. */
  const [initInto, setInitInto] = useState<string | null>(null);
  const [npInto, setNpInto] = useState<string | null>(null);
  const [cloneInto, setCloneInto] = useState<string | null>(null);
  // Phase 5: the plan's project a dialog was opened for (`planArrive`), with
  // what its fields start as.
  const [npSeed, setNpSeed] = useState<PlanSeed | null>(null);
  const [cloneSeed, setCloneSeed] = useState<PlanSeed | null>(null);
  // Add existing's confirm step (planning choice), and Clone's post-clone
  // planning line (owned-planning §2.3).
  const [addAsk, setAddAsk] = useState<{ dir: string; suggested: boolean; into: string | null; ask?: string } | null>(null);
  /** The workspace chat's project request a dialog was opened for (slice 3):
   *  answered `done` once that dialog's own work succeeds. */
  const [reqFor, setReqFor] = useState<{ ws: string; id: string } | null>(null);
  const [planHint, setPlanHint] = useState<{ root: string; name: string } | null>(null);
  const [ctx, setCtx] = useState<Ctx | null>(null);
  const [confirmRm, setConfirmRm] = useState<string | null>(null);
  // The armed Close needs one fact more than `confirmRm` can carry: WHICH tmux
  // session would die, as the BACKEND named it. It rides alongside the arm
  // rather than replacing it, so `confirmRm` stays the single register every
  // dismissal path already clears and this can never re-arm anything by itself
  // (it is only ever read while confirmRm holds the matching close key).
  const [closeSess, setCloseSess] = useState("");
  // Same float as `err`, other colour: something the user must be TOLD but that
  // nothing failed at (an armed kill that hit a session which had already been
  // replaced). A red banner for a question is what this whole path exists to
  // stop, so it does not share the error register.
  const [notice, setNotice] = useState("");
  /** Where a removed workspace's folder went. */
  const [wsMoved, setWsMoved] = useState<string | null>(null);
  const [codexInstallPrompt, setCodexInstallPrompt] = useState(false);
  const [agentSwitch, setAgentSwitch] = useState<AgentSwitch | null>(null);
  const [launchRefused, setLaunchRefused] = useState<LaunchRefused | null>(null);
  // Which topbar popover is open. One member since the Lifecycle ▾ popover left
  // — kept as a union rather than a boolean because the state machine (one
  // popover at a time, every dismissal path through closeMenu) is the point.
  const [menu, setMenu] = useState<"more" | null>(null);
  const [groupOpen, setGroupOpen] = useState<Record<string, boolean>>({});
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  // ── named workspaces (idea board phase 2, `workspaces.ts`) ──
  // `null` until the first `workspaces_list` answers, and for good when it
  // cannot (a remote window: the rows are console-only), which hides the
  // switch rather than offering a view that cannot load.
  const [wsList, setWsList] = useState<WsList | null>(null);
  // The workspace whose name is being edited inline, or "new" for the
  // "New workspace" field.
  const [wsNaming, setWsNaming] = useState<string | null>(null);
  // The workspace whose view the main area shows while no place is selected,
  // its tab, what `workspace_overview` answered for it, and the ideas folder's
  // documents (for its Link pickers).
  const ideaGone = useRef(new Set<string>());
  const [ideaHistory, setIdeaHistory] = useState(0);
  const [ideaOpen, setIdeaOpen] = useState<string | null>(null);
  const [wsOpen, setWsOpen] = useState<string | null>(null);
  const [wsOv, setWsOv] = useState<{ id: string; ov: Overview | null; error: string | null } | null>(null);
  const [ideaDocs, setIdeaDocs] = useState<DocLite[]>([]);
  /** The workspace card each place was last clicked in. This machine's own. */
  const [placeWsFrom, setPlaceWsFrom] = useState<Record<string, string>>(() => { try { return placeWsRead(window.localStorage.getItem(PLACE_WS_KEY)); } catch { return {}; } });
  const fromWs = useCallback((repo: string, slug: string, id: string | null) => setPlaceWsFrom((cur) => {
    const key = placeKey(repo, slug);
    if ((cur[key] ?? null) === id) return cur;
    const next = placeWsSet(cur, key, id);
    try { window.localStorage.setItem(PLACE_WS_KEY, JSON.stringify(next)); } catch { /* while the app runs, then */ }
    return next;
  }), []);
  /** A place's row carries the workspace card it is in; from All projects, none.
   *  Called in the row's own handler: setting state any earlier in the click (a
   *  capture handler) re-renders the nav under it, and the click is lost. */
  const fromRow = (el: Element, repo: string, slug: string) => fromWs(repo, slug, el.closest<HTMLElement>("[data-ws-id]")?.dataset.wsId ?? null);
  /** The card of the row a place's menu was opened on; undefined: not on a row. */
  const ctxCard = useRef<string | null | undefined>(undefined);
  /** The place menu was opened on a lane's ghost row (its Rename names that row). */
  const ctxGhost = useRef(false);
  /** Which of a place's workspace documents the dock shows. */
  const [dockDoc, setDockDoc] = useState<DockDoc>("memory");
  const [placeWsPick, setPlaceWsPick] = useState<{ x: number; y: number } | null>(null);
  /** Where each workspace was last seen, for the crumb's way back. */
  const wsWas = useRef<Record<string, NonNullable<Loc["ws"]>>>({});
  const [wsTab, setWsTab] = useState<WsTab>("overview");
  /** The idea each workspace's Ideas tab shows, while the app runs. */
  const [wsPick, setWsPick] = useState<Record<string, string>>({});
  // The document open in the main area (doc/MainDocument.tsx): what it is, and
  // the workspace and tab it is open in. One at a time.
  const [mainDoc, setMainDoc] = useState<MainDoc | null>(null);
  const mainDocApi = useRef<MainDocApi | null>(null);
  /** The one before it, for an open that is refused. */
  const docBefore = useRef<MainDoc | null>(null);
  /** The document that was floated to the Ideas window: a card stands in its
   *  place. Words, not a lock: opening it here as well is always possible. */
  const [floated, setFloated] = useState<(DocTarget & { title: string }) | null>(null);
  /** The open document's title while its text is saved nowhere. */
  const [docStuck, setDocStuck] = useState<string | null>(null);
  /** The memory file each workspace's Memory tab shows, and the trail of them. */
  const [wsTrail, setWsTrail] = useState<Record<string, Trail>>({});
  /** A change History was asked to show, from elsewhere. */
  const [memAt, setMemAt] = useState<{ ws: string; commit: string | null; n: number } | null>(null);
  /** The memory file that changed under its reader, and the ones whose "may edit
   *  this too" was heard, while the app runs. */
  const [memUnder, setMemUnder] = useState<{ ws: string; name: string; before: string; after: string } | null>(null);
  const [memHeard, setMemHeard] = useState<ReadonlySet<string>>(new Set());
  const [memBusy, setMemBusy] = useState(false);
  /** The chat each workspace has in its middle column, while the app runs. */
  const [wsChat, setWsChat] = useState<Record<string, string | null>>({});
  /** A chat being started in a workspace, and why it was refused. */
  const [wsStart, setWsStart] = useState<{ ws: string; why: string | null; tidy?: boolean } | null>(null);
  /** With room for one side alone, which one. */
  const [ideasTick, setIdeasTick] = useState(0);
  const [settings, setSettings] = useState<Settings>(DEFAULTS);
  // A persisted Off must suppress even the first usage request at startup.
  const [settingsReady, setSettingsReady] = useState(false);
  // The panel slice consumes this; a qualifying return carries its digest's since.
  const [leftOffReturn, setLeftOffReturn] = useState<{ since: number } | null>(null);
  const returningRef = useRef<ReturningState>({ lastActive: null, shownDay: null, lastPersisted: null });
  const returnEventRef = useRef<(event: ReturnEvent) => void>(() => {});
  const [activeProvider, setActiveProvider] = useState<Harness>(HARNESSES[0]);
  // Where Settings was asked to open. One state, never a boolean beside it:
  // `settingsOpen` is derived, so "the sheet is up" and "which section it went
  // to" cannot disagree. `{}`-with-no-cat is the ordinary ⌘, open.
  const [settingsAt, setSettingsAt] = useState<{ cat: CatId; focus?: string } | null>(null);
  /** ⌘F while Settings is the only dialog up: focus its header search. */
  const [settingsFindToken, setSettingsFindToken] = useState(0);
  const settingsOpen = settingsAt !== null;
  const openSettings = useCallback((at?: { cat: CatId; focus?: string }) => {
    setSettingsAt(at ?? { cat: "general" });
  }, []);
  // The remote-access notice and the device alerts live outside App
  // (EngineGate) and open Settings through this.
  useEffect(() => {
    setSettingsOpener((cat) => openSettings({ cat }));
    return () => setSettingsOpener(null);
  }, [openSettings]);
  // `deviceLabel` (provenance.ts) names devices from the Devices list: a new
  // list re-renders the place header that names them.
  useDeviceList();
  const [switchOpen, setSwitchOpen] = useState(false);
  const [termVersion, setTermVersion] = useState(0);
  const [termFocus, setTermFocus] = useState(0);
  // The chat view (settings.chat_view, a preview): a stored `agent_view` wins;
  // otherwise Claude/Codex/Kimi start on Chat and pi on Terminal. Only this
  // writes a choice. Gate the switch on `settingsReady`: before hydration the
  // default is only a guess, and its shallow stash would replace the whole
  // `place_panels` map.
  const setChatView = useCallback((key: string, provider: Harness, on: boolean) => {
    setSettings((prev) => {
      const next = withAgentView(prev, key, on ? "chat" : "terminal", provider);
      if (next !== prev && hydrated.current) saveSettings(next);
      return next;
    });
    // The hidden terminal must not keep the keyboard; the way back hands it over.
    if (on) {
      const a = document.activeElement;
      if (a instanceof HTMLElement && a.closest(".agent-term")) a.blur();
    } else setTermFocus((v) => v + 1);
  }, []);
  const [upd, setUpd] = useState<UpdateInfo | null>(null);
  const [sortOpen, setSortOpen] = useState(false);
  useEscape(() => setSortOpen(false), sortOpen);
  // ── nav drag & drop (see navdrag.ts for the gesture, dnd.ts for the rules) ──
  const navScrollRef = useRef<HTMLDivElement | null>(null);
  /** A row that has just been moved by a drag, lit for a moment. It is the only
   *  honest answer when a drop lands somewhere other than the group it was
   *  dropped on — which the derived tiers make routine. */
  const [flash, setFlash] = useState<{ repo: string; slug: string } | null>(null);
  /** A drag can change lifecycle with one slip of the wrist, and the row it
   *  moves may leave the visible tree entirely (a hidden tier, a collapsed
   *  group). The way back has to be one click, not a hunt. */
  const [undo, setUndo] = useState<
    { text: string; run: () => void } | null
  >(null);
  const [whatsNew, setWhatsNew] = useState<{ version: string; notes: string; manual?: boolean } | null>(null);
  const [projSheet, setProjSheet] = useState<string | null>(null);
  // Opened from "Repair / upgrade…" or the header's to-do badge: the sheet
  // brings its To do list into view.
  const [projSheetTodo, setProjSheetTodo] = useState(false);
  /** The per-place status check (right-click → Status check…, or the topbar ⋯).
   *  Holds `{repo, slug}` rather than a Place: the 3s refresh swaps every Place
   *  object, and the sheet re-fetches its own report anyway. */
  const [statusSheet, setStatusSheet] = useState<{ repo: string; slug: string } | null>(null);
  // ── sync ──
  // Cached per project, refreshed when the context menu OPENS (one cheap
  // backend call) and again after an apply, so the menu can name the hub it
  // would use and grey itself out when there is none.
  const [syncStatus, setSyncStatus] = useState<Record<string, SyncStatusView>>({});
  /** The https home of each project's origin remote, keyed by root — `null`
   *  once read and found absent, missing until read. One `git remote get-url`
   *  per project, on selection and on the project menu opening (a remote is
   *  added once and rarely changes, but "rarely" is not "never", so it is
   *  re-read at those two moments rather than cached for the app's life). The
   *  topbar link renders only from this: a link that has to say "no remote"
   *  when clicked is worse than no link. */
  const [remoteBase, setRemoteBase] = useState<Record<string, string | null>>({});
  const loadRemote = useCallback(async (root: string): Promise<string | null> => {
    const base = await invoke<string | null>("remote_url", { repo: root });
    setRemoteBase((m) => (m[root] === base ? m : { ...m, [root]: base }));
    return base;
  }, []);
  /** `adopt` non-null ⇒ an IMPORT: there is no local root yet, so `root` is ""
   *  and the backend is addressed by hub NAME instead. */
  const [sync, setSync] = useState<{ root: string; dir: SyncDir; adopt: Adopt | null; hub: string | null; back: boolean } | null>(null);
  const [syncPrev, setSyncPrev] = useState<SyncPreview | null>(null);
  const [syncLoading, setSyncLoading] = useState(false);
  const [syncBusy, setSyncBusy] = useState(false);
  const [syncErr, setSyncErr] = useState("");
  const [syncDone, setSyncDone] = useState("");
  /** Live sessions the user has been SHOWN. Seeded from the preview, replaced by
   *  the fresher list an apply answers with — confirming is only consent to what
   *  is on screen. */
  const [syncLive, setSyncLive] = useState<string[]>([]);
  /** Rebuild after a pull. NOT persisted, unlike the sessions checkbox: running
   *  a build command is an act with a cost, and consent to it belongs to the one
   *  transfer you ticked it for. Reset on every open. */
  const [syncInstall, setSyncInstall] = useState(false);
  /** The last Channel sample of a running apply. Lives HERE, not in the modal:
   *  the modal is re-rendered by every 3s refresh tick while a transfer runs, and
   *  state that far down would be at the mercy of any remount. */
  const [syncProg, setSyncProg] = useState<SyncProgressEvt | null>(null);
  /** The New-project dialog (name + location). Separate from `initAsk`, which
   *  is the OFFER made when an added folder turns out not to be a repo — this
   *  one is the deliberate act, and it creates the folder too. */
  const [npOpen, setNpOpen] = useState(false);
  const [npBusy, setNpBusy] = useState(false);
  const [npErr, setNpErr] = useState("");
  /** "Clone from URL…". `cloneId` is non-null while a clone runs — the id
   *  `clone_cancel` addresses — and the dialog cannot be closed until it ends. */
  const [cloneOpen, setCloneOpen] = useState(false);
  const [cloneId, setCloneId] = useState<string | null>(null);
  const [cloneCancelling, setCloneCancelling] = useState(false);
  const [cloneProg, setCloneProg] = useState<CloneProgress | null>(null);
  const [cloneErr, setCloneErr] = useState("");
  const [cloneNote, setCloneNote] = useState("");
  /** The remove-worktree confirmation. Identified by `repo`+`slug` rather than
   *  by holding the `Place`: the 3s refresh replaces every Place object, and a
   *  captured one would go stale while the dialog sits open — the render looks
   *  it up fresh, so the risks it lists stay true. */
  const [rm, setRm] = useState<{ repo: string; slug: string } | null>(null);
  const [rmBusy, setRmBusy] = useState(false);
  const [rmErr, setRmErr] = useState("");
  /** Removing a PROJECT whose places have live sessions (RemoveProjectDialog):
   *  the list core gave when the remove was confirmed. */
  const [rmProj, setRmProj] = useState<{ root: string; name: string; sessions: LiveSession[] } | null>(null);
  const [rmProjBusy, setRmProjBusy] = useState(false);
  const [rmProjErr, setRmProjErr] = useState("");
  /** The hub dashboard (workspace-level, no project — reachable with an empty
   *  workspace). `hubDash` is also the single sync's selector data. */
  const [hubsOpen, setHubsOpen] = useState(false);
  const [hubDash, setHubDash] = useState<HubDash | null>(null);
  const [hubLoading, setHubLoading] = useState(false);
  const [hubErr, setHubErr] = useState("");
  const [hubSel, setHubSel] = useState<Set<string>>(new Set());
  /** Many projects × many hubs (BatchSyncModal). `back` = return to the
   *  dashboard when it closes. */
  const [batch, setBatch] = useState<{ dir: SyncDir; items: SyncItem[]; pushHubs: string[]; pullFrom: Record<string, string>; back: boolean } | null>(null);
  const [batchRows, setBatchRows] = useState<BatchRow[] | null>(null);
  const [batchLoading, setBatchLoading] = useState(false);
  const [batchErr, setBatchErr] = useState("");
  const [batchBusy, setBatchBusy] = useState(false);
  const [batchDone, setBatchDone] = useState(false);
  const [batchStates, setBatchStates] = useState<Record<number, BatchEvt>>({});
  // Per-project doctor state. Structurally identical to busyPaths/waitingPaths
  // (the house pattern for row decoration that is NOT in the snapshot) —
  // deliberately outside `Place`, because `Place.stack` is reserved for the infra
  // phase and putting drift on the hot path would mean a filesystem probe inside
  // every 3s poll.
  //
  // `slugs` decorates ROWS (place-attached findings only). `issues` is the
  // project-level count and includes placeless findings, so it matches the
  // sheet's Health badge exactly. `error` is set when doctor could not run at
  // all — and when that happens `slugs`/`issues` are LEFT AS THEY WERE (see
  // takeReport): an unreadable config is the most broken a project gets, and the
  // one thing it must not do is quietly undecorate everything.
  const [health, setHealth] = useState<Record<string, ProjectHealth>>({});
  // What `worktrees init` would suggest per project (§9's nudge). Probed ONCE per
  // project — it walks the checkout, so it is not poll-path work either.
  const [suggest, setSuggest] = useState<Record<string, InitSuggestion>>({});
  // `worktrees agent-setup status` per project — half of each project's
  // to-do count (`projectTodos`, with `health`). Rides the same 5-minute sweep
  // as `suggest`: it reads the default-branch ref, which a merge or a pull
  // moves from OUTSIDE the app.
  const [agentSetup, setAgentSetup] = useState<Record<string, AgentSetupStatus>>({});
  // Badge = actionable updates. CLI via the pinned-tag installer; the app via
  // tauri-plugin-updater (signed bundles) — both one click in Settings now.
  const cliStale = !!(upd?.latest && upd.cli_version && vnewer(upd.latest, upd.cli_version));
  const cliMissing = !!(upd?.latest && !upd.cli_version);
  const appStale = !!(upd?.latest && vnewer(upd.latest, upd.app_version));
  const updateAvail = cliStale || cliMissing || appStale || !!upd?.harnesses?.some((h) => h.update_available);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const navRef = useRef<HTMLElement | null>(null);

  // ── per-place panel state ────────────────────────────────────────────────
  // A space owns its dock: what is open, which tab, how wide. `settings` holds
  // the LAST-USED values (the seed a never-visited place inherits), and
  // `place_panels[key]` overrides them for a place you have set up before.
  // `eff` is what the UI must READ everywhere the dock is concerned — reading
  // `settings.dock_*` directly is the bug this indirection exists to prevent.
  const selKey = sel ? placeKey(sel.repo, sel.slug) : null;
  // (`eff`, what the UI reads, is declared below `dockEligible`: in a
  // workspace's view the dock's record is the workspace's.)
  // The selected place, for callbacks that must stay dependency-free (see
  // `toggleDock`, registered once in the keydown effect).
  const selRef = useRef(sel);
  selRef.current = sel;
  // The workspace whose view owns the dock while no place is selected
  // (`wsDock` below), for `updatePanels`, which reads it as it reads `selRef`.
  const wsDockRef = useRef<string | null>(null);
  // Settings as they are RIGHT NOW, for an effect that must NOT re-run when
  // they change. The file restore below is exactly that: its trigger is a place
  // switch, and a dependency on `settings` would re-fire it on every unrelated
  // toggle — reopening a file the user had just navigated away from.
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  // Bumped once, when persisted settings land. The restore needs it because a
  // place can be selected before `loadSettings` resolves (the layout effect
  // awaits an invoke), and reading `files_open` in that window reads DEFAULTS'
  // empty record — a silent "nothing to restore" that is simply wrong.
  const [hydratedTick, setHydratedTick] = useState(0);

  // rename-in-place for the header name. Transient, and reset on a place switch
  // like dockFile below — a half-typed name must not follow you somewhere else.
  const [renaming, setRenaming] = useState(false);
  // rename-in-place for a NAV row (rowname.ts): a lane, or a workspace chat.
  // `ghost`: the field is in a lane's ghost row, where its menu was opened,
  // not in the real row (both can be drawn at once, and two fields would
  // fight over focus).
  const [navNaming, setNavNaming] = useState<
    { kind: "place"; repo: string; slug: string; ghost: boolean } | { kind: "chat"; ws: string; conv: string } | null
  >(null);
  /** F2: rename what is on screen. Read through a ref by the key handler. */
  const renameKey = useRef<() => boolean>(() => false);

  // right dock: which file the Files tab is viewing (null = none). Reset per
  // place, then restored from `files_open` by the effect below the reset.
  const [dockFile, setDockFile] = useState<string | null>(null);
  // …and the line it was opened AT, if any (a ⌘-clicked `ops.rs:1022`, an
  // agent's `show_doc {line}`). `seq` makes a second click on the same line a
  // NEW request — the viewer re-scrolls to it even if you scrolled away.
  const [dockAt, setDockAt] = useState<DockAt | null>(null);
  const dockAtSeq = useRef(0);
  /** Bumped by every `openDockFile`; the Files tree reveals the open file on
   *  each bump (and on every change of `dockFile`, which covers the restore). */
  const [revealToken, setRevealToken] = useState(0);
  // What the viewer shows RIGHT NOW, for the async restore below: it must not
  // land on top of a file opened while it was in flight.
  const dockFileRef = useRef(dockFile);
  dockFileRef.current = dockFile;
  // Reading mode (⌘⇧E): the open file takes over the main pane. Closed by a
  // place switch or by the file going away — an overlay with nothing under it
  // would hide the terminal for no reason.
  const [reading, setReading] = useState(false);
  useEffect(() => { setDockFile(null); setDockAt(null); setReading(false); setRenaming(false); }, [sel?.repo, sel?.slug]);
  /** Reopen whatever this place was last viewing (`files_open`).
   *
   *  SEPARATE from the reset above, and deliberately so: the reset must stay
   *  keyed on the place alone, while this also has to re-run when hydration
   *  lands. Folding them together would mean either resetting the viewer on
   *  every hydration or never restoring for a place selected before it.
   *
   *  The path is VALIDATED first. A remembered file can be deleted, renamed,
   *  gitignored or left behind by a branch switch between visits, and
   *  `FileView` routes a failed `read_file` straight to the error banner — so
   *  restoring optimistically would punish the ordinary act of deleting a file
   *  you once had open. `file_readable` answers false rather than erroring, and
   *  a false simply leaves the viewer empty. `reading` (⌘⇧E) deliberately does
   *  NOT come back with it: a full-pane overlay on arrival hides the terminal
   *  you just navigated to.
   *
   *  `alive` covers A→B→A faster than a stat: without it the first place's
   *  answer lands last and reopens ITS file over the one you are now in. */
  useEffect(() => {
    if (!sel) return;
    const key = placeKey(sel.repo, sel.slug);
    const remembered = settingsRef.current.files_open?.[key];
    if (!remembered) return; // no invoke at all for the common case
    const at = settingsRef.current.files_open_at?.[key];
    // History is putting an entry back here, and the entry decides what the
    // viewer shows — including nothing. Asked NOW, not in the `.then`: the
    // parked entry is consumed in this same commit, long before the stat
    // answers.
    const parked = navPendingRef.current;
    if (parked?.place && parked.place.repo === sel.repo && parked.place.slug === sel.slug) return;
    let alive = true;
    invoke<boolean>("file_readable", { path: remembered })
      .then((ok) => {
        // `dockFileRef`: something was opened while `file_readable` was in
        // flight — an agent's `show_doc` or a ⌘-click in the first second
        // after launch, before hydration's re-run of this effect resolved —
        // and an explicit open outranks a remembered one. Without it the
        // restore landed last and replaced the file just asked for (seen in
        // the harness: a `showDoc` at reload + 1.2s showed DESIGN.md).
        if (!alive || !ok || dockFileRef.current) return;
        navAmend.current = true; // the app reopened it, you did not: refine this visit
        setDockFile(remembered);
        // The marked line comes back with its file — it is part of what you
        // were looking at, the same as the dock's tab or width.
        setDockAt(at ? { line: at.line, col: at.col, seq: ++dockAtSeq.current } : null);
      })
      .catch(() => { /* a restore is best-effort — never a banner */ });
    return () => { alive = false; };
  }, [sel?.repo, sel?.slug, hydratedTick]);
  useEffect(() => { if (!dockFile) setReading(false); }, [dockFile]);
  // The file the Plan tab is showing, reported UP by `PlanPane` so the dock
  // header's "open" button can hand it to the Files tab. Null while the tab is
  // not mounted (the pane clears it on unmount) or the place has no plan.
  const [planPath, setPlanPath] = useState<string | null>(null);
  // ⌘⇧T bumps this → the dock's Terminal tab adds a shell (if mounted/visible).
  const [newTermToken, setNewTermToken] = useState(0);
  // ⌘F — which surface owns the find bar. Exactly ONE at a time app-wide: the
  // file side paints through the global CSS highlight registry, so two live
  // bars would overwrite each other's hits, and a bar left open behind the
  // reader would be highlighting a file nobody can see.
  const [findOn, setFindOn] = useState<null | Surface>(null);
  // bumps on every ⌘F so a second press re-focuses and selects the field
  const [findToken, setFindToken] = useState(0);
  const closeFind = useCallback(() => setFindOn(null), []);
  // Which surface the user last interacted with — see findTarget.
  //
  // Deliberately NOT `focusin`: every terminal calls `term.focus()` when it
  // mounts, so a focus-based rule is decided by mount order rather than by the
  // user — open the dock's Terminal tab and it takes ⌘F away from the pane you
  // are actually working in. Pointer and key events are things the user did.
  // Capture phase so the mark is already right when the app's own keydown
  // handler (a bubble-phase listener on the same window) reads it.
  const lastSurface = useRef<Surface>("main");
  useEffect(() => {
    const mark = (e: Event) => {
      returnEventRef.current("input");
      const t = e.target;
      if (!(t instanceof Element)) return;
      if (t.closest(".reading")) lastSurface.current = "read";
      else if (t.closest(".dock-lower")) lastSurface.current = "lower";
      else if (t.closest(".dock")) lastSurface.current = "dock";
      else if (t.closest(".main")) lastSurface.current = "main";
    };
    window.addEventListener("pointerdown", mark, true);
    window.addEventListener("keydown", mark, true);
    return () => {
      window.removeEventListener("pointerdown", mark, true);
      window.removeEventListener("keydown", mark, true);
    };
  }, []);
  // ── local usage metrics ───────────────────────────────────────────────────
  // What gets clicked, and where the hours go — see usage.ts for the rule that
  // decides what may be recorded (fixed control keys and a fixed surface enum,
  // never a place, a path or anything typed). Installed ONCE, from an effect
  // that runs after the `lastSurface` one above and after every child has
  // mounted, so its keydown listener sees `defaultPrevented` already set by
  // App's own chord handler.
  useEffect(() => installUsage(), []);
  // The surfaces a pointer never lands on: opening Settings, entering reading
  // mode and going Home are state changes, not clicks on a box that identifies
  // them. Everything else is resolved from the pointerdown target.
  useEffect(() => {
    if (settingsOpen) setSurface("settings");
    else if (reading) setSurface("read");
    else if (!sel) setSurface("home");
    else setSurface("main");
  }, [settingsOpen, reading, sel]);
  // ⌘A — select the FILE, not the app.
  //
  // Not a keydown handler, and it cannot be one: `lib.rs` never calls `menu()`,
  // so Tauri installs its default macOS menu (tauri/src/menu/menu.rs:225) whose
  // Edit ▸ Select All owns ⌘A as an NSMenu key equivalent — macOS resolves
  // those in `performKeyEquivalent`, BEFORE the web view's first responder sees
  // a key at all, so no JS keydown ever fires for the chord. What arrives is
  // `selectAll:`, and WebKit answers it with `FrameSelection::selectAll()`,
  // which dispatches a CANCELABLE `selectstart` on `document.body` and bails if
  // it is prevented. That event is the only hook there is. Left alone, ⌘A
  // selected the sidebar, the header and the status bar: 1199 characters of
  // chrome starting "Home / PLACES / …", against 298 of the open file.
  //
  // A drag selection dispatches `selectstart` too, but on the node it started
  // from — and `#root` covers the body, so a real drag can never start there.
  // `document.body` therefore isolates the document-wide case on its own.
  useEffect(() => {
    const onSelectStart = (e: Event) => {
      if (e.target !== document.body) return;
      // Under a sheet or dialog, leave the chord exactly as it was. Redirecting
      // it would select a file the user cannot currently see, and the text they
      // ARE looking at (Settings ▸ Logs is the one people copy from) is not in
      // a `.viewer-body`. This does NOT scope the selection to the sheet — it
      // keeps the pre-existing document-wide default, which is the lesser wrong
      // of the two. Every modal in the app wraps itself in `.scrim`.
      if (document.querySelector(".scrim")) return;
      // Reading mode is the top surface when it is open, so it wins the file.
      const body = document.querySelector(".reading .viewer-body")
        ?? document.querySelector(".dock .viewer-body");
      // No file open: nothing to scope to. Still worth swallowing — selecting
      // the chrome is not a thing anyone asked for.
      if (!body) { e.preventDefault(); return; }
      const sel = window.getSelection();
      if (!sel) return;
      e.preventDefault();
      const range = document.createRange();
      // One root covers source, markdown preview AND the diff: both line-number
      // gutters (`.code-gutter`, `.diff-grid .dg`) already carry
      // `user-select: none`, so nothing drags "1 2 3 …" down the left of the
      // copy (verified: selecting the body yields exactly the `.code-text`
      // length).
      range.selectNodeContents(body);
      sel.removeAllRanges();
      sel.addRange(range);
    };
    document.addEventListener("selectstart", onSelectStart, true);
    return () => document.removeEventListener("selectstart", onSelectStart, true);
  }, []);
  // bumps on places:changed → the dock's file viewer re-reads from disk when clean.
  const [placesToken, setPlacesToken] = useState(0);
  const leftOffOn = leftOffBeta(settings);
  returnEventRef.current = (event) => {
    if (!settingsReady || !leftOffOn) return;
    const now = Date.now();
    const date = new Date(now);
    const today = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
    const since = returningRef.current.lastActive;
    const step = reduceReturning(returningRef.current, event, now, today);
    returningRef.current = step.state;
    if (step.isReturn && since !== null) {
      setLeftOffReturn((current) => current?.since === since ? current : { since });
    }
    if (step.persist) {
      const next: Settings = {
        ...settingsRef.current,
        left_off_last_active: step.state.lastActive ?? undefined,
        left_off_shown_day: step.state.shownDay ?? undefined,
      };
      settingsRef.current = next;
      setSettings(next);
      // In particular, do not defer this behind a React state updater: the
      // beforeunload handler must issue the write before the page goes away.
      if (event === "unload") saveSettingsNow(next);
      else saveSettings(next);
    }
  };
  useEffect(() => {
    if (!settingsReady || !leftOffOn) return;
    const onFocus = () => returnEventRef.current("focus");
    const onUnload = () => returnEventRef.current("unload");
    window.addEventListener("focus", onFocus);
    window.addEventListener("beforeunload", onUnload);
    // A relaunched app may already be visible and focused, with no later event
    // to deliver the return. A hidden launch waits for its real visible event.
    if (document.visibilityState !== "hidden") returnEventRef.current("visible");
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("beforeunload", onUnload);
    };
  }, [settingsReady, leftOffOn]);
  useEffect(() => {
    if (!leftOffOn && leftOffReturn !== null) setLeftOffReturn(null);
  }, [leftOffOn, leftOffReturn]);
  // Gates every periodic cost in the app — see useWindowAwake. Only the
  // visibility half is wanted here: cursor blink is the one thing that follows
  // FOCUS, and it is wired inside TerminalPane where the terminals live.
  const { pageVisible } = useWindowAwake((visible) => returnEventRef.current(visible ? "visible" : "hidden"));

  // every surfaced error also lands in the app log (Settings → Logs)
  const fail = useCallback((e: unknown) => {
    // While the engine is gone every call fails for that one reason, which the
    // engine banner (EngineGate) already says — and the log it would go to is
    // the engine's. A toast per failed poll would only bury the banner.
    if (engineState().kind !== "up") return;
    const m = String(e);
    setErr(m);
    invoke("log_event", { level: "error", msg: m }).catch(() => {});
  }, []);
  // Settings → General → Beta features (beta.ts): the Ideas window and named
  // workspaces. Every surface of either asks THIS, never the settings key.
  const ideasOn = ideasBeta(settings);
  // Workspace chats and memory (beta), its own switch. The workspace view is
  // drawn with either on; its parts each ask their own (wsview.ts).
  const wsChatsOn = workspaceChatsBeta(settings);
  const frameOn = wsFrameOn({ ideas: ideasOn, chats: wsChatsOn });
  // Group chat (beta): every surface of it in this window asks this, and the
  // ones outside App (main.tsx's guest connections, RemoteLayer) hear it
  // through betaLive. Off until the settings load, like every switch.
  const groupChatOn = groupChatBeta(settings);
  useEffect(() => publishGroupChat(groupChatOn), [groupChatOn]);
  // *Share this session…* (group chat start design A, F10): offered where the
  // lane's bar would offer *Share with…*, and Home's *Join with a link…*.
  const shareStart = useShareStart();
  const [joining, setJoining] = useState(false);
  // The places with a live Claude or Codex, for the corner's share requests
  // (laneLive.ts): a request for a place with no live session says so.
  useEffect(() => {
    if (!ws || !groupChatOn) return;
    publishLanes(ws.projects.flatMap((pv) => (pv.snapshot?.places ?? [])
      .filter((p) => liveAgents(p.agent_sessions).some((h) => h === "claude" || h === "codex"))
      .map((p) => [pv.root, p.slug] as const)));
  }, [ws, groupChatOn]);
  // Turning it off closes an Ideas window that is open (a shim command, which
  // closes it the way its own close button does, so winstate records it shut
  // and the next launch does not bring it back). Only on a change seen in
  // this session: at launch the flag is simply off, and the debug-only
  // WORKTREES_OPEN_COMPANION window must stay up.
  const ideasWas = useRef<boolean | null>(null);
  useEffect(() => {
    if (!settingsReady) return;
    const was = ideasWas.current;
    ideasWas.current = ideasOn;
    if (was === true && !ideasOn) {
      invoke("close_companion").catch((e) => invoke("log_event", { level: "warn", msg: `beta: could not close the Ideas window: ${String(e)}` }).catch(() => {}));
    }
  }, [settingsReady, ideasOn]);
  // Its menu items (File → New Idea, Window → Ideas) are there only while the
  // beta is on.
  useEffect(() => {
    if (settingsReady) invoke("menu_ideas", { on: ideasOn }).catch((e) => invoke("log_event", { level: "warn", msg: `menu: ${String(e)}` }).catch(() => {}));
  }, [settingsReady, ideasOn]);
  // The Ideas companion window (the rail's lightbulb, ⌘⇧I). A shim command,
  // so it works while the engine is down too — which is why its failure is
  // shown here rather than through `fail`, which stays quiet then.
  const openIdeas = useCallback(() => {
    invoke("open_companion").catch((e) => setErr(`Could not open the Ideas window: ${String(e)}`));
  }, []);
  // The engine came back (a Reconnect: `gen` counts connections, 1 is the
  // first). What it knows may have moved on while this page could not hear it —
  // a new serve, places opened elsewhere — so re-pull as `places:changed` would.
  // Terminals re-attach on their own: `gen` is in their keys.
  const engineGen = useEngine().gen;

  // ONE poller for the Claude plan bars, whichever of the three hosts is
  // showing them (Settings → Appearance → Usage meter). It lives up here rather
  // than inside the meter because the placement setting decides where the meter
  // MOUNTS, and a poller that moved with it would refetch on every change of
  // mind — and because "off" has to reach the effect, not just the render.
  const usage = useUsage(settingsReady && settings.usage_place !== "off", settings.usage_claude, settings.usage_codex, settings.usage_kimi, pageVisible, fail);
  // Claude's own service status. Polled independently of the usage endpoint —
  // they fail for different reasons, and a machine with no Claude Code
  // credentials (no bars at all) still wants to be told the API is down.
  const claudeStatus = useClaudeStatus(settings.usage_place !== "off", pageVisible, fail);
  // The selected project's pull requests (prs.ts). ONE poller for the header
  // chip, the dock tab and the rail badge, for the same reason as `usage`
  // above: the tab mounting must not be what decides whether `gh` runs, and
  // "off" (Settings → Behavior) has to reach the effect, not just the render.
  // Places go in with their CURRENT branches; the backend maps, we draw.
  const prPlaces = useMemo(
    () => (ws?.projects.find((pv) => pv.root === sel?.repo)?.snapshot?.places ?? EMPTY_PLACES)
      // detached HEAD (null) is no branch, so no PR
      .filter((p) => !!p.branch).map((p) => ({ slug: p.slug, branch: p.branch! })),
    [ws, sel?.repo],
  );
  const prs = useProjectPrs(settingsReady && settings.pull_requests, sel?.repo ?? null, prPlaces, pageVisible, fail);
  const prsOn = prsShown(prs.reply);
  // The rail can only badge a tile that EXISTS. No usage data, no tile — so the
  // indicator falls back to the window-wide strip rather than inventing a rail
  // icon that appears mid-incident, which is the one thing the rail must not do
  // (it would change length exactly when you are confused about why Claude
  // stopped answering).
  const statusOnTile = settings.usage_place === "rail" && usage.info ? claudeStatus : null;
  // While remote access is on, the bottom bar says so (§4.1), on a place and
  // on Home alike. Which bar is `remoteNoticeHost`'s, beside the chip's.
  const remoteNotice = useRemoteNotice();

  // The message a FAILED refresh put in the banner, so a later successful one can
  // retract it — and ONLY it. A blanket clear here is not an option: refresh also
  // runs on every "places:changed" event, so it would wipe whatever the command
  // that caused the change had just reported (runCmd, below). That is every
  // "the op ran and said no" message the app has — a dirty-remove refusal, a
  // branch collision, a shadowed file on relink — and silence is the bug this
  // whole surface exists to fix.
  const refreshErr = useRef("");
  // Serialized last snapshot, for the no-change bail below.
  const lastSnap = useRef("");
  // Start-order ticket for the read below. Eight call sites fire `refresh()` —
  // the mount effect, mutate, runCmd, the "places:changed" listener, the
  // visible-edge catch-up, reloadFiles, the tmux re-check and onConfigWritten —
  // none of them awaiting each other, so several `list_workspace` sweeps can be
  // in flight at once and they do NOT resolve in the order they started (each
  // is seconds of git fan-out whose duration
  // depends on which project it hit). Without a ticket the LAST to RESOLVE wins:
  // a sweep that snapshotted the store BEFORE a declared write lands after the
  // write's own refresh and puts the pre-write value back. That is the renamed
  // place reverting to its slug in the nav.
  const refreshSeq = useRef(0);
  // The newest ticket that has already SPOKEN. The test is `older than what has
  // landed`, not `not the newest issued`: a read only has to outrank what is on
  // screen, and gating on the newest ISSUED ticket instead would discard every
  // read that completes while another is in flight — during a burst of refreshes
  // (the Refresh button, a run of edits, a workspace whose sweep outlasts the
  // next trigger) that is every one of them, and the tree stops updating until
  // the burst ends. Each read carries a view at least as new as the one before
  // it, so letting them land in ticket order is both safe and live.
  const refreshDone = useRef(0);
  const refresh = useCallback(async () => {
    const seq = ++refreshSeq.current;
    try {
      const w = await invoke<Workspace>("list_workspace");
      // A read that a NEWER one already spoke for is history, not news — its
      // snapshot predates that one's by construction. Dropping it here is what
      // stops a pre-write sweep from putting the old value back.
      if (seq < refreshDone.current) return;
      refreshDone.current = seq;
      // Read the claim into a local FIRST: the updater below runs when React gets
      // to it, by which time the ref would already be cleared and every message
      // would look like someone else's.
      const stale = refreshErr.current;
      refreshErr.current = "";
      if (stale) setErr((e) => (e === stale ? "" : e));
      // An idle poll returns a BYTE-IDENTICAL workspace, and the backend forces
      // one every 30s whether or not anything moved. Replacing `ws` anyway gave
      // it a fresh identity and re-rendered the whole tree for no change at all
      // — forever, in the background, on battery. Compare and bail.
      const snap = JSON.stringify(w);
      if (snap === lastSnap.current) return;
      lastSnap.current = snap;
      setWs(w);
    } catch (e) {
      // Same rule for failures: a superseded read must not banner an error that
      // a newer, successful sweep has already disproved. A FAILED read does not
      // advance `refreshDone` — it spoke for nothing.
      if (seq < refreshDone.current) return;
      refreshErr.current = String(e); // same text fail() shows
      fail(e);
      return false;
    }
  }, []);
  /** The ONLY other way `ws` may be replaced. `lastSnap` is the dedupe's record
   * of what `ws` currently holds; a bare `setWs` leaves the two describing
   * different things, and a later refresh that happens to match `lastSnap` would
   * then bail while `ws` still held the stale value — permanently, because the
   * snapshot is stable at that point. Commands that mutate the workspace and get
   * a fresh one back go through here.
   *
   * It also OUTRANKS every read still in flight. The workspace here came back
   * from the command that changed things, so it is newer than any sweep that
   * started before it — without the bump, a read issued before `remove_project`
   * resolves after it and puts the removed project back. */
  const commitWs = useCallback((w: Workspace) => {
    refreshDone.current = ++refreshSeq.current;
    lastSnap.current = JSON.stringify(w);
    setWs(w);
  }, []);
  useEffect(() => { refresh(); }, [refresh]);

  // ── tmux presence ──
  // Optimistic default: assume present until the probe says otherwise, so the
  // banner never flashes on a machine that has tmux. Re-check re-resolves the
  // GUI PATH backend-side (it is resolved once at startup), which is the only
  // way a tmux installed while the app was open becomes visible without a
  // restart — so a successful one also re-pulls the workspace, otherwise every
  // place would keep showing the dead session it was last polled with.
  const [tmuxOk, setTmuxOk] = useState(true);
  useEffect(() => {
    invoke<boolean>("tmux_check", { refresh: false }).then(setTmuxOk).catch(fail);
  }, [fail]);
  // Is the worktrees MCP server wired into claude? Probed ONCE at startup and
  // re-read only after an install, never polled: it parses ~/.claude.json (see
  // `mcpsetup`), and nothing outside this app's own buttons changes it in a way
  // that has to be noticed mid-session — a server added from a terminal is
  // picked up on the next launch, which is also when claude would load it.
  //
  // A failure is swallowed rather than routed through `fail()`. This is a
  // suggestion, and an error toast on launch for a machine that has no
  // ~/.claude.json at all (the common case for a brand-new install, which is
  // exactly who this feature is for) would be the app's first word.
  const [mcpStatus, setMcpStatus] = useState<McpStatus | null>(null);
  useEffect(() => {
    invoke<McpStatus>("mcp_status", { repo: null }).then(setMcpStatus).catch(() => setMcpStatus(null));
  }, []);
  // The two Codex offers' inputs, probed the same way and for the same reason
  // (once, at startup, failures swallowed). Both are MACHINE facts: neither is
  // read from a project, so neither offer can grow a project precondition.
  const [codexMcp, setCodexMcp] = useState<CodexMcpStatus | null>(null);
  const [userSkills, setUserSkills] = useState<UserSkill[] | null>(null);
  const [piMcp, setPiMcp] = useState<PiMcpStatus | null>(null);
  const [kimiMcp, setKimiMcp] = useState<KimiMcpStatus | null>(null);
  // Agent guidance (agent-guidance §4.5): machine-level as well — it reads the
  // worktrees settings file and which agents are installed, never a project.
  const [guidance, setGuidance] = useState<GuidanceStatus | null>(null);
  // Cross-project reach (cross-project P1b): the user's level and the
  // registered projects. Machine-level — the offer's input, the Settings
  // section's state, and what the nav drag consults before a foreign drop.
  const [crossProject, setCrossProject] = useState<CrossProjectStatus | null>(null);
  // Owned planning (owned-planning §2): the global default, each project's
  // level, and the plan hook's CLI version beside the app's. Machine-level —
  // the `planning` offer's input, Settings → Planning's state, the Add dialogs'
  // default and the Plan tab's version warning.
  const [planning, setPlanning] = useState<PlanningStatus | null>(null);
  // Re-read when the SET of projects changes (added, removed, reordered in the
  // app): the drag consults it for names and `private`, and a project added
  // a moment ago must not read as unregistered.
  const projectRoots = ws?.projects.map((p) => p.root).join("\n") ?? "";
  useEffect(() => {
    if (!projectRoots) return;
    invoke<CrossProjectStatus>("cross_project_status").then(setCrossProject).catch(() => {});
    invoke<PlanningStatus>("planning_status").then(setPlanning).catch(() => {});
  }, [projectRoots]);
  useEffect(() => {
    invoke<CrossProjectStatus>("cross_project_status").then(setCrossProject).catch(() => setCrossProject(null));
    invoke<PlanningStatus>("planning_status").then(setPlanning).catch(() => setPlanning(null));
    invoke<CodexMcpStatus>("codex_mcp_status").then(setCodexMcp).catch(() => setCodexMcp(null));
    invoke<PiMcpStatus>("pi_mcp_status").then(setPiMcp).catch(() => setPiMcp(null));
    invoke<KimiMcpStatus>("kimi_mcp_status").then(setKimiMcp).catch(() => setKimiMcp(null));
    invoke<UserSkill[]>("agent_user_skills").then(setUserSkills).catch(() => setUserSkills(null));
    invoke<GuidanceStatus>("agent_guidance_status").then(setGuidance).catch(() => setGuidance(null));
  }, []);

  // Offers: things set up nowhere, listed in the release notes and counted by
  // the dock rail's sparkles button until taken or silenced. Derived — no surface computes its own
  // answer, which is how the Home card and the Settings panel came to disagree
  // about whether there was anything to say.
  const offers = useMemo(
    () => pendingOffers({ mcp: mcpStatus, codexMcp, piMcp, kimiMcp, userSkills, guidance, crossProject, planning }, settings.offers_dismissed ?? {}),
    [mcpStatus, codexMcp, piMcp, kimiMcp, userSkills, guidance, crossProject, planning, settings.offers_dismissed],
  );
  const takeOffer = useCallback((o: Offer) => {
    setSettingsAt(o.to);
  }, []);
  // The FUNCTIONAL form, which `updateSettings`' own docstring requires for a
  // record-keyed patch: built from a captured `settings`, a second offer
  // silenced from another surface in the same tick would be erased by whatever
  // this closure last saw, and the loss reaches disk (ui-state.json is saved
  // whole). Safe today with one offer id; not safe by construction, which is
  // the part that rots.
  const silenceOffer = useCallback((o: Offer) => {
    updateSettings((prev) => ({ offers_dismissed: dismissPatch(o, prev.offers_dismissed ?? {}) }));
  }, []);
  // The MCP offer specifically, for Settings → Claude's "stop suggesting this".
  const mcpOffer = offers.find((o) => o.id === "mcp-server") ?? null;
  const codexMcpOffer = offers.find((o) => o.id === "codex-mcp") ?? null;
  const skillsOffer = offers.find((o) => o.id === "codex-skills") ?? null;
  const piMcpOffer = offers.find((o) => o.id === "pi-mcp") ?? null;
  const kimiMcpOffer = offers.find((o) => o.id === "kimi-mcp") ?? null;
  const guidanceOffer = offers.find((o) => o.id === "agent-guidance") ?? null;
  const guidanceChangeOffer = offers.find((o) => o.id === "agent-guidance-changed") ?? null;
  const crossProjectOffer = offers.find((o) => o.id === "cross-project") ?? null;
  const planningOffer = offers.find((o) => o.id === "planning") ?? null;

  // The gear's dot means an UPDATE, and only that. Offers used to light it too
  // (purple when they were the only thing pending), but a dot on the gear leads
  // to Settings, which lists no offers — you landed on Appearance and hunted.
  // They have their own button now, at the foot of the dock rail, with a count
  // and a click that opens the list itself; two marks for one fact would be the
  // "second competing badge" that button was designed not to be.
  const railAlert = updateAvail;
  const railTitle = updateAvail ? "settings — update available" : "settings (⌘,)";
  // The bubble announces a release ONCE per tag (updatepoll.ts::bubbleTag); the
  // dot above stays until you update. Showing Settings → Updates by any route
  // (opened at it, or clicked to inside the sheet) counts as having seen it — the bubble's own "Update…" goes there, and a
  // bubble re-appearing when you close the sheet you opened to read the same
  // news would be the nag this is built not to be.
  const [gearEl, setGearEl] = useState<HTMLButtonElement | null>(null);
  const bubble = updateNews({ release: upd?.latest, worktreesNewer: appStale || cliStale,
    harnesses: upd?.harnesses ?? [], dismissed: settings.update_dismissed || undefined });
  const dismissBubble = useCallback((key: string) => {
    updateSettings({ update_dismissed: key });
  }, []);
  const onSettingsCat = useCallback((c: CatId) => {
    if (c === "updates" && bubble) dismissBubble(bubble.key);
  }, [bubble, dismissBubble]);
  const recheckTmux = useCallback(async () => {
    try {
      const ok = await invoke<boolean>("tmux_check", { refresh: true });
      setTmuxOk(ok);
      if (ok) { refresh(); setPlacesToken((v) => v + 1); }
      return ok;
    } catch (e) {
      fail(e);
      return false;
    }
  }, [fail, refresh]);

  // live refresh: backend emits "places:changed" (poll/fs-watch) → re-pull.
  //
  // This listener is the THROTTLE POINT for the app's biggest power cost. The
  // event itself is nearly free; `refresh()` is what invokes `list_workspace`,
  // and that fans out to a git subprocess per place per project — measured at
  // ~1.3 git spawns/second on an idle machine, running whether or not the
  // window was on screen. Hidden → remember that we owe a refresh and do
  // nothing else.
  //
  // `document.visibilityState` is read live rather than closing over
  // `pageVisible`, so the listener never has to be torn down and re-registered
  // (and can't act on a stale value).
  const pendingRefresh = useRef(false);
  // Once per connection, not per `refresh` identity: the ref remembers which
  // `gen` was already caught up.
  const caughtUp = useRef(engineGen);
  useEffect(() => {
    if (engineGen === caughtUp.current) return;
    caughtUp.current = engineGen;
    if (engineGen > 1) {
      refresh();
      setPlacesToken((v) => v + 1);
    }
  }, [engineGen, refresh]);
  useEffect(() => {
    const un = listen("places:changed", () => {
      if (document.visibilityState === "hidden") { pendingRefresh.current = true; return; }
      refresh();
      setPlacesToken((v) => v + 1);
    });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, [refresh]);

  // The deferred catch-up. Coming back to the window is precisely when a stale
  // nav is most obvious, so this runs on the visible edge rather than waiting
  // for the next backend tick. It carries the Files tab with it: placesToken is
  // what the tree re-lists on, so a file written while the app was hidden is
  // there when you look, without its own visibility plumbing.
  useEffect(() => {
    if (!pageVisible || !pendingRefresh.current) return;
    pendingRefresh.current = false;
    refresh();
    setPlacesToken((v) => v + 1);
  }, [pageVisible, refresh]);

  // What the dock's Refresh button does. placesToken is what the Files tab
  // re-lists and re-reads off, so this is the same work "places:changed" does
  // — the button only exists to skip the wait for the next poll tick.
  const reloadFiles = useCallback(() => { refresh(); setPlacesToken((v) => v + 1); }, [refresh]);

  // Claude working state — pushed by the backend poll thread from the
  // ~/.claude/sessions/<pid>.json probes (see lib.rs claude_activity). Keyed by
  // WORKTREE PATH (probe cwd == place.path), not the tmux session name. Two sets:
  // busy → green blinking dot, waiting → static amber "needs input". Pure event
  // state: no extra invokes.
  const [busyPaths, setBusyPaths] = useState<Set<string>>(new Set());
  const [waitingPaths, setWaitingPaths] = useState<Set<string>>(new Set());
  // The Disk view (DiskView.tsx): which scope is open over the main area, and the
  // engine's scans, held here so the nav's size badges read them too.
  const [diskOpen, setDiskOpen] = useState<DiskScope | null>(null);
  /** The file or folder picked in a place's treemap: part of the history
   *  location, so Back unpicks it. */
  const [diskPath, setDiskPath] = useState<string | null>(null);
  const disk = useDisk(fail, busyPaths);
  // The same waiting set, per harness (`waiting_by`): the nav drag refuses a
  // drop only when the agent it would paste INTO is the one stopped on a
  // person, which is how `drop_reference` decides. Absent from an older
  // backend's payload, in which case the merged set stands in.
  const [waitingBy, setWaitingBy] = useState<Record<string, Set<string>> | null>(null);
  // Notify while the window is hidden (settings-reorg §6 item 9). notify.ts
  // decides — once per thing, never from a baseline or a replayed snapshot —
  // and the notification plugin sends (notifyhost.ts). Refs, so the
  // listeners below are registered once and read the CURRENT mode and names.
  const notifier = useRef(newNotifier());
  const notifyMode = useRef<NotifyMode>(DEFAULTS.notify_hidden);
  notifyMode.current = settings.notify_hidden;
  const placeLabel = useRef<(path: string) => string>((path) => path.split("/").pop() ?? path);
  useEffect(() => {
    const seen = () => onVisibility(notifier.current, document.visibilityState === "hidden", Date.now());
    seen();
    document.addEventListener("visibilitychange", seen);
    return () => document.removeEventListener("visibilitychange", seen);
  }, []);
  useEffect(() => {
    const un = listen<{ busy: string[]; waiting: string[]; waiting_by?: Record<string, string[]> }>("sessions:busy", (e) => {
      for (const path of onWaitingSnapshot(notifier.current, e.payload.waiting, Date.now(), notifyMode.current, document.visibilityState === "hidden")) {
        notify("An agent is waiting for you", `${placeLabel.current(path)} stopped on a question.`);
      }
      setBusyPaths(new Set(e.payload.busy));
      setWaitingPaths(new Set(e.payload.waiting));
      setWaitingBy(e.payload.waiting_by
        ? Object.fromEntries(Object.entries(e.payload.waiting_by).map(([k, v]) => [k, new Set(v)]))
        : null);
    });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, []);
  // Phase S: an idea conversation waiting on the person ambers the Ideas
  // lightbulb, and nothing else in this window shows idea sessions (they are
  // never places). Busy shows nothing.
  const [ideaWaiting, setIdeaWaiting] = useState(false);
  useEffect(() => {
    const un = listen<{ waiting?: string[] }>("ideas:sessions", (e) => setIdeaWaiting((e.payload?.waiting?.length ?? 0) > 0));
    return () => { un.then((f) => f()).catch(() => {}); };
  }, []);
  const activityOf = (p: Place): "busy" | "waiting" | "" => placeActivity(busyPaths, waitingPaths, p.path);

  // The UNSENT prompt: text typed at claude's prompt and never sent. Nothing in
  // the probe file says so (an unsent draft leaves `status: "idle"`, exactly
  // like an empty pane), so the backend reads the pane's own screen every 15s
  // and pushes the whole set — see lib.rs `scan_drafts`. Keyed by worktree path
  // like `busyPaths`. A session started OUTSIDE tmux has no screen to read and
  // is simply absent: the row shows nothing rather than guessing.
  //
  // Unlike `sessions:busy` this one gets a mount-time pull as well. Its emit is
  // change-gated on a 15s beat, so a frontend that mounts between two changes
  // (every dev reload, and any window the backend outlives) would otherwise sit
  // blank until the user typed something.
  const [draftPaths, setDraftPaths] = useState<Map<string, Draft>>(new Map());
  useEffect(() => {
    const apply = (drafts: Draft[]) => setDraftPaths(new Map(drafts.map((d) => [d.path, d])));
    invoke<Draft[]>("list_drafts").then(apply).catch(() => {});
    const un = listen<{ drafts: Draft[] }>("sessions:drafts", (e) => apply(e.payload.drafts));
    return () => { un.then((f) => f()).catch(() => {}); };
  }, []);

  // Task-completed stamps. Two sources, and the overlay is why both exist: the
  // snapshot carries `declared.last_worked_epoch` (durable, survives restarts,
  // backfilled at launch), but a snapshot only re-pulls on `places:changed` —
  // which a completion does NOT trigger, since finishing a task leaves no tmux
  // trace. The `sessions:done` event closes that gap instantly, at the cost of
  // one Map. Taking the max of the two means neither can regress the other.
  const [donePaths, setDonePaths] = useState<Map<string, number>>(new Map());
  useEffect(() => {
    const un = listen<{ path: string; epoch: number }>("sessions:done", (e) => {
      if (onDone(notifier.current, e.payload.path, Date.now(), notifyMode.current, document.visibilityState === "hidden")) {
        notify("An agent finished", `${placeLabel.current(e.payload.path)} finished its turn.`);
      }
      setDonePaths((m) => {
        const next = new Map(m);
        next.set(e.payload.path, Math.max(next.get(e.payload.path) ?? 0, e.payload.epoch));
        return next;
      });
    });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, []);
  const workedAt = (p: Place) =>
    Math.max(donePaths.get(p.path) ?? 0, p.declared?.last_worked_epoch ?? 0);
  // The ACK, optimistically. Same two-source shape as `donePaths` and for the
  // same reason: `mark_seen` writes the declared store, but a store write does
  // not emit `places:changed`, so the snapshot this component is rendering will
  // not carry the new stamp until something else refreshes it. Without the map
  // the dot you just acknowledged keeps its second ring for however long that
  // takes. Max of the two, so a refresh can never walk an ack back.
  const [seenPaths, setSeenPaths] = useState<Map<string, number>>(new Map());
  const seenAt = (p: Place) =>
    Math.max(
      seenPaths.get(p.path) ?? 0,
      seenEpoch(p.declared?.last_seen_epoch, p.declared?.last_opened_epoch),
    );
  // "Claude finished here and nobody has looked since." THE FACT — the one the
  // ack spends, and the only one the store knows about.
  //
  // ⚠ Not gated on `activityOf`, and that separation is load-bearing. The dot
  // slot is a single glyph, so live state has to out-rank the ember in what it
  // SHOWS (`unreadOf`); but a visit is a visit whether or not the session has
  // since gone busy again, and gating the ack on the display meant the visit to
  // a place whose session sits at `waiting` — the state it is in precisely
  // BECAUSE it wants you — could never spend anything. The ring was hidden
  // behind the amber dot while you read, the store kept the finish unspent, and
  // the ring came back the moment the session went quiet — which reads,
  // correctly, as "I already looked at that one".
  const unseenWork = (p: Place) => isUnread(workedAt(p), seenAt(p));
  // What the DOT says: the same fact, minus the places whose slot a live state
  // has taken. A place that is busy RIGHT NOW is not a thing you are behind on,
  // it is a thing you are watching.
  const unreadOf = (p: Place) => !activityOf(p) && unseenWork(p);
  /** Per place path, the seen epoch as it stood before this visit acked it.
   *  A ref, not state: nothing renders off it directly — `docsBaseline` reads it
   *  during render for a pane that is keyed by place and freezes its own copy —
   *  and making it state would re-render the whole tree on an ack that has
   *  already queued one. */
  const priorSeen = useRef<Map<string, number>>(new Map());
  /** Spend a place's unread signal: stamp NOW locally so the ring goes at once,
   *  and forward-only in the declared store so it survives a restart.
   *
   *  Call this ONLY when `unseenWork(p)` — every guard at every call site exists
   *  so that selecting a place you have already read is not a file write. The
   *  backend is forward-only too, but a no-op invoke per click is still a round
   *  trip per click. The guard is the FACT, never `unreadOf`: the display
   *  predicate hides an unread place behind its live dot, and a visit that
   *  cannot ack is a visit whose ring returns. */
  const ack = (repo: string, p: Place) => {
    const t = Math.floor(Date.now() / 1000);
    // What the seen epoch was BEFORE this ack — the Docs tab's recency baseline.
    //
    // Without this the mark is dead on arrival. `ack` fires when you select an
    // unread place, which is exactly the visit the Docs tab's "new since you
    // looked" exists for: Claude finished, you came to see what it did. Reading
    // `seenAt(p)` from the pane would read the value this line just moved to
    // NOW, so every document would be older than the baseline and nothing would
    // ever be marked. Written before the stamp, and only on a real ack, so a
    // revisit that acks nothing leaves the previous answer standing.
    priorSeen.current.set(p.path, seenAt(p));
    setSeenPaths((m) => {
      const next = new Map(m);
      next.set(p.path, Math.max(next.get(p.path) ?? 0, t));
      return next;
    });
    invoke("mark_seen", { repo, slug: p.slug, epoch: t }).catch(() => {});
  };
  /** "When did you last look at this place", for the Docs tab's recency mark.
   *  The pre-ack value when this visit spent an unread signal, else the plain
   *  seen epoch — which is the right answer for a place you have already read:
   *  you looked, so nothing here is new. */
  const docsBaseline = (p: Place) => priorSeen.current.get(p.path) ?? seenAt(p);
  // THE clock. Row age and sort key for every list a user reads — the nav tree,
  // the home Resume list, ⌘K — so a row's printed age is the reason it sits
  // where it does. When something HAPPENED here: Claude work or a commit, never
  // an open. `last_opened_epoch` is deliberately excluded so
  // clicking a row neither resets its clock to "now" nor reshuffles the tree
  // (⌘K used to rank by opens, which is why the palette and the tree behind it
  // disagreed about what you touched last). The one place opens still decide is
  // the restore-on-launch target — see `usedEpoch`.
  const activityAt = (p: Place) => Math.max(workedAt(p), p.last_commit_epoch ?? 0);

  // The decay clock. One minute is far finer than the coarsest boundary it has
  // to land on (15m), and it is gated on visibility exactly like the usage poll
  // — a hidden window has nothing to re-render for. Returning to the window
  // re-runs this effect, so a woken nav corrects on the next frame instead of
  // waiting out the rest of an interval (the effect runs after paint, so one
  // stale-tier frame can show — invisible at these horizons).
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    if (!pageVisible) return;
    setNowSec(Math.floor(Date.now() / 1000));
    const id = setInterval(() => setNowSec(Math.floor(Date.now() / 1000)), DECAY_TICK_MS);
    return () => clearInterval(id);
  }, [pageVisible]);
  // The tier boundaries the user chose, recomputed only when they change.
  const doneSteps = clampSteps(settings.done_steps);
  const bounds = useMemo(
    () => doneBounds(settings.done_horizon_secs, settings.done_steps),
    [settings.done_horizon_secs, settings.done_steps],
  );
  // Precedence in the dot slot: busy > waiting > done. Live state always wins —
  // the ember is what the slot shows when there is nothing happening NOW.
  // 0 = no ember; 1..doneSteps = brightest..dimmest.
  const doneOf = (p: Place): number =>
    activityOf(p) ? 0 : doneTierSeen(workedAt(p), seenAt(p), nowSec, bounds);
  // One derivation for both the nav row and the Resume list — they are the same
  // signal in two places, and drifting them apart is how a dot starts lying.
  // Class carries the hue and tier 1's ring; `dotStyle` carries the fade, which
  // the stylesheet cannot express now that the step count is a setting.
  const dotClass = (p: Place) => {
    const act = activityOf(p);
    if (act) return " " + act;
    const tier = doneOf(p);
    if (!tier) return "";
    // Unread is always tier 1 (`doneTierSeen`), so `.unread` only ever lands on
    // top of `.t1` — it adds the outer ring, it does not replace the halo.
    return " done" + (tier === 1 ? " t1" + (unreadOf(p) ? " unread" : "") : "");
  };
  const dotStyle = (p: Place): CSSProperties | undefined => {
    if (activityOf(p)) return undefined;
    const tier = doneOf(p);
    return tier > 1 ? { opacity: doneOpacity(tier, doneSteps) } : undefined;
  };
  // Which agent the dot is about. A place runs one provider at a time, so the
  // live one is the only honest name; with nothing live the afterglow could be
  // either, and it says "Agent" rather than guess.
  const agentName = (p: Place) => {
    const a = liveAgent(p);
    return a ? HARNESS_LABEL[a] : "Agent";
  };
  const dotTitle = (p: Place) => {
    const act = activityOf(p);
    const who = agentName(p);
    if (act === "busy") return `${who} working`;
    if (act === "waiting") return `${who} needs input`;
    if (!doneOf(p)) return undefined;
    const a = ago(workedAt(p));
    if (unreadOf(p))
      return a === "now" ? `${who} finished just now — not seen yet` : `${who} finished ${a} ago — not seen yet`;
    return a === "now" ? `${who} finished just now` : `${who} finished ${a} ago`;
  };

  // ── project config: drift + the init suggestion ──
  // NEITHER runs on the 3s poll (proposal §10). `places:changed` already triggers
  // a full list_workspace (up to 16 concurrent git calls per project); doctor on
  // top of that would put the config on the hot path §8 keeps it off. So: once on
  // load, on sheet open, after a repair, and on a slow timer.
  //
  // ⚠ The failure branch is the whole point. `cmd_doctor` exits on a guard (an
  // unreadable .worktrees.toml) BEFORE it emits any JSON, so the report arrives
  // as `code: 1, findings: [], error: "…"`. Taking that at face value would clear
  // every glyph in the project — the most-broken state decorating nothing, which
  // is the exact inversion of the signal. So a failed run keeps the last measured
  // decoration and adds an `error`; only a run that actually produced a report
  // may retire a glyph.
  const takeReport = useCallback((root: string, r: DoctorReport | null) => {
    setHealth((h) => {
      const prev = h[root];
      if (reportFailed(r)) {
        return {
          ...h,
          [root]: {
            slugs: prev?.slugs ?? new Set<string>(),
            issues: prev?.issues ?? 0,
            remedies: prev?.remedies ?? { relink: 0, force: 0, provision: 0, stray: 0, registry: 0, manual: 0 },
            error: r?.error ?? "doctor produced no report",
          },
        };
      }
      return { ...h, [root]: { slugs: driftedSlugs(r), issues: issueCount(r), remedies: remedies(r), error: null } };
    });
  }, []);
  // A BACKGROUND doctor failure is logged, never banner'd — the user didn't ask
  // for it, and a repo that can't be probed is already visible as a broken node.
  // The sheet surfaces its own failures in its own error area.
  const sweepDoctor = useCallback(async (root: string) => {
    try {
      takeReport(root, (await invoke<DoctorReport | null>("doctor", { repo: root, slug: null })) ?? null);
    } catch (e) {
      invoke("log_event", { level: "warn", msg: `doctor ${root}: ${String(e)}` }).catch(() => {});
    }
  }, [takeReport]);
  // The sweep's identity key: EVERY project root, sorted. It deliberately does
  // NOT carry `pv.ok` or the nav's ordering. A project that flips ok under git
  // contention, or a manual re-order, would otherwise re-run the immediate sweep
  // for all roots and restart the 5-minute timer on every flip. Only adding or
  // removing a project may do that.
  const rootsKey = useMemo(
    () => (ws?.projects ?? []).map((pv) => pv.root).sort().join("\n"),
    [ws],
  );
  // …so ok-ness is read at sweep TIME instead, through a ref. A root that is not
  // a readable repo right now is skipped rather than logged every 5 minutes.
  const okRoots = useRef<Set<string>>(new Set());
  useEffect(() => {
    okRoots.current = new Set((ws?.projects ?? []).filter((pv) => pv.ok).map((pv) => pv.root));
  }, [ws]);
  // Probes for the `.worktrees.toml` suggestion behind the "Not configured"
  // banner. Also called directly after the sheet writes a config, so the banner
  // retires immediately instead of at the next sweep.
  const probeSuggest = useCallback(async (root: string) => {
    try {
      const s = await invoke<InitSuggestion | null>("init_suggest", { repo: root });
      // Store unconditionally. Do NOT skip on an unchanged `hash` to save the
      // re-render: `suggestion_key` covers files/ports/compose/truncated and
      // deliberately NOT `exists` (it keys the DISMISSAL, so writing the config
      // must not re-suggest). A config appearing therefore keeps the same hash
      // while flipping `exists` — the one update the banner depends on.
      if (s) setSuggest((m) => ({ ...m, [root]: s }));
    } catch (e) {
      invoke("log_event", { level: "warn", msg: `init_suggest ${root}: ${String(e)}` }).catch(() => {});
    }
  }, []);
  const probeAgentSetup = useCallback(async (root: string) => {
    try {
      const s = await invoke<AgentSetupStatus | null>("agent_setup_status", { repo: root });
      if (s) setAgentSetup((m) => ({ ...m, [root]: s }));
    } catch (e) {
      // A repo with no commits yet refuses here; that is not worth a toast on
      // every sweep, but it is never silent either.
      invoke("log_event", { level: "warn", msg: `agent_setup_status ${root}: ${String(e)}` }).catch(() => {});
    }
  }, []);
  useEffect(() => {
    const roots = rootsKey ? rootsKey.split("\n") : [];
    // A removed project must not keep its drift decoration or its suggestion
    // alive for the rest of the session — re-adding it would show stale findings.
    const live = new Set(roots);
    const prune = <T,>(m: Record<string, T>) =>
      Object.keys(m).every((k) => live.has(k))
        ? m
        : Object.fromEntries(Object.entries(m).filter(([k]) => live.has(k)));
    setHealth((m) => prune(m));
    setSuggest((m) => prune(m));
    setAgentSetup((m) => prune(m));
    if (roots.length === 0) return;
    // The init probe rides the doctor sweep rather than running once per root:
    // `.worktrees.toml` can appear from OUTSIDE the app (a merge, a pull, the
    // CLI's `init`), and a once-only probe leaves "Not configured" on screen for
    // the rest of the session after it does. Same cost class as doctor, same
    // 5-minute cadence, and it skips not-ok roots for free.
    const sweep = () =>
      roots.filter((r) => okRoots.current.has(r)).forEach((r) => {
        sweepDoctor(r);
        probeSuggest(r);
        probeAgentSetup(r);
      });
    // Slow timer, not the poll — but it still shells out per root, so it stops
    // while the window is off screen. The guard sits BEFORE the immediate sweep
    // deliberately: this effect re-runs on the hidden edge too, and sweeping
    // there would spend git on the exact transition we're trying to go quiet on
    // — occlusion flaps (a window dragged across, a Space switch) would then
    // cost MORE than the ungated timer did. Coming back re-runs it with
    // pageVisible true, so the catch-up is still free.
    if (!pageVisible) return;
    sweep();
    const t = setInterval(sweep, 5 * 60_000);
    return () => clearInterval(t);
  }, [rootsKey, sweepDoctor, probeSuggest, probeAgentSetup, pageVisible]);

  // uncaught frontend errors → app log (the "it just didn't respond" killers)
  useEffect(() => {
    const onErr = (e: ErrorEvent) =>
      invoke("log_event", { level: "error", msg: `window: ${e.message} @ ${e.filename}:${e.lineno}` }).catch(() => {});
    const onRej = (e: PromiseRejectionEvent) =>
      invoke("log_event", { level: "error", msg: `unhandledrejection: ${String(e.reason)}` }).catch(() => {});
    window.addEventListener("error", onErr);
    window.addEventListener("unhandledrejection", onRej);
    return () => {
      window.removeEventListener("error", onErr);
      window.removeEventListener("unhandledrejection", onRej);
    };
  }, []);

  // update check: polled hourly while visible (updatepoll.ts owns the
  // schedule); manual re-check from Settings. Resolves true when the release
  // feed answered, which is what the poll's backoff keys on.
  //
  // `keepLatest` is the POLL's: a background check that cannot reach GitHub
  // keeps the last tag it saw, so an hour offline does not blink the gear's dot
  // (and the bubble) out and back. The manual check replaces it — Settings says
  // "couldn't reach the release feed" from a null `latest`, and that has to stay
  // true of the check you just pressed.
  //
  // `force` is the Settings button's: the host probes the agent CLIs again
  // instead of answering from its three-minute cache. A forced check joins
  // only a forced one in flight, never the poll's, which may be a cache hit.
  const updateCheckInFlight = useRef<{ promise: Promise<UpdateInfo | null>; force: boolean } | null>(null);
  const checkUpdate = useCallback(async (keepLatest = false, force = false) => {
    const inFlight = updateCheckInFlight.current;
    let pending = inFlight && (inFlight.force || !force) ? inFlight.promise : null;
    if (!pending) {
      const started = invoke<UpdateInfo>("check_update", force ? { force: true } : undefined).catch(() => null);
      const entry = { promise: started, force };
      updateCheckInFlight.current = entry;
      void started.finally(() => { if (updateCheckInFlight.current === entry) updateCheckInFlight.current = null; });
      pending = started;
    }
    const u = await pending;
    if (!u) return false;
    // Each caller applies its own policy to the shared answer. A manual click
    // that joined the hourly check must still show an unreachable feed as such.
    setUpd((prev) => {
      if (!keepLatest || !prev) return u;
      const harnesses = (u.harnesses ?? []).map((h) => {
        const old = prev.harnesses?.find((v) => v.tool === h.tool);
        return !h.latest_version && old?.latest_version
          ? { ...h, latest_version: old.latest_version,
              update_available: !!h.installed_version && vnewer(old.latest_version, h.installed_version) }
          : h;
      });
      return { ...u, latest: u.latest ?? prev.latest, harnesses };
    });
    return !!u.latest;
  }, []);
  // Gate on the setting AND keep it in the deps: a poll started pre-hydration
  // (under DEFAULTS, update_auto_check=true) is STOPPED by this effect's cleanup
  // when hydration lands with the toggle off — its first check is 3s out, so
  // nothing has fired yet. Manual "Check for updates" is unaffected.
  useEffect(() => {
    if (!settings.update_auto_check) return;
    return startUpdatePoll(() => checkUpdate(true), browserPollEnv());
  }, [checkUpdate, settings.update_auto_check]);

  // No effect here pushes host policy — the auto-fetch cadence, the two
  // dock-shell switches, Codex permissions, pi trust. The host keeps them
  // (host-policy.json), loads them at boot, and only a Settings control the
  // user operates changes them; under one engine per host, a push from here
  // made whichever client loaded last decide for every client
  // (`hostpolicy-check.mjs`).

  // hydrate persisted settings BEFORE first meaningful paint. A pre-hydration
  // interaction (⌘B at launch) must neither be visually reverted nor let its
  // debounced save write a DEFAULTS-seeded object over the on-disk settings —
  // so: record early patches, merge them over the loaded state, and gate every
  // save on hydration having landed.
  const hydrated = useRef(false);
  const preHydration = useRef<Partial<Settings>>({});
  useLayoutEffect(() => {
    (async () => {
      const s = await loadSettings();
      const merged = { ...s, ...preHydration.current };
      returningRef.current = {
        lastActive: merged.left_off_last_active ?? null,
        shownDay: merged.left_off_shown_day ?? null,
        lastPersisted: merged.left_off_last_active ?? null,
      };
      hydrated.current = true;
      applySettings(merged);
      setSettings(merged);
      setSettingsReady(true);
      // Lets the file restore run for a place that was selected while this
      // invoke was still in flight.
      setHydratedTick((n) => n + 1);
      if (Object.keys(preHydration.current).length > 0) saveSettings(merged);
      setCollapsed(merged.collapsed ?? {});
      // release notes: embedded CHANGELOG vs last-seen version. Fresh install
      // (no last_seen) records silently; a version CHANGE shows What's-new.
      try {
        const ci = await invoke<{ version: string; changelog: string }>("get_changelog");
        if (!merged.last_seen_version) {
          const next = { ...merged, last_seen_version: ci.version };
          setSettings(next);
          saveSettings(next);
        } else if (merged.last_seen_version !== ci.version) {
          const notes = changelogBetween(ci.changelog, merged.last_seen_version, ci.version);
          if (notes) setWhatsNew({ version: ci.version, notes });
          else {
            const next = { ...merged, last_seen_version: ci.version };
            setSettings(next);
            saveSettings(next);
          }
        }
      } catch { /* harness / older backend */ }
    })();
  }, []);

  /** The functional form exists for patches that must be built from OTHER
   *  keys' current value — undo restoring one repo's `manual_order` entry.
   *  Building such a patch from a captured `settings` bakes in whatever that
   *  closure saw, and a reorder made in between is silently reverted (the
   *  saved blob is whole, so the loss reaches disk). Function patches never
   *  touch the terminal keys, which is why the term-version bump below only
   *  inspects object patches. */
  const updateSettings = (patch: Partial<Settings> | ((prev: Settings) => Partial<Settings>)) => {
    setSettings((prev) => {
      const p = typeof patch === "function" ? patch(prev) : patch;
      const next = { ...prev, ...p };
      applySettings(next);
      if (hydrated.current) saveSettings(next);
      else Object.assign(preHydration.current, p);
      return next;
    });
    // theme changes the terminal colors too (xterm reads CSS vars once per version)
    if (typeof patch !== "function" &&
        (patch.term_family !== undefined || patch.term_size !== undefined || patch.theme !== undefined ||
        patch.theme_light !== undefined || patch.theme_dark !== undefined))
      setTermVersion((v) => v + 1);
  };

  /** Write dock panel state for the SELECTED place (and to the globals, which
   *  keep tracking "last used" so the next unvisited place inherits it).
   *
   *  Always stores the FULL record, never the patch it was handed. A partial
   *  entry falls through to the globals for whatever it omits, which is exactly
   *  how another place's choice bleeds in: open the dock in A (storing only
   *  `dock_open`), flip to Terminal in B (moving the global `dock_tab`), come
   *  back to A and it is open on B's tab. That is the jarring switch this
   *  feature exists to remove.
   *
   *  Stable (refs only, functional setState) so `toggleDock` can stay
   *  dependency-free for the keydown effect. */
  const updatePanels = useCallback((patch: DockPatch | ((cur: PlacePanels) => DockPatch), workspace?: { id: string; terminal?: boolean }) => {
    setSettings((prev) => {
      const s = workspace ? null : selRef.current;
      const wsId = workspace?.id ?? (s ? null : wsDockRef.current);
      const key = s ? placeKey(s.repo, s.slug) : wsId ? placeKey(WORKSPACE_SCOPE, wsId) : null;
      const cur = panelsFor(prev, key);
      const p = typeof patch === "function" ? patch(cur) : patch;
      if (wsId && key) {
        const stored = prev.place_panels?.[key];
        const terminal = workspace?.terminal ?? (p.dock_tab === "terminal" || workspaceTerminalSelected(stored));
        const own: PlacePanels = {
          ...stored,
          dock_open: p.dock_open ?? cur.dock_open,
          dock_tab: "terminal", // Read by builds that only have the workspace shell.
          ...(p.dock_width === undefined ? {} : { dock_width: p.dock_width }),
          workspace_terminal: terminal,
        };
        const next: Settings = {
          ...prev,
          ...(p.dock_width === undefined ? {} : { dock_width: p.dock_width }),
          place_panels: { ...(prev.place_panels ?? {}), [key]: own },
        };
        applySettings(next);
        if (hydrated.current) saveSettings(next);
        return next;
      }
      // The zoom is the one field that must NOT be filled in from `cur`, which
      // falls back to the global: every dock toggle would freeze whatever the
      // seed happened to be into a place you never chose a size in, and then —
      // because the record is spread back over the globals — hand that stale
      // number to the next place you visited. Carry the STORED value if there
      // is one, otherwise leave the key out and let `panelsFor` keep inheriting.
      const stored = key ? prev.place_panels?.[key] : undefined;
      const zoom = p.files_md_zoom ?? stored?.files_md_zoom;
      // `files_diff` gets the identical treatment, and for the identical reason:
      // it is a seeded optional, so filling it from `cur` would freeze the
      // global into a place on the next dock toggle and then hand that value
      // back to the global for the next place to inherit.
      const dif = p.files_diff ?? stored?.files_diff;
      // The chat view's `agent_view` is carried into THIS place's record and
      // nowhere else: it has no global (PlacePanels), so it stays out of
      // `panels`, which is spread over the globals below, and out of the patch
      // type, which reaches the pre-hydration stash. `withAgentView` writes it.
      const view = stored?.agent_view;
      const panels: PlacePanels = {
        dock_open: p.dock_open ?? cur.dock_open,
        dock_tab: p.dock_tab ?? cur.dock_tab,
        dock_width: p.dock_width ?? cur.dock_width,
        ...(zoom !== undefined ? { files_md_zoom: zoom } : null),
        ...(dif !== undefined ? { files_diff: dif } : null),
      };
      const next: Settings = {
        ...prev,
        ...panels,
        // …and the global only tracks a size you actually CHOSE, so it stays a
        // "last used" seed rather than an echo of wherever you last clicked.
        ...(p.files_md_zoom === undefined ? { files_md_zoom: prev.files_md_zoom } : null),
        ...(p.files_diff === undefined ? { files_diff: prev.files_diff } : null),
        ...(key ? { place_panels: { ...(prev.place_panels ?? {}), [key]: view !== undefined ? { ...panels, agent_view: view } : panels } } : null),
      };
      applySettings(next);
      if (hydrated.current) saveSettings(next);
      // Pre-hydration, record ONLY the fields the caller actually asked for —
      // `p`, not `panels`. `preHydration` is SHALLOW-merged over the settings
      // read from disk and then saved, so every key present here overwrites the
      // stored value. `panels` fills its gaps from `cur`, which pre-hydration is
      // DEFAULTS: stashing it would write default `dock_tab`/`dock_width` over
      // the user's real ones for a ⌘J that only meant to toggle `dock_open`.
      // (`place_panels` must stay out for the same reason, one level up: a
      // shallow merge would replace the whole map with a one-entry object.)
      else Object.assign(preHydration.current, p);
      return next;
    });
  }, []);
  // The same dock serves a workspace's reading panes and its optional local shell.
  const wsDock = !sel && !diskOpen && !guestOpen && wsOpen !== null
    && (frameOn || (docStuck !== null && mainDoc !== null))
    && !!wsList?.workspaces.some((w) => w.id === wsOpen) ? wsOpen : null;
  wsDockRef.current = wsDock;
  const wsDockStored = wsOpen ? settings.place_panels?.[wsDockKey(wsOpen)] : undefined;
  const wsTerminalAvailable = remoteHost() === null;
  const wsTerminal = wsTerminalAvailable && workspaceTerminalSelected(wsDockStored);
  const eff = panelsFor(settings, wsDock ? wsDockKey(wsDock) : selKey);
  const [workspaceDockBody, setWorkspaceDockBody] = useState<HTMLDivElement | null>(null);
  // A place left on the Pull requests tab, reopened where there is no such tab
  // (a project not on GitHub, or the feature switched off): fall back to Files,
  // once, rather than a tab whose icon does not exist. Waits for THIS project's
  // answer — `prs.reply` is per project — so a project switch that has not
  // been answered yet does not send a GitHub place to Files.
  const prsGone = settingsReady && (!settings.pull_requests || (!!prs.reply && !prsOn));
  useEffect(() => {
    if (prsGone && eff.dock_tab === "prs") updatePanels({ dock_tab: "files" });
  }, [prsGone, eff.dock_tab, updatePanels]);

  /** Open a file in the Files tab AND remember it for the selected place.
   *
   *  Every path into the viewer goes through here, which is what lets the
   *  switch-reset stay a plain `setDockFile(null)`: clearing is never a user
   *  act (nothing closes the viewer but leaving), so "null" never has to mean
   *  "forget this place's file" and the reset cannot race the restore into
   *  deleting the very entry it is about to read. */
  const openDockFile = useCallback((path: string, at?: { line?: number; col?: number }) => {
    setDockFile(path);
    // …and tell the Files tree to bring it into view. A token, not the path:
    // opening the file that is ALREADY open changes no path, and is exactly
    // the "where is this?" that should scroll back to it.
    setRevealToken((t) => t + 1);
    // A file opened without a line (a tree row, a markdown link) CLEARS the
    // mark: the line belonged to the previous ask, not to this file.
    const line = at?.line;
    setDockAt(line ? { line, col: at?.col, seq: ++dockAtSeq.current } : null);
    const cur = selRef.current;
    if (!cur) return;
    const key = placeKey(cur.repo, cur.slug);
    // Functional: the record must be read as it is at WRITE time, not as it was
    // when this closure was made — the same rule `manual_order`'s splice follows.
    updateSettings((prev) => ({
      files_open: { ...prev.files_open, [key]: path },
      files_open_at: withEntry(prev.files_open_at ?? {}, key, line ? { line, ...(at?.col ? { col: at.col } : {}) } : null),
    }));
  }, [updateSettings]);
  /** The viewer dismissed the mark (the user chose a view). Forgotten for the
   *  place too, or coming back would put it up again. */
  const clearDockAt = useCallback(() => {
    navAmend.current = true; // dismissing a mark is not a navigation
    setDockAt(null);
    const cur = selRef.current;
    if (!cur) return;
    const key = placeKey(cur.repo, cur.slug);
    updateSettings((prev) => (prev.files_open_at?.[key] ? { files_open_at: withEntry(prev.files_open_at, key, null) } : {}));
  }, [updateSettings]);
  /** ⌘-click on a path in any terminal of the selected place: the Files tab,
   *  opened if it was not, on that file at that line. */
  const openPathFromTerm = useCallback((path: string, line?: number, col?: number) => {
    openDockFile(path, { line, col });
    updatePanels({ dock_tab: "files", dock_open: true });
  }, [openDockFile, updatePanels]);

  // ── "show me this document", from a Claude session ────────────────────────
  // `worktrees show` / the MCP `show_doc` tool drop a request in
  // `~/.cache/worktrees/inbox`; the backend's 3 s tick validates it and emits
  // this. See `worktrees_core::inbox` for why it travels through the filesystem
  // (the app has no inbound surface, and the CLI cannot reach Tauri's config
  // dir).
  //
  // TWO STEPS, deliberately. `updatePanels` writes the panel record for
  // `selRef.current`, and that ref is assigned during RENDER — so calling it in
  // the same handler as `setSel` would store the dock state against the place
  // you are leaving, not the one being opened. The request is parked until the
  // selection it names has actually landed.
  const [pendingDoc, setPendingDoc] = useState<OpenDocEvent | null>(null);
  useEffect(() => {
    const un = listen<OpenDocEvent>("app:open-doc", (e) => {
      setSel({ repo: e.payload.repo, slug: e.payload.slug });
      setPendingDoc(e.payload);
      // The person should SEE it: the engine has no window to raise, so the
      // shim does it (a client-local command; the mock answers with nothing).
      invoke("raise_window").catch(() => {});
    });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, []);
  useEffect(() => {
    if (!pendingDoc) return;
    if (sel?.repo !== pendingDoc.repo || sel?.slug !== pendingDoc.slug) return;
    // Through `openDockFile`, not `setDockFile`: a document Claude put on your
    // screen is a file you are now viewing in this place, so leaving and coming
    // back must bring it back like any other. This is also the invariant that
    // keeps the place-switch reset a plain `setDockFile(null)` — a second way
    // into the viewer that did not remember would quietly break it.
    // `selRef.current` is correct by here: this effect is exactly the wait for
    // the selection to land, which is why the request was parked in the first
    // place.
    openDockFile(pendingDoc.path, { line: pendingDoc.line ?? undefined, col: pendingDoc.col ?? undefined });
    updatePanels({ dock_tab: "files", dock_open: true });
    setPendingDoc(null);
  }, [pendingDoc, sel, updatePanels, openDockFile]);

  /** Forget remembered panels for keys matching `shouldDrop`.
   *
   *  `ui-state.json` is written as one blob and unknown keys survive a reload
   *  forever, so without pruning this map only ever grows — a place removed
   *  years ago would still be carrying a dock width. */
  const dropPanels = useCallback((
    shouldDrop: (key: string) => boolean,
    fields: readonly ("place_panels" | "term_tab_names" | "term_tab_active" | "term_tabs" | "docs_collapsed" | "files_open" | "files_open_at")[] =
      ["place_panels", "term_tab_names", "term_tab_active", "term_tabs", "docs_collapsed", "files_open", "files_open_at"],
  ) => {
    setSettings((prev) => {
      // The default sweeps EVERY per-place map, not just the panels: they are
      // all keyed `repo|slug` and, when the place is truly GONE, they all
      // outlive it otherwise. `term_tab_names` had been leaking entries for
      // removed places since it was added — a tab name is only dropped when
      // the tab is CLOSED, which a removed place never gets the chance to do.
      // A caller whose place still exists narrows `fields` (see removeProject).
      const swept = fields.flatMap((field) => {
        const cur = prev[field] ?? {};
        const kept = Object.fromEntries(Object.entries(cur).filter(([k]) => !shouldDrop(k)));
        return Object.keys(kept).length === Object.keys(cur).length ? [] : [[field, kept] as const];
      });
      if (!swept.length) return prev;
      const next = { ...prev, ...Object.fromEntries(swept) } as Settings;
      if (hydrated.current) saveSettings(next);
      return next;
    });
  }, []);

  // Sweep entries whose place no longer exists. ONCE per session, on the first
  // workspace that actually reported something: at hydration there is no
  // snapshot to compare against, and re-running it on every poll would risk
  // discarding real state over a momentary blip.
  //
  // Guarded PER PROJECT. A repo whose snapshot failed (`ok: false`) is skipped
  // entirely — its places are *unknown*, not absent, and treating an unreadable
  // repo as an empty one would wipe every place in it. A repo that is no longer
  // tracked at all reports nothing either way, which is why untracking has its
  // own drop (see removeProject).
  const prunedOnce = useRef(false);
  // …and the workspaces' dock records (`~|<id>`, wsdock.ts), which no
  // project's snapshot can vouch for: judged by the workspace list, once it
  // has answered. A list that cannot load (null) decides nothing.
  const wsPrunedOnce = useRef(false);
  useEffect(() => {
    if (!ws || prunedOnce.current || !hydrated.current) return;
    const ok = ws.projects.filter((pv) => pv.ok && pv.snapshot);
    if (!ok.length) return;
    prunedOnce.current = true;
    const live = new Set(ok.flatMap((pv) => pv.snapshot!.places.map((p) => placeKey(pv.root, p.slug))));
    dropPanels((k) => ok.some((pv) => k.startsWith(pv.root + "|")) && !live.has(k));
  }, [ws, dropPanels]);
  useEffect(() => {
    // A remote window's list is the device's projection, not every workspace.
    if (!wsList || wsPrunedOnce.current || !hydrated.current || remoteHost() !== null) return;
    wsPrunedOnce.current = true;
    const live = new Set(wsList.workspaces.map((w) => w.id));
    dropPanels((k) => { const id = wsOfDockKey(k); return id !== null && !live.has(id); });
  }, [wsList, hydratedTick, dropPanels]);

  /** Name a place, or clear the name with "". Declared state, so it lives in
   *  `.worktrees.places.json` beside the note and the pin — NOT in ui-state,
   *  because what a place is called belongs to the project, not to this app
   *  install. */
  const setTitle = (repo: string, slug: string, title: string) => {
    setRenaming(false);
    patchDeclared(repo, slug, { title: title.trim() || undefined });
    mutate(invoke("set_title", { repo, slug, title }));
  };

  // Dock terminal tab names live in ui-state.json under `repo|slug` → index →
  // name (name === null deletes). Empty buckets are pruned so a place you never
  // named leaves no trace in the settings file.
  const renameTermTab = (repo: string, slug: string, index: number, name: string | null) => {
    const key = repo + "|" + slug;
    const all = { ...(settings.term_tab_names ?? {}) };
    const bucket = { ...(all[key] ?? {}) };
    if (name) bucket[index] = name;
    else delete bucket[index];
    if (Object.keys(bucket).length) all[key] = bucket;
    else delete all[key];
    updateSettings({ term_tab_names: all });
  };

  /** Remember this place's shell tab strip (empty = drop the entry). */
  const setTermTabs = (repo: string, slug: string, ids: number[]) => {
    const key = placeKey(repo, slug);
    const all = { ...(settings.term_tabs ?? {}) };
    if (ids.length) all[key] = ids;
    else delete all[key];
    updateSettings({ term_tabs: all });
  };

  /** Remember which directories are collapsed in this place's Docs tree (empty
   *  = drop the entry, so a place nobody has customised leaves no trace).
   *
   *  Sibling of `term_tab_active` for the same reason it is: `panelsFor` spreads
   *  `place_panels` over the globals, so a key there needs a global twin — and
   *  "docs/adr is collapsed" is a sentence about ONE worktree's tree. */
  const setDocsCollapsed = (repo: string, slug: string, paths: string[]) => {
    const key = placeKey(repo, slug);
    const all = { ...(settings.docs_collapsed ?? {}) };
    if (paths.length) all[key] = paths;
    else delete all[key];
    updateSettings({ docs_collapsed: all });
  };

  /** Remember which shell tab is in front for this place (null = none left).
   *  Sibling of `term_tab_names` rather than a `place_panels` field — see the
   *  note on `term_tab_active` in settings.ts for why it cannot be one. */
  const setTermTab = (repo: string, slug: string, index: number | null) => {
    const key = placeKey(repo, slug);
    const all = { ...(settings.term_tab_active ?? {}) };
    if (index == null) delete all[key];
    else all[key] = index;
    updateSettings({ term_tab_active: all });
  };

  // Push the app zoom to the webview. Its own effect rather than a line in
  // `applySettings`: that one is a synchronous handful of CSS-var writes called
  // on every settings change, this is an IPC round trip. `applyZoom` no-ops when
  // the factor is unchanged, so this covers hydration and every later step with
  // one invoke each.
  useEffect(() => { applyZoom(settings.app_zoom); }, [settings.app_zoom]);
  // Settings → Terminal → Scrollback: every live terminal now, and every new
  // one (TerminalPane clamps it to the replay floor whatever it is handed).
  useEffect(() => { setTermScrollback(settings.term_scrollback); }, [settings.term_scrollback]);

  // theme "system": re-apply when macOS appearance flips
  useEffect(() => {
    if (settings.theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const onFlip = () => {
      applySettings(settings);
      setTermVersion((v) => v + 1);
    };
    mq.addEventListener("change", onFlip);
    return () => mq.removeEventListener("change", onFlip);
  }, [settings]);

  const selected: Place | null =
    (sel && ws?.projects.find((p) => p.root === sel.repo)?.snapshot?.places.find((pl) => pl.slug === sel.slug)) || null;
  // A snapshot from before `agent_sessions` existed: the place's session is the
  // default harness's, and every other harness is down in its own sidecar.
  const selectedAgents = selected ? agentsOf(selected) : null;
  const liveHere = liveAgents(selectedAgents);
  const reconciledLegacyAgents = useRef(new Set<string>());
  useEffect(() => {
    if (!sel || liveHere.length < 2) return;
    const key = `${sel.repo}|${sel.slug}|${settings.default_provider}`;
    if (reconciledLegacyAgents.current.has(key)) return;
    reconciledLegacyAgents.current.add(key);
    // Earlier builds allowed both providers to run. Re-enter the preferred
    // provider through the same locked launch path; it closes the other one.
    // A failed reconciliation stays visible as an error, not a retry loop on
    // every workspace poll.
    invoke<CmdResult>("open_place", { repo: sel.repo, slug: sel.slug, fresh: false, provider: settings.default_provider })
      .then((result) => {
        if (!result.ok) setErr(result.output || "Could not close the other agent session.");
        else { setActiveProvider(settings.default_provider); void refresh(); }
      })
      .catch((e) => setErr(String(e)));
  }, [sel?.repo, sel?.slug, liveHere.join(","), settings.default_provider, refresh]);
  // With nothing live, `agentSession` is null and this names nobody.
  const planProvider: Harness = liveHarness(selectedAgents) ?? activeProvider;
  // The Plan tab's "Ask (main)": the orchestrator of the selected place's OWN
  // project, and the agent live in it. A snapshot from before
  // `agent_sessions` existed is the default harness on `tmux_session`, as
  // `selectedAgents` reads it. Null on (main) itself — it has no one to ask.
  const mainOfSel = selected && !selected.is_main && sel
    ? ws?.projects.find((p) => p.root === sel.repo)?.snapshot?.places.find((pl) => pl.is_main) ?? null
    : null;
  const mainHarness: Harness | null = mainOfSel
    ? (mainOfSel.agent_sessions ? liveAgent(mainOfSel) : mainOfSel.tmux_session.up ? HARNESSES[0] : null)
    : null;
  const mainSession = mainOfSel && mainHarness
    ? mainOfSel.agent_sessions?.[mainHarness].name ?? mainOfSel.tmux_session.name
    : null;
  const [askingMain, setAskingMain] = useState(false);
  // The status chip's host, declared HERE and not up with `statusOnTile`,
  // because the footer renders under `selected && sel` — and `selected` is a
  // LOOKUP into the workspace, so it is null for the seconds between a restored
  // `sel` and the first `list_workspace`, and for good if the place was removed
  // elsewhere. Gating on `sel` sent the chip to a footer that does not exist,
  // and it appeared nowhere at all. The strip is the only always-available host.
  const statusChipHost: "strip" | "footer" | null =
    !claudeStatus || statusOnTile ? null
      : settings.usage_place === "footer" && selected ? "footer"
        : "strip";
  // The remote-access notice joins the bar the user already sees, by the
  // chip's rule and for the chip's reason: a place's footer only when the
  // meter lives there, otherwise the strip — the one bar that is there on
  // Home, through a restored selection, and for "rail" and "off" (a 44px tile
  // has no room for a sentence). One bar, never a second row above it.
  const remoteNoticeHost: "strip" | "footer" | null =
    !remoteNotice ? null
      : settings.usage_place === "footer" && selected ? "footer"
        : "strip";
  // The topbar's remote link needs the base before it can render — re-read on
  // every change of PROJECT (not place: one remote per repo).
  const selRepo = sel?.repo ?? null;
  useEffect(() => {
    if (selRepo) loadRemote(selRepo).catch(fail);
  }, [selRepo, loadRemote, fail]);

  // ── the ack: a selected place, in a visible window, for a dwell ──
  //
  // Selecting is the browsing verb and stamps NOTHING (see `selectPlace`) — this
  // is the one exception, and it is not a recency stamp: it records that a
  // signal was DELIVERED, which is the only honest way to stop delivering it.
  // Visibility matters as much as selection: a place left selected behind a
  // hidden window has not been looked at, and WKWebView does fire
  // `visibilitychange` here (CLAUDE.md), so `pageVisible` is real.
  //
  // Keyed on PRIMITIVES, never on `selected` itself: that object is rebuilt on
  // every `list_workspace` sweep, and an identity-keyed effect would restart the
  // dwell on each one and — on a workspace that refreshes faster than the
  // dwell — never ack at all.
  //
  // A completion that lands while the place is already selected and visible
  // re-runs this (`donePaths` changed, so `selPending` flips true) and acks after
  // the dwell. That is the "I watched it finish" case, and it is intended.
  //
  // The FACT, not `unreadOf`: a session that went busy again — or that is
  // waiting on you, which is the whole reason you came — must not make the
  // visit unspendable. See `unseenWork`.
  const selPending = !!selected && unseenWork(selected);
  useEffect(() => {
    if (!sel || !selected || !pageVisible || !selPending) return;
    const { repo } = sel;
    const p = selected;
    const id = setTimeout(() => ack(repo, p), SEEN_DWELL_MS);
    return () => clearTimeout(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel?.repo, sel?.slug, pageVisible, selPending]);

  // Does the topbar's branch chip say anything the name and the alias do not?
  // On `(main)` it names the branch main is on, which is news; on a worktree it
  // speaks only when the branch differs from the directory. `worktrees new
  // <branch>` makes those two equal, and the chip then printed the slug straight
  // back — twice over on a renamed place, once beside the alias and once beside
  // the name. This is the nav row's `divergent` rule (placeRow), which the
  // topbar never adopted. A detached HEAD needs no case of its own: `branch` is
  // None there (project.rs `status_v2`), so the chip has never rendered for it.
  const showBranch = !!selected?.branch && (selected.is_main || selected.branch !== selected.slug);

  // ── column fitting ──
  // Track the viewport so the side panels re-fit on every resize (and on a
  // restore into a window smaller than the one the widths were saved from —
  // that mismatch is what produced the overlapping topbar after a restart).
  const [vw, setVw] = useState(viewportWidth);
  useEffect(() => {
    let raf = 0;
    const onWinResize = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => setVw(viewportWidth()));
    };
    window.addEventListener("resize", onWinResize);
    return () => { window.removeEventListener("resize", onWinResize); cancelAnimationFrame(raf); };
  }, []);

  // Which edge each half of the shell owns (Settings -> Navigation -> Sides).
  // Declared HERE, above `fit`, because everything downstream that has a
  // handedness reads it: the grid's column order, both resizers' drag sign and
  // the rail popover's side. The CSS half rides on `[data-places-side]`
  // (`applySettings`) rather than on inline styles, so this flag only has to
  // reach the things a stylesheet cannot see — arithmetic and props.
  //
  // `fit` itself is deliberately NOT one of them: the widths are symmetric, so
  // mirroring changes where the columns sit and never how wide they are.
  const mirrored = settings.places_side === "right";
  // The dock's own edge (settings rev 4). Independent of `mirrored`: reference
  // left with the agent on the right is `places_side: "left"` + this. Same
  // edge as Places ⇒ the two rails are one strip (`railsMerged`), which is
  // what `fit` and the grid below both have to know.
  const dockLeft = settings.dock_side === "left";
  const merged = railsMerged(settings);

  const placeDock = !!selected && !!sel;
  const dockEligible = placeDock || wsDock !== null;
  const fit = fitLayout(eff, dockEligible, vw);
  // The overlay covers the terminal, so it reserves no width for the dock.
  const navOverlayW = clampNav(settings.nav_width, 0, vw, railsWidth(settings));
  const navWidth = fit.navShown ? fit.navW : navOverlayW;
  const navNarrow = navWidth < 280;
  const dockShown = fit.dockShown;
  // Would the dock fit if it were open? Drives the toggle's disabled state, so a
  // ⌘J that can't visibly do anything is at least honest about why.
  const dockFits = fitLayout({ ...eff, dock_open: true }, dockEligible, vw).dockShown;

  // A place knows its workspace (workspace-view-design.md §6): the card it was
  // clicked in, else the only one that holds its project.
  const placeWsAll = frameOn && selected && sel && wsList ? placeWorkspaces(wsList.workspaces, sel.repo) : EMPTY_WS;
  const placeWs = sel ? placeWorkspace(placeWsAll, placeWsFrom[placeKey(sel.repo, sel.slug)]) : null;
  // Files, for the workspace's tab in a place that has none. Nothing is written:
  // the tab is there again in one that has.
  const dockTabHere = eff.dock_tab === "workspace" && placeWsAll.length === 0 ? "files" : eff.dock_tab;
  // ── the dock's lower slot (Settings → Navigation → Terminal) ──
  // `lowerSet` is the preference; `lowerOn` is whether it is ON SCREEN — the
  // dock shown, the place's session up (with it down there are no shells, and
  // an empty strip would hold 40% of the column on every dormant place), and
  // the column tall enough for both halves. Too short (a high app zoom on a
  // small window), the Terminal renders as a tab again and the setting is left
  // alone, the same way `fit` degrades the dock without touching `dock_open`.
  //
  // The height is `.space-body`'s, which the dock column always equals and
  // which is mounted from launch — so it is MEASURED before the dock first
  // opens. Measuring the dock itself meant guessing on its first frame, and a
  // wrong guess moved the shells between hosts: two attaches, two replays.
  const lowerSet = settings.dock_lower === "terminal";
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
  const lowerOn = lowerSet && dockShown && !!selected?.tmux_session.up && lowerFits(spaceH);
  const dockLower: Settings["dock_lower"] = lowerOn ? "terminal" : null;
  // What the UPPER half shows: never the section in the lower slot.
  const shownTab = upperTab(dockTabHere, dockLower);
  // ⌘J / the rail says "hide files" — leaving a full-pane reader behind would
  // make that a lie. Same for flipping the dock to the Terminal tab. Keyed on
  // `shownTab` (what is ON SCREEN), like every other reader of the tab.
  const filesDockShown = placeDock && eff.dock_open && shownTab === "files";
  const findDockTab = wsDock ? (wsTerminal ? "terminal" : null) : shownTab;
  useEffect(() => { if (!filesDockShown) setReading(false); }, [filesDockShown]);

  // A find bar cannot outlive the thing it is searching. Closing the dock,
  // flipping its tab, leaving reading mode or switching place all unmount the
  // surface — without this the state would say "open" against nothing, and the
  // next ⌘F on that surface would look like a no-op (same value, no re-render).
  useEffect(() => { if (!dockShown) setFindOn((f) => (f === "dock" || f === "lower" ? null : f)); }, [dockShown]);
  useEffect(() => { setFindOn((f) => (f === "dock" ? null : f)); }, [findDockTab]);
  useEffect(() => { if (!lowerOn) setFindOn((f) => (f === "lower" ? null : f)); }, [lowerOn]);
  useEffect(() => { if (!reading) setFindOn((f) => (f === "read" ? null : f)); }, [reading]);
  // The reader covers the dock, so a dock bar opened behind it is invisible —
  // and its highlights would sit painted on a file nobody can see.
  useEffect(() => { if (reading) setFindOn((f) => (f === "dock" || f === "lower" ? null : f)); }, [reading]);
  // The main pane unmounts when the session goes down. Without this `findOn`
  // stays "main", and the next TerminalPane — a brand new session — mounts
  // with a find bar already open on it.
  useEffect(() => {
    if (!selected?.tmux_session.up) setFindOn((f) => (f === "main" ? null : f));
  }, [selected?.tmux_session.up]);
  useEffect(() => { setFindOn(null); }, [sel?.repo, sel?.slug]);

  useLayoutEffect(() => {
    const root = document.documentElement.style;
    root.setProperty("--nav-w", `${fit.navW}px`);
    root.setProperty("--dock-w", `${fit.dockW}px`);
  }, [fit.navW, fit.dockW]);

  // ctx target derived live from ws (a refresh while the menu is open must not go stale)
  const ctxPlace: Place | null =
    ctx?.kind === "place"
      ? ws?.projects.find((v) => v.root === ctx.repo)?.snapshot?.places.find((pl) => pl.slug === ctx.slug) ?? null
      : null;
  // Same rule for the status sheet: it outlives the menu that opened it, and its
  // action row acts on the place — so it must act on THIS tick's Place, not the
  // one that happened to be under the cursor when the menu was raised.
  const statusPlace: Place | null = statusSheet
    ? ws?.projects.find((v) => v.root === statusSheet.repo)?.snapshot?.places.find((pl) => pl.slug === statusSheet.slug) ?? null
    : null;
  // A status sheet is about the place you were looking AT. Moving the selection
  // (⌘K, a nav click, Home, a place created or removed) moves on from it, so the
  // sheet goes with it rather than hanging over a different worktree's window
  // still titled with the old one — which is also how the sheet and the inline
  // panel below it would end up mounted for two different places at once. Keyed
  // on the two primitives, never on `sel` itself: `setSel` writes a fresh object
  // and this would then fire on every identity change.
  //
  // Session DEATH under an open sheet is deliberately not handled here — the
  // sheet stays, because yanking a check mid-read is worse than the duplicate
  // it would avoid, and the inline host suppresses its own body instead.
  useEffect(() => {
    setStatusSheet(null);
  }, [sel?.repo, sel?.slug]);
  // Same rule for the remove dialog, which outlives the menu that opened it and
  // sits open across refresh ticks: the risks it lists (dirty count, unpushed
  // commits, live session) are only honest if the Place is this tick's.
  const rmSnap = rm ? ws?.projects.find((v) => v.root === rm.repo)?.snapshot ?? null : null;
  const rmPlace: Place | null = rmSnap?.places.find((pl) => pl.slug === rm!.slug) ?? null;
  // The target disappeared under the dialog (the CLI removed it, or another
  // Mac's sync did). Drop the dialog rather than leaving a modal about nothing.
  //
  // Keyed on "the snapshot LISTS this project and the slug is not in it", never
  // on `!rmPlace` alone: `list_workspace` returns a null snapshot for ANY failed
  // sweep (lib.rs) and refresh commits that wholesale, so one errored tick would
  // otherwise dismiss an open destructive-action dialog — wiping the checkboxes
  // and any refusal text mid-read, which reads as the app deciding for you.
  useEffect(() => {
    if (rm && rmSnap && !rmPlace) { setRm(null); setRmErr(""); }
  }, [rm, rmSnap, rmPlace]);

  // if a refresh removes the ctx target, finalize the close (else a stale ctx
  // resurrects the menu — with its armed Close session — when the target
  // reappears; the project branch below still guards an armed remove)
  useEffect(() => {
    if (!ctx || !ws) return;
    // BOTH branches must clear the arm (closeCtx's contract, inlined here to keep
    // this effect's deps stable): a vanished target must never leave confirmRm
    // armed — for the project branch that would resurrect a one-click remove.
    if (ctx.kind === "place" && !ctxPlace) { setCtx(null); setConfirmRm(null); }
    // A root that left the registry is still a row under the workspace that
    // references it (its menu has Remove from workspace and Move up/down), so
    // the menu stays while that workspace still holds it.
    const held = !!ctx.kind && ctx.kind === "project" && !!ctx.ws
      && !!wsList?.workspaces.find((w) => w.id === ctx.ws)?.projects.some((p) => p.root === ctx.root);
    if (ctx.kind === "project" && !held && !ws.projects.some((v) => v.root === ctx.root)) { setCtx(null); setConfirmRm(null); }
  }, [ctx, ctxPlace, ws, wsList]);

  /** Apply a DECLARED change to the workspace already in hand, so the UI shows
   *  it now instead of after a full git sweep.
   *
   *  `refresh()` re-snapshots EVERY registered project, and each snapshot fans
   *  out up to 16 concurrent git calls — ~0.3s for one project with nine
   *  worktrees, and seconds across a real workspace. Declared edits do not need
   *  to wait for any of that: the store write has already happened and the
   *  result is known in advance, so a name you just typed should appear at once.
   *  The refresh still follows and remains the source of truth; this only closes
   *  the gap until it lands.
   *
   *  ⚠ Never write the optimistic value into `lastSnap`. That is refresh's record
   *  of what the BACKEND last said, and a guess does not belong in it. CLEARING
   *  it is the opposite move and is required: `ws` now holds something the
   *  backend never produced, so the confirming refresh must be allowed to write
   *  even when the backend's answer matches what refresh last saw. Otherwise a
   *  write that changes nothing on disk — one that FAILED, a name retyped
   *  identically, a note blurred unedited — leaves the dedupe bailing against a
   *  snapshot that still describes the pre-patch world, and the optimistic value
   *  stands with nothing left to correct it. `""` never equals a real
   *  JSON.stringify, so the next refresh always lands; the dedupe resumes on the
   *  one after it, which is the idle case it was written for.
   *
   *  ⚠ Declared fields the backend copies through verbatim need no more than
   *  `patch`. `lifecycle` is the exception: `lifecycle_effective` is reconciled
   *  server-side from the declared label AND live tmux state, so patching the
   *  label ALONE would show a row disagreeing with its own badge until the
   *  refresh landed. A lifecycle patch must therefore arrive together with
   *  `effective` — the PREDICTED badge from dnd.ts `predictTier`, which mirrors
   *  `store::reconcile` exactly (dnd-check.mjs re-reads store.rs and goes red
   *  if the mirror drifts). The prediction, never the label: writing the label
   *  into the badge is precisely the disagreement this warning prevents. */
  const patchDeclared = (
    repo: string, slug: string, patch: Partial<NonNullable<Declared>>, effective?: string,
  ) => {
    // Outranks every read already in flight, the same way commitWs does. Those
    // reads were issued before the user typed this, so none of them can contain
    // it — letting one land would wipe the value back off the screen, and the
    // confirming refresh (issued after this, so higher-ticketed) still corrects
    // whatever the guess got wrong.
    refreshDone.current = ++refreshSeq.current;
    lastSnap.current = ""; // force the confirming refresh to land — see above
    setWs((cur) =>
      !cur ? cur : {
        projects: cur.projects.map((pv) =>
          pv.root !== repo || !pv.snapshot
            ? pv
            : {
                ...pv,
                snapshot: {
                  ...pv.snapshot,
                  places: pv.snapshot.places.map((p) =>
                    p.slug !== slug ? p : {
                      ...p,
                      ...(effective === undefined ? null : { lifecycle_effective: effective }),
                      declared: { ...(p.declared ?? {}), ...patch },
                    },
                  ),
                },
              },
        ),
      },
    );
  };

  const mutate = async (p: Promise<unknown>) => {
    try { await p; } catch (e) { fail(e); }
    // Re-read either way. A failed declared edit has usually left an optimistic
    // value on screen, and a failed op can be a PARTIAL success in general (the
    // same reasoning runCmd states) — so the tree gets re-pulled regardless, and
    // the refresh corrects anything the optimism got wrong.
    await refresh();
  };
  // Returns the op's CmdResult (so callers can read result.slug), or null when
  // the invoke itself threw. On a non-ok result the error banner is set here —
  // and it OUTLIVES this call: nothing clears it until the user dismisses it or
  // the next command starts.
  const runCmd = async (name: string, args: Record<string, unknown>): Promise<CmdResult | null> => {
    try {
      // A command takes ownership of both banners for its whole run — including
      // refresh's claim on the error one, so a stale message cannot be retracted
      // out from under this op's own report.
      refreshErr.current = "";
      setErr("");
      setNotice("");
      const r = await invoke<CmdResult>(name, args);
      // Re-read state FIRST, report SECOND. A failed op is normally a PARTIAL
      // success (`cmd_new` deliberately leaves the worktree in place when tmux
      // fails), so the list has to be re-pulled either way — but the report must
      // be the last write to the banner, or it is set and then wiped a tick later
      // by the very refresh that shows what half-happened.
      await refresh();
      // EXIT_NEEDS_CONFIRM is not-ok but not a failure: the op stopped to ASK.
      // The caller arms a second click; a red banner would be a lie. That holds
      // even without a `needs_confirm` name — the session died while core was
      // asking about it, so the question is moot, not broken (the refresh above
      // shows the place dormant, and doClose says so, through `notice`, which
      // nothing here touches once the run has started).
      // EXIT_LAUNCH_REFUSED is a question too — "launch anyway?" — and the
      // caller asks it in a dialog that carries core's reason.
      if (!r.ok && r.code !== EXIT_NEEDS_CONFIRM && r.code !== EXIT_LAUNCH_REFUSED) setErr(r.output || `${name} failed (exit ${r.code})`);
      // Warnings on a SUCCESSFUL op used to go nowhere but app.log. That is fine
      // for cosmetic notes and wrong for the ones that change what a session can
      // do — an AI profile skipping a skill, or a launch that could not apply the
      // profile at all. Silence there reads as "it worked", so a degraded session
      // looked identical to a good one.
      else if (r.warnings?.length) setNotice(r.warnings.join(" · "));
      return r;
    } catch (e) {
      fail(e);
      return null;
    }
  };

  // Roots whose repo has no commits yet — the new-worktree form is useless there.
  const unbornProjects = useMemo(
    () => new Set((ws?.projects ?? []).filter((p) => p.snapshot?.unborn).map((p) => p.root)),
    [ws],
  );
  const addProject = async (into: string | null = null) => {
    try {
      const dir = await pickDirForHost("Add a git project");
      if (dir === null) return;
      setErr("");
      // Probe BEFORE add_project: a plain folder is a normal thing to pick for a
      // new project, and the answer is an offer (`git init`), not an error.
      const probe = await invoke<DirProbe>("probe_dir", { dir });
      if (!probe.is_git) {
        setInitAsk(dir);
        setInitInto(into);
        // The offer renders INSIDE the nav, so the nav has to be on screen —
        // and `initAsk` is one of the sticky conditions, so it stays there.
        revealNav(false);
        return;
      }
      setAddAsk({ dir, suggested: !!probe.plan_suggested, into });
    } catch (e) { fail(e); }
  };
  /** The project a write just added: the root present now and not before. */
  const newRoot = (before: Workspace | null, after: Workspace): string | null => {
    const had = new Set((before?.projects ?? []).map((p) => p.root));
    return after.projects.find((p) => !had.has(p.root))?.root ?? null;
  };
  /** Write a dialog's planning choice — only when it differs from the default
   *  (`pickToWrite`), so inherit stays the common case. A refusal (full over a
   *  tracked `.planning/`, a path outside the repo) is said, and the project
   *  stays added at its default. */
  const applyPick = async (root: string | null, pick: PlanningPick) => {
    const w = pickToWrite(pick, planning?.default);
    if (!root || !w) return;
    try {
      setPlanning(await invoke<PlanningStatus>("set_project_planning", {
        root, level: w.level, planPath: w.level === "show" ? w.path : null, scope: w.level === "show" ? w.scope : null,
      }));
    } catch (e) {
      setNotice(`Added at your default planning — the choice was refused: ${String((e as { message?: string })?.message ?? e)}`);
    }
  };
  const confirmAdd = async (pick: PlanningPick) => {
    const ask = addAsk;
    if (!ask) return;
    setAddAsk(null);
    try {
      const before = ws;
      const rq = reqFor;
      const after = await invoke<Workspace>("add_project", { dir: ask.dir });
      await wsArrive(ask.into, before, after, ask.dir);
      commitWs(after);
      await reqArrive(rq, arrivedRoot((before?.projects ?? []).map((p) => p.root), after.projects.map((p) => p.root), ask.dir));
      await applyPick(newRoot(before, after), pick);
    } catch (e) { fail(e); }
  };
  const openNewProject = (into: string | null = null, seed: PlanSeed | null = null) => {
    closeCtx();
    setNpInto(into);
    setNpSeed(seed);
    setNpErr("");
    setNpOpen(true);
  };
  /** Browse… inside the dialog: the native picker fills the LOCATION FIELD and
   *  nothing else. It answers "which folder does this go in", never "create
   *  this" — the field stays the thing the Create button reads. */
  const browseLocation = async (): Promise<string | null> => {
    try {
      return await pickDirForHost("Where should the project live?");
    } catch (e) { fail(e); return null; }
  };
  /** `<location>/<name>` — created, `git init`-ed with a first commit and added
   *  to the workspace by one backend command (which re-validates both fields,
   *  refuses an existing target, and reuses the same `init_repo` path the
   *  add-a-plain-folder offer runs). Errors stay IN the dialog: the fields that
   *  caused them are still on screen and still editable. */
  const createProject = async (location: string, name: string, pick: PlanningPick) => {
    setNpBusy(true);
    setNpErr("");
    try {
      setErr("");
      const before = ws;
      const into = npInto;
      const rq = reqFor;
      const after = await invoke<Workspace>("create_project", { location, name });
      await wsArrive(into, before, after, null);
      commitWs(after);
      setNpOpen(false);
      await planArrive(npSeed, newRoot(before, after));
      await reqArrive(rq, newRoot(before, after));
      await applyPick(newRoot(before, after), pick);
      // The folder that just worked is the next dialog's default — for this
      // one and for "Clone from URL…" alike (one remembered answer).
      updateSettings({ projects_parent: location });
    } catch (e) {
      setNpErr(String((e as { message?: string })?.message ?? e));
      fail(e);
    } finally {
      setNpBusy(false);
    }
  };
  /** Where a new project should go, in order: the folder this workspace's
   *  projects already share (one answer for most people, and the right one), or
   *  `~/workspace` — a tilde path on purpose, since the backend expands it and
   *  it reads as a path rather than as somebody's username. */
  const defaultLocation = useMemo(() => {
    const parents = (ws?.projects ?? [])
      .map((p) => p.root.slice(0, p.root.lastIndexOf("/")))
      .filter(Boolean);
    const counts = new Map<string, number>();
    for (const p of parents) counts.set(p, (counts.get(p) ?? 0) + 1);
    let best = "";
    let n = 0;
    for (const [p, c] of counts) if (c > n) { best = p; n = c; }
    return settings.projects_parent || best || "~/workspace";
  }, [ws, settings.projects_parent]);

  const openClone = (into: string | null = null, seed: PlanSeed | null = null) => {
    closeCtx();
    setCloneInto(into);
    setCloneSeed(seed);
    setCloneErr("");
    setCloneNote("");
    setCloneProg(null);
    setCloneOpen(true);
  };
  /** Change… — fills the "Clone into" FIELD, starting from what it holds. */
  const browseCloneParent = async (): Promise<string | null> => {
    try {
      return await pickDirForHost("Clone into which folder?");
    } catch (e) { fail(e); return null; }
  };
  /** Clone, add, select. Every failure stays IN the dialog with the fields
   *  still editable; a cancel is not a failure and says so quietly. */
  const runClone = async (url: string, parent: string, name: string, pick: PlanningPick) => {
    const id = `clone-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    setCloneId(id);
    setCloneCancelling(false);
    setCloneErr("");
    setCloneNote("");
    setCloneProg(null);
    const onProgress = new Channel<CloneProgress>();
    onProgress.onmessage = (p) => setCloneProg(p);
    const into = cloneInto;
    const seed = cloneSeed;
    const rq = reqFor;
    try {
      setErr("");
      const done = await invoke<{ workspace: Workspace; root: string; dir: string; has_submodules: boolean }>(
        "clone_project", { id, url, parent, name: name || null, onProgress });
      await wsArrive(into, ws, done.workspace, done.root);
      commitWs(done.workspace);
      updateSettings({ projects_parent: parent });
      setCloneOpen(false);
      await planArrive(seed, done.root);
      await reqArrive(rq, done.root);
      await applyPick(done.root, pick);
      // The repo exists only now, so its `[plan]` suggestion is a line AFTER
      // the clone rather than a pre-set choice — and only while the project is
      // not already at full.
      const st = await invoke<PlanningStatus>("planning_status").catch(() => null);
      if (st) setPlanning(st);
      const eff = st?.projects.find((p) => p.root === done.root)?.effective;
      if (eff !== "full" && await invoke<boolean>("planning_suggested", { root: done.root }).catch(() => false))
        setPlanHint({ root: done.root, name: done.dir.split("/").filter(Boolean).pop() ?? done.dir });
      const pv = done.workspace.projects.find((p) => p.root === done.root);
      const main = pv?.snapshot?.places.find((p) => p.is_main);
      // Cloned from a plan: stay on its overview, where the next step is.
      if (main && !seed) selectSlug(done.root, main.slug);
      if (done.has_submodules)
        setNotice(`${done.dir} has submodules, which were not fetched — run \`git submodule update --init --recursive\` there if you need them.`);
    } catch (e) {
      if (isCloneError(e) && e.kind === "cancelled") setCloneNote("Cancelled — the partial clone was removed.");
      else setCloneErr(isCloneError(e) ? e.message : String((e as { message?: string })?.message ?? e));
    } finally {
      setCloneId(null);
      setCloneCancelling(false);
    }
  };
  const cancelClone = async () => {
    if (!cloneId) return;
    setCloneCancelling(true);
    try { await invoke<boolean>("clone_cancel", { id: cloneId }); } catch (e) { fail(e); }
  };
  const initRepo = async (dir: string) => {
    try {
      setErr("");
      const before = ws;
      const into = initInto;
      const after = await invoke<Workspace>("init_repo", { dir });
      await wsArrive(into, before, after, dir);
      commitWs(after);
      setInitAsk(null);
    } catch (e) { fail(e); }
  };
  const createInitialCommit = async (repo: string) => {
    try {
      setErr("");
      commitWs(await invoke<Workspace>("create_initial_commit", { repo }));
    } catch (e) { fail(e); }
  };
  const removeProject = async (root: string) => {
    try {
      commitWs(await invoke<Workspace>("remove_project", { root }));
      // untracking reports nothing either way, so the snapshot sweep can never
      // judge these keys — drop the panels here or they are stranded forever.
      // ONLY the panels, though: untracking is reversible and the backend keeps
      // its half of a tab's identity (shell-cwds.json survives for places still
      // on disk), so wiping the term_tab_* maps loses the names AND lets a
      // fresh "+" tab after re-add land on a surviving index, inheriting a cwd
      // it never visited.
      dropPanels((k) => k.startsWith(root + "|"), ["place_panels"]);
      // Untracked: its places are nowhere to go back to (`navAlive` would skip
      // them anyway — this is so the history stops carrying them).
      commitHist((h) => pruneNav(h, (l) => l.place?.repo === root));
      if (sel?.repo === root) setSel(null);
    } catch (e) { fail(e); }
  };
  /** The armed remove, confirmed: a project whose places have live sessions
   *  asks what to do with them (RemoveProjectDialog); one with none is removed
   *  at once, as it always was. An older host has no `project_sessions` and
   *  answers `unknown command`, so any failure to ask removes the old way —
   *  the arm was the confirmation then. */
  const confirmRemoveProject = async (root: string) => {
    let sessions: LiveSession[] = [];
    try {
      sessions = (await invoke<{ sessions?: LiveSession[] }>("project_sessions", { root })).sessions ?? [];
    } catch (e) {
      invoke("log_event", { level: "warn", msg: `project_sessions ${root}: ${String(e)}` }).catch(() => {});
    }
    if (sessions.length === 0) return removeProject(root);
    const name = ws?.projects.find((p) => p.root === root)?.name ?? basename(root);
    setRmProjErr("");
    setRmProj({ root, name, sessions });
  };
  /** "Close them + remove": each place through `close_place`, bound to the
   *  session the dialog showed, then the remove. A place that did not close
   *  keeps the project registered — the user asked for both, and doing half
   *  would hide what is still running. */
  const closeAndRemoveProject = async () => {
    if (!rmProj || rmProjBusy) return;
    const { root, sessions } = rmProj;
    setRmProjBusy(true);
    try {
      for (const slug of [...new Set(sessions.map((s) => s.slug))]) {
        // The place's own session (not a `~agent~` sidecar), when one was
        // listed: close takes the sidecars with it.
        const own = sessions.find((s) => s.slug === slug && !s.session.includes("~agent~"));
        const r = await invoke<CmdResult>("close_place", { repo: root, slug, yes: true, session: own?.session ?? null });
        if (!r.ok) {
          setRmProjErr(r.needs_confirm
            ? `${own?.session ?? slug} is no longer the session in ${slug} — ${r.needs_confirm} is. Nothing was closed there, and the project is still registered.`
            : (r.output || `closing ${slug} failed (exit ${r.code})`) + " The project is still registered.");
          await refresh();
          return;
        }
      }
      setRmProj(null);
      await removeProject(root);
    } catch (e) {
      setRmProjErr(String(e));
    } finally {
      setRmProjBusy(false);
    }
  };
  // Two-click arm for the project ctx-menu item (shares confirmRm with the two
  // Close-session arms; key namespaced "proj|" so it never collides). Removing a
  // PLACE holds no arm at all any more — that one is RemoveDialog.
  const removeProjectCtx = (root: string) => {
    const key = `proj|${root}`;
    if (confirmRm !== key) { setConfirmRm(key); return; } // arm; menu stays open
    closeCtx();
    void confirmRemoveProject(root);
  };
  // Two-click arm for the project-header ✕ (key namespaced "hdr|"). Unlike the
  // popover surfaces there's no dismissal path to clear the arm, so it also
  // auto-disarms after a few seconds (effect below) and on selection change.
  const removeProjectHdr = (root: string) => {
    const key = `hdr|${root}`;
    if (confirmRm !== key) { setConfirmRm(key); return; }
    setConfirmRm(null);
    void confirmRemoveProject(root);
  };
  // ── named workspaces (`workspaces.ts`) ──
  // The view showing. Workspaces only once the list has loaded: a window that
  // cannot reach the console rows (remote) has no switch and stays here.
  // Named workspaces left the beta on 2026-11-14 (beta.ts): no flag decides
  // this any more.
  const navView: NavView = wsList && settings.nav_view === "workspaces" ? "workspaces" : "projects";
  // Settings → Layout → "Show Everything Else in Workspaces", off: the view
  // holds named workspaces only. With none it is empty (the owner chose that
  // over the group), and its empty line offers All projects.
  const eeHidden = !settings.nav_ee_in_workspaces;
  /** What a hidden project needs of the person, for the switch's All
   *  projects side: a waiting place first, then work not seen yet. A busy one
   *  needs nobody, so it marks nothing. Over every place, not the filtered
   *  ones (the attention count's rule). */
  const hiddenNeeds = (places: readonly Place[]): Rollup => places.some((p) => activityOf(p) === "waiting") ? "waiting" : places.some((p) => unreadOf(p)) ? "done" : "";
  const eeNeeds: Rollup = eeHidden && navView === "workspaces" ? hiddenNeeds(
    (everythingElse(wsList, (ws?.projects ?? []).map((v) => v.root))?.projects ?? [])
      .flatMap((p) => ws?.projects.find((v) => v.root === p.root)?.snapshot?.places ?? []),
  ) : "";
  const setNavView = (v: NavView) => { if (v !== settings.nav_view) updateSettings({ nav_view: v }); };
  /** Every row answers with the whole list; a failure is the error banner
   *  and leaves the list as it was. */
  /** The Ideas window reads its workspace chips again (`WS_CHANGED_KEY`'s
   *  `storage` event, which this window's own write does not hear). */
  const wsTell = () => { try { window.localStorage.setItem(WS_CHANGED_KEY, String(Date.now())); } catch { /* it reads on focus */ } };
  const wsRun = (cmd: string, args: Record<string, unknown>): Promise<WsList | null> =>
    invoke<WsList>(cmd, args).then((l) => { setWsList(l); wsTell(); return l; }).catch((e) => { fail(e); return null; });
  const wsById = (id: string) => wsList?.workspaces.find((w) => w.id === id) ?? null;
  // The workspaces' chats (workspace chats' beta), for the nav, ⌘K and the view.
  const wsChats = useWsChats(wsChatsOn && !!wsList, useMemo(() => (wsList?.workspaces ?? []).map((w) => w.id), [wsList]), wsList);
  // Its linked ideas' conversations (slice 1 of docs/proposals/ideas-and-workspaces.md):
  // listed beside its own chats where the Chats card is, opened in the Ideas window.
  const ideaConvsOn = ideasOn && wsChatsOn;
  const ideaConvs = useIdeaConvs(ideaConvsOn && !!wsList, useMemo(() => (wsList?.workspaces ?? []).map((w) => w.id), [wsList]), wsList);
  const wsMem = useWsMemory(wsChatsOn && !!wsList, useMemo(() => (wsList?.workspaces ?? []).map((w) => w.id), [wsList]));
  const chatWaits = (wsList?.workspaces ?? []).some((w) => wsChats.rows(w.id).some((x) => x.state === "waiting"));
  // A workspace chat, or its fold, that stops on a person is told like a
  // place's agent: the same setting, and notify.ts's once-only rule on a set
  // of its own (`needsYouKeys`), so a reload or a replayed push is a baseline.
  // Its own notifier, so a session name never meets a place's path.
  const chatNotifier = useRef(newNotifier());
  useEffect(() => {
    const ev = wsChats.sessions;
    if (!ev) { chatNotifier.current = newNotifier(); return; }
    const names = (id: string, conv: string) => ({ ws: wsById(id)?.name ?? null, chat: wsChats.of(id)?.chats.find((c) => c.id === conv)?.title ?? null });
    for (const key of onWaitingSnapshot(chatNotifier.current, needsYouKeys(ev), Date.now(), notifyMode.current, document.visibilityState === "hidden")) {
      const { title, body } = needsYouWords(key, ev, names);
      notify(title, body);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wsChats.sessions]);
  // Re-read whenever the registry's roots change: "not registered" is the
  // registry's answer, joined in by the row.
  const wsRegKey = (ws?.projects ?? []).map((pv) => pv.root).join("\n");
  // A refused read (e.g. serve's transient "busy") is not evidence that
  // workspaces disappeared. Keep the last good list and retry, including on
  // first load. Recovery must not depend on already having a list: otherwise
  // null hides the view switch AND removes the only focus recovery listener.
  useEffect(() => {
    // A remote window cannot use this console-shaped list.
    if (remoteHost() !== null) { setWsList(null); return; }
    let alive = true;
    let pending = false;
    let dirty = false;
    let retryDelay = 3000;
    let retry: number | undefined;
    const pull = () => {
      if (!alive) return;
      if (pending) { dirty = true; return; }
      window.clearTimeout(retry);
      pending = true;
      invoke<WsList>("workspaces_list")
        .then((l) => {
          if (!alive) return;
          retryDelay = 3000;
          setWsList((cur) => JSON.stringify(cur) === JSON.stringify(l) ? cur : l);
        })
        .catch(() => {
          if (!alive) return;
          retry = window.setTimeout(pull, retryDelay);
          retryDelay = Math.min(retryDelay * 2, 60000);
        })
        .finally(() => {
          pending = false;
          // Focus/storage can announce a change after this read started.
          // Coalesce those signals into one fresh read, even after failure.
          if (alive && dirty) { dirty = false; retryDelay = 3000; pull(); }
        });
    };
    const again = () => { retryDelay = 3000; pull(); };
    const onStorage = (e: StorageEvent) => { if (e.key === WS_CHANGED_KEY) again(); };
    window.addEventListener("storage", onStorage);
    window.addEventListener("focus", again);
    again();
    return () => {
      alive = false;
      window.clearTimeout(retry);
      window.removeEventListener("storage", onStorage);
      window.removeEventListener("focus", again);
    };
  }, [wsRegKey]);
  /** Adding never asks. */
  const wsAddProject = (id: string, root: string) => {
    const w = wsById(id);
    if (!w || w.projects.some((p) => p.root === root)) return;
    void wsRun("workspace_set_projects", { id, roots: rootsWith(w, root) });
  };
  /** A workspace menu's New project / Add existing / Clone, once the project
   *  is registered: put it in workspace `id` (null = opened from the nav
   *  footer, nothing to do). Awaited BEFORE the caller commits the new
   *  registry, whose re-key re-reads the list — so that read sees this write.
   *  The list is read fresh: the dialog may have sat open while it changed. A
   *  failure is said and leaves the project registered, outside the workspace. */
  const wsArrive = async (id: string | null, before: Workspace | null, after: Workspace, dir: string | null) => {
    if (!id) return;
    const root = arrivedRoot((before?.projects ?? []).map((p) => p.root), after.projects.map((p) => p.root), dir);
    if (!root) return;
    const l = await invoke<WsList>("workspaces_list").catch((e) => { fail(e); return null; });
    const w = l?.workspaces.find((x) => x.id === id);
    if (!l || !w) { if (l) setWsList(l); return; }
    if (w.projects.some((p) => p.root === root)) { setWsList(l); return; }
    await wsRun("workspace_set_projects", { id, roots: rootsWith(w, root) });
  };
  /** Taking a project out of a workspace (never out of the registry) offers
   *  Undo, which puts the list back exactly as it was. */
  const wsRemoveProject = (id: string, root: string) => {
    const w = wsById(id);
    if (!w) return;
    const prev = w.projects.map((p) => p.root);
    void wsRun("workspace_set_projects", { id, roots: rootsWithout(w, root) }).then((l) => {
      if (!l) return;
      // With Everything Else hidden, a project in no workspace any more
      // leaves this view: say where it is.
      const gone = !settings.nav_ee_in_workspaces && !l.workspaces.some((x) => x.projects.some((p) => p.root === root));
      setUndo({
        text: `${basename(root)} taken out of ${w.name}` + (gone ? ", now only in All projects" : ""),
        run: () => { setUndo(null); void wsRun("workspace_set_projects", { id, roots: prev }); },
      });
    });
  };
  /** Re-order the projects inside ONE workspace: the whole list through
   *  `workspace_set_projects` (it keeps the order given, and keeps a root that
   *  has left the registry). Optimistic, as `wsReorder` is, so the row does not
   *  snap back for the length of a round trip. `roots` is null at an edge. */
  const wsSetOrder = (id: string, roots: string[] | null) => {
    const w = wsById(id);
    if (!w || !roots || roots.join("\n") === w.projects.map((p) => p.root).join("\n")) return;
    const by = new Map(w.projects.map((p) => [p.root, p]));
    setWsList((cur) => cur && { workspaces: cur.workspaces.map((x) => x.id !== id ? x : { ...x, projects: roots.map((r) => by.get(r)!).filter(Boolean) }) });
    void wsRun("workspace_set_projects", { id, roots }).then((l) => { if (!l) invoke<WsList>("workspaces_list").then(setWsList).catch(() => {}); });
  };
  const wsMoveProject = (id: string, root: string, before: string | null) => {
    const w = wsById(id);
    if (w) wsSetOrder(id, rootsMoved(w, root, before));
  };
  /** A workspace card's color: one of `WS_COLORS`, or null for the theme's
   *  accent. Optimistic, as `wsReorder` is. */
  const wsSetColor = (id: string, color: WsColor | null) => {
    setWsList((cur) => cur && { workspaces: cur.workspaces.map((x) => x.id === id ? { ...x, color } : x) });
    void wsRun("workspace_set_color", { id, color }).then((l) => { if (!l) invoke<WsList>("workspaces_list").then(setWsList).catch(() => {}); });
  };
  const wsReorder = (ids: string[]) => {
    setWsList((cur) => cur && { workspaces: ids.map((i) => cur.workspaces.find((w) => w.id === i)!).filter(Boolean) });
    void wsRun("workspace_reorder", { ids }).then((l) => { if (!l) invoke<WsList>("workspaces_list").then(setWsList).catch(() => {}); });
  };
  /** A project waiting to go into the workspace being named ("Add to
   *  workspace ▸ New workspace…"). */
  const [wsNewWith, setWsNewWith] = useState<string | null>(null);
  const wsCreate = (name: string) => {
    const root = wsNewWith;
    setWsNaming(null);
    setWsNewWith(null);
    void wsRun("workspace_create", { name }).then((l) => {
      const made = l?.workspaces[l.workspaces.length - 1];
      if (made && root) void wsRun("workspace_set_projects", { id: made.id, roots: [root] });
    });
  };
  const wsRename = (id: string, name: string) => {
    setWsNaming(null);
    void wsRun("workspace_rename", { id, name });
  };
  /** Removing a workspace removes the list and nothing else — no project,
   *  place or branch. It asks (an armed second click), since its id cannot be
   *  given back. */
  const wsRemove = (id: string) => {
    const key = `ws|${id}`;
    if (confirmRm !== key) { setConfirmRm(key); return; }
    closeCtx();
    void (async () => {
      // A document of it whose text is saved nowhere is dealt with first: with
      // the workspace gone there would be no tab to see it in.
      if (mainDocRef.current?.ws === id && mainDocApi.current && !(await mainDocApi.current.leave())) { void showWsRef.current(id, mainDocRef.current.tab); return; }
      const l = await wsRun("workspace_remove", { id });
      if (!l) return;
      const moved = (l as WsList & { moved_to?: string | null }).moved_to;
      if (moved) setWsMoved(moved);
      commitHist((h) => pruneNav(h, (x) => x.ws?.id === id));
      setWsOpen((cur) => (cur === id ? null : cur));
      // Its dock's tabs, names, front tab and panels go with it, as a removed
      // place's do (the engine forgot its shells' directories and history).
      dropPanels((k) => k === wsDockKey(id));
    })();
  };
  const toggleWs = (key: string) =>
    updateSettings((prev) => ({ ws_collapsed: { ...prev.ws_collapsed, [key]: !prev.ws_collapsed?.[key] } }));
  const wsMenu = (e: React.MouseEvent, id: string) => {
    e.preventDefault();
    e.stopPropagation();
    setMenu(null);
    setConfirmRm(null);
    setCtx({ kind: "ws", x: e.clientX, y: e.clientY, id });
  };
  /** The same menu opened from a button, anchored under it. */
  const wsMenuAt = (e: React.MouseEvent, id: string) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    e.stopPropagation();
    setMenu(null);
    setConfirmRm(null);
    setCtx({ kind: "ws", x: r.left, y: r.bottom + 2, id });
  };
  const startNewWorkspace = (withRoot: string | null = null) => {
    closeCtx();
    setWsNewWith(withRoot);
    setNavView("workspaces");
    setWsNaming("new");
  };

  // ── a workspace's view (idea board phase 4; workspace-view-design.md) ──
  // Clicking a workspace's name shows it in the main area while no place is
  // selected; entering a place leaves it. Its parts are the betas' (`wsview.ts`):
  // with both off a name folds its card. Everything Else is no workspace and has
  // none. A share open as a guest covers the main area, so it closes, as it does
  // for a place.
  const tabsOn = wsTabs({ ideas: ideasOn, chats: wsChatsOn });
  // A text that can be saved nowhere keeps its workspace's view and its own tab,
  // whatever the betas say, until it is.
  const docRescue = docStuck !== null && mainDoc?.ws ? { ws: mainDoc.ws, tab: mainDoc.tab } : null;
  const viewOn = frameOn || docRescue !== null;
  const tabsOf = (id: string | null) => (id ? tabsWith(tabsOn, id, docRescue) : tabsOn);
  const wsTabNow = tabOr(wsTab, tabsOf(wsOpen));
  /** The workspace on screen. `selected`, not `sel`: what the main area draws. */
  const ideaShown = !sel && !wsOpen && ideaOpen !== null && remoteHost() === null && (ideasOn || (docStuck !== null && mainDoc?.tab === "idea"));
  useEffect(() => { if (!ideaShown) setIdeaHistory(0); }, [ideaShown]);
  const wsShown = !ideaShown && viewOn && !(selected && sel) && wsOpen ? wsById(wsOpen) : null;
  const mainDocRef = useRef(mainDoc);
  mainDocRef.current = mainDoc;
  /** The document a tab of a workspace shows: its plan, or the idea picked (the
   *  last one picked there, else the first linked). As the overview resolves
   *  them once it is here: an id that was merged away names what took it. */
  const memPath = (id: string): string => { const t = wsTrail[id]; return t?.paths[t.at] ?? "MEMORY.md"; };
  const tabDoc = (id: string, tab: WsTab, pick?: string): DocTarget | null => {
    const w = wsById(id);
    const ov = wsOv?.id === id ? wsOv.ov : null;
    if (tab === "plan") {
      if (!w?.plan) return null;
      if (ov?.plan?.id === w.plan) return ov.plan.live ? { source: ideaSource, name: ov.plan.live } : null;
      return { source: ideaSource, name: w.plan };
    }
    if (tab === "memory") {
      // The file last read there, else the index. Not a text: no document, its
      // preview stands in the pane's place. No memory: nothing yet.
      const v = wsMem.of(id);
      const path = pick ?? memPath(id);
      if (!v?.made) return null;
      const f = fileOf(v, path);
      return f && f.kind !== "text" ? null : { source: memoryDocs(id), name: path };
    }
    if (tab !== "ideas") return null;
    const linked = ov ? ov.ideas.flatMap((i) => (i.live ? [i.live] : [])) : w?.ideas ?? [];
    const name = pick ?? wsPick[id] ?? linked[0];
    return name ? { source: ideaSource, name } : null;
  };
  /** Show a workspace's tab. Changing tab leaves the open document, and leaving
   *  saves it: while its text cannot be saved the tab does not change, and its
   *  banner says why. Another workspace, like a place, is never refused: the
   *  document waits where it is (and is gone to when the tab needs the pane). */
  const wsGoSeq = useRef(0);
  const ideaOpenRef = useRef(ideaOpen);
  ideaOpenRef.current = ideaOpen;
  const wsOpenRef = useRef(wsOpen);
  wsOpenRef.current = wsOpen;
  const showWs = async (id: string, tab: WsTab, o: { doc?: string; startIn?: "edit" | "title"; here?: boolean; chat?: string | null; dock?: "keep" | "panel" | "terminal" } = {}): Promise<boolean> => {
    if (!viewOn || id === EVERYTHING_ELSE_ID) return false;
    const n = ++wsGoSeq.current;
    const to = tabOr(tab, tabsOf(id));
    const want = tabDoc(id, to, o.doc);
    const cur = mainDocRef.current;
    const stays = cur && cur.ws === id && cur.tab === to && (want ? sameDoc(cur, want) : to !== "memory");
    if (cur && !stays && mainDocApi.current) {
      const from = { sel: selRef.current, ws: wsOpenRef.current, idea: ideaOpenRef.current };
      const ok = await mainDocApi.current.leave();
      // A save may take a while, and a newer click wins: another tab, a place, Home.
      if (n !== wsGoSeq.current || from.sel !== selRef.current || from.ws !== wsOpenRef.current || from.idea !== ideaOpenRef.current) return false;
      if (!ok && cur.ws !== null && !wsById(cur.ws)) {
        // Its workspace was removed elsewhere: it is shown, with its banner, here.
        const here: MainDoc = { ...cur, ws: id, tab: "ideas" };
        setMainDoc(here);
        closeShare();
        setSel(null);
        setWsOpen(id);
        setWsTab("ideas");
        return false;
      }
      if (!ok && (cur.ws === id || want)) {
        closeShare();
        setSel(null);
        setWsOpen(cur.ws);
        if (cur.tab !== "idea") setWsTab(cur.tab);
        else setIdeaOpen(cur.name);
        return false;
      }
    }
    closeShare();
    setSel(null);
    setIdeaOpen(null);
    setWsOpen(id);
    setWsTab(to);
    const dock = o.dock ?? (o.chat === undefined ? "panel" : "keep");
    if (dock !== "keep") {
      updatePanels({ dock_open: true }, { id, terminal: dock === "terminal" });
    } else if (o.chat && !settings.place_panels?.[wsDockKey(id)]) {
      updatePanels({ dock_open: true }, { id, terminal: false });
    }
    // The workspace already behind Disk, picked again: Disk gives way, as it
    // does to any other pick (the `[wsOpen]` effect sees no change here).
    if (!navApplying.current) closeDisk();
    // `chat` left out: the one that is there stays, beside another document.
    if (o.chat !== undefined) { setWsChat((c) => ({ ...c, [id]: o.chat ?? null })); setWsStart(null); }
    if (to === "ideas" && o.doc) setWsPick((p) => ({ ...p, [id]: o.doc! }));
    if (to === "memory") setWsTrail((t) => (o.doc || !t[id] ? { ...t, [id]: trailTo(t[id] ?? trailStart(), o.doc ?? "MEMORY.md") } : t));
    if (!want || (to !== "plan" && to !== "ideas" && to !== "memory")) return true;
    if (o.here) setFloated((f) => (sameDoc(f, want) ? null : f));
    else if (sameDoc(floated, want)) return true;
    if (stays) { if (o.startIn) mainDocApi.current?.edit(); return true; }
    docBefore.current = mainDocRef.current;
    setMainDoc({ ws: id, tab: to, ...want, startIn: o.startIn });
    return true;
  };
  const showWsRef = useRef(showWs);
  showWsRef.current = showWs;
  /** A workspace's name: its Overview, in the whole room. */
  const openWsOverview = (id: string) => { void showWsRef.current(id, "overview", { chat: null }); };
  /** A chat, in the middle. The documents keep their tab. */
  const openChat = (id: string, conv: string) => void showWs(id, wsShown?.id === id ? wsTabNow : "memory", { chat: conv });
  /** Before an act of workspace `id`'s chats or of its memory's history: the
   *  document of it that is open here is in its file. `false`: it cannot be, the act
   *  does not start, and the text is shown with why. */
  const docSaved = async (id: string): Promise<boolean> => {
    const cur = mainDocRef.current;
    if (!cur || cur.ws !== id || !mainDocApi.current || await mainDocApi.current.leave()) return true;
    const now = mainDocRef.current;
    if (now?.ws) void showWsRef.current(now.ws, now.tab);
    setNotice("Not done: a document of this workspace has text that is not saved. Keep yours or reload it first.");
    return false;
  };
  const startingChat = useRef(false);
  /** `tidy`: Tidy…, the same start on the engine's tidy file. */
  /** What a workspace's New chat starts on (`wschats.ts` `pickFor`). */
  const chatPick = (id: string) => pickFor(settings.ws_chat_pick?.[id], wsChats.of(id)?.harnesses);
  const chatMore = (id: string, testid: string) => (
    <NewChatMore picks={wsChats.of(id)?.harnesses} value={chatPick(id)} busy={wsStart?.ws === id && wsStart.why === null} testid={testid} onError={fail}
      start={(p) => { updateSettings((prev) => ({ ws_chat_pick: { ...(prev.ws_chat_pick ?? {}), [id]: p } })); void startChat(id, false, p); }} />
  );
  const startChat = async (id: string, tidy = false, pick?: ChatPick) => {
    if ((wsStart && wsStart.why === null) || startingChat.current) return;
    // One press at a time: what follows may wait for a save.
    startingChat.current = true;
    try {
      if (!(await docSaved(id))) return;
      const dock = settings.place_panels?.[wsDockKey(id)] ? "keep" : "panel";
      if (!(await showWs(id, wsShown?.id === id ? wsTabNow : "memory", { chat: null, dock }))) return;
    } finally { startingChat.current = false; }
    setWsStart({ ws: id, why: null, tidy });
    const got = await wsChats.start(id, tidy, tidy ? undefined : pick ?? chatPick(id));
    // A workspace's first chat makes its memory.
    void wsMem.refresh(id);
    if ("refused" in got) { setWsStart({ ws: id, why: got.refused, tidy }); return; }
    setWsStart(null);
    setWsChat((c) => ({ ...c, [id]: got.conv }));
  };
  useEffect(() => { if (sel) { setWsOpen(null); setIdeaOpen(null); } }, [sel]);
  // Disk is drawn OVER what is selected and never changes it, so closing it
  // (✕, Escape) is back where you were. A place or a workspace view picked
  // while it is up takes the panes instead — unless history is putting an
  // entry back, which says itself whether Disk is part of it (`navApply`).
  // Keyed on `sel` itself, not its place: a click on the place already
  // selected is a pick too (`selectPlace` hands a new object).
  useEffect(() => { if (!navApplying.current) setDiskOpen(null); }, [sel]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (wsOpen && !navApplying.current) setDiskOpen(null); }, [wsOpen]); // eslint-disable-line react-hooks/exhaustive-deps
  /** Every step inside Disk comes through here, and each is a history entry
   *  (the observer below sees `diskOpen` change). */
  const openDisk = (s: DiskScope) => {
    closeShare();
    closeCtx();
    setDiskOpen(s);
    setDiskPath(null);
  };
  const closeDisk = () => { setDiskOpen(null); setDiskPath(null); };
  useEffect(() => { if (!viewOn) setWsOpen(null); }, [viewOn]);
  // A workspace's plan, or its first idea, arrives or goes while its tab is up.
  const planHere = wsShown?.plan ?? null;
  const anyIdea = (wsShown?.ideas ?? []).length > 0;
  const madeHere = !!(wsShown && wsMem.of(wsShown.id)?.made);
  useEffect(() => {
    if (!wsShown || (wsTabNow !== "plan" && wsTabNow !== "ideas" && wsTabNow !== "memory")) return;
    const cur = mainDocRef.current;
    if (wsTabNow === "memory") { if (madeHere && !(cur?.ws === wsShown.id && cur.tab === "memory")) void showWsRef.current(wsShown.id, "memory", { dock: "keep" }); return; }
    if (wsTabNow === "plan" && !planHere) {
      if (cur?.ws === wsShown.id && cur.tab === "plan") void leaveMainDoc();
    } else if (wsTabNow === "plan" || (anyIdea && !(cur?.ws === wsShown.id && cur.tab === "ideas"))) void showWsRef.current(wsShown.id, wsTabNow, { dock: "keep" });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- what is behind the tab is the trigger
  }, [wsShown?.id, wsTabNow, planHere, anyIdea, madeHere]);
  // Looking at a workspace's memory is seeing what changed in it.
  const lastHere = wsShown ? wsMem.of(wsShown.id)?.last?.commit : undefined;
  const chatInCenter = wsShown && wsChatsOn && (wsStart?.ws === wsShown.id || !!wsChat[wsShown.id]);
  const memoryVisible = !diskOpen && !guestOpen && wsTabNow === "memory" && (!chatInCenter || (dockShown && !wsTerminal));
  const lookAt = wsMem.look;
  useEffect(() => { if (wsShown && memoryVisible && lastHere) lookAt(wsShown.id); }, [wsShown?.id, memoryVisible, lastHere, lookAt]); // eslint-disable-line react-hooks/exhaustive-deps
  /** Close the document open in the main area, if it can be left: `false` while
   *  its text is saved nowhere else. */
  const leaveMainDoc = async (): Promise<boolean> => {
    const cur = mainDocRef.current;
    if (mainDocApi.current && !(await mainDocApi.current.leave())) return false;
    // Only the one that was left: another may have opened meanwhile.
    setMainDoc((d) => (sameDoc(d, cur) ? null : d));
    return true;
  };
  // Its beta is off, or its workspace is gone: it is closed, once it is saved.
  // Ideas' documents are Ideas' beta, a memory's files workspace chats'.
  const docBeta = !mainDoc || (mainDoc.source === ideaSource ? ideasOn : wsChatsOn);
  const docWs = !mainDoc || mainDoc.ws === null || !wsList || !!wsById(mainDoc.ws);
  useEffect(() => { if (!docBeta || !docWs) void leaveMainDoc(); }, [docBeta, docWs, docStuck]); // eslint-disable-line react-hooks/exhaustive-deps
  /** The workspace whose plan and ideas are on screen: in its view, or in a
   *  place's dock. */
  const wsFor = wsOpen ?? (dockShown && shownTab === "workspace" ? placeWs?.id ?? null : null);
  // What the plan and the ideas say: read again on every list change and every
  // change in the ideas folder (`ideas:changed`). Ideas' own rows, its beta.
  useEffect(() => {
    if (!ideasOn || (!wsFor && !ideaOpen)) return;
    const un = listen<{ removed?: string[]; changed?: { id: string }[] }>("ideas:changed", (e) => {
      for (const id of e.payload?.removed ?? []) ideaGone.current.add(id);
      for (const d of e.payload?.changed ?? []) ideaGone.current.delete(d.id);
      setIdeasTick((n) => n + 1);
    });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, [ideasOn, wsFor, ideaOpen]);
  useEffect(() => {
    if (!ideasOn || remoteHost() !== null || (!wsFor && !ideaOpen)) { setWsOv(null); return; }
    let alive = true;
    if (wsFor) invoke<Overview>("workspace_overview", { id: wsFor })
      .then((ov) => { if (alive) setWsOv({ id: wsFor, ov, error: null }); })
      .catch((e) => { if (alive) setWsOv({ id: wsFor, ov: null, error: String(e) }); });
    invoke<{ ideas: { id: string | null; title: string; kind?: "idea" | "plan"; problem?: string }[] }>("ideas_list")
      .then((l) => { if (alive) setIdeaDocs(l.ideas.filter((d) => d.id && !d.problem).map((d) => ({ id: d.id!, title: d.title, kind: d.kind === "plan" ? "plan" : "idea" }))); })
      .catch(() => { if (alive) setIdeaDocs([]); });
    return () => { alive = false; };
  }, [ideasOn, wsFor, ideaOpen, wsList, ideasTick]);
  /** Open a plan or an idea in the workspace shown: its own plan on the Plan
   *  tab, anything else on Ideas (linked there or not). */
  /** ‹ › in a memory file: the files read there, one step. */
  const stepTrail = async (id: string, by: -1 | 1) => {
    const next = trailStep(wsTrail[id] ?? trailStart(), by);
    if (!next) return;
    if (mainDocApi.current && !(await mainDocApi.current.leave())) return;
    setWsTrail((t) => ({ ...t, [id]: next }));
    void showWs(id, "memory", { doc: next.paths[next.at] });
  };
  /** An idea is its own selection. A single document host survives the move
   *  from a workspace, retaining its draft until leave() has saved it. */
  const showIdea = async (id: string, startIn?: "edit" | "title"): Promise<boolean> => {
    if (!ideasOn || remoteHost() !== null) return false;
    const n = ++wsGoSeq.current;
    const from = { sel: selRef.current, ws: wsOpenRef.current, idea: ideaOpenRef.current };
    if (!sameDoc(mainDocRef.current, { source: ideaSource, name: id }) && mainDocApi.current && !(await mainDocApi.current.leave())) return false;
    if (n !== wsGoSeq.current || from.sel !== selRef.current || from.ws !== wsOpenRef.current || from.idea !== ideaOpenRef.current) return false;
    closeShare();
    setSel(null);
    setWsOpen(null);
    setIdeaOpen(id);
    if (!navApplying.current) closeDisk();
    docBefore.current = mainDocRef.current;
    setMainDoc({ source: ideaSource, name: id, ws: null, tab: "idea", startIn });
    return true;
  };
  const showIdeaRef = useRef(showIdea);
  showIdeaRef.current = showIdea;
  useEffect(() => { if (!ideasOn && docStuck === null) setIdeaOpen(null); }, [ideasOn, docStuck]);
  const openDocHere = (id: string, startIn?: "edit" | "title") => {
    if (!ideasOn) return;
    if (!wsOpen) { void showIdea(id, startIn); return; }
    if (id === tabDoc(wsOpen, "plan")?.name || id === wsById(wsOpen)?.plan) void showWs(wsOpen, "plan", { startIn });
    else void showWs(wsOpen, "ideas", { doc: id, startIn });
  };
  // A memory file that is not a text has its preview in the pane's place.
  const memFile = wsShown && wsTabNow === "memory" ? fileOf(wsMem.of(wsShown.id), memPath(wsShown.id)) : null;
  const docShown = (ideaShown && mainDoc?.tab === "idea") || wsShown !== null && mainDoc !== null && wsShown.id === mainDoc.ws && wsTabNow === mainDoc.tab && !(memFile && memFile.kind !== "text");
  /** Follow a link from a document: to where its source says. */
  const followDoc = (to: DocTarget) => {
    if (to.source === ideaSource) {
      if (!ideasOn) { setNotice("That is an idea, and Ideas is off (Settings → General → Beta features)."); return; }
      openDocHere(to.name);
    } else if (wsOpen) void showWs(wsOpen, "memory", { doc: to.name });
  };
  /** One of a workspace's memory files, in its tab; `null`: the index. */
  const openMemory = (id: string, path: string | null) => void showWs(id, "memory", { doc: path ?? "MEMORY.md" });
  const showChange = async (id: string, commit: string | null) => {
    const v = wsMem.of(id), f = fileOf(v, memPath(id));
    if (await showWs(id, "memory", f && f.kind !== "text" ? { doc: "MEMORY.md" } : {})) setMemAt((m) => ({ ws: id, commit, n: (m?.n ?? 0) + 1 }));
  };
  const makeMemory = async (id: string) => {
    setMemBusy(true);
    try { await wsMem.make(id); } catch (e) { fail(e); }
    finally { setMemBusy(false); }
  };
  /** Why a link in a memory file goes nowhere. */
  const memView = wsShown ? wsMem.of(wsShown.id) : undefined;
  const memLinkNote = useCallback((from: string, href: string) => memNote(memView, from, href), [memView]);
  // "It is still open in its workspace" is answered by going there.
  const docWaits = useRef<string | null>(null);
  useEffect(() => {
    if (docShown) setNotice((n) => (n === docWaits.current ? "" : n));
  }, [docShown]);
  /** Ask the Ideas window to open a document (Float, and its card's Show).
   *  `null`: it has it open. Else why not, and nothing has moved. */
  const floatHand = useCallback((doc: HandDoc | null): Promise<string | null> => {
    if (!ideasOn || !doc) return Promise.resolve("Ideas is off (Settings → General → Beta features).");
    return ask(windowEnv(), FLOAT, doc, () => invoke("open_companion"), "The Ideas window");
  }, [ideasOn]);
  const floatDoc = useCallback((to: DocTarget, ws: { id: string; name: string } | null): Promise<string | null> =>
    floatHand(to.source === ideaSource ? ideaHand(to.name) : ws ? { kind: "memory", ws: ws.id, name: ws.name, path: to.name } : null), [floatHand]);
  /** A workspace's row for an idea's conversation: that exact conversation, in
   *  the Ideas window's chat (the hand-off's `conv`). */
  const openIdeaConv = (r: IdeaConvRow) => {
    void floatHand({ kind: "idea", id: r.idea, conv: r.conv })
      .then((why) => { if (why) fail(`Could not open the conversation in the Ideas window: ${why}`); });
  };
  /** …and back: the Ideas window's Dock. Answered once the document is open. */
  const docking = useRef<{ a: Ask; to: DocTarget } | null>(null);
  const landedHere = (to: DocTarget, ok: boolean) => {
    const d = docking.current;
    if (!d || (ok && !sameDoc(d.to, to) && d.a.doc.kind === "memory")) return;
    docking.current = null;
    answer(windowEnv(), DOCK, d.a, ok ? { ok, doc: d.a.doc } : { ok, why: "The main window could not open it." });
  };
  useEffect(() => {
    if (!frameOn || !wsList) return;
    const look = async () => {
      const a = take(windowEnv(), DOCK);
      if (!a || a.doc.kind !== "memory") return;
      const { ws, path } = a.doc, to: DocTarget = { source: memoryDocs(ws), name: path };
      const no = (why: string) => answer(windowEnv(), DOCK, a, { ok: false, why });
      if (!wsChatsOn || !wsById(ws)) { no(wsChatsOn ? "The main window does not have that workspace any more." : "Workspace chats is off (Settings → General → Beta features)."); return; }
      if (sameDoc(mainDocRef.current, to)) {
        void showWsRef.current(ws, "memory", { doc: path, here: true });
        answer(windowEnv(), DOCK, a, { ok: true, doc: a.doc });
        return;
      }
      docking.current = { a, to };
      if (!(await showWsRef.current(ws, "memory", { doc: path, here: true })) && docking.current?.a === a) {
        docking.current = null;
        no("The main window has a document open with text that is not saved.");
      }
    };
    void look();
    const go = () => void look();
    const onStorage = (e: StorageEvent) => { if (e.key === DOCK.ask) go(); };
    window.addEventListener("focus", go);
    window.addEventListener("storage", onStorage);
    return () => { window.removeEventListener("focus", go); window.removeEventListener("storage", onStorage); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [frameOn, wsChatsOn, !!wsList]);
  /** The Ideas window asks to show a workspace ("Make workspace", "Open
   *  workspace ▸"), the same way round. */
  useEffect(() => {
    if (!ideasOn) return;
    const look = () => {
      let id: string | null = null;
      try {
        id = showRequest(window.localStorage.getItem(WS_SHOW_KEY), Date.now());
        if (id) window.localStorage.removeItem(WS_SHOW_KEY);
      } catch { return; }
      if (!id) return;
      setNavView("workspaces");
      openWsOverview(id);
      invoke<WsList>("workspaces_list").then(setWsList).catch(() => {});
    };
    const onStorage = (e: StorageEvent) => { if (e.key === WS_SHOW_KEY) look(); };
    look();
    window.addEventListener("focus", look);
    window.addEventListener("storage", onStorage);
    return () => { window.removeEventListener("focus", look); window.removeEventListener("storage", onStorage); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ideasOn]);
  // ── what a plan does (idea board phase 5) ──
  /** A plan's project is here: its line says so and the plan's workspace
   *  references it. The plan is read fresh for its mtime: a clone takes
   *  minutes, and the line is found by its name. */
  const planArrive = async (seed: PlanSeed | null, root: string | null) => {
    if (!seed?.plan) return;
    if (!root) { setNotice(`The project was added, but ${seed.name} could not be matched to it in the plan. Write its line by hand.`); return; }
    try {
      const v = await invoke<PlanView>("plan_read", { id: seed.plan });
      const c = setProjectCall(seed.plan, seed.name, root, v.doc.mtime_ms);
      const o = await invoke<ProjectSet>(c.cmd, c.args);
      if (o.workspace_error) setNotice(`The plan has it, but its workspace could not take it: ${o.workspace_error}`);
      setIdeasTick((n) => n + 1);
      setWsList(await invoke<WsList>("workspaces_list"));
    } catch (e) { fail(e); }
  };
  // ── a workspace chat's project requests (slice 3) ──
  const projReqs = useProjectRequests(wsChatsOn && !!wsShown, wsShown?.id ?? null);
  const [reqBusy, setReqBusy] = useState<string | null>(null);
  // A dialog closed without its work done leaves the request pending.
  useEffect(() => { if (!npOpen && !cloneOpen && !addAsk) setReqFor(null); }, [npOpen, cloneOpen, addAsk]);
  /** The dialog a request was reviewed in made `root`: record the answer. The
   *  engine says `partial` when it is not in the workspace yet. */
  const reqArrive = async (rq: { ws: string; id: string } | null, root: string | null) => {
    if (!rq) return;
    if (!root) { setNotice("The project was made, but which one could not be told: the request stays open. Answer it once the project is in the workspace."); return; }
    try {
      await invoke("project_request_answer", { id: rq.ws, req: rq.id, answer: "done", made: root });
    } catch (e) { fail(e); }
    void projReqs.refresh();
  };
  const reqAsk = (r: ProjReq) => `${chatNavName(r.ws, r.chat) ?? "a chat"}: ${r.why}`;
  /** Review…: the dialog the person would open themselves, filled in. */
  const reviewRequest = async (r: ProjReq) => {
    if (npOpen || cloneOpen || addAsk) { setNotice("Finish the Add project dialog that is open first."); return; }
    const ask = reqAsk(r);
    if (r.kind === "clone") { openClone(r.ws, { plan: "", name: "", url: r.url, folder: r.name, ask }); setReqFor({ ws: r.ws, id: r.id }); return; }
    if (r.kind === "create") { openNewProject(r.ws, { plan: "", name: "", folder: r.name, ask }); setReqFor({ ws: r.ws, id: r.id }); return; }
    try {
      const probe = await invoke<DirProbe>("probe_dir", { dir: r.dir });
      if (!probe.is_git) { setNotice(`${r.dir} is not a git repository (or is not there). The request stays open: decline it, or add the folder yourself.`); return; }
      setAddAsk({ dir: r.dir, suggested: !!probe.plan_suggested, into: r.ws, ask });
      setReqFor({ ws: r.ws, id: r.id });
    } catch (e) { fail(e); }
  };
  const declineRequest = async (r: ProjReq) => {
    setReqBusy(r.id);
    try { await invoke("project_request_answer", { id: r.ws, req: r.id, answer: "decline" }); } catch (e) { fail(e); }
    setReqBusy(null);
    void projReqs.refresh();
  };
  /** A partial request: the project exists, only the membership is left. */
  const addRequestMember = async (r: ProjReq) => {
    const w = wsById(r.ws);
    if (!w || !r.root) return;
    setReqBusy(r.id);
    if (w.projects.some((p) => p.root === r.root) || await wsRun("workspace_set_projects", { id: r.ws, roots: rootsWith(w, r.root) }))
      await reqArrive({ ws: r.ws, id: r.id }, r.root);
    setReqBusy(null);
  };
  /** A plan's "to clone" or "to create" project: the Add project dialogs,
   *  filled in and waiting for the person. */
  const bringProject = (plan: string, into: string | null, p: ProjectState) => {
    if (npOpen || cloneOpen) { setNotice("Finish the Add project dialog that is open first."); return; }
    if (p.state === "to-clone" && p.url) openClone(into, { plan, name: p.name, url: p.url });
    else if (p.state === "to-create" && p.path) {
      const at = newPath(p.path);
      openNewProject(into, { plan, name: p.name, location: at.location, folder: at.name });
    }
  };
  /** The Ideas window asks: a plan's project, or a place to show. The plan is
   *  read here; the key only names it. */
  const askRef = useRef<(raw: string | null) => void>(() => {});
  askRef.current = (raw) => {
    const a = mainAsk(raw, Date.now());
    if (!a) return;
    if (a.act === "place") { selectSlug(a.root, a.slug); return; }
    invoke<PlanView>("plan_read", { id: a.plan }).then((v) => {
      const p = v.project_states.find((x) => x.name === a.name);
      if (p) bringProject(a.plan, v.workspace?.id ?? null, p);
    }).catch(fail);
  };
  useEffect(() => {
    if (!ideasOn) return;
    const look = () => {
      let raw: string | null = null;
      try {
        raw = window.localStorage.getItem(MAIN_ASK_KEY);
        if (raw) window.localStorage.removeItem(MAIN_ASK_KEY);
      } catch { return; }
      askRef.current(raw);
    };
    const onStorage = (e: StorageEvent) => { if (e.key === MAIN_ASK_KEY && e.newValue) look(); };
    look();
    window.addEventListener("focus", look);
    window.addEventListener("storage", onStorage);
    return () => { window.removeEventListener("focus", look); window.removeEventListener("storage", onStorage); };
  }, [ideasOn]);
  // The item under review, and the one a place is picked for, in the overview.
  const [workReview, setWorkReview] = useState<WorkItem | null>(null);
  const [workPick, setWorkPick] = useState<WorkItem | null>(null);
  useEffect(() => { setWorkReview(null); setWorkPick(null); }, [wsOpen]);
  const ovHere = wsOv && wsOv.id === wsOpen ? wsOv.ov : null;
  const activity = { busy: busyPaths, waiting: waitingPaths };
  const diskRoots = (ws?.projects ?? []).filter((p) => p.ok).map((p) => p.root).join("\n");
  useEffect(() => { if (diskRoots) disk.peek(diskRoots.split("\n")); }, [diskRoots, disk.peek]);
  // `refresh` drops a read only for a newer one's, so afterwards the list on
  // screen is newer than the ask; a failed one (`false`) settles nothing.
  const gonePlaces = useGone(ovHere ? missingPlaces(ovHere.work, ovHere.work_states, ws) : [],
    async () => { if ((await refresh()) === false) throw new Error("the places could not be read"); });
  const agentDefaults = { provider: settings.default_provider as string, models: settings.default_models as Record<string, string | undefined> };
  const ovItem = (line: number) => {
    const n = ovHere?.work?.findIndex((w) => w.line === line) ?? -1;
    return n < 0 ? null : { item: ovHere!.work![n], state: ovHere!.work_states[n], at: itemPlace(ovHere!.work![n], ovHere!.work_states[n], ws, activity, gonePlaces) };
  };
  const linkPlaceToItem = async (item: ItemRef, root: string, slug: string) => {
    const pl = ovHere?.plan;
    if (!pl?.live) return;
    try {
      const c = linkPlaceCall(pl.live, item, root, slug, pl.mtime_ms);
      await invoke(c.cmd, c.args);
      setNotice(`“${item.title}” has the place ${slug} now.`);
    } catch (e) { fail(e); }
    setIdeasTick((n) => n + 1);
  };
  const startItem = async (item: WorkItem, root: string, brief: string): Promise<StartDone> => {
    const pl = ovHere?.plan;
    if (!pl?.live) throw "The plan cannot be read.";
    const agent = agentFor(item, agentDefaults);
    if (agent.provider === "codex" && !(await ensureCodexCli("codex"))) throw "Codex's CLI is not installed.";
    const c = startCall(pl.live, item, root, brief, agent, pl.mtime_ms);
    try { return await invoke<StartDone>(c.cmd, c.args); }
    finally { setIdeasTick((n) => n + 1); void refresh(); }
  };
  /** "Make a plan" on a workspace with none: from its linked ideas, and its own. */
  const makePlanHere = async (id: string) => {
    const ideas = ovHere?.ideas.flatMap((i) => (i.live ? [i.live] : [])) ?? [];
    if (!ideas.length) return;
    try {
      const c = makePlanCall(ideas, wsById(id)?.name);
      const made = await invoke<{ id: string }>(c.cmd, c.args);
      await wsCall(setPlanCall(id, made.id));
    } catch (e) { fail(e); }
    setIdeasTick((n) => n + 1);
  };
  const wsCall = (c: { cmd: string; args: Record<string, unknown> }) => wsRun(c.cmd, c.args);
  /** New idea, from a workspace's view: made, linked here, and open in Edit with
   *  its title selected. A link that fails leaves it made and open, says so, and
   *  the Ideas tab keeps it in the list with Link. */
  const newIdeaHere = async (id: string) => {
    let made: { id: string };
    try { made = await invoke<{ id: string }>("idea_create", { title: null }); } catch (e) { fail(`Could not make a new idea: ${String(e)}`); return; }
    setIdeasTick((n) => n + 1);
    const c = linkIdeaCall(id, made.id);
    try { setWsList(await invoke<WsList>(c.cmd, c.args)); wsTell(); } catch (e) {
      fail(`Made the new idea, but could not link it to this workspace: ${String(e)}. It is open here; Link puts it in the workspace.`);
    }
    openDocHere(made.id, "title");
  };
  const wsLite = () => (wsList?.workspaces ?? []).map((w) => ({ id: w.id, plan: w.plan ?? null, ideas: w.ideas ?? [] }));

  // Auto-disarm the TIMED arms: the project-header ✕ ("hdr|") and both Close
  // arms ("close|" bare, "closectx|" in the menu). The first two have no popover
  // to dismiss them at all; the ctx one does, but a menu can sit open for hours
  // and an armed whole-session kill must expire like any other offer. The
  // remaining popover arm ("proj|") is cleared by its own close path.
  // `closeSess` is a dep so a re-arm that names a DIFFERENT session (the one
  // that took the place while the first arm sat) gets a full window of its own
  // rather than the remainder of the window raised for the session that is gone.
  useEffect(() => {
    if (!isBareArm(confirmRm)) return;
    const t = setTimeout(() => setConfirmRm(null), 4000);
    return () => clearTimeout(t);
  }, [confirmRm, closeSess]);
  // Clear any bare arm when the selection changes (a switch of focus means the
  // destructive intent is stale).
  useEffect(() => {
    setConfirmRm((c) => (isBareArm(c) ? null : c));
  }, [sel]);

  // Every ctx-menu dismissal goes through here: an armed confirmRm must NEVER
  // survive the menu (it would leak into the topbar ⋯ popover as one-click remove).
  const closeCtx = () => {
    setCtx(null);
    setConfirmRm(null);
  };

  // Same guarantee for the topbar Lifecycle/⋯ popover: dismissing it must also
  // disarm the ⋯ "Remove worktree…" confirm — otherwise a stray arm survives and
  // reopening ⋯ shows a pre-armed one-click destructive remove.
  const closeMenu = () => {
    setMenu(null);
    setConfirmRm(null);
  };
  useEscape(closeMenu, menu === "more" && !settings.quiet_chrome);
  useEffect(() => {
    if (settings.quiet_chrome && menu === "more") closeMenu();
  }, [settings.quiet_chrome, menu]);

  // Browsing verb: point at a place, change nothing about it.
  //
  // CONTRACT: selecting must NEVER create a tmux session and must NEVER stamp
  // recency. That is the whole reason it exists apart from `enterPlace` — a
  // click that opened a session made every browsed place "active" and pushed
  // `last_opened_epoch` to now, so the two signals the app reasons with (is a
  // session up, when was I last here) recorded browsing rather than working.
  // Keeping this select-only is what makes `last_opened_epoch` an honest "I was
  // there"; the health check reads it. No `setTermFocus` bump either: there may
  // be no terminal to hand the keyboard to, and selection alone should not steal
  // focus from the nav you are arrowing through.
  const selectPlace = (repo: string, p: Place) => selectSlug(repo, p.slug);
  /** The same verb addressed by slug — the nav filter's Enter has a row element,
   *  not a `Place` (see `enterFirstMatch`). */
  const selectSlug = (repo: string, slug: string) => {
    closeShare();
    setSel({ repo, slug });
    setMenu(null);
    closeCtx();
  };

  // THE primary verb: inhabit a place — stamp recency, ensure its session, select it.
  // `fresh` skips the AI auto-resume. Explicit opts.fresh (right-click override)
  // wins; otherwise the ai_auto_resume setting decides — OFF → default opens are
  // fresh. (Backend no-ops resume unless the AI command is claude anyway.)
  // Only EXPLICIT gestures reach here: double-click or the ▸ button on a nav row,
  // the topbar/empty-state Enter, the ctx-menu entries, quick-switch, and the
  // home Resume rows. A plain nav click goes to `selectPlace` above.
  const ensureCodexCli = async (provider: Harness) => {
    if (provider !== "codex") return true;
    // An admin-only read: without it the launch itself says if codex is missing.
    if (!grantHas("admin")) return true;
    try {
      const status = await invoke<{ codex_bin: string | null }>("codex_mcp_status");
      if (status.codex_bin) return true;
      setCodexInstallPrompt(true);
    } catch (e) { setErr(String(e)); }
    return false;
  };
  const enterPlace = (repo: string, p: Place, opts?: { fresh?: boolean }) => {
    const live = liveAgents(p.agent_sessions);
    const provider = live.length === 1 ? live[0] : settings.default_provider;
    closeShare();
    setSel({ repo, slug: p.slug });
    setActiveProvider(provider);
    setMenu(null);
    closeCtx();
    setTermFocus((v) => v + 1); // hand the keyboard back to the terminal
    const fresh = opts?.fresh ?? !settings.ai_auto_resume;
    (async () => {
      if (!(await ensureCodexCli(provider))) return;
      invoke("touch_place", { repo, slug: p.slug }).catch(() => {}); // fire-and-forget recency stamp
      // Entering is the strongest "I looked" there is, so it acks with no dwell.
      // Guarded exactly like the dwell effect — on the FACT, so that entering a
      // place to answer the question its session is waiting on still spends the
      // signal — and an enter into a place with nothing unseen writes nothing.
      if (unseenWork(p)) ack(repo, p);
      // The harness's default model rides along; core ignores it on a resume
      // (a resumed session keeps its own model).
      const model = settings.default_models[provider] ?? "";
      const r = await runCmd("open_place", { repo, slug: p.slug, fresh, provider, model: model || null });
      noteRefusal(r, repo, p.slug, provider, model);
    })();
  };
  /** Core refused to START the agent on an advisory (a dead model host, a
   *  nearly spent plan window): the place is fine, so ask whether to launch
   *  anyway rather than paint an error. */
  const noteRefusal = (r: CmdResult | null, repo: string, slug: string, provider: Harness, model: string) => {
    if (r?.code === EXIT_LAUNCH_REFUSED) setLaunchRefused({ repo, slug, provider, model, reason: refusalLine(r.output) });
  };
  const openAgent = (provider: Harness, chosen = "", opts?: { fresh?: boolean; force?: boolean }, target = sel) => {
    if (!target) return;
    const model = chosen || (settings.default_models[provider] ?? "");
    const { repo, slug } = target;
    if (sel?.repo === repo && sel.slug === slug) {
      setActiveProvider(provider);
      setTermFocus((v) => v + 1);
    }
    (async () => {
      if (!(await ensureCodexCli(provider))) return;
      const r = await runCmd("open_place", {
        repo, slug, provider, fresh: opts?.fresh ?? !settings.ai_auto_resume,
        model: model || null, force: !!opts?.force,
      });
      noteRefusal(r, repo, slug, provider, model);
    })();
  };
  /** The sheet, opened on `to` — with what is live now, so it can say what
   *  switching closes. */
  const openSwitch = (to: Harness, repo = sel?.repo, place = selected) => {
    if (!repo || !place) return;
    const agents = agentsOf(place);
    const h = liveAgents(agents)[0];
    const cur = h ? agents[h] : undefined;
    setAgentSwitch({
      repo, slug: place.slug, placeName: nameOf(place), to,
      live: h && cur ? { harness: h, session: cur.name, model: cur.model ?? null } : null,
    });
  };
  const requestOpenAgent = (provider: Harness) => {
    if (!sel || !selected) return;
    // Switching away from a live agent asks first; so does a harness that
    // cannot start without a model being named (pi).
    if (liveHere.some((h) => h !== provider) || (NEEDS_MODEL[provider] && !settings.default_models[provider])) {
      openSwitch(provider);
      return;
    }
    openAgent(provider);
  };
  const confirmAgentSwitch = (to: Harness, model: string) => {
    if (!agentSwitch) return;
    const pending = agentSwitch;
    setAgentSwitch(null);
    const live = pending.live;
    const place = placeAt(pending.repo, pending.slug);
    const current = live && place ? agentsOf(place)[live.harness] : null;
    if (!place || (live && (!current?.up || current.name !== live.session))) {
      setNotice("The active session changed. Check the worktree and try switching again.");
      return;
    }
    if (live && live.harness === to) {
      // Same agent, another model: a resume would keep the old one, so close
      // this session and start fresh on the new model.
      (async () => {
        const r = await runCmd("close_place", { repo: pending.repo, slug: pending.slug, yes: false, session: live.session, provider: to });
        if (r?.ok) openAgent(to, model, { fresh: true }, pending);
      })();
      return;
    }
    // A new model on another agent is a fresh start there too.
    openAgent(to, model, model ? { fresh: true } : undefined, pending);
  };

  // ── close ──
  // One click when the session is this tool's own (canonical name — no doubt
  // whose it is). When core reports the session was ADOPTED (found by pane cwd:
  // started by hand, or left behind by a prefix change) it answers
  // needs_confirm instead of killing, and we arm a second click — the same
  // shape as the project remove confirm, sharing `confirmRm` so every dismissal
  // path disarms it. `armed` is the user's word, forwarded as `yes`.
  //
  // The armed click sends BACK the session the arm displayed: consent is bound
  // to that name, and core kills nothing else. Between arming and clicking the
  // named session can exit and another can adopt the place — then core answers
  // with a fresh needs_confirm naming the newcomer, which we re-arm and SAY, so
  // the click reads as "the session changed" rather than as a dud.
  const doClose = async (repo: string, slug: string, key: string, armed: boolean) => {
    const expect = armed ? closeSess : "";
    const r = await runCmd("close_place", { repo, slug, yes: armed, session: expect || null });
    if (r?.needs_confirm) {
      if (expect && r.needs_confirm !== expect)
        setNotice(`${expect} is gone — ${r.needs_confirm} is in this place now. Nothing was killed.`);
      setCloseSess(r.needs_confirm);
      setConfirmRm(key); // arm; any open menu stays open
      return false;
    }
    // Code 4 with no session to name: it died while core was asking about it.
    // Nothing to close any more — the refresh runCmd already did shows that.
    if (r?.code === EXIT_NEEDS_CONFIRM) setNotice(`${expect || "That session"} is already gone — nothing to close.`);
    setConfirmRm((c) => (c === key ? null : c));
    return true;
  };
  // Topbar Close ("close|" key — auto-disarms, see isBareArm). It lives in the
  // ⋯ popover now rather than standing in the header as its own control.
  const closeTopbar = (repo: string, slug: string, armed: boolean) =>
    doClose(repo, slug, closeKey(repo, slug), armed);
  // …and because it is in a popover, the popover has to go when the session
  // does — `closeSession`'s shape. On the ARMING click doClose returns false and
  // the menu stays open holding the offer; anything that dismisses the menu
  // (closeMenu, the .menu-catch backdrop) clears the arm, so re-opening ⋯ can
  // never show a pre-armed one-click kill.
  const closeFromMenu = async (repo: string, slug: string, armed: boolean) => {
    if (await closeTopbar(repo, slug, armed)) closeMenu();
  };
  // ── context-menu verbs ──
  // ctx-menu "Close session": same two-click arm, popover key. On the arming
  // click the menu STAYS open (removeProjectCtx's shape); it closes once the
  // session is actually gone.
  const closeSession = async (repo: string, slug: string) => {
    const key = closeCtxKey(repo, slug);
    if (await doClose(repo, slug, key, confirmRm === key)) closeCtx();
  };
  const copyText = (text: string) => {
    closeCtx();
    closeMenu(); // also dismiss the topbar ⋯ popover (its "Copy path" routes here)
    copyToClipboard(text).catch(fail);
  };
  const togglePin = (repo: string, p: Place) => {
    const on = !p.declared?.pinned;
    patchDeclared(repo, p.slug, { pinned: on });
    mutate(invoke("set_pin", { repo, slug: p.slug, on }));
  };
  /** Open a project (`place` null → the repo home) or a place (its branch's
   *  page when the branch is on origin, else the home) in the browser. Which
   *  page is `remote.ts`'s call; this only finds the base — from the cache when
   *  it has one, otherwise read now, so the menu item works on a project the
   *  topbar has never shown. */
  const openRemote = async (root: string, place: Place | null) => {
    closeCtx();
    closeMenu();
    try {
      const base = root in remoteBase ? remoteBase[root] : await loadRemote(root);
      if (base) await openUrl(remoteWebUrl(base, place));
      else setErr("No origin remote for this project.");
    } catch (e) { fail(e); }
  };
  const revealPlace = (path: string) => {
    closeCtx();
    revealOnHost(path).catch((e) => fail(e));
  };
  // Settings → "Release notes" and the dock rail's offers button: the What's-new
  // sheet again, with the FULL released history (every section ≤ the running
  // version) and the pending-offers band pinned above it — on top of Settings
  // when opened from there (`.stacked`), on its own from the rail.
  const showReleaseNotes = async () => {
    try {
      const ci = await invoke<{ version: string; changelog: string }>("get_changelog");
      const notes = changelogBetween(ci.changelog, "0", ci.version);
      setWhatsNew({ version: ci.version, notes: notes || ci.changelog, manual: true });
    } catch (e) { fail(e); }
  };
  const editIn = (path: string) => {
    closeCtx();
    invoke("open_editor", { path, cmd: settings.editor_cmd }).catch((e) => fail(e));
  };
  // §9's banner, dismissed for this project until its suggestion CHANGES (the
  // value is the suggestion's content hash, never a boolean — see settings.ts).
  const dismissInit = (root: string, hash: string) => {
    updateSettings({ init_dismissed: { ...(settings.init_dismissed ?? {}), [root]: hash } });
  };
  // Project sheet opened AT its To do list (the header badge, and the
  // project menu's "Repair / upgrade…").
  const openRepair = (root: string) => {
    closeCtx();
    setProjSheetTodo(true);
    setProjSheet(root);
  };
  // Settings → Data & privacy → Reset, with a scope (settings-reorg §6 item
  // 7). The sheet builds the patch (`settingsMap.resetPatch`: each key of the
  // scope back to its default; never `last_seen_version`, the migration
  // markers or the mode) and it goes through the same apply/persist/refit
  // path as every other change. The React state that MIRRORS settings resets
  // with it: the revealed overlay when the sidebar's keys moved, the
  // per-project folding when `collapsed` did.
  //
  // "Silenced suggestions" (and Everything) clears `init_dismissed` and
  // `offers_dismissed`, so every dismissed banner and offer comes back. That
  // is what the scope says; the default scope (Appearance & layout) no longer
  // takes them, or forty places' memory, with a theme.
  const onReset = (patch: Partial<Settings>) => {
    updateSettings(patch);
    if ("nav_pinned" in patch || "nav_hover_reveal" in patch) setNavRevealed(false);
    if (patch.collapsed) setCollapsed(patch.collapsed);
  };
  // Settings → Projects → "Project settings…": the project's own sheet stays
  // the editor for its file; Settings closes so the sheet is not under it.
  const openProjectFromSettings = (root: string) => {
    setSettingsAt(null);
    setProjSheetTodo(false);
    setProjSheet(root);
  };
  // A dialog, so there is no nav to bring back — but the draft MUST be cleared:
  // it belongs to the create that was rejected, and reopening for a different
  // project would otherwise seed that project's fields with it.
  const openNewForm = (root: string, base: string) => {
    setNewFor(root);
    setNewBase(base);
    setNewDraft(null);
  };
  const newFromBranch = (root: string, base: string) => {
    closeCtx();
    openNewForm(root, base);
  };
  /** Both remove entry points — the nav's right-click menu and the topbar ⋯ —
   *  land here. They used to arm an inline two-button pair in their own popover;
   *  a modal says what will be destroyed BEFORE the click that does it, and it
   *  cannot be clipped by the menu it was opened from. */
  const openRemove = (repo: string, slug: string) => {
    closeCtx();
    closeMenu();
    setRmErr("");
    setRm({ repo, slug });
  };
  /** Both status entry points — the nav's right-click menu and the topbar ⋯.
   *  BOTH dismissals are mandatory, not tidiness: `closeCtx`/`closeMenu` are
   *  what clear an armed `confirmRm`, and an arm that survived into a sheet
   *  would sit waiting behind it as a one-click destructive action. */
  const openStatus = (repo: string, slug: string) => {
    closeCtx();
    closeMenu();
    setStatusSheet({ repo, slug });
  };
  /** Both flags come from the dialog's checkboxes.
   *
   *  `delBranch` alone is safe: core runs `git branch -d`, so only a MERGED
   *  branch is deleted and an unmerged one degrades to a warning while the
   *  remove still succeeds.
   *
   *  `force` is the ONLY way a dirty tree is removed at all (ops.rs:1014 refuses
   *  without it) — but it is NOT scoped to the working tree. ops.rs:1055 reads
   *  the same flag to pick `-D` over `-d`, so force+delBranch force-deletes an
   *  unmerged branch. Nothing here can separate them (core takes one `--force`),
   *  so RemoveDialog says which of the two the tick is buying. Neither flag is
   *  ever inferred from state; the user ticks both.
   *
   *  A failure keeps the dialog OPEN with the reason inline. `runCmd` has
   *  already put the same text in the app-wide banner; the inline copy is the
   *  one you can act on — the force checkbox is right above it. */
  const doRemove = async ({ delBranch, force }: { delBranch: boolean; force: boolean }) => {
    if (!rm || rmBusy) return;
    const { repo, slug } = rm;
    setRmBusy(true);
    setRmErr("");
    try {
      // Arg keys are camelCase: Tauri renames Rust snake_case params over IPC.
      const r = await runCmd("remove_place", { repo, slug, delBranch, force });
      if (r?.ok) {
        dropPanels((k) => k === placeKey(repo, slug));
        commitHist((h) => pruneNav(h, (l) => l.place?.repo === repo && l.place.slug === slug));
        if (sel?.repo === repo && sel?.slug === slug) setSel(null);
        setRm(null);
      } else {
        setRmErr(r?.output?.trim() || `remove failed${r ? ` (exit ${r.code})` : ""}`);
      }
    } finally {
      setRmBusy(false);
    }
  };
  // ── sync ──
  // Cheap enough to fire on menu-open (one rsync --version, one manifest read,
  // two git calls). Failures go through `fail` like every other invoke — a
  // greyed-out sync group with no reason is exactly the silence CLAUDE.md bans.
  const loadSyncStatus = (root: string) => {
    invoke<SyncStatusView>("sync_status", { repo: root })
      .then((s) => setSyncStatus((m) => ({ ...m, [root]: s })))
      .catch((e) => fail(e));
  };
  /** The hover popover on the project header's ⇄. Anchored to the button and
   *  rendered through `CtxMenu` rather than an in-flow `.popover`: the nav is a
   *  scroller (`.nav-scroll { overflow-y: auto }`), which clips an absolutely
   *  positioned child — a menu opened next to the last project would be half
   *  invisible. Same `.menu-catch` backdrop, same Esc/click-away dismissal, same
   *  `.pop-item` family. */
  const openSyncPop = (e: React.MouseEvent, root: string) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    setMenu(null);
    setConfirmRm(null);
    setCtx({ kind: "sync", x: r.left, y: r.bottom + 4, root });
    // Re-read on every open: a hub is a drive someone plugs in and pulls out.
    loadSyncStatus(root);
  };
  /** The hub dashboard's data, also the single sync's selector. Re-read on
   *  every open: a hub is a drive someone plugs in and pulls out. */
  const loadHubs = (lite = false): Promise<HubDash | null> => {
    setHubLoading(true);
    return invoke<HubDash>("sync_hubs", { lite })
      .then((d) => { setHubDash(d); setHubErr(""); return d; })
      .catch((e) => { setHubErr(String((e as { message?: string })?.message ?? e)); fail(e); return null; })
      .finally(() => setHubLoading(false));
  };
  /** Previews race when the hub changes mid-flight; only the latest lands. */
  const syncSeq = useRef(0);
  /** Opens race the same way: `openSyncFor`'s hub lookup is per open. */
  const syncOpenSeq = useRef(0);
  const previewSync = (root: string, dir: SyncDir, adopt: Adopt | null, hub: string | null) => {
    const seq = ++syncSeq.current;
    setSyncPrev(null);
    setSyncErr("");
    setSyncLive([]);
    setSyncLoading(true);
    invoke<SyncPreview>("sync_preview", {
      repo: adopt ? null : root,
      name: adopt ? adopt.name : null,
      direction: dir,
      withSessions: settings.sync_with_sessions,
      hub,
    })
      .then((p) => { if (seq === syncSeq.current) { setSyncPrev(p); setSyncLive(p.live_sessions); } })
      // In the modal, not the banner: it is the answer to the question the modal
      // just asked. Logged too — `fail`'s job — so it is never only on screen.
      .catch((e) => { if (seq === syncSeq.current) setSyncErr(String((e as { message?: string })?.message ?? e)); fail(e); })
      .finally(() => { if (seq === syncSeq.current) setSyncLoading(false); });
  };
  /** Open the modal and fetch its preview. `adopt` non-null addresses the
   *  backend by hub NAME (there is no local root yet); everything downstream —
   *  the modal, the confirm, the progress bar — is the same code path, which is
   *  the point: an import is a pull that happens to have no row yet.
   *
   *  The hub: the one asked for, else a push's primary default and a pull's
   *  NEWEST copy — read from `sync_hubs` first, so the selector and the
   *  preview agree from the first frame. No hubs at all → null, and the
   *  backend's own chain answers (and explains). */
  const openSyncFor = (root: string, dir: SyncDir, adopt: Adopt | null, hub: string | null = null, back = false) => {
    // Also what closes the popover: an open menu must never survive under a
    // modal (closeCtx's contract, which also disarms any two-click confirm).
    closeCtx();
    setHubsOpen(false);
    setSync({ root, dir, adopt, hub, back });
    setSyncPrev(null);
    setSyncErr("");
    setSyncDone("");
    setSyncLive([]);
    setSyncProg(null);
    setSyncInstall(false);
    setSyncLoading(true);
    const name = adopt ? adopt.name : basename(root);
    // A second open before this one's hubs answer must not have its modal
    // previewed (or applied) with THIS open's project: only the latest lands.
    const open = ++syncOpenSeq.current;
    // `lite`: the selector needs the hubs and what they hold, not every
    // project's git state — and a stalled share answers within its deadline.
    void loadHubs(true).then((d) => {
      if (open !== syncOpenSeq.current) return;
      const id = hub ?? (dir === "push" ? defaultPushHubs(d)[0] ?? null : newestHub(d, name));
      setSync((s) => (s ? { ...s, hub: id } : s));
      previewSync(root, dir, adopt, id);
    });
  };
  const openSync = (root: string, dir: SyncDir) => openSyncFor(root, dir, null);
  const changeSyncHub = (id: string) => {
    if (!sync) return;
    setSync({ ...sync, hub: id });
    previewSync(sync.root, sync.dir, sync.adopt, id);
  };
  const closeSync = () => {
    // Cancelling one opened FROM the dashboard goes back to it — the reason to
    // cancel is usually "wrong project", and the list is the answer to that.
    const back = !!sync?.back && !syncBusy;
    syncSeq.current++;
    syncOpenSeq.current++;
    setSync(null);
    setSyncPrev(null);
    setSyncErr("");
    setSyncDone("");
    setSyncLive([]);
    setSyncProg(null);
    setSyncInstall(false);
    if (back) openHubs();
  };
  // ── the hub dashboard ──
  const openHubs = () => {
    closeCtx();
    setHubsOpen(true);
    setHubSel(new Set());
    void loadHubs();
  };
  const chooseHubs = (ids: string[]) => {
    invoke<string[]>("sync_hub_choose", { ids })
      .then(() => loadHubs())
      .catch((e) => { setHubErr(String((e as { message?: string })?.message ?? e)); fail(e); });
  };
  const forgetHub = (id: string) => {
    invoke<boolean>("sync_hub_forget", { hub: id })
      .then(() => loadHubs())
      .catch((e) => { setHubErr(String((e as { message?: string })?.message ?? e)); fail(e); });
  };
  /** A hub-only project → the same modal every pull goes through, as an
   *  import, from the hub the row offered (its newest copy). */
  const importFromHub = (name: string, hub: string, dest: string) => {
    openSyncFor("", "pull", { name, dest }, hub, true);
  };
  // ── many projects × many hubs ──
  const batchSeq = useRef(0);
  const batchJobList = useMemo(
    () => (batch ? batchJobs(batch.dir, batch.items, batch.pushHubs, batch.pullFrom) : []),
    [batch],
  );
  const openBatch = (dir: SyncDir, items: SyncItem[], pushHubs?: string[], back = true) => {
    closeCtx();
    setHubsOpen(false);
    const pullFrom: Record<string, string> = {};
    if (dir === "pull") for (const it of items) { const h = newestHub(hubDash, it.name); if (h) pullFrom[it.name] = h; }
    setBatch({ dir, items, pushHubs: pushHubs ?? defaultPushHubs(hubDash), pullFrom, back });
    setBatchStates({});
    setBatchDone(false);
    setBatchErr("");
  };
  // The combined preview follows the jobs: ticking a hub or picking another
  // source re-asks, and only the latest answer lands.
  const batchKey = JSON.stringify(batchJobList);
  useEffect(() => {
    if (!batch || batchBusy || batchDone) return;
    const seq = ++batchSeq.current;
    setBatchRows(null);
    if (batchJobList.length === 0) { setBatchLoading(false); return; }
    setBatchLoading(true);
    setBatchErr("");
    invoke<BatchRow[]>("sync_batch_preview", { jobs: batchJobList, direction: batch.dir, withSessions: settings.sync_with_sessions })
      .then((rows) => { if (seq === batchSeq.current) setBatchRows(rows); })
      .catch((e) => { if (seq === batchSeq.current) setBatchErr(String((e as { message?: string })?.message ?? e)); fail(e); })
      .finally(() => { if (seq === batchSeq.current) setBatchLoading(false); });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [batchKey, batch?.dir, settings.sync_with_sessions]);
  /** One confirm, then the backend runs the jobs that previewed, ONE AT A
   *  TIME. Each job's events land on its own row; a failed one does not stop
   *  the rest, and the summary counts them. */
  const confirmBatch = async () => {
    if (!batch || !batchRows || batchBusy) return;
    const ready = batchRows.filter((r) => r.preview);
    const jobs = ready.map((r) => ({ ...batchJobList[r.index], confirmed: (r.preview?.live_sessions.length ?? 0) > 0 }));
    const back = ready.map((r) => r.index); // apply index → preview row index
    setBatchBusy(true);
    setBatchErr("");
    const onEvent = new Channel<BatchEvt>();
    onEvent.onmessage = (e) => {
      const at = back[e.index];
      if (at === undefined) return;
      setBatchStates((m) => ({ ...m, [at]: { ...e, index: at, progress: e.progress ?? (e.state === "running" ? m[at]?.progress : undefined) } }));
    };
    try {
      const outs = await invoke<{ index: number; hub: string; result: CmdResult }[]>("sync_batch_apply", {
        jobs, direction: batch.dir, withSessions: settings.sync_with_sessions, onEvent,
      });
      // The answer is authoritative: the Channel drops a frame when a slow
      // client's outbox is full (progress is a sample), and a dropped `done`
      // must not leave a row looking unfinished.
      setBatchStates((m) => {
        const next = { ...m };
        for (const o of outs ?? []) {
          const at = back[o.index];
          if (at !== undefined) next[at] = { index: at, state: o.result.ok ? "done" : "failed", result: o.result };
        }
        return next;
      });
    } catch (e) {
      setBatchErr(String((e as { message?: string })?.message ?? e));
      fail(e);
    }
    setBatchBusy(false);
    setBatchDone(true);
    // Pushes moved stamps; pulls (and imports) moved trees.
    void refresh();
    for (const it of batch.items) if (it.repo) loadSyncStatus(it.repo);
  };
  const closeBatch = () => {
    if (batchBusy) return;
    const back = batch?.back;
    batchSeq.current++;
    setBatch(null);
    setBatchRows(null);
    setBatchStates({});
    setBatchDone(false);
    if (back) openHubs();
  };
  /** The nav footer's add menu — the one place a project arrives from, whichever
   *  of the three ways it arrives by. Anchored to the button and rendered
   *  through `CtxMenu`, which clamps it INTO the viewport: opened from a button
   *  on the bottom edge that means it opens upward, over the footer, rather
   *  than off the bottom of the window. */
  const openAddMenu = (e: React.MouseEvent) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    setMenu(null);
    setConfirmRm(null);
    setCtx({ kind: "add", x: r.left, y: r.top });
  };
  // `confirmed` says a HUMAN was shown the live sessions — the modal's warning
  // block IS that showing. Core re-lists them at apply time, so a session that
  // started since comes back as a fresh question rather than being mirrored over.
  const confirmSync = async () => {
    if (!sync || syncBusy) return;
    setSyncBusy(true);
    setSyncErr("");
    setSyncProg(null);
    // rsync's own progress, relayed by core through the same Channel mechanism
    // the terminal uses for pty bytes. Throttled backend-side (~15/s), so every
    // message that arrives here is worth a render.
    const onProgress = new Channel<SyncProgressEvt>();
    onProgress.onmessage = (p) => setSyncProg(p);
    const r = await runCmd("sync_apply", {
      repo: sync.adopt ? null : sync.root,
      name: sync.adopt ? sync.adopt.name : null,
      direction: sync.dir, withSessions: settings.sync_with_sessions,
      confirmed: syncLive.length > 0, install: sync.dir === "pull" && syncInstall,
      hub: sync.hub,
      onProgress,
    });
    setSyncBusy(false);
    if (!r) { setSyncErr("sync could not start — see Settings → Data & privacy → Logs."); return; }
    if (r.code === EXIT_NEEDS_CONFIRM) {
      // Sessions appeared between preview and apply: re-render the warning with
      // the list core actually saw, and let the user answer THAT one.
      setSyncLive((r.needs_confirm ?? "").split("\n").filter(Boolean));
      return;
    }
    // A half-succeeded import lands here too (transfer ok, workspace add failed):
    // the backend reports it as a failed CmdResult whose text says which half
    // worked, and that text is what the modal shows.
    if (!r.ok) { setSyncErr(r.output || `sync ${sync.dir} failed (exit ${r.code})`); return; }
    setSyncDone(r.output);
    // An import's new project is now in the workspace (runCmd already refreshed,
    // and `places:changed` re-pulls again). A push moved the stamp the next
    // menu shows. Either way the dashboard's grid is stale.
    if (!sync.adopt) loadSyncStatus(sync.root);
    void loadHubs();
  };
  const placeCtx = (e: React.MouseEvent | React.KeyboardEvent, repo: string, p: Place) => {
    e.preventDefault();
    ctxCard.current = e.currentTarget.matches("li.row") ? e.currentTarget.closest<HTMLElement>("[data-ws-id]")?.dataset.wsId ?? null : undefined;
    ctxGhost.current = e.currentTarget.matches("li.row.ghost");
    e.stopPropagation();
    setMenu(null);
    setConfirmRm(null);
    const bounds = e.currentTarget.getBoundingClientRect();
    const x = "clientX" in e ? e.clientX : bounds.left;
    const y = "clientY" in e ? e.clientY : bounds.bottom;
    setCtx({ kind: "place", x, y, repo, slug: p.slug });
  };
  const projectCtx = (e: React.MouseEvent, root: string, inWs?: string) => {
    e.preventDefault();
    e.stopPropagation();
    setMenu(null);
    setConfirmRm(null);
    // Everything Else is no workspace to leave: its rows get the All projects menu.
    setCtx({ kind: "project", x: e.clientX, y: e.clientY, root, ...(inWs && inWs !== EVERYTHING_ELSE_ID ? { ws: inWs } : {}) });
    // Re-read on every open rather than once: a hub is a drive someone plugs in
    // and pulls out, so a cached "no hub" would outlive the truth.
    if (ws?.projects.find((v) => v.root === root)?.ok) { loadSyncStatus(root); loadRemote(root).catch(fail); }
  };

  // ── nav sorting (Settings-persisted; Manual = drag) ──
  // `at`: the last-used sort's clock. The lane tree passes the newest activity
  // in the subtree drawn under a row, so a busy grandchild lifts its family
  // (lane-children §5.6); everything else sorts a row by its own.
  const sortPlaces = (repo: string, arr: Place[], at: (p: Place) => number = activityAt): Place[] => {
    const out = [...arr];
    if (settings.sort_mode === "manual") {
      const order = settings.manual_order[repo] ?? [];
      const idx = (p: Place) => { const i = order.indexOf(p.slug); return i < 0 ? order.length : i; };
      out.sort((a, b) => idx(a) - idx(b));
      return out;
    }
    // by the DISPLAYED name: sorting renamed places by a hidden slug reads as
    // an alphabetical list that is not alphabetical
    if (settings.sort_mode === "alpha") out.sort((a, b) => nameOf(a).localeCompare(nameOf(b)));
    else out.sort((a, b) => at(b) - at(a));
    const flip = settings.sort_mode === "alpha" ? settings.sort_dir === "desc" : settings.sort_dir === "asc";
    if (flip) out.reverse();
    return out;
  };

  // ── nav drag & drop ────────────────────────────────────────────────────────
  // Dragging a row between tier groups is a LIFECYCLE edit, not a sort: it works
  // in every sort mode. Only the row's position inside the group it lands in is
  // sort-mode-specific — the pointer chooses it under Manual, and under A–Z /
  // last-used the list itself does, so the gap opens at the slot that mode will
  // actually produce rather than wherever the cursor happens to be.
  type DropTarget =
    // `before`: the sibling it is ordered in front of (`manual_order`); `gap`:
    // the drawn item the gap opens in front of, which under nesting is after
    // the last sibling's whole subtree (`lanetree.siblingSlot`).
    | { kind: "tier"; repo: string; tier: Tier; before: string | null; gap: string | null; lands: Tier; patch: DeclPatch }
    | { kind: "reject"; hint: string }
    | { kind: "project"; before: string | null }
    // Named workspaces (`workspaces.ts`): a project into or out of one, and a
    // workspace moved between the others.
    | { kind: "ws-add"; id: string; root: string }
    | { kind: "ws-remove"; id: string; root: string }
    | { kind: "ws-move"; id: string; root: string; before: string | null }
    | { kind: "ws-order"; before: string | null }
    // Phase 4 (`plans.ts`): a plan onto a workspace with none, an idea onto
    // a workspace that does not link it.
    | { kind: "ws-plan"; id: string; plan: string }
    | { kind: "ws-idea"; id: string; idea: string }
    // Phase 5: a place onto one of the plan's work items in the overview.
    | { kind: "work"; item: ItemRef; repo: string; slug: string }
    // Dropping a place onto the TERMINAL is not a move at all — it types a
    // reference to that place into the Claude session running there. Onto the
    // CHAT (`intoPath`) it goes into the draft at the cursor instead, and the
    // person sends it with the rest of their message.
    | { kind: "mention"; repo: string; slug: string; intoRepo: string; intoSlug: string; intoSession: string; name: string; intoPath: string | null;
        provider: Harness; foreign: boolean; token: boolean; label: string; intoName: string }
    // A workspace chat's row onto a place's chat: its reference goes into the
    // draft (`wschats.ts::chatReference`).
    | { kind: "chat-ref"; intoPath: string; text: string; intoName: string };

  const placeAt = (repo: string, slug: string) =>
    ws?.projects.find((v) => v.root === repo)?.snapshot?.places.find((p) => p.slug === slug) ?? null;
  /** What a tier group is RENDERING, in render order: its rows laid out as a
   *  tree by `lineage.parent`, with ghosts of starters that are not rows here
   *  (lane-children §5, `lanetree.ts`). ProjectNode draws exactly this, and a
   *  drop computes its landing slot from it, so the slot names an item that is
   *  on screen. */
  const laneItems = (repo: string, tier: Tier): LaneItem<Place>[] => {
    const all = (ws?.projects.find((v) => v.root === repo)?.snapshot?.places ?? []).filter((p) => !p.is_main);
    return laneTree({
      rows: all.filter((p) => visiblePlace(p) && bucketOf(p) === tier),
      all,
      slug: (p) => p.slug,
      parent: (p) => p.lineage?.parent,
      tier: bucketOf,
      here: tier,
      order: (sibs, latest) => sortPlaces(repo, sibs, latest),
      at: activityAt,
      folded: (slug) => !!settings.lane_folded?.[`${repo}|${slug}`],
      filtering: laneFiltering,
    });
  };
  /** A typed filter (or the attention filter) shows a match with its starters
   *  as context and ignores folds, without writing them (§5.6). */
  const laneFiltering = !!filter.trim() || attnOnly;
  /** Adoption from the menu (lane-children §8): where a lane is DRAWN, never
   *  who started it or where its reports go. `under`: a slug, `"(main)"` for
   *  the top level, null for back under its starter. Serve's
   *  `set_place_under` applies core's rules and refuses a cycle. */
  const moveLane = (repo: string, slug: string, under: string | null) => {
    closeCtx();
    mutate(invoke<string>("set_place_under", { repo, slug, under }).then((line) => setNotice(line)));
  };
  /** Every place drawn under `slug` (by `lineage.parent`), any depth: what it
   *  may not be moved under. */
  const drawnBelow = (repo: string, slug: string): Set<string> => {
    const all = ws?.projects.find((v) => v.root === repo)?.snapshot?.places ?? [];
    const out = new Set<string>();
    for (let grew = true; grew;) {
      grew = false;
      for (const p of all) {
        const up = p.lineage?.parent;
        if (up && (up === slug || out.has(up)) && !out.has(p.slug) && p.slug !== slug) { out.add(p.slug); grew = true; }
      }
    }
    return out;
  };
  const toggleLane = (repo: string, slug: string) =>
    updateSettings((prev) => {
      const k = `${repo}|${slug}`;
      const m = { ...(prev.lane_folded ?? {}) };
      if (m[k]) delete m[k];
      else m[k] = true;
      return { lane_folded: m };
    });
  /** Live geometry of the drop rows inside `zone`, with the open gap
   *  arithmetically removed (dnd.ts `naturalTop` explains why measuring around
   *  it is not optional). Returns rows in DOM order, minus the one being
   *  dragged; place rows and project headers differ only in selector, identity
   *  attribute, and which gap displaces them. */
  const rowGeometry = (
    zone: HTMLElement, y: number, dragging: string,
    sel: string, keyOf: (el: HTMLElement) => string, gapSel = ".drop-gap",
  ) => {
    const gr = zone.querySelector<HTMLElement>(gapSel)?.getBoundingClientRect();
    const gapTop = gr?.top ?? Infinity;
    const gapH = gr?.height ?? 0;
    const rows = [...zone.querySelectorAll<HTMLElement>(sel)]
      .filter((el) => keyOf(el) !== dragging)
      .map((el) => {
        const r = el.getBoundingClientRect();
        return { slug: keyOf(el), top: naturalTop(r.top, gapTop, gapH), height: r.height };
      });
    return { rows, y: naturalTop(y, gapTop, gapH) };
  };

  /** What a pointer is over, for the named-workspace drops: one segment of the
   *  view switch, or a workspace group (its header or any row in it). */
  const wsHitAt = (el: HTMLElement | null): WsHit => {
    const seg = el?.closest<HTMLElement>("[data-ws-switch]");
    if (seg) return { kind: "switch", view: seg.dataset.wsSwitch === "workspaces" ? "workspaces" : "projects" };
    const g = el?.closest<HTMLElement>("[data-ws-id]");
    return g ? { kind: "group", id: g.dataset.wsId! } : null;
  };

  const resolveDrop = (item: DragItem, x: number, y: number): DropTarget | null => {
    const el = document.elementFromPoint(x, y) as HTMLElement | null;
    if (item.kind === "chat") {
      // Only a chat's draft takes it; a work item or the nav takes none.
      const into = el?.closest<HTMLElement>("[data-drop-into]");
      if (!into) return null;
      // A workspace chat's own view shares the chat pane, and `selected` is
      // then the place behind it: only a place's chat on screen takes it.
      if (into.dataset.dropInto !== "chat" || !selected || wsShown) return { kind: "reject", hint: "drop a chat into a place's chat, where it goes into your message" };
      return { kind: "chat-ref", intoPath: selected.path, text: chatReference(item.ws, item.conv, item.title), intoName: nameOf(selected) };
    }
    if (item.kind === "plan" || item.kind === "idea") {
      const hit = wsHitAt(el);
      if (hit?.kind !== "group") return null;
      const all = wsLite();
      const onto = all.find((w) => w.id === hit.id) ?? null;
      if (item.kind === "plan") {
        const id = planOntoWorkspace(item.id, onto, all);
        return id ? { kind: "ws-plan", id, plan: item.id } : null;
      }
      const id = ideaOntoWorkspace(item.id, onto);
      return id ? { kind: "ws-idea", id, idea: item.id } : null;
    }
    if (item.kind === "workspace") {
      // Between workspaces: the groups' own geometry, the project reorder's
      // rule. Anywhere else (the switch, the right side): nothing.
      const list = navScrollRef.current;
      if (navView !== "workspaces" || !list || !el || !list.contains(el)) return null;
      const { rows, y: ny } = rowGeometry(list, y, item.id, "[data-ws-id]", (n) => n.dataset.wsId!, ".drop-gap.ws");
      return { kind: "ws-order", before: rows[pointerIndex(rows, ny)]?.slug ?? null };
    }
    if (item.kind === "project" && (navView === "workspaces" || el?.closest("[data-ws-switch]"))) {
      // In the Workspaces view a project drag adds or removes, never reorders
      // the registry; over the switch in All projects it only springs.
      const hit = wsHitAt(el);
      // Over the group it was dragged out of, the pointer picks the slot among
      // THAT workspace's rows (registered or not), the project reorder's rule.
      let before: string | null = null;
      if (hit?.kind === "group" && item.ws === hit.id) {
        const zone = navScrollRef.current?.querySelector<HTMLElement>(`[data-ws-id="${CSS.escape(hit.id)}"]`);
        if (zone) {
          const { rows, y: ny } = rowGeometry(zone, y, item.root, "[data-ws-row]", (n) => n.dataset.wsRow!, ".drop-gap.wsp");
          before = rows[pointerIndex(rows, ny)]?.slug ?? null;
        }
      }
      return projectDrop(item, hit, wsList, before);
    }
    if (item.kind === "project") {
      const list = navScrollRef.current;
      // Anywhere in the list column counts, not just over a project node. The
      // scroller's own padding is a real place to aim: the strip ABOVE the
      // first project is how you make one first, and the empty space below the
      // last is how you send one to the end. Requiring a project under the
      // pointer made both of those silently do nothing — no gap, no drop.
      if (!list || !el || !list.contains(el)) return null;
      const { rows, y: ny } = rowGeometry(
        list, y, item.root, "[data-project-root]", (n) => n.dataset.projectRoot!, ".drop-gap.proj",
      );
      const i = pointerIndex(rows, ny);
      return { kind: "project", before: rows[i]?.slug ?? null };
    }

    // A work item in the overview: record the place as the item's. One that
    // has a place takes none (no highlight, nothing happens).
    const workEl = el?.closest<HTMLElement>('[data-drop="work"]');
    if (workEl) {
      const it = ovItem(Number(workEl.dataset.workLine));
      const ref = it && placeOntoItem(item.repo, item.slug, it.item, it.at, ws);
      return ref ? { kind: "work", item: ref, repo: item.repo, slug: item.slug } : null;
    }

    // The terminal, checked first: it is nowhere near the nav's tier zones, and
    // a drop there means something completely different from a reorder.
    const termEl = el?.closest<HTMLElement>('[data-drop="mention"]');
    if (termEl) {
      if (!sel) return null;
      const provider = (termEl.dataset.dropProvider ?? "claude") as Harness;
      const agent = selectedAgents?.[provider];
      const intoChat = termEl.dataset.dropInto === "chat";
      // Names and `private` from `crossProject` — the registry as last read,
      // refreshed by every Settings write — rather than `ws`, which only
      // catches up on the next list_workspace.
      const pv = (root: string) => crossProject?.projects.find((v) => v.root === root);
      // The plan is `dnd.ts::mentionPlan` — the frontend's half of core's
      // `reach::plan_drop`, checked against it by drop-check.mjs. Within one
      // project a Claude pane gets the `@`-mention; another project's place,
      // or any place into Codex or pi, is a plain-text address. The backend
      // decides again on drop; this only words the chip and the refusal.
      const plan = mentionPlan({
        fromRepo: item.repo, intoRepo: sel.repo, provider, agentUp: !!agent?.up,
        reach: crossProject ? crossProject.level : null,
        fromPrivate: !!pv(item.repo)?.private, intoPrivate: !!pv(sel.repo)?.private,
        fromRegistered: !!pv(item.repo)?.name, intoRegistered: !!pv(sel.repo)?.name,
        // A draft is not the pane: nothing reaches an agent that is waiting.
        waiting: !intoChat && !!selected && (waitingBy ? !!waitingBy[provider]?.has(selected.path) : waitingPaths.has(selected.path)),
      });
      if (!plan || !agent) return null;
      // Never fall through to the pane: a drop on the chat does not paste.
      if (intoChat && !selected) return null;
      if (!plan.ok) return { kind: "reject", hint: plan.hint };
      const p = placeAt(item.repo, item.slug);
      if (!p) return null;
      const from = pv(item.repo)?.name;
      return {
        kind: "mention", repo: item.repo, slug: item.slug, intoRepo: sel.repo,
        intoSlug: sel.slug, intoSession: agent.name, name: nameOf(p), intoPath: intoChat ? selected?.path ?? null : null,
        provider, foreign: plan.foreign, token: plan.token,
        // What will be PASTED (core's `mention::address`), not just the slug.
        label: from ? `place ${from}:${item.slug}` : `place ${item.slug}`,
        intoName: selected ? nameOf(selected) : sel.slug,
      };
    }

    const zone = el?.closest<HTMLElement>("[data-tier]");
    if (!zone) return null;
    if (zone.dataset.repo !== item.repo)
      return { kind: "reject", hint: "a worktree belongs to its project — it can't move to another one" };
    const p = placeAt(item.repo, item.slug);
    if (!p) return null;
    const tier = zone.dataset.tier as Tier;
    const plan = dropIntent(p, tier, Math.floor(Date.now() / 1000), bucketOf(p) as Tier);
    if (!plan.ok) return { kind: "reject", hint: plan.hint };
    // The gap opens in the group the row will REALLY land in. For the derived
    // tiers those differ often enough that showing it under the pointer would
    // be a promise the list cannot keep.
    const lands = plan.lands;
    // Under nesting a row lands among its SIBLINGS (lane-children §5.6): the
    // items drawn under the same parent in the landing tier. Its lanes travel
    // with it, because they are drawn under it wherever it is.
    const items = laneItems(item.repo, lands);
    const drawn = items.find((i) => i.slug === item.slug);
    const up = p.lineage?.parent;
    const parent = drawn ? drawn.parent : up && items.some((i) => i.slug === up) ? up : null;
    const sibs = items.filter((i) => i.parent === parent && i.slug !== item.slug);
    let idx: number;
    if (settings.sort_mode === "manual" && lands === tier) {
      // Among another parent's rows a reorder has nothing to mean: drag never
      // re-parents (decided); the menu's "Move under…" does.
      // The row right AFTER the family counts too: the gap for "after the
      // last sibling" opens above it, so the pointer that asked for the end
      // of the family is over that row the moment the gap appears.
      const over = el?.closest<HTMLElement>("li.row");
      const at = over?.dataset.slug ?? over?.dataset.ghost;
      const family = parent ? laneSubtree(items, parent) : [];
      const next = parent ? items[items.findIndex((i) => i.slug === family[family.length - 1]) + 1]?.slug : undefined;
      if (parent && at && at !== item.slug && !family.includes(at) && at !== next)
        return { kind: "reject", hint: `${nameOf(p)} moves among the lanes of ${parent} only. To draw it somewhere else, use Move under… in its menu.` };
      const geo = rowGeometry(zone, y, item.slug, "[data-slug], [data-ghost]", (n) => n.dataset.slug ?? n.dataset.ghost!);
      const mine = new Set(sibs.map((i) => i.slug));
      idx = pointerIndex(geo.rows.filter((r) => mine.has(r.slug)), geo.y);
    } else if (settings.sort_mode === "alpha") {
      idx = alphaIndex(sibs.map((i) => nameOf(i.place)), nameOf(p), settings.sort_dir === "desc");
    } else if (settings.sort_mode === "recent") {
      idx = recentIndex(sibs.map((i) => activityAt(i.place)), activityAt(p), settings.sort_dir === "asc");
    } else {
      // Manual, but landing in a group the pointer is not over: the pointer has
      // nothing to say about a position in a list it is not in. Land at the top,
      // which is where the eye goes looking for what just moved.
      idx = 0;
    }
    const { before, gap } = siblingSlot(items, item.slug, parent, idx);
    return { kind: "tier", repo: item.repo, tier, before, gap, lands, patch: plan.patch };
  };

  /** Spring-open: a group that is collapsed can still be a drop target, but it
   *  cannot show WHERE. Hovering it for a beat opens it. */
  const springRef = useRef<{ key: string; timer: number } | null>(null);
  const onDragZone = (zone: HTMLElement | null, item: DragItem | null) => {
    if (springRef.current) { clearTimeout(springRef.current.timer); springRef.current = null; }
    // The view switch springs too: a project held over "Workspaces" in All
    // projects flips the nav, so the drag can go on to land on a workspace.
    if (item && (item.kind === "project" || item.kind === "workspace") && zone?.dataset.wsSwitch) {
      const to = springsTo(item, wsHitAt(zone), navView);
      if (to) springRef.current = { key: "nav-view", timer: window.setTimeout(() => setNavView(to), 500) };
      return;
    }
    const key = zone?.dataset.gkey;
    if (item?.kind !== "place" || !zone || !key || zone.dataset.open === "1") return;
    springRef.current = {
      key,
      timer: window.setTimeout(() => { setGroupOpen((m) => ({ ...m, [key]: true })); }, 600),
    };
  };

  const commitDrop = (item: DragItem, target: DropTarget | null) => {
    if (!target || target.kind === "reject") {
      if (target?.kind === "reject") setNotice(target.hint);
      return;
    }
    if (target.kind === "ws-add") { wsAddProject(target.id, target.root); return; }
    if (target.kind === "ws-plan") { void wsCall(setPlanCall(target.id, target.plan)); return; }
    if (target.kind === "ws-idea") { void wsCall(linkIdeaCall(target.id, target.idea)); return; }
    if (target.kind === "work") { void linkPlaceToItem(target.item, target.repo, target.slug); return; }
    if (target.kind === "chat-ref") { insertReference(target.intoPath, target.text); return; }
    if (item.kind === "chat") return;
    if (item.kind === "plan" || item.kind === "idea") return;
    if (target.kind === "ws-remove") { wsRemoveProject(target.id, target.root); return; }
    if (target.kind === "ws-move") { wsMoveProject(target.id, target.root, target.before); return; }
    if (item.kind === "workspace") {
      if (target.kind !== "ws-order" || target.before === item.id) return;
      const ids = (wsList?.workspaces ?? []).map((w) => w.id);
      const next = idsMoved(ids, item.id, target.before);
      if (next.join() !== ids.join()) wsReorder(next);
      return;
    }
    if (item.kind === "project") {
      // Narrow on the TARGET too: the union now carries a shape with no
      // `before` at all, and a project item can only ever land on a project.
      if (target.kind !== "project") return;
      if (target.before === item.root) return;
      const roots = moveBefore((ws?.projects ?? []).map((pv) => pv.root), item.root, target.before);
      reorderProjects(roots);
      return;
    }
    if (target.kind === "mention" && target.intoPath) {
      const path = target.intoPath;
      invoke<string>("place_reference", {
        repo: target.repo, slug: target.slug, intoRepo: target.intoRepo, intoSlug: target.intoSlug, provider: target.provider,
      })
        .then((text) => insertReference(path, text))
        .catch(async (e) => {
          const { unsupportedFeature } = await import("./ipcws");
          fail(unsupportedFeature(e, "dropping a place into the chat") ?? e);
        });
      return;
    }
    if (target.kind === "mention") {
      invoke<string>("drop_reference", {
        repo: target.repo, slug: target.slug, intoRepo: target.intoRepo,
        intoSlug: target.intoSlug, intoSession: target.intoSession, provider: target.provider,
      })
        .then((token) => setNotice(`${token} \u2192 ${target.intoName}'s ${HARNESS_LABEL[target.provider]}`))
        .catch((e) => fail(e));
      return;
    }
    if (target.kind !== "tier") return;
    const p = placeAt(item.repo, item.slug);
    if (!p) return;
    const before = { pinned: !!p.declared?.pinned, lifecycle: p.declared?.lifecycle ?? null };
    const after = {
      pinned: target.patch.pinned ?? before.pinned,
      lifecycle: target.patch.lifecycle !== undefined ? target.patch.lifecycle : before.lifecycle,
    };
    const moved = after.pinned !== before.pinned || after.lifecycle !== before.lifecycle;

    // Position first: under Manual the drop is also a reorder, and a reorder is
    // pure settings — no round trip, so it lands in the same frame as the gap
    // closing. `manual_order` is one flat array per repo whose only job is
    // within-group order, which is why a cross-group move splices into it too.
    // Functional patch: the splice must read `manual_order` as it is NOW, not
    // as the render that produced this callback saw it.
    const prevOrder = settings.manual_order[item.repo];
    if (settings.sort_mode === "manual") {
      const slugs = (ws?.projects.find((v) => v.root === item.repo)?.snapshot?.places ?? [])
        .filter((pl) => !pl.is_main).map((pl) => pl.slug);
      updateSettings((prev) => ({
        manual_order: {
          ...prev.manual_order,
          [item.repo]: spliceOrder(prev.manual_order[item.repo] ?? [], slugs, item.slug, target.before),
        },
      }));
    }
    if (!moved) return;

    applyTier(item.repo, item.slug, before, after);
    setFlash({ repo: item.repo, slug: item.slug });
    // Two ways a drop can leave the row where the gesture cannot see it: it
    // landed in a tier other than the one under the pointer (routine — half the
    // groups are derived), or that tier is switched off in Settings, in which
    // case the row does not just move, it DISAPPEARS. Both get said out loud.
    const hidden = settings.hidden_tiers.includes(target.lands)
      || (DORMANT_TIERS.includes(target.lands as (typeof DORMANT_TIERS)[number])
        && settings.hidden_tiers.includes("dormant"));
    const note = landingNote(target.tier, target.lands);
    if (hidden) setNotice(`${nameOf(p)} → ${TIER_LABEL[target.lands]}, a tier you have hidden — it is out of the list until you show it again.`);
    else if (note) setNotice(`${nameOf(p)} — ${note}`);
    setUndo({
      text: `Moved ${nameOf(p)} to ${TIER_LABEL[target.lands]}`,
      run: () => {
        applyTier(item.repo, item.slug, after, before);
        // Restore ONLY this repo's order, merged into `manual_order` as it is
        // NOW: this closure can be up to 8s old, a pure reorder in another repo
        // does not replace the banner, and a captured-`settings` spread would
        // write that reorder back out of existence. `prevOrder === undefined`
        // means the repo had never been ordered — restored by DELETING the key,
        // not by skipping (skipping leaves the drop's splice behind).
        // `sort_mode` is deliberately the drop-time value: it decides whether
        // the DROP spliced, not what mode the app is in when Undo is clicked.
        if (settings.sort_mode === "manual")
          updateSettings((prev) => {
            const manual_order = { ...prev.manual_order };
            if (prevOrder) manual_order[item.repo] = prevOrder;
            else delete manual_order[item.repo];
            return { manual_order };
          });
        setUndo(null);
        setFlash({ repo: item.repo, slug: item.slug });
      },
    });
  };

  /** Write a tier change, optimistically on BOTH axes. Pin the backend copies
   *  through verbatim. The lifecycle badge (`lifecycle_effective`) is
   *  reconciled server-side from the label AND live tmux, and for that reason
   *  it used to be off-limits to optimism — but `predictTier` now mirrors that
   *  reconciliation exactly, and dnd-check.mjs re-reads store.rs so the mirror
   *  cannot drift silently. So the badge is patched to the PREDICTION — never
   *  to the label, which is the disagreement the old rule guarded against.
   *  Do not "simplify" this back to label-only or non-optimistic: without the
   *  badge patch the row sits in its old group for the whole git fan-out
   *  (seconds in a real workspace) with the gap closed and the flash firing in
   *  the group the row is LEAVING. The confirming refresh remains the source
   *  of truth and corrects any misprediction.
   *  Both writes go out as ONE promise: two `mutate` calls would race two
   *  refreshes for one gesture. */
  const applyTier = (
    repo: string, slug: string,
    from: { pinned: boolean; lifecycle: string | null },
    to: { pinned: boolean; lifecycle: string | null },
  ) => {
    const p = placeAt(repo, slug);
    const decl: Partial<NonNullable<Declared>> = {};
    if (to.pinned !== from.pinned) decl.pinned = to.pinned;
    if (to.lifecycle !== from.lifecycle) decl.lifecycle = to.lifecycle ?? undefined;
    if (p && (to.pinned !== from.pinned || to.lifecycle !== from.lifecycle))
      patchDeclared(repo, slug, decl,
        to.lifecycle !== from.lifecycle
          // `pinned: false` steps predictTier past its pin short-circuit: the
          // badge under a pin is still the reconciled label, never "pinned" —
          // pin lives in `declared`, and bucketOf ranks it separately.
          ? predictTier(p, { pinned: false, lifecycle: to.lifecycle }, Math.floor(Date.now() / 1000))
          : undefined);
    mutate((async () => {
      if (to.pinned !== from.pinned) await invoke("set_pin", { repo, slug, on: to.pinned });
      if (to.lifecycle !== from.lifecycle)
        await invoke("set_lifecycle", { repo, slug, label: to.lifecycle ?? "" });
    })());
  };

  /** Optimistic re-order, then the backend's answer. The optimistic step
   *  follows `patchDeclared`'s discipline (outrank in-flight reads, force the
   *  confirming write to land) because the real `list_workspace` is a git
   *  fan-out — seconds, during which the row would otherwise snap back. */
  const reorderProjects = (roots: string[]) => {
    refreshDone.current = ++refreshSeq.current;
    lastSnap.current = "";
    setWs((cur) =>
      !cur ? cur : { projects: roots.map((r) => cur.projects.find((pv) => pv.root === r)!).filter(Boolean) },
    );
    invoke<Workspace>("reorder_projects", { roots })
      .then(commitWs)
      // mutate's rule — re-read either way: a failed write leaves the
      // optimistic order on screen with `lastSnap` cleared, and without this
      // nothing corrects it until the next poll happens to fire.
      .catch((e) => { fail(e); refresh(); });
  };

  // No per-handler click guards anywhere below: the click that trails a drag
  // is swallowed window-wide, capture-phase, inside navdrag.ts — a drop can
  // release over ANY control, not just the handlers that remembered to check.
  const { drag, arm } = useNavDrag<DropTarget>({
    scrollRef: navScrollRef,
    resolve: resolveDrop,
    commit: commitDrop,
    onZone: onDragZone,
  });

  // The terminal lights up only once the drop actually RESOLVES to a mention —
  // a cross-project drag is over the same pixels and must not promise anything.
  useEffect(() => {
    const on = drag?.target?.kind === "mention";
    document.body.classList.toggle("drop-mention", on);
    return () => document.body.classList.remove("drop-mention");
  }, [drag?.target?.kind]);
  /** The gap element, rendered at the landing slot of the group being hovered.
   *  `before === null` means "at the end of that group". */
  const gapAt = (repo: string, tier: Tier, before: string | null) =>
    drag?.item.kind === "place" && drag.target?.kind === "tier"
    && drag.target.repo === repo && drag.target.lands === tier && drag.target.gap === before;
  const projGapAt = (root: string | null) =>
    drag?.item.kind === "project" && drag.target?.kind === "project" && drag.target.before === root;
  /** Which tiers must exist as drop targets for the drag in flight, even empty:
   *  an empty group renders nothing, and a tier you cannot see is a tier you
   *  cannot drop on — the reason "pin the first place" was undraggable. */
  const dragTiersFor = (repo: string): Tier[] =>
    drag?.item.kind === "place" && drag.item.repo === repo
      ? [...LIVE_TIERS, ...DORMANT_TIERS].filter((t) => t !== "active")
      : [];

  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => setFlash(null), 1600);
    return () => clearTimeout(t);
  }, [flash]);
  useEffect(() => {
    if (!undo) return;
    const t = setTimeout(() => setUndo(null), 8000);
    return () => clearTimeout(t);
  }, [undo]);

  const createPlace = async (repo: string, branch: string, name: string, base: string, provider: Harness, model: string) => {
    if (!branch) return;
    if (!(await ensureCodexCli(provider))) return;
    // Dismiss the form and put a ghost row in the nav IMMEDIATELY — the click is
    // acknowledged before any of the work starts. The label is the same
    // derivation the old success path used as its fallback; core may land on a
    // different slug (origin/ stripped, holder reuse), which is why the ghost is
    // retired by `id` and the selection below still uses core's answer.
    const id = ++pendingSeq.current;
    const label = (name || branch).replace(/\//g, "-");
    setPendingNew((v) => [...v, { id, repo, label }]);
    setNewFor(null);
    setNewBase("");
    setNewDraft(null);
    try {
      const r = await runCmd("new_place", { repo, branch, base: base || null, name: name || null, provider, model: model || null });
      // Select core's ACTUAL final slug (origin/ stripped, holder-reuse applied);
      // fall back to the old derivation only if the backend didn't report one.
      if (r?.ok) { setActiveProvider(provider); setSel({ repo, slug: r.slug ?? label }); }
      // The worktree and brief exist; only the agent was refused. Select the
      // place and ask — putting the form back would offer to create it twice.
      else if (r?.code === EXIT_LAUNCH_REFUSED) {
        setSel({ repo, slug: r.slug ?? label });
        noteRefusal(r, repo, r.slug ?? label, provider, model);
      }
      // A rejected create is usually a fixable typo (a base that does not exist,
      // a branch checked out in another worktree). Put the form back with what
      // was typed still in it — dismissing on submit must not also mean losing
      // the input. `runCmd` owns the banner, so this only restores the fields.
      else if (r) { setNewDraft({ branch, name, base, provider, model }); setNewBase(base); setNewFor(repo); }
    } finally {
      // `runCmd` awaits its own refresh() before returning, so the real row is
      // already in `ws` by now — the ghost hands over with no empty frame
      // between them. `finally`: a failed create must not leave a row spinning
      // forever (runCmd has already put the reason in the error banner).
      setPendingNew((v) => v.filter((x) => x.id !== id));
    }
  };
  // The `agent-instructions` branch's review lane: a place with core's brief
  // and the default agent, which explains the change and lands or abandons it
  // on the user's word. Opened after a LOCAL Fix / Apply and from the To do
  // row. A refused launch leaves the place ready and asks "Launch anyway?" —
  // nothing is forced behind the user's back.
  const reviewLane = async (repo: string) => {
    const provider = settings.default_provider;
    const model = settings.default_models[provider] ?? "";
    if (!(await ensureCodexCli(provider))) return;
    setProjSheet(null);
    setProjSheetTodo(false);
    const r = await runCmd("rules_review", { repo, provider, model: model || null });
    if (r?.slug && (r.ok || r.code === EXIT_LAUNCH_REFUSED)) {
      setActiveProvider(provider);
      setSel({ repo, slug: r.slug });
      setTermFocus((v) => v + 1);
    }
    if (r?.slug) noteRefusal(r, repo, r.slug, provider, model);
    probeAgentSetup(repo);
  };
  const openLane = (repo: string, slug: string) => {
    setProjSheet(null);
    setProjSheetTodo(false);
    setSel({ repo, slug });
    setTermFocus((v) => v + 1);
  };
  const removeLane = async (repo: string) => {
    await runCmd("rules_lane_remove", { repo });
    await probeAgentSetup(repo);
  };
  // The switcher owns its own text now; this just runs the op and reports.
  const doSwitch = async (branch: string) => {
    if (!sel) return false;
    const b = branch.trim();
    if (!b) return false;
    return !!(await runCmd("switch_place", { repo: sel.repo, slug: sel.slug, branch: b, base: null }))?.ok;
  };
  // Topbar ⋯ remove — the same one dialog the ctx menu opens (`openRemove`), so
  // there is exactly one confirmation for this command and one place to read
  // what it will destroy.
  const removeSelected = () => { if (sel) openRemove(sel.repo, sel.slug); };

  const toggleProject = (root: string) => {
    setCollapsed((c) => {
      const next = { ...c, [root]: !c[root] };
      updateSettings({ collapsed: next });
      return next;
    });
  };
  const isOpen = (key: string, def: boolean) => groupOpen[key] ?? def;
  const toggleGroup = (key: string, def: boolean) =>
    setGroupOpen((g) => ({ ...g, [key]: !(g[key] ?? def) }));

  // ── the sidebar: pinned column, or an overlay that comes and goes ────────
  // Everything below is deliberately built out of REFS and stable callbacks:
  // the window keydown listener registers once, and a chord that re-registered
  // the listener on every settings change would drop keystrokes mid-gesture.
  const navState = useRef({ pinned: DEFAULTS.nav_pinned, revealed: false, hover: DEFAULTS.nav_hover_reveal, initAsk: false });
  navState.current = { pinned: settings.nav_pinned, revealed: navRevealed, hover: settings.nav_hover_reveal, initAsk: !!initAsk };
  /** Pointer presence, per element. The rail and the sidebar are separate boxes
   *  with a seam between them, so this is two flags and one timer rather than a
   *  single "is the pointer in the region" boolean that a diagonal exit breaks. */
  const navOver = useRef({ rail: false, nav: false });
  const navHideTimer = useRef<number | null>(null);
  /** Where the keyboard was before ⌘B/⌘2 took it into the filter, so hiding
   *  hands it back instead of dropping it on <body>. */
  const navReturn = useRef<HTMLElement | null>(null);
  /** Focus the filter on the NEXT render that actually shows the overlay — a
   *  hidden nav is `display: none`, and focusing inside one silently fails. */
  const navFocusPending = useRef(false);

  /** Conditions under which the leave timer must not fire. Read at FIRE time,
   *  not when the timer is armed: a menu can open while the timer is running.
   *  `.menu-catch` is the one query that covers every menu in the app at once
   *  (CtxMenu renders it, and so do the sort and topbar popovers). */
  const navSticky = () =>
    navState.current.initAsk ||
    !!document.querySelector(".menu-catch") ||
    document.body.classList.contains("dragging") ||
    !!navRef.current?.contains(document.activeElement);

  const clearNavHide = useCallback(() => {
    if (navHideTimer.current !== null) clearTimeout(navHideTimer.current);
    navHideTimer.current = null;
  }, []);

  const hideNav = useCallback(() => {
    clearNavHide();
    setNavRevealed((was) => {
      // Hand the keyboard back only if the sidebar still holds it — focus that
      // has legitimately moved on (a terminal click, a dialog) is not ours.
      if (was && navReturn.current && navRef.current?.contains(document.activeElement))
        navReturn.current.focus();
      navReturn.current = null;
      return false;
    });
  }, [clearNavHide]);

  /** Arm (or re-arm) the close. Re-polls rather than subscribing to each sticky
   *  source: a menu, a drag and a focused rename each end through their own
   *  code, and "when the sticky condition ends with the pointer already outside,
   *  hide after the same delay" is exactly one 300ms poll, not five callbacks. */
  const armNavHide = useCallback(() => {
    clearNavHide();
    const tick = () => {
      navHideTimer.current = null;
      // The pointer came back: `pointerleave` will arm this again on the way out.
      if (navOver.current.rail || navOver.current.nav) return;
      if (navSticky()) { navHideTimer.current = window.setTimeout(tick, NAV_HIDE_MS); return; }
      hideNav();
    };
    navHideTimer.current = window.setTimeout(tick, NAV_HIDE_MS);
  }, [clearNavHide, hideNav]);

  /** Show the overlay. `focus` is the keyboard path (⌘B / ⌘2), which also takes
   *  the filter — hovering must NOT, or the pointer would steal the terminal's
   *  keyboard every time it crossed the rail. */
  const revealNav = useCallback((focus: boolean) => {
    if (navState.current.pinned) { if (focus) searchRef.current?.focus(); return; }
    clearNavHide();
    if (focus && !navState.current.revealed) {
      const el = document.activeElement;
      navReturn.current = el instanceof HTMLElement && el !== document.body ? el : null;
      navFocusPending.current = true;
    }
    setNavRevealed(true);
  }, [clearNavHide]);

  /** The one persisted half. Stable, and written the same way `updateSettings`
   *  would — through `setSettings` so a pre-hydration ⌘B is not reverted. */
  const setNavPinned = useCallback((pinned: boolean) => {
    setSettings((prev) => {
      if (prev.nav_pinned === pinned) return prev;
      const next = { ...prev, nav_pinned: pinned };
      applySettings(next);
      if (hydrated.current) saveSettings(next);
      else preHydration.current.nav_pinned = pinned;
      return next;
    });
    clearNavHide();
    // Unpinning leaves the panel ON SCREEN as the overlay: the sidebar you were
    // reading must not blink out from under the click that unpinned it, and its
    // fade-out on the way to the terminal IS the confirmation that it unpinned.
    setNavRevealed(!pinned);
    if (!pinned) armNavHide();
  }, [armNavHide, clearNavHide]);

  /** ⌘B, and the whole story it tells: pinned → unpin (peel it off the layout),
   *  hidden → reveal with the filter focused, revealed → pin. So ⌘B ⌘B from
   *  nothing pins, and ⌘B Esc is a peek. */
  const navChord = useCallback(() => {
    const st = navState.current;
    if (st.pinned) setNavPinned(false);
    else if (st.revealed) setNavPinned(true);
    else revealNav(true);
  }, [revealNav, setNavPinned]);

  useEffect(() => {
    if (!navFocusPending.current || !navRevealed) return;
    navFocusPending.current = false;
    searchRef.current?.focus();
  }, [navRevealed]);
  // Pinning from anywhere (the Settings segmented control included) retires the
  // overlay — there is nothing to overlay once the panel owns a column.
  useEffect(() => { if (settings.nav_pinned) { clearNavHide(); setNavRevealed(false); } }, [settings.nav_pinned, clearNavHide]);
  useEffect(() => clearNavHide, [clearNavHide]);

  /** `pointerenter`/`pointerleave` on the two elements — NOT `mouseout`
   *  bubbling, which fires on every internal boundary the pointer crosses. */
  const navPointer = (which: "rail" | "nav", inside: boolean) => {
    navOver.current[which] = inside;
    if (inside) {
      clearNavHide();
      if (which === "rail" && !navState.current.pinned && navState.current.hover) revealNav(false);
    } else if (!navOver.current.rail && !navOver.current.nav && navState.current.revealed) {
      armNavHide();
    }
  };
  // Right rail → dock tab. Clicking the ACTIVE tab collapses the dock (VS Code's
  // model), which is why the topbar no longer carries its own dock toggle.
  //
  // The section in the LOWER slot is not a tab: its icon focuses it, opening
  // the column first when ⌘J had closed it, and never collapses anything (⌘J
  // does). It writes no `dock_tab`, so the upper half keeps what it showed.
  // `!dockShown || lowerOn` rather than `lowerSet` alone: a column too short
  // for both halves shows the Terminal as a plain tab, and there the icon is
  // a plain tab's.
  const [lowerFocus, setLowerFocus] = useState(0);
  const pickDockTab = (tab: Settings["dock_tab"]) => {
    if (tab === settings.dock_lower && (!dockShown || lowerOn)) {
      if (!eff.dock_open) updatePanels({ dock_open: true });
      setLowerFocus((v) => v + 1);
      return;
    }
    updatePanels(
      eff.dock_open && shownTab === tab
        ? { dock_open: false }
        : { dock_tab: tab, dock_open: true },
    );
  };
  // right dock (Files / Terminal) — remembered per place, with the global value
  // as the seed. Stable useCallback (updatePanels reads the place from a ref),
  // so the keydown effect still registers once.
  const toggleDock = useCallback(() => {
    updatePanels((cur) => ({ dock_open: !cur.dock_open }));
  }, [updatePanels]);
  // ⌘2 — Places. Always REVEALS and never toggles: a chord aimed at a view
  // that closed it instead is the one behaviour a keyboard user cannot undo
  // without looking. Pinned, there is nothing to reveal, so it takes the filter.
  const focusPlaces = useCallback(() => { revealNav(true); }, [revealNav]);
  // ⌘-digit / ⌘E read live state (selection, editor cmd) — hold it in a ref so
  // the keydown listener stays stable (registered once, no per-render churn).
  // The history step, for the chord handler below (stable effect, live function).
  const navStepRef = useRef<(dir: -1 | 1) => void>(() => {});
  const keyRef = useRef({ selectedPath: null as string | null, editorCmd: settings.editor_cmd, switchOpen, dockFile: null as string | null, reading: false, settingsOpen: false, filesTabOpen: false, mdPreview: false, mdZoom: DEFAULTS.files_md_zoom, appZoom: DEFAULTS.app_zoom, dockShown: false, dockTab: "files" as Settings["dock_tab"] | null, mainTermUp: false, dockTermUp: false, findOn: null as null | Surface, lowerUp: false, lowerSet: false, dockOpen: false, dockEligible: false, dockFits: true, navPinned: false, ideasOn: false });
  const filesTabOpen = eff.dock_open && shownTab === "files";
  keyRef.current = {
    selectedPath: selected?.path ?? null, editorCmd: settings.editor_cmd, switchOpen, dockFile, reading, settingsOpen,
    filesTabOpen, ideasOn,
    // ⌘+/⌘−/⌘0 only mean something while a RENDERED markdown doc is on screen —
    // in the dock's Files tab or in the reader. Anywhere else the chord is left
    // alone rather than silently adjusting a size nobody can see.
    mdPreview: (reading || filesTabOpen) && !!dockFile && fileInfo(dockFile).kind === "markdown" && !settings.files_md_source,
    // The SELECTED place's size, not the global one — the chord must move the
    // same number the header shows, which is `eff`.
    mdZoom: eff.files_md_zoom,
    // App zoom is global by nature — one window, one page zoom.
    appZoom: settings.app_zoom,
    // ⌘F: which surfaces can take the bar, and which one already has it.
    dockShown, dockTab: findDockTab, mainTermUp: !!selected?.tmux_session.up, dockTermUp: !!selected?.tmux_session.up || (wsDock !== null && wsTerminalAvailable), findOn,
    lowerUp: lowerOn, lowerSet: !wsDock && lowerSet,
    // ⌘J's "no room" notice.
    dockOpen: eff.dock_open, dockEligible, dockFits, navPinned: settings.nav_pinned,
  };
  const newWorktreeRef = useRef<() => void>(() => {});
  newWorktreeRef.current = () => {
    const roots = (ws?.projects ?? []).filter((p) => p.ok).map((p) => p.root);
    const cur = sel && roots.includes(sel.repo) ? sel.repo : null;
    setNewBase(""); setNewDraft(null);
    if (cur) { setNewChoose(false); setNewFor(cur); }
    else if (roots.length === 1) { setNewChoose(false); setNewFor(roots[0]); }
    else if (roots.length > 1) { setNewChoose(true); setNewFor(roots[0]); }
    else void addProject();
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Esc closes the find bar before anything else — but NOT when the
      // terminal has the keyboard, where Escape is the user's (vim, a menu, a
      // prompt) and swallowing it would be a worse bug than a bar left open.
      // The bar's own handler covers Escape while the field or its buttons are
      // focused; this is the case where focus went back to the content.
      if (e.key === "Escape" && keyRef.current.findOn && !keyRef.current.settingsOpen && !keyRef.current.switchOpen) {
        const inTerm = e.target instanceof Element && e.target.closest(".term-host");
        if (!inTerm) {
          e.preventDefault();
          setFindOn(null);
          return;
        }
      }
      // Esc leaves reading mode — but only when reading is the TOP surface.
      // The Settings modal and the ⌘K palette are above it and own Escape
      // first, or one keypress dismisses the thing you can't see.
      if (e.key === "Escape" && keyRef.current.reading && !keyRef.current.settingsOpen && !keyRef.current.switchOpen) {
        e.preventDefault();
        setReading(false);
        return;
      }
      // Esc closes the revealed sidebar — LAST in the Escape chain, so every
      // surface that already owns the key keeps it. `.menu-catch` covers the ctx
      // menus and popovers; a rename editor stops Escape from ever reaching this
      // listener (TitleEditor calls stopPropagation). No preventDefault: a
      // terminal in vim gets its Escape either way, and swallowing it there
      // would be a far worse bug than a sidebar that also closed.
      if (e.key === "Escape" && navState.current.revealed && !keyRef.current.settingsOpen
          && !keyRef.current.switchOpen && !keyRef.current.reading && !keyRef.current.findOn
          && !document.querySelector(".menu-catch")) {
        hideNav();
        return;
      }
      // F2 renames the row on screen (a lane, a workspace chat, a workspace).
      // Never from a text field, which xterm's own textarea is, so the
      // terminal keeps its F2; never behind a dialog.
      if (e.key === "F2") {
        const t = e.target instanceof Element ? e.target : null;
        const inField = !!t?.closest("input, textarea, select, [contenteditable='true']");
        if (isRenameKey(e, inField) && !modalOpen() && renameKey.current()) e.preventDefault();
        return;
      }
      // Which size chord this is, if any (undefined = not one). Computed HERE,
      // above the guard, so the guard and the handler below ask the same
      // question of the same event instead of each deciding for itself what a
      // size chord is — the exception and the thing it excepts cannot drift.
      const dir = e.metaKey && !e.ctrlKey ? zoomDir(e) : undefined;
      // ── one guard for every app chord ────────────────────────────────────
      // Nothing below this line means anything while a dialog is up: ⌘B, ⌘J,
      // ⌘1 and friends rearrange panels nobody can see. They are UNBOUND here,
      // not swallowed — no preventDefault, so the key keeps whatever it would
      // otherwise do rather than vanishing into a handler that did nothing.
      //
      // The test is the DOM, not a mirror of open-dialog state: every overlay
      // in the app paints a `.modal-scrim` (Settings, What's new) or a `.scrim`
      // (the Project and Status sheets, the ⌘K palette and every `.scrim-center`
      // dialog), so a dialog added later is covered without anyone remembering
      // to add a flag. Same reasoning as the sidebar's `.menu-catch` check.
      //
      // Four exceptions. Two of them CLOSE what is on top rather than moving
      // anything behind it: ⌘, when Settings is the only thing up, and ⌘K when
      // the palette already owns the keyboard. ⌘F with Settings alone finds IN
      // it (its header search). The fourth is page zoom, which
      // changes the view and moves nothing — it cannot disturb what a dialog is
      // holding, and "make everything bigger" is exactly what you reach for
      // while squinting at Settings, whose own size slider is right there. The
      // ⌥ variant is NOT excepted: it resizes the markdown reader, a surface
      // behind the dialog that nobody can see. The Escape chain above is
      // deliberately left alone — it orders who gets Escape, which is a
      // different question from which chords are live.
      if ((e.metaKey || e.ctrlKey) && modalOpen()) {
        const plain = e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.repeat;
        const closesSettings = plain && e.key === "," && onlySettingsOpen();
        const closesPalette = plain && e.key.toLowerCase() === "k" && keyRef.current.switchOpen;
        // ⌘F with Settings alone moves nothing behind it either: it focuses the
        // sheet's own search box (the ⌘F branch below sends it there).
        const findsInSettings = plain && e.key.toLowerCase() === "f" && onlySettingsOpen();
        const pageZoom = dir !== undefined && !e.altKey;
        if (!closesSettings && !closesPalette && !findsInSettings && !pageZoom) return;
      }
      // ⌘⇧T — new dock terminal. The chord this started as; ⌘T (in the
      // meta-only section below) is the advertised one now and ⌘⇧T is kept as
      // a silent alias, since it costs nothing and fingers remember.
      // Handled BEFORE the meta-only guard (it needs shift), and after the
      // modal guard, which is what used to be its `switchOpen` check. ⌘ only
      // (not ctrl) so Ctrl+Shift+T still reaches the embedded shell. No-op
      // unless the dock's Terminal tab is mounted (it ignores the token
      // otherwise) — which is exactly the gap ⌘T closes.
      if (e.metaKey && e.shiftKey && !e.altKey && !e.repeat && e.key.toLowerCase() === "t") {
        e.preventDefault();
        setNewTermToken((v) => v + 1);
        return;
      }
      // ⌘⇧E — reading mode: the dock's current file expands over the main pane.
      // No-op with no file open, so the chord can't blank the terminal for
      // nothing. Also shift-guarded, hence its place above the meta-only gate.
      if (e.metaKey && e.shiftKey && !e.altKey && !e.repeat && e.key.toLowerCase() === "e") {
        e.preventDefault();
        // Only meaningful with the Files tab showing a file — opening a reader
        // over the Terminal tab is noise. (Behind a dialog it never gets here:
        // the modal guard above returned.)
        setReading((v) => (v ? false : keyRef.current.filesTabOpen && !!keyRef.current.dockFile));
        return;
      }
      // ⌘⇧I — the Ideas companion window (open, or bring it forward). Shift-
      // guarded, so above the meta-only gate like ⌘⇧T. `e.code` too, so a
      // layout whose I key types another letter still has it.
      // Beta (beta.ts): off, the chord is not taken at all, as before Ideas.
      if (keyRef.current.ideasOn && e.metaKey && e.shiftKey && !e.altKey && !e.ctrlKey && !e.repeat && (e.key.toLowerCase() === "i" || e.code === "KeyI")) {
        e.preventDefault();
        openIdeas();
        return;
      }
      // ⌘+ / ⌘− / ⌘0 — OVERALL app size; ⌘⌥ the same keys — the rendered
      // markdown's reading size. ABOVE the meta-only gate on purpose: on a US
      // layout ⌘+ arrives as ⌘⇧= (key "+"), and the gate drops every shifted
      // chord (and every ⌥ one). Repeat is allowed here, unlike the toggles —
      // holding the key to walk up the steps is the point.
      //
      // The unmodified chord is the APP's because that is what it means in every
      // other Mac app, and because it is the one that reaches the terminal:
      // `--ui-rem` deliberately leaves the xterm grid alone, so before this the
      // only way to make a tmux pane legible was a second, separate slider.
      // Markdown reading size keeps its header +/− buttons either way.
      // The `dir === undefined` case FALLS THROUGH to the meta-only section
      // rather than returning: ⌘ plus anything that is not a size key is still
      // somebody else's chord. (`dir` itself is computed above the modal guard,
      // which needs it to make page zoom its one non-closing exception.)
      if (dir !== undefined) {
        const kr = keyRef.current;
        if (e.altKey) {
          if (!kr.mdPreview) return;
          e.preventDefault();
          const cur = clampMdZoom(kr.mdZoom);
          const next = dir === 0 ? DEFAULTS.files_md_zoom : stepMdZoom(cur, dir);
          // keyRef is rebuilt on render; without this the second press of a fast
          // double-tap would step from the value the FIRST one started at.
          kr.mdZoom = next;
          // updatePanels, not updateSettings: the size belongs to the place being
          // read. (It is `useCallback([])`-stable, so this stale-closure-free.)
          if (next !== cur) updatePanels({ files_md_zoom: next });
          return;
        }
        // Deliberately NOT gated on the ⌘K palette or the Settings sheet, unlike
        // every other chord in here: "make everything bigger" is exactly what
        // you reach for while squinting at a sheet, and page zoom cannot disturb
        // what either of them is holding. That is precisely why the modal guard
        // above lets this one through while unbinding all the rest.
        e.preventDefault();
        const cur = clampZoom(kr.appZoom);
        const next = dir === 0 ? DEFAULTS.app_zoom : stepZoom(cur, dir);
        kr.appZoom = next; // same fast-double-tap reason as mdZoom above
        // `updateSettings` is re-created every render, and this effect re-registers
        // only on its own deps — so the copy captured here is from an ARBITRARY
        // past render, not necessarily the latest. Safe anyway, and deliberately
        // not in the deps: it reads state exclusively through the functional
        // `setSettings` and refs, so every copy of it behaves identically. Do not
        // reuse that reasoning for a value read out of a render closure.
        if (next !== cur) updateSettings({ app_zoom: next });
        return;
      }
      // ⌘[ / ⌘] — and ⌘← / ⌘→ outside a text field — back / forward through
      // navigation history. Above the meta-only gate because repeat is
      // allowed (hold to walk back), and below the modal guard, so under a
      // dialog the chord is unbound rather than moving what is behind it.
      const navDir = navChordDir(e);
      if (navDir !== undefined) {
        e.preventDefault();
        navStepRef.current(navDir);
        return;
      }
      if (!(e.metaKey || e.ctrlKey) || e.repeat || e.shiftKey || e.altKey) return;
      const k = e.key.toLowerCase();
      // ⌘K — quick switcher. A meta chord fires PAST the embedded terminal (like
      // ⌘B/⌘,) so it opens even with the terminal focused; toggles closed if open.
      if (e.metaKey && k === "k") {
        e.preventDefault();
        setSwitchOpen((v) => !v);
        return;
      }
      // ⌘N — new worktree. "Current project" is the SELECTED place's repo (`sel`,
      // not `selected`, which is null for the seconds before the first list).
      // Home / nothing selected has none: one project opens straight onto it,
      // several open the dialog with a project picker, none offers Add project.
      // Fires from a text field too (as in every Mac app) — the modal guard
      // above already keeps it from stacking on another dialog. Meta only: Ctrl+N
      // is the shell's (next history line) and never reaches here.
      if (e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey && (k === "n" || e.code === "KeyN")) {
        e.preventDefault();
        newWorktreeRef.current();
        return;
      }
      // (The palette's own "swallow the other chords" check used to live here.
      // The modal guard above subsumes it — the palette paints `.scrim`.)
      if (k === "b") {
        // Ctrl+B is the tmux prefix — let the embedded terminal keep it; ⌘B still toggles
        if (e.ctrlKey && !e.metaKey && e.target instanceof Element && e.target.closest(".term-host")) return;
        e.preventDefault();
        navChord();
      } else if (e.metaKey && k === "j") {
        // ⌘J — toggle the right dock (Files / Terminal). Meta chord fires past
        // the embedded terminal, like ⌘B.
        e.preventDefault();
        toggleDock();
        // Opening a dock the window has no room for changes nothing on
        // screen; the rail's tooltip was the only place that said why, and
        // with the reference panels beside Places a silent ⌘J reads as broken.
        const kr = keyRef.current;
        if (!kr.dockOpen && kr.dockEligible && !kr.dockFits) {
          setNotice(kr.navPinned
            ? "The window is too narrow for the reference panels — widen it, or unpin Places (⌘B)."
            : "The window is too narrow for the reference panels — widen it to show them.");
        }
      } else if (e.metaKey && k === "t") {
        // ⌘T — new terminal, macOS Terminal's chord and the ADVERTISED one now
        // (⌘⇧T, handled above, stays as a silent alias). ⌘-only like ⌘J, so
        // plain Ctrl+T keeps reaching the embedded shell: no branch in this
        // chain but ⌘B answers a ctrl-only chord, and nothing here calls
        // preventDefault for one.
        //
        // Two jobs, never both at once. With the Terminal tab already on
        // screen the chord adds a shell; anywhere else (dock closed, or open
        // on Files) it brings the tab up and stops — MOUNTING TerminalTabs
        // already restores the remembered tabs (or spawns the first one), so
        // adding on top of that would double up. The token consumer skips its
        // initial value precisely so a bump in the same render as the mount
        // does nothing; this branch doesn't fight that, it relies on it.
        e.preventDefault();
        const kr = keyRef.current;
        if (wsDockRef.current && remoteHost() !== null) return;
        if (kr.dockShown && (kr.dockTab === "terminal" || kr.lowerUp)) setNewTermToken((v) => v + 1);
        else if (kr.lowerSet && !kr.dockShown) {
          // The Terminal lives in the lower slot: bring the column back
          // rather than turning the upper half into a Terminal tab.
          updatePanels({ dock_open: true });
        } else {
          // The same write the right rail makes (pickDockTab) — one
          // updatePanels carrying only the two fields this act chose, so no
          // seeded value gets frozen into a place that never set it.
          updatePanels({ dock_tab: "terminal", dock_open: true });
        }
      } else if (e.metaKey && e.key === ",") {
        // ⌘, opens Settings (macOS convention) — a meta chord is safe past the
        // term-host (its passthrough concerns are ctrl-only). Esc already closes.
        e.preventDefault();
        setSettingsAt((v) => (v ? null : { cat: "general" }));
      } else if (e.metaKey && k === "f") {
        // ⌘F — find. Which surface depends on where the user is (see findTarget);
        // a second press re-selects the field rather than toggling the bar shut,
        // which is what every other find bar does.
        e.preventDefault();
        // Settings up (and alone — the guard above let nothing else through):
        // its header search is the find field, never the terminal under it.
        if (onlySettingsOpen()) {
          setSettingsFindToken((v) => v + 1);
          return;
        }
        // `lastSurface` is read HERE, live. A copy taken during render goes
        // stale the moment the user does something that changes no React state
        // — clicking into a terminal to focus it, clicking the open file's
        // text — and ⌘F would then open on whichever surface last happened to
        // re-render.
        const target = findTarget({ ...keyRef.current, last: lastSurface.current });
        if (!target) return;
        setFindOn(target);
        setFindToken((v) => v + 1);
      } else if (e.metaKey && e.key >= "1" && e.key <= "9") {
        // ⌘1..N — jump to a nav view. Two targets only, so ⌘3..⌘9 fall through
        // WITHOUT preventDefault: unbound keys rather than chords that swallow
        // themselves. Meta-only is safe past the term-host.
        const idx = e.key.charCodeAt(0) - 49; // '1' → 0
        const target = NAV_CHORDS[idx];
        if (!target) return;
        e.preventDefault();
        // ⌘1 deliberately leaves the sidebar alone: Home is a destination in the
        // main pane, and a chord that also moved a panel would be two acts.
        if (target === "home") { setSel(null); setWsOpen(null); setIdeaOpen(null); setDiskOpen(null); setMenu(null); closeCtx(); }
        else focusPlaces();
      } else if (e.metaKey && k === "e") {
        // ⌘E — open the selected place in the editor (no-op when nothing selected).
        e.preventDefault();
        const path = keyRef.current.selectedPath;
        if (path) invoke("open_editor", { path, cmd: keyRef.current.editorCmd }).catch((err) => fail(err));
      }
    };
    window.addEventListener("keydown", onKey);
    // Registered right behind `onKey`, in the same effect, because it reads the
    // `defaultPrevented` flag onKey's branches set — and two bubble-phase
    // listeners on one target fire in registration order. Keeping the pair
    // adjacent is what makes that ordering a fact rather than a coincidence of
    // where two effects happen to sit in the file.
    window.addEventListener("keydown", trackChord);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keydown", trackChord);
    };
  }, [navChord, focusPlaces, hideNav, toggleDock, updatePanels, fail]);

  // The menu bar's items that no chord does (winmenu.rs); the rest replay
  // their chord into the handler above (menu.ts). Behind a dialog they do
  // nothing, as the chords do.
  const menuActRef = useRef<(id: string) => void>(() => {});
  menuActRef.current = (id) => {
    if (modalOpen()) return;
    if (id === "add-project") void addProject();
    else if (id === "updates") openSettings({ cat: "updates" });
    else if (id === "release-notes") void showReleaseNotes();
    else if (id === "documentation") {
      if (selected) updatePanels({ dock_tab: "docs", dock_open: true });
      else setNotice("Open a place to read its documents.");
    }
  };
  useEffect(() => wireMenu("main", (id) => menuActRef.current(id)), []);

  const q = filter.trim().toLowerCase();
  const matchPlace = (p: Place) =>
    !q ||
    p.slug.toLowerCase().includes(q) ||
    // a renamed place has to be findable by the name on screen — and still by
    // its slug, which is what the directory and the tmux session are called
    (p.declared?.title ?? "").toLowerCase().includes(q) ||
    (p.branch ?? "").toLowerCase().includes(q) ||
    (p.declared?.note ?? "").toLowerCase().includes(q);
  // The text filter and the attention filter COMPOSE, as one predicate applied
  // exactly where `matchPlace` was. Nothing else has to learn about attention:
  // the empty-group hiding the text filter already does (`buckets[g]?.length`
  // in ProjectNode) then covers both for free.
  const visiblePlace = (p: Place) => matchPlace(p) && (!attnOnly || hasAttention(p));

  /** Enter in the filter: select the FIRST row the tree is showing. Read off the
   *  DOM rather than recomputed — the rendered order already accounts for the
   *  sort mode, collapsed projects, collapsed tier groups and hidden tiers, and
   *  a second implementation of that ordering would be a mirror that drifts.
   *  SELECT only, never enter: it is the keyboard's version of a row click. */
  const enterFirstMatch = () => {
    // A filtered list may lead with a workspace's chat whose title matches.
    const row = navScrollRef.current?.querySelector<HTMLElement>(`li.row[data-slug]:not(.pending)${q ? ", [data-testid=ws-chat-row]" : ""}`);
    if (row?.dataset.chat) { row.click(); return; }
    const repo = row?.closest<HTMLElement>("[data-project-root]")?.dataset.projectRoot;
    if (repo && row?.dataset.slug) { fromRow(row, repo, row.dataset.slug); selectSlug(repo, row.dataset.slug); }
    hideNav();
  };

  // workspace-wide stats for the Briefing cockpit
  const allPlaces = useMemo(
    () => (ws?.projects ?? []).flatMap((pv) => (pv.snapshot?.places ?? []).map((p) => ({ pv, p }))),
    [ws],
  );
  // A notification names the place as the nav does: project / place.
  placeLabel.current = (path: string) => {
    const hit = allPlaces.find(({ p }) => p.path === path);
    return hit ? `${hit.pv.name ?? hit.pv.root.split("/").pop()} / ${hit.p.slug}` : path.split("/").pop() ?? path;
  };
  const stats = useMemo(() => {
    let live = 0, dirty = 0;
    for (const { p } of allPlaces) { if (p.tmux_session.up) live++; if (p.dirty) dirty++; }
    return { live, dirty };
  }, [allPlaces]);
  // Home "resume where you left off" — same clock and same order as the nav
  // tree, because it is the same question asked from the empty state.
  // `donePaths` is a dep, not a bystander: `activityAt` reads it, so a task
  // finishing while the home view is up has to be able to re-rank the list.
  const resume = useMemo(
    () => allPlaces
      .filter(({ p }) => !p.is_main)
      .sort((a, b) => activityAt(b.p) - activityAt(a.p))
      .slice(0, 6),
    [allPlaces, donePaths],
  );
  // Restore-on-launch target, and the ONE list-shaped thing that still ranks by
  // opens. Kept separate from `resume` above on purpose: `activityAt` counts
  // commits, and a CLI-made worktree that was never opened would then be what
  // the app launches into. See `usedEpoch`. Nothing renders this — it is one
  // place, read once.
  const restoreTarget = useMemo(
    () => allPlaces
      .filter(({ p }) => !p.is_main)
      .sort((a, b) => usedEpoch(b.p) - usedEpoch(a.p))[0],
    [allPlaces],
  );

  // Restore last place on launch (opt-in). SELECTION-ONLY: this calls setSel and
  // nothing else — NO enterPlace/touch_place/open_place (those would auto-resume a
  // Claude session on every reboot). TerminalPane attaches on its own if the tmux
  // session is up; otherwise the place view shows its normal "Enter ▸ to start".
  // Target = the most recently USED place across all projects (max of opened /
  // worked, main excluded) — NOT the top of the Resume list, which ranks by
  // activity and would hand this a place that only has a commit.
  // Fires exactly once, and only after BOTH settings hydration and the
  // first workspace load have landed, only if restore_last is on, and only if the
  // user hasn't already selected something.
  const restoredOnce = useRef(false);
  useEffect(() => {
    if (restoredOnce.current) return;
    if (!hydrated.current || !ws) return; // wait for both hydration + first ws load
    restoredOnce.current = true; // launch moment passed — one-shot even with the
    // toggle off, so enabling it later can't yank the selection mid-session
    if (!settings.restore_last) return;
    if (sel) return; // user already clicked — don't override their choice
    // The workspace view it was quit on, once the workspaces are here.
    let view: LastView | null = null;
    try { view = lastView(window.localStorage.getItem(LAST_VIEW_KEY)); } catch { /* no storage */ }
    if (view && frameOn) { setWsRestore(view); return; }
    if (restoreTarget) setSel({ repo: restoreTarget.pv.root, slug: restoreTarget.p.slug });
  }, [ws, settings.restore_last, restoreTarget, sel]);
  const [wsRestore, setWsRestore] = useState<LastView | null>(null);
  useEffect(() => {
    if (!wsRestore || !wsList) return;
    setWsRestore(null);
    if (sel || wsOpen) return; // something was clicked meanwhile
    navAmend.current = true;
    if (wsById(wsRestore.id)) void showWsRef.current(wsRestore.id, wsRestore.tab, { doc: wsRestore.doc, chat: wsRestore.chat ?? null });
    else if (restoreTarget) setSel({ repo: restoreTarget.pv.root, slug: restoreTarget.p.slug });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once, when the list is here
  }, [wsRestore, wsList]);

  // ── navigation history: ‹ › and ⌘[ ⌘] / ⌘← ⌘→ ─────────────────────────────
  // OBSERVED, not instrumented: the location is derived from the state that
  // decides what the panes show, and every change is handed to the rules in
  // navHistory.ts — so a way of navigating added later is recorded without
  // anyone remembering to. Default is a PUSH; the app's own moves (the launch
  // restore below) AMEND. A missed system path costs an extra entry, a missed
  // user path would have been a silent hole. docs/proposals/nav-history.md.
  //
  // Declared BELOW the launch restore on purpose: effects run in declaration
  // order, so by the time this one runs in the commit where `ws` first lands,
  // `restoredOnce` is already set. Home is recorded in that commit and the
  // restored place lands a render later, well inside COALESCE_MS, so it
  // REPLACES Home as entry 0 — launching is not a navigation you go back from.
  // The dock shell actually in front, reported by the tab strip (see `onFront`).
  const [termFront, setTermFront] = useState<{ key: string; id: number | null | undefined } | null>(null);
  /** The front tab each place's strip last actually SHOWED. Outlives the strip
   *  (an unmount reports `undefined`), so a closed dock can name the shell the
   *  strip will come back on even where nothing was ever picked — the restore
   *  does not write `term_tab_active`. */
  const navSeenFront = useRef<Record<string, number>>({});
  const onTermFront = useCallback((repo: string, slug: string, id: number | null | undefined) => {
    const key = placeKey(repo, slug);
    if (id === null) delete navSeenFront.current[key];
    else if (id !== undefined) navSeenFront.current[key] = id;
    setTermFront({ key, id });
  }, []);
  /** The document chosen in each place's Docs list, by place key. Part of the
   *  location on the Docs tab, as the Files tab's open file is on Files. */
  const [docsPick, setDocsPick] = useState<Record<string, string>>({});
  /** Each place's Docs index as it last answered (whole ones only). */
  const docsKnown = useRef<Record<string, Set<string>>>({});
  /** A memory file's History: open (MainDocument says), and the change shown
   *  in it (MemoryHistory says). `memShut` closes it from here. */
  const [memHistOpen, setMemHistOpen] = useState(false);
  const [memHistAt, setMemHistAt] = useState<string | null>(null);
  const [memShut, setMemShut] = useState(0);
  /** Changes asked for that could not be read: history skips them. */
  const [memGone, setMemGone] = useState<ReadonlySet<string>>(() => new Set());
  const [hist, setHist] = useState<NavHistory>(emptyHistory);
  const histRef = useRef(hist);
  // A place selected before its snapshot resolves (or after it was removed
  // elsewhere) is not somewhere to record yet — null skips the observation.
  // The dock part is what it is ON, whether or not it is open: ⌘J is layout,
  // not a place (docs/proposals/nav-history.md, decision 2).
  const frontHere = sel && termFront?.key === placeKey(sel.repo, sel.slug) ? termFront.id : undefined;
  // Is there a tab strip on screen to report a front shell? Only the open dock
  // on its Terminal tab mounts one (the `<aside className="dock">` condition).
  // The lower slot is a strip too, under any upper tab.
  const stripUp = dockShown && (shownTab === "terminal" || lowerOn);
  // With the strip up but still restoring, the front shell is not known yet —
  // not "none" — so the observation waits rather than recording a location
  // that was never on screen. With NO strip there is nothing to wait for: the
  // shell is the one the strip will restore onto when it mounts (the one it
  // last showed, else the remembered tab), so ⌘J lands on the same location
  // rather than a new one. Waiting there instead left the place unrecorded — and,
  // since the dock state seeds every place visited next, all of those too.
  const shellHere = stripUp ? frontHere
    : sel ? navSeenFront.current[placeKey(sel.repo, sel.slug)] ?? settings.term_tab_active?.[placeKey(sel.repo, sel.slug)] : undefined;
  // The workspace view is a location too: its tab, and the idea it shows.
  // On Memory, its History too when open, and the change shown in it.
  const memHist = wsShown && !wsTerminal && wsTabNow === "memory" && docShown && mainDoc?.tab === "memory" && memHistOpen ? { ...(memHistAt ? { at: memHistAt } : {}) } : null;
  const wsLoc: Loc["ws"] = !sel && wsShown ? { id: wsShown.id, tab: wsTabNow, ...(wsTerminal ? { terminal: true as const } : {}), ...(wsTabNow === "ideas" ? { doc: tabDoc(wsShown.id, "ideas")?.name } : wsTabNow === "memory" ? { doc: memPath(wsShown.id) } : {}), ...(wsChat[wsShown.id] ? { chat: wsChat[wsShown.id]! } : {}), ...(memHist ? { hist: memHist } : {}) } : undefined;
  // Disk over all of it: its scope, and what is picked in a place's treemap.
  const diskLoc: Loc["disk"] = diskOpen ? { scope: diskOpen, ...(diskPath ? { path: diskPath } : {}) } : undefined;
  const navLoc: Loc | null = !sel ? { place: null, ...(ideaShown ? { idea: { id: ideaOpen! } } : {}), ...(wsLoc ? { ws: wsLoc } : {}), ...(diskLoc ? { disk: diskLoc } : {}) } : !selected ? null : stripUp && frontHere === undefined ? null : {
    ...(diskLoc ? { disk: diskLoc } : {}),
    place: { repo: sel.repo, slug: sel.slug },
    dock: {
      tab: shownTab,
      ...(dockFile ? { file: { path: dockFile, line: dockAt?.line, col: dockAt?.col } } : {}),
      // The document chosen in the Docs list (normalize keeps it on Docs only).
      ...(shownTab === "docs" && docsPick[placeKey(sel.repo, sel.slug)] ? { doc: docsPick[placeKey(sel.repo, sel.slug)] } : {}),
      // The shell in front (see `shellHere`).
      ...(shellHere != null ? { shell: shellHere } : {}),
    },
  };
  const navKey = navLoc ? locKey(navLoc) : null;
  if (wsLoc) wsWas.current[wsLoc.id] = wsLoc;
  const navLocRef = useRef(navLoc);
  navLocRef.current = navLoc;
  const commitHist = useCallback((f: (h: NavHistory) => NavHistory) => {
    const next = f(histRef.current);
    if (next === histRef.current) return;
    histRef.current = next;
    setHist(next);
  }, []);
  /** Can history land here? A place removed (here or by an agent) is skipped,
   *  not shown as a dead end. Read through a ref: the chord handler is stable. */
  const wsNavRef = useRef(ws);
  wsNavRef.current = ws;
  const wsAliveRef = useRef((_ws: NonNullable<Loc["ws"]>): boolean => false);
  /** A Disk entry whose place, project or workspace is gone is skipped too. */
  const diskAliveRef = useRef((_s: DiskScope): boolean => true);
  diskAliveRef.current = (d) => d.kind === "all" ? true
    : d.kind === "workspace" ? !!wsById(d.id)
    : d.kind === "project" ? !!ws?.projects.some((p) => p.ok && p.root === d.root)
    : !!ws?.projects.find((p) => p.root === d.repo)?.snapshot?.places.some((pl) => pl.slug === d.slug);
  wsAliveRef.current = (w) => tabsOn.includes(w.tab) && frameOn && !!wsById(w.id)
    && (!w.chat || (wsChatsOn && (wsChats.of(w.id)?.chats.some((c) => c.id === w.chat) ?? true)))
    // A History whose memory is gone, or a change that could not be read.
    && (!w.hist || (wsMem.of(w.id)?.made !== false && !(w.hist.at && memGone.has(w.hist.at))));
  /** A Docs entry whose chosen document left the place's index is skipped. */
  const docsAliveRef = useRef((_l: Loc): boolean => true);
  docsAliveRef.current = (l) => {
    const doc = l.dock?.tab === "docs" ? l.dock.doc : undefined;
    const known = doc && l.place ? docsKnown.current[placeKey(l.place.repo, l.place.slug)] : undefined;
    return !known || known.has(doc!);
  };
  const ideaAliveRef = useRef((_id: string): boolean => false);
  ideaAliveRef.current = (id) => ideasOn && remoteHost() === null && !ideaGone.current.has(id);
  const navAlive = useCallback((l: Loc) => (!l.place
    ? l.idea ? ideaAliveRef.current(l.idea.id) : !l.ws || wsAliveRef.current(l.ws)
    : !!wsNavRef.current?.projects.find((p) => p.root === l.place!.repo)?.snapshot?.places.some((pl) => pl.slug === l.place!.slug) && docsAliveRef.current(l))
    && (!l.disk || diskAliveRef.current(l.disk.scope)), []);
  /** History is putting a location back. Observations are ignored until the
   *  panes show it (or 1.5 s pass — then whatever DID land amends the entry,
   *  so a target that could only be reached partly is recorded as it was). A
   *  pointer press hands control back early: you are navigating again. */
  const navApplying = useRef<{ key: string; where: string; timer: number } | null>(null);
  const endApplying = useCallback(() => {
    if (navApplying.current) window.clearTimeout(navApplying.current.timer);
    navApplying.current = null;
  }, []);
  /** Set by a path where the APP moves the panes on its own, just before it
   *  does: the next observed change amends the current entry instead of
   *  pushing one. */
  const navAmend = useRef(false);
  // What a relaunch restores: the workspace view when that is what is shown. A
  // place, or Home, leaves it to the place's own rule.
  useEffect(() => {
    if (!restoredOnce.current || !navLoc || wsRestore) return;
    try {
      if (navLoc.ws) window.localStorage.setItem(LAST_VIEW_KEY, JSON.stringify(navLoc.ws));
      else window.localStorage.removeItem(LAST_VIEW_KEY);
    } catch { /* nothing is restored */ }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [navKey, !!ws, wsRestore]);
  useEffect(() => {
    if (!restoredOnce.current || !navLoc) return;
    const ap = navApplying.current;
    if (ap) {
      if (ap.key === navKey) { endApplying(); return; }
      // A selection history did not ask for — ⌘K, ⌘1, Enter in the filter, an
      // agent's show_doc — is a visit of your own, not the apply landing: hand
      // control back and record it. (A pointer press already does this.)
      if (whereKey(navLoc) === ap.where) return;
      endApplying();
    }
    const mode = navAmend.current ? "amend" : "push";
    navAmend.current = false;
    commitHist((h) => recordNav(h, navLoc, Date.now(), mode));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [navKey, !!ws]);
  useEffect(() => {
    const take = () => endApplying();
    window.addEventListener("pointerdown", take, true);
    return () => window.removeEventListener("pointerdown", take, true);
  }, [endApplying]);
  const navGo = useCallback((i: number) => {
    const loc = histRef.current.entries[i];
    if (!loc || i === histRef.current.index) return;
    // Back to another tab of the workspace on screen is a change of tab: its
    // document is left first, and one that cannot be saved stays, with nothing
    // moved in the history either.
    if ((loc.idea || navLocRef.current?.idea || (loc.ws && loc.ws.id === navLocRef.current?.ws?.id)) && mainDocApi.current) {
      const from = navLocRef.current;
      if (!from) return;
      void mainDocApi.current.leave().then((ok) => { if (ok && navLocRef.current && whereKey(navLocRef.current) === whereKey(from)) navApply(i, loc); });
    } else navApply(i, loc);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const navApply = useCallback((i: number, loc: Loc) => {
    if (histRef.current.entries[i] !== loc) return;
    commitHist((h) => goToNav(h, i));
    endApplying();
    navApplyGen.current++; // any answer still out belongs to the entry being left
    setNavMenu(null);
    const key = locKey(loc);
    navApplying.current = {
      key,
      where: whereKey(loc),
      timer: window.setTimeout(() => {
        navApplying.current = null;
        const now = navLocRef.current;
        if (now) commitHist((h) => recordNav(h, now, Date.now(), "amend"));
      }, 1500),
    };
    const cur = selRef.current;
    const samePlace = loc.place ? cur?.repo === loc.place.repo && cur?.slug === loc.place.slug : !cur;
    // A new object for the SAME place would re-run every effect keyed on `sel`.
    if (loc.idea) {
      void showIdeaRef.current(loc.idea.id);
    } else if (loc.ws) {
      const w = loc.ws;
      const from = navLocRef.current?.ws;
      const samePanel = from?.id === w.id && from.tab === w.tab && from.terminal === w.terminal;
      void showWsRef.current(w.id, w.tab, {
        doc: w.doc, chat: w.chat ?? null, dock: samePanel ? "keep" : w.terminal ? "terminal" : "panel",
      }).then((ok) => {
        // A memory file's History, put back as the entry has it, once the
        // file is the one shown and while this apply is still the one running.
        if (!ok || w.tab !== "memory" || navApplying.current?.key !== key) return;
        if (w.hist) setMemAt((m) => ({ ws: w.id, commit: w.hist!.at ?? null, n: (m?.n ?? 0) + 1 }));
        else if (memHistOpenRef.current) { setMemAt(null); setMemShut((n) => n + 1); }
      });
    } else {
      if (!samePlace) setSel(loc.place ? { repo: loc.place.repo, slug: loc.place.slug } : null);
      if (!loc.place) { setWsOpen(null); setIdeaOpen(null); }
    }
    // Disk is in the entry or it is not: put back as it was, picked path and all.
    setDiskOpen(loc.disk?.scope ?? null);
    setDiskPath(loc.disk?.path ?? null);
    setNavPending(loc.place ? loc : null);
    setMenu(null);
    setCtx(null);
    setConfirmRm(null);
  }, [commitHist, endApplying]);
  /** The dock half of an entry being put back, applied once the selection it
   *  names has landed — the `pendingDoc` shape, for the same reason:
   *  `updatePanels` and `openDockFile` write for `selRef.current`, which is
   *  assigned during render, so calling them beside `setSel` would write the
   *  place being left. Each part is written only where it DIFFERS from what is
   *  showing, so nothing seeded is frozen into `place_panels`. */
  const memHistOpenRef = useRef(memHistOpen);
  memHistOpenRef.current = memHistOpen;
  const [navPending, setNavPending] = useState<Loc | null>(null);
  const [navShellGoto, setNavShellGoto] = useState<{ id: number; seq: number } | null>(null);
  const navShellSeq = useRef(0);
  /** Bumped by every apply and every history step — see `current` below. */
  const navApplyGen = useRef(0);
  const navPendingRef = useRef(navPending);
  navPendingRef.current = navPending;
  useEffect(() => {
    const loc = navPending;
    if (!loc?.place || !loc.dock) return;
    if (sel?.repo !== loc.place.repo || sel?.slug !== loc.place.slug) return;
    setNavPending(null);
    // This apply's ticket. The file check below is asynchronous, and by the
    // time it answers history may have moved on — to another place (⌘[ ⌘[
    // faster than a stat) or to another entry in this one. An answer for an
    // entry that is no longer the one being shown is dropped, or it opens one
    // place's file inside another and the observer records that as a visit.
    // Same race, same answer, as the `files_open` restore's `alive`.
    const gen = ++navApplyGen.current;
    const current = () => gen === navApplyGen.current
      && selRef.current?.repo === loc.place!.repo && selRef.current?.slug === loc.place!.slug;
    const d = loc.dock;
    let show = false; // the entry differs from the dock: open it, that is what Back is FOR
    if (d.tab !== eff.dock_tab) show = true;
    const want = d.file;
    if (want && (want.path !== dockFile || want.line !== dockAt?.line)) {
      show = true;
      if (want.path === dockFile) {
        openDockFile(want.path, { line: want.line, col: want.col });
      } else {
        // A file can be deleted, renamed or left behind by a branch switch
        // between the visit and the Back — the restore's check, the restore's
        // answer, plus a line saying why the viewer is empty.
        invoke<boolean>("file_readable", { path: want.path })
          .then((ok) => {
            if (!current()) return;
            if (ok) openDockFile(want.path, { line: want.line, col: want.col });
            else setNotice(`${want.path.slice(want.path.lastIndexOf("/") + 1)} no longer exists.`);
          })
          .catch(() => {});
      }
    } else if (!want && dockFile) {
      // Back to "nothing open". Not `openDockFile`: clearing is not a choice of
      // file, and the place's remembered file stays remembered.
      setDockFile(null);
      setDockAt(null);
    }
    // The document chosen on Docs, as the entry has it (none: nothing chosen).
    if (d.tab === "docs") {
      const k = placeKey(sel.repo, sel.slug);
      if ((docsPick[k] ?? undefined) !== d.doc) setDocsPick((p) => { const n = { ...p }; if (d.doc) n[k] = d.doc; else delete n[k]; return n; });
    }
    if (d.tab === "terminal" && d.shell != null && (d.tab !== eff.dock_tab || d.shell !== frontHere)) {
      show = true;
      // Written first, so a tab strip that MOUNTS for this (the dock was on
      // another tab) restores straight onto it; the token covers one that is
      // already on screen.
      setTermTab(sel.repo, sel.slug, d.shell);
      setNavShellGoto({ id: d.shell, seq: ++navShellSeq.current });
    }
    if (show && (d.tab !== eff.dock_tab || !eff.dock_open)) updatePanels({ dock_tab: d.tab, dock_open: true });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [navPending, sel]);
  const navStep = useCallback((dir: -1 | 1) => {
    const [i] = reachableNav(histRef.current, dir, navAlive);
    if (i !== undefined) navGo(i);
  }, [navAlive, navGo]);
  navStepRef.current = navStep;
  /** A document chosen in a place's Docs list: the entry on screen (that
   *  list) is amended to name it, so Back to the list shows it chosen. */
  const pickDoc = (repo: string, slug: string, path: string) => {
    setDocsPick((p) => ({ ...p, [placeKey(repo, slug)]: path }));
    const here = navLocRef.current;
    if (here?.place?.repo !== repo || here.place.slug !== slug || here.dock?.tab !== "docs" || here.disk) return;
    commitHist((h) => recordNav(h, { ...here, dock: { ...here.dock!, doc: path } }, Date.now(), "amend"));
  };
  // Mouse buttons 4 / 5 (back / forward), the same step. On release, like a
  // browser; unbound under a dialog like the chords.
  useEffect(() => {
    const onUp = (e: MouseEvent) => {
      if (e.button !== 3 && e.button !== 4) return;
      e.preventDefault();
      if (modalOpen()) return;
      navStepRef.current(e.button === 3 ? -1 : 1);
    };
    window.addEventListener("mouseup", onUp);
    return () => window.removeEventListener("mouseup", onUp);
  }, []);
  const navName = (repo: string, slug: string) => {
    const pl = ws?.projects.find((p) => p.root === repo)?.snapshot?.places.find((x) => x.slug === slug);
    return pl ? nameOf(pl) : slug;
  };
  const chatNavName = (id: string, conv: string) => wsChats.of(id)?.chats.find((c) => c.id === conv)?.title ?? null;
  const wsNavName = (id: string) => wsById(id)?.name ?? null;
  const navTitle = (dir: -1 | 1) => {
    const [i] = reachableNav(hist, dir, navAlive);
    if (i === undefined) return dir < 0 ? "Back" : "Forward";
    return `${dir < 0 ? "Back" : "Forward"} to ${labelNav(hist.entries[i], navName, wsNavName, chatNavName, (id) => ideaDocs.find((d) => d.id === id)?.title ?? null)} (${dir < 0 ? "⌘[" : "⌘]"})`;
  };
  // Right-click on ‹ / ›: up to NAV_MENU_MAX entries that way, nearest first.
  // Disabled buttons fire no contextmenu in WebKit, and an empty list is not
  // offered either.
  const [navMenu, setNavMenu] = useState<{ dir: -1 | 1; x: number; y: number } | null>(null);
  const openNavMenu = useCallback((dir: -1 | 1, x: number, y: number) => {
    if (reachableNav(histRef.current, dir, navAlive).length) setNavMenu({ dir, x, y });
  }, [navAlive]);
  const navButtons = (
    <NavButtons
      canBack={canStepNav(hist, -1, navAlive)}
      canForward={canStepNav(hist, 1, navAlive)}
      backTitle={navTitle(-1)}
      forwardTitle={navTitle(1)}
      onStep={navStep}
      onList={openNavMenu}
    />
  );

  /** ⌘K: workspace documents, chats and actions for the selected place. */
  const switchMore = (): SwitchMore[] => {
    const more = (frameOn ? wsList?.workspaces ?? [] : []).flatMap<SwitchMore>((w) => [
      ...docChips({ ideas: ideasOn, chats: wsChatsOn }).map((t) => ({ key: `${w.id}|${t}`, name: WS_TAB_LABEL[t], where: w.name, what: "document", dot: <span className="status-dot" />, go: () => void showWs(w.id, t) })),
      ...(wsChatsOn ? wsChats.rows(w.id) : []).map((x: ChatRow) => ({ key: x.chat.id, name: x.chat.title, where: w.name, what: "chat", dot: <ChatDot state={x.state} />, go: () => openChat(w.id, x.chat.id) })),
    ]);
    if (ideasOn && remoteHost() === null) more.push(...ideaDocs.map((d) => ({ key: `idea|${d.id}`, name: d.title || "Untitled", where: "Ideas", what: d.kind, dot: <Icons.WorkspaceIdeas size={13} />, go: () => void showIdea(d.id) })));
    if (!sel || !selected) return more;
    const { repo, slug } = sel;
    const add = (key: string, name: string, go: () => void) => more.push({
      key: `place-action|${key}`, name, where: nameOf(selected), what: "place action", dot: <span className="status-dot" />, go,
    });
    add("rename", "Rename place…", () => renamePlace(repo, slug));
    add("copy-path", "Copy path", () => copyText(selected.path));
    if (selected.tmux_session.up) add("status", "Status check…", () => openStatus(repo, slug));
    if (!selected.is_main) add("remove", "Remove worktree…", () => openRemove(repo, slug));
    if (liveHere.length === 1) add("switch-agent", "Switch agent…", () => openSwitch(liveHere[0]));
    if (groupChatOn && shareStart(repo, slug)) add("share", "Share this session…", () => openShareDialog(repo, slug));
    if (selected.declared?.title) add("clear-name", "Clear place name", () => setTitle(repo, slug, ""));
    return more;
  };
  /** What a chat row's right-click menu acts with: the header's handlers, for a
   *  chat that may not be on screen. */
  const chatActsHost = (id: string): ChatActsHost => ({
    ws: id, live: wsChats, ready: () => docSaved(id), onError: fail,
    // A close's changes are shown where its workspace is shown, as the header does.
    landed: (commit) => { if (wsShown?.id === id && !mainDocApi.current?.editing()) void showChange(id, commit); },
    gone: (conv) => { if (wsShown?.id === id && wsChat[id] === conv) void showWs(id, wsTabNow, { chat: null }); },
  });
  /** The chat in the middle of the workspace view, or the start of one. */
  const wsConv = wsShown ? wsChat[wsShown.id] ?? null : null;
  /** Start renaming lane `slug`'s nav row, or its header when the nav does not
   *  draw it (filtered out, folded away, or the nav hidden). */
  const renamePlace = (repo: string, slug: string, ghost = false) => {
    const q = `[data-project-root="${CSS.escape(repo)}"] li.row${ghost ? ".ghost[data-ghost" : ":not(.ghost)[data-slug"}="${CSS.escape(slug)}"]`;
    if (document.querySelector(q)) setNavNaming({ kind: "place", repo, slug, ghost });
    else if (sel?.repo === repo && sel.slug === slug) setRenaming(true);
  };
  renameKey.current = () => {
    if (navNaming || renaming || wsNaming) return true; // already editing: F2 is spent
    if (selected && sel) { renamePlace(sel.repo, sel.slug); return true; }
    if (wsShown && wsConv) {
      if (!document.querySelector(`[data-testid=ws-chat-row][data-chat="${CSS.escape(wsConv)}"]`)) return false;
      setNavNaming({ kind: "chat", ws: wsShown.id, conv: wsConv });
      return true;
    }
    if (wsShown && wsShown.id !== EVERYTHING_ELSE_ID) { setWsNaming(wsShown.id); return true; }
    return false;
  };
  /** A lane's inline field, in its row (`ghost` says which row). */
  const laneField = (repo: string, p: Place, ghost: boolean) =>
    navNaming?.kind === "place" && navNaming.repo === repo && navNaming.slug === p.slug && navNaming.ghost === ghost ? (
      <RowNameField
        key={repo + "|" + p.slug}
        initial={nameOf(p)}
        label={`Name for ${p.slug}`}
        placeholder={p.slug}
        testid="row-name-input"
        onSave={(typed) => {
          setNavNaming(null);
          const c = laneChange(typed, p.declared?.title, p.slug);
          if (c.kind === "set") setTitle(repo, p.slug, c.title);
        }}
        onCancel={() => setNavNaming(null)}
      />
    ) : null;
  const wsMiddle = !wsShown || !wsChatsOn ? null
    : wsStart?.ws === wsShown.id
      ? (wsStart.why === null ? <StartingChat name={wsShown.name} />
        : <RefusedStart why={wsStart.why} busy={wsChats.starting !== null} again={() => { const tidy = wsStart.tidy; setWsStart(null); void startChat(wsShown.id, tidy); }} away={() => setWsStart(null)} />)
    : wsConv && wsChats.of(wsShown.id)
      ? (
        <WorkspaceChatColumn ws={{ id: wsShown.id, name: wsShown.name }} info={wsChats.of(wsShown.id)!} rows={wsChats.rows(wsShown.id)} conv={wsConv} live={wsChats} ago={ago}
          terminalCmd={settings.terminal_cmd} uiRem={settings.ui_rem} gen={engineGen}
          open={(conv) => openChat(wsShown.id, conv)}
          away={() => void showWs(wsShown.id, wsTabNow, { chat: null })}
          // Its diff beside it, unless the person is editing there: then the chip's
          // dot says it.
          landed={(commit) => { if (!mainDocApi.current?.editing()) void showChange(wsShown.id, commit); }}
          showChange={(commit) => void showChange(wsShown.id, commit)}
          openMemory={(path) => openMemory(wsShown.id, path)} nameOf={(p) => nameAt(memView, p)} ready={() => docSaved(wsShown.id)}
          memoryTick={wsMem.tick(wsShown.id)}
          memoryChanged={() => void wsMem.refresh(wsShown.id)}
          openTerminalApp={(session) => { invoke("open_terminal", { cmd: settings.terminal_cmd, session }).catch((e) => fail(e)); }}
          mcp={(() => { const words = mcpWords(mcpStatus?.state); return words ? { words, setUp: () => openSettings({ cat: "claude", focus: "mcp-server" }) } : null; })()}
          onError={fail} />
      ) : null;
  /** What the workspace view's tabs do with its plan and ideas. */
  const wsHere = wsShown?.id ?? "";
  const wsParts: WsParts = {
    ov: ovHere,
    error: wsOv?.id === wsOpen ? wsOv.error : null,
    freePlans: ideaDocs.filter((d) => d.kind === "plan" && !(wsList?.workspaces ?? []).some((w) => w.plan === d.id)),
    linkable: ideaDocs.filter((d) => d.kind === "idea" && !(wsShown?.ideas ?? []).includes(d.id)),
    openDoc: (id) => openDocHere(id),
    openAlone: ideasOn && remoteHost() === null ? (id) => void showIdea(id) : undefined,
    setPlan: (plan) => void wsCall(setPlanCall(wsHere, plan)),
    makePlan: ovHere?.ideas.some((i) => i.live) ? () => void makePlanHere(wsHere) : null,
    linkIdea: (id) => void wsCall(linkIdeaCall(wsHere, id)),
    newIdea: () => void newIdeaHere(wsHere),
    unlinkIdea: (id) => void wsCall(unlinkIdeaCall(wsHere, id)),
    arm: (e, d) => arm(e, { kind: d.kind, id: d.id, title: d.title }),
    snap: ws,
    activity,
    gone: gonePlaces,
    workHot: drag?.target?.kind === "work" ? drag.target.item.line : null,
    bringProject: (name) => { const p = ovHere?.projects?.find((x) => x.name === name); if (p && ovHere?.plan?.live) bringProject(ovHere.plan.live, wsHere, p); },
    review: setWorkReview,
    linkPlace: setWorkPick,
    showPlace: (repo, slug) => { fromWs(repo, slug, wsHere || null); selectSlug(repo, slug); },
  };
  /** The crumb: the workspace, where you were in it. */
  const backToWs = (id: string) => {
    const was = wsWas.current[id];
    void showWs(id, was?.tab ?? "overview", { doc: was?.doc, chat: was?.chat ?? null });
  };
  /** A place's workspace in the dock. */
  const dockWorkspace = () => {
    if (!placeWs) return <PickPlaceWs rows={placeWsAll} pick={(id) => { if (sel) fromWs(sel.repo, sel.slug, id); }} />;
    const id = placeWs.id;
    const tabs = docChips({ ideas: ideasOn, chats: wsChatsOn });
    const tab = tabs.includes(dockDoc) ? dockDoc : tabs[0];
    const ideas = (wsOv?.id === id ? wsOv.ov?.ideas.flatMap((i) => (i.live ? [{ id: i.live, title: i.title ?? "" }] : [])) : undefined)
      ?? (placeWs.ideas ?? []).map((i) => ({ id: i, title: ideaDocs.find((d) => d.id === i)?.title ?? "" }));
    const idea = tabDoc(id, "ideas")?.name ?? null;
    const trail = wsTrail[id] ?? trailStart(), prev = trailStep(trail, -1);
    const toFile = (path: string) => setWsTrail((t) => ({ ...t, [id]: trailTo(t[id] ?? trailTo(trailStart(), "MEMORY.md"), path) }));
    return (
      <WorkspaceDock ws={{ id, name: placeWs.name }} tabs={tabs} tab={tab} setTab={setDockDoc} plan={tabDoc(id, "plan")} ideas={ideas} idea={idea}
        setIdea={(i) => setWsPick((p) => ({ ...p, [id]: i }))} ideaTarget={(i) => ({ source: ideaSource, name: i })}
        memory={{ view: wsMem.of(id), error: wsMem.error(id), path: memPath(id), open: toFile, back: prev ? () => setWsTrail((t) => ({ ...t, [id]: prev })) : null, tick: wsMem.tick(id), retry: () => void wsMem.refresh(id),
          linkNote: (from, href) => memNote(wsMem.of(id), from, href) }}
        ago={ago}
        follow={(to) => {
          if (to.source !== ideaSource) { setDockDoc("memory"); toFile(to.name); return; }
          if (!ideasOn) { setNotice("That is an idea, and Ideas is off (Settings → General → Beta features)."); return; }
          if (to.name === tabDoc(id, "plan")?.name) setDockDoc("plan"); else { setDockDoc("ideas"); setWsPick((p) => ({ ...p, [id]: to.name })); }
        }}
        edit={(t, name) => void showWs(id, t, { doc: t === "plan" ? undefined : name ?? undefined, startIn: "edit", chat: null })}
        float={ideasOn ? (to) => void (async () => {
          const title = to.source === ideaSource ? ideaDocs.find((d) => d.id === to.name)?.title || "It" : nameAt(wsMem.of(id), to.name);
          // What is open here of it is saved, before and after.
          const here = () => sameDoc(mainDocRef.current, to);
          const unsaved = () => setNotice(`“${title}” is open in its workspace with text that is not saved.`);
          if (here() && mainDocApi.current && !(await mainDocApi.current.leave())) { unsaved(); return; }
          const why = await floatDoc(to, placeWs);
          if (why !== null) { setNotice(`${why} “${title}” is still here.`); return; }
          if (here() && !(await leaveMainDoc())) { unsaved(); return; }
          setFloated({ ...to, title });
        })() : null}
        reveal={(path) => { revealOnHost(path).catch((e) => fail(e)); }} />
    );
  };

  // ── nav resizer (drag the nav's INNER edge — the one facing the terminal) ──
  // Both resizers clamp against the LIVE viewport, so a drag can never push the
  // center pane under its floor. `window.innerWidth` is read inside the move
  // handler rather than closed over — the window can be resized mid-drag.
  //
  // Mirrored, that edge is the nav's LEFT one, so the pointer travels the other
  // way to make the panel wider. The handle's own position is CSS
  // (`.nav-resizer`); only the sign of the delta lives here, and the two must
  // agree or the panel shrinks when you pull it open.
  const onResize = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = settings.nav_width;
    const move = (ev: MouseEvent) =>
      updateSettings({
        // The dock is only reserved against while the sidebar is a COLUMN. As an
        // overlay it covers the terminal rather than sharing the row with it, so
        // reserving would cap the drag against width nothing is competing for.
        nav_width: clampNav(startW + (mirrored ? startX - ev.clientX : ev.clientX - startX), settings.nav_pinned && dockShown ? eff.dock_width : 0, window.innerWidth, railsWidth(settings)),
      });
    const up = () => { window.removeEventListener("mousemove", move); window.removeEventListener("mouseup", up); };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  // ── dock resizer (drag the dock's inner edge — moving AWAY from its window
  //    edge GROWS it). On the right (the default) that is the dock's left edge
  //    and leftward; with `dock_side: "left"` the dock is the left-hand panel
  //    beside the agent, so it is the right edge and rightward. Keyed on the
  //    DOCK's side, not on `mirrored`: the two are independent since rev 4.
  //    Same pairing as the nav above: sign here, handle in CSS. ──
  const onDockResize = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = eff.dock_width;
    const move = (ev: MouseEvent) =>
      updatePanels({
        dock_width: clampDock(startW + (dockLeft ? ev.clientX - startX : startX - ev.clientX), fit.navShown ? fit.navW : 0, window.innerWidth, railsWidth(settings)),
      });
    const up = () => { window.removeEventListener("mousemove", move); window.removeEventListener("mouseup", up); };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  // ── drag to arrange (arrange.ts) ──
  // A grip in a section header: drag it over the zones and drop, or press it
  // (click / Enter) for a Move… menu of the same destinations — the keyboard
  // path. Either way ONE settings write, an Undo banner, and an aria-live line.
  // The grip takes pointer capture on press, so a drag that crosses an xterm
  // or the nav overlay stays the grip's; App hit-tests the zones itself.
  const [arrange, setArrange] = useState<{ grip: Grip; geo: Geometry; hover: string | null } | null>(null);
  const arrangeRef = useRef(arrange);
  arrangeRef.current = arrange;
  const [moveMenu, setMoveMenu] = useState<{ grip: Grip; x: number; y: number; el: HTMLElement } | null>(null);
  // The aria-live line. Keyed on a counter so the same words twice (Undo,
  // then Undo again) are announced twice — a live region only speaks on change.
  const [arranged, setArranged] = useState({ text: "", n: 0 });
  const announce = (text: string) => setArranged((a) => ({ text, n: a.n + 1 }));
  // `started`: the threshold was crossed and the overlay asked for, but React
  // has not rendered it yet (`arrangeRef` is still null) — moves in that gap
  // must not re-measure and re-start.
  const dragFrom = useRef<{ x: number; y: number; id: number; started: boolean } | null>(null);
  // Set when a release ENDS a drag, so the click the browser derives from that
  // same release does not also open the menu. Cleared on the next task too:
  // a drop that unmounts its own grip (the Terminal's, moved into the tabs)
  // gets no click at all, and a flag left standing would eat the next one.
  const suppressGripClick = useRef(false);
  const suppressNextGripClick = () => {
    suppressGripClick.current = true;
    window.setTimeout(() => { suppressGripClick.current = false; }, 0);
  };
  const measureGeo = (): Geometry | null => {
    const r = (q: string) => {
      const b = document.querySelector(q)?.getBoundingClientRect();
      return b ? { left: b.left, top: b.top, right: b.right, bottom: b.bottom } : null;
    };
    const app = r(".app"), space = r(".space-body");
    return app && space ? { app, space, dock: r(".dock") } : null;
  };
  /** One write, one announcement, and the way back. Returns the undo (null
   *  when nothing changed). `banner: false` is for Settings → Reset, whose
   *  Undo is drawn beside the button: the float-stack is under the sheet's
   *  scrim, and its 8s clock would run out unseen. */
  const commitLayout = (patch: LayoutPatch, done: string, { banner = true } = {}): (() => void) | null => {
    const prev = undoOf(patch, settings);
    if (Object.keys(patch).every((k) => patch[k as keyof LayoutPatch] === prev[k as keyof LayoutPatch])) return null;
    // The Terminal below the panel is a preference; whether it is ON SCREEN
    // also needs the column open, a live session and the height. Saying it
    // "moved" when none of that holds would be a lie the screen contradicts.
    let said = done;
    if (patch.dock_lower === "terminal") {
      const why = !dockShown ? "when you open the reference panels (⌘J)"
        : !selected?.tmux_session.up ? "while this place's session is running"
        : !lowerFits(spaceH) ? "once the window is tall enough"
        : null;
      if (why) said = `Terminal set to sit below the reference panel — it shows there ${why}`;
    }
    updateSettings(patch);
    announce(said);
    const run = () => { updateSettings(prev); setUndo(null); announce("Layout restored"); };
    if (banner) setUndo({ text: said, run });
    return run;
  };
  const endArrange = () => {
    dragFrom.current = null;
    setArrange(null);
    document.body.classList.remove("dragging");
  };
  // Esc cancels a drag in flight. The release that follows still produces a
  // click on the captured grip; it must not open the menu.
  // The button is usually still held then, so the suppression waits for the
  // release (`dragCancelled`) rather than starting now.
  const dragCancelled = useRef(false);
  useEscape(() => { dragCancelled.current = true; endArrange(); }, !!arrange);
  const gripProps = (g: Grip) => ({
    className: "grip",
    "data-grip": g,
    title: `Move ${GRIP_LABEL[g]} — drag, or click for a menu`,
    // No `aria-haspopup="menu"`: the Move… list is a group of buttons (Tab
    // walks it), not an ARIA menu with arrow keys, and it must not say it is.
    "aria-label": `Move ${GRIP_LABEL[g]}…`,
    onPointerDown: (e: React.PointerEvent<HTMLButtonElement>) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      dragCancelled.current = false;
      e.currentTarget.setPointerCapture?.(e.pointerId);
      dragFrom.current = { x: e.clientX, y: e.clientY, id: e.pointerId, started: false };
    },
    onPointerMove: (e: React.PointerEvent<HTMLButtonElement>) => {
      const f = dragFrom.current;
      if (!f || f.id !== e.pointerId) return;
      const a = arrangeRef.current;
      if (!a) {
        if (f.started || Math.hypot(e.clientX - f.x, e.clientY - f.y) < 5) return;
        const geo = measureGeo();
        if (!geo) return;
        f.started = true;
        document.body.classList.add("dragging");
        setArrange({ grip: g, geo, hover: destAt(g, geo, e.clientX, e.clientY)?.id ?? null });
        return;
      }
      const hover = destAt(a.grip, a.geo, e.clientX, e.clientY)?.id ?? null;
      if (hover !== a.hover) setArrange({ ...a, hover });
    },
    onPointerUp: () => {
      const a = arrangeRef.current;
      dragFrom.current = null;
      if (dragCancelled.current) { dragCancelled.current = false; suppressNextGripClick(); return; }
      if (!a) return; // a press without a drag: the click opens the menu
      suppressNextGripClick();
      endArrange();
      const d = destinations(a.grip).find((x) => x.id === a.hover);
      if (d && !isCurrent(d, settings)) commitLayout(d.patch, d.done);
    },
    onPointerCancel: () => endArrange(),
    onClick: (e: React.MouseEvent<HTMLButtonElement>) => {
      if (suppressGripClick.current) { suppressGripClick.current = false; return; }
      const r = e.currentTarget.getBoundingClientRect();
      setMoveMenu({ grip: g, x: r.left, y: r.bottom + 4, el: e.currentTarget });
    },
  });
  const closeMoveMenu = () => {
    const el = moveMenu?.el;
    setMoveMenu(null);
    // Back to the grip, as a menu opened from a button does — not into the
    // terminal, which would take the next keystroke as input. A move can
    // unmount the grip it came from (the Terminal's, into the tabs): then the
    // reference panels' grip, which carries the Terminal's places from there.
    const back = el?.isConnected ? el : document.querySelector<HTMLElement>('[data-grip="reference"]');
    // After the commit's render, or the reference grip may not exist yet.
    window.setTimeout(() => (back?.isConnected ? back : document.querySelector<HTMLElement>('[data-grip="reference"]'))?.focus({ preventScroll: true }), 0);
  };
  const resetLayout = () => commitLayout(resetPatch(DEFAULTS), "Layout reset to Classic", { banner: false });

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

  // ── row ──
  // A function that draws a row, NOT a component: as one defined inside App() it
  // was a new type every render, so each render replaced every row's element, and
  // one that landed between a press and its click lost the click. It must hold no
  // state of its own; the moment it needs some, hoist it to module scope with props.
  // No age override any more: every list this row appears in sorts by
  // `activityAt`, so the row can just print it.
  /** A tree row's lane pieces (lane-children §5.1-§5.3): its indent, the
   *  rails of the levels above it, its caret, the level number past the depth
   *  stop, and the pill a folded row shows. Shared by real rows and ghosts. */
  const laneBits = (repo: string, it: LaneItem<Place> | undefined) => {
    if (!it) return null;
    const { lvl, step, label } = indentOf(it.depth, navWidth);
    const style = { "--lvl": lvl, "--lstep": `${step}px` } as CSSProperties;
    const caret = it.kids ? (
      <button
        className="lane-caret"
        data-testid={`lane-caret|${it.slug}`}
        data-track="nav.row.lanes"
        aria-expanded={!it.collapsed}
        disabled={laneFiltering}
        title={laneFiltering ? "the filter shows every lane" : it.collapsed ? "show its lanes" : "fold its lanes"}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => { e.stopPropagation(); toggleLane(repo, it.slug); }}
      >{it.collapsed ? <Icons.ChevronRight size={11} /> : <Icons.ChevronDown size={11} />}</button>
    ) : null;
    const rails = lvl > 0 ? <span className="lane-rails" aria-hidden /> : null;
    const level = label !== null ? <span className="lane-lvl" title={`level ${label}`}>{label}</span> : null;
    let pill: React.ReactNode = null;
    if (it.collapsed && it.hidden.length) {
      // The roll-up (§5.5): waiting first, then busy, then a just-finished
      // lane. It reads activity and writes nothing: folding, unfolding or
      // selecting this row marks no hidden lane read.
      const roll = rollupOf(it.hidden, activityOf, (h) => doneOf(h) === 1);
      const waiting = it.hidden.filter((h) => activityOf(h) === "waiting").length;
      const busy = it.hidden.filter((h) => activityOf(h) === "busy").length;
      const parts = [waiting && `${waiting} needs input`, busy && `${busy} working`, roll === "done" && "one just finished"].filter(Boolean);
      const n = it.hidden.length;
      pill = (
        <span className="lane-pill" data-testid={`lane-pill|${it.slug}`} data-rollup={roll || undefined}
          title={`${n} lane${n === 1 ? "" : "s"}${parts.length ? ": " + parts.join(", ") : ""}`}>
          {roll && <span className={"lane-pill-dot " + roll} />}{n}
        </span>
      );
    }
    return { style, caret, rails, level, pill };
  };

  /** A starter drawn in a tier it is not in (§5.4), or hidden by the filter
   *  and shown as context (§5.6). Not counted, not dragged, not a drop slot
   *  (no `data-slug`); a click selects the real place. */
  const ghostRow = (repo: string, it: LaneItem<Place>, here: Tier) => {
    const p = it.place;
    const b = laneBits(repo, it)!;
    const other = it.tier && it.tier !== here ? it.tier : null;
    return (
      <li
        className="row ghost"
        data-ghost={p.slug}
        style={b.style}
        onClick={(e) => { fromRow(e.currentTarget, repo, p.slug); selectPlace(repo, p); hideNav(); }}
        onDoubleClick={() => { enterPlace(repo, p); hideNav(); }}
        onContextMenu={(e) => placeCtx(e, repo, p)}
        title={other ? `${nameOf(p)} is in ${GROUP_LABEL[other] ?? other}; its lanes here are not` : `${nameOf(p)}: shown for the lanes under it`}
        data-track="nav.row.ghost"
      >
        {b.rails}{b.caret}
        <span className="status-dot" />
        <span className="row-id">
          {laneField(repo, p, true) ?? <span className="row-name">{b.level}{nameOf(p)}</span>}
        </span>
        <span className="glyphs">{b.pill}{other && <span className="lane-tier">{GROUP_LABEL[other] ?? other}</span>}</span>
      </li>
    );
  };

  const placeRow = (repo: string, p: Place, lane?: LaneItem<Place>) => {
    const lb = laneBits(repo, lane);
    const divergent = !p.is_main && !p.detached && p.branch && p.branch !== p.slug;
    const compact = settings.quiet_chrome && navNarrow;
    const branch = divergent ? <span className="row-branch">↗ {p.branch}</span> : null;
    const marks = glyphs(p, health[repo]?.slugs.has(p.slug));
    const draft = draftPaths.get(p.path);
    const hasDetails = !!branch || marks.length > 0 || !!draft || hasUnreported(p.unreported_finish);
    const agent = liveAgent(p);
    const agentMark = <AgentMark agent={agent} model={agent ? p.agent_sessions?.[agent]?.model : null} />;
    const facts = <>
      {marks.map((g, i) => <span key={i} className={"g " + g.cls} title={g.title}>{g.text}</span>)}
      {/* A draft is its own signal, outside the glyph limit. */}
      {draft && <span className="g g-draft" title={draftTitle(draft)}>✎</span>}
      {/* The engine's word that this lane finished and its orchestrator was not told. */}
      {hasUnreported(p.unreported_finish) && (
        <span className="g g-unrep" data-testid={`unreported|${p.slug}`} role="img" aria-label={unreportedTitle(p.unreported_finish, ago(p.unreported_finish.finished))} title={unreportedTitle(p.unreported_finish, ago(p.unreported_finish.finished))}>
          <span className="g-unrep-dot" aria-hidden />
          <span className="g-unrep-text">unreported</span>
        </span>
      )}
    </>;
    const slot = (
      <span className="row-slot">
        <span className="row-age">{ago(activityAt(p))}</span>
        <button
          className="row-enter"
          title="Enter — open the session"
          data-track="nav.row.enter"
          onClick={(e) => { e.stopPropagation(); fromRow(e.currentTarget, repo, p.slug); enterPlace(repo, p); hideNav(); }}
        >
          <Icons.ChevronRight size={12} />
        </button>
      </span>
    );
    // The main worktree is not in any tier group and cannot leave one, so it is
    // the one row that never arms a drag.
    const draggable = !p.is_main;
    const isSource = drag?.item.kind === "place" && drag.item.slug === p.slug && drag.item.repo === repo;
    // Aging, off the same clock the row already prints (`activityAt`) — so the
    // dim and the "23d" beside it are the same statement, and rows refresh it
    // on every poll for free. `(main)` never dims: it is the anchor of the
    // project, not a cleanup candidate, and an untouched main is normal.
    const stale = !p.is_main && Date.now() / 1000 - activityAt(p) > STALE_DAYS * 86400;
    return (
      <li
        className={
          "row" +
          (sel?.repo === repo && sel?.slug === p.slug ? " sel" : "") +
          (isSource ? " drag-src" : "") +
          (flash?.repo === repo && flash.slug === p.slug ? " flash" : "") +
          (draggable ? " draggable" : "") +
          (stale ? " stale" : "") +
          (compact ? " row-compact" : "")
        }
        data-slug={p.slug}
        tabIndex={0}
        style={lb?.style}
        // Click SELECTS; opening is always an explicit gesture (double-click, the
        // ▸ button below, the topbar/empty-state Enter, or the ctx menu). The
        // first click of a double-click selects and the second enters — enterPlace
        // selects as well, so the pair lands on the same place either way.
        onClick={(e) => { fromRow(e.currentTarget, repo, p.slug); selectPlace(repo, p); hideNav(); }}
        onDoubleClick={() => { enterPlace(repo, p); hideNav(); }}
        onContextMenu={(e) => placeCtx(e, repo, p)}
        onKeyDown={(e) => {
          if (e.target !== e.currentTarget) return;
          if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) placeCtx(e, repo, p);
          if (e.key === "Enter") {
            e.preventDefault();
            fromRow(e.currentTarget, repo, p.slug);
            enterPlace(repo, p);
            hideNav();
          }
          if (e.key === " ") {
            e.preventDefault();
            fromRow(e.currentTarget, repo, p.slug);
            selectPlace(repo, p);
          }
        }}
        onPointerDown={draggable ? (e) => arm(e, { kind: "place", repo, slug: p.slug }) : undefined}
        title={p.declared?.title ? `${p.declared.title} — ${p.slug}` : p.slug}
        // usage: this row's TITLE is the place's name. Every control whose
        // label carries user text gets an explicit key instead — see usage.ts.
        data-track="nav.row"
      >
        {lb?.rails}{lb?.caret}
        <span className={"status-dot" + dotClass(p)} style={dotStyle(p)} title={dotTitle(p)} />
        <span className="row-id">
          {laneField(repo, p, false) ?? (
            <span className="row-name">
              {lb?.level}
              {p.is_main ? "◆ " : ""}
              {p.declared?.pinned && (!p.is_main || settings.quiet_chrome) ? "★ " : ""}
              {nameOf(p)}
            </span>
          )}
          {compact ? <span className="glyphs">{lb?.pill}{agentMark}{!hasDetails && slot}</span> : branch}
        </span>
        {compact
          ? hasDetails && <span className="row-details">
            {branch}<span className="glyphs">{facts}{slot}</span>
          </span>
          : <span className="glyphs">{lb?.pill}{facts}{agentMark}{slot}</span>}
      </li>
    );
  };

  const GroupHeader = ({ gkey, label, count, open, onToggle }: { gkey: string; label: string; count: number; open: boolean; onToggle: () => void }) => (
    <div className="group-h" key={gkey} data-track="nav.group" onClick={onToggle}>
      <span className="caret">{open ? <Icons.ChevronDown size={11} /> : <Icons.ChevronRight size={11} />}</span>
      {label}
      <span className="count">{count}</span>
    </div>
  );

  /** `inWs`: drawn UNDER a named workspace. The same node and the same place
   *  rows as All projects; only its collapse is its own, its drag carries the
   *  workspace, and its ✕ takes it out of the workspace instead of
   *  unregistering it. */
  //
  // A render FUNCTION, called as `ProjectNode({ pv })`, never `<ProjectNode/>`:
  // it holds no hooks, and as a component defined in here it had a new
  // identity every render, so React remounted the whole subtree on every
  // poll tick. The module-level components inside it (the guest rows' *Ask*
  // form, the banners) lost their state with it: the guest's half-typed ask
  // closed under them in the 2026-11-14 rehearsal (guest-ask-browser.mjs).
  // Where a guest host's rows go: under a local project of the same NAME.
  const localNames = (ws?.projects ?? []).map((pv) => basename(pv.root));
  const ProjectNode = ({ pv, inWs }: { pv: ProjectView; inWs?: string }) => {
    // `inNamed`: the id of a NAMED workspace it is under; Everything Else folds
    // like one (its own key) but is not one to take it out of.
    const inNamed = inWs && inWs !== EVERYTHING_ELSE_ID ? inWs : undefined;
    const open = inWs ? !settings.ws_collapsed?.[wsProjectKey(inWs, pv.root)] : !collapsed[pv.root];
    const toggle = () => (inWs ? toggleWs(wsProjectKey(inWs, pv.root)) : toggleProject(pv.root));
    const sug = suggest[pv.root];
    const initNotice = pv.ok && sug?.qualifies && !sug.exists && settings.init_dismissed?.[pv.root] !== sug.hash ? (
      <InitBanner suggestion={sug} onOpen={() => setProjSheet(pv.root)} onDismiss={() => dismissInit(pv.root, sug.hash)} />
    ) : null;
    const strayCount = pv.ok ? pv.snapshot?.strays?.length ?? 0 : 0;
    const strayNotice = strayCount > 0 ? <StrayBanner count={strayCount} onOpen={() => setProjSheet(pv.root)} /> : null;
    const places = (pv.snapshot?.places ?? []).filter(visiblePlace);
    const main = places.find((p) => p.is_main) ?? null;
    // In-flight creates for this project. Checked against the UNFILTERED
    // snapshot: `new` on a branch that already has a worktree reuses that one,
    // and a ghost beside the row it is about to become reads as a duplicate.
    // The nav filter is deliberately not applied — this row is the answer to a
    // click the user just made, so it shows even if the text filter excludes it.
    const ghosts = pendingNew.filter(
      (g) => g.repo === pv.root && !(pv.snapshot?.places ?? []).some((p) => p.slug === g.label),
    );
    // Rollup (`rollupOf`): a waiting child first, then a working one, else a
    // JUST-finished one (t1 only). Restricting the ember to the freshest
    // tier is deliberate: t2/t3 would leave a permanent badge on every project
    // anyone touched today, which is decoration, not signal.
    const rollup = rollupOf(places, activityOf, (p) => doneOf(p) === 1);
    // The folder's own tooltip splits the done case: an unread child is the
    // reason to open a collapsed project, and "just finished" would be a lie
    // about a finish that has been sitting there since this morning.
    const rollupUnread = rollup === "done" && places.some((p) => unreadOf(p));
    const buckets: Record<string, Place[]> = {};
    for (const p of places) { if (p.is_main) continue; (buckets[bucketOf(p)] ??= []).push(p); }
    for (const k of Object.keys(buckets)) buckets[k] = sortPlaces(pv.root, buckets[k]);
    const hiddenTiers = new Set(settings.hidden_tiers);
    const dormant = DORMANT_TIERS.flatMap((t) => buckets[t] ?? []);
    // Tiers this project must SHOW while a drag is in flight, so an empty
    // group is still somewhere a row can be dropped.
    const dragTiers = new Set(dragTiersFor(pv.root));
    const liveShown = LIVE_TIERS.filter(
      (g) => (buckets[g]?.length || dragTiers.has(g)) && !hiddenTiers.has(g),
    );
    const dormantShown = DORMANT_TIERS.filter((t) => buckets[t]?.length || dragTiers.has(t));
    /** One tier group's rows plus the gap, in render order: a tree by
     *  `lineage.parent`, with ghosts of starters that are not rows here
     *  (`laneItems`, lane-children §5). */
    const rowsWithGap = (g: Tier) => (
      <ul className="places">
        {laneItems(pv.root, g).map((it) => (
          <Fragment key={it.slug}>
            {gapAt(pv.root, g, it.slug) && <li className="drop-gap" />}
            {it.kind === "ghost" ? ghostRow(pv.root, it, g) : placeRow(pv.root, it.place, it)}
          </Fragment>
        ))}
        {gapAt(pv.root, g, null) && <li className="drop-gap" />}
      </ul>
    );

    return (
      <div className="project" data-project-root={pv.root} data-drop="project" data-ws-row={inWs ? pv.root : undefined}>
        <div
          className={"project-h" + (pv.ok ? " project-ready" : "")}
          // usage: the header's own label is the repo path; the buttons inside
          // it carry their own keys, which `closest` finds first.
          data-track="nav.project"
          onContextMenu={(e) => projectCtx(e, pv.root, inWs)}
          onPointerDown={(e) => arm(e, inNamed ? { kind: "project", root: pv.root, ws: inWs } : { kind: "project", root: pv.root })}
        >
          <div className="project-summary">
            <span className="caret" onClick={toggle}>{open ? <Icons.ChevronDown size={11} /> : <Icons.ChevronRight size={11} />}</span>
            {pv.ok
              ? <span className={"picon" + (rollup ? " " + rollup : "")} title={rollup === "busy" ? "a session is working" : rollup === "waiting" ? "a session needs input" : rollup === "done" ? (rollupUnread ? "a session finished — not seen yet" : "a session just finished") : undefined}><FolderIcon /></span>
              : <span className="rollup broken" title="repo gone">⊘</span>}
            <span className="pname" title={pv.root} onClick={toggle}>{basename(pv.root)}</span>
            {pv.ok ? <span className="pcount">{places.length}</span> : <span className="pgone">repo gone</span>}
            {pv.ok && disk.usage[pv.root] && (() => {
              const own = disk.usage[pv.root].places.reduce((a, x) => a + ownTotal(x.own), 0);
              return own >= 1e8 ? <span className="nav-disk" title="what this project's places hold on disk (Disk view)">{gb(own)}</span> : null;
            })()}
            {/* An unreadable .worktrees.toml is a PROJECT-level fact — no row can
                carry it, and the row glyphs are deliberately frozen at their last
                measurement while doctor can't run. Without this the nav's only
                honest state for "the config broke" would be silence. */}
            {pv.ok && health[pv.root]?.error ? (
              <button
                className="mini pbroken"
                data-track="nav.project.broken"
                title={`config unreadable — doctor could not run here:\n${health[pv.root]!.error}`}
                onClick={() => setProjSheet(pv.root)}
              >⚑</button>
            ) : null}
          </div>
          <div className="project-extras">
            {/* The project's things to do — doctor findings plus what the agent
                setup Fix PR would carry (`projectTodos`, the same model as the
                menu's "Repair / upgrade…" and the sheet's To do list). Its
                dot remains visible in quiet mode, even on a collapsed project. */}
            {pv.ok && (() => {
              const n = todoCount(projectTodos(health[pv.root], agentSetup[pv.root]));
              return n > 0 ? (
                <button
                  className="mini ptodo quiet-tool"
                  data-testid={`todo-mini|${pv.root}`}
                  data-track="nav.project.todo"
                  title={`${n} thing${n === 1 ? "" : "s"} to repair or upgrade — open the list`}
                  onClick={() => openRepair(pv.root)}
                ><span className="todo-dot warn" />{n}</button>
              ) : null;
            })()}
            {/* Also project-level: worktrees git registers OUTSIDE .worktrees/
                (made by hand, or by another tool). No row can carry one — the
                whole point is that it has no row. Comes with every snapshot
                (`ls --json`'s `strays`), so it is known the moment the project
                loads, without a doctor run. */}
            {pv.ok && (pv.snapshot?.strays?.length ?? 0) > 0 ? (
              <button
                className="mini pstray quiet-tool"
                data-testid={`stray-mini|${pv.root}`}
                data-track="nav.project.strays"
                title={`${pv.snapshot!.strays!.length} worktree${pv.snapshot!.strays!.length === 1 ? "" : "s"} registered outside .worktrees/ — this app can't see ${pv.snapshot!.strays!.length === 1 ? "it" : "them"}. Open the project sheet for the adopt command.`}
                onClick={() => setProjSheet(pv.root)}
              >⊟{pv.snapshot!.strays!.length}</button>
            ) : null}
            {/* The sync entry point David asked for on day one: hover-revealed,
                next to + and ×, opening the popover the ctx menu duplicates.
                `.mini` is a <button>, which navdrag's `arm` already declines to
                start a drag from — no stopPropagation needed, same as +. */}
            {pv.ok && (
              <button className="mini quiet-tool" title="Sync" data-testid={`sync-mini|${pv.root}`} data-track="nav.project.sync"
                aria-expanded={ctx?.kind === "sync" && ctx.root === pv.root}
                onClick={(e) => openSyncPop(e, pv.root)}>⇄</button>
            )}
            <button className="mini pnew" title="new worktree (⌘N)" data-track="nav.project.new" onClick={() => { setNewFor(newFor === pv.root ? null : pv.root); setNewBase(""); setNewDraft(null); }}><Icons.Plus size={13} /></button>
            {inNamed ? (
              <button
                className="mini quiet-tool"
                data-testid="ws-project-remove"
                data-track="nav.workspace.project.remove"
                title="take it out of this workspace (it stays in All projects)"
                onClick={() => wsRemoveProject(inNamed, pv.root)}
              ><Icons.X size={13} /></button>
            ) : (
              <button
                className={"mini quiet-tool" + (confirmRm === `hdr|${pv.root}` ? " armed" : "")}
                data-track="nav.project.remove"
                title={confirmRm === `hdr|${pv.root}` ? "click again to remove from All projects" : "remove project"}
                onClick={() => removeProjectHdr(pv.root)}
              >
                {confirmRm === `hdr|${pv.root}` ? "remove?" : <Icons.X size={13} />}
              </button>
            )}
          </div>
        </div>

        {settings.quiet_chrome && initNotice && (
          <details key={sug.hash} className="project-notice">
            <summary data-track="nav.project.init.chip"><span className="todo-dot warn" />Not configured</summary>
            {initNotice}
          </details>
        )}
        {settings.quiet_chrome && strayNotice && (
          <details className="project-notice">
            <summary data-track="nav.project.strays.chip"><span className="todo-dot warn" />{strayCount} outside .worktrees/</summary>
            {strayNotice}
          </details>
        )}
        {open && pv.ok && (
          <div className="kids">
            {!settings.quiet_chrome && initNotice}
            {!settings.quiet_chrome && strayNotice}
            {main && <ul className="places">{placeRow(pv.root, main)}</ul>}
            {/* above the tier groups, not inside one: which tier it lands in is
                not known until it exists */}
            {ghosts.length > 0 && (
              <ul className="places">{ghosts.map((g) => <PendingRow key={g.id} label={g.label} />)}</ul>
            )}
            {liveShown.map((g) => {
              const key = `${pv.root}|${g}`;
              const opened = isOpen(key, g !== "idle"); // idle collapsed by default
              return (
                <div
                  className={"group" + (buckets[g]?.length ? "" : " group-empty")}
                  key={key}
                  data-drop="tier" data-tier={g} data-repo={pv.root}
                  data-gkey={key} data-open={opened ? "1" : "0"}
                >
                  <GroupHeader gkey={key} label={GROUP_LABEL[g]} count={buckets[g]?.length ?? 0} open={opened} onToggle={() => toggleGroup(key, g !== "idle")} />
                  {opened && rowsWithGap(g)}
                </div>
              );
            })}
            {(dormant.length > 0 || dormantShown.length > 0) && !hiddenTiers.has("dormant") && (() => {
              const key = `${pv.root}|dormant`;
              const opened = isOpen(key, false);
              return (
                <div className="group dormant" key={key} data-gkey={key} data-open={opened ? "1" : "0"} data-drop="dormant">
                  <div className="group-h dormant-h" data-track="nav.group" onClick={() => toggleGroup(key, false)}>
                    {/* same SVG caret as every other group header — the ASCII
                        ▾/▸ was one more thing making the quietest row louder */}
                    <span className="caret">{opened ? <Icons.ChevronDown size={11} /> : <Icons.ChevronRight size={11} />}</span>
                    Dormant<span className="count">{dormant.length}</span>
                  </div>
                  {opened && (
                    <div className="kids-d">
                      {dormantShown.map((t) => (
                        <div
                          className={"subgroup" + (buckets[t]?.length ? "" : " group-empty")}
                          key={t}
                          data-drop="tier" data-tier={t} data-repo={pv.root}
                        >
                          <div className="subdiv">{GROUP_LABEL[t]}</div>
                          {rowsWithGap(t)}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })()}
            {/* A host this machine is a guest of: its owner's shares and
                place names for a project of the same name (group chat §7),
                after this machine's own places. */}
            {groupChatOn && <GuestUnder projectName={basename(pv.root)} localNames={localNames} />}
          </div>
        )}
      </div>
    );
  };

  /** The Workspaces view: each named workspace, then its projects, then every
   *  place of each project exactly as All projects draws it (`ProjectNode`).
   *  A render FUNCTION, not a component: it holds no state of its own, and a
   *  component defined in here would remount every render. */
  const wsGapAt = (id: string | null) =>
    drag?.item.kind === "workspace" && drag.target?.kind === "ws-order" && drag.target.before === id;
  /** The gap a project drag opens inside its own workspace, above `before`. */
  const wsRowGapAt = (id: string, before: string | null) =>
    drag?.item.kind === "project" && drag.target?.kind === "ws-move" && drag.target.id === id && drag.target.before === before;
  const workspacesNav = () => {
    const list = wsList?.workspaces ?? [];
    const pvOf = (root: string) => ws?.projects.find((v) => v.root === root) ?? null;
    return (
      <>
        {list.length === 0 && wsNaming !== "new" && (
          <div className="empty small ws-empty" data-testid="ws-empty">
            No workspaces yet. A workspace gathers projects that belong together.
            <button className="ws-new-btn" data-testid="ws-new-first" data-track="nav.workspace.new"
              onClick={() => startNewWorkspace()}><Icons.Plus size={12} /> New workspace</button>
            {/* Everything Else hidden: this view is empty, and every project is
                one click away, where the switch would take you. */}
            {eeHidden && (
              <button className="ws-new-btn" data-testid="ws-empty-all" data-track="nav.view.projects" onClick={() => setNavView("projects")}>All projects</button>
            )}
          </div>
        )}
        {list.map((w) => {
          const open = !settings.ws_collapsed?.[w.id];
          const places = w.projects.flatMap((p) => (pvOf(p.root)?.snapshot?.places ?? []).filter(visiblePlace));
          const chats = wsChatsOn ? wsChats.rows(w.id) : [];
          const iconvs = ideaConvs.rows(w.id);
          const iconvNav = ideaNavRows(iconvs, q);
          const rollup = rollupOf([
            ...places.map((p) => ({ a: activityOf(p) as string, done: doneOf(p) === 1 })),
            ...chats.map((r) => ({ a: chatActivity(r.state), done: false })),
            ...iconvs.map((r) => ({ a: chatActivity(r.state), done: false })),
          ], (x) => x.a, (x) => x.done);
          const dropOn = (drag?.target?.kind === "ws-add" || drag?.target?.kind === "ws-plan" || drag?.target?.kind === "ws-idea") && drag.target.id === w.id;
          const dragged = drag?.item.kind === "workspace" && drag.item.id === w.id;
          return (
            <Fragment key={w.id}>
              {wsGapAt(w.id) && <div className="drop-gap ws" />}
              <div
                className={"ws-group" + (dropOn ? " drop-on" : "") + (dragged ? " dragged" : "")}
                data-ws-id={w.id}
                data-ws-color={wsColorOf(w) ?? undefined}
                data-drop="workspace"
                data-testid="ws-group"
              >
                <WorkspaceHeader
                  w={w}
                  open={open}
                  naming={wsNaming === w.id}
                  rollup={rollup}
                  active={!guestOpen && wsShown?.id === w.id}
                  // Its text that is not saved, when there is nothing else to open.
                  onOpen={frameOn ? () => openWsOverview(w.id) : docRescue?.ws === w.id ? () => void showWs(w.id, docRescue.tab, { doc: mainDoc?.name }) : undefined}
                  onToggle={() => toggleWs(w.id)}
                  onMenu={(e) => wsMenu(e, w.id)}
                  onArm={(e) => arm(e, { kind: "workspace", id: w.id })}
                  onRename={(name) => wsRename(w.id, name)}
                  onRenameCancel={() => setWsNaming(null)}
                />
                {open && (
                  <div className="ws-kids">
                    {wsChatsOn && (
                      <NavChats
                        rows={chats}
                        total={(wsChats.of(w.id)?.chats.length ?? 0) + iconvs.length}
                        extra={iconvs.length === 0 ? undefined : {
                          node: <NavIdeaConvs rows={iconvNav.rows} ago={ago} open={(r) => { openIdeaConv(r); setMenu(null); closeCtx(); hideNav(); }} />,
                          shown: iconvNav.rows.length, live: liveIdeaConvs(iconvs), rest: iconvNav.rest,
                        }}
                        q={q}
                        on={!guestOpen && wsShown?.id === w.id ? wsChat[w.id] ?? null : null}
                        starting={wsStart?.ws === w.id && wsStart.why === null}
                        error={wsChats.error(w.id)}
                        ago={ago}
                        open={(conv) => { openChat(w.id, conv); setMenu(null); closeCtx(); hideNav(); }}
                        start={() => { void startChat(w.id); setMenu(null); closeCtx(); hideNav(); }}
                        all={() => { void showWs(w.id, "chats"); setMenu(null); closeCtx(); hideNav(); }}
                        retry={() => void wsChats.refresh(w.id)}
                        arm={(e, conv, title) => arm(e, { kind: "chat", ws: w.id, conv, title })}
                        acts={chatActsHost(w.id)}
                        naming={navNaming?.kind === "chat" && navNaming.ws === w.id ? navNaming.conv : null}
                        onRename={(conv) => setNavNaming({ kind: "chat", ws: w.id, conv })}
                        onRenamed={(conv, typed, current) => {
                          setNavNaming(null);
                          const c = namedChange(typed, current);
                          if (c.kind === "set") wsChats.rename(w.id, conv, c.title).catch((e) => fail(`Could not rename the chat: ${String(e)}`));
                        }}
                        onRenameCancel={() => setNavNaming(null)}
                      />
                    )}
                    {w.projects.length === 0 && (
                      <div className="empty small ws-drop-hint">
                        {/* The view this hint sits in lists no project to drag,
                            so it leads with the button; a drag reaches here only
                            from All projects, by holding over the view switch. */}
                        No projects yet. Add one with the button, or drag one from
                        All projects and hold it over Workspaces until this view opens.
                        {/* The workspace menu again, anchored here: one menu,
                            two anchors. */}
                        <button className="ctrl ws-empty-add" data-testid="ws-empty-add" data-track="nav.workspace.empty.add"
                          onClick={(e) => wsMenuAt(e, w.id)}><Icons.Plus size={12} /> Add a project</button>
                      </div>
                    )}
                    {w.projects.map((p) => {
                      const pv = p.registered ? pvOf(p.root) : null;
                      return (
                        <Fragment key={p.root}>
                          {wsRowGapAt(w.id, p.root) && <div className="drop-gap proj wsp" />}
                          {pv
                            ? ProjectNode({ pv, inWs: w.id })
                            : (
                              <WsGoneRow
                                root={p.root}
                                onRemove={() => wsRemoveProject(w.id, p.root)}
                                onMenu={(e) => projectCtx(e, p.root, w.id)}
                                onArm={(e) => arm(e, { kind: "project", root: p.root, ws: w.id })}
                              />
                            )}
                        </Fragment>
                      );
                    })}
                    {wsRowGapAt(w.id, null) && <div className="drop-gap proj wsp" />}
                  </div>
                )}
              </div>
            </Fragment>
          );
        })}
        {wsGapAt(null) && <div className="drop-gap ws" />}
        {(() => {
          // The built-in last group (`everythingElse`): derived each render,
          // folded like any card under its reserved id.
          const ee = everythingElse(wsList, (ws?.projects ?? []).map((v) => v.root));
          // Settings → Layout: off, the view holds named workspaces only
          // (`eeHidden`); these projects are in All projects.
          if (!ee || eeHidden) return null;
          const open = !settings.ws_collapsed?.[ee.id];
          const places = ee.projects.flatMap((p) => (pvOf(p.root)?.snapshot?.places ?? []).filter(visiblePlace));
          const rollup = rollupOf(places, activityOf, (p) => doneOf(p) === 1);
          return (
            <div className="ws-group ee" data-ee data-testid="ee-group">
              <EverythingElseHeader w={ee} open={open} rollup={rollup} onToggle={() => toggleWs(ee.id)} />
              {open && (
                <div className="ws-kids">
                  {ee.projects.map((p) => {
                    const pv = pvOf(p.root);
                    return pv ? <Fragment key={p.root}>{ProjectNode({ pv, inWs: ee.id })}</Fragment> : null;
                  })}
                </div>
              )}
            </div>
          );
        })()}
        {wsNaming === "new"
          ? (
            <div className="ws-new-row">
              <Icons.Layers size={13} />
              <WsNameField initial="" onCommit={wsCreate} onCancel={() => { setWsNaming(null); setWsNewWith(null); }} />
            </div>
          )
          : list.length > 0 && (
            <button className="ws-new-btn" data-testid="ws-new" data-track="nav.workspace.new"
              onClick={() => startNewWorkspace()}><Icons.Plus size={12} /> New workspace</button>
          )}
      </>
    );
  };

  // The attention COUNT is over every place in the workspace, deliberately not
  // over the text-filtered ones: the badge answers "what needs me?", and a
  // number that shrank because you were typing a name would be answering a
  // different question with the same glyph.
  const attentionCount = useMemo(() => allPlaces.filter(({ p }) => hasAttention(p)).length, [allPlaces]);

  // The rail IS the tab list — three-way ternaries elsewhere read their labels
  // back out of it rather than restating them.
  //
  // `track` is a literal beside its key rather than a `\`dock.${d.key}\`` at the
  // button, and that is not ceremony. The usage file's rule is that every key
  // in `ui-events.jsonl` is a constant that lives in this repo's source, and
  // `usage-check.mjs` enforces it by refusing an interpolated `data-track` —
  // which an interpolation here would be, indistinguishable to the scanner from
  // one built out of a place name. Half 5 pins each `track` to its own `key`,
  // so the pair cannot drift and a fourth tab cannot arrive keyless.
  const DOCK_RAIL = [
    { key: "files" as Settings["dock_tab"], track: "dock.files", icon: <Icons.Folder size={17} />, title: "Files" },
    { key: "terminal" as Settings["dock_tab"], track: "dock.terminal", icon: <Icons.SquareTerminal size={17} />, title: "Terminal" },
    { key: "docs" as Settings["dock_tab"], track: "dock.docs", icon: <Icons.BookText size={17} />, title: "Docs" },
    { key: "plan" as Settings["dock_tab"], track: "dock.plan", icon: <Icons.ListChecks size={17} />, title: "Plan" },
    // Rendered only for a project that resolved to GitHub (`prsOn`) — see the
    // rail's map below. A GitLab or local-only project gets no icon at all.
    { key: "prs" as Settings["dock_tab"], track: "dock.prs", icon: <Icons.GitPullRequest size={17} />, title: "Pull requests" },
    // Only for a place whose project a workspace holds.
    { key: "workspace" as Settings["dock_tab"], track: "dock.workspace", icon: <Icons.Layers size={17} />, title: "Workspace" },
  ];
  const workspaceLabel = wsShown && {
    id: wsShown.id, name: wsShown.name, color: wsColorOf(wsShown),
    counts: wsCounts(wsShown.projects.length, wsChatsOn ? wsChats.rows(wsShown.id).filter((x) => x.live).length + liveIdeaConvs(ideaConvs.rows(wsShown.id)) : 0),
  };
  const WS_RAIL: DockRailItem[] = [
    { key: "overview", track: "workspace.dock.overview", icon: <Icons.WorkspaceOverview size={17} />, title: "Overview" },
    { key: "memory", track: "workspace.dock.memory", icon: <Icons.WorkspaceMemory size={17} />, title: "Memory" },
    { key: "plan", track: "workspace.dock.plan", icon: <Icons.ListChecks size={17} />, title: "Plan" },
    { key: "ideas", track: "workspace.dock.ideas", icon: <Icons.WorkspaceIdeas size={17} />, title: "Ideas" },
    { key: "chats", track: "workspace.dock.chats", icon: <Icons.WorkspaceChats size={17} />, title: "Chats" },
    { key: "terminal", track: "workspace.dock.terminal", icon: <Icons.SquareTerminal size={17} />, title: "Terminal" },
  ];
  const dockRailItems: DockRailItem[] = wsDock
    ? WS_RAIL.filter((d) => d.key === "terminal" ? wsTerminalAvailable : tabsOf(wsDock).includes(d.key as WsTab))
    : ideaShown ? [] : DOCK_RAIL.filter((d) => (d.key !== "prs" || prsOn) && (d.key !== "workspace" || placeWsAll.length > 0));
  const railTab = wsDock ? (wsTerminal ? "terminal" : wsTabNow) : shownTab;
  const workspacePanelTitle = dockRailItems.find((item) => item.key === railTab)?.title;
  const railMarks: Partial<Record<RailTab, "fresh" | "waits">> | undefined = wsDock ? {
    ...(wsMem.unseen(wsDock) && !memoryVisible ? { memory: "fresh" as const } : {}),
    ...(docStuck !== null && mainDoc?.ws === wsDock ? { [mainDoc.tab]: "waits" as const } : {}),
  } : undefined;
  const dockWhy = wsDock ? null : !placeDock ? "select a place first" : dockFits ? null : "window too narrow";
  const onDockRailPick = (key: RailTab, on: boolean) => {
    if (wsDock) {
      if (!dockFits) setNotice("Widen the window to show the panel.");
      if (on) updatePanels({ dock_open: false });
      else if (key === "terminal") updatePanels({ dock_tab: "terminal", dock_open: true });
      else void showWs(wsDock, key as WsTab, { dock: "panel" });
      return;
    }
    if (key === "prs" && !on) prs.refresh(TAB_MAX_AGE_S);
    pickDockTab(key as Settings["dock_tab"]);
  };

  // `minmax(0, 1fr)` — a bare `1fr` is `minmax(auto, 1fr)`, which refuses to
  // shrink below the center pane's content and pushes the fixed columns off the
  // window instead of letting anything ellipsise.
  //
  // The DOCK IS NOT A COLUMN. It and the terminal share one `.space` cell so the
  // space header can crown both (see `.space` in App.css) — a header spanning
  // two grid columns can't be expressed here, because these columns are
  // *removed* when hidden, not zeroed, so every line index shifts with ⌘B.
  //
  // Mirrored, the TRACKS swap but the DOM does not. Each child gets a CSS
  // `order` instead, and the boxes land in different columns without a single
  // node moving in the tree. That is not a stylistic preference — one of these
  // children owns a mounted xterm, and re-parenting it costs a repaint at best
  // and the pty's grid at worst. The trade is that `order` is visual only, so
  // Tab still walks the panels in DOM order, which mirrored runs right-to-left.
  //
  // ONE array, read twice: it is the column list AND it is where each child's
  // `order` comes from. Writing the sequence a second time — say as `order:`
  // rules in the stylesheet — is the mirror that drifts quietly, because
  // auto-placement keeps filling tracks in order-modified order either way: a
  // stale column list does not throw, it just puts a 300px sidebar where the
  // terminal's `1fr` belongs.
  //
  // A hidden nav contributes no track (it is `display: none` or, revealed,
  // absolutely positioned) and simply leaves a gap in the numbering. Orders
  // only have to be MONOTONIC, never contiguous, so nothing else has to know.
  //
  // FOUR shapes, the 2×2 of `places_side` × `dock_side`. When both halves share
  // an edge the dock's rail is not rendered at all — its buttons join `.rail`
  // — so that shape has three tracks, and `railRight` has no entry for its
  // (absent) child to read. Where the DOCK sits inside `.space` is not here
  // either: it is a flex `order` on `.dock` (see there).
  const navTrack: [string, string | null] = ["nav", fit.navShown ? `${fit.navW}px` : null];
  const spaceTrack: [string, string | null] = ["space", "minmax(0, 1fr)"]; // terminal + dock, under one header
  const shell: [key: string, track: string | null][] = merged
    ? mirrored
      ? [spaceTrack, navTrack, ["rail", "var(--rail-w)"]] // agent left: one strip at the right edge
      : [["rail", "var(--rail-w)"], navTrack, spaceTrack] // reference left: one strip at the left edge
    : mirrored
      ? [
        ["railRight", "var(--rail-w)"], // the mirrored shell leads with the dock's rail
        spaceTrack,
        navTrack,
        ["rail", "var(--rail-w)"], // Places' rail, now against the window's right edge
      ]
      : [
        ["rail", "var(--rail-w)"],
        navTrack,
        spaceTrack,
        ["railRight", "var(--rail-w)"], // right rail — permanent, like the left one
      ];
  const ord = Object.fromEntries(shell.map(([k], i) => [k, i + 1])) as Record<string, number>;
  const gridCols = shell.map(([, t]) => t).filter(Boolean).join(" ");
  return (
    <div className="appwrap">
    {/* `.app` stays exactly the four-column grid it was. The strip is its
        SIBLING rather than a fifth row, because `.nav.overlay` is positioned
        `top: 0; bottom: 0` against `.app` — inside it, a revealed sidebar would
        cover the very thing the strip exists to keep on screen. */}
    <div className="app" data-quiet-chrome={settings.quiet_chrome || undefined} style={{ gridTemplateColumns: gridCols }}>
      {/* ── activity rail ──
          ONE destination icon now (Places). The rail used to carry three lenses
          plus a separate hide button — four controls for two states, and the
          hide button duplicated the lens icon's own toggle. */}
      <nav
        className="rail"
        style={{ order: ord.rail }}
        // The rail is the auto-hide nav's hot edge — EXCEPT the dock's buttons
        // when they share the strip (`.rail-group`): reaching for Terminal must
        // not slide Places over the reference panel you are about to open.
        // `pointerover` rather than `pointerenter`, because enter fires once for
        // the whole rail and cannot tell which part the pointer is on; the
        // guard keeps it to transitions, so moving between buttons re-arms
        // nothing.
        onPointerOver={(e) => {
          const inside = !(e.target instanceof Element && e.target.closest(".rail-group"));
          if (navOver.current.rail !== inside) navPointer("rail", inside);
        }}
        onPointerLeave={() => navPointer("rail", false)}
      >
        {/* `active` while the sidebar is on screen either way, `remembered`
            when it is not — Places is the rail's one destination, so it is
            never fully dark. Which of the two on-screen states you are in is
            told by the sidebar itself (a column, or a shadowed overlay). */}
        <button
          className={"rail-icon" + (settings.nav_pinned || navRevealed ? " active" : " remembered")}
          title={
            settings.nav_pinned ? "Places — pinned; click to unpin (⌘B)"
              : navRevealed ? "Places — showing; click to pin (⌘B)"
                : "Places — hidden; click to pin (⌘B)"
          }
          data-testid="places-rail"
          onClick={() => setNavPinned(!settings.nav_pinned)}
        >
          <Icons.ListTree size={17} />
        </button>
        {/* Merged strip: the dock's buttons follow Places, under a hairline.
            The same component the dock's own rail renders below, never both. */}
        {merged && (
          <>
            <div className="rail-group">
              {/* Inside the group, so the hairline is not a hover edge either. */}
              <div className="rail-sep" />
              <DockRailGroup items={dockRailItems} shown={dockShown} tab={railTab} lower={dockLower} why={dockWhy} marks={railMarks}
                prsView={prs.reply?.view} onPick={onDockRailPick} />
            </div>
          </>
        )}
        <div className="rail-spacer" />
        {merged && offers.length > 0 && <OffersRailButton count={offers.length} onOpen={showReleaseNotes} />}
        {/* The same three-way menu as the footer's: with the sidebar hidden this
            is the ONLY way in, and a shortcut that silently answers one of the
            three questions is the inconsistency the menu exists to remove. */}
        {/* Usage, when the rail is its host. Above the two buttons, so the
            rail's actions stay together at the very bottom. Its popover side
            follows `places_side` alone: the tile never leaves the Places rail,
            merged strip or not, so the Places edge IS this rail's edge. */}
        {settings.usage_place === "rail" && usage.info && (
          <UsageMeter info={usage.info} nowSec={usage.nowSec} shape="tile" side={mirrored ? "left" : "right"}
            status={statusOnTile} onError={fail} />
        )}
        {/* The Ideas companion: a window of its own (Ideas phase 0). The
            rail is the one strip every layout shows, and this sits with the
            app-wide actions rather than with Places. */}
        {ideasOn && <button className={"rail-icon" + (ideaWaiting ? " rail-waiting" : "")} data-waiting={ideaWaiting || undefined}
          title={ideaWaiting ? "Ideas — a conversation is waiting on you (⌘⇧I)" : "Ideas — open the Ideas window (⌘⇧I)"} data-testid="ideas-rail" onClick={openIdeas}><Icons.Lightbulb size={17} /></button>}
        <button className="rail-icon" title="add project" data-testid="add-menu-rail" onClick={openAddMenu}><Icons.FolderPlus size={17} /></button>
        {/* The host's idle sleep (KeepAwake.tsx); nothing where the host has no
            way to hold it. */}
        <KeepAwakeRailButton onFail={fail} />
        {/* Renders nothing unless the widget initialized, so a build with no
            Orfis configuration leaves the rail exactly as it was. */}
        <FeedbackRailButton />
        <button ref={setGearEl} className={"rail-icon" + (railAlert ? " upd" : "")} data-track="settings" title={railTitle} onClick={() => openSettings()}><Icons.Settings size={17} /></button>
      </nav>

      {/* ── the sidebar ──
          ONE element, three visual states: a pinned grid column, `hidden`
          (display:none but STILL MOUNTED, so form drafts, scroll position and
          the filter draft survive), and `overlay` — absolutely positioned over
          the terminal. The overlay is the reason this is not three components:
          revealing it must not resize the pty, and a panel that only sometimes
          owns a track can't be a column without doing exactly that. */}
      <aside
        ref={navRef}
        className={"nav" + (fit.navShown ? "" : navRevealed ? " overlay" : " hidden")}
        data-narrow={navNarrow || undefined}
        // `order` rides along with the overlay's width rather than moving to a
        // class: both are geometry this component computes, and an overlaid nav
        // is out of flow anyway — the order simply stops mattering until it is
        // pinned again.
        style={{ order: ord.nav, ...(fit.navShown || !navRevealed ? null : { width: navOverlayW }) }}
        onPointerEnter={() => navPointer("nav", true)}
        onPointerLeave={() => navPointer("nav", false)}
      >
        <button className={"home-item" + (sel || guestOpen || wsShown || ideaShown || diskOpen ? "" : " on")} onClick={() => { closeShare(); setSel(null); setWsOpen(null); setIdeaOpen(null); setDiskOpen(null); setMenu(null); closeCtx(); hideNav(); }}>
          <HomeIcon /> Home
        </button>
        <div className="nav-head">
          <button {...gripProps("places")} className="grip quiet-tool"><Icons.GripVertical size={13} /></button>
          <span className="nav-title">PLACES</span>
          <button type="button" className="icon-btn nav-show-all" aria-pressed={!settings.quiet_chrome}
            data-track="nav.show_all" onClick={() => updateSettings({ quiet_chrome: !settings.quiet_chrome })}>
            Show all
          </button>
          {/* Attention is a FILTER here, not a lens of its own: the count is the
              whole answer most of the time, and the rows it would list are the
              rows already on screen. The count is over the WHOLE workspace. */}
          <button
            className={"icon-btn attn" + (attnOnly ? " on" : "") + (attentionCount ? "" : " dim")}
            title="attention — dirty / unpushed / unpulled main / broken"
            data-testid="attn-filter"
            onClick={() => setAttnOnly((v) => !v)}
          >
            <Icons.TriangleAlert size={13} />{attentionCount}
          </button>
          <div className="menu-wrap">
            <button className={"icon-btn quiet-tool" + (settings.sort_mode !== "recent" ? " on" : "")} title="sort places"
              aria-expanded={sortOpen} onClick={() => setSortOpen(!sortOpen)}><Icons.ArrowUpDown /></button>
            {sortOpen && (
              <div className="popover sortpop">
                <div className="pop-hint">sort places</div>
                {([["recent", "Activity"], ["alpha", "A–Z"], ["manual", "Manual (drag rows)"]] as const).map(([m, label]) => (
                  <button key={m} className="pop-item"
                    onClick={() => updateSettings({ sort_mode: m, sort_dir: m === "alpha" ? "asc" : "desc" })}>
                    <span className="check">{settings.sort_mode === m && <Icons.Check size={12} />}</span>{label}
                  </button>
                ))}
                <div className="ctx-sep" />
                <button className="pop-item" disabled={settings.sort_mode === "manual"}
                  onClick={() => updateSettings({ sort_dir: settings.sort_dir === "desc" ? "asc" : "desc" })}>
                  <span className="check" />{settings.sort_dir === "desc" ? "↓ descending" : "↑ ascending"}
                </button>
              </div>
            )}
          </div>
          <button className="icon-btn quiet-tool" title="focus search" onClick={() => searchRef.current?.focus()}><Icons.Search /></button>
        </div>
        <input
          ref={searchRef} className="search" placeholder="filter places…" value={filter}
          onChange={(e) => setFilter(e.currentTarget.value)}
          onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); enterFirstMatch(); } }}
        />
        {initAsk && (
          <InitRepoPrompt dir={initAsk} into={initInto ? wsById(initInto)?.name : null} onInit={initRepo} onCancel={() => setInitAsk(null)} />
        )}
        {wsList && (
          <NavViewSwitch
            view={navView}
            onPick={setNavView}
            waits={wsChatsOn && chatWaits}
            needs={eeNeeds}
            dropOn={drag?.target?.kind === "ws-remove" ? "projects" : null}
          />
        )}
        <div className="nav-scroll" ref={navScrollRef}>
          {navView === "workspaces" ? workspacesNav() : <>
          {ws && ws.projects.length === 0 && <div className="empty small">No projects yet.<br />Add one from the rail.</div>}
          {attnOnly && attentionCount === 0
            ? <div className="empty small">Nothing needs attention.</div>
            : ws?.projects.map((pv) => (
                <Fragment key={pv.root}>
                  {projGapAt(pv.root) && <div className="drop-gap proj" />}
                  {ProjectNode({ pv })}
                </Fragment>
              ))}
          {projGapAt(null) && <div className="drop-gap proj" />}
          {groupChatOn && <SharedWithMe localNames={localNames} />}
          </>}
        </div>
        {/* Overlay only. Pinned, the sidebar is furniture you have already
            decided about; unpinned it is a thing that just appeared, and this is
            the one line that says what it answers to. `flex: none` + nowrap, so
            it takes its row out of the SCROLLER and never off the usage rows. */}
        {!fit.navShown && (
          <div className="nav-hint">
            <kbd>type</kbd> to filter · <kbd>↵</kbd> first match · <kbd>esc</kbd> hide · <kbd>⌘B</kbd> pin
          </div>
        )}
        {/* The Claude plan bars and the "+ Add project" footer BOTH used to end
            the sidebar here. The bars moved out: sidebar-only stopped meaning
            "always visible" the day the sidebar started auto-hiding, and they
            now live wherever `usage_place` says. The button went for good — the
            rail's folder-plus (`add-menu-rail`) opens the identical three-way
            menu, and the project context menu carries "Add existing…". */}
        <div className="nav-resizer" onMouseDown={onResize} />
      </aside>

      {/* ── space: the selected place's whole workbench ──
          The header crowns BOTH the terminal and the dock, because both belong
          to the place. Before this the header lived inside `main` and the dock
          sat outside it as a sibling, which is precisely what made Files and
          Terminal read as app furniture pointed at a place rather than as parts
          of it. */}
      <div className="space" style={{ order: ord.space }}>
        {/* tmux missing is an APP-level condition, not a per-place one, so it
            stays above the space header rather than under it. */}
        {!tmuxOk && <TmuxBanner onRecheck={recheckTmux} />}
        {/* A share open as a guest covers the workbench rather than replacing
            it: the terminals underneath keep their size, so tmux sees no
            resize, and they are as they were when the share closes. */}
        {groupChatOn && guestOpen && <div className="guest-overlay"><GuestSpace /></div>}

        {selected && sel && (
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
                      const to = st && "place" in st && !st.project && !st.chat && !st.removed ? here.find((x) => x.slug === st.place) ?? null : null;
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
              <DiskView
                key={JSON.stringify(diskOpen)}
                scope={diskOpen}
                path={diskPath}
                pick={setDiskPath}
                // No topbar over Home or a workspace view: Disk carries ‹ › itself.
                navButtons={selected && sel ? null : navButtons}
                projects={(ws?.projects ?? []).filter((p) => p.ok && p.snapshot).map((p) => ({
                  root: p.root, name: p.name ?? basename(p.root),
                  places: p.snapshot!.places.map((x) => ({ slug: x.slug, path: x.path, last_commit_epoch: x.last_commit_epoch })),
                }))}
                workspaces={wsList ? wsList.workspaces.map((w) => ({ id: w.id, name: w.name, projects: w.projects.map((x) => ({ root: x.root })) })) : null}
                byWorkspace={navView === "workspaces"}
                busy={busyPaths}
                disk={disk}
                open={openDisk}
                close={closeDisk}
                onError={fail}
              />
            ) : selected && sel ? (
              <>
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
                      const chatOn = settingsReady && settings.chat_view && agentViewFor(settings, viewKey, provider) === "chat";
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
                          {settingsReady && settings.chat_view && <AgentViewSwitch chat={chatOn} onChat={(on) => setChatView(viewKey, provider, on)} />}
                        </div>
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
                            <ChatPane key={viewKey} repo={sel.repo} slug={sel.slug} path={selected.path}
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
              /* Home scrolls in its own box. Without it a briefing taller
                 than the pane overflowed `.main` and was clipped with nothing
                 to scroll (measured: in a 900×420 window the last resume row
                 ended at y 534 and its Enter could not be hit).
                 `.briefing`'s auto margins still centre it, and resolve to 0
                 once it overflows. */
              <div className="home-scroll">
                <div className="briefing">
                  {/* Home has no topbar, so the pair sits at the top of the view —
                      the same buttons, the same place on screen. */}
                  <div className="navhist-home">{navButtons}</div>
                  <div className="home-hero">
                    <img className="home-logo" src={logoUrl} alt="worktrees logo" />
                    <div className="home-id">
                      <h1>worktrees</h1>
                      <div className="home-tag">a place for every work stream</div>
                    </div>
                  </div>
                  {/* The two moments a workspace starts from: a new user makes a
                      project, a new MACHINE imports one it already owns. Adding a
                      repo that is already on disk is the third way in and lives in
                      the nav footer's menu, one click away, beside these. */}
                  <div className="home-actions">
                    <button className="enter-btn big home-open with-icon" data-testid="new-project-home" onClick={() => openNewProject()}>
                      <Icons.Plus size={15} /> New project…
                    </button>
                    <button className="ctrl home-import with-icon" data-testid="hubs-open-home" onClick={openHubs}>
                      <Icons.HardDrive size={13} /> Hubs…
                    </button>
                    <button className="ctrl home-import with-icon" data-testid="disk-open-home" onClick={() => openDisk({ kind: "all" })}>
                      <Icons.ChartColumn size={13} /> Disk…
                    </button>
                    {/* The guest's way in (S4, F5): the link a host's Share… sent. */}
                    {groupChatOn && (
                      <button className="ctrl home-import" data-testid="join-home" onClick={() => setJoining(true)}>Join with a link…</button>
                    )}
                  </div>
                  <div className="chips">
                    <span className="chip"><span className="dot" style={{ background: "var(--ok)" }} /> {stats.live} live</span>
                    <span className="chip"><span className="dot" style={{ background: "var(--dirty)" }} /> {stats.dirty} dirty</span>
                  </div>
                  <div className="resume-h">RESUME WHERE YOU LEFT OFF</div>
                  <div className="resume">
                    {resume.length === 0 && <div className="empty small">No places yet — open a project to start.</div>}
                    {resume.map(({ pv, p }) => (
                      <div className="resume-row" data-track="home.resume" key={pv.root + p.slug} onClick={() => enterPlace(pv.root, p)} onContextMenu={(e) => placeCtx(e, pv.root, p)}>
                        <span className={"status-dot" + dotClass(p)} style={dotStyle(p)} title={dotTitle(p)} />
                        <span className="rr-name">{p.declared?.pinned ? "★ " : ""}{nameOf(p)}</span>
                        <span className="rr-proj">{basename(pv.root)}</span>
                        <span className="rr-life">{p.lifecycle_effective}</span>
                        {/* Same line as ⌘K's, for the same reason: the Home
                            briefing is the other place you pick from. */}
                        {draftPaths.get(p.path) && (
                          <span className="rr-draft" title={draftTitle(draftPaths.get(p.path)!)}>
                            ✎ {draftLead(draftPaths.get(p.path)!)}
                          </span>
                        )}
                        <span className="rr-age">{ago(activityAt(p))}</span>
                        <button className="enter-btn sm with-icon">Enter <Icons.ChevronRight size={12} /></button>
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            )}
            {(wsShown || mainDoc || ideaShown) && (
              <WorkspaceFrame
                shown={(wsShown !== null || ideaShown) && !diskOpen}
                ws={workspaceLabel}
                tab={wsTabNow}
                dock={wsDock && dockShown && !wsTerminal ? workspaceDockBody : null}
                middle={wsMiddle}
                firstChat={() => { if (wsShown) void startChat(wsShown.id); }}
                chatsTab={wsShown && wsChatsOn && ((wsChats.of(wsShown.id)?.chats.length ?? 0) + ideaConvs.rows(wsShown.id).length) > 0 && (
                  <ChatsTab note={(path) => openMemory(wsShown.id, path)} rows={wsChats.rows(wsShown.id)} on={wsChat[wsShown.id] ?? null} starting={wsStart?.why === null} ago={ago}
                    open={(conv) => openChat(wsShown.id, conv)} start={() => void startChat(wsShown.id)} acts={chatActsHost(wsShown.id)} more={chatMore(wsShown.id, "ws-chats-new-more")}
                    ideas={ideaConvs.rows(wsShown.id).length === 0 ? undefined : {
                      count: ideaConvs.rows(wsShown.id).length,
                      matches: (n) => ideaConvs.rows(wsShown.id).filter((r) => !n || ideaConvMatches(r, n)).length,
                      node: (n) => <IdeaConvSection rows={ideaConvs.rows(wsShown.id)} needle={n} open={openIdeaConv} />,
                    }} />
                )}
                parts={wsParts}
                overview={wsShown && (
                  <WorkspaceOverview
                    key={wsShown.id}
                    dock={!wsMiddle && wsTabNow === "overview" && dockShown && !wsTerminal ? workspaceDockBody : null}
                    {...wsParts}
                    ideasOn={ideasOn}
                    chatsOn={wsChatsOn}
                    attention={attentionOf({
                      unsaved: docStuck !== null && mainDoc ? { title: docStuck, elsewhere: mainDoc.ws === wsShown.id ? null : (mainDoc.ws ? wsById(mainDoc.ws)?.name : null) ?? null } : null,
                      problems: ovHere?.plan?.live ? ovHere.problems.map(problemLine) : [],
                      planError: ovHere?.plan && !ovHere.plan.live ? ovHere.plan.error ?? "it is gone" : null,
                      chats: wsChatsOn ? wsChats.rows(wsShown.id).filter((x) => x.state === "waiting" || x.state === "fold-failed").map((x) => ({ conv: x.chat.id, title: x.chat.title, failed: x.state === "fold-failed" })) : [],
                    })}
                    goTo={(a) => { if (a.kind === "chat") openChat(wsShown.id, a.conv); else if (a.kind === "unsaved" && mainDoc) { if (mainDoc.tab === "idea") void showIdea(mainDoc.name); else void showWs(wsById(mainDoc.ws) ? mainDoc.ws : wsShown.id, mainDoc.tab, { doc: mainDoc.name }); } else void showWs(wsShown.id, "plan"); }}
                    showTab={(t) => void showWs(wsShown.id, t)}
                    memory={!wsChatsOn ? null : wsMem.error(wsShown.id) ? <MemoryUnread why={wsMem.error(wsShown.id)!} retry={() => void wsMem.refresh(wsShown.id)} />
                      : !memView ? <p className="ws-ov-none">Reading…</p>
                      : !memView.made ? <NoMemory make={() => void makeMemory(wsShown.id)} busy={memBusy} />
                      : (
                        <MemoryCard ready={() => docSaved(wsShown.id)} ws={wsShown.id} chat={(c) => chatNavName(wsShown.id, c)} view={memView} ago={ago} open={(path) => openMemory(wsShown.id, path)} diff={(commit) => void showChange(wsShown.id, commit)}
                          follow={(href) => { const to = memoryDocs(wsShown.id).target("MEMORY.md", href); if (to) followDoc(to); }}
                          changed={() => void wsMem.refresh(wsShown.id)} />
                      )}
                    memorySide={memView?.made && memView.index ? `${memView.index.path} · ${sizeWords(memView.index.size)} · ${memView.count} files` : null}
                    chats={wsChatsOn ? <>
                      <ChatLines rows={navRows(wsChats.rows(wsShown.id)).rows} ago={ago} open={(conv) => openChat(wsShown.id, conv)} />
                      <IdeaConvLines rows={ideaNavRows(ideaConvs.rows(wsShown.id)).rows} ago={ago} open={openIdeaConv} />
                    </> : null}
                    chatCount={(wsChats.of(wsShown.id)?.chats.length ?? 0) + ideaConvs.rows(wsShown.id).length}
                    requests={wsChatsOn ? <ProjectRequestsCard rows={projReqs.rows} wsName={wsShown.name} chatName={(c) => chatNavName(wsShown.id, c) ?? "A chat"}
                      busy={reqBusy} review={(r) => void reviewRequest(r)} decline={(r) => void declineRequest(r)} addMember={(r) => void addRequestMember(r)} /> : null}
                    newChat={() => void startChat(wsShown.id)}
                    projects={wsShown.projects.map((p) => {
                      const places = (ws?.projects.find((v) => v.root === p.root)?.snapshot?.places ?? []);
                      return { root: p.root, name: basename(p.root), registered: p.registered, places: places.length,
                        working: places.filter((x) => activityOf(x) === "busy").length, waiting: places.filter((x) => activityOf(x) === "waiting").length };
                    })}
                    takeOut={(root) => wsRemoveProject(wsShown.id, root)}
                    addProject={(e) => wsMenuAt(e, wsShown.id)}
                  />
                )}
                has={wsShown ? (wsTabNow === "plan" ? !!wsShown.plan : wsTabNow === "memory" ? madeHere : anyIdea) : false}
                memory={{
                  files: wsShown && memView?.made && !wsMem.error(wsShown.id) ? <MemoryFiles ws={wsShown.id} made={(path) => void (async () => { await wsMem.refresh(wsShown.id); void showWsRef.current(wsShown.id, "memory", { doc: path, startIn: "edit" }); })()} view={memView} on={memPath(wsShown.id)} ago={ago} open={(path) => openMemory(wsShown.id, path)} /> : null,
                  instead: !wsShown ? null
                    : wsMem.error(wsShown.id) ? <MemoryUnread why={wsMem.error(wsShown.id)!} retry={() => void wsMem.refresh(wsShown.id)} />
                    : memView && !memView.made ? <NoMemory newChat={() => void startChat(wsShown.id)} make={() => void makeMemory(wsShown.id)} busy={memBusy} />
                    : memFile && memFile.kind !== "text" ? <MemoryPreview ws={wsShown.id} file={memFile} tick={wsMem.tick(wsShown.id)} reveal={memView ? () => { revealOnHost(`${memView.dir}/${memFile.path}`).catch((e) => fail(e)); } : null} /> : null,
                }}
                floated={floated && wsShown && sameDoc(floated, tabDoc(wsShown.id, wsTabNow)) ? {
                  title: floated.title,
                  show: () => void floatDoc(floated, wsShown).then((why) => { if (why !== null) setNotice(why); }),
                  here: () => void showWs(wsShown.id, wsTabNow, { here: true }),
                } : null}
                openId={wsShown ? tabDoc(wsShown.id, wsTabNow)?.name ?? null : null}
                openTitle={ideaDocs.find((d) => d.id === wsPick[wsShown?.id ?? ""])?.title ?? null}
                docShown={docShown}
                openTab={() => { if (wsShown) void showWs(wsShown.id, wsTabNow, wsTabNow === "memory" ? { doc: "MEMORY.md" } : { here: true }); }}
                doc={(mainDoc || ideaOpen) && (
                  <IdeaView active={ideaShown && !diskOpen} id={ideaOpen} rows={ideaDocs} workspaces={wsList?.workspaces ?? []} navButtons={navButtons}
                    rename={() => mainDocApi.current?.rename()} open={(id) => void showIdea(id)} workspace={openWsOverview}
                    history={() => setIdeaHistory((n) => n + 1)} tick={ideasTick}
                    conversation={(id, conv) => void floatHand({ kind: "idea", id, conv }).then((why) => { if (why) fail(why); })}>
                  {mainDoc && <MainDocument
                    target={mainDoc}
                    startIn={mainDoc.startIn}
                    shown={docShown}
                    rows={ideaDocs}
                    api={mainDocApi}
                    opened={(to) => {
                      setMainDoc((d) => (d && !sameDoc(d, to) ? { ...d, ...to } : d));
                      if (mainDoc.tab === "idea") setIdeaOpen(to.name);
                      if (mainDoc.tab === "ideas") setWsPick((p) => ({ ...p, [mainDoc.ws]: to.name }));
                    }}
                    refused={(to) => {
                      const was = docBefore.current;
                      if (!was || !sameDoc(was, to)) { setMainDoc((d) => d && { ...d, ...to }); return; }
                      setMainDoc(was);
                      if (wsShown || ideaShown) {
                        setWsOpen(was.ws);
                        setIdeaOpen(was.tab === "idea" ? was.name : null);
                        if (was.tab !== "idea") setWsTab(was.tab);
                      }
                    }}
                    follow={followDoc}
                    stuck={setDocStuck}
                    waits={(title) => { docWaits.current = `“${title}” has text that is not saved. It is still open in its ${mainDoc.ws === null ? "idea view" : "workspace"}.`; setNotice(docWaits.current); }}
                    closed={() => { setMainDoc(null); if (mainDoc.tab === "idea") setIdeaOpen(null); }}
                    // Floating is the Ideas window's, and that is Ideas' own beta.
                    float={ideasOn ? (to) => floatDoc(to, (mainDoc.ws ? wsById(mainDoc.ws) : null) ?? null) : undefined}
                    floated={(to, title) => { setMainDoc((d) => (sameDoc(d, to) ? null : d)); setFloated({ ...to, title }); }}
                    landed={landedHere}
                    // Whatever the tab, so the flag it reports is never stale;
                    // only Memory's is part of a location (`memHist`).
                    historyAsk={mainDoc.tab === "idea" ? ideaHistory : mainDoc.tab === "memory" && memAt?.ws === mainDoc.ws ? memAt.n : 0}
                    historyShut={memShut}
                    historyShown={(open) => { setMemHistOpen(open); if (!open) setIdeaHistory(0); }}
                    {...(mainDoc.tab === "memory" ? {
                      // A note is its heading, as the open document has it.
                      title: mainDoc.name.startsWith("notes/") ? undefined : mainDoc.name.slice(mainDoc.name.lastIndexOf("/") + 1),
                      lead: (
                        <>
                          <span className="wsm-trail" role="group" aria-label="Files read">
                            <button className="icon-btn" data-testid="memory-back" title="Back to the file before" disabled={!trailStep(wsTrail[mainDoc.ws] ?? trailStart(), -1)} onClick={() => stepTrail(mainDoc.ws, -1)}><Icons.ChevronLeft size={13} /></button>
                            <button className="icon-btn" data-testid="memory-forward" title="Forward" disabled={!trailStep(wsTrail[mainDoc.ws] ?? trailStart(), 1)} onClick={() => stepTrail(mainDoc.ws, 1)}><Icons.ChevronRight size={13} /></button>
                          </span>
                          {mainDoc.name.includes("/") && <span className="wsm-crumb">{mainDoc.name.slice(0, mainDoc.name.lastIndexOf("/")).replace(/\//g, " ▸ ")} ▸</span>}
                        </>
                      ),
                      linkNote: memLinkNote,
                      history: (close: () => void) => (
                        <MemoryHistory ready={() => docSaved(mainDoc.ws)} view={memView} chat={(c) => chatNavName(mainDoc.ws, c)} key={`${mainDoc.ws}|${mainDoc.name}|${memAt?.ws === mainDoc.ws ? memAt.n : 0}`} ws={mainDoc.ws} path={mainDoc.name} at={memAt?.ws === mainDoc.ws ? memAt.commit : null} tick={wsMem.tick(mainDoc.ws)}
                          open={(path) => { close(); setMemAt(null); openMemory(mainDoc.ws, path); }} close={() => { close(); setMemAt(null); }}
                          shown={setMemHistAt} gone={(c) => setMemGone((g) => new Set([...g, c]))} />
                      ),
                      strips: (mode: "edit" | "read") => (
                        <MemoryStrips failing={memView?.commit_error ?? null} mode={mode} long={mainDoc.name === "MEMORY.md" && memView ? longIndex(memView) : null}
                          live={wsChats.rows(mainDoc.ws).filter((x) => x.live).map((x) => x.chat.title)}
                          tidy={wsChatsOn && mainDoc.name === "MEMORY.md" ? { ...tidyBar(wsChats.rows(mainDoc.ws), wsChats.sessions), busy: wsStart?.ws === mainDoc.ws && wsStart.why === null, run: () => void startChat(mainDoc.ws, true), show: (conv: string) => openChat(mainDoc.ws, conv) } : null}
                          heard={memHeard.has(`${mainDoc.ws}|${mainDoc.name}`)} hear={() => setMemHeard((h) => new Set([...h, `${mainDoc.ws}|${mainDoc.name}`]))}
                          under={memUnder?.ws === mainDoc.ws && memUnder.name === mainDoc.name ? memUnder : null} seen={() => setMemUnder(null)} />
                      ),
                      attach: (files: File[]) => keepFiles(mainDoc.ws, mainDoc.name, files),
                      picks: (query: string, from: string) => memoryPicks(query, from, wsMem.of(mainDoc.ws), ideasOn ? (wsById(mainDoc.ws)?.ideas ?? []).flatMap((id) => { const d = ideaDocs.find((x) => x.id === id); return d ? [d] : []; }) : [], linkTo),
                      changedUnder: (name: string, before: string, after: string) => setMemUnder({ ws: mainDoc.ws, name, before, after }),
                    } : {})}
                  />}
                  {ideaShown && !mainDoc && <div className="wsf-floated" data-testid="idea-floated">
                    <p>{floated?.title || "This idea"} is in the Ideas window.</p>
                    <button className="ctrl sm" onClick={() => ideaOpen && void floatHand(ideaHand(ideaOpen))}>Show the window</button>
                    <button className="ctrl sm" onClick={() => ideaOpen && void showIdea(ideaOpen)}>Open it here</button>
                  </div>}
                  </IdeaView>
                )}
              />
            )}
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

      {arrange && <ArrangeOverlay grip={arrange.grip} geo={arrange.geo} hover={arrange.hover} current={(d) => isCurrent(d, settings)} />}
      {moveMenu && (
        <CtxMenu x={moveMenu.x} y={moveMenu.y} onClose={closeMoveMenu}>
          <div className="pop-head">Move {GRIP_LABEL[moveMenu.grip]}</div>
          {/* The reference panels' menu also carries the Terminal's two
              places while it is a TAB — then it has no grip of its own. */}
          {[...destinations(moveMenu.grip),
            ...(moveMenu.grip === "reference" && !lowerOn ? destinations("terminal").map((d) => ({ ...d, label: `Terminal: ${d.label.toLowerCase()}` })) : [])]
            .map((d, i) => {
              const here = isCurrent(d, settings);
              return (
                <button key={d.id} className="pop-item" disabled={here} autoFocus={i === destinations(moveMenu.grip).findIndex((x) => !isCurrent(x, settings))}
                  data-dest={d.id}
                  onClick={() => { closeMoveMenu(); commitLayout(d.patch, d.done); }}>
                  {d.label}{here && <span className="pop-dim"> — already here</span>}
                </button>
              );
            })}
        </CtxMenu>
      )}
      <div className="sr-only" aria-live="polite" data-testid="arrange-live"><span key={arranged.n}>{arranged.text}</span></div>

      {/* error surface lives OUTSIDE the nav — must stay visible in rail-only
          mode. ONE bottom-anchored stack: the undo banner and the landing note
          routinely arrive from the same drop, and as two fixed elements at the
          same coordinates the undo banner sat exactly on top of the note it
          was supposed to accompany. Undo first in DOM = above on screen. */}
      {groupChatOn && <GuestToasts />}
      {groupChatOn && <ShareDialogHost />}
      {groupChatOn && joining && <JoinDialog groupChat={groupChatOn} onClose={() => setJoining(false)} />}
      {(err || notice || undo || planHint || wsMoved) && (
        <div className="float-stack">
          {/* A removed workspace's folder: the only word of where it is, so it
              stays until it is dismissed. */}
          {wsMoved && (
            <div className="err err-float notice" data-testid="ws-moved" role="status">
              <span className="float-text">Its memory and its chats were kept, in {wsMoved}</span>
              <button className="ctrl sm" data-testid="ws-moved-reveal" onClick={() => { revealOnHost(wsMoved).catch((e) => fail(e)); }}>Show in Finder</button>
              <button className="ctrl sm" data-testid="ws-moved-dismiss" onClick={() => setWsMoved(null)}>Dismiss</button>
            </div>
          )}
          {/* One click back from a slip of the wrist — a drag rewrites declared
              state, and the row it moves can land in a collapsed group or a
              hidden tier, i.e. out of sight of the gesture that moved it. */}
          {undo && (
            <div className="err err-float undo">
              {undo.text}
              <button className="undo-btn" onClick={undo.run}>Undo</button>
            </div>
          )}
          {err && (
            <div className="err err-float has-dismiss" title="dismiss" onClick={() => { if (!window.getSelection()?.toString()) setErr(""); }}>
              <span className="float-text">{err}</span>
              <button type="button" className="float-dismiss" aria-label="Dismiss" data-testid="err-dismiss" onClick={() => setErr("")}><Icons.X size={14} /></button>
            </div>
          )}
          {!err && notice && (
            <div className="err err-float notice has-dismiss" title="dismiss" onClick={() => { if (!window.getSelection()?.toString()) setNotice(""); }}>
              <span className="float-text">{notice}</span>
              <button type="button" className="float-dismiss" aria-label="Dismiss" data-testid="notice-dismiss" onClick={() => setNotice("")}><Icons.X size={14} /></button>
            </div>
          )}
          {!err && !notice && planHint && (
            <div className="err err-float notice plan-hint" data-testid="plan-hint">
              <span>{planHint.name} uses worktrees planning — turn it on for this project?</span>
              <button className="ctrl sm" data-testid="plan-hint-on" onClick={async () => {
                const h = planHint;
                setPlanHint(null);
                // Written outright, not through `applyPick`: the user may have
                // picked off in the dialog, and "full equals the default" must
                // not swallow this.
                try { setPlanning(await invoke<PlanningStatus>("set_project_planning", { root: h.root, level: "full", planPath: null, scope: null })); }
                catch (e) { setNotice(`Planning was not turned on: ${String((e as { message?: string })?.message ?? e)}`); }
              }}>Turn on</button>
              <button className="ctrl sm" onClick={() => setPlanHint(null)}>Not now</button>
            </div>
          )}
        </div>
      )}
      {/* The dragged row's label, riding the pointer. Rendered at the app root
          so it is never clipped by the nav's own overflow. */}
      {drag && (
        <div
          className={"drag-ghost" + (drag.target?.kind === "reject" ? " no" : "")}
          style={{ left: drag.x, top: drag.y }}
        >
          {drag.item.kind === "project" ? basename(drag.item.root)
            : drag.item.kind === "workspace" ? (wsById(drag.item.id)?.name ?? "")
            : drag.item.kind === "plan" || drag.item.kind === "idea" || drag.item.kind === "chat" ? drag.item.title
              : nameOf({ slug: drag.item.slug, declared: placeAt(drag.item.repo, drag.item.slug)?.declared })}
          {drag.target?.kind === "reject" && <span className="drag-why">{drag.target.hint}</span>}
          {drag.target?.kind === "tier" && <span className="drag-why">→ {TIER_LABEL[drag.target.lands]}</span>}
          {drag.target?.kind === "ws-add" && <span className="drag-why">→ add to {wsById(drag.target.id)?.name}</span>}
          {drag.target?.kind === "ws-plan" && <span className="drag-why">→ {wsById(drag.target.id)?.name}'s plan</span>}
          {drag.target?.kind === "ws-idea" && <span className="drag-why">→ link to {wsById(drag.target.id)?.name}</span>}
          {drag.target?.kind === "work" && <span className="drag-why">→ “{drag.target.item.title}”'s place</span>}
          {drag.target?.kind === "chat-ref" && <span className="drag-why">→ reference in your message to {drag.target.intoName}</span>}
          {drag.target?.kind === "ws-remove" && <span className="drag-why">→ take out of {wsById(drag.target.id)?.name}</span>}
          {drag.target?.kind === "ws-move" && <span className="drag-why">→ move within {wsById(drag.target.id)?.name}</span>}
          {drag.target?.kind === "mention" && <span className="drag-why">{drag.target.intoPath
            ? (drag.target.token ? "→ reference in your message" : `→ adds “${drag.target.label}” to your message`)
            : drag.target.token ? "→ reference in this session" : `→ types “${drag.target.label}” here`}</span>}
        </div>
      )}

      {sortOpen && <div className="menu-catch" onClick={() => setSortOpen(false)} />}

      {/* Per-project sheet (right-click a project → Project settings…). Keyed by
          root so switching projects remounts it with fresh state; `open` gates
          the render exactly like SettingsSheet's. */}
      <ProjectSheet
        key={projSheet ?? "none"}
        open={!!projSheet}
        root={projSheet ?? ""}
        editorCmd={settings.editor_cmd}
        suggestion={projSheet ? suggest[projSheet] ?? null : null}
        strays={projSheet ? ws?.projects.find((p) => p.root === projSheet)?.snapshot?.strays ?? [] : []}
        onClose={() => { setProjSheet(null); setProjSheetTodo(false); }}
        onReport={takeReport}
        onConfigWritten={(root) => { probeSuggest(root); refresh(); }}
        todoFocus={projSheetTodo}
        health={projSheet ? health[projSheet] ?? null : null}
        agentStatus={projSheet ? agentSetup[projSheet] ?? null : null}
        // Every read the sheet makes lands here, so the header count and the
        // menu agree with the sheet at once. (User skills are machine-wide and
        // live in Settings.)
        onAgentLoaded={(root, st) => setAgentSetup((m) => ({ ...m, [root]: st }))}
        planning={planning}
        onPlanningChanged={setPlanning}
        onOpenPlanningSettings={() => { setProjSheet(null); setProjSheetTodo(false); openSettings({ cat: "projects", focus: "planning" }); }}
        onReviewLane={(root) => { void reviewLane(root); }}
        onOpenLane={openLane}
        onRemoveLane={removeLane}
      />

      {/* Per-place status check (right-click a worktree → Status check…, or the
          topbar ⋯). Keyed by target so switching places remounts it with fresh
          state — ProjectSheet's `key={projSheet ?? "none"}` trick. Mounted here,
          BEFORE the ctx menus, because DOM order is z-order in this tree. */}
      <StatusSheet
        // ⚠ The closed-sentinel is namespaced. ProjectSheet's sibling key is a
        // bare "none", and two siblings keyed "none" is a React duplicate-key
        // error — which it reports as a warning and then punishes by reusing one
        // component's state for the other.
        key={statusSheet ? "status|" + statusSheet.repo + "|" + statusSheet.slug : "status|none"}
        open={!!statusSheet}
        repo={statusSheet?.repo ?? ""}
        slug={statusSheet?.slug ?? ""}
        placeName={statusPlace ? nameOf(statusPlace) : statusSheet?.slug ?? ""}
        onClose={() => setStatusSheet(null)}
        onEnter={() => {
          if (!statusSheet || !statusPlace) return;
          setStatusSheet(null);
          enterPlace(statusSheet.repo, statusPlace);
        }}
        // ⚠ set_lifecycle, never patchDeclared: `lifecycle_effective` is
        // reconciled server-side, so an optimistic patch here would show a label
        // the backend may not agree with. The ctx menu obeys the same rule.
        onLifecycle={(label) => {
          if (!statusSheet) return;
          mutate(invoke("set_lifecycle", { repo: statusSheet.repo, slug: statusSheet.slug, label }));
        }}
        onRemove={() => {
          if (!statusSheet) return;
          const { repo, slug } = statusSheet;
          setStatusSheet(null);
          openRemove(repo, slug);
        }}
        onCopy={copyText}
        declared={statusPlace?.declared ?? null}
        // patchDeclared FIRST, refresh second. `status_report` is a declared
        // field the backend copies through verbatim, so the ⚠ above (which
        // forbids patching `lifecycle`, reconciled server-side) does not apply —
        // and the patch is what stops a `list_workspace` sweep that was already
        // in flight when the backend wrote the store from landing afterwards
        // with pre-write declared state and blanking the report for a poll.
        onReport={(r) => {
          if (!statusSheet) return;
          patchDeclared(statusSheet.repo, statusSheet.slug, { status_report: r });
          refresh();
        }}
      />

      <SettingsSheet open={settingsOpen} at={settingsAt} findToken={settingsFindToken} settings={settings} onResetLayout={resetLayout} onChange={(patch) => {
        updateSettings(patch);
        if (patch.default_provider === "codex") void ensureCodexCli("codex");
      }} onClose={() => setSettingsAt(null)}
        update={upd} cliStale={cliStale} cliMissing={cliMissing} appStale={appStale} onCheckUpdate={checkUpdate} onCatShown={onSettingsCat}
        onShowNotes={showReleaseNotes} onReset={onReset} onOpenProject={openProjectFromSettings}
        repo={sel?.repo ?? ""} onReport={(m) => setNotice(m)} onFail={fail}
        mcpStatus={mcpStatus} onMcpChanged={setMcpStatus}
        mcpOfferPending={!!mcpOffer} onSilenceMcpOffer={() => mcpOffer && silenceOffer(mcpOffer)}
        onCodexMcpChanged={setCodexMcp}
        codexMcpOfferPending={!!codexMcpOffer} onSilenceCodexMcpOffer={() => codexMcpOffer && silenceOffer(codexMcpOffer)}
        onPiMcpChanged={setPiMcp}
        piMcpOfferPending={!!piMcpOffer} onSilencePiMcpOffer={() => piMcpOffer && silenceOffer(piMcpOffer)}
        onKimiMcpChanged={setKimiMcp}
        kimiMcpOfferPending={!!kimiMcpOffer} onSilenceKimiMcpOffer={() => kimiMcpOffer && silenceOffer(kimiMcpOffer)}
        userSkills={userSkills} onUserSkillsChanged={setUserSkills}
        skillsOfferPending={!!skillsOffer} onSilenceSkillsOffer={() => skillsOffer && silenceOffer(skillsOffer)}
        guidance={guidance} onGuidanceChanged={setGuidance}
        guidanceOfferPending={!!guidanceOffer} onSilenceGuidanceOffer={() => guidanceOffer && silenceOffer(guidanceOffer)}
        guidanceChangeOfferPending={!!guidanceChangeOffer} onSilenceGuidanceChangeOffer={() => guidanceChangeOffer && silenceOffer(guidanceChangeOffer)}
        crossProject={crossProject} onCrossProjectChanged={setCrossProject}
        crossProjectOfferPending={!!crossProjectOffer} onSilenceCrossProjectOffer={() => crossProjectOffer && silenceOffer(crossProjectOffer)}
        planning={planning} onPlanningChanged={setPlanning}
        planningOfferPending={!!planningOffer} onSilencePlanningOffer={() => planningOffer && silenceOffer(planningOffer)} />

      {codexInstallPrompt && <CodexInstallDialog onClose={() => setCodexInstallPrompt(false)} onReport={(m) => setNotice(m)} />}
      {agentSwitch && <AgentSwitchSheet pending={agentSwitch} defaultModels={settings.default_models}
        onClose={() => setAgentSwitch(null)} onConfirm={confirmAgentSwitch} onError={fail} />}
      {launchRefused && <LaunchRefusedDialog refused={launchRefused}
        onClose={() => setLaunchRefused(null)}
        onForce={() => {
          const r = launchRefused;
          setLaunchRefused(null);
          if (sel?.repo === r.repo && sel.slug === r.slug) openAgent(r.provider, r.model, { fresh: true, force: true });
        }} />}

      {/* ⌘K quick switcher — a full overlay independent of the nav (works in
          rail-only mode). Gated on switchOpen so it MOUNTS FRESH each open (query
          + highlight reset, autofocus fires). enterPlace bumps termFocus, returning
          focus to the terminal after a pick. */}
      {switchOpen && (
        <QuickSwitch open items={allPlaces} more={switchMore()} rank={activityAt} busyPaths={busyPaths} waitingPaths={waitingPaths} draftPaths={draftPaths}
          onPick={(root, p) => { setSwitchOpen(false); enterPlace(root, p); }}
          onClose={() => setSwitchOpen(false)} />
      )}

      {/* after SettingsSheet: opened from Settings, the notes stack ON TOP of it
          (`.modal-scrim.stacked`, z-index 110 over Settings' 100) */}
      {whatsNew && (
        <WhatsNewModal
          version={whatsNew.version} notes={whatsNew.notes} manual={!!whatsNew.manual}
          offers={offers}
          onTakeOffer={(o) => { updateSettings({ last_seen_version: whatsNew.version }); setWhatsNew(null); takeOffer(o); }}
          onSilenceOffer={silenceOffer}
          onClose={() => { updateSettings({ last_seen_version: whatsNew.version }); setWhatsNew(null); }}
          onError={fail}
        />
      )}
      {newFor && (
        <NewPlaceDialog
          // The draft is part of the identity: a REJECTED create reopens the
          // dialog for the same project, and without it in the key React would
          // reuse the old instance and its now-stale field state. `unborn` is in
          // there for the same reason from the other direction: the branch list
          // is read once per mount, and the one read while the repo had no
          // commits describes a repo that no longer exists the moment its first
          // commit lands under this very dialog.
          key={newFor + "|" + newBase + "|" + (newDraft?.branch ?? "") + "|" + unbornProjects.has(newFor)}
          project={newFor}
          prefix={ws?.projects.find((p) => p.root === newFor)?.snapshot?.prefix ?? ""}
          places={ws?.projects.find((p) => p.root === newFor)?.snapshot?.places ?? []}
          unborn={unbornProjects.has(newFor)}
          initial={newDraft}
          initialBase={newBase}
          choices={newChoose ? ws?.projects.filter((p) => p.ok).map((p) => ({ root: p.root, name: basename(p.root) })) : undefined}
          onPickProject={(root) => { setNewFor(root); setNewBase(""); setNewDraft(null); }}
          defaultProvider={settings.default_provider}
          defaultModels={settings.default_models}
          onCreate={(b, n, ba, provider, model) => createPlace(newFor, b, n, ba, provider, model)}
          onClose={() => { setNewFor(null); setNewBase(""); setNewDraft(null); }}
          onOpenPlace={(slug) => {
            setNewFor(null); setNewBase(""); setNewDraft(null);
            setSel({ repo: newFor, slug });
          }}
          onInitialCommit={createInitialCommit}
          onError={fail}
        />
      )}
      {placeWsPick && sel && (
        <CtxMenu x={placeWsPick.x} y={placeWsPick.y} onClose={() => setPlaceWsPick(null)}>
          <div className="pop-hint">this project's workspaces</div>
          {placeWsAll.map((w) => (
            <button key={w.id} className="pop-item" data-testid="place-ws-pick" data-track="topbar.workspace.pick" data-ws={w.id} onClick={() => { setPlaceWsPick(null); fromWs(sel.repo, sel.slug, w.id); }}>{w.name}</button>
          ))}
        </CtxMenu>
      )}
      {ideasOn && wsOpen && ovHere && workReview && (() => {
        const cur = ovItem(workReview.line);
        return (
          <StartReview
            key={workReview.line}
            item={workReview}
            state={cur?.state}
            at={cur?.at ?? { kind: "none" }}
            snap={ws}
            agent={agentFor(workReview, agentDefaults)}
            readOnly
            start={(brief) => startItem(workReview, cur?.state?.root ?? "", brief)}
            launch={async (root, slug) => {
              const c = launchCall(root, slug, agentFor(workReview, agentDefaults));
              try { return await invoke<CmdResult>(c.cmd, c.args); } finally { void refresh(); }
            }}
            show={(root, slug) => { setWorkReview(null); selectSlug(root, slug); }}
            edit={() => { setWorkReview(null); if (ovHere.plan?.live) openDocHere(ovHere.plan.live, "edit"); }}
            close={() => setWorkReview(null)}
          />
        );
      })()}
      {ideasOn && wsOpen && ovHere && workPick && (
        <PickPlace
          title={`Link a place to “${workPick.title}”`}
          snap={ws}
          root={ovItem(workPick.line)?.state?.root}
          act={(root, slug) => { const w = workPick; setWorkPick(null); void linkPlaceToItem(w, root, slug); }}
          close={() => setWorkPick(null)}
        />
      )}
      {npOpen && (
        <NewProjectDialog
          defaultLocation={defaultLocation}
          seed={npSeed}
          planningDefault={planning?.default}
          busy={npBusy}
          error={npErr}
          into={npInto ? wsById(npInto)?.name : null}
          onBrowse={browseLocation}
          onCreate={createProject}
          onClose={() => { setNpOpen(false); setNpErr(""); }}
        />
      )}
      {addAsk && (
        <AddProjectDialog dir={addAsk.dir} suggested={addAsk.suggested} planningDefault={planning?.default}
          into={addAsk.into ? wsById(addAsk.into)?.name : null} ask={addAsk.ask}
          onAdd={confirmAdd} onClose={() => setAddAsk(null)} />
      )}
      {cloneOpen && (
        <CloneDialog
          defaultParent={defaultLocation}
          seed={cloneSeed}
          planningDefault={planning?.default}
          running={cloneId !== null}
          cancelling={cloneCancelling}
          progress={cloneProg}
          error={cloneErr}
          note={cloneNote}
          into={cloneInto ? wsById(cloneInto)?.name : null}
          onBrowse={browseCloneParent}
          onClone={runClone}
          onCancel={cancelClone}
          onClose={() => setCloneOpen(false)}
        />
      )}
      {hubsOpen && (
        <HubsDashboard
          dash={hubDash}
          loading={hubLoading}
          error={hubErr}
          sel={hubSel}
          onSel={(n, on) => setHubSel((m) => { const x = new Set(m); if (on) x.add(n); else x.delete(n); return x; })}
          onChoose={chooseHubs}
          onForget={forgetHub}
          onPush={(items) => openBatch("push", items)}
          onPull={(items) => openBatch("pull", items)}
          onImport={importFromHub}
          onClose={() => setHubsOpen(false)}
        />
      )}
      {batch && (
        <BatchSyncModal
          dir={batch.dir}
          items={batch.items}
          dash={hubDash}
          jobs={batchJobList}
          pushHubs={batch.pushHubs}
          onPushHubs={(ids) => setBatch({ ...batch, pushHubs: ids })}
          pullFrom={batch.pullFrom}
          onPullFrom={(n, h) => setBatch({ ...batch, pullFrom: { ...batch.pullFrom, [n]: h } })}
          rows={batchRows}
          loading={batchLoading}
          busy={batchBusy}
          states={batchStates}
          done={batchDone}
          error={batchErr}
          sessions={settings.sync_with_sessions}
          onSessions={(on) => updateSettings({ sync_with_sessions: on })}
          onConfirm={confirmBatch}
          onClose={closeBatch}
        />
      )}
      {sync && (
        <SyncModal
          dir={sync.dir}
          project={sync.adopt ? sync.adopt.name : basename(sync.root)}
          adopt={sync.adopt}
          dash={hubDash}
          hubId={sync.hub}
          onHub={changeSyncHub}
          onMulti={(ids) => { const root = sync.root; closeSync(); openBatch("push", [{ name: basename(root), repo: root }], ids, false); }}
          preview={syncPrev}
          loading={syncLoading}
          busy={syncBusy}
          error={syncErr}
          live={syncLive}
          done={syncDone}
          sessions={settings.sync_with_sessions}
          onSessions={(on) => updateSettings({ sync_with_sessions: on })}
          install={syncInstall}
          onInstall={setSyncInstall}
          progress={syncProg}
          onConfirm={confirmSync}
          onClose={closeSync}
        />
      )}
      {/* Looked up per render, not captured when the dialog opened: the 3s
          refresh swaps every Place, and a stale one would let the dialog claim
          "4 uncommitted files" about a tree that has since been committed. If
          the place vanishes from a snapshot that DID list its project (removed
          on another machine, or by the CLI), the effect above closes it out. */}
      {rm && rmPlace && (
        <RemoveDialog
          place={rmPlace}
          busy={rmBusy}
          error={rmErr}
          onConfirm={doRemove}
          onClose={() => { setRm(null); setRmErr(""); }}
        />
      )}
      {rmProj && (
        <RemoveProjectDialog
          name={rmProj.name}
          root={rmProj.root}
          sessions={rmProj.sessions}
          busy={rmProjBusy}
          error={rmProjErr}
          onClose={() => { setRmProj(null); setRmProjErr(""); }}
          onKeep={() => { const root = rmProj.root; setRmProj(null); void removeProject(root); }}
          onCloseAll={() => void closeAndRemoveProject()}
        />
      )}
      {menu && <div className="menu-catch" onClick={closeMenu} />}

      {/* ── right-click: ‹ / › history list ── */}
      {navMenu && (
        <CtxMenu x={navMenu.x} y={navMenu.y} onClose={() => setNavMenu(null)}>
          <div className="pop-hint">{navMenu.dir < 0 ? "back" : "forward"}</div>
          {reachableNav(hist, navMenu.dir, navAlive).slice(0, NAV_MENU_MAX).map((i) => (
            <button key={i} className="pop-item" data-testid="nav-menu-item"
              onClick={() => { setNavMenu(null); navGo(i); }}>
              {labelNav(hist.entries[i], navName, wsNavName, chatNavName, (id) => ideaDocs.find((d) => d.id === id)?.title ?? null)}
            </button>
          ))}
        </CtxMenu>
      )}
      {/* ── right-click: place ── */}
      {ctx?.kind === "place" && ctxPlace && (
        <CtxMenu x={ctx.x} y={ctx.y} onClose={closeCtx}>
          <div className="pop-hint">{ctxPlace.is_main ? "◆ main" : ctxPlace.slug}</div>
          <button className="pop-item" onClick={() => { if (ctxCard.current !== undefined) fromWs(ctx.repo, ctxPlace.slug, ctxCard.current); enterPlace(ctx.repo, ctxPlace); }}>Enter <Icons.ChevronRight size={12} /></button>
          <button className="pop-item" data-testid="ctx-rename" data-track="nav.row.rename"
            onClick={() => { const r = ctx.repo, sl = ctxPlace.slug, g = ctxGhost.current; closeCtx(); renamePlace(r, sl, g); }}>Rename…</button>
          {ctxPlace.declared?.title && (
            <button className="pop-item" data-testid="ctx-clear-name" data-track="nav.row.clear_name"
              onClick={() => { closeCtx(); setTitle(ctx.repo, ctxPlace.slug, ""); }}>Clear name</button>
          )}
          <button className="pop-item" data-testid="ctx-disk" onClick={() => openDisk({ kind: "place", repo: ctx.repo, slug: ctxPlace.slug })}>Disk usage</button>
          {groupChatOn && shareStart(ctx.repo, ctxPlace.slug) && (
            <button className="pop-item" data-testid="ctx-share" data-track="ctx-share" onClick={() => { const r = ctx.repo, sl = ctxPlace.slug; closeCtx(); openShareDialog(r, sl); }}>Share this session…</button>
          )}
          {(() => {
            const agents = liveAgents(agentsOf(ctxPlace));
            return agents.length === 1 ? (
              <button className="pop-item" data-testid="ctx-switch-agent" data-track="nav.row.switch_agent"
                onClick={() => { closeCtx(); openSwitch(agents[0], ctx.repo, ctxPlace); }}>Switch agent…</button>
            ) : null;
          })()}
          {!ctxPlace.tmux_session.up && ctxPlace.claude_session_present && (
            settings.ai_auto_resume ? (
              <button className="pop-item" onClick={() => { if (ctxCard.current !== undefined) fromWs(ctx.repo, ctxPlace.slug, ctxCard.current); enterPlace(ctx.repo, ctxPlace, { fresh: true }); }}>Open fresh (skip resume)</button>
            ) : (
              <button className="pop-item" onClick={() => { if (ctxCard.current !== undefined) fromWs(ctx.repo, ctxPlace.slug, ctxCard.current); enterPlace(ctx.repo, ctxPlace, { fresh: false }); }}>Open with resume</button>
            )
          )}
          {ctxPlace.tmux_session.up && (
            <>
              {confirmRm === closeCtxKey(ctx.repo, ctxPlace.slug) ? (
                <button className="pop-item danger armed" data-track="place.close.confirm" onClick={() => closeSession(ctx.repo, ctxPlace.slug)}>
                  Kill {closeSess} — whole session?
                </button>
              ) : (
                <button className="pop-item" data-track="nav.row.close_session" onClick={() => closeSession(ctx.repo, ctxPlace.slug)}>Close session</button>
              )}
              <button className="pop-item" onClick={() => copyText(`tmux attach -t ${shq(ctxPlace.tmux_session.name)}`)}>Copy attach command</button>
              {settings.terminal_cmd.trim() && (
                <button className="pop-item" {...hostOnly("Open in terminal")} onClick={() => {
                  const session = ctxPlace.tmux_session.name;
                  closeCtx();
                  invoke("open_terminal", { cmd: settings.terminal_cmd, session }).catch((e) => fail(e));
                }}>Open in terminal app</button>
              )}
            </>
          )}
          <div className="ctx-sep" />
          <button className="pop-item" data-track="nav.row.pin"
            onClick={() => { closeCtx(); togglePin(ctx.repo, ctxPlace); }}>
            {ctxPlace.declared?.pinned ? "★ Unpin" : "☆ Pin"}
          </button>
          {!ctxPlace.is_main && (
            <>
              <div className="pop-hint">lifecycle</div>
              <div className="ctx-life">
                {SETTABLE.map((s) => (
                  <button key={s.value} className={ctxPlace.declared?.lifecycle === s.value ? "on" : ""}
                    onClick={() => { closeCtx(); mutate(invoke("set_lifecycle", { repo: ctx.repo, slug: ctxPlace.slug, label: s.value })); }}>
                    {s.label}
                  </button>
                ))}
              </div>
              {(() => {
                // Where this lane is drawn (lane-children §8). Display only:
                // its starter and its reports stay as they are.
                const lin = ctxPlace.lineage;
                const below = drawnBelow(ctx.repo, ctxPlace.slug);
                const under = (ws?.projects.find((v) => v.root === ctx.repo)?.snapshot?.places ?? [])
                  .filter((p) => !p.is_main && p.slug !== ctxPlace.slug && p.slug !== lin?.parent && !below.has(p.slug))
                  .sort((a, b) => nameOf(a).localeCompare(nameOf(b)));
                // Back where its own line draws it: the lane it was handed to on
                // a removal, else its starter (core's `first_holding` order).
                const own = lin?.starter && "place" in lin.starter && !lin.starter.project && !lin.starter.chat && !lin.starter.removed ? lin.starter.place : null;
                const home = lin?.handed_to ? lin.handed_to.place : own;
                const starter = home && home !== "(main)" ? home : null;
                return (
                  <>
                    <div className="pop-hint">drawn under</div>
                    {lin?.parent && (
                      <button className="pop-item" data-testid="ctx-lane-top" onClick={() => moveLane(ctx.repo, ctxPlace.slug, "(main)")}>Move to top level</button>
                    )}
                    {under.length > 0 && (
                      <SubMenu label="Move under…" testId="ctx-lane-under" track="nav.row.lane.under">
                        {under.map((p) => (
                          <button key={p.slug} className="pop-item" data-testid={`ctx-lane-under|${p.slug}`}
                            onClick={() => moveLane(ctx.repo, ctxPlace.slug, p.slug)}>{nameOf(p)}</button>
                        ))}
                      </SubMenu>
                    )}
                    {ctxPlace.declared?.under && (
                      <button className="pop-item" data-testid="ctx-lane-reset" onClick={() => moveLane(ctx.repo, ctxPlace.slug, null)}>
                        {starter ? `Back under ${starter}` : "Back to its starter"}
                      </button>
                    )}
                  </>
                );
              })()}
              <div className="ctx-sep" />
              {ctxPlace.branch && (
                <button className="pop-item" onClick={() => newFromBranch(ctx.repo, ctxPlace.branch!)}>New worktree off {ctxPlace.branch}…</button>
              )}
            </>
          )}
          {/* ⚠ Deliberately OUTSIDE the !is_main block above: `(main)` gets a
              status check too. The CLI accepts it, and main is the one place
              where `behind` is a real "you need to pull" rather than noise.
              Dropped only when the check is ALREADY on screen for this exact
              place — the item would open a sheet over a second copy of it.
              That is narrower than "session-less", and the difference is the
              whole point: right-click does NOT select (placeCtx), and this same
              menu backs the Home briefing's resume rows, where there is no
              inline panel at all and the row's left-click ENTERS the place. A
              blanket gate would have taken the check away at exactly the
              "should I resume this?" moment it exists for. */}
          {!(!ctxPlace.tmux_session.up && !!selected && sel?.repo === ctx.repo && selected.slug === ctxPlace.slug) && (
            <button className="pop-item" data-testid="ctx-status" data-track="ctx-status"
              onClick={() => openStatus(ctx.repo, ctxPlace.slug)}>Status check…</button>
          )}
          <button className="pop-item" data-track="nav.row.remote" onClick={() => openRemote(ctx.repo, ctxPlace)}>Open on {remoteHostLabel(remoteBase[ctx.repo])}</button>
          <button className="pop-item" {...hostOnly("Reveal in Finder")} onClick={() => revealPlace(ctxPlace.path)}>Reveal in Finder</button>
          <button className="pop-item" {...hostOnly("Open in editor")} onClick={() => editIn(ctxPlace.path)}>Open in editor</button>
          <button className="pop-item" data-testid="ctx-copy-path" data-track="nav.row.copy_path" onClick={() => copyText(ctxPlace.path)}>Copy path</button>
          {ctxPlace.branch && <button className="pop-item" onClick={() => copyText(ctxPlace.branch!)}>Copy branch</button>}
          {!ctxPlace.is_main && (
            <>
              <div className="ctx-sep" />
              <button className="pop-item danger" data-testid="ctx-remove" data-track="ctx-remove"
                onClick={() => openRemove(ctx.repo, ctxPlace.slug)}>
                Remove worktree…
              </button>
            </>
          )}
        </CtxMenu>
      )}

      {/* ── the nav footer's add menu (opens upward: CtxMenu clamps it in) ── */}
      {ctx?.kind === "add" && (
        <CtxMenu x={ctx.x} y={ctx.y} onClose={closeCtx}>
          <div className="pop-hint">add a project</div>
          {/* Each item closes the menu FIRST: the folder dialog is native and
              modal, and a popover left open under it is still open when it
              returns (closeMenu discipline). */}
          <button className="pop-item" data-testid="add-new"
            onClick={() => openNewProject()}>New project…</button>
          <button className="pop-item" data-testid="add-existing" {...hostOnly("Choosing a folder")}
            onClick={() => { closeCtx(); addProject(); }}>Add existing…</button>
          <button className="pop-item" data-testid="add-clone"
            onClick={() => openClone()}>Clone from URL…</button>
          <button className="pop-item" data-testid="add-hubs"
            onClick={openHubs}>Hubs…</button>
        </CtxMenu>
      )}

      {/* ── the ⇄ popover (anchored to the project header's mini button) ── */}
      {ctx?.kind === "sync" && (
        <CtxMenu x={ctx.x} y={ctx.y} onClose={closeCtx}>
          <SyncPopover status={syncStatus[ctx.root]} root={ctx.root} onOpen={openSync} onHubs={openHubs} />
        </CtxMenu>
      )}

      {/* ── right-click: project ── */}
      {ctx?.kind === "project" && (() => {
        const pv = ws?.projects.find((v) => v.root === ctx.root);
        const main = pv?.snapshot?.places.find((p) => p.is_main) ?? null;
        return (
          <CtxMenu x={ctx.x} y={ctx.y} onClose={closeCtx}>
            <div className="pop-hint">{basename(ctx.root)}</div>
            {pv && <button className="pop-item" onClick={() => { closeCtx(); openNewForm(ctx.root, ""); }}>New worktree…</button>}
            {main && <button className="pop-item" onClick={() => enterPlace(ctx.root, main)}>Enter main ▸</button>}
            {pv?.ok && <button className="pop-item" data-testid="proj-disk" onClick={() => openDisk({ kind: "project", root: ctx.root })}>Disk usage</button>}
            {pv?.ok && (
              <button className="pop-item" onClick={() => { closeCtx(); mutate(invoke("fetch_origin", { root: ctx.root })); }}>Fetch origin</button>
            )}
            {pv?.ok && <SyncMenuItems status={syncStatus[ctx.root]} root={ctx.root} onOpen={openSync} />}
            {pv?.ok && (() => {
              // "Repair / upgrade…": everything a button can change here —
              // doctor findings PLUS the agent-setup items the Fix PR carries
              // (`projectTodos`). Offered only when there is something, or for
              // an uncounted row that still needs this sheet (`needsRepair`: a
              // doctor that could not run, rules to apply or update) — those
              // show the item with no number.
              const todos = projectTodos(health[ctx.root], agentSetup[ctx.root]);
              if (!needsRepair(todos)) return null;
              const n = todoCount(todos);
              return (
                <button className="pop-item" data-testid="proj-repair" onClick={() => openRepair(ctx.root)}>
                  Repair / upgrade…
                  {n > 0 && <span className="todo-count"><span className="todo-dot warn" />{n}</span>}
                </button>
              );
            })()}
            {pv?.ok && (() => {
              // "Project settings…" keeps doctor's WHOLE count (`issueCount`),
              // what the sheet's Health tag says. Repair's number above is a
              // different question — what a button can clear: the relink /
              // re-seed / provision share of those findings (`remedies`), plus
              // the agent-setup items. So the two differ both ways, by the
              // findings only an edit clears and by the agent setup; both read
              // the same `health`, so neither can be stale against the other.
              // The badge is the SHEET's count (issueCount), not the row-glyph set:
              // those two answer different questions, and a placeless finding used
              // to make them disagree with no way to tell which was lying. When the
              // last run couldn't produce a report at all, the count is not a fact
              // — say so instead of showing a number.
              const h = health[ctx.root];
              return (
                <button className="pop-item" onClick={() => { closeCtx(); setProjSheetTodo(false); setProjSheet(ctx.root); }}>
                  Project settings…
                  {h?.error
                    ? <span className="upd-tag warn" title={h.error}>unchecked</span>
                    : (h?.issues ?? 0) > 0
                      ? <span className="upd-tag warn" title="findings from the last doctor run">{h!.issues}</span>
                      : null}
                </button>
              );
            })()}
            <div className="ctx-sep" />
            {/* The repo HOME, not main's tree: the project is the repo. Shown
                even before the remote has been read (the click reads it), and
                the click reports "no origin" — the place menu's contract. */}
            {pv?.ok && (
              <button className="pop-item" data-testid="proj-remote" onClick={() => openRemote(ctx.root, null)}>
                Open on {remoteHostLabel(remoteBase[ctx.root])}
              </button>
            )}
            <button className="pop-item" onClick={() => copyText(ctx.root)}>Copy path</button>
            <button className="pop-item" {...hostOnly("Reveal in Finder")} onClick={() => revealPlace(ctx.root)}>Reveal in Finder</button>
            <button className="pop-item" {...hostOnly("Open in editor")} onClick={() => editIn(ctx.root)}>Open in editor</button>
            {wsList && (
              <>
                <div className="ctx-sep" />
                {/* The drags' twins (`workspaces.ts`): add opens the list of
                    workspaces that do not hold it yet; remove takes it out of
                    the workspace this row is under, never the registry. */}
                {pv?.ok && (() => {
                  const can = addableTo(wsList, ctx.root);
                  const root = ctx.root;
                  return (
                    <SubMenu label="Add to workspace" testId="ctx-ws-add" track="nav.project.ws.add">
                      <div className="pop-hint">add {basename(root)} to</div>
                      {can.map((w) => (
                        <button key={w.id} className="pop-item" data-testid="ws-add-item" data-track="nav.project.ws.add.item"
                          onClick={() => { closeCtx(); wsAddProject(w.id, root); }}>
                          <Icons.Layers size={12} /> {w.name}
                        </button>
                      ))}
                      {can.length === 0 && (wsList?.workspaces.length ?? 0) > 0 && <div className="pop-hint">already in every workspace</div>}
                      <div className="ctx-sep" />
                      <button className="pop-item" data-testid="ws-add-new" data-track="nav.project.ws.add.new"
                        onClick={() => startNewWorkspace(root)}>New workspace…</button>
                    </SubMenu>
                  );
                })()}
                {ctx.ws && (
                  <button className="pop-item" data-testid="ctx-ws-remove" data-track="nav.project.ws.remove"
                    onClick={() => { const { ws: id, root } = ctx; closeCtx(); if (id) wsRemoveProject(id, root); }}>
                    Remove from workspace
                  </button>
                )}
                {ctx.ws && (() => {
                  const w = wsById(ctx.ws);
                  const up = w ? rootsStepped(w, ctx.root, -1) : null;
                  const down = w ? rootsStepped(w, ctx.root, 1) : null;
                  const id = ctx.ws;
                  return (
                    <>
                      <button className="pop-item" data-testid="ctx-ws-proj-up" data-track="nav.project.ws.up" disabled={!up}
                        onClick={() => { closeCtx(); if (id) wsSetOrder(id, up); }}>Move up</button>
                      <button className="pop-item" data-testid="ctx-ws-proj-down" data-track="nav.project.ws.down" disabled={!down}
                        onClick={() => { closeCtx(); if (id) wsSetOrder(id, down); }}>Move down</button>
                    </>
                  );
                })()}
              </>
            )}
            {pv && (
              <>
                <div className="ctx-sep" />
                <button
                  className={"pop-item danger" + (confirmRm === `proj|${ctx.root}` ? " armed" : "")}
                  onClick={() => removeProjectCtx(ctx.root)}
                >
                  {confirmRm === `proj|${ctx.root}` ? "Confirm remove?" : "Remove from All projects"}
                </button>
              </>
            )}
          </CtxMenu>
        );
      })()}
      {/* ── a named workspace's menu ── */}
      {ctx?.kind === "ws" && (() => {
        const ids = (wsList?.workspaces ?? []).map((w) => w.id);
        const w = wsById(ctx.id);
        if (!w) return null;
        const up = idsStepped(ids, w.id, -1);
        const down = idsStepped(ids, w.id, 1);
        const armed = confirmRm === `ws|${w.id}`;
        const addable = projectsAddable(w, (ws?.projects ?? []).filter((p) => p.ok).map((p) => p.root));
        return (
          <CtxMenu x={ctx.x} y={ctx.y} onClose={closeCtx}>
            <div className="pop-hint">{w.name}</div>
            {frameOn && (
              <button className="pop-item" data-testid="ws-overview-open" data-track="nav.workspace.overview"
                onClick={() => { closeCtx(); openWsOverview(w.id); }}>Overview</button>
            )}
            {/* Every way a project arrives, each ending with it IN this
                workspace: one already registered (the list), or the nav
                footer's three acts with this workspace as their continuation
                (`wsArrive`). Hubs… stays in the footer: a hub import is not
                one project. */}
            {w.projects.length > 0 && (
              <button className="pop-item" data-testid="ws-disk" onClick={() => openDisk({ kind: "workspace", id: w.id })}>Disk usage</button>
            )}
            <SubMenu label="Add project" testId="ws-add-project" track="nav.workspace.add">
              <div className="pop-hint">add to {w.name}</div>
              {addable.map((root) => (
                <button key={root} className="pop-item" data-testid="ws-projects-item" data-track="nav.workspace.add.item"
                  title={root} onClick={() => { const id = w.id; closeCtx(); wsAddProject(id, root); }}>
                  {basename(root)}
                </button>
              ))}
              {addable.length === 0 && (
                <button className="pop-item" data-testid="ws-projects-none" disabled>every project is in it</button>
              )}
            </SubMenu>
            <button className="pop-item" data-testid="ws-add-new-project" data-track="nav.workspace.add.new"
              onClick={() => openNewProject(w.id)}>New project…</button>
            <button className="pop-item" data-testid="ws-add-existing" data-track="nav.workspace.add.existing"
              {...hostOnly("Choosing a folder")}
              onClick={() => { closeCtx(); addProject(w.id); }}>Add existing…</button>
            <button className="pop-item" data-testid="ws-add-clone" data-track="nav.workspace.add.clone"
              onClick={() => openClone(w.id)}>Clone from URL…</button>
            <div className="ctx-sep" />
            <button className="pop-item" data-testid="ws-rename" data-track="nav.workspace.rename"
              onClick={() => { closeCtx(); setWsNaming(w.id); }}>Rename…</button>
            {/* The card's color, from the themes' own palette (WS_COLORS). */}
            <SubMenu label="Color" testId="ws-color" track="nav.workspace.color">
              <button className="pop-item" data-testid="ws-color-item" data-color="" data-track="nav.workspace.color.item"
                title="the theme's accent" onClick={() => { const id = w.id; closeCtx(); wsSetColor(id, null); }}>
                <span className="check">{!wsColorOf(w) && <Icons.Check size={12} />}</span>
                <span className="ws-swatch" /> Default
              </button>
              {WS_COLORS.map((c) => (
                <button key={c.id} className="pop-item" data-testid="ws-color-item" data-color={c.id} data-track="nav.workspace.color.item"
                  onClick={() => { const id = w.id; closeCtx(); wsSetColor(id, c.id); }}>
                  <span className="check">{wsColorOf(w) === c.id && <Icons.Check size={12} />}</span>
                  <span className="ws-swatch" style={{ "--sw": `var(--hue-${c.id})` } as React.CSSProperties} /> {c.label}
                </button>
              ))}
            </SubMenu>
            <button className="pop-item" data-testid="ws-move-up" data-track="nav.workspace.up" disabled={!up}
              onClick={() => { closeCtx(); if (up) wsReorder(up); }}>Move up</button>
            <button className="pop-item" data-testid="ws-move-down" data-track="nav.workspace.down" disabled={!down}
              onClick={() => { closeCtx(); if (down) wsReorder(down); }}>Move down</button>
            <div className="ctx-sep" />
            <button
              className={"pop-item danger" + (armed ? " armed" : "")}
              data-testid="ws-remove" data-track="nav.workspace.remove"
              title="removes the workspace only — its projects, places and branches stay"
              onClick={() => wsRemove(w.id)}
            >{armed ? "Confirm remove?" : "Remove workspace"}</button>
          </CtxMenu>
        );
      })()}
    </div>
    {/* The window-wide host: under rail, sidebar, terminal and dock alike, so it
        survives ⌘B and is the only placement that is also there on Home. It
        also carries the status chip and the remote-access notice wherever the
        footer does not (`statusChipHost`, `remoteNoticeHost`). Nothing to
        carry, no row — an empty 26px band would be worse than no band. */}
    {bubble && !settingsOpen && (
      <UpdateBubble
        items={bubble.items} releaseTag={bubble.releaseTag} appVersion={upd?.app_version} cliVersion={upd?.cli_version}
        appStale={appStale} cliStale={cliStale} anchor={gearEl} side={mirrored ? "right" : "left"}
        onUpdate={() => openSettings({ cat: "updates" })}
        onNotes={() => { if (bubble.releaseTag) openUrl(`${RELEASES_URL}/tag/${bubble.releaseTag}`).catch(fail); }}
        onDismiss={() => dismissBubble(bubble.key)}
      />
    )}
    {((settings.usage_place === "strip" && usage.info) || statusChipHost === "strip" || remoteNoticeHost === "strip") && (
      <div className="usage-strip">
        {settings.usage_place === "strip" && usage.info && (
          <UsageMeter info={usage.info} nowSec={usage.nowSec} shape="line" side="up" />
        )}
        {((statusChipHost === "strip" && claudeStatus) || remoteNoticeHost === "strip") && (
          <span className="bar-end">
            {statusChipHost === "strip" && claudeStatus && (
              <StatusChip info={claudeStatus} side="up" onError={fail} />
            )}
            {remoteNoticeHost === "strip" && remoteNotice && <RemoteNotice st={remoteNotice} />}
          </span>
        )}
      </div>
    )}
    </div>
  );
}

export default App;
