/** The standalone idea workbench. Its document child stays mounted when a
 * workspace or a place takes the screen, so an unsaved draft has one owner. */
import { useEffect, useState, type ReactNode } from "react";
import { invoke, listen } from "../ipc";
import * as Icons from "../icons";
import type { DocLite } from "../WorkspaceOverview";
import { STATE_WORDS, stateOf, type ConvState, type DeskEv } from "../desk";
import { relatedShown } from "../doc/ideasrelate";
import "./ideas.css";

type Conversation = { id: string; title: string; session: string; state: ConvState };
type Relation = { id: string; title: string; how: string };
type Workspace = { id: string; name: string; plan?: string | null; ideas?: string[] };

export function IdeaView(props: {
  active: boolean;
  id: string | null;
  rows: readonly DocLite[];
  workspaces: readonly Workspace[];
  navButtons: ReactNode;
  children: ReactNode;
  tick: number;
  rename(): void;
  history(): void;
  open(id: string): void;
  workspace(id: string): void;
  conversation(id: string, conv: string): void;
}) {
  const [panel, setPanel] = useState<"conversations" | "related">("conversations");
  const [data, setData] = useState<{ id: string; conversations: Conversation[]; related: Relation[]; error: string | null } | null>(null);
  const [sessions, setSessions] = useState<DeskEv | null>(null);
  const liveKey = sessions?.live.join(",") ?? "";
  useEffect(() => {
    if (!props.active || !props.id) return;
    const id = props.id;
    let gone = false;
    void Promise.all([
      invoke<{ conversations: Conversation[] }>("idea_conversations", { id }),
      invoke<Relation[]>("idea_related", { id }),
    ]).then(([c, related]) => { if (!gone) setData({ id, conversations: c.conversations, related, error: null }); })
      .catch((e) => { if (!gone) setData({ id, conversations: [], related: [], error: String(e) }); });
    return () => { gone = true; };
  }, [props.active, props.id, props.tick, liveKey]);
  useEffect(() => {
    if (!props.active) return;
    const off = listen<DeskEv>("ideas:sessions", (e) => setSessions(e.payload));
    return () => { off.then((f) => f()).catch(() => {}); };
  }, [props.active]);
  const idea = props.rows.find((d) => d.id === props.id);
  const here = data?.id === props.id ? data : null;
  const conversations = here?.conversations ?? [];
  const linked = props.workspaces.filter((w) => w.plan === props.id || w.ideas?.includes(props.id ?? ""));
  return (
    <div className={props.active ? "idea-view" : "idea-view-pass"} data-testid={props.active ? "idea-view" : undefined}>
      {props.active && <header className="topbar idea-topbar" data-testid="idea-topbar">
        {props.navButtons}
        <button className="idea-heading" data-testid="idea-title" title="Rename the idea" onClick={props.rename}>
          <span className="idea-heading-inner"><Icons.WorkspaceIdeas size={16} /><span>{idea?.title || "Untitled"}</span></span>
        </button>
        <div className="idea-facts"><span>{idea?.kind ?? "idea"} · {conversations.length} conversations</span>
          {linked.length === 0 ? <span>Not linked to a workspace</span> : linked.map((w) => <button key={w.id} className="wsf-link" onClick={() => props.workspace(w.id)}>{w.name}</button>)}
        </div>
      </header>}
      <div className={props.active ? "idea-room" : "idea-view-pass"}>
        <div className={props.active ? "idea-document" : "idea-view-pass"}>{props.children}</div>
        {props.active && <aside className="idea-rail" aria-label="Idea details" data-testid="idea-rail">
          <nav aria-label="Idea panels">
            <button className="ctrl sm" aria-pressed={panel === "conversations"} onClick={() => setPanel("conversations")}>Conversations</button>
            <button className="ctrl sm" aria-pressed={panel === "related"} onClick={() => setPanel("related")}>Related</button>
            <button className="ctrl sm" data-testid="idea-history" onClick={props.history}>History</button>
          </nav>
          {here?.error ? <p role="status">Could not read idea details: {here.error}</p> : !here ? <p>Reading…</p> : panel === "conversations" ? <>
            <h2>Conversations</h2>
            {conversations.length === 0 && <p>No conversations yet.</p>}
            {conversations.map((c) => <button key={c.id} className="idea-detail-row" onClick={() => props.id && props.conversation(props.id, c.id)} title="Open this conversation in the Ideas window">
              <span>{c.title || "Untitled"}</span><span>{STATE_WORDS[stateOf(c, sessions)]}</span>
            </button>)}
          </> : <>
            <h2>Related</h2>
            {here.related.length === 0 && <p>No related ideas.</p>}
            {relatedShown(here.related).map((r) => <button key={r.id} className="idea-detail-row" onClick={() => props.open(r.id)}>{r.title || "Untitled"}</button>)}
          </>}
        </aside>}
      </div>
    </div>
  );
}
