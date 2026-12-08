import { detailMessage, emptyUsageMessage, expired, shownUsage, stateLabel, stripLimits, summaryLimit, type PlanUsage } from "../planUsage";
import { HARNESS_LABEL, type Harness } from "../harness";

import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react";

import * as Icons from "../icons";
import { useEscape } from "../useEscape";

import { HARNESS_MARK } from "./model";

import { ClaudeStatusInfo } from "./Status";

import { statusLabel } from "./Status";
import { StatusDetail } from "./Status";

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
export function usePopPos(shown: boolean, side: "up" | "right" | "left") {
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

/** Seconds-until-reset → two units, biggest first: "2d 5h", "3h 02m", "42m",
 *  "<1m". Empty once the window has rolled over — a window whose reset is in the
 *  past (the statusline snapshot is often that stale) shows no countdown rather
 *  than a negative one. Minutes are zero-padded so the column can't jitter. */
export function fmtEta(secs: number): string {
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

/** How long the pointer must rest on the meter before the detail opens. Short
 *  enough to feel like a tooltip, long enough that crossing the strip on the way
 *  somewhere else does not flash a panel. */
export const USAGE_HOVER_MS = 140;

export function UsageRows({ info, nowSec }: { info: PlanUsage; nowSec: number }) {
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
export function UsageMark({ provider }: { provider: Harness }) {
  const Mark = HARNESS_MARK[provider];
  return <span className={"g-agent g-agent-" + provider} aria-hidden="true"><Mark /></span>;
}

/** The rail tile's tint: the worst severity across every window the strip
 *  would show, so the 32px tile still says "near a limit" without a number. */
export function tileSeverity(info: PlanUsage[], nowSec: number): string {
  const all = info.flatMap(i => stripLimits(i, nowSec).map(l => l.severity));
  return all.includes("over") ? "over" : all.includes("warning") ? "warning" : "normal";
}

export function UsageMeter({ info, nowSec, shape, side, status, onError }: {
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
  // The ONE filter for everything below — strip, tile, label, title, panel
  // (`usageShown`): a provider it leaves out is drawn nowhere.
  const drawn = shownUsage(info);
  const empty = drawn.length ? null : emptyUsageMessage(info);
  const names = drawn.map(i => HARNESS_LABEL[i.provider]).join(" and ");
  const label = drawn.map(i => {
    const l = summaryLimit(i, nowSec);
    const bucket = l && l.bucketLabel !== HARNESS_LABEL[i.provider] ? `${l.bucketLabel} ` : "";
    return `${HARNESS_LABEL[i.provider]} ${l ? `${bucket}${l.label} ${Math.round(l.percent)}% used${i.state === "stale" ? ", stale" : ""}` : stateLabel(i)}`;
  }).join("; ") || (empty ?? "");
  return <>
    <button ref={trigRef} type="button" data-testid="usage-meter" data-track="plan_usage"
      className={"usage-trig " + shape + (pinned ? " pinned" : "")} aria-label={names ? `${names} plan usage: ${label}` : `Plan usage: ${label}`}
      aria-expanded={shown} title={`${label} · click to keep open`}
      onPointerEnter={() => { if (armed.current) clearTimeout(armed.current); armed.current = window.setTimeout(() => setHovering(true), USAGE_HOVER_MS); }}
      onPointerLeave={() => { if (armed.current) clearTimeout(armed.current); setHovering(false); }}
      onFocus={() => setHovering(true)} onBlur={() => setHovering(false)} onClick={() => setPinned(v => !v)}>
      <span className={"usage-shape " + shape}>
        {shape === "tile" ? <span className={"usage-tile-icon " + tileSeverity(drawn, nowSec)}><Icons.ChartColumn size={16} /></span> : <>
          <span className={"usage-minimal" + (!drawn.length ? " only" : "")} aria-hidden="true">Usage ▾</span>
          {drawn.map(i => {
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
      <div className="usage-pop-head"><span>Plan usage</span>{drawn.length > 0 && <span>Account limits · used %</span>}</div>
      {empty !== null && <p className="usage-message" data-testid="usage-empty">{empty}</p>}
      {drawn.map(i => <section className={"usage-provider-detail" + (i.state === "stale" ? " stale" : "")} key={i.provider} data-provider={i.provider}>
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
