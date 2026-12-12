// A conversation's project requests (slice 3 of
// docs/proposals/ideas-and-workspaces.md, and workspace-chat-powers.md §11.1;
// the store is core's `projreq`). A workspace chat or an idea conversation
// ASKS with `request_project`; the person answers here: in the workspace's
// Overview, and in the conversation that asked. Approve does the whole act in
// one click (`project_request_approve`: the clone, the new repository or the
// folder; registered; linked to the workspace with who asked); a NEW project
// first asks who its first commit is by (CommitIdentity.tsx). Edit… opens
// the SAME dialog they would use themselves (Clone from URL…, New project…,
// Add existing…), filled in from the request, for another name or folder.
// Decline writes no project and no membership. A request whose project was
// made but not added (`partial`) offers the membership alone: it never clones
// twice. serve pushes every pending request (`workspaces:requests`); a new
// one raises a notification, and the first push a window hears is a baseline
// (notify.ts's rule), so an older request is shown and never announced.
import "./ProjectRequests.css";
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, listen } from "./ipc";

export type ProjReqWhat =
  | { kind: "clone"; url: string; name?: string }
  | { kind: "create"; name: string }
  | { kind: "add"; dir: string };
export type ProjReq = ProjReqWhat & {
  id: string;
  ws: string;
  chat: string;
  at: string;
  why: string;
  state: "pending" | "declined" | "partial" | "done";
  root?: string;
  /** Who asked; absent in a request an older build filed (a chat). */
  asker?: { kind: "chat" | "idea"; title: string; idea?: string };
  /** In the push only: the workspace's name. */
  workspace?: string;
};

/** The requests in `rows` this window has not seen, and the ids it has now.
 *  `seen` null is the first push: a baseline, never news. */
export function freshRequests(seen: ReadonlySet<string> | null, rows: readonly ProjReq[]): { seen: Set<string>; fresh: ProjReq[] } {
  const now = new Set(rows.map((r) => r.id));
  if (seen === null) return { seen: now, fresh: [] };
  return { seen: new Set([...seen, ...now]), fresh: rows.filter((r) => !seen.has(r.id)) };
}

/** Who asked, in the app's words. */
export function askerName(r: ProjReq, chatName: (conv: string) => string | null): string {
  if (r.asker?.title) return r.asker.title;
  return chatName(r.chat) ?? (r.asker?.kind === "idea" ? "An idea conversation" : "A chat");
}

/** Every workspace's pending requests, from serve's push, and the ones that
 *  arrived since this window first heard it (`fresh`, oldest first, until
 *  `dismiss`ed). `arrived` is told each new one once. */
export function usePendingRequests(on: boolean, arrived: (r: ProjReq) => void) {
  const [rows, setRows] = useState<ProjReq[]>([]);
  const [fresh, setFresh] = useState<ProjReq[]>([]);
  const seen = useRef<Set<string> | null>(null);
  const tell = useRef(arrived);
  tell.current = arrived;
  useEffect(() => {
    if (!on) { setRows([]); setFresh([]); seen.current = null; return; }
    const un = listen<{ requests: ProjReq[] }>("workspaces:requests", (e) => {
      const list = e.payload?.requests ?? [];
      const f = freshRequests(seen.current, list);
      seen.current = f.seen;
      setRows(list);
      const live = new Set(list.map((r) => r.id));
      setFresh((prev) => [...prev.filter((r) => live.has(r.id)), ...f.fresh]);
      for (const r of f.fresh) tell.current(r);
    });
    return () => { un.then((f) => f()).catch(() => {}); };
  }, [on]);
  const dismiss = useCallback((id: string) => setFresh((prev) => prev.filter((r) => r.id !== id)), []);
  return { rows, fresh, dismiss };
}

const POLL_MS = 4000;
const base = (p: string) => p.replace(/\/+$/, "").split("/").pop() ?? p;

/** What the request asks for, in a few words. */
export function projReqWords(r: ProjReqWhat): { head: string; detail: string } {
  if (r.kind === "clone") {
    const name = r.name || base(r.url).replace(/\.git$/, "");
    return { head: `Clone ${name}`, detail: r.url };
  }
  if (r.kind === "create") return { head: `New project ${r.name}`, detail: "an empty project, where you choose" };
  return { head: `Add ${base(r.dir)}`, detail: r.dir };
}

/** The workspace's open requests (pending and partial), read on show, on
 *  focus and every few seconds while the window is visible: a chat writes
 *  them from its own server, which pushes nothing to this window. */
export function useProjectRequests(on: boolean, ws: string | null) {
  const [rows, setRows] = useState<ProjReq[]>([]);
  const refresh = useCallback(async () => {
    if (!on || !ws) { setRows([]); return; }
    try {
      const r = await invoke<{ requests: ProjReq[] }>("project_requests", { id: ws });
      setRows(r.requests.filter((x) => x.state === "pending" || x.state === "partial"));
    } catch {
      // A workspace gone, or an older engine without the row: none to show.
      setRows([]);
    }
  }, [on, ws]);
  useEffect(() => {
    void refresh();
    if (!on || !ws) return;
    const tick = () => { if (document.visibilityState === "visible") void refresh(); };
    const t = window.setInterval(tick, POLL_MS);
    window.addEventListener("focus", tick);
    return () => { window.clearInterval(t); window.removeEventListener("focus", tick); };
  }, [on, ws, refresh]);
  return { rows, refresh };
}

export function ProjectRequestsCard(props: {
  rows: readonly ProjReq[];
  wsName: string;
  chatName(conv: string): string;
  busy: string | null;
  approve(r: ProjReq): void;
  review(r: ProjReq): void;
  decline(r: ProjReq): void;
  addMember(r: ProjReq): void;
  /** Inside the conversation that asked: a slimmer heading. */
  here?: boolean;
}) {
  if (props.rows.length === 0) return null;
  return (
    <section className={`wsf-card prq-card${props.here ? " prq-here" : ""}`} data-testid={props.here ? "chat-requests" : "ws-ov-card-requests"} aria-label="Project requests">
      <header className="wsf-card-h"><span className="wsf-card-name">{props.here ? `Asked for ${props.wsName}` : "Project requests"}</span></header>
      <ul className="prq-list">
        {props.rows.map((r) => {
          const w = projReqWords(r);
          const busy = props.busy === r.id;
          return (
            <li key={r.id} className="prq-row" data-testid="ws-request" data-req={r.id} data-kind={r.kind} data-state={r.state}>
              <div className="prq-head"><b>{w.head}</b> <span className="prq-detail">{w.detail}</span></div>
              <div className="prq-why">
                <span className="prq-by">{r.asker?.title || props.chatName(r.chat)}:</span> {r.why}
              </div>
              {r.state === "partial" ? (
                <div className="prq-acts">
                  <span className="prq-note" data-testid="ws-request-partial">Made {base(r.root ?? "")}, not yet in {props.wsName}.</span>
                  <button className="ctrl sm" data-testid="ws-request-add" disabled={busy} onClick={() => props.addMember(r)}>Add to {props.wsName}</button>
                </div>
              ) : (
                <div className="prq-acts">
                  <span className="prq-note">{busy ? "Working…" : `Approve ${r.kind === "clone" ? "clones it" : r.kind === "create" ? "asks who its commits are by, makes it" : "adds it"} and adds it to ${props.wsName}.`}</span>
                  <button className="ctrl sm" data-testid="ws-request-decline" disabled={busy} onClick={() => props.decline(r)}>Decline</button>
                  <button className="ctrl sm" data-testid="ws-request-review" disabled={busy} title="Open the dialog, to pick another name or folder" onClick={() => props.review(r)}>Edit…</button>
                  <button className="ctrl sm prq-review" data-testid="ws-request-approve" disabled={busy} onClick={() => props.approve(r)}>Approve</button>
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** The in-app announcement of a request that just arrived: what was asked,
 *  by whom, and Open (the request) or dismiss. */
export function RequestToasts(props: { rows: readonly ProjReq[]; chatName(r: ProjReq): string; open(r: ProjReq): void; dismiss(id: string): void }) {
  if (props.rows.length === 0) return null;
  return (
    <div className="prq-toasts" role="status" aria-live="polite" data-testid="request-toasts">
      {props.rows.map((r) => (
        <div key={r.id} className="prq-toast" data-testid="request-toast" data-req={r.id}>
          <span className="prq-toast-text"><b>{props.chatName(r)}</b> asks for a project{r.workspace ? ` in ${r.workspace}` : ""}: {projReqWords(r).head}</span>
          <button className="ctrl sm" data-testid="request-toast-open" onClick={() => props.open(r)}>Open</button>
          <button className="prq-toast-x" aria-label="Dismiss" onClick={() => props.dismiss(r.id)}>×</button>
        </div>
      ))}
    </div>
  );
}
