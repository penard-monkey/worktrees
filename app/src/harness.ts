// The agent CLIs a place can run — the frontend's mirror of
// `worktrees_core::provider::PROVIDERS` (same ids, same order). One type and
// one list, so "claude or codex" is written once and a third harness is a row
// here plus its backend adapter, not a hunt through every component.
//
// Imports nothing on purpose: `settings.ts` takes its type from here, and the
// zoom check loads `settings.ts` as a data: URL that cannot resolve a runtime
// import (a type-only one is erased before it gets there).

export type Harness = "claude" | "codex" | "pi" | "kimi";

/** Registry order: the first is the default, and wins a tie wherever one is named. */
export const HARNESSES: readonly Harness[] = ["claude", "codex", "pi", "kimi"];

export const HARNESS_LABEL: Record<Harness, string> = { claude: "Claude", codex: "Codex", pi: "pi", kimi: "Kimi" };

/** Whether a harness must be launched on a named model. pi's own default may be
 *  a provider nobody signed in to (pi-harness §2.2), so worktrees never leaves
 *  it to pi; Claude, Codex and kimi default safely to their CLI's choice (kimi's
 *  is the user's own `default_model`). */
export const NEEDS_MODEL: Record<Harness, boolean> = { claude: false, codex: false, pi: true, kimi: false };

export const isHarness = (v: unknown): v is Harness => HARNESSES.includes(v as Harness);
/** The name to show for a record's harness: one this build does not know as it is written. */
export const harnessName = (h: string): string => (isHarness(h) ? HARNESS_LABEL[h] : h);

/** The provider whose agent is running in a host snapshot. `up` is the
 * agent's pane, not the existence of its tmux session: a session can fall back
 * to a shell. Registry order breaks a legacy tie consistently in the nav and
 * the agent cell until the app reconciles two live agents. */
export const liveHarness = (sessions: Partial<Record<Harness, { up: boolean }>> | null | undefined): Harness | null =>
  HARNESSES.find((h) => sessions?.[h]?.up) ?? null;
