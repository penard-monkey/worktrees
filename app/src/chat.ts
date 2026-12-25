// The chat view of a place's agent (docs/proposals/chat-session-view.md): its
// state and its rules, apart from the component so the rules can be read in
// one place. Ported from the iOS app's View session (worktrees-ios
// `src/session.ts`, `src/answer.ts`, `docs/design/view-session.md`) and cut
// to what the desktop app is: the CONSOLE, so there is no step-up and no
// grant, and the terminal is one click away rather than on another machine.
//
// The rows are serve's (`worktrees-api/src/agents.rs`):
// - `agent_turns` (read): the transcript's last turns, never the pane;
// - `agent_prompt` (read): a waiting modal, whole, with its own choices, and
//   for one taller than the pane the whole of what it asks (`detail`);
// - `agent_answer` (answer): one of those choices, a compare-and-swap on the
//   fingerprint the person was shown;
// - `agent_answer_text` (instruct + answer): a choice with free text, a field
//   ("Type something.") or a note riding on it (Claude's `Tab to amend`);
// - `agent_answer_many` (answer): a multi-select's boxes, sent together;
// - `agent_send` (instruct): ONE line, pasted into an EMPTY composer. The only
//   path that types into Claude (AGENTS.md); the composer adds no second one.
// - `agent_interrupt` (instruct): stop the running turn — ONE Esc, pressed
//   only on a screen that shows the turn running, a key and never text. A
//   stop not seen to land is `unconfirmed` and is never pressed again.
// - `agent_attach` (instruct): a file for the agent, uploaded and kept in the
//   place; its answer is a path, which the message then names. Nothing types
//   it: the line still goes through `agent_send`
//   (docs/proposals/chat-attachments.md).
// - `agent_commands` (read) and `agent_command` (instruct; admin for the
//   sensitive tier): the session's slash commands, and one run. The third
//   path that types into Claude, its own row because `agent_send`'s rule
//   refuses a leading `/` (docs/proposals/chat-slash-commands.md); the menu's
//   rules are `slash.ts`.
//
// Memory only: turns, prompts, drafts and pending messages live for the
// window's life and are fetched again after a reload. Nothing is written.

import { useSyncExternalStore } from "react";
import { invoke, windowOnHost } from "./ipc";
import { convertPhoto, jpegName, photoDecision, photoKind, INPUT_MAX } from "./chat-image";

// ── the rows' shapes ────────────────────────────────────────────────────────

/** `turns::Turn`. `user: null` when the window starts inside the turn. */
export type Turn = {
  /** The turn's own id (`turns::Turn::id`), the same on every read: what
   *  `agent_turn_text` is asked by. Absent from an older host, and from a
   *  turn the host has no id for. */
  id?: string;
  at: number | null; user: string | null; reply: string; tools: string[]; truncated: boolean;
  /** Claude's own entry, never the person's message. Older hosts omit it. */
  notice?: Notice;
  /** The engine launched the conversation on this line (`turns::Engine`): no
   *  person's message, and never to be known by its words. A workspace chat's
   *  and an idea conversation's only; older hosts omit it. */
  engine?: "start" | "fold";
  /** The turn in order (`turns::Step`): absent from a host that predates it. */
  steps?: Step[];
};
export type Notice =
  | { kind: "task"; status: string; summary: string }
  | { kind: "peer_message"; from_name: string; text: string }
  | { kind: "command"; name: string; args: string; output?: string }
  | { kind: "shell"; command: string; output?: string; stderr?: string }
  | { kind: "interrupt" }
  | { kind: "summary"; text: string };
/** `turns::Step`: the reply's blocks, the tools, and what a person was asked
 *  and answered on the way, each at its own time. */
export type Step =
  | { kind: "text"; at: number | null; text: string; cwd?: string }
  | { kind: "user"; at: number | null; text: string }
  | { kind: "tool"; at: number | null; name: string; call_id?: string; summary?: string; failed?: boolean; blocked?: Blocked; detail?: boolean }
  | { kind: "question"; at: number | null; answered_at?: number; questions: AskedQuestion[]; answer?: { how: "picked" | "chat" | "declined"; answers?: QuestionAnswer[] } }
  | { kind: "permission"; at: number | null; answered_at?: number; tool: string; summary?: string; allowed: boolean; scope?: string; note?: string }
  | { kind: "plan"; at: number | null; answered_at?: number; plan: string; plan_file?: string; approved?: boolean; note?: string };
export type AskedQuestion = { header: string; question: string; multi: boolean; options: { label: string; description?: string }[] };
export type QuestionAnswer = { question: string; picked: string[]; typed?: string; note?: string };
export type AskedStep = Extract<Step, { kind: "question" | "permission" | "plan" }>;
/** `agent_turns`' answer; `reason` only when no agent is running. */
/** `ended`: an idea conversation read from its transcript with no session
 *  running (phase S), read-only. */
export type AgentTurns = {
  harness?: string; session?: string; turns: Turn[]; more: boolean; note: string; reason?: string; ended?: boolean; not_started?: boolean;
  /** A Codex lane: driven through its own app-server, or its screen and why (`driver_reason`). */
  driver?: "app-server" | "screen"; driver_reason?: string;
  /** A Codex lane's queued model switch, applied when the running turn ends, and the last one applied. */
  switch_pending?: ModelSwitch | null; switched?: ModelSwitched | null;
};

/** `agent_model_switch`'s queued change (`codexlane::Switch`). */
export type ModelSwitch = { model?: string | null; effort?: string | null; at: number; by: string };
/** One the lane's helper applied (`codexlane::Applied`). */
export type ModelSwitched = { model?: string | null; effort?: string | null; from_model?: string | null; from_effort?: string | null; at: number; by: string };

/** "gpt-x, effort high" / "effort low" / "gpt-x" — the host's `switch_words`. */
export const switchWords = (s: { model?: string | null; effort?: string | null }) =>
  [s.model, s.effort ? `effort ${s.effort}` : null].filter(Boolean).join(", ");

/** Queue (or `cancel`) a Codex lane's model or effort change (`agent_model_switch`):
 *  the host applies it when the running turn ends and never interrupts it. */
export async function switchModel(t: Target, pick: { model?: string; effort?: string; cancel?: boolean }): Promise<string> {
  const r = await invoke<{ note: string }>("agent_model_switch", {
    repo: t.repo, slug: t.slug, session: t.session || null,
    model: pick.model || null, effort: pick.effort || null, cancel: pick.cancel ?? null,
  });
  void loadTurns(t);
  return r.note;
}
/** `prompt::Choice`. `checked` marks a multi-select's box; `text` a choice
 *  that takes free text: `field` IS a text field, `amend` takes an optional
 *  note. `host_only: "text"` on a field means it is empty. `preview` is what
 *  Claude shows beside an option of a `previews` question, its lines and
 *  spacing kept; `preview_hidden` rows of it are cut off in the terminal. */
export type PromptChoice = {
  n: number; label: string; more?: string[]; highlighted: boolean;
  host_only?: "widens" | "text" | "saves" | "spends" | "elsewhere"; checked?: boolean; text?: "field" | "amend";
  preview?: string; preview_hidden?: number;
};
/** A `previews` question's ONE notes field (`prompt::Notes`): `open` while
 *  it has the keyboard in the terminal, `text` once someone typed there. */
export type PromptNotes = { open: boolean; text?: string };
/** What a prompt taller than the pane asks, whole: Claude's own tool call
 *  (its PermissionRequest hook) or a plan's own file. */
export type PromptDetail = { tool: string; input: Record<string, unknown>; from: "hook" | "plan-file" };
export type AgentPrompt =
  | { waiting: false }
  | {
    waiting: true; readable: true; harness: string; session: string; kind: "permission" | "question";
    fingerprint: string; lines: string[]; choices: PromptChoice[]; note: string; multi?: boolean; detail?: PromptDetail;
    /** A list the HARNESS draws: Claude's resume picker (`claude -r`), whose
     *  choices are the conversations on screen; a model or effort list a
     *  `/model` opened (answered for this session only); a dialog a command
     *  opened (`view`: one choice, Close); another list (`menu`). `hidden`
     *  more rows are in the terminal's list. */
    picker?: "resume" | "model" | "effort" | "view" | "menu"; hidden?: number;
    /** Claude's question with a preview per option: `all` (every option's,
     *  from Claude's own call) or `shown` (only the one the terminal shows). */
    previews?: "all" | "shown"; notes?: PromptNotes;
    /** Why Claude asks, a row each (`prompt::Modal.why`): a symlink out of the
     *  project, a rule, a hook. The same rows are in `lines`, except a hook's
     *  on an edit taller than the pane, of which only Claude's `flagged by a
     *  hook` is left. */
    why?: string[];
  }
  | { waiting: true; readable: false; harness: string | null; session: string | null; reason: string; lines?: string[]; note?: string };
export type ReadablePrompt = Extract<AgentPrompt, { readable: true }>;
export type AgentSent = {
  delivered: boolean; queued: boolean; harness: string; session: string; note: string;
  /** Nothing was submitted, and the composer may hold part of it or something else: `note` says. */
  stopped?: boolean;
};
export type AgentAnswer = { answered: true; confirmed: boolean; harness: string; session: string; choice: number; label: string };
/** A multi-select's free-text box, filled: nothing is sent yet. */
export type AgentFilled = { answered: false; harness: string; session: string; choice: number; note: string };
export type AgentAnsweredMany = { answered: true; confirmed: boolean; harness: string; session: string; choices: number[]; labels: string[] };
/** `agent_interrupt`'s answer: stopped, or pressed and not seen to stop. */
export type AgentStopped = {
  interrupted: boolean; unconfirmed?: boolean; harness: string; session: string; note: string;
  /** Claude 2.1.332 REWINDS a message it has not answered when Esc stops it: the
   *  text goes back into its input box. The host cleared the box and hands the
   *  message back here (`cleared`), or could not prove it empty (`cleared:
   *  false`: the text is still in the terminal). */
  restored?: string; cleared?: boolean;
};
/** `agent_attach`'s answer: where the host kept the file, relative to the
 *  place root, and what its bytes are. `name` is the display name, cleaned. */
/** `slash::Command` (`agent_commands`). */
export type SlashCommand = {
  name: string;
  description: string;
  source: "built-in" | "user" | "project" | "plugin";
  plugin?: string;
  tier: "normal" | "sensitive";
  why?: string;
  confirm?: string;
  hint?: string;
  args: boolean;
};
export type AgentCommands = { harness: string; session: string; version?: string | null; measured: string; commands: SlashCommand[]; note: string };
/** `agent_command`: what opened (a prompt's `picker`, or its kind), and the
 *  rows a Codex command printed, which no rollout keeps. */
export type AgentCommandRun = { delivered: boolean; queued: boolean; harness: string; session: string; command: string; opened?: string; output?: string[]; note: string };
/** A command this window ran whose output only the answer carried (Codex's
 *  `/status`): shown as its Command notice until the window goes. */
export type Ran = { id: number; name: string; args: string; output?: string; at: number };

export type AgentAttached = { path: string; bytes: number; sha256: string; kind: "image" | "pdf" | "text"; name?: string };

/** `agent_tool_call`'s answer (`turns::CallDetail`): `input` is a string for a
 *  command and always once `truncated`; `bytes` is its whole length as text. */
export type AgentToolCall = { tool: string; input: unknown; truncated: boolean; bytes: number; call_id: string; harness: string; session: string; note: string };
/** `agent_turn_text`'s answer: `turn` is the turn whole, its words in `steps`
 *  (`reply` is empty), cut only past the host's own much larger cap. */
export type AgentTurnText = { turn_id: string; turn: Turn; harness: string; session: string; note: string };
/** One shortened turn, as far as this window has asked for it. Only a click
 *  asks. `done` is the whole turn, shown in place of the short one by its id;
 *  `gone` says the host no longer reads it (it is in the terminal); a host
 *  without the row is `ChatView.fullOff`'s, for every bubble at once. */
export type FullRead =
  | { state: "loading" }
  | { state: "done"; turn: Turn }
  | { state: "gone" }
  | { state: "failed"; words: string };
/** One call's input, as far as this window has asked for it. */
export type CallRead =
  | { state: "loading" }
  | { state: "done"; text: string; truncated: boolean; bytes: number }
  /** The host no longer has it (`gone`), or has no such row (`words`). */
  | { state: "gone" }
  | { state: "old"; words: string }
  | { state: "failed"; words: string };

/** agents.rs's refusal strings, which the words below key on. */
export const AGENT_ERR = {
  /** `agent_tool_call`: the call has left what is read of the transcript. */
  gone: "gone",
  changed: "the prompt changed",
  noChoice: "no such choice",
  promptUp: "the agent is waiting on a prompt: answer it with agent_answer",
  midInput: "the agent's prompt has unsent text in it (someone is typing there): send nothing until it is empty",
  noComposer: "the agent is not at its prompt (starting, or a screen this host does not recognise): try again shortly",
  fieldHeld: "that choice's text field holds someone's text: answer it at the host, or choose it as it reads with agent_answer",
  multi: "a multi-select: tick its boxes with agent_answer_many",
  notMulti: "not a multi-select: answer it with agent_answer",
  notesOpen: "someone has this question's notes field open in the terminal: answer it at the host",
  noBox: "name at least one box to tick",
  /** `agent_send` / `agent_turns` naming a session no agent of the place runs in. Kept as "place": the iOS app matches it. */
  noLanePrefix: "no agent this place launched is running in ",
  /** `agent_turns` for pi. */
  turnsUnsupportedPrefix: "agent_turns reads Claude's, Codex's and Kimi's transcripts;",
  /** `agent_interrupt` with no turn running. */
  notBusy: "the agent is not working on a turn: there is nothing to stop",
  /** `agent_interrupt` while the terminal's input holds a draft. */
  stopDraft: "the agent's prompt has unsent text in it (someone is typing there), which hides whether a turn is running: stop it at the host",
  /** `agent_interrupt` for pi. */
  stopUnsupportedPrefix: "agent_interrupt stops Claude's, Codex's and Kimi's turns;",
  /** `agent_interrupt` in a place with no agent running. */
  noAgent: "no agent is running in this place",
  /** How `agent_turns` ends for a Claude with no session yet (`the claude in
   *  <session> has written no session file yet`): its resume picker is up,
   *  or it is starting. */
  noSessionYet: "has written no session file yet",
  /** A desk chat whose session is up with no Claude in it yet: pane 0 is
   *  still the launch shell (`agents::ERR_NOT_STARTED`). */
  notStarted: "claude has not started in this conversation yet; its terminal shows what it is waiting on",
} as const;

/** `harness::LINE_MAX`. */
export const SEND_MAX = 4 * 1024;
/** `harness::MESSAGE_MAX`. */
export const MESSAGE_MAX = 16 * 1024;

/** What `agent_send` takes for one harness. */
export type SendRules = { lineBreaks: boolean; maxBytes: number };
export const ONE_LINE: SendRules = { lineBreaks: false, maxBytes: SEND_MAX };

/** `harness::line_breaks_proved`: what this build's own host takes. */
const ON_THIS_HOST: Record<string, SendRules> = {
  claude: { lineBreaks: true, maxBytes: MESSAGE_MAX },
  codex: { lineBreaks: true, maxBytes: MESSAGE_MAX },
};

/** What `agent_send` takes for `harness`. A window on its own host's engine is
 *  one build with it. A paired host says, on its `ok` (`caps`, iOS's shape:
 *  every key optional, a harness's own entry wins); one that says nothing is an
 *  older host, which takes one line. A value that makes no sense is ignored. */
export function sendRulesFor(harness: string, remote: boolean, caps: unknown): SendRules {
  if (!remote) return ON_THIS_HOST[harness] ?? ONE_LINE;
  const r = { ...ONE_LINE };
  if (!caps || typeof caps !== "object") return r;
  const c = caps as { harnesses?: Record<string, unknown> };
  const own = c.harnesses && typeof c.harnesses === "object" ? c.harnesses[harness] : undefined;
  for (const e of [c, own] as ({ line_breaks?: unknown; max_bytes?: unknown } | undefined)[]) {
    if (!e || typeof e !== "object") continue;
    if (typeof e.line_breaks === "boolean") r.lineBreaks = e.line_breaks;
    if (typeof e.max_bytes === "number" && Number.isInteger(e.max_bytes) && e.max_bytes >= SEND_MAX) r.maxBytes = e.max_bytes;
  }
  return r;
}
/** `turns::MAX_TURNS`: the most one `agent_turns` answers. */
export const TURNS_MAX = 20;

// ── attachments (docs/proposals/chat-attachments.md) ────────────────────────

/** `attach::MAX_BYTES`: the most one uploaded file may hold. HEIC inputs may
 *  be larger; their converted JPEG must fit this cap before upload. */
export const ATTACH_MAX = 8 * 1024 * 1024;
export const WORKSPACE_ATTACH_MAX = 4 * 1024 * 1024;
const PLACE_ATTACH_PREFIX = ".worktrees-attachments/";
const WORKSPACE_ATTACH_PREFIX = "memory/files/";
/** The longest `path` `agent_attach` answers:
 *  `.worktrees-attachments/<yyyymmdd>-<16 hex>.<ext>`, `webp` the longest
 *  extension. A message is measured with every path this long BEFORE any
 *  upload, so a line the host would refuse never leaves files behind. */
export const ATTACH_PATH_MAX = 53;
/** The most files one message carries. A place holds 50. */
export const ATTACH_PER_MESSAGE = 10;
/** `agent_attach`'s refusal tokens (`attach::ERR_*`, `budget::ATTACH_BUDGET`):
 *  each is followed by `: <detail>`, except `unsafe`, which stands alone. */
export const ATTACH_ERR = {
  type: "attach-type", size: "attach-size", files: "attach-files", bytes: "attach-bytes",
  budget: "attach-budget", unsafe: "attach-unsafe",
} as const;

/** The lead-in of a message that is only attachments. */
export const attachLead = (n: number) => (n === 1 ? "Look at the attached file." : "Look at the attached files.");

/** The ONE line a message with attachments is sent as (the iOS app's shape
 *  too): the text, or the lead-in when there is none, then
 *  ` [attached: <path>, <path>]`, the paths in upload order. */
export function attachLine(text: string, paths: string[]): string {
  if (!paths.length) return text;
  const lead = text.trim() ? text.replace(/\s+$/u, "") : attachLead(paths.length);
  return `${lead} [attached: ${paths.join(", ")}]`;
}

/** Why the message would be refused, checked BEFORE anything is uploaded:
 *  the text by today's rule, then the line it becomes with `n` attachments,
 *  every path at its longest. */
export function attachProblem(text: string, n: number, rules: SendRules = ONE_LINE, prefix = PLACE_ATTACH_PREFIX, quote?: string | null): string | null {
  const own = draftProblem(text, "message", rules);
  if (own || (!n && !quote)) return own;
  if (n > ATTACH_PER_MESSAGE) return `At most ${ATTACH_PER_MESSAGE} files in one message.`;
  const paths = Array.from({ length: n }, () => "x".repeat(ATTACH_PATH_MAX - PLACE_ATTACH_PREFIX.length + prefix.length));
  const line = withQuote(quote, attachLine(text, paths));
  if (n && bytes(line) > rules.maxBytes) {
    return `Too long with ${n === 1 ? "the attachment" : `${n} attachments`}: ${bytes(line).toLocaleString()} of ${rules.maxBytes.toLocaleString()} bytes.`;
  }
  return draftProblem(line, "message", rules);
}

/** A size in words: `512 B`, `34 KB`, `2.4 MB`. */
export function sizeWords(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${Math.round(n / 1024)} KB`;
  return `${(n / (1024 * 1024)).toFixed(n < 10 * 1024 * 1024 ? 1 : 0).replace(/\.0$/, "")} MB`;
}

/** What a refused upload says under the field: `name` is the file's. */
export function attachWords(err: string, name: string, scope: "workspace" | "idea" | "place" = "place"): SendWords {
  const detail = (tok: string) => err.slice(tok.length + 2);
  const shown = `“${name}”`;
  if (err.startsWith(`${ATTACH_ERR.type}: `)) {
    const what = detail(ATTACH_ERR.type).replace(/ \(accepted: [^)]*\)$/, "");
    const convert = /^(HEIC|HEIF|AVIF)$/.test(what) ? " Export it as JPEG or PNG first." : "";
    return { line: `Not attached: ${shown} is ${what}. Attach PNG, JPEG, GIF, WebP, PDF or text.${convert}` };
  }
  if (err.startsWith(`${ATTACH_ERR.size}: `)) return { line: `Not attached: ${shown} is over the ${sizeWords(Number(detail(ATTACH_ERR.size)))} limit.` };
  if (err.startsWith(`${ATTACH_ERR.files}: `)) {
    return { line: `Not attached: this lane already holds ${detail(ATTACH_ERR.files)} attachments. Each is removed after 7 days.` };
  }
  if (err.startsWith(`${ATTACH_ERR.bytes}: `)) {
    return { line: `Not attached: this lane’s attachments already take ${sizeWords(Number(detail(ATTACH_ERR.bytes)))}. Each is removed after 7 days.` };
  }
  if (err.startsWith(`${ATTACH_ERR.budget}: `)) return { line: `Not attached: too much was uploaded too quickly. Try again in ${detail(ATTACH_ERR.budget)} s.` };
  if (err === ATTACH_ERR.unsafe) {
    if (scope === "workspace") return { line: "Not attached: this workspace’s memory/files folder isn’t safe to write to.", terminal: true };
    if (scope === "idea") return { line: "Not attached: this conversation’s files folder isn’t safe to write to.", terminal: true };
    return { line: "Not attached: this lane’s .worktrees-attachments folder isn’t safe to write to (a link, or a folder git would show).", terminal: true };
  }
  return { line: `Not attached: ${err}` };
}

/** A file picked, pasted or dropped, until its message is sent. `path` once
 *  the host has it: a retry after a failed send does not upload it again. */
export type Attachment = { id: number; name: string; size: number; file: Blob; state: "preparing" | "ready" | "uploading" | "attached" | "failed"; path?: string; converted?: boolean };

// ── the composer's rule ─────────────────────────────────────────────────────

export const bytes = (text: string) => new TextEncoder().encode(text).length;

/** Why `agent_send` would refuse a message, or `agent_answer_text` an answer or
 *  a note, in words, or null. A message is `harness::typed_line_ok`'s (MCP
 *  `send` shares it): the composer, where a leading `/ @ ! #` runs something.
 *  An answer or a note goes into a field the prompt itself opened, where
 *  `# ! @` are text (measured on Claude 2.1.331), so it is
 *  `harness::typed_answer_ok`'s: the same character rule, and only `/`
 *  refused. Checked before the line leaves so a refusal is explained where it
 *  is typed. A pasted draft is never changed to make it pass. `what` names the
 *  thing typed: a message, an answer, a note. */
export function draftProblem(text: string, what: "message" | "answer" | "note" = "message", rules: SendRules = ONE_LINE): string | null {
  if (!text.trim()) return null;
  const one = `${what === "answer" ? "an" : "a"} ${what}`;
  if (rules.lineBreaks) {
    if (/\p{Cc}/u.test(text.replace(/[\r\n]/g, ""))) return `Remove the tabs and other control characters: ${one} can’t hold them.`;
  } else if (/\p{Cc}/u.test(text)) return `Use one line: ${one} can’t hold line breaks, tabs or other control characters.`;
  if (/[\p{Cf}\p{Zl}\p{Zp}]/u.test(text)) return "Remove the invisible formatting characters: the agent would read something other than what you see.";
  if (bytes(text) > rules.maxBytes) return `Too long: ${bytes(text).toLocaleString()} of ${rules.maxBytes.toLocaleString()} bytes.`;
  const lead = text.trimStart()[0];
  if (lead === "/") return `Slash commands run in the terminal: ${one} can’t start with /.`;
  if (what === "message" && "@!#".includes(lead)) {
    return `${one[0].toUpperCase()}${one.slice(1)} can’t start with ${lead}: at the agent’s prompt that runs something, it is not ${one}.`;
  }
  return null;
}

/** What a refused or unconfirmed send says under the field. `terminal` offers
 *  the way back; `prompt` re-reads the prompt the refusal says is up. */
export type SendWords = { line: string; terminal?: boolean; prompt?: boolean; join?: boolean;
  /** A stop's message that Claude took back, when the person's own draft was not
   *  empty to take it: "Put it back" puts it in front of that draft. */
  putBack?: string };
/** What a refused or unconfirmed answer says on the card. */
export type Words = SendWords;

export function sendWords(err: string, agent: string): SendWords {
  if (err === AGENT_ERR.promptUp) return { line: `${agent} is waiting on the prompt above. Answer it first.`, prompt: true };
  if (err === AGENT_ERR.midInput) {
    return { line: `${agent}’s input already has text in it, typed in the terminal. Send it or clear it there, then try again.`, terminal: true };
  }
  if (err === AGENT_ERR.noComposer) return { line: `${agent} isn’t at its prompt yet (starting up, or a screen this app doesn’t know). Try again in a moment.`, terminal: true };
  if (err === AGENT_ERR.notStarted) return { line: "Claude hasn’t started here yet. Its terminal shows what it is waiting on.", terminal: true };
  if (err.startsWith(AGENT_ERR.noLanePrefix)) return { line: "No agent is running in this lane." };
  // A host that takes one line here, whatever this client believed: an older
  // host's own words, and a dead end without the way out.
  if (err.includes("only ONE line is typed")) return { line: `${agent} takes one line at a time here. Join the lines to send this.`, join: true };
  // typed_line_ok's own words, should the client's check ever drift from it.
  if (err.startsWith("text ")) return { line: `Not sent: ${err}.` };
  return { line: `Not sent: ${err}`, terminal: true };
}

/** What a refused answer says on the card. `prompt` re-reads the prompt: the
 *  refusal says it is not the one the card shows. The `…answer it at the
 *  host` family typed nothing, or nothing confirmed, and so says to look. */
export function answerWords(err: string): Words {
  if (err === AGENT_ERR.changed || err === AGENT_ERR.noChoice || / is not one of the boxes$/.test(err)) return { line: CHANGED, prompt: true };
  if (err === AGENT_ERR.fieldHeld) {
    return { line: "Someone has typed into this choice’s field in the terminal. Answer it there, or pick the choice as it reads now.", terminal: true, prompt: true };
  }
  if (err === AGENT_ERR.multi) return { line: "This prompt is a multi-select: tick its boxes, then send them.", prompt: true };
  if (err === AGENT_ERR.notMulti) return { line: "This prompt is no longer a multi-select. It has been read again.", prompt: true };
  if (err === AGENT_ERR.notesOpen) return { line: "Someone is typing a note into this question in the terminal. Answer it there.", terminal: true, prompt: true };
  if (err === AGENT_ERR.noBox) return { line: "Tick at least one box." };
  if (/ takes no text: /.test(err)) return { line: "This choice takes no note. Send it without one.", prompt: true };
  if (/ is the free-text box: /.test(err)) return { line: "Type your own answer in its box before sending it." };
  if (/ text field did not open; /.test(err)) return { line: "The choice’s text field didn’t open, so nothing was typed. Answer it in the terminal.", terminal: true, prompt: true };
  if (/ could not be seen there; /.test(err)) {
    return { line: "The text was typed into the field but couldn’t be seen there, so nothing was sent. Look at the terminal before answering again.", terminal: true, prompt: true };
  }
  if (/ can change what the agent may do from now on, so only the host can make it$/.test(err)) return { line: "Only the host can make this choice: it changes what the agent may do from now on.", terminal: true };
  if (/ opens a text field in the prompt — answer it at the host$/.test(err)) return { line: "This choice opens a text field the app can’t fill. Answer it in the terminal.", terminal: true };
  if (/; nothing was (sent|confirmed|typed) — answer it at the host$/.test(err) || / — answer it at the host$/.test(err)) {
    return { line: `Nothing was answered: ${err.replace(/ — answer it at the host$/, "")}. Answer it in the terminal.`, terminal: true, prompt: true };
  }
  if (err.startsWith("text ")) return { line: `Not sent: ${err}.` };
  return { line: `Not confirmed: ${err}. Check the terminal before answering again.`, terminal: true, prompt: true };
}

/** The words for a send that typed the line and could not see it submitted. */
export const UNCONFIRMED = "Not confirmed: look at the terminal. If your message is in the agent’s input or is already being answered, don’t send it again; if the input is empty, send it once more.";

/** What a stop says under the field: done, refused, or pressed and not
 *  seen to land. `terminal` offers the way back, where it can be stopped by
 *  hand; `prompt` re-reads the prompt the refusal says is up. */
export function stopWords(err: string, agent: string): SendWords {
  if (err === AGENT_ERR.notBusy) return { line: `${agent} isn’t working on a turn, so there was nothing to stop.` };
  if (err === AGENT_ERR.promptUp) return { line: `${agent} is waiting on the prompt above, and stopping would cancel it. Answer it instead.`, prompt: true };
  if (err === AGENT_ERR.stopDraft) {
    return { line: `${agent}’s input has text in it, typed in the terminal, which hides whether it is working. Stop it in the terminal.`, terminal: true };
  }
  if (err === AGENT_ERR.noComposer) return { line: `${agent} isn’t at its prompt (starting up, or a screen this app doesn’t know). Stop it in the terminal.`, terminal: true };
  if (err.startsWith(AGENT_ERR.stopUnsupportedPrefix)) return { line: `${agent} can’t be stopped from here yet. Stop it in the terminal.`, terminal: true };
  if (err === AGENT_ERR.noAgent) return { line: "No agent is running in this lane." };
  return { line: `Not stopped: ${err}`, terminal: true };
}

/** A stop that pressed Esc and could not see the turn end. Never retried. */
export const STOP_UNCONFIRMED = (agent: string) => `Esc was sent once, but ${agent} wasn’t seen to stop. Look at the terminal before stopping it again.`;

// ── the conversation ────────────────────────────────────────────────────────

/** A message `agent_send` confirmed, held until the transcript has it.
 *  `held`: when each copy of this text the window already held was written,
 *  taken as the send began. Those are earlier messages, never this one's echo. */
export type Pending = { id: number; text: string; sentAt: number; queued: boolean; held?: number[] };
/** An answer this window sent: the choice (a field's: its text), and the
 *  note that rode on it. `resumed`: a conversation picked in Claude's resume
 *  picker, with the picker's row about it (age · branch · size) — no
 *  transcript ever records that pick, so this line stays. */
export type Answered = { label: string; note?: string; at: number; confirmed: boolean; resumed?: string };

/** One tool call as the chat draws it: its name, what it did in a line
 *  (`turns::Step`'s `summary`: absent from an older host, for an MCP tool,
 *  and for a call whose line the host left out to stay in budget), and
 *  whether its result says it failed. `call_id` is the call's own id, the
 *  same on every read, and `detail` says `agent_tool_call` has more to show
 *  for it. Text only, never markup. */
export type ToolCall = { name: string; call_id?: string; summary?: string; failed?: boolean; blocked?: Blocked; detail?: boolean };

/** Who refused a call nobody was asked about (`turns::Blocked`): `auto-mode`,
 *  `rule`, `hook` or `other`, and the classifier's category when it named one.
 *  Absent from an older host, whose call is just `failed`. */
export type Blocked = { by: string; reason?: string };

/** A blocked call in words: "Blocked by auto mode (destructive or unwanted
 *  actions)". The host's `by` and `reason` are data: a name this build does not
 *  know is "Blocked", and a reason is drawn only as a plain slug. */
export function blockedWords(b: Blocked): string {
  const by = b.by === "auto-mode" ? " by auto mode" : b.by === "rule" ? " by a rule" : b.by === "hook" ? " by a hook" : "";
  const why = b.reason && /^[a-z_-]{1,64}$/.test(b.reason) ? ` (${b.reason.replace(/[_-]/g, " ")})` : "";
  return `Blocked${by}${why}`;
}

export type Item =
  | { k: "sep"; key: string; at: number }
  | { k: "earlier"; key: string }
  | { k: "user"; key: string; text: string; at: number | null; midTurn?: boolean; cut?: true; turnId?: string; engine?: Turn["engine"] }
  | { k: "notice"; key: string; notice: Notice; at: number | null }
  | { k: "reply"; key: string; text: string; cwd?: string; tools: string[]; calls: ToolCall[]; truncated: boolean; at: number | null; label: boolean; turnId?: string }
  | { k: "asked"; key: string; step: AskedStep; label: boolean }
  | { k: "answer"; key: string; step: AskedStep }
  | { k: "answered"; key: string; a: Answered }
  | { k: "pending"; key: string; p: Pending; caughtUp: boolean };

/** The host cut this turn's reply, as far as the turn can say. A reply's
 *  `text` steps share `HOST_TEXT_MAX`: a cut one ends in the ellipsis, one that
 *  used the budget exactly has the later ones dropped without a mark, so a
 *  turn whose kept words reach the cap may have lost more. A turn with no steps
 *  is its `reply`, cut by `clip_to` the same way. */
const replyCut = (t: Turn) => {
  if (!t.truncated) return false;
  if (!t.steps?.length) return [...t.reply].length > HOST_TEXT_MAX && t.reply.endsWith("…");
  const texts = t.steps.filter((s) => s.kind === "text") as Extract<Step, { kind: "text" }>[];
  return texts.reduce((n, s) => n + [...s.text].length, 0) >= HOST_TEXT_MAX;
};
/** What the user's bubble says is cut, and the reply's note is for: a turn
 *  `truncated` only because of its prompt leaves a whole reply alone. A cut
 *  nothing here accounts for (a long plan, a question's text) stays the reply's. */
const replyShort = (t: Turn) => t.truncated && (!userCut(t) || replyCut(t));
/** The host cut this turn's prompt (`clip_to`: the cap's characters and an
 *  ellipsis). */
const userCut = (t: Turn) => t.truncated && !t.notice && t.user !== null && t.user.endsWith("…") && [...t.user].length === HOST_TEXT_MAX + 1;
const GAP_S = 5 * 60;
const sameDay = (a: number, b: number) => new Date(a * 1000).toDateString() === new Date(b * 1000).toDateString();

/** Turns oldest first, with a time separator at a gap of more than five
 *  minutes or a new day, this window's answers where they fall in time, and
 *  the messages the transcript has not shown yet at their send time. A turn with
 *  `steps` is drawn in their order: each reply block at its own time, the
 *  tools after the block they followed, and every question, permission and
 *  plan a person answered as what was asked and then the answer.
 *
 *  Keys name what an item IS (its turn's time, its step's time), never where
 *  it sits in the window: `agent_turns` answers the latest `TURNS_MAX`, so a
 *  new turn pushes the oldest off the top, and a key by position handed every
 *  row the next turn's content. React rewrote the whole list in place, and
 *  the browser's scroll anchoring held a row that now said something else
 *  (docs/proposals/chat-session-view.md §7). A second thing at the same
 *  second gets `~1`, `~2`. */
export function itemsOf(shortTurns: Turn[], answered: Answered[], pending: Pending[], busy = false, full: Record<string, FullRead> = {}): Item[] {
  // A turn asked for whole is drawn from what the host gave, by its id, so a
  // re-read of the short turns never snaps it back; the ids still offered a
  // button are the turns not read whole yet.
  const turns = shortTurns.map((t) => { const f = t.id ? full[t.id] : undefined; return f?.state === "done" ? { ...f.turn, id: t.id } : t; });
  const offer = (t: Turn) => (t.id && t.truncated && full[t.id]?.state !== "done" ? t.id : undefined);
  const out: Item[] = [];
  const taken = new Map<string, number>();
  const idOf = (base: string) => {
    const n = taken.get(base) ?? 0;
    taken.set(base, n + 1);
    return n ? `${base}~${n}` : base;
  };
  let prevAt: number | null = null;
  let lastWasAgent = false;
  const queue = [...answered];
  const flushAnswered = (beforeSec: number | null) => {
    while (queue.length && (beforeSec === null || queue[0].at / 1000 < beforeSec)) {
      const a = queue.shift()!;
      out.push({ k: "answered", key: `a${a.at}`, a });
      lastWasAgent = false;
    }
  };
  const sep = (at: number | null, key: string) => {
    if (at === null) return;
    if (prevAt === null || at - prevAt > GAP_S || !sameDay(at, prevAt)) out.push({ k: "sep", key, at });
    prevAt = at;
  };
  turns.forEach((t) => {
    const i = idOf(`${t.at ?? "-"}`);
    if (t.at !== null) flushAnswered(t.at);
    sep(t.at, `s${i}`);
    if (t.notice) {
      out.push({ k: "notice", key: `n${i}`, notice: t.notice, at: t.at });
      lastWasAgent = t.notice.kind === "peer_message";
    } else if (t.user === null) out.push({ k: "earlier", key: `e${i}` });
    else {
      out.push({ k: "user", key: `u${i}`, text: t.user, at: t.at, ...(t.engine ? { engine: t.engine } : {}), ...(userCut(t) ? { cut: true as const, ...(offer(t) ? { turnId: offer(t) } : {}) } : {}) });
      lastWasAgent = false;
    }
    if (!t.steps?.length) {
      if (t.reply || t.tools.length || replyShort(t)) {
        out.push({ k: "reply", key: `r${i}`, text: t.reply, tools: t.tools, calls: t.tools.map((name) => ({ name })), truncated: replyShort(t), at: t.at, label: !lastWasAgent, ...(replyShort(t) && offer(t) ? { turnId: offer(t) } : {}) });
        lastWasAgent = true;
      }
      return;
    }
    let reply: Extract<Item, { k: "reply" }> | null = null;
    t.steps.forEach((st) => {
      // By the step's time, not its index: a turn the host's byte window
      // starts inside loses its first steps as the transcript grows.
      const key = idOf(`${i}.${st.at ?? "-"}`);
      if (st.kind === "text" || st.kind === "tool") {
        if (st.kind === "text" || !reply) {
          if (st.at !== null) { flushAnswered(st.at); sep(st.at, `s${key}`); }
          reply = { k: "reply", key: `r${key}`, text: st.kind === "text" ? st.text : "", ...(st.kind === "text" && st.cwd ? { cwd: st.cwd } : {}), tools: [], calls: [], truncated: false, at: st.at, label: !lastWasAgent };
          out.push(reply);
          lastWasAgent = true;
        }
        if (st.kind === "tool") {
          reply.tools.push(st.name);
          reply.calls.push({
            name: st.name, ...(st.call_id ? { call_id: st.call_id } : {}), ...(st.summary ? { summary: st.summary } : {}),
            ...(st.failed ? { failed: true } : {}), ...(st.blocked ? { blocked: st.blocked } : {}), ...(st.detail ? { detail: true } : {}),
          });
        }
        return;
      }
      if (st.kind === "user") {
        reply = null;
        if (st.at !== null) { flushAnswered(st.at); sep(st.at, `s${key}`); }
        out.push({ k: "user", key: `u${key}`, text: st.text, at: st.at, midTurn: true });
        lastWasAgent = false;
        return;
      }
      reply = null;
      // Not answered yet: the live card is where it is shown.
      if (st.answered_at === undefined) return;
      if (st.at !== null) sep(st.at, `s${key}`);
      out.push({ k: "asked", key: `q${key}`, step: st, label: !lastWasAgent });
      out.push({ k: "answer", key: `a${key}`, step: st });
      lastWasAgent = false;
    });
    if (replyShort(t)) {
      const last = [...out].reverse().find((it) => it.k === "reply") as Extract<Item, { k: "reply" }> | undefined;
      if (last) {
        last.truncated = true;
        if (offer(t)) last.turnId = offer(t);
      }
    }
  });
  flushAnswered(null);
  // A pending fallback is still a message at its send time. Insert it before
  // the next timed item, including that item's day separator, so a transcript
  // that never records it cannot push it below hours of later conversation.
  const itemAt = (it: Item): number | null => {
    switch (it.k) {
      case "sep": case "user": case "reply": case "notice": return it.at;
      case "asked": return it.step.at;
      case "answer": return it.step.answered_at ?? it.step.at;
      case "answered": return it.a.at / 1000;
      case "pending": return it.p.sentAt / 1000;
      case "earlier": return null;
    }
  };
  for (const p of [...pending].sort((a, b) => a.sentAt - b.sentAt)) {
    // A later turn is known to have ended once another turn starts, or once
    // the agent is idle. A partial reply on a busy turn proves neither.
    const caughtUp = turns.some((t, i) => t.at !== null && t.at >= Math.floor(p.sentAt / 1000)
      && (i < turns.length - 1 || !busy));
    const at = p.sentAt / 1000;
    const next = out.findIndex((it) => { const time = itemAt(it); return time !== null && time > at; });
    out.splice(next < 0 ? out.length : next, 0, { k: "pending", key: `p${p.id}`, p, caughtUp });
  }
  return out;
}

/** This window's answers the transcript has not shown yet: newest first,
 *  each taking the newest answered step not already taken that was
 *  answered after it was sent (less the host's clock skew). Whatever
 *  answered a prompt, the transcript's record of it is the one shown. */
export function settleAnswered(answered: Answered[], turns: Turn[]): Answered[] {
  const times = turns.flatMap((t) => (t.steps ?? []).flatMap((s) => ("answered_at" in s && s.answered_at !== undefined ? [s.answered_at] : [])));
  times.sort((a, b) => b - a);
  const taken = new Set<number>();
  const keep: Answered[] = [];
  for (const a of [...answered].sort((x, y) => y.at - x.at)) {
    const after = Math.floor(a.at / 1000) - SKEW_S;
    const hit = times.findIndex((t, i) => !taken.has(i) && t >= after);
    if (hit >= 0) taken.add(hit);
    else keep.push(a);
  }
  return keep.sort((x, y) => x.at - y.at);
}

/** How a question was answered, in a line. */
export function questionAnswerWords(st: Extract<Step, { kind: "question" }>): string {
  const a = st.answer;
  if (!a) return "Answered";
  if (a.how === "chat") return "Chat about this";
  if (a.how === "declined") return "Declined to answer";
  const parts = (a.answers ?? []).map((x) => [...x.picked, ...(x.typed ? [x.typed] : [])].join(", "));
  return parts.filter(Boolean).join(" · ") || "Answered";
}

/** How a permission was answered, in a line. */
export function permissionAnswerWords(st: Extract<Step, { kind: "permission" }>): string {
  if (!st.allowed) return "No";
  return st.scope && st.scope !== "once" ? `Yes, for this ${st.scope === "session" ? "session" : st.scope}` : "Yes";
}

/** Whether a turn's calls are drawn as rows (a name and its line) rather
 *  than the bare name chips an older host's turns get: any call says what
 *  it did, or that it failed. */
export const callsSay = (calls: ToolCall[]) => calls.some((c) => !!c.summary || !!c.failed || !!c.blocked);

/** The rows a turn shows before "+N more". A fold never hides one row:
 *  up to one more than this, every call shows. */
export const CALLS_SHOWN = 3;

/** The calls shown, folded or not, and what the fold hides: how many, and
 *  how many of those failed, so a failure is never folded out of sight. */
export function foldCalls(calls: ToolCall[], open: boolean): { shown: ToolCall[]; hidden: number; hiddenFailed: number; folds: boolean } {
  const folds = calls.length > CALLS_SHOWN + 1;
  const shown = folds && !open ? calls.slice(0, CALLS_SHOWN) : calls;
  const rest = calls.slice(shown.length);
  return { shown, hidden: rest.length, hiddenFailed: rest.filter((c) => c.failed).length, folds };
}

/** What names each call while it is open, the same whatever a re-read does
 *  to the list around it: its own id, or on a host that sends none, what it
 *  says within its reply. An index would hand an open row to its neighbour
 *  when a turn the host's byte window starts inside loses its first steps. */
export function callKeys(calls: ToolCall[], itemKey: string): string[] {
  const taken = new Map<string, number>();
  return calls.map((c) => {
    const base = c.call_id ?? `${itemKey}|${c.name}|${c.summary ?? ""}`;
    const n = taken.get(base) ?? 0;
    taken.set(base, n + 1);
    return n === 0 && c.call_id ? base : `${base}|${n}`;
  });
}

/** A call the host can say more about. Without both, there is nothing to ask for. */
export const callFetches = (c: ToolCall) => !!c.detail && !!c.call_id;

/** A call's input as it is drawn: a command as itself, and the structured
 *  input of any other tool pretty-printed. Plain text either way. */
export const inputText = (input: unknown) => (typeof input === "string" ? input : JSON.stringify(input, null, 2));

/** A turn's calls in words, for its group's label: "Used Bash, Read and
 *  Edit." and, when any failed, how many. */
export function callsWords(calls: ToolCall[]): string {
  const names = [...new Set(calls.map((c) => c.name))];
  if (!names.length) return "";
  const used = names.length === 1 ? `Used ${names[0]}.` : `Used ${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}.`;
  const failed = calls.filter((c) => c.failed).length;
  return failed ? `${used} ${failed === 1 ? "One call" : `${failed} calls`} failed.` : used;
}

/** `text` with the place's root taken off each path that starts with it:
 *  at the start, as the permission card shows its path, or after a space,
 *  a quote, `=`, `(`, `,` or `;`, where a command, `<pattern> in <path>` or
 *  a patch's file list puts one. The title keeps the line as sent. */
export function underRoot(text: string, root: string): string {
  const r = root.replace(/\/+$/, "");
  if (!r) return text;
  const esc = `${r}/`.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return text.replace(new RegExp(`(^|[\\s"'=(,;])${esc}`, "g"), "$1");
}

/** How far the host's clock may run behind when a pending message is matched. */
const SKEW_S = 120;

/** The person's messages a transcript holds: normal user turns, and those
 *  absorbed mid-turn. */
const messagesOf = (turns: Turn[]) => turns.flatMap((t) => [
  ...(t.user === null ? [] : [{ text: t.user, at: t.at }]),
  ...(t.steps ?? []).flatMap((s) => s.kind === "user" ? [{ text: s.text, at: s.at }] : []),
]);

/** `turns::TEXT_MAX`, which `chatsend-check` holds to turns.rs: the code points
 *  the host keeps of a long message, before its ellipsis. */
export const HOST_TEXT_MAX = 4000;

/** Whether a transcript's message is this sent line. The record is not the
 *  line as sent: Claude trims it (14 of 50 sends measured ended in a space, each
 *  recorded without it), and the host cuts a long one to `HOST_TEXT_MAX` code
 *  points and an ellipsis. Compared exactly, those never settled. Only that
 *  exact shape counts as a cut: a person can end a message in `…` too. */
function isRecordOf(sent: string, record: string): boolean {
  // A record is LF: the host makes CRLF and CR that before it types anything.
  const s = sent.replace(/\r\n?/g, "\n").trim();
  const r = record.replace(/\r\n?/g, "\n").trim();
  if (s === r) return true;
  return r.endsWith("…") && [...r].length === HOST_TEXT_MAX + 1 && s.startsWith(r.slice(0, -1));
}

/** Drop the pending messages the transcript now holds: newest first, each
 *  taking the newest unmatched normal user turn or absorbed mid-turn message
 *  with its text written after the send began and not already held when it
 *  began. One record settles one copy. */
export function settlePending(pending: Pending[], turns: Turn[]): Pending[] {
  const messages = messagesOf(turns);
  const taken = new Set<number>();
  const keep: Pending[] = [];
  for (const p of [...pending].sort((a, b) => b.sentAt - a.sentAt)) {
    const after = Math.floor(p.sentAt / 1000) - SKEW_S;
    const held = [...(p.held ?? [])];
    let hit = -1;
    for (let i = messages.length - 1; i >= 0; i--) {
      const m = messages[i];
      if (taken.has(i) || !isRecordOf(p.text, m.text) || (m.at ?? 0) < after) continue;
      const earlier = held.indexOf(m.at as number);
      if (earlier >= 0) { held.splice(earlier, 1); continue; }
      hit = i;
      break;
    }
    if (hit >= 0) taken.add(hit);
    else keep.push(p);
  }
  return keep.sort((a, b) => a.sentAt - b.sentAt);
}

const clock = (ms: number) => new Date(ms).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
export const clockOf = (sec: number) => clock(sec * 1000);
export const clockMs = clock;

/** "Today 9:36", "Yesterday 18:02", or the date. */
export function dayLabel(at: number, now = Date.now()): string {
  const d = new Date(at * 1000);
  const t = clockOf(at);
  if (d.toDateString() === new Date(now).toDateString()) return `Today ${t}`;
  if (d.toDateString() === new Date(now - 86400_000).toDateString()) return `Yesterday ${t}`;
  return `${d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" })} ${t}`;
}

/** The rows above a prompt's choices: every row down to its first choice,
 *  their shared indent dropped. The choices are the buttons, and what follows
 *  them is the harness's key hints. A drawing this cannot place shows whole. */
export function promptBody(p: ReadablePrompt): string[] {
  const first = p.choices[0];
  const at = first ? p.lines.findIndex((l) => new RegExp(`^\\s*(?:[❯›▶→]\\s*)?${first.n}\\.\\s`).test(l)) : -1;
  const rows = at > 0 ? p.lines.slice(0, at) : [...p.lines];
  while (rows.length && !rows[rows.length - 1].trim()) rows.pop();
  const indent = Math.min(...rows.filter((l) => l.trim()).map((l) => l.length - l.trimStart().length));
  return rows.map((l) => (Number.isFinite(indent) ? l.slice(indent) : l));
}

/** A prompt shown beside its `detail`: the rows from the last rule down (the
 *  question itself), and the clipped part above it, which the detail shows
 *  whole. No rule, and every row is the question. */
export function splitAtRule(rows: string[]): { above: string[]; question: string[] } {
  let at = -1;
  rows.forEach((l, i) => { if (/^\s*[╌─━▔┄]{8,}\s*$/.test(l)) at = i; });
  const question = rows.slice(at + 1);
  return at < 0 || !question.some((l) => l.trim()) ? { above: [], question: rows } : { above: rows.slice(0, at + 1), question };
}

/** The reason for asking that the rows shown do not already say. */
export const whyUnsaid = (p: ReadablePrompt, shown: string[]): string =>
  (p.why ?? []).filter((w) => !shown.some((l) => l.includes(w))).join(" ");

/** How a choice is answered from this window, and whether it can be:
 *  - `plain`: `agent_answer`. A field someone has typed into reads as its
 *    text, and is sent as it reads.
 *  - `field`: an empty text field ("Type something."): `agent_answer_text`,
 *    and only with text, because the empty choice answers nothing.
 *  - `amend`: plain, or with a note through `agent_answer_text`.
 *  The console may make a `widens` choice (agents.rs lets `is_console()`
 *  through); a window driving a paired host may not. A field the reader
 *  cannot fill (`host_only: text` and no `text`, kimi's) is the terminal's. */
export type ChoiceWay = { open: boolean; how: "plain" | "field" | "amend"; note?: string };
export function choiceOpen(c: PromptChoice): ChoiceWay {
  if (c.host_only === "text" && c.text !== "field") return { open: false, how: "plain", note: "Opens a text field: answer this one in the terminal" };
  // The terminal's alone, from anywhere (`HostOnly::terminal_only`).
  if (c.host_only === "saves") return { open: false, how: "plain", note: "Choosing it would make it your default: choose it in the terminal" };
  if (c.host_only === "spends") return { open: false, how: "plain", note: "Spends something of your account’s: choose it in the terminal" };
  if (c.host_only === "elsewhere") return { open: false, how: "plain", note: "Opens something the chat does not follow: choose it in the terminal" };
  const how = c.text === "field" && c.host_only === "text" ? "field" : c.text === "amend" ? "amend" : "plain";
  if (c.host_only === "widens") {
    return windowOnHost()
      ? { open: true, how, note: "Changes what the agent may do from now on" }
      : { open: false, how, note: "Answer this one on the host" };
  }
  if (c.text === "field" && how === "plain") return { open: true, how, note: "Typed in the terminal: sent as it reads" };
  return { open: true, how };
}

/** `choiceOpen`, in its prompt: a `previews` question's ONE notes field
 *  decides for every option. Open in the terminal, someone is typing there
 *  and the rows refuse every answer; holding their note, it goes with
 *  whichever choice is sent, and no other note can be added. */
export function choiceWay(p: ReadablePrompt, c: PromptChoice): ChoiceWay {
  if (c.checked !== undefined) return { open: false, how: "plain", note: "Tick this box, then send the choices together" };
  const way = choiceOpen(c);
  if (!p.notes) return way;
  if (p.notes.open) return { open: false, how: "plain", note: "Someone is typing a note in the terminal: answer it there" };
  return p.notes.text && way.how === "amend" ? { ...way, how: "plain" } : way;
}

/** The preview a `previews` card shows, and for which choice: the selected
 *  option's when every one is known (none when it has none), else the
 *  highlighted option's, else the first's; with the screen's alone, the one
 *  the terminal shows, whichever is selected. */
export function previewOf(p: ReadablePrompt, selected: number | null): { c: PromptChoice; known: "all" | "shown" } | null {
  if (!p.previews) return null;
  const options = p.choices.filter((c) => c.text === "amend" || c.preview !== undefined);
  if (p.previews === "shown") {
    const c = options.find((x) => x.preview !== undefined);
    return c ? { c, known: "shown" } : null;
  }
  const c = options.find((x) => x.n === selected) ?? (selected === null ? options.find((x) => x.highlighted) ?? options[0] : undefined);
  return c ? { c, known: "all" } : null;
}

/** What a text field or a note on choice `c` asks for, as a placeholder. */
export function fieldWords(c: PromptChoice, harness: string, agent: string): string {
  if (c.text === "amend") {
    if (harness !== "claude") return "Add a note (optional)";
    if (/^no\b/i.test(c.label)) return `No, and tell ${agent} what to do differently (optional)`;
    if (/^yes\b/i.test(c.label)) return `Yes, and tell ${agent} what to do next (optional)`;
    return "Add a note (optional)";
  }
  return /^type something\.?$/i.test(c.label.trim()) ? "Type your answer" : c.label.replace(/\.$/, "");
}

/** Codex's approval "No, and tell Codex what to do differently" opens no
 *  field: it ends the turn, and the line goes through the composer. */
export const tellsAfter = (c: PromptChoice) => !c.text && /\btell \w+ what to do differently\b/i.test(c.label);

/** The boxes of a multi-select, and its free-text box when that is still
 *  empty (filled, it is a box like the rest, its label the text). */
export function boxesOf(p: ReadablePrompt): { boxes: PromptChoice[]; freeBox: PromptChoice | null } {
  const boxes = p.choices.filter((c) => c.checked !== undefined);
  return { boxes, freeBox: boxes.find((c) => c.text === "field" && c.host_only === "text") ?? null };
}

// ── the card's keys ─────────────────────────────────────────────────────────
// A digit does what a click on that choice does, and Enter is the card's Send
// button: two keys, as two clicks, because an answer can run a command. Claude's
// own terminal answers on the digit alone; this card never does.

/** Where the keyboard is, as the card's keys see it:
 *  - `composer`: the chat's own message field. A text field like any other,
 *    named so that an EMPTY one can hand the keyboard to a new prompt;
 *  - `editable`: any other text input, textarea, select or contenteditable;
 *  - `xterm`: a terminal's helper textarea (the dock shell): its digits are
 *    the shell's;
 *  - `card`: the prompt card itself, or one of its choices or boxes, where a
 *    native Enter would click the focused choice AGAIN (Chromium focuses a
 *    clicked button; WebKit focuses the card around it);
 *  - `control`: any other button, link or widget, whose Enter is its own;
 *  - `none`: nothing that takes keys (the body, text). */
export type KeyFocus = "composer" | "editable" | "xterm" | "card" | "control" | "none";

const NOT_TEXT = new Set(["button", "checkbox", "color", "file", "image", "radio", "range", "reset", "submit"]);
const TEXT_ROLES = new Set(["textbox", "searchbox", "combobox", "spinbutton"]);
const CONTROL_ROLES = new Set(["button", "link", "checkbox", "radio", "switch", "tab", "menuitem", "menuitemcheckbox", "menuitemradio", "option", "treeitem", "slider", "separator", "gridcell", "row"]);

/** What `el` (the focused element, read through any shadow root) is to the
 *  card's keys. `card` is the card's root element. */
export function keyFocusOf(el: Element | null, card: Element | null): KeyFocus {
  if (!el || el.tagName === "BODY" || el.tagName === "HTML") return "none";
  if (el.classList.contains("xterm-helper-textarea") || el.closest(".xterm")) return "xterm";
  if (el.classList.contains("chat-field")) return "composer";
  const tag = el.tagName;
  const type = tag === "INPUT" ? (el.getAttribute("type") ?? "text").toLowerCase() : "";
  const role = el.getAttribute("role") ?? "";
  if (tag === "TEXTAREA" || tag === "SELECT" || (tag === "INPUT" && !NOT_TEXT.has(type)) || TEXT_ROLES.has(role) || (el as HTMLElement).isContentEditable) return "editable";
  if (card && (el === card || (card.contains(el) && (el.classList.contains("chat-choice") || (type === "checkbox" && !!el.closest(".chat-box")))))) return "card";
  if (tag === "BUTTON" || tag === "SUMMARY" || tag === "INPUT" || (tag === "A" && el.hasAttribute("href")) || CONTROL_ROLES.has(role)) return "control";
  if (el.hasAttribute("tabindex") && Number(el.getAttribute("tabindex")) >= 0) return "control";
  return "none";
}

/** How long after a card takes the keyboard on its own every key stays the
 *  composer's: a key pressed that soon was aimed before the card was seen
 *  (Firefox holds its security dialogs' buttons the same way, for 1 s). */
export const CARD_GRACE_MS = 1000;

/** The parts of a `KeyboardEvent` the card's keys read. */
export type CardKeyEvent = { key: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean; shiftKey: boolean; isComposing: boolean; repeat: boolean };
export type CardKeyState = {
  focus: KeyFocus;
  /** ms since this card took the keyboard from the composer on its own
   *  (`cardTakesFocus`); null when it did not. */
  sinceTook: number | null;
  /** `escapeDepth()`: a modal, menu, sheet or popover is up. */
  escapeDepth: number;
  /** The card is on screen: mounted, laid out, not inert, not under the reader. */
  shown: boolean;
  /** `ChatView.answering`. */
  answering: boolean;
  /** `ChatView.selected`. */
  selected: number | null;
  /** The card's Send button is there and enabled. */
  canSend: boolean;
};
/** What a key does on the card:
 *  - `select`: `selectChoice(path, choice)`, as a click on choice `n` does
 *    (a click on the selected choice unselects it, so `choice` is null), and
 *    `field` focuses the text the newly selected choice takes;
 *  - `tick`: `toggleTick(path, n)`, as a click on box `n` does;
 *  - `send`: what the Send button does;
 *  - `hold`: an Enter with nothing to send, kept from clicking a focused choice;
 *  - `composer`: the person was typing a message: the composer gets the
 *    keyboard back, and the key goes on to it, unprevented. */
export type CardKeyAct =
  | { act: "select"; n: number; choice: number | null; field: boolean }
  | { act: "tick"; n: number }
  | { act: "send" }
  | { act: "hold" }
  | { act: "composer" };

/** The card's answer to a key, or null when the key is not the card's (and
 *  must not be prevented). Never while a modal is up, a modifier is held, an
 *  IME is composing, or the keyboard is in a text field or a terminal; no
 *  answer while one is in flight. Enter only from the card or from nowhere:
 *  another control's Enter is its own.
 *
 *  Typing at the card is typing a message, so the composer gets it: a letter
 *  (or any key in the first `CARD_GRACE_MS` after the card took the keyboard
 *  on its own). Without that, "2 things⏎" begun in an empty composer as a
 *  prompt arrived would select choice 2, drop the words, and SEND it. */
export function cardKey(e: CardKeyEvent, s: CardKeyState, p: ReadablePrompt): CardKeyAct | null {
  if (e.metaKey || e.ctrlKey || e.altKey || e.isComposing || e.repeat) return null;
  if (!s.shown || s.escapeDepth > 0) return null;
  if (s.focus === "composer" || s.focus === "editable" || s.focus === "xterm") return null;
  if (s.focus === "card") {
    const typed = e.key.length === 1 && e.key !== " ";
    if (s.sinceTook !== null && s.sinceTook < CARD_GRACE_MS && (typed || e.key === "Enter")) return { act: "composer" };
    if (typed && !/^[0-9]$/.test(e.key)) return { act: "composer" };
  }
  if (e.shiftKey || s.answering) return null;
  if (e.key === "Enter") {
    if (s.focus !== "card" && s.focus !== "none") return null;
    return s.canSend ? { act: "send" } : { act: "hold" };
  }
  if (!/^[1-9]$/.test(e.key) || isContinue(p)) return null;
  const n = Number(e.key);
  const c = p.choices.find((x) => x.n === n);
  // A choice the card draws disabled is not there for a key either.
  if (!c) return null;
  if (p.multi && c.checked !== undefined) return choiceOpen(c).open ? { act: "tick", n } : null;
  if (!choiceWay(p, c).open) return null;
  const on = s.selected !== n;
  return { act: "select", n, choice: on ? n : null, field: on && choiceWay(p, c).how !== "plain" };
}

/** Whether a card takes the keyboard as it appears: from the chat's own
 *  composer while it is EMPTY, never from anywhere else (the dock shell, a
 *  find field, a sheet), and once per prompt, so a person who clicks back into
 *  the composer is not pulled out again by the next read of the same prompt.
 *  The composer cannot send while a prompt waits, so an empty one loses
 *  nothing; one holding text keeps the keyboard. */
export function cardTakesFocus(a: { fingerprint: string | null; seen: string | null; focus: KeyFocus; draft: string; escapeDepth: number; shown: boolean }): boolean {
  return !!a.fingerprint && a.fingerprint !== a.seen && a.focus === "composer" && a.draft === "" && a.escapeDepth === 0 && a.shown;
}

/** The digits that choose on this card, as its hint says them: "1–3", "1", or
 *  null when no choice is open. */
export function cardDigits(p: ReadablePrompt): string | null {
  if (isContinue(p)) return null;
  const ns = p.choices.filter((c) => c.n >= 1 && c.n <= 9 && (p.multi && c.checked !== undefined ? choiceOpen(c).open : choiceWay(p, c).open)).map((c) => c.n);
  if (!ns.length) return null;
  const lo = Math.min(...ns);
  const hi = Math.max(...ns);
  return lo === hi ? String(lo) : `${lo}–${hi}`;
}

/** One row of a diff between two texts. */
export type DiffLine = { k: " " | "-" | "+"; text: string };
/** The most cells the line LCS may fill before it gives up on alignment. */
const DIFF_BUDGET = 400_000;

/** `old` → `new` as rows: the shared head and tail as context, the middle
 *  aligned by a line LCS, or (past the budget) all of `old` out and all of
 *  `new` in, which is still the whole of both. An Edit's `old_string` and
 *  `new_string` are fragments, so every row of both is shown. */
export function lineDiff(a: string, b: string): DiffLine[] {
  const A = a.split("\n");
  const B = b.split("\n");
  let lo = 0;
  while (lo < A.length && lo < B.length && A[lo] === B[lo]) lo++;
  let ea = A.length;
  let eb = B.length;
  while (ea > lo && eb > lo && A[ea - 1] === B[eb - 1]) { ea--; eb--; }
  const out: DiffLine[] = A.slice(0, lo).map((text) => ({ k: " ", text }));
  const mA = A.slice(lo, ea);
  const mB = B.slice(lo, eb);
  if ((mA.length + 1) * (mB.length + 1) > DIFF_BUDGET) {
    out.push(...mA.map((text) => ({ k: "-" as const, text })), ...mB.map((text) => ({ k: "+" as const, text })));
  } else {
    const m = mB.length + 1;
    const dp = new Int32Array((mA.length + 1) * m);
    for (let i = mA.length - 1; i >= 0; i--) {
      for (let j = mB.length - 1; j >= 0; j--) {
        dp[i * m + j] = mA[i] === mB[j] ? dp[(i + 1) * m + j + 1] + 1 : Math.max(dp[(i + 1) * m + j], dp[i * m + j + 1]);
      }
    }
    let i = 0;
    let j = 0;
    while (i < mA.length || j < mB.length) {
      if (i < mA.length && j < mB.length && mA[i] === mB[j]) { out.push({ k: " ", text: mA[i] }); i++; j++; }
      else if (j < mB.length && (i === mA.length || dp[i * m + j + 1] >= dp[(i + 1) * m + j])) { out.push({ k: "+", text: mB[j] }); j++; }
      else { out.push({ k: "-", text: mA[i] }); i++; }
    }
    // Within a change, removals before additions, as git shows them.
    for (let s = 0; s < out.length; s++) {
      if (out[s].k === " ") continue;
      let e = s;
      while (e < out.length && out[e].k !== " ") e++;
      const run = out.slice(s, e);
      out.splice(s, e - s, ...run.filter((r) => r.k === "-"), ...run.filter((r) => r.k === "+"));
      s = e;
    }
  }
  out.push(...A.slice(ea).map((text) => ({ k: " " as const, text })));
  return out;
}

// ── what a screen reader is told (VoiceOver) ────────────────────────────────
//
// The iOS app's View session announces the agent's new replies politely,
// never by moving focus ("1 new message", `ViewSession.tsx`). This chat does
// the same, and also says when the agent starts waiting on a prompt, in the
// iOS status's spoken words ("Claude needs input"). Never announced: what was
// there when the chat was shown, the person's own sends and answers and the
// transcript's echo of them, tool calls, and a re-read that changes nothing.
// The reply's own text is never said: the conversation is one move away.

/** How the card tells one prompt from the next: a readable one by its
 *  fingerprint, an unreadable one (which has none) by the rows it shows. */
export function promptKeyOf(p: AgentPrompt | null): string | null {
  if (!p || !p.waiting) return null;
  return p.readable ? p.fingerprint : `unreadable|${(p.lines ?? []).join("\n")}`;
}

/** What the chat holds now, as far as a screen reader is concerned. */
export type ChatNow = {
  items: Item[];
  /** When the turns shown were read (`turns.at`), null before any. */
  turnsAt: number | null;
  /** The prompt read (`prompt.data`), and when (`prompt.at`). */
  prompt: AgentPrompt | null;
  promptAt: number | null;
  /** An answer of this window's is in flight: a prompt that moves under it
   *  (a multi-select's box filled) is the person's own doing. */
  answering: boolean;
};
/** What has been accounted for: each reply by its time and words, counted (two
 *  alike are two), and the prompt's key. A part is null until a read that
 *  landed after the chat was shown: what the store held before is history. */
export type Heard = { replies: Map<string, number> | null; prompt: { key: string | null } | null };
/** What is new since the last `Heard`. */
export type News = { replies: number; prompt: { key: string; readable: boolean } | null };

/** The agent's replies that say something: a tool call drawn on its own (a
 *  reply item with no words) is a chip, never a message. */
function repliesOf(items: Item[]): Map<string, number> {
  const m = new Map<string, number>();
  for (const it of items) {
    let id: string;
    if (it.k === "reply" && it.text.trim()) id = `${it.at ?? ""}\n${it.text}`;
    else if (it.k === "notice" && it.notice.kind === "peer_message") id = `peer\n${it.at ?? ""}\n${it.notice.from_name}\n${it.notice.text}`;
    else continue;
    m.set(id, (m.get(id) ?? 0) + 1);
  }
  return m;
}

/** The decision: given what was heard, the chat now, when it was shown, and
 *  whether the window is visible, what is new (null for nothing) and what is
 *  heard from here. Replies are compared as a count per reply, so the window
 *  sliding past its oldest turn, a pending message settling into the
 *  transcript, an answer's echo, a tool joining a reply or the same transcript
 *  read again add nothing; a prompt is news when its key differs from the last
 *  one read, as the card scrolls to it, unless an answer from here is in
 *  flight. Hidden, nothing is news, and what was read is heard all the same,
 *  so nothing is said for it later. */
export function hear(prev: Heard | null, now: ChatNow, shownAt: number, visible: boolean): { heard: Heard; news: News | null } {
  const turnsFresh = now.turnsAt !== null && now.turnsAt >= shownAt;
  const promptFresh = now.promptAt !== null && now.promptAt >= shownAt;
  const replies = turnsFresh ? repliesOf(now.items) : null;
  const key = promptKeyOf(now.prompt);
  const heard: Heard = { replies, prompt: promptFresh ? { key } : null };
  let fresh = 0;
  if (replies && prev?.replies) {
    for (const [id, n] of replies) fresh += Math.max(0, n - (prev.replies.get(id) ?? 0));
  }
  const p = promptFresh && prev?.prompt && key !== null && key !== prev.prompt.key && !now.answering && now.prompt?.waiting
    ? { key, readable: now.prompt.readable }
    : null;
  if (!visible || (!fresh && !p)) return { heard, news: null };
  return { heard, news: { replies: fresh, prompt: p } };
}

/** News inside this long of the first is said once, when it ends. A change
 *  of the place's state reads the turns and the prompt together, and the two
 *  land apart (a reply written just before a prompt, then the prompt); a send
 *  or an answer reads both again. 1.5 s takes those in, slow reads over a
 *  paired host included, and stays under the host's 3 s activity poll, so
 *  news from two of its ticks is two announcements. The window opens with the
 *  first news and never slides, so a steady trickle cannot hold it open. */
export const ANNOUNCE_MS = 1500;

/** News waiting to be said, due when its window ends. */
export type Bundle = { due: number; replies: number; prompt: { key: string; readable: boolean } | null };

/** Add news to the bundle (a new one opens at `now`). */
export function gather(b: Bundle | null, news: News, now: number): Bundle {
  return { due: b ? b.due : now + ANNOUNCE_MS, replies: (b?.replies ?? 0) + news.replies, prompt: news.prompt ?? b?.prompt ?? null };
}

/** What is said when a bundle falls due: the iOS app's words for replies, and
 *  for a prompt its spoken status, only if that prompt is still the one up
 *  (`promptNow`). Null for nothing, and always when the window is hidden. */
export function announcement(b: Bundle, agent: string, promptNow: string | null, visible: boolean): string | null {
  if (!visible) return null;
  const parts: string[] = [];
  if (b.replies > 0) parts.push(b.replies === 1 ? "1 new message" : `${b.replies} new messages`);
  if (b.prompt && b.prompt.key === promptNow) parts.push(b.prompt.readable ? `${agent} needs input` : `${agent} needs input in the terminal`);
  return parts.length ? parts.join(". ") : null;
}

// ── the store: one view per place, keyed by its path ────────────────────────

/** Whom a chat talks to: a place's agent (`agent_*` rows, by `repo` and
 *  `slug`), or a DESK chat, which belongs to no place: with `idea`, an idea
 *  conversation (phase S, the `idea_*` console rows), and with `ws`, a
 *  workspace's chat (the `workspace_*` ones), by the idea's or the workspace's
 *  id and the chat's. A desk target's `path` is only the view's key
 *  (`ideaChatKey`, `wsChatKey`), never a folder, and its `repo`/`slug` are
 *  empty. Desk chats take no slash commands. */
export type Target = { repo: string; slug: string; path: string; session: string; idea?: IdeaConv; ws?: IdeaConv };
export type IdeaConv = { id: string; conv: string };

/** The chat-view key of an idea conversation: no place's path starts so. */
export function ideaChatKey(c: IdeaConv): string {
  return `idea:${c.id}:${c.conv}`;
}
/** …and of a workspace's chat. */
export function wsChatKey(c: IdeaConv): string {
  return `ws:${c.id}:${c.conv}`;
}

/** The rows of the two desk kinds, act by act: the same bodies on the host. */
const DESK_ROWS = {
  idea: {
    turns: "idea_turns", turn_text: "idea_turn_text", tool_call: "idea_tool_call", prompt: "idea_prompt", answer: "idea_answer",
    answer_text: "idea_answer_text", answer_many: "idea_answer_many", send: "idea_send", attach: "idea_attach", interrupt: "idea_interrupt",
  },
  ws: {
    turns: "workspace_turns", turn_text: "workspace_turn_text", tool_call: "workspace_tool_call", prompt: "workspace_prompt", answer: "workspace_answer",
    answer_text: "workspace_answer_text", answer_many: "workspace_answer_many", send: "workspace_send", attach: "workspace_attach", interrupt: "workspace_interrupt",
  },
} as const;
/** It belongs to no place. */
export const isDesk = (t: Pick<Target, "idea" | "ws">): boolean => !!(t.idea || t.ws);
export function attachmentPrefix(t: Pick<Target, "ws" | "idea">): string {
  if (t.idea) return `.desk/${t.idea.id}/${t.idea.conv}/files/`;
  return t.ws ? WORKSPACE_ATTACH_PREFIX : PLACE_ATTACH_PREFIX;
}

/** A desk target's rows, or null for a place's. */
function deskOf(t: Target) {
  const c = t.idea ?? t.ws;
  if (!c) return null;
  const rows = DESK_ROWS[t.idea ? "idea" : "ws"];
  return <T>(act: keyof typeof rows, more: Record<string, unknown> = {}): Promise<T> => invoke<T>(rows[act], { id: c.id, conv: c.conv, ...more });
}
type Load<T> = { data: T | null; error: string | null; loading: boolean; at: number | null };

export type ChatView = {
  turns: Load<AgentTurns>;
  prompt: Load<AgentPrompt>;
  pending: Pending[];
  answered: Answered[];
  draft: string;
  /** A reference on its way into the draft (`insertReference`), until the
   *  composer, which knows the cursor, takes it. */
  insert: { id: number; text: string } | null;
  sending: boolean;
  sendWords: SendWords | null;
  /** The line this window is pasting into the agent's composer, or pasted
   *  moments ago: a composer sample of it is no draft (`draftIsOwnSend`). Null
   *  from the start of the next send, once a send did not land, and when a
   *  landed one's `OWN_SEND_SAMPLE_MS` is up. An object, so a timer knows
   *  its own send from a later one with the same words. */
  sentLine: { text: string } | null;
  /** What the composer asks for next: Codex's "No, and tell Codex what to
   *  do differently" ends the turn and the line is a message. */
  followUp: string | null;
  /** The selected choice: an answer takes a click on it, then a second on
   *  "Send answer", because an answer can run a command. */
  selected: number | null;
  /** The selected choice's text: a field's answer, or the note on an amend. */
  answerText: string;
  /** A multi-select's ticks; null while they are the prompt's own. */
  ticks: number[] | null;
  /** A multi-select's free-text box. */
  boxText: string;
  answering: boolean;
  answerWords: Words | null;
  /** A stop in flight, and what the last one said. */
  stopping: boolean;
  stopWords: SendWords | null;
  /** Turns a stop took back (their ids): the conversation no longer holds them,
   *  though the transcript keeps the entry until the next message hangs from
   *  the same parent (`turns::ClaudeReader::rewound`), so they are not drawn. */
  takenBack: string[];
  /** A stop was SEEN to land: the turn is over, whatever the activity push
   *  (a poll behind) still says, until it next moves. */
  stopped: boolean;
  /** The files the next message carries, in order. */
  attachments: Attachment[];
  /** What the last refused upload or pick said. */
  attachWords: SendWords | null;
  /** The tool calls a person opened, by `callKeys`, and what the host said
   *  about each it was asked for. Only a click opens one, and it stays open
   *  through every re-read. */
  calls: { open: Record<string, true>; read: Record<string, CallRead> };
  /** The turns a person asked to read whole, by their ids (`showFull`). A
   *  `done` one is drawn instead of the short turn through every re-read. */
  full: Record<string, FullRead>;
  /** Words when this host has no `agent_turn_text`: no bubble offers the
   *  button, and each says what it did before. The host's, so every place's. */
  fullOff: string | null;
  /** Words when this host lacks this kind of chat's upload row. */
  attachOff: string | null;
  /** The agent's slash commands (`agent_commands`), read when the composer
   *  first meets a `/`. */
  commands: Load<AgentCommands>;
  /** Commands run from here whose output only their answer carried. */
  ran: Ran[];
  /** Reads in a row that failed only because the place's Claude has written
   *  no session file yet (`START_REREAD_MS`); 0 after any other answer. */
  startMisses: number;
};

/** Old hosts can have one upload row and lack another. */
const attachGroup = (path: string) => path.startsWith("ws:") ? "workspace" : path.startsWith("idea:") ? "idea" : "place";
const attachOff = new Map<string, string>();
/** Set once a host answers `unknown command: agent_turn_text`. */
let fullOff: string | null = null;
const blank = (): ChatView => ({
  turns: { data: null, error: null, loading: false, at: null },
  prompt: { data: null, error: null, loading: false, at: null },
  pending: [], answered: [], draft: "", insert: null, sending: false, sendWords: null, sentLine: null, followUp: null,
  selected: null, answerText: "", ticks: null, boxText: "", answering: false, answerWords: null,
  stopping: false, stopWords: null, takenBack: [], stopped: false,
  calls: { open: {}, read: {} }, full: {}, fullOff,
  attachments: [], attachWords: null, attachOff: null,
  commands: { data: null, error: null, loading: false, at: null }, ran: [],
  startMisses: 0,
});
const EMPTY = blank();
let views = new Map<string, ChatView>();
const subs = new Set<() => void>();
/** Stable snapshots for chats without a draft or history yet. */
const emptyOff = new Map<string, ChatView>();
function viewOf(path: string): ChatView {
  const view = views.get(path);
  if (view) return view;
  const group = attachGroup(path);
  const off = attachOff.get(group) ?? null;
  if (!off && !fullOff) return EMPTY;
  const cached = emptyOff.get(group);
  if (cached) return cached;
  const empty = { ...EMPTY, attachOff: off, fullOff };
  emptyOff.set(group, empty);
  return empty;
}
function put(path: string, patch: Partial<ChatView>) {
  views = new Map(views).set(path, { ...viewOf(path), ...patch });
  for (const f of [...subs]) f();
}

/** Which agent's chat a place shows, by path. Two agents can be live in one
 *  place, and a place has ONE view: what the shown agent said, asked and was
 *  answered. The other's waits in `aside`, where a call of its own that is
 *  still in flight lands too, never in this one. */
const shown = new Map<string, string>();
const aside = new Map<string, ChatView>();
/** The message box is the place's: what is typed there stays through a switch. */
const boxIn = (v: Partial<ChatView>): Partial<ChatView> =>
  Object.fromEntries((["draft", "insert", "attachments", "attachWords", "sending"] as const).filter((k) => k in v).map((k) => [k, v[k]]));
const isShown = (t: Target) => isDesk(t) || (shown.get(t.path) ?? t.session) === t.session;
const asideKey = (path: string, session: string) => `${path}|${session}`;
/** The chat at `path` shows `session` from now on. */
export function showSession(path: string, session: string): void {
  const was = shown.get(path);
  shown.set(path, session);
  if (was === undefined || was === session) return;
  const cur = viewOf(path);
  aside.set(asideKey(path, was), cur);
  put(path, { ...(aside.get(asideKey(path, session)) ?? blank()), ...boxIn(cur), attachOff: cur.attachOff, fullOff });
}
/** `t`'s own view, shown or not. */
function viewAt(t: Target): ChatView {
  if (isShown(t)) return viewOf(t.path);
  return { ...(aside.get(asideKey(t.path, t.session)) ?? blank()), ...boxIn(viewOf(t.path)) };
}
function putAt(t: Target, patch: Partial<ChatView>): void {
  if (isShown(t)) return put(t.path, patch);
  aside.set(asideKey(t.path, t.session), { ...viewAt(t), ...patch });
  const box = boxIn(patch);
  if (Object.keys(box).length) put(t.path, box);
}
/** A host from before `session` answers for the place's first waiting agent:
 *  another agent's prompt is never this one's card. */
const own = (t: Target, p: AgentPrompt): AgentPrompt => (p.waiting && p.session && p.session !== t.session ? { waiting: false } : p);

export function useChat(path: string): ChatView {
  return useSyncExternalStore(
    (f) => { subs.add(f); return () => { subs.delete(f); }; },
    () => viewOf(path),
  );
}

const flights = new Map<string, Promise<void>>();
/** One request of a kind per place in flight; a second ask joins it. */
function once(key: string, run: () => Promise<void>): Promise<void> {
  const f = flights.get(key);
  if (f) return f;
  const p = run().finally(() => flights.delete(key));
  flights.set(key, p);
  return p;
}

/** The place's latest turns, at the row's maximum. */
export function loadTurns(t: Target): Promise<void> {
  return once(`t|${t.path}|${t.session}`, async () => {
    putAt(t, { turns: { ...viewAt(t).turns, loading: true } });
    try {
      const desk = deskOf(t);
      const r = desk
        ? await desk<AgentTurns>("turns", { n: TURNS_MAX })
        : await invoke<AgentTurns>("agent_turns", { repo: t.repo, slug: t.slug, session: t.session, n: TURNS_MAX });
      const cur = viewAt(t);
      putAt(t, {
        turns: { data: r, error: null, loading: false, at: Date.now() },
        pending: settlePending(cur.pending, r.turns), answered: settleAnswered(cur.answered, r.turns),
        startMisses: 0,
      });
      // The newest turn may still be running, and a whole turn read earlier
      // is stale if it grew: read it again, quietly.
      const newest = r.turns[r.turns.length - 1]?.id;
      if (newest && cur.full[newest]?.state === "done") void readFull(t, newest, true);
    } catch (e) {
      const err = String(e);
      // A Claude that has just started writes its session file a moment
      // later, and nothing else re-reads an idle agent: read again on
      // START_REREAD_MS while the read fails only that way.
      const misses = noSessionYet(err) ? viewAt(t).startMisses + 1 : 0;
      putAt(t, { turns: { ...viewAt(t).turns, loading: false, error: err }, startMisses: misses });
      const wait = misses > 0 ? START_REREAD_MS[misses - 1] : undefined;
      if (wait !== undefined) setTimeout(() => { if (noSessionYet(viewAt(t).turns.error)) void loadTurns(t); }, wait);
    }
  });
}

/** Read the turns again from the start of `START_REREAD_MS`: the chat's
 *  "Try again", after a read ran out of its re-reads. */
export function rereadTurns(t: Target): Promise<void> {
  if (viewAt(t).startMisses) putAt(t, { startMisses: 0 });
  return loadTurns(t);
}

/** "Show full reply": read one shortened turn whole, once. The answer is kept
 *  by the turn's id and drawn in place of the short turn, so a re-read of the
 *  turns does not take it back. A failure asks again on the next click. */
export function showFull(t: Target, id: string): Promise<void> {
  const cur = viewAt(t).full[id];
  return cur && cur.state !== "failed" ? Promise.resolve() : readFull(t, id, false);
}

function readFull(t: Target, id: string, quiet: boolean): Promise<void> {
  const land = (r: FullRead) => {
    const { full } = viewAt(t);
    putAt(t, { full: { ...full, [id]: r } });
  };
  return once(`f|${t.path}|${id}`, async () => {
    if (!quiet) land({ state: "loading" });
    try {
      const desk = deskOf(t);
      const r = desk
        ? await desk<AgentTurnText>("turn_text", { turn_id: id })
        : await invoke<AgentTurnText>("agent_turn_text", { repo: t.repo, slug: t.slug, turn_id: id });
      land({ state: "done", turn: r.turn });
    } catch (e) {
      // A turn read already stays read: it went `gone` after being shown, and
      // that is the host's window moving, not the words changing.
      if (quiet) return;
      if (e === AGENT_ERR.gone) return land({ state: "gone" });
      const { unsupportedFeature } = await import("./ipcws");
      const old = unsupportedFeature(e, "showing a whole reply");
      if (old) {
        fullOff = old;
        emptyOff.clear();
        views = new Map([...views].map(([k, w]) => [k, { ...w, fullOff: old }]));
        const { [id]: _off, ...rest } = viewAt(t).full;
        putAt(t, { full: rest, fullOff: old });
        return;
      }
      land({ state: "failed", words: String(e) });
    }
  });
}

/** Open a tool call, or close it. The first opening of one the host can say
 *  more about asks for it, once; what it answered is kept, as a call's input
 *  never changes, except a failure, which the next opening asks again. */
export function toggleCall(t: Target, key: string, call: ToolCall): Promise<void> {
  const { open, read } = viewAt(t).calls;
  const id = call.call_id ?? "";
  if (open[key]) {
    const { [key]: _closed, ...rest } = open;
    const { [id]: last, ...others } = read;
    putAt(t, { calls: { open: rest, read: last?.state === "failed" ? others : read } });
    return Promise.resolve();
  }
  putAt(t, { calls: { open: { ...open, [key]: true }, read } });
  return callFetches(call) && !read[id] ? readCall(t, id) : Promise.resolve();
}

function readCall(t: Target, id: string): Promise<void> {
  const land = (r: CallRead) => {
    const { calls } = viewAt(t);
    putAt(t, { calls: { ...calls, read: { ...calls.read, [id]: r } } });
  };
  return once(`c|${t.path}|${id}`, async () => {
    land({ state: "loading" });
    try {
      const desk = deskOf(t);
      const r = desk
        ? await desk<AgentToolCall>("tool_call", { call_id: id })
        : await invoke<AgentToolCall>("agent_tool_call", { repo: t.repo, slug: t.slug, call_id: id });
      land({ state: "done", text: inputText(r.input), truncated: r.truncated, bytes: r.bytes });
    } catch (e) {
      if (e === AGENT_ERR.gone) return land({ state: "gone" });
      const { unsupportedFeature } = await import("./ipcws");
      const old = unsupportedFeature(e, "showing a whole tool call");
      land(old ? { state: "old", words: old } : { state: "failed", words: String(e) });
    }
  });
}

export const turnsUnsupported = (err: string | null) => !!err && err.startsWith(AGENT_ERR.turnsUnsupportedPrefix);
/** `agent_turns` failed only because the place's Claude has no session yet. */
export const noSessionYet = (err: string | null) => !!err && err.endsWith(AGENT_ERR.noSessionYet);
/** After a conversation is picked in the resume picker, Claude writes its
 *  session file a moment later (measured: under a second, and not by the read
 *  straight after the answer), so the turns are read again on these delays
 *  while they still fail that way. */
export const RESUME_REREAD_MS = [500, 1500, 3500] as const;
/** A Claude writes its session file about a second after its pane opens
 *  (measured on 2.1.318), so a chat opened with the place reads in
 *  that gap. The read is retried on these delays (about 30 s in all) while it
 *  fails only that way; once they run out, the failure is shown. */
export const START_REREAD_MS = [500, 1000, 2000, 4000, 8000, 15000] as const;
/** The turns failed only because the place's Claude is still starting, and
 *  another read is on its way (`START_REREAD_MS`). */
export const startingUp = (v: ChatView) => noSessionYet(v.turns.error) && v.startMisses > 0 && v.startMisses <= START_REREAD_MS.length;

/** The start re-reads ran out and the place's Claude still has no session
 *  file, with no prompt this app could read in front of it: Claude sits on a
 *  screen the app cannot read (a picker or dialog it does not know), or is not
 *  running Claude's composer at all. Not "starting", and not a raw error: the
 *  terminal is the one place that screen can be answered. */
export const waitingOnUnreadScreen = (v: ChatView) => noSessionYet(v.turns.error) && !startingUp(v) && !(v.prompt.data?.waiting);

export const CHANGED = "Not sent: the prompt changed before the answer reached it. Someone may have answered it in the terminal.";

const fpOf = (p: AgentPrompt | null) => (p && p.waiting && p.readable ? p.fingerprint : null);
/** The card's choices for one prompt: a choice, its text, the ticks. */
const NO_CHOICE = { selected: null, answerText: "", ticks: null, boxText: "" } as const;

/** The place's prompt. One that is not the prompt a choice was made on
 *  clears the choice, and says so; a choice never carries over. Not while an
 *  answer is in flight: filling a multi-select's box moves its fingerprint,
 *  and that answer reads the prompt again itself. */
export function loadPrompt(t: Target): Promise<void> {
  return once(`p|${t.path}|${t.session}`, async () => {
    putAt(t, { prompt: { ...viewAt(t).prompt, loading: true } });
    try {
      const desk = deskOf(t);
      const r = desk
        ? await desk<AgentPrompt>("prompt")
        : await invoke<AgentPrompt>("agent_prompt", { repo: t.repo, slug: t.slug, session: t.session }).then((p) => own(t, p));
      const cur = viewAt(t);
      const chose = cur.selected !== null || cur.ticks !== null || !!cur.answerText || !!cur.boxText;
      const moved = !cur.answering && chose && fpOf(cur.prompt.data) !== fpOf(r);
      putAt(t, {
        prompt: { data: r, error: null, loading: false, at: Date.now() },
        ...(moved ? { ...NO_CHOICE, answerWords: cur.answerWords ?? { line: CHANGED } } : {}),
      });
    } catch (e) {
      putAt(t, { prompt: { ...viewAt(t).prompt, loading: false, error: String(e) } });
    }
  });
}

/** How long after a send the composer's sample may still be its own line:
 *  serve samples every 15 s (`host.rs`, five 3 s ticks), so a sample caught
 *  between the paste and Enter stays up until the next one, plus a margin. */
const OWN_SEND_SAMPLE_MS = 20_000;
/** The fewest non-space characters from the middle of a sent message that count as it. */
const OWN_SEND_MID_MIN = 24;

/** Whether the `sessions:drafts` text is only `sentLine`, this window's own send, seen
 *  in the moment between the paste and Enter (serve.log: `drafts: 1` as the
 *  line went in, `drafts: 0` 15 s later). A send that did not land clears
 *  `sentLine`: there the text may really be in the composer, and the notice is
 *  true. The sample's rows are joined by spaces wherever the pane wrapped and
 *  it is cut with an ellipsis, so spacing does not count and a cut compares
 *  as a prefix. */
export function draftIsOwnSend(draft: string, v: Pick<ChatView, "sentLine">): boolean {
  if (!v.sentLine) return false;
  const bare = (s: string) => s.replace(/\s+/gu, "");
  const d = bare(draft);
  const line = bare(v.sentLine.text);
  // A long message is only part of the box: its last rows, once tall, and up
  // to the first blank row. Collapsed, it is one placeholder. In between, a few
  // words someone typed could read as the message's own, so only a long stretch counts.
  const cut = d.endsWith("…") ? d.slice(0, -1) : d;
  return line.startsWith(cut) || line.endsWith(cut) || (cut.length >= OWN_SEND_MID_MIN && line.includes(cut)) || /^(\[Pastedtext#\d+(\+\d+lines)?\])+$/u.test(d);
}

export function setDraft(path: string, draft: string): void {
  put(path, { draft, sendWords: null, stopWords: null });
}

let nextInsert = 1;

/** Put `text` in this place's draft at the cursor. It waits here for the
 *  composer, so a view switched away meanwhile still gets it on return. */
export function insertReference(path: string, text: string): void {
  put(path, { insert: { id: nextInsert++, text } });
}

/** The composer took the reference: this is the draft it made of it. */
export function tookReference(path: string, draft: string): void {
  put(path, { draft, insert: null, sendWords: null, stopWords: null });
}

let nextAttachment = 1;

/** Add picked, pasted or dropped files to the next message. All three paths
 *  go through the same byte sniff and photo preparation before Send can run. */
export function addAttachments(t: Target, files: Blob[]): void {
  const { path } = t;
  const v = viewOf(path);
  if (v.sending || v.attachOff || !files.length) return;
  const nameOf = (f: Blob) => ("name" in f && typeof f.name === "string" && f.name) || (f.type.startsWith("image/") ? "pasted image" : "pasted file");
  const add: Attachment[] = [];
  const big: string[] = [];
  const empty: string[] = [];
  let over = 0;
  for (const f of files) {
    const name = nameOf(f);
    if (f.size > INPUT_MAX) big.push(name);
    else if (f.size === 0) empty.push(name);
    else if (v.attachments.length + add.length >= ATTACH_PER_MESSAGE) over++;
    else add.push({ id: nextAttachment++, name, size: f.size, file: f, state: "preparing" });
  }
  const said: string[] = [];
  const quote = (ns: string[]) => ns.map((n) => `“${n}”`).join(", ");
  if (big.length) said.push(`${quote(big)} ${big.length === 1 ? "is" : "are"} over the ${sizeWords(INPUT_MAX)} input limit.`);
  if (empty.length) said.push(`${quote(empty)} ${empty.length === 1 ? "is" : "are"} empty.`);
  if (over) said.push(`At most ${ATTACH_PER_MESSAGE} files in one message: ${over} left out.`);
  put(path, {
    attachments: [...v.attachments, ...add], sendWords: null,
    attachWords: said.length ? { line: `Not attached: ${said.join(" ")}` } : null,
  });
  for (const a of add) void prepareAttachment(path, a, t.ws ? WORKSPACE_ATTACH_MAX : ATTACH_MAX);
}

/** The text a marked image adds to the draft: after what is already typed, a
 *  line break between where the harness takes them and a space where it does not
 *  (docs/proposals/chat-image-markup.md §4.3). */
export function markupDraft(draft: string, text: string, rules: SendRules): string {
  return draft.trim() ? `${draft.replace(/\s+$/u, "")}${rules.lineBreaks ? "\n" : " "}${text}` : text;
}

/** The message box holds nothing: no text, no file (Send now needs this). */
export function composerEmpty(path: string): boolean {
  const v = viewOf(path);
  return !v.draft.trim() && v.attachments.length === 0;
}

/** Put a marked image in the composer: a chip, ready to upload (it is a PNG the
 *  editor made, so there is nothing to sniff), and its notes in the draft. The
 *  upload and the send are `sendDraft`'s, unchanged. Returns why not, in words,
 *  or null. */
export function addMarkup(t: Target, file: Blob, name: string, text: string, rules: SendRules): string | null {
  const v = viewAt(t);
  if (v.sending) return "A message is being sent. Try again in a moment.";
  if (v.attachOff) return v.attachOff;
  if (v.attachments.length >= ATTACH_PER_MESSAGE) return `At most ${ATTACH_PER_MESSAGE} files in one message.`;
  putAt(t, {
    draft: markupDraft(v.draft, text, rules),
    attachments: [...v.attachments, { id: nextAttachment++, name, size: file.size, file, state: "ready" }],
    sendWords: null, stopWords: null, attachWords: null,
  });
  return null;
}

async function prepareAttachment(path: string, a: Attachment, max: number): Promise<void> {
  try {
    const header = new Uint8Array(await a.file.slice(0, 12).arrayBuffer());
    const kind = photoKind(header);
    const decision = photoDecision(kind, a.file.size, max);
    if (decision === "input-large") throw new Error(`is over the ${sizeWords(INPUT_MAX)} input limit.`);
    if (decision === "upload-large") throw new Error(`is over the ${sizeWords(max)} attachment limit.`);
    if (decision === "convert" && kind) {
      const jpeg = await convertPhoto(a.file, max, kind);
      setAttachment(path, a.id, { name: jpegName(a.name), size: jpeg.size, file: jpeg, converted: true, state: "ready" });
    } else {
      setAttachment(path, a.id, { state: "ready" });
    }
  } catch (error) {
    const v = viewOf(path);
    if (!v.attachments.some((item) => item.id === a.id)) return;
    const detail = String(error).replace(/^Error: /, "");
    put(path, {
      attachments: v.attachments.filter((item) => item.id !== a.id),
      attachWords: { line: `Not attached: “${a.name}”${detail.startsWith("is ") ? " " : ": "}${detail}` },
    });
  }
}

/** Take a file off the next message. Not while it is being sent. */
export function removeAttachment(path: string, id: number): void {
  const v = viewOf(path);
  if (v.sending) return;
  put(path, { attachments: v.attachments.filter((a) => a.id !== id), attachWords: null });
}

function setAttachment(path: string, id: number, patch: Partial<Attachment>): void {
  put(path, { attachments: viewOf(path).attachments.map((a) => (a.id === id ? { ...a, ...patch } : a)) });
}

/** A file's bytes as base64, read in 32 KiB slices (`fromCharCode` takes
 *  them as arguments). */
async function base64Of(f: Blob): Promise<string> {
  const b = new Uint8Array(await f.arrayBuffer());
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
}

/** Upload each file the host does not have yet, in order. The paths, or
 *  null when one was refused: then nothing is sent, and the chips say which. */
async function uploadAll(t: Target): Promise<string[] | null> {
  const paths: string[] = [];
  for (const a of viewAt(t).attachments) {
    if (a.path) { paths.push(a.path); continue; }
    setAttachment(t.path, a.id, { state: "uploading" });
    try {
      const file = { name: a.name, data: await base64Of(a.file) };
      const desk = deskOf(t);
      const r = desk
        ? await desk<AgentAttached>("attach", file)
        : await invoke<AgentAttached>("agent_attach", { repo: t.repo, slug: t.slug, ...file });
      setAttachment(t.path, a.id, { state: "attached", path: r.path });
      paths.push(r.path);
    } catch (e) {
      setAttachment(t.path, a.id, { state: "failed" });
      const { unsupportedFeature } = await import("./ipcws");
      const old = unsupportedFeature(e, "attachments");
      if (old) {
        const group = attachGroup(t.path);
        const off = `${old}: update Riverpup on it to attach files`;
        attachOff.set(group, off);
        emptyOff.delete(group);
        views = new Map([...views].map(([k, w]) => [k, attachGroup(k) === group ? { ...w, attachOff: off } : w]));
      }
      putAt(t, { sending: false, attachWords: old ? { line: `${old}. Nothing was sent.` } : attachWords(String(e), a.name, attachGroup(t.path)) });
      return null;
    }
  }
  return paths;
}

/** The place's activity moved: a stop's "seen to land" has served its turn,
 *  and once a new turn starts, so has "Stopped.". */
export function activityMoved(path: string, busy: boolean): void {
  const v = viewOf(path);
  const done = busy && !!v.stopWords && !v.stopWords.terminal && !v.stopWords.prompt;
  if (v.stopped || done) put(path, { stopped: false, ...(done ? { stopWords: null } : {}) });
}

/** Stop the running turn: ONE `agent_interrupt`, never repeated by itself.
 *  A host from before the row answers `unknown command`, and the words say
 *  this host can't stop a turn (`unsupportedFeature`). */
export async function stopTurn(t: Target, agent: string): Promise<void> {
  if (viewAt(t).stopping) return;
  putAt(t, { stopping: true, stopWords: null, sendWords: null });
  try {
    const desk = deskOf(t);
    const r = desk
      ? await desk<AgentStopped>("interrupt")
      : await invoke<AgentStopped>("agent_interrupt", { repo: t.repo, slug: t.slug, session: t.session });
    putAt(t, {
      stopping: false, stopped: r.interrupted,
      stopWords: r.interrupted ? { line: `Stopped. ${agent} is waiting for your next message.` } : { line: STOP_UNCONFIRMED(agent), terminal: true },
    });
    if (r.interrupted && typeof r.restored === "string") await tookBack(t, agent, r.restored, r.cleared === true);
  } catch (e) {
    // ipcws.ts is never imported statically (main.tsx's dynamic imports
    // decide what a build carries); destructured, so the build tree-shakes it.
    const { unsupportedFeature } = await import("./ipcws");
    const old = unsupportedFeature(e, "stopping a turn");
    const w = old ? { line: `${old}. Stop it in the terminal.`, terminal: true } : stopWords(String(e), agent);
    putAt(t, { stopping: false, stopWords: w });
    if (w.prompt) void loadPrompt(t);
  }
  void loadTurns(t);
}

/** Claude took the message back (`AgentStopped.restored`). It is no longer part
 *  of the conversation: its bubble goes, and its words return to this box when
 *  the box is empty. Never over what was typed since: then the stop's line
 *  offers "Put it back" (`putBackStopped`), in front of the draft. A text the
 *  host could not clear stays in the terminal's input: it is not copied here
 *  too, and the line says where it is. */
async function tookBack(t: Target, agent: string, text: string, cleared: boolean): Promise<void> {
  const cur = viewAt(t);
  const mine = [...cur.pending].reverse().find((p) => isRecordOf(p.text, text));
  if (mine) putAt(t, { pending: cur.pending.filter((p) => p !== mine) });
  // The transcript still holds the entry: hide it by its id, once read.
  await loadTurns(t);
  const read = viewAt(t).turns.data?.turns ?? [];
  const turn = [...read].reverse().find((x) => x.id && !x.notice && x.user !== null && isRecordOf(text, x.user) && !x.reply && !x.steps?.length);
  const id = turn?.id;
  const was = viewAt(t).takenBack;
  const hidden = id && !was.includes(id) ? [...was, id] : was;
  const v = viewAt(t);
  if (!cleared) {
    putAt(t, { takenBack: hidden, stopWords: { line: `Stopped before ${agent} read your message, but it is still in the terminal’s input and could not be cleared from here. Clear it in the terminal.`, terminal: true } });
  } else if (!v.draft.trim()) {
    putAt(t, { takenBack: hidden, draft: text, stopWords: { line: `Stopped before ${agent} read your message. It is back in the box below.` } });
  } else {
    putAt(t, { takenBack: hidden, stopWords: { line: `Stopped before ${agent} read your message. What you are typing is kept.`, putBack: text } });
  }
}

/** "Put it back": the message a stop took back goes in front of what is in the
 *  draft now, so nothing typed since is lost or replaced. */
export function putBackStopped(path: string): void {
  const v = viewOf(path);
  const text = v.stopWords?.putBack;
  if (!text) return;
  put(path, { draft: v.draft.trim() ? `${text} ${v.draft}` : text, stopWords: null });
}

let nextPending = 1;

/** `text` with a quote before it: a blank line between, so the message is not
 *  read as more of the quote. */
export function withQuote(quote: string | null | undefined, text: string): string {
  return quote ? `${quote}\n\n${text}` : text;
}

/** Send the draft, and its attachments: each file is uploaded first, in
 *  order, and only once every one is kept is the line sent, naming them
 *  (`attachLine`). A refused upload sends nothing. The draft and the files
 *  clear only on a confirmed delivery, which is what it answers. `quote` goes
 *  before the draft (an idea conversation's selection): the draft must pass
 *  the rule alone, and the two must pass it together. */
export async function sendDraft(t: Target, agent: string, rules: SendRules = ONE_LINE, quote?: string | null): Promise<boolean> {
  const v = viewAt(t);
  const draft = v.draft;
  const n = v.attachments.length;
  const prefix = attachmentPrefix(t);
  if (v.sending || v.attachments.some((a) => a.state === "preparing") || (!draft.trim() && !n) || attachProblem(draft, n, rules, prefix)) return false;
  if (quote && attachProblem(draft, n, rules, prefix, quote)) return false;
  putAt(t, { sending: true, sentLine: null, sendWords: null, stopWords: null, attachWords: null });
  const paths = n ? await uploadAll(t) : [];
  if (!paths) return false;
  const text = withQuote(quote, attachLine(draft, paths));
  const sent = new Set(viewAt(t).attachments.map((a) => a.id));
  try {
    // Claude stamps the transcript before agent_send's confirmation returns.
    const sentAt = Date.now();
    const held = messagesOf(viewAt(t).turns.data?.turns ?? []).flatMap((m) => (m.at !== null && isRecordOf(text, m.text) ? [m.at] : []));
    const line = { text };
    putAt(t, { sentLine: line });
    const desk = deskOf(t);
    const r = desk
      ? await desk<AgentSent>("send", { text })
      : await invoke<AgentSent>("agent_send", { repo: t.repo, slug: t.slug, session: t.session, text });
    const cur = viewAt(t);
    let sentId: number | null = null;
    if (!r.delivered) {
      // The whole draft stays. `stopped`: part of it, or someone else's text,
      // may be in the agent's input, and the host's note says which.
      putAt(t, { sending: false, sentLine: null, sendWords: { line: r.stopped ? r.note : UNCONFIRMED, terminal: true } });
    } else {
      sentId = nextPending++;
      // In the store, not at render: the drafts push is change-gated, so if
      // the person really types these words nothing else redraws the notice.
      setTimeout(() => { if (viewAt(t).sentLine === line) putAt(t, { sentLine: null }); }, OWN_SEND_SAMPLE_MS);
      putAt(t, {
        sending: false, followUp: null,
        // Only if nothing new was typed meanwhile.
        draft: cur.draft === draft ? "" : cur.draft,
        attachments: cur.attachments.filter((a) => !sent.has(a.id)),
        // A read that landed during the send may already hold its echo, and
        // no read is due to settle against what is already here.
        pending: settlePending([...cur.pending, { id: sentId, text, sentAt, queued: r.queued, held }], cur.turns.data?.turns ?? []),
      });
    }
    // This call can join a read started before the send. If that response
    // still leaves this message pending, start one fresh read after the
    // joined flight ends; an idle place will not get a busy poll to do it.
    void loadTurns(t).then(() => {
      if (sentId !== null && viewAt(t).pending.some((p) => p.id === sentId)) return loadTurns(t);
    });
    return r.delivered;
  } catch (e) {
    const w = sendWords(String(e), agent);
    putAt(t, { sending: false, sentLine: null, sendWords: w });
    if (w.prompt) void loadPrompt(t);
    return false;
  }
}

/** Read the agent's slash commands, at most once a minute unless `force`. */
export async function loadCommands(t: Target, force = false): Promise<void> {
  const c = viewAt(t).commands;
  // A desk chat takes no slash commands: nothing to list.
  if (isDesk(t)) return;
  if (c.loading || (!force && c.at !== null && Date.now() - c.at < 60_000 && c.data?.session === t.session)) return;
  putAt(t, { commands: { ...c, loading: true } });
  try {
    const data = await invoke<AgentCommands>("agent_commands", { repo: t.repo, slug: t.slug, session: t.session });
    putAt(t, { commands: { data, error: null, loading: false, at: Date.now() } });
  } catch (e) {
    putAt(t, { commands: { data: null, error: String(e), loading: false, at: Date.now() } });
  }
}

let nextRan = 1;

/** Run slash command `name` with `args` (`agent_command`). The host checks it
 *  against the session's list; `words` turns a refusal into the composer's
 *  line. What it opened is read like any prompt; a Codex command's output
 *  becomes a Command notice of this window's. */
export async function sendCommand(t: Target, name: string, args: string, words: (err: string) => SendWords): Promise<void> {
  const v = viewAt(t);
  if (v.sending) return;
  const draft = v.draft;
  if (isDesk(t)) return;
  putAt(t, { sending: true, sendWords: null, stopWords: null, attachWords: null });
  try {
    const r = await invoke<AgentCommandRun>("agent_command", { repo: t.repo, slug: t.slug, session: t.session, name, args: args || null });
    const cur = viewAt(t);
    const ran = r.output?.length ? [...cur.ran, { id: nextRan++, name: r.command, args, output: r.output.join("\n"), at: Math.floor(Date.now() / 1000) }] : cur.ran;
    putAt(t, {
      sending: false, followUp: null, ran,
      draft: cur.draft === draft ? "" : cur.draft,
      sendWords: r.delivered
        ? (r.queued ? { line: r.command === "!" ? "The command is queued: it runs in the shell when the running turn ends." : `/${r.command} is queued behind the running turn.` } : null)
        : { line: r.note, terminal: true },
    });
    if (r.opened) void loadPrompt(t);
    void loadTurns(t);
  } catch (e) {
    const w = words(String(e));
    putAt(t, { sending: false, sendWords: w });
    if (w.prompt) void loadPrompt(t);
  }
}

/** This window's command notices, as items after the transcript's. */
export function ranItems(ran: Ran[]): Item[] {
  return ran.map((r) => ({ k: "notice", key: `ran-${r.id}`, at: r.at, notice: { kind: "command", name: r.name, args: r.args, ...(r.output ? { output: r.output } : {}) } }));
}

export function selectChoice(path: string, n: number | null): void {
  const v = viewOf(path);
  if (v.answering) return;
  put(path, { selected: n, answerText: n === v.selected ? v.answerText : "", answerWords: null });
}

export function setAnswerText(path: string, text: string): void {
  put(path, { answerText: text, answerWords: null });
}

/** The boxes ticked now: the person's, else the prompt's own. */
export function ticksOf(v: ChatView, p: ReadablePrompt): number[] {
  return v.ticks ?? p.choices.filter((c) => c.checked).map((c) => c.n);
}

/** Tick or untick box `n`. A box is the first act, as a selection is. */
export function toggleTick(path: string, n: number): void {
  const v = viewOf(path);
  const d = v.prompt.data;
  if (v.answering || !d || !d.waiting || !d.readable || !d.multi) return;
  const on = new Set(ticksOf(v, d));
  if (on.has(n)) on.delete(n);
  else on.add(n);
  put(path, { ticks: [...on].sort((a, b) => a - b), selected: null, answerText: "", answerWords: null });
}

/** The free-text box's answer. Typing into it ticks it, as Claude does. */
export function setBoxText(path: string, text: string): void {
  const v = viewOf(path);
  const d = v.prompt.data;
  if (!d || !d.waiting || !d.readable || !d.multi) return;
  const { freeBox } = boxesOf(d);
  const ticks = ticksOf(v, d);
  const tick = freeBox && text.trim() && !ticks.includes(freeBox.n);
  put(path, { boxText: text, answerWords: null, ...(tick ? { ticks: [...ticks, freeBox.n].sort((a, b) => a - b), selected: null } : {}) });
}

/** A dialog whose one act is Enter (Claude's "Press Enter to continue", the
 *  result of `/login`): a plain question with ONE choice, `Continue`, and no
 *  picker. The card shows its rows and one button; the choice is selected
 *  already, so Enter answers it. */
export function isContinue(p: ReadablePrompt): boolean {
  return p.kind === "question" && !p.picker && !p.multi && p.choices.length === 1 && p.choices[0].label === "Continue" && p.choices[0].checked === undefined && !p.choices[0].text && !p.choices[0].host_only;
}

/** Answer with the selected choice, against the fingerprint on screen: a
 *  plain choice, a field's text, or a choice with its note. */
export async function sendAnswer(t: Target, agent: string): Promise<void> {
  const v = viewAt(t);
  const d = v.prompt.data;
  if (v.answering || !d || !d.waiting || !d.readable) return;
  const c = d.choices.find((x) => x.n === (v.selected ?? (isContinue(d) ? 1 : null)));
  if (!c || c.checked !== undefined) return;
  const way = choiceWay(d, c);
  const text = way.how === "plain" ? "" : v.answerText;
  if (!way.open || (way.how === "field" && !text.trim()) || draftProblem(text, way.how === "field" ? "answer" : "note")) return;
  putAt(t, { answering: true, answerWords: null });
  try {
    const desk = deskOf(t);
    const r = desk
      ? text.trim()
        ? await desk<AgentAnswer>("answer_text", { choice: c.n, fingerprint: d.fingerprint, text })
        : await desk<AgentAnswer>("answer", { choice: c.n, fingerprint: d.fingerprint })
      : text.trim()
        ? await invoke<AgentAnswer>("agent_answer_text", { repo: t.repo, slug: t.slug, session: t.session, choice: c.n, fingerprint: d.fingerprint, text })
        : await invoke<AgentAnswer>("agent_answer", { repo: t.repo, slug: t.slug, session: t.session, choice: c.n, fingerprint: d.fingerprint });
    const cur = viewAt(t);
    const a: Answered = way.how === "field" ? { label: text, at: Date.now(), confirmed: r.confirmed } : { label: r.label, note: text.trim() ? text : undefined, at: Date.now(), confirmed: r.confirmed };
    if (d.picker === "resume") a.resumed = (c.more ?? []).join(" · ");
    putAt(t, {
      ...NO_CHOICE, answering: false, answered: [...cur.answered, a],
      followUp: tellsAfter(c) ? `Now tell ${agent} what to do differently: type it here and press Enter.` : null,
    });
    if (d.picker === "resume") {
      for (const ms of RESUME_REREAD_MS) {
        setTimeout(() => { if (noSessionYet(viewAt(t).turns.error)) void loadTurns(t); }, ms);
      }
    }
  } catch (e) {
    putAt(t, { answering: false, answerWords: answerWords(String(e)) });
  }
  void loadPrompt(t);
  void loadTurns(t);
}

/** Send a multi-select's ticks. Its free-text box, when ticked, is filled
 *  first (`agent_answer_text`, which ticks it and sends nothing); that moves
 *  the prompt's fingerprint, so the prompt is read again and the boxes go
 *  against the new one, only if it still shows that box ticked. */
export async function sendMany(t: Target): Promise<void> {
  const v = viewAt(t);
  const d = v.prompt.data;
  if (v.answering || !d || !d.waiting || !d.readable || !d.multi) return;
  const { freeBox } = boxesOf(d);
  const want = ticksOf(v, d);
  const fill = !!freeBox && want.includes(freeBox.n);
  if (!want.length || (fill && (!v.boxText.trim() || draftProblem(v.boxText, "answer")))) return;
  putAt(t, { answering: true, answerWords: null });
  try {
    let fingerprint = d.fingerprint;
    if (fill) {
      const desk = deskOf(t);
      if (desk) await desk<AgentFilled>("answer_text", { choice: freeBox.n, fingerprint, text: v.boxText });
      else await invoke<AgentFilled>("agent_answer_text", { repo: t.repo, slug: t.slug, session: t.session, choice: freeBox.n, fingerprint, text: v.boxText });
      const now = desk
        ? await desk<AgentPrompt>("prompt")
        : await invoke<AgentPrompt>("agent_prompt", { repo: t.repo, slug: t.slug, session: t.session }).then((p) => own(t, p));
      putAt(t, { prompt: { data: now, error: null, loading: false, at: Date.now() } });
      if (!now.waiting || !now.readable || !now.multi || !now.choices.some((c) => c.n === freeBox.n && c.checked)) {
        putAt(t, { answering: false, answerWords: { line: "Your answer was typed into its box, then the prompt changed, so nothing was sent. Check the boxes and send again.", terminal: true } });
        void loadTurns(t);
        return;
      }
      fingerprint = now.fingerprint;
    }
    const desk = deskOf(t);
    const r = desk
      ? await desk<AgentAnsweredMany>("answer_many", { choices: want, fingerprint })
      : await invoke<AgentAnsweredMany>("agent_answer_many", { repo: t.repo, slug: t.slug, session: t.session, choices: want, fingerprint });
    const cur = viewAt(t);
    putAt(t, { ...NO_CHOICE, answering: false, answered: [...cur.answered, { label: r.labels.join(", "), at: Date.now(), confirmed: r.confirmed }] });
  } catch (e) {
    putAt(t, { answering: false, answerWords: answerWords(String(e)) });
  }
  void loadPrompt(t);
  void loadTurns(t);
}
