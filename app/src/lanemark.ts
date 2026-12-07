// The nav's mark for a lane that finished without reporting. The ENGINE decides
// (`worktrees_core::lanefinish`, carried on the place row as
// `unreported_finish`); this file only words it. Nothing here re-derives the
// rule, and it has no relative import, because lanemark-check.mjs loads it as a
// `data:` module.

/** `Mark` in core's lanefinish.rs: times, a count and a place, nothing else. */
export type UnreportedFinish = {
  finished: number;
  ended: boolean;
  ahead: number;
  reports_to: string;
  /** The last turn ended in an error: Codex's own words (a failed start). */
  failed?: string;
  /** Every turn it ran failed: it never started on its brief. */
  never_started?: boolean;
};

/** Whether a row carries the mark: the engine said so. A visit never clears it
 *  (the unread ring is the afterglow's; this is not): it goes when the lane
 *  reports or a newer turn starts, and the engine stops sending it then. */
export function hasUnreported(m: UnreportedFinish | null | undefined): m is UnreportedFinish {
  return !!m && typeof m.finished === "number" && typeof m.reports_to === "string" && m.reports_to !== "";
}

/** The tooltip. `ago` is the app's own age string for `finished` ("12m", "now"). */
export function unreportedTitle(m: UnreportedFinish, ago: string): string {
  const when = ago === "now" ? "just now" : `${ago} ago`;
  if (typeof m.failed === "string" && m.failed) {
    // Codex's message ends a sentence of its own.
    return `${m.never_started ? "Did not start" : "Stopped on an error"} ${when}: ${m.failed.trim().replace(/\.+$/, "")}. It has not reported to ${m.reports_to}`;
  }
  const what = m.ended ? `Its session ended ${when}` : `Finished ${when}`;
  const work = m.ahead > 0 ? ` (${m.ahead} commit${m.ahead === 1 ? "" : "s"} ahead)` : "";
  return `${what}${work} and has not reported to ${m.reports_to}`;
}

/** The mark's word beside the dot: a failed start is not an unreported finish. */
export function unreportedLabel(m: UnreportedFinish): string {
  if (typeof m.failed === "string" && m.failed) return m.never_started ? "did not start" : "failed";
  return "unreported";
}
