// Plan quotas, separate from usage.ts (local UI click telemetry).
// Type-only import: plan-usage-check loads this file as a data: URL, which
// cannot resolve a runtime one.
import type { Harness } from "./harness";
export const CODEX_STALE_SECS = 1800;
/** kimi's reader ages its answer the same way (core `kimi_usage::STALE`). */
export const KIMI_STALE_SECS = 1800;
/** How far in the FUTURE a `fetched_at` may sit and still read as fresh. The
 *  readers stamp it when they finish, while the caller's `now` moves only on
 *  App's 15s `USAGE_TICK_MS`, so every fresh reply is up to a tick "ahead" —
 *  and refusing those read as "unavailable" until the next tick. `fetched_at`
 *  is the ENGINE's clock, not this page's: one machine today, but a remote
 *  serve skewed by more than this reads "unavailable" for good, so do not
 *  tighten it below a tick plus real skew. Further ahead is a bogus stamp, and
 *  a number we cannot date is not one to show. */
export const FUTURE_SLACK_SECS = 60;
/** The providers whose answer carries its own age and reset times (codex,
 *  kimi): their staleness is judged here as well as in core. */
const AGED = (p: Harness) => p === "codex" || p === "kimi";
export type PlanLimit = {
  id: string; bucket: string; bucketLabel: string; label: string;
  percent: number; severity: string; resets_at: number | null;
};
export type PlanUsage = {
  provider: Harness; state: string; source: string;
  fetched_at: number | null; reason?: string | null; limits: PlanLimit[];
};
export type ClaudeUsage = {
  source: string; fetched_at: number;
  limits: { kind: string; label: string; percent: number; severity: string; resets_at: number | null }[];
};
export type CodexUsage = {
  state: string; source: string; fetched_at: number | null; reason: string | null;
  limits: { id: string; bucket_id: string; bucket_label: string; window_role: string;
    window_minutes: number | null; percent: number; severity: string; resets_at: number | null }[];
};
export const checking = (provider: Harness): PlanUsage => ({ provider, state: "checking", source: "unavailable", fetched_at: null, limits: [] });
export function windowLabel(minutes: number | null, role: string): string {
  if (!minutes || minutes <= 0) return role === "primary" ? "Primary" : "Secondary";
  if (minutes % 1440 === 0) return `${minutes / 1440}d`;
  if (minutes % 60 === 0) return `${minutes / 60}h`;
  return `${minutes}m`;
}
export function adaptClaude(info: ClaudeUsage): PlanUsage {
  return { provider: "claude", state: !info.limits.length || info.source === "unavailable" ? "unavailable"
    : info.source === "oauth" ? "ready" : "stale", source: info.source,
    fetched_at: info.source === "unavailable" ? null : info.fetched_at,
    limits: info.limits.map(l => ({ ...l, id: `${l.kind}:${l.label}`, bucket: "claude", bucketLabel: "Claude",
      severity: l.severity === "normal" || l.severity === "warning" ? l.severity : "over",
      label: l.kind === "session" ? "5h" : l.kind === "weekly_all" ? "7d" : `${l.label} 7d` })) };
}
/** kimi's answer is `codex_usage`'s shape (core `kimi_usage::Limit`); its
 *  window label is the window's own name (`5h`, `month`), not a duration. */
export type KimiUsage = CodexUsage;
export function adaptKimi(info: KimiUsage): PlanUsage {
  return { ...info, provider: "kimi", limits: info.limits.map(l => ({ ...l, bucket: l.bucket_id,
    bucketLabel: l.bucket_label, label: l.window_role })) };
}
export function adaptCodex(info: CodexUsage): PlanUsage {
  return { ...info, provider: "codex", limits: info.limits.map(l => ({ ...l, bucket: l.bucket_id,
    bucketLabel: l.bucket_label, label: windowLabel(l.window_minutes, l.window_role) })) };
}
export function viewUsage(info: PlanUsage, now: number): PlanUsage {
  if (!AGED(info.provider) || info.fetched_at === null) return info;
  const age = now - info.fetched_at;
  const ceiling = info.provider === "kimi" ? KIMI_STALE_SECS : CODEX_STALE_SECS;
  if (age < -FUTURE_SLACK_SECS || age > ceiling) return { ...info, state: "unavailable", reason: "expired", limits: [] };
  if (info.limits.some(l => expired(info, l, now))) return { ...info, state: "stale" };
  return info;
}
export const expired = (info: PlanUsage, limit: PlanLimit, now: number) =>
  AGED(info.provider) && limit.resets_at !== null && limit.resets_at <= now;
export function summaryLimit(info: PlanUsage, now: number): PlanLimit | undefined {
  return info.limits.filter(l => !expired(info, l, now) && (info.provider === "claude" || l.bucket === info.provider))
    .reduce<PlanLimit | undefined>((a, b) => !a || b.percent > a.percent ? b : a, undefined);
}
// Display order never depends on percentages or the provider's response order.
// Main windows precede model/bucket-specific windows; shortest duration first.
export function stripLimits(info: PlanUsage, now: number): PlanLimit[] {
  const duration = (label: string) => {
    const match = /^(\d+)([mhd])$/.exec(label);
    return match ? Number(match[1]) * ({ m: 1, h: 60, d: 1440 }[match[2]] ?? 1) : Infinity;
  };
  const main = (l: PlanLimit) => l.bucket === info.provider && Number.isFinite(duration(l.label));
  return info.limits.filter(l => !expired(info, l, now)).sort((a, b) =>
    Number(main(b)) - Number(main(a)) || a.bucket.localeCompare(b.bucket) ||
    (duration(a.label) - duration(b.label) || 0) || a.label.localeCompare(b.label) || a.id.localeCompare(b.id));
}
// No words for `missing_cli` below: `usageShown` keeps that state off every
// surface, so a label for it would only be a way back in.
export const stateLabel = (info: PlanUsage) => ({ checking: "checking...", signed_out: "sign in",
  unsupported_auth: "plan unavailable", stale: "stale" }[info.state]
  ?? (info.state === "ready" && info.limits.length ? "details" : "unavailable"));
export function detailMessage(info: PlanUsage): string {
  switch (info.state) {
    case "checking": return "Checking usage...";
    case "signed_out": return info.provider === "kimi" ? "Not signed in. Run `kimi login`, then return here."
      : "Not signed in. Sign in through the Codex CLI, then return here.";
    case "unsupported_auth": return "This Codex login does not provide ChatGPT plan usage to this meter.";
    case "stale": return info.source === "statusline" ? "Statusline snapshot."
      : info.source === "cached" ? "Could not refresh. Showing the last reading." : "Awaiting updated windows.";
    case "unavailable": return info.reason === "not_loopback" ? "kimi's server was reachable from the network, so it was not asked."
      : info.reason === "unexpected_host" ? "kimi's server reported an address that is not this machine's loopback, so it was not asked."
      : info.reason === "unsupported_protocol" ? "This Codex version cannot provide plan usage."
      : info.reason === "no_limits" ? "No plan-limit windows were reported." : "Could not read usage.";
    default: return "";
  }
}

/** The providers whose reader can answer `missing_cli`. Claude's cannot: it
 *  has no such state (`adaptClaude`). pi has no plan and is never polled. */
const MAY_BE_MISSING = (p: Harness) => p === "codex" || p === "kimi";
/** The reader found no CLI for this provider on the host. */
export const cliMissing = (info: PlanUsage) => info.state === "missing_cli";
/** Whether ANY usage surface draws this provider: the strip, the rail tile, a
 *  place's footer, the hover or pinned panel, and the trigger's aria-label and
 *  title all take `shownUsage`, once, in `UsageMeter`. This is the one rule;
 *  nothing else restates it.
 *  - A CLI that is not installed is not an agent set up here, so its provider
 *    is drawn nowhere (the owner, 2026-12-08).
 *  - A provider that MAY be missing is not drawn until it has answered once.
 *    Until then nothing says it is installed, and drawing its `checking` put
 *    "Kimi checking..." in the strip on every launch of a machine with no kimi,
 *    taken away a moment later. An installed one appears with its first
 *    answer. Claude's own "checking" is drawn as before: it cannot be missing.
 *  - Signed out IS drawn: that CLI is installed and needs one act from the
 *    owner, which its "sign in" says. */
export const usageShown = (info: PlanUsage) =>
  !cliMissing(info) && !(info.state === "checking" && MAY_BE_MISSING(info.provider));
export const shownUsage = (info: PlanUsage[]) => info.filter(usageShown);
/** Settings → Agents' hint beside a plan's checkbox: the meter's own answer
 *  says that provider's CLI is not installed. `info` is null while the meter
 *  is off, and holds no provider whose checkbox is off: unknown is not said. */
export const usageCliMissing = (info: PlanUsage[] | null | undefined, provider: Harness) =>
  !!info?.some(i => i.provider === provider && cliMissing(i));
/** The panel's one line when `shownUsage` leaves nothing: a provider is still
 *  being asked, or every CLI whose usage is on is not installed. It names no
 *  provider: one that is not installed appears on no usage surface, this line
 *  included, so it points at the checkboxes instead. */
export function emptyUsageMessage(info: PlanUsage[]): string {
  if (info.some(i => i.state === "checking")) return "Checking usage...";
  return info.length && info.every(cliMissing) ? "No agent chosen under Settings → Agents → Plan usage is installed."
    : "No plan usage to show.";
}
