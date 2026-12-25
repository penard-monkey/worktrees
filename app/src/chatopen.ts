// The link that opens one agent's own chat in the web edition
// (docs/proposals/remote-approvals.md §4.2): `#chat=<project>/<place>`, or
// `#chat=workspace:<ws>/<chat>`. serve writes them (`crates/worktrees-cli/src/weblink.rs`);
// chatopen-check.mjs holds the two ends to one grammar.
//
// Any page can link here, so a link only ever PICKS a chat: it starts, closes
// and sends nothing (where two agents still run, the step that leaves one of
// them waits for the person's own pick: App.tsx, `reconciledLegacyAgents`), it
// fills nothing in, and what it says is never shown back (a name in it could be
// a sentence). Other keys in the fragment are
// ignored. A suggested reply (D2, open) would come from the asking agent's
// stored question on the host, never from here.
//
// Import-free, so the check loads it as a data: module.

export type ChatTarget = { kind: "place"; project: string; slug: string } | { kind: "chat"; ws: string; conv: string };

/** An id's shape; the lists it is looked up in decide whether it is one. */
const ID = /^[0-9A-Z]{26}$/;

/** What the page's fragment names; `null`: no chat link; `"bad"`: one that
 *  names nothing readable. */
export function chatTarget(hash: string): ChatTarget | "bad" | null {
  const raw = new URLSearchParams(hash.replace(/^#/, "")).get("chat");
  if (raw === null) return null;
  const at = raw.lastIndexOf("/");
  const [head, tail] = [raw.slice(0, Math.max(at, 0)), raw.slice(at + 1)];
  if (head.startsWith("workspace:")) {
    const ws = head.slice("workspace:".length);
    return ID.test(ws) && ID.test(tail) ? { kind: "chat", ws, conv: tail } : "bad";
  }
  return head && tail ? { kind: "place", project: head, slug: tail } : "bad";
}

/** What the window knows so far; `null`: not answered yet. */
export type Known = {
  projects: readonly { root: string; name?: string | null; ok: boolean; places: readonly { slug: string }[] }[] | null;
  /** Workspace chats are on here. */
  chatsOn: boolean;
  workspaces: readonly { id: string; name: string }[] | null;
  /** The named workspace's chats, or why they could not be read. */
  chats: readonly { id: string; title: string }[] | { error: string } | null;
};

export type Step =
  | { do: "wait" }
  | { do: "say"; say: string }
  /** `name`: what the link opened, for {@link openedSay}. */
  | { do: "place"; root: string; slug: string; name: string }
  | { do: "chat"; ws: string; conv: string; name: string };

const nameOf = (p: { root: string; name?: string | null }) => p.name ?? p.root.split("/").pop() ?? "";
const say = (s: string): Step => ({ do: "say", say: s });
/** Said for every chat a link opens, in the host's names: a link to the wrong
 *  agent looks like the right one, and the answer typed there is a yes.
 *  `agents`: the ones running there now, the one whose chat is shown first. */
export function openedSay(name: string, agents: readonly string[]): string {
  const said = `Opened ${name} from a link.`;
  if (agents.length === 0) return `${said} ${NO_AGENT}`;
  if (agents.length === 1) return said;
  // A link names the place, and builds before one agent per place let two run.
  const all = `${agents.slice(0, -1).join(", ")} and ${agents[agents.length - 1]}`;
  return `${said} ${all} are ${agents.length === 2 ? "both" : "all"} running there, and the link does not say which one asked. This is ${agents[0]}'s chat: if another one asked, do not answer here.`;
}
export const NO_AGENT = "No agent is running here, so nobody would read an answer. Start it, then answer.";

/** How long a link waits for the host's lists while the page is seen (a hidden
 *  one may put off asking: reconnect.ts, `places:changed`). A first sweep of a large set of
 *  projects takes seconds; past this the page says so instead of nothing. */
export const LINK_WAIT_MS = 15_000;
const LATE = "The host has not answered with its list of chats, so the link was not opened. Open it again in a moment.";

/** The document that is open could not be saved, so it stayed. */
export const NOT_LEFT = "The document that is open could not be saved, so the chat that link names was not opened. Save or copy its text, then open the link again.";

/** `late`: the link has waited {@link LINK_WAIT_MS}. */
export function openStep(t: ChatTarget | "bad", k: Known, late = false): Step {
  const s = stepOf(t, k);
  return late && s.do === "wait" ? say(LATE) : s;
}

function stepOf(t: ChatTarget | "bad", k: Known): Step {
  if (t === "bad") return say("That link does not name a chat. Ask the agent for a new one.");
  if (t.kind === "place") {
    if (!k.projects) return { do: "wait" };
    const p = k.projects.find((x) => nameOf(x) === t.project);
    if (!p) return say("That link names a project this host does not have.");
    if (!p.ok) return say("The project that link names could not be read on the host just now.");
    const pl = p.places.find((x) => x.slug === t.slug);
    if (!pl) return say("The place that link names is gone: it was probably cleaned up.");
    return { do: "place", root: p.root, slug: pl.slug, name: `${nameOf(p)} / ${pl.slug}` };
  }
  if (!k.chatsOn) return say("That link names a workspace chat, and workspace chats are off on this host.");
  if (!k.workspaces) return { do: "wait" };
  const w = k.workspaces.find((x) => x.id === t.ws);
  if (!w) return say("The workspace that link names is gone.");
  if (!k.chats) return { do: "wait" };
  if ("error" in k.chats) return say("The workspace's chats could not be read on the host just now.");
  const c = k.chats.find((x) => x.id === t.conv);
  if (!c) return say("The chat that link names is gone.");
  return { do: "chat", ws: t.ws, conv: c.id, name: `${w.name} / ${c.title}` };
}
