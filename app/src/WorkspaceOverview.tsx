/** What a workspace's view says about its ideas and its projects (idea board
 *  phase 4, §9.2; workspace-view-design.md §3.1): the Overview tab, and the
 *  parts the Ideas tab shares with it (WorkspaceFrame.tsx draws the tabs and
 *  the document).
 *
 *  The idea chips here are the same-window drag sources of §6.3: an idea
 *  dragged onto a workspace in the nav is linked there. Every drag has its menu
 *  path here too (Link an idea ▸). The rules and calls are `plans.ts`'s.
 *
 *  A workspace's plan (its `plan` field) is not drawn: the Plan tab, its card
 *  and its pickers went with the owner's decision of 2026-12-06. A workspace
 *  chat still reads and edits it with its plan tools. */
import { useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { Overview } from "./plans";
import type { Attention } from "./wsview";

export type DocLite = { id: string; title: string; kind: "idea" | "plan" };

/** The workspace's ideas, and everything that can be done with them: what
 *  the Overview and Ideas tabs both take. */
export type WsParts = {
  ov: Overview | null;
  error: string | null;
  /** Ideas this workspace does not link yet. */
  linkable: DocLite[];
  openDoc(id: string): void;
  openAlone?(id: string): void;
  linkIdea(id: string): void;
  /** A new idea, linked here and opened in Edit. */
  newIdea(): void;
  unlinkIdea(id: string): void;
  arm(e: React.PointerEvent, d: DocLite): void;
};

/** One of the workspace's projects, as the Overview lists it. */
export type WsProjectRow = { root: string; name: string; registered: boolean; places: number; working: number; waiting: number; addedBy?: string | null };

/** "Link an idea ▸" and its list, and New idea beside it. */
export function LinkIdea(props: Pick<WsParts, "linkable" | "arm" | "linkIdea" | "newIdea">) {
  const [pick, setPick] = useState(false);
  return (
    <>
      <button className="ctrl sm" data-testid="ws-ov-link-idea" onClick={() => setPick((p) => !p)}>Link an idea ▸</button>
      <button className="ctrl sm" data-testid="ws-ov-new-idea" title="Make a new idea and link it to this workspace" onClick={() => { setPick(false); props.newIdea(); }}>New idea</button>
      {pick && (
        <ul className="ws-ov-pick" data-testid="ws-ov-idea-pick">
          {props.linkable.length === 0 && <li className="empty small">No other idea to link.</li>}
          {props.linkable.map((d) => (
            <li key={d.id}>
              <button className="ws-ov-chip" data-drag-handle="" data-testid="ws-ov-idea-pick-row" data-doc={d.id} title="Click to link it here, or drag it onto a workspace"
                onPointerDown={(e) => props.arm(e, d)} onClick={() => { setPick(false); props.linkIdea(d.id); }}>{d.title}</button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** A box of the Overview: its name, what is beside it, and its act. */
function Card(props: { name: string; testId: string; side?: ReactNode; act?: ReactNode; className?: string; children: ReactNode }) {
  return (
    <section className={"wsf-card" + (props.className ? " " + props.className : "")} data-testid={props.testId} aria-label={props.name}>
      <header className="wsf-card-h">
        <span className="wsf-card-name">{props.name}</span>
        {props.side && <span className="wsf-card-side">{props.side}</span>}
        {props.act}
      </header>
      {props.children}
    </section>
  );
}

function IdeasCard(props: WsParts) {
  const { ov } = props;
  return (
    <Card name="Ideas" testId="ws-ov-card-ideas">
      <div className="wsf-card-b">
        {ov && ov.ideas.length === 0 && <span className="ws-ov-none">None linked.</span>}
        {ov && ov.ideas.length > 0 && (
          <div className="ws-ov-line">
            {ov.ideas.map((i) => (
              <span key={i.id} className="ws-ov-chip ws-ov-idea" data-testid="ws-ov-idea" data-idea={i.id}>
                {i.live
                  ? <button className="ws-ov-chip-open" data-drag-handle="" title="Open it here; drag it onto another workspace to link it there too"
                      onPointerDown={(e) => props.arm(e, { id: i.live!, title: i.title ?? "", kind: "idea" })}
                      onClick={() => props.openDoc(i.live!)}>{i.title}{i.merged && <span className="ws-ov-merged" title="This id was merged into it">merged</span>}</button>
                  : <span className="ws-ov-gone">an idea that is gone</span>}
                <button className="ws-ov-x" title="Unlink it (the idea stays)" data-testid="ws-ov-idea-unlink" onClick={() => props.unlinkIdea(i.id)}>×</button>
              </span>
            ))}
          </div>
        )}
        <div className="ws-ov-line"><LinkIdea {...props} /></div>
      </div>
    </Card>
  );
}

const placeWords = (p: WsProjectRow): string =>
  [`${p.places} place${p.places === 1 ? "" : "s"}`, p.waiting ? `${p.waiting} waiting on you` : "", p.working ? `${p.working} working` : ""].filter(Boolean).join(" · ");

function ProjectsCard(props: { projects: WsProjectRow[]; takeOut(root: string): void; addProject(e: React.MouseEvent): void }) {
  return (
    <Card name="Projects" testId="ws-ov-card-projects" act={<button className="ctrl sm" data-testid="ws-ov-add-project" title="The workspace's menu, with Add project" onClick={props.addProject}>Add ▸</button>}>
      {props.projects.length === 0 && <p className="ws-ov-none">No projects yet.</p>}
      <div className="ws-ov-rows">
        {props.projects.map((p) => (
          <div key={p.root} className="ws-ov-row" data-testid="ws-ov-here" data-root={p.root} data-registered={p.registered || undefined}>
            <span className="ws-ov-item">
              <span className="ws-ov-name" title={p.root}>{p.name}</span>
              <span className="ws-ov-detail">{p.registered ? placeWords(p) : "not registered"}{p.addedBy ? <span data-testid="ws-ov-added-by"> · added by {p.addedBy}</span> : null}</span>
            </span>
            {!p.registered && <button className="ctrl sm" data-testid="ws-ov-take-out" title="Take it out of this workspace" onClick={() => props.takeOut(p.root)}>Take it out</button>}
          </div>
        ))}
      </div>
    </Card>
  );
}

/** No memory, and no chats: the designed empty states. */
export function NoMemory({ newChat, make, busy }: { newChat?: () => void; make: () => void; busy: boolean }) {
  return (
    <div className="wsf-empty" data-testid="ws-no-memory">
      <p>No memory yet. It starts with the first chat.</p>
      <div className="ws-ov-line">
        {newChat && <button className="ctrl sm" data-testid="ws-new-chat-memory" onClick={newChat}>New chat</button>}
        <button className="ctrl sm" data-testid="ws-make-memory" disabled={busy} onClick={make} title="A folder of its own with an index, kept as a history. A chat makes one by itself.">Make memory</button>
      </div>
    </div>
  );
}
export function NoChats({ newChat }: { newChat: () => void }) {
  return (
    <div className="wsf-empty" data-testid="ws-no-chats">
      <p>No chats yet.</p>
      <div className="ws-ov-line"><button className="ctrl sm" data-testid="ws-new-chat" onClick={newChat}>New chat</button></div>
    </div>
  );
}

/** The Overview: what needs a person, then the widest thing the workspace has
 *  (its memory, under the chats' beta), then the rest. Under
 *  `WIDE` px of room it is one column (App.css), memory last. */
export function WorkspaceOverview(props: WsParts & {
  dock?: HTMLElement | null;
  ideasOn: boolean;
  chatsOn: boolean;
  attention: readonly Attention[];
  /** What an attention line is about. */
  goTo(a: Attention): void;
  showTab(tab: "memory" | "ideas" | "chats"): void;
  projects: WsProjectRow[];
  takeOut(root: string): void;
  addProject(e: React.MouseEvent): void;
  /** The chats' own lines, and how many there are. */
  /** The memory's column, and what is beside its name. */
  memory: ReactNode;
  memorySide: string | null;
  chats: ReactNode;
  chatCount: number;
  newChat(): void;
  /** A workspace chat's project requests (ProjectRequests.tsx), first in the
   *  side column: they wait on the person. */
  requests?: ReactNode;
}) {
  const reference = (
    <div className={"wsf-col wsf-col-side" + (props.chatsOn ? "" : " wsf-col-only")}>
      {props.requests}
      {props.chatsOn && <Card name="Chats" testId="ws-ov-card-chats" act={props.chatCount > 0 && <button className="ctrl sm" data-testid="ws-ov-chats-all" onClick={() => props.showTab("chats")}>All {props.chatCount}</button>}>{props.chatCount > 0 ? props.chats : <NoChats newChat={props.newChat} />}</Card>}
      {props.ideasOn && <IdeasCard {...props} />}
      <ProjectsCard projects={props.projects} takeOut={props.takeOut} addProject={props.addProject} />
    </div>
  );
  const toDock = props.chatsOn ? props.dock : null;
  return (
    <div className="wsf-ov" data-testid="ws-overview">
      {props.error && <p className="ws-ov-err" role="alert">{props.error}</p>}
      {props.attention.map((a) => (
        <div key={a.kind === "chat" ? a.conv : a.kind} className="wsf-attn" data-testid="ws-attention" data-kind={a.kind} role="status">
          <span className="wsf-attn-dot" aria-hidden="true" />
          <span className="wsf-attn-t">{a.text}</span>
          <button className="ctrl sm" data-testid="ws-attention-go" onClick={() => props.goTo(a)}>{a.kind === "chat" ? "Open the chat ▸" : "Go to it ▸"}</button>
        </div>
      ))}
      <div className="wsf-cols">
        {props.chatsOn && (
          <div className="wsf-col wsf-col-main">
            <Card name="Memory" testId="ws-ov-card-memory" className="wsf-card-tall" side={props.memorySide} act={<button className="ctrl sm" data-testid="ws-ov-memory-open" onClick={() => props.showTab("memory")}>Open ▸</button>}>{props.memory}</Card>
          </div>
        )}
        {/* The reference moves to an open dock only beside Memory: with chats
            off it is all the Overview has, and the centre would be empty. */}
        {!toDock && reference}
        {toDock && createPortal(<div className="wsf-scroll wsf-ov-reference">{reference}</div>, toDock)}
      </div>
    </div>
  );
}
