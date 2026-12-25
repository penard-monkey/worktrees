// The frontend's ONE door to the backend: `invoke`, `Channel`, `listen`.
//
// Every app command goes through here; nothing else in `app/src` imports
// `@tauri-apps/api/core` or `/event` (transport-check.mjs holds that line, the
// mock excepted). Plugins — opener, dialog, updater, process, `api/window` —
// are NOT app commands and keep importing their packages directly: they act on
// the machine the window runs on, whichever engine is driving it.
//
// Three doors, chosen once by `main.tsx` before anything that talks to the
// backend is imported:
//
// - The ENGINE door (`engineDoor`), which is the shipped app's. The engine is
//   this host's `worktrees serve` (one engine per host): every command goes to
//   it over an authenticated WebSocket (`ipcws.ts`), except the ones that act
//   on the machine the window runs on — serve's `ClientLocal` rows plus the
//   shim's own two — which go to Tauri IPC. ONE table decides
//   (`CLIENT_LOCAL`, `SHIM_COMMANDS`), and engine-route-check.mjs holds it
//   against dispatch.rs and the shim's `generate_handler!` both ways. The dev
//   stack (`pnpm dev:serve`, a browser) uses the same door with no local half.
// - Tauri IPC alone (`tauriDoor`): the default, which is what the mock harness
//   answers — it sits below `@tauri-apps/api/core` as a fake
//   `__TAURI_INTERNALS__`, so it works untouched.
//
// Why a module and not a WS-backed `__TAURI_INTERNALS__` (plan §III.1): inside
// a real Tauri webview that object also carries every plugin call, so a socket
// installed there would have to intercept and forward plugin traffic through an
// undocumented, per-version surface. Here plugins never pass through the door.
import { Channel as TauriChannel, invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import type { Event, EventCallback, UnlistenFn } from "@tauri-apps/api/event";
import { retrier, type Outcome, type RetryEnv, type RetryPolicy, type RetryView, type Try } from "./reconnect";
import { hostAnswer, hostWords } from "./hostwords";

export type { Event, EventCallback, UnlistenFn } from "@tauri-apps/api/event";

export type InvokeArgs = Record<string, unknown>;

/** An ordered stream the backend pushes into: a terminal's bytes (an
 *  ArrayBuffer per message) or a progress callback's values. Structural, so
 *  Tauri's class and the socket's both satisfy it. */
export interface Channel<T> {
  onmessage: (response: T) => void;
  toJSON(): string;
}

/** What a backend must provide. */
export type Door = {
  invoke<T>(cmd: string, args?: InvokeArgs): Promise<T>;
  listen<T>(event: string, handler: EventCallback<T>): Promise<UnlistenFn>;
  channel<T>(onmessage?: (response: T) => void): Channel<T>;
  /** A channel for a SHIM command (`SHIM_COMMANDS`), which goes to Tauri IPC
   *  whatever `channel` is: the engine door's `channel` is the serve
   *  socket's, whose id the shim does not know, so a shim command handed one
   *  sent its messages nowhere (`remote_pair`'s comparison code, 2026-11-14).
   *  Absent: `channel` is already the local one (Tauri's door). */
  localChannel?<T>(onmessage?: (response: T) => void): Channel<T>;
};

export const tauriDoor: Door = {
  invoke: (cmd, args) => tauriInvoke(cmd, args),
  listen: (event, handler) => tauriListen(event, handler),
  channel: (onmessage) => new TauriChannel(onmessage),
};

let door: Door = tauriDoor;

/** Replace the Tauri door. Called once, by `main.tsx`, before anything that
 *  talks to the backend is imported. */
export function openDoor(d: Door): void {
  door = d;
}

// ── congestion: a request refused `busy` waits and is sent again ────────────
//
// serve refuses a request with exactly `busy` at ADMISSION, before dispatch:
// past the connection's in-flight cap (budget.rs `admit_at`) or with its
// stream's lane full (conn.rs `lanes.run` hands the job back unrun). The body
// never ran, so sending it again cannot do the act twice. So `invoke` HOLDS
// such a request and sends it again once a reply has come back (the
// connection has room) and a backoff has passed (BUSY_FLOOR_MS, doubling to
// BUSY_CEIL_MS, so it never spins), until BUSY_DEADLINE_MS after its first
// refusal; only then does the caller get the `busy` it got before. Only
// `busy`: `rate` and `start-budget: <s>` are a device's quotas, with their
// own words, and reject at once as ever.
//
// - A STREAM (a terminal's or a dock shell's writes, resizes, wheel, close:
//   serve's `dispatch::lane`) has ONE request in flight at a time, always, and
//   the rest wait in order behind it. A refusal can only be retried in order
//   if nothing behind it was already sent: serve admits frames as they come,
//   so a keystroke sent while the one before it was being refused could be
//   admitted first. Writes waiting together go as one (their bytes joined in
//   order), so held-down keys over a slow link do not fall behind.
// - A held READ (READ_ROWS, minus JOIN_NEVER) is joined by an identical one
//   (same command and arguments): a poll whose next tick comes while its last
//   ask is held gets the held ask's answer, not a second request.
// - A held request belongs to the connection it was refused on. When the
//   engine is lost or reconnects (engine state not `up`, or a new `gen`), it
//   rejects with the engine's reason, as an in-flight one does, and is never
//   sent on the new connection by this code.
// - The bottom rail (`engineBusyState`) counts what is waiting and what was
//   refused past the deadline, by command name. Never arguments.

export const BUSY_FLOOR_MS = 100;
export const BUSY_CEIL_MS = 1_600;
export const BUSY_DEADLINE_MS = 15_000;

/** serve's rows whose capability is `read` (dispatch.rs, `[read, …]`). Held
 *  both ways by engine-route-check.mjs. */
export const READ_ROWS: readonly string[] = [
  "list_places", "list_workspace", "project_sessions", "settings_info", "get_settings", "place_reference",
  "cross_project_status", "digest", "planning_status", "planning_suggested", "quota_settings", "slots_settings",
  "limits_settings", "policy_preset_status", "list_branches", "get_fetch_interval", "get_keep_awake", "list_drafts",
  "disk_usage", "disk_place_tree", "claude_usage", "codex_usage", "kimi_usage", "claude_status", "check_update",
  "harness_sessions", "list_releases", "get_ai_config", "project_config_read", "doctor", "place_health",
  "ai_status_report", "sync_status", "sync_preview", "init_suggest", "agent_setup_status", "agent_user_skills",
  "get_codex_permissions", "get_kimi_permissions", "agent_guidance_status", "agent_guidance_diff", "agent_models",
  "pi_status", "pi_hosts", "kimi_status", "kimi_version", "codex_status", "remote_url", "project_prs", "tmux_check",
  "log_info", "get_changelog", "list_dir", "changed_files", "file_diff", "read_file", "file_readable",
  "privacy_denial", "resolve_term_paths", "resolve_doc_paths", "list_docs", "place_plan", "open_docs_viewer",
  "read_file_base64", "read_place_image", "list_shell_sessions", "agent_prompt", "agent_turns", "agent_tool_call",
  "agent_turn_text", "agent_call_image", "agent_commands", "get_term_history_opts", "ui_usage", "new_profile_id",
  "skills_list", "workspaces_list",
];
/** Read rows whose answer is not the same for two identical asks:
 *  `new_profile_id` mints an id per call, and `open_docs_viewer` opens a
 *  viewer per call. Never joined. */
export const JOIN_NEVER: readonly string[] = ["new_profile_id", "open_docs_viewer"];
/** serve's `Stream` rows (dispatch.rs). Held both ways by engine-route-check. */
export const STREAM_ROWS: readonly string[] = [
  "shell_open", "shell_write", "shell_resize", "shell_detach",
  "term_open", "term_write", "term_wheel", "term_resize", "term_close",
];

/** The stream a request belongs to, as serve's `dispatch::lane` keys it, or
 *  null. `term_open` makes an attach and has no lane yet. */
export function streamOf(cmd: string, args?: InvokeArgs): string | null {
  if (!STREAM_ROWS.includes(cmd) || cmd === "term_open") return null;
  const a = args ?? {};
  if (cmd.startsWith("term_")) return `term:${String(a.id)}`;
  return `shell:${String(a.repo)}:${String(a.slug)}:${String(a.index)}`;
}

/** Congestion as the bottom rail shows it: how many requests wait to be sent
 *  again, how many were refused for good (past the deadline) and the last such
 *  command. Command names only — no arguments, paths or message text. */
export type EngineBusy = { waiting: number; count: number; command: string | null; outstanding: number; at: number };

/** The hold's clock: the page's by default, a check's virtual one in tests. */
export type BusyClock = { now(): number; setTimeout(fn: () => void, ms: number): unknown; clearTimeout(id: unknown): void };
let busyClock: BusyClock = {
  now: () => Date.now(),
  setTimeout: (fn, ms) => setTimeout(fn, ms),
  clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
};
export function setBusyClock(c: BusyClock): void {
  busyClock = c;
}

type Waiter = { resolve: (v: unknown) => void; reject: (e: unknown) => void };
type Held = {
  cmd: string;
  args: InvokeArgs | undefined;
  join: string | null;
  waiters: Waiter[];
  gen: number;
  deadline: number;
  backoff: number;
  due: boolean;
  /** Sent again and not answered yet. A read asked now is not joined to it:
   *  its answer may be from before a change the asker just made. */
  sent: boolean;
  timer: unknown;
  /** Send it again (the closure that sent it first). */
  go: () => void;
};

let busy: EngineBusy | null = null;
let outstanding = 0;
/** Replies that came back while something was held: each is one slot the
 *  connection gave back, and lets ONE due request go. Paced this way, the
 *  held requests do not all go at once on the same tick and mostly be
 *  refused again (measured: 400 at once against loopback's 64 took 6.6 s
 *  in lockstep). Zero whenever nothing is held, so no burst is saved up. */
let credit = 0;
let refused = { count: 0, command: null as string | null, at: 0 };
const held: Held[] = [];
const busyListeners = new Set<() => void>();

function publishBusy(): void {
  const waiting = held.length;
  const next = waiting === 0 && refused.count === 0
    ? null
    : { waiting, count: refused.count, command: refused.command, outstanding, at: refused.at };
  const same = busy && next && busy.waiting === next.waiting && busy.count === next.count && busy.command === next.command;
  if (same || (busy === null && next === null)) return;
  busy = next;
  for (const fn of [...busyListeners]) fn();
}

/** The rail's words for `b`: its line and its hover. Command names only. */
export function engineBusyText(b: EngineBusy, time: (at: number) => string): { line: string; title: string } {
  const n = (k: number, one: string, many: string) => `${k} ${k === 1 ? one : many}`;
  const secs = Math.round(BUSY_DEADLINE_MS / 1000);
  const parts = ["Engine busy"];
  if (b.waiting > 0) parts.push(`waiting to send ${b.waiting}`);
  if (b.count > 0) parts.push(`${n(b.count, "request", "requests")} refused`);
  if (b.waiting === 0 && b.command) parts.push(b.command.replace(/_/g, " "));
  const title: string[] = [];
  if (b.waiting > 0) title.push(`The engine is at capacity. ${n(b.waiting, "request waits", "requests wait")} to be sent again as replies come back; each is given up after ${secs} s.`);
  if (b.count > 0) title.push(`${n(b.count, "request was", "requests were")} given up after waiting ${secs} s. Last: ${b.command ?? "?"} at ${time(b.at)}. The client had ${b.outstanding} requests awaiting replies. Dismiss to clear.`);
  return { line: parts.join(" · "), title: title.join(" ") };
}
export const engineBusyState = (): EngineBusy | null => busy;
export function listenEngineBusy(fn: () => void): () => void {
  busyListeners.add(fn);
  return () => { busyListeners.delete(fn); };
}
/** Dismiss the refusals. What still waits keeps showing until it is sent. */
export function clearEngineBusy(): void {
  refused = { count: 0, command: null, at: 0 };
  publishBusy();
}

const joinKey = (cmd: string, args?: InvokeArgs): string | null => {
  if (!READ_ROWS.includes(cmd) || JOIN_NEVER.includes(cmd)) return null;
  try {
    return `${cmd}\n${JSON.stringify(args ?? null)}`;
  } catch {
    return null;
  }
};

function unhold(h: Held): void {
  const i = held.indexOf(h);
  if (i >= 0) held.splice(i, 1);
  if (!held.length) credit = 0;
  if (h.timer !== null) busyClock.clearTimeout(h.timer);
  h.timer = null;
}

/** Send once, as `door` answers; a reply that is not `busy` is room. */
async function sendOnce<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  outstanding++;
  let room = true;
  try {
    return hostAnswer(await door.invoke<T>(cmd, args));
  } catch (e) {
    if (e === "busy") room = false;
    throw typeof e === "string" ? hostWords(e) : e;
  } finally {
    outstanding--;
    if (room) {
      if (held.length) credit++;
      wakeHeld();
    }
  }
}

/** Send, holding a `busy` refusal until it is answered otherwise or its
 *  deadline passes. */
function sendHolding<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  const join = joinKey(cmd, args);
  if (join !== null) {
    const twin = held.find((h) => h.join === join && !h.sent);
    if (twin) return new Promise<T>((resolve, reject) => twin.waiters.push({ resolve: resolve as (v: unknown) => void, reject }));
  }
  return new Promise<T>((resolve, reject) => {
    const waiter: Waiter = { resolve: resolve as (v: unknown) => void, reject };
    let h: Held | null = null;
    const go = () => {
      sendOnce<T>(cmd, args).then(
        (v) => { if (h) unhold(h); publishBusy(); for (const w of h ? h.waiters : [waiter]) w.resolve(v); },
        (e) => {
          const now = busyClock.now();
          if (e === "busy" && h === null && join !== null) {
            // Refused while an identical read is already held: ride on it.
            const twin = held.find((x) => x.join === join && !x.sent);
            if (twin) {
              twin.waiters.push(waiter);
              return;
            }
          }
          if (e === "busy" && h === null) {
            h = { cmd, args, join, waiters: [waiter], gen: engine.gen, deadline: now + BUSY_DEADLINE_MS, backoff: BUSY_FLOOR_MS, due: false, sent: false, timer: null, go };
          }
          if (e !== "busy" || h === null || now >= h.deadline || engine.kind !== "up" || engine.gen !== h.gen) {
            if (h) unhold(h);
            if (e === "busy") refused = { count: refused.count + 1, command: cmd, at: busyClock.now() };
            publishBusy();
            for (const w of h ? h.waiters : [waiter]) w.reject(e);
            return;
          }
          const cur = h;
          cur.due = false;
          cur.sent = false;
          if (!held.includes(cur)) held.push(cur);
          const wait = Math.min(cur.backoff, cur.deadline - now);
          cur.backoff = Math.min(cur.backoff * 2, BUSY_CEIL_MS);
          const expire = () => {
            cur.timer = null;
            unhold(cur);
            refused = { count: refused.count + 1, command: cmd, at: busyClock.now() };
            publishBusy();
            for (const w of cur.waiters) w.reject("busy");
          };
          cur.timer = busyClock.setTimeout(() => {
            cur.timer = null;
            if (busyClock.now() >= cur.deadline) return expire();
            cur.due = true;
            wakeHeld();
            // No room yet: it goes at the next reply, or after BUSY_CEIL_MS in any
            // case (the slot it needs may be one this connection does not hold:
            // a device's other connections, its attaches), or fails at its
            // deadline, whichever is first.
            if (cur.due) {
              const left = cur.deadline - busyClock.now();
              cur.timer = busyClock.setTimeout(() => {
                cur.timer = null;
                if (busyClock.now() >= cur.deadline) return expire();
                if (!cur.due) return;
                cur.due = false;
                cur.sent = true;
                cur.go();
              }, Math.min(BUSY_CEIL_MS, left));
            }
          }, wait);
          publishBusy();
        },
      );
    };
    go();
  });
}

/** Send held requests whose backoff has passed, in hold order: one for each
 *  reply that came back (`credit`), or one when nothing at all is in flight. */
function wakeHeld(): void {
  if (!held.length) credit = 0;
  for (const h of [...held]) {
    if (!h.due) continue;
    if (credit > 0) credit--;
    else if (outstanding > 0) break;
    h.due = false;
    h.sent = true;
    if (h.timer !== null) busyClock.clearTimeout(h.timer);
    h.timer = null;
    // Still counted as waiting until its answer: unheld on the outcome.
    h.go();
  }
}

/** The engine went down or reconnected: what waits for the old connection
 *  rejects as an in-flight request does, with the engine's reason. */
function dropHeld(): void {
  const lost = held.filter((h) => engine.kind !== "up" || engine.gen !== h.gen);
  if (!lost.length) return;
  const why = "reason" in engine && engine.reason ? engine.reason : "the engine connection was lost while this request waited to be sent";
  for (const h of lost) {
    unhold(h);
    for (const w of h.waiters) w.reject(why);
  }
  publishBusy();
}

// One request in flight per stream; what waits behind it goes in order, and
// writes waiting together go as one.
type Queued = { cmd: string; args: InvokeArgs | undefined; waiters: Waiter[] };
const streams = new Map<string, { busy: boolean; queue: Queued[] }>();
const WRITES: readonly string[] = ["term_write", "shell_write"];
/** The stream rows that end a stream: always sent, even after a hole. */
const ENDS_STREAM: readonly string[] = ["term_close", "shell_detach"];
/** Writes are joined only up to this many bytes, far under serve's message
 *  limit (ipcws refuses a frame over it), so held pastes never make one. */
const JOIN_BYTES = 256 * 1024;

function pump(key: string): void {
  const s = streams.get(key);
  if (!s || s.busy) return;
  const q = s.queue.shift();
  if (!q) {
    streams.delete(key);
    return;
  }
  if (WRITES.includes(q.cmd) && Array.isArray(q.args?.data)) {
    while (s.queue[0]?.cmd === q.cmd && Array.isArray(s.queue[0].args?.data)
      && (q.args!.data as unknown[]).length + (s.queue[0].args!.data as unknown[]).length <= JOIN_BYTES) {
      const n = s.queue.shift()!;
      q.args = { ...q.args, data: [...(q.args!.data as unknown[]), ...(n.args!.data as unknown[])] };
      q.waiters.push(...n.waiters);
    }
  }
  s.busy = true;
  sendHolding(q.cmd, q.args).then(
    (v) => { for (const w of q.waiters) w.resolve(v); },
    (e) => {
      for (const w of q.waiters) w.reject(e);
      // Given up as busy: what waited behind it goes too, so a shell never gets
      // the keys after a hole (`echo a` + lost middle + `b⏎` is another command).
      // A close or detach stays and is sent: it ends the stream, and dropping
      // it would leave the attach on serve until the connection closes.
      if (e === "busy") {
        const keep = s.queue.filter((n) => ENDS_STREAM.includes(n.cmd));
        for (const n of s.queue) if (!keep.includes(n)) for (const w of n.waiters) w.reject("busy");
        s.queue.splice(0, s.queue.length, ...keep);
      }
    },
  ).finally(() => {
    s.busy = false;
    pump(key);
  });
}

export function invoke<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  const key = streamOf(cmd, args);
  if (key === null) return sendHolding<T>(cmd, args);
  return new Promise<T>((resolve, reject) => {
    let s = streams.get(key);
    if (!s) streams.set(key, (s = { busy: false, queue: [] }));
    s.queue.push({ cmd, args, waiters: [{ resolve: resolve as (v: unknown) => void, reject }] });
    pump(key);
  });
}

export function listen<T>(event: string, handler: EventCallback<T>): Promise<UnlistenFn> {
  return door.listen<T>(event, handler);
}

/** `new Channel<T>()`, as the call sites wrote it against Tauri. The door
 *  decides whose channel it is — Tauri's, or the socket's — which is why this
 *  is a constructor function returning the door's object rather than a class. */
export const Channel = function <T>(onmessage?: (response: T) => void): Channel<T> {
  return door.channel<T>(onmessage);
} as unknown as new <T>(onmessage?: (response: T) => void) => Channel<T>;

/** `new ShimChannel<T>()`: the channel a SHIM command takes (`remote_pair`'s
 *  `onEvent`). `Channel` is the engine's, which is serve's socket in the app. */
export const ShimChannel = function <T>(onmessage?: (response: T) => void): Channel<T> {
  return door.localChannel ? door.localChannel<T>(onmessage) : door.channel<T>(onmessage);
} as unknown as new <T>(onmessage?: (response: T) => void) => Channel<T>;

/** What the menu bar sends the window in front (src-tauri/src/winmenu.rs). */
export type MenuChosen = {
  id: string;
  chord: { key: string; code: string; shift: boolean; alt: boolean; focus: boolean } | null;
};

/** Hear the menu bar, which is the SHIM's and not the engine's: `listen` is
 *  the socket's in the app. `label` is this window's, and the target matters:
 *  an untargeted listener hears what was sent to the OTHER window too. A
 *  browser page has no menu bar and never hears one. */
export function listenMenu(label: string, handler: (m: MenuChosen) => void): Promise<UnlistenFn> {
  if (!("__TAURI_INTERNALS__" in window)) return Promise.resolve(() => {});
  return tauriListen<MenuChosen>("menu:item", (e) => handler(e.payload), { target: { kind: "WebviewWindow", label } });
}

/** Hear an event the SHIM sends to this window alone (pane.rs's
 *  `pane:changed`, `pane:dock`, `pane:show`, sent to main): like the menu bar,
 *  never the engine's, and targeted, so a window never hears another's. A
 *  browser page has no shim and never hears one; the harness's mock answers
 *  through `tauriListen` like the app. */
export function listenShim<T>(label: string, event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!("__TAURI_INTERNALS__" in window)) return Promise.resolve(() => {});
  return tauriListen<T>(event, (e) => handler(e.payload), { target: { kind: "WebviewWindow", label } });
}

// ── does this window run on the host ────────────────────────────────────────

/** Why this window cannot act on its engine's paths, or null when it can.
 *  The plugins (opener, dialog) and the client-local commands act on the
 *  machine the WINDOW runs on (§4.4): on the host that is the engine's machine
 *  too, and a host path means the same file; on a remote window it does not,
 *  and in a browser (the dev stack) there are no plugins at all. */
let away: string | null = null;

/** Does this window have the app's own process behind it (Tauri's shim, or
 *  the mock harness that stands in for it)? False in a browser: the web
 *  edition and the dev stack, where a surface that asks the shim (which
 *  engine this window drives, joining a host, the feedback widget) is
 *  hidden rather than refused. */
export function hasShim(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Does this window run on its engine's host — may it reveal, open or pick a
 *  host path? The ONE predicate every path-taking plugin call and button asks
 *  (`onhost.ts`). */
export function windowOnHost(): boolean {
  return away === null;
}

/** The reason a path-taking act is greyed, for its title and its refusal. */
export function notOnHost(what: string): string {
  return `${what} is not available here: ${away ?? "this window runs on the host"}`;
}

/** Set by `main.tsx` before anything renders: the dev stack's browser page,
 *  or the remote door. */
export function setAway(why: string | null): void {
  away = why;
}

/** This window is a page in a browser: the web edition. Its size is the
 *  browser's (a phone's), and its address can carry a chat link. */
let browser = false;

export function inBrowser(): boolean {
  return browser;
}

/** Set by `main.tsx` before anything renders; the harness's `?web`. */
export function markBrowser(): void {
  browser = true;
}

/** The paired host this window drives, or null for this machine's own engine. */
let remoteName: string | null = null;

export function remoteHost(): string | null {
  return remoteName;
}

/** This window drives the paired host `hostName`: it is not on its engine's
 *  host. The remote door's, and the harness's `?remote`. */
export function markRemote(hostName: string): void {
  setAway(`this window drives ${hostName}, and a path there is not a path on this machine`);
  remoteName = hostName;
}

// ── the engine door ─────────────────────────────────────────────────────────

/** serve's `ClientLocal` rows (crates/worktrees-cli/src/serve/dispatch.rs):
 *  each acts on the machine the window runs on — its clipboard, its editor, its
 *  terminal emulator, its page zoom, its own app bundle — so serve refuses it
 *  and the shipped app runs it in its own process, over Tauri IPC. */
export const CLIENT_LOCAL: readonly string[] = [
  "copy_text",
  "install_app_version",
  "open_editor",
  "detect_editors",
  "open_terminal",
  "set_zoom",
];

/** The shim's own commands: not serve rows at all, and never to become ones.
 *  `engine_connect` finds or starts serve and is the ONLY way its token reaches
 *  the page; `raise_window` brings the main window forward for `app:open-doc`;
 *  `open_companion` opens (or raises) the Ideas companion window, and
 *  `close_companion` closes it when the Ideas beta is turned off;
 *  `dev_build` is the DEV marker a build that is not an installed release
 *  draws (devmarker.ts), null for a release; `app_build` is this app's own
 *  version, how it was installed and whether it is such a build, for Settings
 *  → Updates' one Update (oneupdate.ts);
 *  `window_zoom` is the calling window's own kept zoom and `menu_ideas` puts
 *  the Ideas beta's items in the menu bar. The `pane_*` ones are pane
 *  windows' (src-tauri/src/pane.rs): pop a selection out, which window holds
 *  what, focus one, close one from main, a pane window's own key, Dock to main,
 *  and a link out of
 *  a pane window shown in main. The
 *  `remote_*` ones are the remote door's (src-tauri/src/remote.rs): the hosts
 *  this machine is paired with, pairing, the choice of engine, following a
 *  host that moved (its address code), the pinned pipe to a paired host
 *  (`ipcremote.ts`), and a remote window's own settings. */
export const SHIM_COMMANDS: readonly string[] = [
  "engine_connect",
  "raise_window",
  "dev_build",
  "app_build",
  "open_companion",
  "close_companion",
  "pane_open",
  "pane_windows",
  "pane_focus",
  "pane_close",
  "pane_self",
  "pane_dock",
  "pane_hold",
  "pane_retitle",
  "pane_show_in_main",
  "window_zoom",
  "menu_ideas",
  "remote_hosts",
  "remote_choose",
  "remote_forget",
  "remote_pair",
  "remote_readdress",
  "remote_connect",
  "remote_send",
  "remote_close",
  "remote_settings_get",
  "remote_settings_set",
];

const LOCAL = new Set([...CLIENT_LOCAL, ...SHIM_COMMANDS]);

/** Where the page stands with the engine. `gen` counts successful connections:
 *  0 means none yet (the app has not mounted), and every bump is a new socket
 *  that terminals re-attach through (their React keys carry it).
 *
 *  - `starting`: one try in flight. `phase` is the shim's news about a long
 *    one ("waiting-old": a serve still stopping; "starting": spawning one);
 *    `reason` is why the engine is not up (null at launch).
 *  - `waiting`: the next automatic try is at `at` (`performance.now()`'s
 *    clock). `notOurs`: the serve that went was started outside the app, so
 *    the retries only reconnect.
 *  - `hidden`: a try fell due while the window was hidden, and waits to be seen.
 *  - `down`: the retries have STOPPED (the crash-loop limit); only Reconnect
 *    now goes on. */
export type EngineState =
  | { kind: "starting"; gen: number; phase: string | null; manual: boolean; reason: string | null }
  | { kind: "up"; gen: number }
  | { kind: "waiting"; gen: number; reason: string; at: number; notOurs: boolean }
  | { kind: "hidden"; gen: number; reason: string; notOurs: boolean }
  | { kind: "down"; gen: number; reason: string };

// "up" at gen 0 is what every door but the engine door reports: the mock and
// plain Tauri have no engine to lose, so nothing gates on them.
let engine: EngineState = { kind: "up", gen: 0 };
const engineSubs = new Set<() => void>();

function setEngine(s: EngineState) {
  engine = s;
  dropHeld();
  for (const f of [...engineSubs]) f();
}

/** The current engine state (`useSyncExternalStore`'s snapshot). */
export function engineState(): EngineState {
  return engine;
}

/** Subscribe to engine state changes. Returns the unsubscribe. */
export function onEngineState(f: () => void): () => void {
  engineSubs.add(f);
  return () => {
    engineSubs.delete(f);
  };
}

let reconnector: (() => Promise<void>) | null = null;

/** Reconnect now: cancel the pending retry and try at once — allowed to start
 *  a serve, because a person asked. A no-op where there is no engine door. */
export function reconnectEngine(): Promise<void> {
  return reconnector ? reconnector() : Promise.resolve();
}

/** A socket door, as `ipcws.ts` makes one: `ready` settles once the handshake
 *  has proven the server (or failed), and `declare` tells serve which events
 *  this page listens for (sent once the proof passes). */
export type EngineSocket = Door & { ready: Promise<void>; declare(names: readonly string[]): void };

/** One dial, as the engine door asks for it: the try's `reason` (null at
 *  launch) and its `start` permission and `manual` mark for the shim, `onLost`
 *  for the socket to report that it died — refused, mismatched, or closed —
 *  once, and `onPhase` for the shim's news about a long try. */
export type DialAsk = {
  reason: string | null;
  start: boolean;
  manual: boolean;
  onLost: (msg: string) => void;
  onPhase: (phase: string) => void;
};

/** What a dial found: the socket, and the shim's two facts — is this serve the
 *  app's (`owned`), and did this dial start it (`started`). A dial that throws
 *  rejects with the shim's `ConnectError` ({message, started, declined}), or
 *  with anything else, which reads as a plain failure. */
export type Dialled = { sock: EngineSocket; owned: boolean; started: boolean };

export type Dial = (ask: DialAsk) => Promise<Dialled>;

/** Events that are one act each rather than a state, kept for a moment when
 *  they arrive with nobody listening and handed to the first listener.
 *  `app:open-doc` is a `worktrees show`: serve holds one until a connection
 *  DECLARES it listens for it, which this door does only while App's listener
 *  is there (§9.3) — so serve does the waiting, and what is kept here is what
 *  slips between a declaration and a listener going: StrictMode's throwaway
 *  listener lets go a microtask late, and the frame that says so goes on the
 *  next macrotask. A state event (`sessions:busy`, `places:changed`) is never
 *  kept: a late one would be a stale set, and the next tick sends a fresh one
 *  anyway. */
const ONE_SHOT: ReadonlySet<string> = new Set(["app:open-doc"]);
/** How long an unheard one-shot event waits. It bridges "authenticated" to
 *  "App is listening", which is seconds; the request it carries was already up
 *  to 30 s old (`inbox::MAX_AGE_SECS`), and a document opening a minute after
 *  it was asked for would be a surprise, not a service. */
export const ONE_SHOT_TTL_MS = 10_000;
const ONE_SHOT_MAX = 16;

/** A channel for a door with no socket: nothing will ever arrive on it, and the
 *  call it is handed to fails anyway. */
function deadChannel<T>(onmessage?: (response: T) => void): Channel<T> {
  return { onmessage: onmessage ?? (() => {}), toJSON: () => "__CHANNEL__:0" };
}

/** The shim's rejection, or anything a dial threw, as an outcome's fields. */
function dialFailure(e: unknown): { reason: string; started: boolean; declined: boolean } {
  if (typeof e === "object" && e !== null && typeof (e as { message?: unknown }).message === "string") {
    const f = e as { message: string; started?: unknown; declined?: unknown };
    return { reason: f.message, started: f.started === true, declined: f.declined === true };
  }
  return { reason: String(e), started: false, declined: false };
}

/** The engine door's handle on its retries: `connect` is the launch's try,
 *  `visibility` is called on every `visibilitychange`. */
export type EngineDoor = Door & { connect(): Promise<void>; visibility(): void };

/** The shipped app's door: `local` (Tauri's, or null in a browser, where every
 *  command goes to the socket and serve refuses the client-local ones) for the
 *  names in `CLIENT_LOCAL` and `SHIM_COMMANDS`, and the engine socket that
 *  `dial` opens for everything else.
 *
 *  It owns its event listeners rather than lending them to one socket, so a
 *  reconnect re-subscribes every one of them on the new socket — once per
 *  socket, whatever happened in between — and a component that listened
 *  before the engine died hears it after. It tells each socket which of them
 *  have a live handler (`declare`, §9.3) — once per macrotask, and afresh on
 *  every reconnect — because serve sends a one-shot event only to a socket
 *  that said it listens for it. Channels come from the socket
 *  current when they are made; a terminal makes a new one when it re-attaches.
 *  When the socket dies the door retries on its own (`reconnect.ts` holds when,
 *  and whether a try may start a serve); `reconnectEngine()` tries at once.
 *  `env.now` also ages the one-shot events kept for a late listener. */
export function engineDoor(local: Door | null, dial: Dial, env: RetryEnv, policy: RetryPolicy = {}): EngineDoor {
  // Nothing reaches the page until the first connect succeeds: the gate in
  // main.tsx mounts the app at gen 1, never against a dead engine.
  setEngine({ kind: "starting", gen: 0, phase: null, manual: false, reason: null });
  let sock: EngineSocket | null = null;
  let gen = 0;
  let failure = "the engine is not connected yet";
  const handlers = new Map<string, Set<EventCallback<unknown>>>();
  // The socket being connected or in use, and the names this door listens to
  // on it. Wired from the moment `dial` returns it, before its handshake is
  // through: a frame serve sends right behind its ok is handed on as the proof
  // passes, synchronously, ahead of anything awaiting `ready`.
  let wired: { s: EngineSocket; names: Set<string> } | null = null;
  // One-shot events nobody was listening for yet (`ONE_SHOT`).
  const parked: { name: string; e: Event<unknown>; at: number }[] = [];
  // What the socket being connected or in use was last told this door listens
  // for (§9.3): serve sends a one-shot event only to a connection that
  // declared it, and holds a `worktrees show` until one has. The set is the
  // names with a LIVE handler — not ONE_SHOT's, which are wired for parking
  // whether or not anyone listens — so a show waits in serve until App
  // listens. At most one frame per macrotask, so StrictMode's listen,
  // unlisten, listen is one frame or none. Every new socket is told afresh;
  // it starts out having declared nothing, so an empty set needs no frame.
  let told: { s: EngineSocket; names: string } | null = null;
  let telling = false;
  const tell = () => {
    telling = false;
    const s = wired?.s;
    if (!s) return;
    const names = [...handlers].filter(([, hs]) => hs.size > 0).map(([name]) => name).sort();
    const key = names.join("\n");
    if (told?.s === s ? told.names === key : names.length === 0) return;
    told = { s, names: key };
    s.declare(names);
  };
  const retell = () => {
    if (telling) return;
    telling = true;
    setTimeout(tell, 0);
  };

  const deliver = (name: string) => (e: Event<unknown>) => {
    const hs = handlers.get(name);
    if (hs?.size) {
      for (const h of [...hs]) h(e);
    } else if (ONE_SHOT.has(name)) {
      parked.push({ name, e, at: env.now() });
      if (parked.length > ONE_SHOT_MAX) parked.shift();
    }
  };
  const wire = (name: string) => {
    if (!wired || wired.names.has(name)) return;
    wired.names.add(name);
    void wired.s.listen(name, deliver(name));
  };
  // Handed on a macrotask after a listener arrives, not a microtask: React's
  // StrictMode listens, lets go and listens again, and App lets go a microtask
  // late (`un.then(f => f())`), so by now only the listener that stays is here.
  const flush = (name: string) =>
    setTimeout(() => {
      const hs = handlers.get(name);
      if (!hs?.size) return;
      const due = parked.filter((p) => p.name === name);
      parked.splice(0, parked.length, ...parked.filter((p) => p.name !== name));
      for (const p of due) {
        if (env.now() - p.at > ONE_SHOT_TTL_MS) continue;
        for (const h of [...hs]) h(p.e);
      }
    }, 0);

  /** One try: dial, wire, prove, go live. */
  async function attempt(t: Try, onPhase: (p: string) => void): Promise<Outcome> {
    sock = null;
    wired = null;
    // `onLost` can fire before `dial` has returned the socket it belongs to;
    // the holder lets it name which socket it is about.
    const holder: { s: EngineSocket | null } = { s: null };
    let started = false;
    try {
      const d = await dial({
        reason: t.reason === null ? null : t.manual ? t.reason : `automatic retry ${t.attempt}: ${t.reason}`,
        start: t.start,
        manual: t.manual,
        onPhase,
        onLost: (msg) => {
          // A dead socket is listened on no more: a name first listened to
          // while the engine is down is wired by the next try, to its socket.
          if (wired?.s === holder.s) wired = null;
          if (sock === null || sock !== holder.s) return; // not live yet: the catch below reports it
          sock = null;
          failure = msg;
          retries.lost(msg);
        },
      });
      started = d.started;
      holder.s = d.sock;
      wired = { s: d.sock, names: new Set() };
      for (const name of [...ONE_SHOT, ...handlers.keys()]) wire(name);
      tell(); // held by the socket until serve's proof passes, then sent first
      await d.sock.ready;
      sock = d.sock;
      gen += 1;
      return { ok: true, owned: d.owned, started };
    } catch (e) {
      wired = null;
      const f = dialFailure(e);
      failure = f.reason;
      return { ok: false, reason: f.reason, started: started || f.started, declined: f.declined };
    }
  }

  const retries = retrier(env, attempt, (v: RetryView) => {
    if (v.kind === "up") setEngine({ kind: "up", gen });
    else if (v.kind === "trying") setEngine({ kind: "starting", gen, phase: v.phase, manual: v.manual, reason: v.reason });
    else if (v.kind === "waiting") setEngine({ kind: "waiting", gen, reason: v.reason, at: v.at, notOurs: v.notOurs });
    else if (v.kind === "hidden") setEngine({ kind: "hidden", gen, reason: v.reason, notOurs: v.notOurs });
    else setEngine({ kind: "down", gen, reason: v.reason });
  }, policy);
  reconnector = retries.now;

  return {
    connect: retries.boot,
    visibility: retries.visibility,
    invoke<T>(cmd: string, args?: InvokeArgs): Promise<T> {
      if (local && LOCAL.has(cmd)) return local.invoke<T>(cmd, args);
      if (sock) return sock.invoke<T>(cmd, args);
      return Promise.reject(failure);
    },
    listen<T>(event: string, handler: EventCallback<T>): Promise<UnlistenFn> {
      let set = handlers.get(event);
      if (!set) {
        handlers.set(event, (set = new Set()));
        wire(event);
      }
      const h = handler as EventCallback<unknown>;
      set.add(h);
      retell();
      if (parked.some((p) => p.name === event)) flush(event);
      return Promise.resolve(() => {
        handlers.get(event)?.delete(h);
        retell();
      });
    },
    channel<T>(onmessage?: (response: T) => void): Channel<T> {
      return sock ? sock.channel<T>(onmessage) : deadChannel<T>(onmessage);
    },
    localChannel<T>(onmessage?: (response: T) => void): Channel<T> {
      return local ? local.channel<T>(onmessage) : deadChannel<T>(onmessage);
    },
  };
}

// ── the remote door ─────────────────────────────────────────────────────────

/** Client-local commands that act on a HOST object — an editor opened at a
 *  host path, a terminal attached to a host tmux session: on a remote window
 *  neither names anything here, so the door refuses them with the reason, and
 *  their buttons are greyed. */
export const HOST_PATH_LOCAL: readonly string[] = ["open_editor", "open_terminal"];

/** A remote window's view state is its own (§9.1): these engine rows go to the
 *  shim's per-device blob instead, so the host's `ui-state.json` — its own
 *  window's — is never written by a device, and a device that may not write
 *  is not refused on every save. */
export const REMOTE_SETTINGS: Readonly<Record<string, string>> = {
  get_settings: "remote_settings_get",
  set_settings: "remote_settings_set",
};

/** serve's rows whose capability is `admin` (dispatch.rs, `Engine [admin, …]`):
 *  host-wide configuration. A device paired without `admin` is refused each
 *  one, so a remote window does not ask — it says why instead, and a panel
 *  that needs one says "needs admin on the host". engine-route-check.mjs holds
 *  this list against the Rust both ways; serve still decides every call. */
export const ADMIN_ROWS: readonly string[] = [
  "add_project", "probe_dir", "create_project", "clone_project", "clone_cancel", "init_repo",
  "create_initial_commit", "remove_project", "set_planning_default", "set_project_planning",
  "set_quota_settings", "set_limits", "set_fetch_interval", "set_keep_awake", "mcp_status", "mcp_uninstall", "codex_mcp_status",
  "codex_mcp_uninstall", "codex_mcp_migration_plan", "pi_mcp_status", "pi_mcp_uninstall", "kimi_mcp_status",
  "sync_hub_list", "sync_hubs", "sync_hub_choose", "sync_hub_forget", "sync_apply", "diagnostics", "log_tail", "set_term_history_opts", "term_history_info",
  "term_history_clear", "ui_events_clear", "profiles_info", "delete_profile", "skill_inspect",
  "skill_preview_git", "skill_remove", "devices_list", "device_narrow", "update_harness", "restart_harness_sessions",
];

/** serve's rows no device ever reaches (`HostConsole`, `Loopback`): pairing
 *  and device administration, what widens agents, the CLI's own update —
 *  done at the host itself. Held both ways by engine-route-check.mjs. */
export const CONSOLE_ROWS: readonly string[] = [
  "set_cross_project", "set_project_private", "apply_policy_preset", "update_cli", "mcp_install", "codex_mcp_install",
  "pi_mcp_install", "kimi_mcp_set", "codex_mcp_migrate", "agent_link_skills", "set_codex_permissions", "set_kimi_permissions",
  "set_agent_guidance", "set_agent_guidance_skill", "agent_guidance_merge", "set_pi_trust", "set_pi_allowed", "pi_host_edit",
  "set_kimi_allowed", "set_codex_allowed", "sync_batch_preview", "sync_batch_apply", "ui_events_append", "note_visit", "save_profile", "set_project_profile", "set_default_profile",
  "skill_install_local", "skill_install_git", "device_set_scope", "device_disable", "device_enable",
  "device_set_expiry", "device_set_stepup", "devices_revoke_all_others", "pair_begin", "pair_decide",
  "pair_cancel", "pair_status", "identity_rotate", "set_slot_capacity", "remote_enable", "remote_disable",
  "remote_status", "remote_advertise", "remote_candidates", "device_rename",
  "web_status", "web_enable", "web_disable", "web_enroll", "web_enroll_decide", "web_enroll_cancel", "web_passkey_remove", "web_sign_out_all",
  "remote_mcp_status", "remote_mcp_enable", "remote_mcp_disable", "remote_mcp_connect", "remote_mcp_connect_cancel", "remote_mcp_client_remove", "remote_mcp_clients_remove_all", "remote_mcp_removal_decide", "remote_mcp_removal_unkeep", "remote_mcp_codes", "remote_mcp_client_seen",
  // who a new project's first commit could be by: other projects' identities
  // and the global one are the host's personal data
  "commit_identities",
  "push_key_import", "push_key_remove", "push_status", "push_dry_run", "push_allow_security",
  "ideas_list", "idea_read", "idea_create", "idea_write", "idea_rename", "idea_remove", "idea_adopt",
  "idea_relate", "idea_merge", "idea_combine", "idea_split", "idea_related", "idea_versions", "idea_restore",
  "idea_conversations", "idea_conversation_start", "idea_conversation_resume", "idea_conversation_close",
  "idea_conversation_remove", "idea_conversation_rename", "idea_turns", "idea_turn_text", "idea_tool_call",
  "idea_prompt", "idea_answer", "idea_answer_text", "idea_answer_many", "idea_send", "idea_attach", "idea_interrupt", "idea_term_open",
  // named workspaces (idea board phase 2): desktop only (`workspaces_list`
  // is a device's since iOS phase 1, but not this window's: CONSOLE_SHAPED)
  "workspace_create", "workspace_rename", "workspace_remove", "workspace_set_projects",
  "workspace_reorder", "workspace_set_color",
  // workspace chats: Claude in a workspace's own folder, desktop only
  "workspace_chats", "workspace_chat_start", "workspace_chat_tidy", "workspace_chat_resume", "workspace_chat_fold", "workspace_chat_close", "workspace_chat_remove",
  "workspace_chat_rename", "workspace_turns", "workspace_turn_text", "workspace_tool_call", "workspace_prompt",
  "workspace_answer", "workspace_answer_text", "workspace_answer_many", "workspace_send", "workspace_attach", "workspace_interrupt",
  "workspace_term_open",
  // group chat's shares (PR A): the owner's acts and listings
  "share_create", "share_again", "share_allow", "share_remove_guest", "share_stop", "guest_places_hide",
  "share_requests_list", "share_request_dismiss", "shares_all", "guests_list", "guest_remove", "owner_set_name",
  // group chat PR D: Use these, recorded in the thread after a confirmed send
  "share_used",
  // and the proof before it that the lane's live session is the bound one
  "share_check",
  // plans and their workspaces (idea board phase 4): desktop only
  "plan_make", "plan_read", "plan_add_ideas", "plan_remove_idea", "plan_add_project",
  // and what a plan does (phase 5)
  "plan_set_project", "new_place_briefed", "open_place_briefed", "plan_start", "plan_link_place",
  "workspace_from_plan", "workspace_set_plan", "workspace_link_idea", "workspace_unlink_idea", "workspace_overview",
  // the Ideas window's chips: the workspaces an idea is linked to
  "idea_workspaces",
  // a workspace's linked ideas' conversations, beside its own chats
  "workspace_idea_conversations", "project_requests", "project_request_answer", "project_request_approve",
  // A workspace's memory: the host's own folder, the console's.
  "workspace_memory", "workspace_memory_make", "workspace_memory_file", "workspace_memory_image", "workspace_memory_write",
  "workspace_memory_put", "workspace_memory_log", "workspace_memory_diff", "workspace_memory_revert",
];

/** Rows a device MAY call whose device answer is a projection this window's
 *  UI does not read. `workspaces_list` opened to paired devices for the phone
 *  (iOS workspaces phase 1): a device gets each fully covered workspace's id,
 *  name, colour, order and member roots, and no plan, ideas or member names,
 *  while every view and act of this window's workspaces is the console's. So a
 *  remote window keeps not asking, as before, and shows no workspaces. */
export const CONSOLE_SHAPED: readonly string[] = ["workspaces_list"];

/** The device's capabilities on the host this window drives, from the remote
 *  handshake's `ok.device.caps`; null when unknown or on the host itself. */
let remoteCaps: readonly string[] | null = null;

/** The grant a remote window learned at its last handshake (`ipcremote.ts`
 *  reads it off the `ok` frame as it passes). */
export function setRemoteGrant(caps: readonly string[] | null): void {
  remoteCaps = caps;
}

let sendCaps: unknown = null;

/** What the paired host's `ok` said `agent_send` takes (`ipcremote.ts`), judged
 *  by `chat.ts::sendRulesFor`. Null until it says, and from an older host. */
export function setHostSendCaps(caps: unknown): void {
  sendCaps = caps;
}

export function hostSendCaps(): unknown {
  return sendCaps;
}

/** May this window's caller do what `cap` allows on its engine? Always true on
 *  the host (the console holds every capability) and while a remote grant is
 *  not known yet — serve decides then. */
export function grantHas(cap: string): boolean {
  return remoteCaps === null || remoteCaps.includes(cap);
}

/** Why a remote window does not ask for `cmd`, or null when it may. */
export function notGranted(cmd: string): string | null {
  if (!remoteName) return null;
  if (CONSOLE_ROWS.includes(cmd)) return `${cmd} is done at ${remoteName} itself: no paired device may`;
  if (ADMIN_ROWS.includes(cmd) && !grantHas("admin")) return `${cmd} needs admin on ${remoteName}: this device was paired without it`;
  if (CONSOLE_SHAPED.includes(cmd)) return `${cmd} is shown at ${remoteName} itself: a paired device gets the phone's view of it`;
  return null;
}

/** The door of a window that drives ANOTHER host's serve: the engine door
 *  over `dial` (the pinned pipe, `ipcremote.ts`; never `engine_connect` — no
 *  local serve is found or started), with three routes of its own: settings to
 *  the shim's blob, the host-path client-local commands refused, and this
 *  window marked as not on its engine's host — and the rows its grant cannot
 *  reach (`notGranted`) refused here, in words, rather than on the host. The
 *  retries are reconnect.ts's,
 *  with the one rule §4.4 takes out falling out of `owned: false`: a remote
 *  window never starts a serve. */
export function remoteDoor(local: Door, hostName: string, dial: Dial, env: RetryEnv): EngineDoor {
  markRemote(hostName);
  const inner = engineDoor(local, dial, env);
  return {
    ...inner,
    invoke<T>(cmd: string, args?: InvokeArgs): Promise<T> {
      if (HOST_PATH_LOCAL.includes(cmd)) return Promise.reject(notOnHost(cmd === "open_editor" ? "Open in editor" : "Open in terminal"));
      const refused = notGranted(cmd);
      if (refused) return Promise.reject(refused);
      const own = REMOTE_SETTINGS[cmd];
      if (own) return local.invoke<T>(own, args);
      return inner.invoke<T>(cmd, args);
    },
  };
}
