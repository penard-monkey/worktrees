// An idea's workspaces, in both windows: the strip of workspaces it is linked
// to, and the picker of "Link to workspace…". The calls are app/src/plans.ts's.
// (A plan document is read and edited as any document; the Plan panel that
// stood here went with the owner's decision of 2026-12-06.)
import { useState } from "react";
import { useEscape } from "../useEscape";

export type WsOption = { id: string; name: string; plan: string | null; ideas: string[] };

export type LinkedWs = { id: string; name: string; held: string };

/** The workspaces an idea is linked to (`idea_workspaces`), each a chip
 *  that shows it in the main window, with ×, and "Link to workspace…". */
export function WorkspaceStrip(props: {
  busy: boolean; link(): void;
  /** `null` until read. */
  workspaces: LinkedWs[] | null;
  showWs(id: string): void;
  unlinkWs(w: LinkedWs): void;
}) {
  return (
    <div className="ix-related ix-wsstrip" data-testid="plans-strip">
      <span className="ix-related-head">Workspaces</span>
      {props.workspaces?.map((w) => (
        <span key={w.id} className="ix-chip ix-chip-idea ix-chip-ws" data-testid="idea-ws-chip" data-ws={w.id}>
          <button className="ix-chip-open" data-testid="idea-ws-open" onClick={() => props.showWs(w.id)} title={`Linked to the workspace “${w.name}”: show it in the main window`}>{w.name}</button>
          <button className="ix-chip-x" data-testid="idea-ws-unlink" aria-label={`Unlink from ${w.name}`} title={`Unlink this idea from “${w.name}” (the idea and the workspace stay)`}
            disabled={props.busy} onClick={() => props.unlinkWs(w)}>×</button>
        </span>
      ))}
      <button className="ix-btn ix-btn-small ix-btn-quiet" data-testid="plans-link-ws" disabled={props.busy} onClick={props.link}
        title="Link this idea to a workspace's context">Link to workspace…</button>
    </div>
  );
}

/** The workspaces and their availability for the idea. */
export function PickWorkspace(props: { title: string; rows: WsOption[]; status(w: WsOption): string | null; act(id: string): void; close(): void; create?(name: string): Promise<void> }) {
  const [name, setName] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  useEscape(() => { if (!creating) props.close(); });
  return (
    <div className="ix-scrim" onPointerDown={(e) => { if (e.target === e.currentTarget && !creating) props.close(); }}>
      <div className="ix-dialog" role="dialog" aria-label={props.title} data-testid="plan-pick-ws">
        <p className="ix-dialog-head">{props.title}</p>
        {name === null ? (
          <>
            <ul className="ix-pick-rows">
              {props.rows.map((w) => {
                const status = props.status(w);
                return (
                  <li key={w.id}>
                    <button className="ix-pop-item ix-ws-option" data-testid="plan-pick-ws-row" data-ws={w.id}
                      disabled={!!status} title={w.name} onClick={() => props.act(w.id)}>
                      <span className="ix-ws-option-inner"><span className="ix-ws-option-name">{w.name}</span>
                      {status && <span className="ix-ws-option-status">{status}</span>}</span>
                    </button>
                  </li>
                );
              })}
              {props.rows.length === 0 && <li className="ix-quiet">No workspaces yet.</li>}
            </ul>
            <div className="ix-dialog-foot">
              <button className="ix-btn" onClick={props.close}>Cancel</button>
              {props.create && <button className="ix-btn" onClick={() => setName("")}>New workspace…</button>}
            </div>
          </>
        ) : (
          <form className="ix-ws-name" onSubmit={async (e) => {
            e.preventDefault();
            const trimmed = name.trim();
            if (!trimmed || creating || !props.create) return;
            setCreating(true);
            await props.create(trimmed);
            props.close();
          }}>
            <input className="ix-filter" aria-label="Workspace name" placeholder="Workspace name" autoFocus
              value={name} disabled={creating} onChange={(e) => setName(e.target.value)} />
            <div className="ix-dialog-foot">
              <button type="button" className="ix-btn" disabled={creating} onClick={() => setName(null)}>Back</button>
              <button type="submit" className="ix-btn ix-btn-primary" disabled={creating || !name.trim()}>
                {creating ? "Creating…" : "Create and link"}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}

import "./acts.css";
