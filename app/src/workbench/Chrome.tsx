import { useState } from "react";

import * as Icons from "../icons";

import { offersTitle } from "../offers";

import { type Settings } from "../settings";

import { RailTab } from "./model";
import { DockRailItem } from "./model";

/** The dock's tab buttons. Module scope because it renders in ONE of two hosts
 *  — its own `.rail-right`, or the Places rail when both halves share an edge
 *  (`railsMerged`) — and a component defined inside App would remount on every
 *  render. `layout-check.mjs` pins that App renders it exactly twice, under
 *  complementary `merged` conditions. */
export function DockRailGroup({ items, shown, tab, lower, why, prsView, marks, onPick }: {
  items: DockRailItem[];
  /** The dock is on screen (`fit.dockShown`), so the current tab's icon is lit. */
  shown: boolean;
  tab: RailTab;
  /** The section in the lower slot, ON SCREEN — lit with the column, and its
   *  click focuses it rather than collapsing anything. */
  lower: Settings["dock_lower"];
  /** Why the rail is disabled, or null when its buttons are live. */
  why: string | null;
  marks?: Partial<Record<RailTab, "fresh" | "waits">>;
  prsView: { attention_count: number; open_count: number } | null | undefined;
  /** `on`: the button was lit when pressed, i.e. the press collapses the dock. */
  onPick: (key: RailTab, on: boolean) => void;
}) {
  return (
    <>
      {items.map((d) => {
        const off = why;
        const below = shown && lower === d.key;
        const on = shown && (tab === d.key || below);
        return (
          <button
            key={d.key}
            className={"rail-icon" + (on ? " active" : "")}
            disabled={!!off}
            // The entry's own key, not an either/or over two of them: a
            // ternary here files any tab it does not name under another
            // tab's key, silently. See `DOCK_RAIL`.
            data-track={d.track}
            data-dock-tab={d.key}
            data-workspace-panel={marks ? d.key : undefined}
            aria-pressed={on}
            aria-controls={marks ? "workspace-dock" : undefined}
            aria-label={d.title}
            title={off ? `${d.title} — ${off}` : below ? `${d.title} — below the panel; click to focus it` : on ? `hide ${d.title.toLowerCase()} (⌘J)` : `${d.title} (⌘J)`}
            onClick={() => onPick(d.key, on)}
            onKeyDown={marks ? (e) => {
              if (e.altKey || e.ctrlKey || e.metaKey) return;
              const buttons = [...(e.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>("[data-workspace-panel]") ?? [])];
              const at = buttons.indexOf(e.currentTarget);
              const last = buttons.length - 1;
              const next = e.key === "ArrowDown" ? (at + 1) % buttons.length
                : e.key === "ArrowUp" ? (at + last) % buttons.length
                : e.key === "Home" ? 0 : e.key === "End" ? last : null;
              if (next === null) return;
              e.preventDefault();
              buttons[next]?.focus();
            } : undefined}
          >
            {d.icon}
            {marks?.[d.key] === "waits" && <span className="wsf-rail-dot" title="Text that is not saved" aria-label="Text that is not saved" />}
            {marks?.[d.key] === "fresh" && <span className="wsf-rail-dot new" data-testid="memory-fresh" title="Changed since you looked" aria-label="Changed since you looked" />}
            {/* Open PRs, dim; red and counting only the ones that NEED you
                (failing, changes requested, conflicting, merged while its
                place exists) once any do. On the icon, not the nav rows:
                the nav's dot is agent activity, and a second dot there would
                have to be read by colour alone (proposal §7). */}
            {d.key === "prs" && prsView && (prsView.attention_count > 0 || prsView.open_count > 0) && (
              <span
                className={"rail-count prs-count" + (prsView.attention_count > 0 ? " attn" : "")}
                data-testid="prs-count"
              >
                {prsView.attention_count > 0 ? prsView.attention_count : prsView.open_count}
              </span>
            )}
          </button>
        );
      })}
    </>
  );
}

export function WorkspaceDockTerminal({ shown, children }: { shown: boolean; children: React.ReactNode }) {
  const [opened, setOpened] = useState(shown);
  if (shown && !opened) setOpened(true);
  return opened || shown ? <div className="dock-body" hidden={!shown}>{children}</div> : null;
}

/** Pending setup offers — the way BACK to the release notes' band, and the
 *  only mark offers make anywhere outside it. It travels with the dock group
 *  (foot of the dock rail, or of the merged strip), and the CALLER gates it on
 *  `offers.length > 0` and nothing else (offers-check.mjs): no place, no
 *  project, no screen, which is the v0.25.0 lesson. */
export function OffersRailButton({ count, onOpen }: { count: number; onOpen: () => void }) {
  return (
    <button className="rail-icon rail-offers" data-track="offers" title={offersTitle(count)}
      onClick={() => onOpen()}>
      <Icons.Sparkles size={17} />
      <span className="rail-count">{count}</span>
    </button>
  );
}

// tmux is missing: every place's session is unreachable, and nothing in the UI
// said so — it just looked like everything was dead. Module scope (not inside
// App) so the "checking…" state survives App's re-renders.
export function TmuxBanner({ onRecheck }: { onRecheck: () => Promise<boolean> }) {
  const [busy, setBusy] = useState(false);
  const [stillMissing, setStillMissing] = useState(false);
  const recheck = async () => {
    setBusy(true);
    setStillMissing(false);
    const ok = await onRecheck();
    setBusy(false);
    // `ok` retires the whole banner from App — only the miss needs saying here.
    if (!ok) setStillMissing(true);
  };
  return (
    <div className="tmux-banner">
      <Icons.TriangleAlert size={14} />
      <span className="tmux-banner-txt">
        tmux is not installed — sessions need it. macOS: <code>brew install tmux</code>
      </span>
      {stillMissing && <span className="tmux-banner-miss">still not found</span>}
      <button className="tmux-banner-btn" disabled={busy} onClick={recheck}>
        {busy ? "Checking…" : "Re-check"}
      </button>
    </div>
  );
}
