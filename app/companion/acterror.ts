// A conversation act's refusal, as the Ideas window's conversations panel shows
// it (the owner's report of 2026-12-01): one short line first, the engine's own
// words behind Details. The engine's message is never rewritten; this only
// picks what to say first. Pure, so a check can hold it.

/** The verb a short line uses, by the act's label. */
const VERB: Record<string, string> = {
  "start a conversation": "start",
  "resume it": "resume",
  "close it": "close",
  "remove it": "remove",
  "rename it": "rename",
};
const MAX = 120;

/** `Could not start: 4 agents are already live (limit 4).` for the engine's
 *  live-agent cap; otherwise the act and the refusal's first sentence, cut. */
export function shortError(what: string, text: string): string {
  const verb = VERB[what] ?? what;
  const cap = /(\d+) agents? (?:are|is) already live\b[^(]*\(limit (\d+)/.exec(text);
  if (cap) return `Could not ${verb}: ${cap[1]} agent${cap[1] === "1" ? " is" : "s are"} already live (limit ${cap[2]}).`;
  const t = text.trim().replace(/\s+/g, " ");
  const first = /^(.*?[.!?])(\s|$)/.exec(t)?.[1] ?? t;
  const cut = first.length > MAX ? `${first.slice(0, MAX - 1).trimEnd()}…` : first;
  return `Could not ${verb}: ${cut}`;
}

/** Whether the full text says more than the short line. */
export const hasMore = (short: string, text: string): boolean =>
  !short.endsWith(text.trim().replace(/\s+/g, " "));
