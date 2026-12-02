// A linked idea's conversations, where a workspace lists its chats (ideaconvs.ts):
// the nav's Chats card, the overview's Chats card and the Chats tab. Each row is
// a REFERENCE: a click opens that exact conversation in the Ideas window, and its
// title says so. It is told from a workspace chat at a glance by its glyph, a
// small light bulb (the rail's Ideas mark) in the slot where a chat draws its dot
// (or, with feat/nav-chat-icon, its bubble): the same box, the same colour per
// state.
import "./IdeaConv.css";
import { useMemo } from "react";
import { ideaConvAt, ideaConvMatches, ideaConvTitle, IDEA_STATE_WORDS, type IdeaConvRow } from "./ideaconvs";
import type { ConvState } from "./desk";

/** A light bulb in a 12px box: a round glass narrowing to a neck, and its cap
 *  below a gap. Drawn at 12px over the dot's 8px, like the chat bubble, so the
 *  row's height and its label's left edge do not move. */
const GLASS = "M6 .6c2.3 0 4.1 1.8 4.1 4.05 0 1.4-.65 2.4-1.45 3.15-.45.42-.72.85-.8 1.3H4.15c-.08-.45-.35-.88-.8-1.3C2.55 7.05 1.9 6.05 1.9 4.65 1.9 2.4 3.7.6 6 .6Z";
const CAP = "M4.35 10h3.3v.4c0 .6-.5 1.05-1.1 1.05H5.45c-.6 0-1.1-.45-1.1-1.05Z";

/** The conversation's state as a bulb: filled amber while it waits on you,
 *  filled green while it works, a green outline while it is open, a dim
 *  outline once it has ended (so an ended one still reads as an idea's). */
export function IdeaGlyph({ state }: { state: ConvState }) {
  return (
    <span className={`idc-glyph ${state}`} aria-hidden="true" data-testid="idea-conv-glyph">
      <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true" focusable="false">
        <path className="idc-glass" d={GLASS} />
        <path className="idc-cap" d={CAP} />
      </svg>
    </span>
  );
}

/** The nav's rows, after the workspace's own chats in its Chats card. */
export function NavIdeaConvs(props: { rows: readonly IdeaConvRow[]; ago(epoch: number): string; open(r: IdeaConvRow): void }) {
  return (
    <>
      {props.rows.map((r) => (
        <button key={`${r.owner}/${r.conv}`} className={"wsc-row idc-row" + (r.live ? "" : " closed")} data-testid="ws-idea-conv-row" data-track="nav.workspace.ideaconv" data-idea={r.idea} data-conv={r.conv} data-state={r.state}
          title={ideaConvTitle(r)} onClick={() => props.open(r)}>
          <span className="wsc-row-in">
            <IdeaGlyph state={r.state} />
            <span className="wsc-title idc-title"><span className="idc-idea">{r.ideaTitle}</span> <span className="idc-conv">· {r.title}</span></span>
            <span className={"wsc-age" + (r.state === "waiting" ? " strong" : "")}>{r.state === "waiting" ? "waiting" : props.ago(ideaConvAt(r))}</span>
          </span>
        </button>
      ))}
    </>
  );
}

/** The overview's Chats card: the same lines as a chat's (`ChatLines`). */
export function IdeaConvLines(props: { rows: readonly IdeaConvRow[]; ago(epoch: number): string; open(r: IdeaConvRow): void }) {
  if (props.rows.length === 0) return null;
  return (
    <div className="ws-ov-rows">
      {props.rows.map((r) => (
        <button key={`${r.owner}/${r.conv}`} className="wsc-line idc-line" data-testid="ws-idea-conv-line" data-track="workspace.overview.ideaconv" data-idea={r.idea} data-conv={r.conv} data-state={r.state} title={ideaConvTitle(r)} onClick={() => props.open(r)}>
          <span className="wsc-line-in">
            <IdeaGlyph state={r.state} />
            <span className="ws-ov-name">{r.ideaTitle} <span className="idc-conv">· {r.title}</span></span>
            <span className="ws-ov-detail">{IDEA_STATE_WORDS[r.state]}</span>
            <span className="wsc-age">{props.ago(ideaConvAt(r))}</span>
          </span>
        </button>
      ))}
    </div>
  );
}

/** The Chats tab's group, below the workspace's own chats: one heading per
 *  idea, its conversations under it, filtered by the tab's filter. */
export function IdeaConvSection(props: { rows: readonly IdeaConvRow[]; needle: string; open(r: IdeaConvRow): void }) {
  const groups = useMemo(() => {
    const out: { idea: string; title: string; rows: IdeaConvRow[] }[] = [];
    for (const r of props.rows) {
      if (props.needle && !ideaConvMatches(r, props.needle)) continue;
      const g = out.find((x) => x.idea === r.idea);
      if (g) g.rows.push(r); else out.push({ idea: r.idea, title: r.ideaTitle, rows: [r] });
    }
    return out;
  }, [props.rows, props.needle]);
  if (groups.length === 0) return null;
  return (
    <section aria-label="Idea conversations" data-testid="ws-idea-convs">
      <div className="wsf-card-name">Idea conversations <span className="idc-head-note">· open in the Ideas window</span></div>
      {groups.map((g) => (
        <div key={g.idea} className="idc-group" data-idea={g.idea}>
          <div className="idc-group-name">{g.title}</div>
          <ul className="wsc-list">
            {g.rows.map((r) => (
              <li key={`${r.owner}/${r.conv}`} className="wsc-item" data-testid="ws-idea-convs-row" data-idea={r.idea} data-conv={r.conv} data-state={r.state}>
                <button className="wsc-item-b" data-track="workspace.chats.ideaconv" title={ideaConvTitle(r)} onClick={() => props.open(r)}>
                  <span className="wsc-line-in">
                    <IdeaGlyph state={r.state} />
                    <span className="ws-ov-name">{r.title}</span>
                    <span className="ws-ov-detail">{IDEA_STATE_WORDS[r.state]}</span>
                    <span className="ws-ov-detail idc-open">Open in Ideas ↗</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}
