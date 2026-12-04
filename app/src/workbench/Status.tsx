import { useEffect, useState } from "react";

import { openUrl } from "@tauri-apps/plugin-opener";
import * as Icons from "../icons";
import { useEscape } from "../useEscape";

import { ago } from "./model";

import { usePopPos } from "./Usage";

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

export type StatusComponent = { name: string; status: string };

export type StatusIncident = {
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

/** "Claude API (api.anthropic.com)" → "Claude API". The parenthetical is the
 *  hostname, which is the page's disambiguation for a reader who has six
 *  components in front of them; here there are two. */
export function shortName(n: string): string {
  const i = n.indexOf(" (");
  return i < 0 ? n : n.slice(0, i);
}

/** Worst first, so the chip names the component that is most broken. */
export function statusRank(s: string): number {
  return s === "operational" ? 0 : s === "major_outage" ? 2 : 1;
}

/** The chip's text: the unwell component, or "Claude" when every watched one
 *  is — naming one of two outages would be a half-truth in the four words the
 *  chip gets. */
export function statusLabel(info: ClaudeStatusInfo): string {
  const bad = info.components
    .filter((c) => c.status !== "operational")
    .sort((a, b) => statusRank(b.status) - statusRank(a.status));
  const who = bad.length === 0 ? "Claude"
    : bad.length === info.components.length ? "Claude"
      : shortName(bad[0].name);
  return `${who} · ${info.severity === "down" ? "down" : "degraded"}`;
}

/** The reading: which components, what the incident says, and the way out to
 *  the page itself. One rendering, two hosts — the chip's popover and the rail
 *  tile's — for the same reason StatusSheet has one body: two copies would
 *  drift the moment one of them grew a row. */
export function StatusDetail({ info, onError }: { info: ClaudeStatusInfo; onError: (e: unknown) => void }) {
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
export function StatusChip({ info, side, onError }: {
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
