/** The standalone idea workbench. Its document child stays mounted when a
 * workspace or a place takes the screen, so an unsaved draft has one owner. */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke, listen } from "../ipc";
import * as Icons from "../icons";
import type { DocLite } from "../WorkspaceOverview";
import { STATE_WORDS, stateOf, type ConvState } from "../desk";
import { relatedShown } from "../doc/ideasrelate";
import "./ideas.css";
import { useIdeaActs, type IdeaActsHost, type IdeaDocTools } from "./useIdeaActs";
import { IdeaChat, ideaDots, type IdeaSessionsEv, type IdeaTalk, type ConversationAsk } from "./IdeaChat";
import type { Quote } from "./ideaquote";
import { CtxMenu } from "../CtxMenu";
import { IdeaGlyph } from "../IdeaConv";

type Conversation = { id: string; title: string; session: string; state: ConvState };
type Relation = { id: string; title: string; how: string };
type Workspace = { id: string; name: string; plan?: string | null; ideas?: string[] };

export function IdeaView(props: {
  active: boolean;
  id: string | null;
  rows: readonly DocLite[];
  workspaces: readonly Workspace[];
  navButtons: ReactNode;
  /** The project requests this idea's conversations made that wait on the
   *  person (ProjectRequests.tsx), above the conversation. */
  requests?: ReactNode;
  children: ReactNode | ((tools: IdeaDocTools) => ReactNode);
  actions: IdeaActsHost;
  documentId: string | null;
  documentOpen(id: string): void;
  /** An act left the person on `id` (a Merge, a Combine): as documentOpen
   *  where not given. */
  documentLanded?(id: string): void;
  tick: number;
  rename(): void;
  history(): void;
  open(id: string): void;
  workspace(id: string): void;
  conversation(id: string, conv: string): void;
  talk: IdeaTalk | null;
  startTalk(start: boolean): void;
  closeTalk(): void;
  selected(conv: string): void;
  removed(id: string, conv: string): void;
  chatPrefs: { dockSide: "left" | "right"; terminalCmd: string; uiRem: number; gen: number };
  quote: Quote | null;
  beforeStart(): Promise<boolean>;
  /** At the top bar's end: a pane window's own controls (Main window, Dock). */
  end?: ReactNode;
}) {
  const tools = useIdeaActs({ ...props.actions, id: props.documentId, rows: props.rows, tick: props.tick, open: props.documentOpen, landed: props.documentLanded, workspace: props.workspace });
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  useEffect(() => { setMenu(null); }, [props.id, props.active]);
  const [actionAsk, setActionAsk] = useState<{ idea: string; ask: ConversationAsk } | null>(null);
  const actionSeq = useRef(0);
  const [notice, setNotice] = useState<string | null>(null);
  const [dir, setDir] = useState<string | null>(null);
  const [panel, setPanel] = useState<"conversations" | "related">("conversations");
  const [data, setData] = useState<{ id: string; conversations: Conversation[]; related: Relation[]; error: string | null } | null>(null);
  const [sessions, setSessions] = useState<IdeaSessionsEv | null>(null);
  const liveKey = sessions?.live.join(",") ?? "";
  useEffect(() => {
    if (!props.active || !props.id) return;
    const id = props.id;
    let gone = false;
    void Promise.all([
      invoke<{ conversations: Conversation[] }>("idea_conversations", { id }),
      invoke<Relation[]>("idea_related", { id }),
      invoke<{ dir?: string }>("ideas_list"),
    ]).then(([c, related, listing]) => { if (!gone) { setDir(listing.dir ?? null); setData({ id, conversations: c.conversations, related, error: null }); } })
      .catch((e) => { if (!gone) setData({ id, conversations: [], related: [], error: String(e) }); });
    return () => { gone = true; };
  }, [props.active, props.id, props.tick, liveKey]);
  useEffect(() => {
    if (!props.active) return;
    const off = listen<IdeaSessionsEv>("ideas:sessions", (e) => setSessions(e.payload));
    return () => { off.then((f) => f()).catch(() => {}); };
  }, [props.active]);
  useEffect(() => { setNotice(null); }, [props.id]);
  useEffect(() => { if (!props.active || !props.talk) setActionAsk(null); }, [props.active, !!props.talk]);
  const dot = props.id ? ideaDots(sessions).get(props.id) : undefined;
  const idea = props.rows.find((d) => d.id === props.id);
  const here = data?.id === props.id ? data : null;
  const conversations = here?.conversations ?? [];
  const action = (conv: string, act: ConversationAsk["act"]) => {
    if (!props.id) return;
    setActionAsk({ idea: props.id, ask: { conv, act, n: ++actionSeq.current } }); props.conversation(props.id, conv);
  };
  const linked = props.workspaces.filter((w) => w.plan === props.id || w.ideas?.includes(props.id ?? ""));
  return (
    <div className={props.active ? "idea-view" : "idea-view-pass"} data-testid={props.active ? "idea-view" : undefined}>
      {props.active && <header className="topbar idea-topbar" data-testid="idea-topbar" data-idea={props.id ?? undefined}>
        {props.navButtons}
        <button className="idea-heading" data-testid="idea-title" title="Rename the idea" onClick={props.rename}>
          <span className="idea-heading-inner">{dot && <span data-testid="ideas-dot" data-state={dot}><IdeaGlyph state={dot} /></span>}{!dot && <Icons.WorkspaceIdeas size={16} />}<span>{idea?.title || "Untitled"}</span></span>
        </button>
        <div className="idea-facts"><span>{idea?.kind ?? "idea"} · {conversations.length} conversation{conversations.length === 1 ? "" : "s"}</span>
          {linked.length === 0 ? <span>Not linked to a workspace</span> : linked.map((w) => <button key={w.id} className="wsf-link" onClick={() => props.workspace(w.id)}>{w.name}</button>)}
        </div>
        <div className="idea-chat-tools">
          <button className="ctrl sm" data-testid="idea-conversation-new" onClick={() => props.startTalk(true)}>+ Conversation</button>
          <button className="ctrl sm" data-testid="ideas-chat-toggle" aria-pressed={!!props.talk} onClick={() => props.talk ? props.closeTalk() : props.startTalk(false)}>{props.talk ? "Hide conversation" : "Conversations"}</button>
          <button className="ctrl sm" data-testid="idea-menu-open" aria-label="Idea actions" onClick={e => { const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.right - 220, y: r.bottom }); }}>⋯</button>
          {props.end}
        </div>
      </header>}
      {props.active && notice && <p className="idraw-notice" role="status">{notice}</p>}
      {props.active && props.requests}
      <div className={props.active ? "idea-room" : "idea-view-pass"}>
        <div className={props.active ? `idea-work${props.talk ? " with-chat" : ""} doc-${props.chatPrefs.dockSide}` : "idea-view-pass"}>
          {props.active && props.id && props.talk && <IdeaChat key={props.id} ideaId={props.id} dir={dir} sessions={sessions}
            terminalCmd={props.chatPrefs.terminalCmd} uiRem={props.chatPrefs.uiRem} gen={props.chatPrefs.gen} quote={props.quote}
            want={props.talk.conv ? { conv: props.talk.conv, n: props.talk.n } : null}
            removed={(conv) => props.id && props.removed(props.id, conv)}
            listed={(conversations) => setData((d) => d?.id === props.id ? { ...d, conversations } : d)}
            actionAsk={actionAsk?.idea === props.id ? actionAsk.ask : null} actionDone={() => setActionAsk(null)} startAsk={props.talk.start ? props.talk.n : 0} selected={props.selected} beforeStart={props.beforeStart} onNotice={setNotice} />}
          <div className={props.active ? "idea-document" : "idea-view-pass"}>{typeof props.children === "function" ? props.children(tools) : props.children}</div>
        </div>
        {props.active && <aside className="idea-rail" aria-label="Idea details" data-testid="idea-rail">
          <nav aria-label="Idea panels">
            <button className="ctrl sm" aria-pressed={panel === "conversations"} onClick={() => setPanel("conversations")}>Conversations</button>
            <button className="ctrl sm" aria-pressed={panel === "related"} onClick={() => setPanel("related")}>Related</button>
            <button className="ctrl sm" data-testid="idea-history" onClick={props.history}>History</button>
          </nav>
          {here?.error ? <p role="status">Could not read idea details: {here.error}</p> : !here ? <p>Reading…</p> : panel === "conversations" ? <>
            <h2>Conversations</h2>
            {conversations.length === 0 && <p>No conversations yet.</p>}
            {conversations.map((c) => <div key={c.id} className="idea-conversation-row">
              <button className="idea-detail-row" onClick={() => props.id && props.conversation(props.id, c.id)} title="Open this conversation beside the document">
                <span>{c.title || "Untitled"}</span><span>{STATE_WORDS[stateOf(c, sessions)]}</span>
              </button>
              <div className="idea-conversation-acts">
                {stateOf(c, sessions) === "ended" && <button className="ctrl sm" data-testid="idea-rail-resume" data-conv={c.id} onClick={() => action(c.id, "resume")}>Resume</button>}
                <button className="ctrl sm" data-testid="idea-rail-rename" data-conv={c.id} onClick={() => action(c.id, "rename")}>Rename…</button>
                <button className="ctrl sm" data-testid="idea-rail-remove" data-conv={c.id} onClick={() => action(c.id, "remove")}>Remove…</button>
              </div>
            </div>)}
          </> : <>
            <h2>Related</h2>
            {here.related.length === 0 && <p>No related ideas.</p>}
            {relatedShown(here.related).map((r) => <button key={r.id} className="idea-detail-row" onClick={() => props.open(r.id)}>{r.title || "Untitled"}</button>)}
          </>}
        </aside>}
      </div>
      {menu && <CtxMenu {...menu} onClose={() => setMenu(null)}><button className="pop-item" onClick={() => { setMenu(null); props.rename(); }}>Rename…</button><button className="pop-item" onClick={() => { setMenu(null); props.history(); }}>History</button>{tools.acts.map(a => <button key={a.testId} className="pop-item" disabled={a.disabled} onMouseDown={a.keeps ? e => e.preventDefault() : undefined} onClick={() => { if (!a.stays) setMenu(null); a.run(); }}>{a.label}</button>)}</CtxMenu>}
      {tools.dialogs}
    </div>
  );
}
