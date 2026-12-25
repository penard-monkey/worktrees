// What a connected Claude app is waiting for the owner to do: read a code out
// of Settings, say that one that needed no code was theirs, or say yes or no to
// a removal (docs/proposals/remote-mcp.md §5.2, §5.4). Serve says something changed with `remote_mcp:changed`, which carries
// nothing; the state is `remote_mcp_status`, read again at each. The answers
// are given in Settings → Remote → Remote MCP, never here: this only leads
// there. No code reaches this store.
import { useSyncExternalStore } from "react";
import { invoke, listen, notGranted } from "./ipc";
import type { McpStatus } from "./RemoteMcpPanel";

export type McpAsk = { key: string; text: string };

/** Everything that waits, and what of it is shown. */
let all: McpAsk[] = [];
let asks: McpAsk[] = [];
const dismissed = new Set<string>();
const subs = new Set<() => void>();

/** One line for each thing that waits. */
export function mcpAsks(st: McpStatus): McpAsk[] {
  return [
    ...(st.waiting ?? []).map((w) => ({ key: `code:${w.id}`, text: `${w.name} is waiting for its code.` })),
    ...(st.clients ?? []).filter((c) => c.unseen).map((c) => ({ key: `in:${c.id}:${c.approved_at}`, text: `${c.name} signed in to Remote MCP. Was it you?` })),
    ...(st.removals ?? []).filter((r) => !r.working).map((r) => ({ key: `rm:${r.id}`, text: `${r.app} asks to remove ${r.name}.` })),
  ];
}

function put(next: McpAsk[]) {
  all = next;
  for (const k of dismissed) if (!next.some((a) => a.key === k)) dismissed.delete(k);
  const shown = next.filter((a) => !dismissed.has(a.key));
  if (JSON.stringify(shown) === JSON.stringify(asks)) return;
  asks = shown;
  for (const f of subs) f();
}

export function dismissMcpAsk(key: string): void {
  dismissed.add(key);
  put(all);
}

/** The person went to look at them: the notices would cover the cards. */
export function reviewMcpAsks(): void {
  for (const a of all) dismissed.add(a.key);
  put(all);
}

export function useMcpAsks(): McpAsk[] {
  return useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => asks);
}

/** Watch while the engine is up. Returns the teardown. A window that is not
 *  at its engine's host hears nothing: the row and the event are the
 *  console's. */
export function watchMcpAsks(): () => void {
  if (notGranted("remote_mcp_status")) return () => {};
  let live = true;
  let n = 0;
  const read = () => {
    const mine = ++n;
    invoke<McpStatus>("remote_mcp_status").then(
      (st) => { if (live && mine === n) put(mcpAsks(st)); },
      (e) => console.warn("remote_mcp_status", e),
    );
  };
  read();
  const un = listen("remote_mcp:changed", () => { if (live) read(); });
  return () => { live = false; put([]); void un.then((f) => f()); };
}
