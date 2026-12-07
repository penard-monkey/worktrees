import { useState } from "react";
import type { IdeaTalk } from "../ideas/IdeaChat";
import type { Quote } from "../ideas/ideaquote";
import type { WsList } from "../workspaces";
import type { HandDoc } from "../doc/handoff";
import { ideaHand } from "../doc/source";
import type { IdeaActsHost } from "../ideas/useIdeaActs";
import { IdeaView } from "../ideas/IdeaView";
import type { MainDoc } from "./model";
import { type Workspace } from "../workbench/model";

import { Place, basename, ago } from "../workbench/model";

import { revealOnHost } from "../onhost";

import * as Icons from "../icons";

import { type WsTab } from "../navHistory";

import { type WsDef } from "../workspaces";


import { NoMemory, WorkspaceOverview, type DocLite, type WsParts } from "../WorkspaceOverview";
import { WorkspaceFrame } from "../WorkspaceFrame";
import { ChatLines, ChatsTab, type ChatActsHost } from "../WorkspaceChat";
import { IdeaConvLines, IdeaConvSection } from "../IdeaConv";
import { ProjectRequestsCard, type ProjReq } from "../ProjectRequests";
import { ideaConvMatches, ideaNavRows, type IdeaConvRow } from "../ideaconvs";

import { keepFiles, MemoryCard, MemoryFiles, MemoryHistory, MemoryPreview, MemoryStrips, MemoryUnread } from "../WorkspaceMemory";

import { longIndex, memoryPicks, sizeWords, trailStart, trailStep, type Trail } from "../wsmemory";
import { memoryDocs, type MemoryView } from "../doc/memory";
import { linkTo } from "../doc/memorypath";
import { navRows, tidyBar, type ChatPick } from "../wschats";
import { attentionOf } from "../wsview";

import { MainDocument, type MainDocApi } from "../doc/MainDocument";
import { sameDoc, type DocTarget } from "../doc/source";

import { type DiskScope } from "../diskmodel";

export type WorkspaceContentProps = {
  ideaActions: IdeaActsHost;
  ideaShown: boolean;
  ideaOpen: string | null;
  ideaTalk: IdeaTalk | null;
  setIdeaTalk: React.Dispatch<React.SetStateAction<IdeaTalk | null>>;
  talk(start: boolean): void;
  conversationRemoved(id: string, conv: string): void;
  ideaChatPrefs: { dockSide: "left" | "right"; terminalCmd: string; uiRem: number; gen: number };
  wsList: WsList | null;
  navButtons: React.ReactNode;
  showIdea: (id: string, startIn?: "edit" | "title", conv?: string, follow?: boolean) => Promise<boolean>;
  openWsOverview: (id: string) => void;
  setIdeaHistory: React.Dispatch<React.SetStateAction<number>>;
  ideasTick: number;
  floatHand: (doc: HandDoc | null) => Promise<string | null>;
  setIdeaOpen: React.Dispatch<React.SetStateAction<string | null>>;
  ideaHistory: number;

  wsShown: WsDef | null;
  mainDoc: MainDoc | null;
  diskOpen: DiskScope | null;
  workspaceLabel: { id: string; name: string; color: "blue" | "purple" | "green" | "amber" | "orange" | "red" | "teal" | "gray" | null; counts: string; } | null;
  wsTabNow: WsTab;
  wsDock: string | null;
  dockShown: boolean;
  wsTerminal: boolean;
  workspaceDockBody: HTMLDivElement | null;
  wsMiddle: React.JSX.Element | null;
  startChat: (id: string, tidy?: boolean, pick?: ChatPick) => Promise<void>;
  wsChatsOn: boolean;
  wsChats: import("../useWsChats").WsChatsLive;
  ideaConvs: import("../ideaconvs").IdeaConvsLive;
  openMemory: (id: string, path: string | null) => undefined;
  wsChat: Record<string, string | null>;
  wsStart: { ws: string; why: string | null; tidy?: boolean; } | null;
  openChat: (id: string, conv: string) => undefined;
  chatActsHost: (id: string) => ChatActsHost;
  chatMore: (id: string, testid: string) => React.JSX.Element;
  openIdeaConv: (r: IdeaConvRow) => void;
  wsParts: WsParts;
  ideasOn: boolean;
  docStuck: string | null;
  wsById: (id: string) => WsDef | null;
  showWs: (id: string, tab: WsTab, o?: { doc?: string; startIn?: "edit" | "title"; here?: boolean; chat?: string | null; dock?: "keep" | "panel" | "terminal"; }) => Promise<boolean>;
  wsMem: import("../useWsMemory").WsMemoryLive;
  memView: MemoryView | undefined;
  makeMemory: (id: string) => Promise<void>;
  memBusy: boolean;
  docSaved: (id: string) => Promise<boolean>;
  chatNavName: (id: string, conv: string) => string | null;
  showChange: (id: string, commit: string | null) => Promise<void>;
  followDoc: (to: DocTarget) => void;
  projReqs: { rows: ProjReq[]; refresh: () => Promise<void>; };
  /** Every pending request, from serve's push. */
  pendingReqs: { rows: ProjReq[] };
  reqBusy: string | null;
  reviewRequest: (r: ProjReq) => Promise<void>;
  approveRequest: (r: ProjReq) => Promise<void>;
  declineRequest: (r: ProjReq) => Promise<void>;
  addRequestMember: (r: ProjReq) => Promise<void>;
  ws: Workspace | null;
  activityOf: (p: Place) => "busy" | "waiting" | "";
  wsRemoveProject: (id: string, root: string) => void;
  wsMenuAt: (e: React.MouseEvent, id: string) => void;
  madeHere: boolean;
  anyIdea: boolean;
  showWsRef: React.RefObject<(id: string, tab: WsTab, o?: { doc?: string; startIn?: "edit" | "title"; here?: boolean; chat?: string | null; dock?: "keep" | "panel" | "terminal"; }) => Promise<boolean>>;
  memPath: (id: string) => string;
  memFile: import("../doc/memory").MemoryFile | null;
  fail: (e: unknown) => void;
  floated: (DocTarget & { title: string; }) | null;
  tabDoc: (id: string, tab: WsTab, pick?: string) => DocTarget | null;
  floatDoc: (to: DocTarget, ws: { id: string; name: string; } | null) => Promise<string | null>;
  setNotice: React.Dispatch<React.SetStateAction<string>>;
  ideaDocs: DocLite[];
  wsPick: Record<string, string>;
  docShown: boolean;
  mainDocApi: React.RefObject<MainDocApi | null>;
  setMainDoc: React.Dispatch<React.SetStateAction<MainDoc | null>>;
  setWsPick: React.Dispatch<React.SetStateAction<Record<string, string>>>;
  docBefore: React.RefObject<MainDoc | null>;
  setWsOpen: React.Dispatch<React.SetStateAction<string | null>>;
  setWsTab: React.Dispatch<React.SetStateAction<WsTab>>;
  setDocStuck: React.Dispatch<React.SetStateAction<string | null>>;
  docWaits: React.RefObject<string | null>;
  setFloated: React.Dispatch<React.SetStateAction<(DocTarget & { title: string; }) | null>>;
  landedHere: (to: DocTarget, ok: boolean) => void;
  memShut: number;
  setMemHistOpen: React.Dispatch<React.SetStateAction<boolean>>;
  wsTrail: Record<string, Trail>;
  stepTrail: (id: string, by: -1 | 1) => Promise<void>;
  memLinkNote: (from: string, href: string) => string | null;
  memAt: { ws: string; commit: string | null; n: number; } | null;
  setMemAt: React.Dispatch<React.SetStateAction<{ ws: string; commit: string | null; n: number; } | null>>;
  setMemHistAt: React.Dispatch<React.SetStateAction<string | null>>;
  setMemGone: React.Dispatch<React.SetStateAction<ReadonlySet<string>>>;
  memHeard: ReadonlySet<string>;
  setMemHeard: React.Dispatch<React.SetStateAction<ReadonlySet<string>>>;
  memUnder: { ws: string; name: string; before: string; after: string; } | null;
  setMemUnder: React.Dispatch<React.SetStateAction<{ ws: string; name: string; before: string; after: string; } | null>>;
};
export function WorkspaceContent({
  ideaActions, ideaShown,
  ideaOpen,
  ideaTalk, setIdeaTalk, talk, conversationRemoved, ideaChatPrefs,
  wsList,
  navButtons,
  showIdea,
  openWsOverview,
  setIdeaHistory,
  ideasTick,
  floatHand,
  setIdeaOpen,
  ideaHistory,

  wsShown,
  mainDoc,
  diskOpen,
  workspaceLabel,
  wsTabNow,
  wsDock,
  dockShown,
  wsTerminal,
  workspaceDockBody,
  wsMiddle,
  startChat,
  wsChatsOn,
  wsChats,
  ideaConvs,
  openMemory,
  wsChat,
  wsStart,
  openChat,
  chatActsHost,
  chatMore,
  openIdeaConv,
  wsParts,
  ideasOn,
  docStuck,
  wsById,
  showWs,
  wsMem,
  memView,
  makeMemory,
  memBusy,
  docSaved,
  chatNavName,
  showChange,
  followDoc,
  projReqs,
  reqBusy,
  reviewRequest,
  approveRequest,
  pendingReqs,
  declineRequest,
  addRequestMember,
  ws,
  activityOf,
  wsRemoveProject,
  wsMenuAt,
  madeHere,
  anyIdea,
  showWsRef,
  memPath,
  memFile,
  fail,
  floated,
  tabDoc,
  floatDoc,
  setNotice,
  ideaDocs,
  wsPick,
  docShown,
  mainDocApi,
  setMainDoc,
  setWsPick,
  docBefore,
  setWsOpen,
  setWsTab,
  setDocStuck,
  docWaits,
  setFloated,
  landedHere,
  memShut,
  setMemHistOpen,
  wsTrail,
  stepTrail,
  memLinkNote,
  memAt,
  setMemAt,
  setMemHistAt,
  setMemGone,
  memHeard,
  setMemHeard,
  memUnder,
  setMemUnder,
}: WorkspaceContentProps) {
  const [quote, setQuote] = useState<Quote | null>(null);
  return (wsShown || mainDoc || ideaShown) && (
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
                      chats: wsChatsOn ? wsChats.rows(wsShown.id).filter((x) => x.state === "waiting" || x.state === "fold-failed").map((x) => ({ conv: x.chat.id, title: x.chat.title, failed: x.state === "fold-failed" })) : [],
                    })}
                    goTo={(a) => { if (a.kind === "chat") openChat(wsShown.id, a.conv); else if (a.kind === "unsaved" && mainDoc) { if (mainDoc.tab === "idea") void showIdea(mainDoc.name); else void showWs(wsById(mainDoc.ws) ? mainDoc.ws : wsShown.id, mainDoc.tab, { doc: mainDoc.name }); } }}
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
                    requests={wsChatsOn || ideasOn ? <ProjectRequestsCard rows={projReqs.rows} wsName={wsShown.name} chatName={(c) => chatNavName(wsShown.id, c) ?? "A chat"}
                      busy={reqBusy} approve={(r) => void approveRequest(r)} review={(r) => void reviewRequest(r)} decline={(r) => void declineRequest(r)} addMember={(r) => void addRequestMember(r)} /> : null}
                    newChat={() => void startChat(wsShown.id)}
                    projects={wsShown.projects.map((p) => {
                      const places = (ws?.projects.find((v) => v.root === p.root)?.snapshot?.places ?? []);
                      return { root: p.root, name: basename(p.root), registered: p.registered, places: places.length, addedBy: p.added_by?.title || null,
                        working: places.filter((x) => activityOf(x) === "busy").length, waiting: places.filter((x) => activityOf(x) === "waiting").length };
                    })}
                    takeOut={(root) => wsRemoveProject(wsShown.id, root)}
                    addProject={(e) => wsMenuAt(e, wsShown.id)}
                  />
                )}
                has={wsShown ? (wsTabNow === "memory" ? madeHere : anyIdea) : false}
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
                openPlan={ideaDocs.find((d) => d.id === wsPick[wsShown?.id ?? ""])?.kind === "plan"}
                docShown={docShown}
                openTab={() => { if (wsShown) void showWs(wsShown.id, wsTabNow, wsTabNow === "memory" ? { doc: "MEMORY.md" } : { here: true }); }}
                doc={(mainDoc || ideaOpen) && (
                  <IdeaView active={ideaShown && !diskOpen} id={ideaOpen} rows={ideaDocs} workspaces={wsList?.workspaces ?? []} navButtons={navButtons}
                    requests={pendingReqs.rows.filter((r) => r.asker?.kind === "idea" && r.asker.idea === ideaOpen).length > 0 ? <ProjectRequestsCard here
                      rows={pendingReqs.rows.filter((r) => r.asker?.kind === "idea" && r.asker.idea === ideaOpen)}
                      wsName={pendingReqs.rows.find((r) => r.asker?.idea === ideaOpen)?.workspace ?? "its workspace"}
                      chatName={() => "A conversation"} busy={reqBusy}
                      approve={(r) => void approveRequest(r)} review={(r) => void reviewRequest(r)} decline={(r) => void declineRequest(r)} addMember={(r) => void addRequestMember(r)} /> : null}
                    actions={ideaActions} documentId={ideasOn && docShown && !diskOpen && mainDoc && mainDoc.tab !== "memory" ? mainDoc.name : null}
                    documentOpen={(id) => { if (mainDoc && mainDoc.tab !== "idea" && mainDoc.tab !== "memory") void showWs(mainDoc.ws, "ideas", { doc: id, here: true }); else void showIdea(id); }}
                    documentLanded={(id) => { if (mainDoc && mainDoc.tab !== "idea" && mainDoc.tab !== "memory") void showWs(mainDoc.ws, "ideas", { doc: id, here: true }); else void showIdea(id, undefined, undefined, true); }}
                    rename={() => mainDocApi.current?.rename()} open={(id) => void showIdea(id)} workspace={openWsOverview}
                    history={() => setIdeaHistory((n) => n + 1)} tick={ideasTick}
                    conversation={(id, conv) => void showIdea(id, undefined, conv)}
                    talk={ideaTalk} startTalk={talk} closeTalk={() => setIdeaTalk(null)}
                    removed={conversationRemoved}
                    selected={(conv) => setIdeaTalk((t) => t && t.id === ideaOpen && t.n === ideaTalk?.n && t.conv !== conv ? { ...t, conv } : t)}
                    chatPrefs={ideaChatPrefs} quote={quote} beforeStart={async () => !mainDocApi.current || await mainDocApi.current.leave()}>
                  {(tools) => <>{mainDoc && <MainDocument
                    {...(mainDoc.tab !== "memory" ? { acts: tools.acts, strips: tools.strips } : {})}
                    target={mainDoc}
                    quoteEnabled={ideaShown && !!ideaTalk && !diskOpen} quoted={setQuote}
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
                  </>}
                  </IdeaView>
                )}
              />
            );
}
