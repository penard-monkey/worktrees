// A workspace chat's project requests (slice 3 of
// docs/proposals/ideas-and-workspaces.md; the store is core's `projreq`). A chat
// ASKS with `request_project`; the person answers here, in the workspace's
// Overview. Review… opens the SAME dialog they would use themselves (Clone from
// URL…, New project…, Add existing…), filled in from the request and aimed at
// this workspace; that dialog's own checks and button do the work, and the
// answer is recorded after it. Decline writes no project and no membership. A
// request whose project was made but not added (`partial`) offers the
// membership alone: it is never reviewed, so it never clones twice.
import "./ProjectRequests.css";
import { useCallback, useEffect, useState } from "react";
import { invoke } from "./ipc";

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
};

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
  review(r: ProjReq): void;
  decline(r: ProjReq): void;
  addMember(r: ProjReq): void;
}) {
  if (props.rows.length === 0) return null;
  return (
    <section className="wsf-card prq-card" data-testid="ws-ov-card-requests" aria-label="Project requests">
      <header className="wsf-card-h"><span className="wsf-card-name">Project requests</span></header>
      <ul className="prq-list">
        {props.rows.map((r) => {
          const w = projReqWords(r);
          const busy = props.busy === r.id;
          return (
            <li key={r.id} className="prq-row" data-testid="ws-request" data-req={r.id} data-kind={r.kind} data-state={r.state}>
              <div className="prq-head"><b>{w.head}</b> <span className="prq-detail">{w.detail}</span></div>
              <div className="prq-why">
                <span className="prq-by">{props.chatName(r.chat)}:</span> {r.why}
              </div>
              {r.state === "partial" ? (
                <div className="prq-acts">
                  <span className="prq-note" data-testid="ws-request-partial">Made {base(r.root ?? "")}, not yet in {props.wsName}.</span>
                  <button className="ctrl sm" data-testid="ws-request-add" disabled={busy} onClick={() => props.addMember(r)}>Add to {props.wsName}</button>
                </div>
              ) : (
                <div className="prq-acts">
                  <span className="prq-note">Nothing is done until you review it.</span>
                  <button className="ctrl sm" data-testid="ws-request-decline" disabled={busy} onClick={() => props.decline(r)}>Decline</button>
                  <button className="ctrl sm prq-review" data-testid="ws-request-review" disabled={busy} onClick={() => props.review(r)}>Review…</button>
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
