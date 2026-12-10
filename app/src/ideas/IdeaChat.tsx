// The open idea's conversations (docs/proposals/idea-board-phases.md §7.3,
// phase S): a header with the conversation's title and a menu of the idea's
// conversations, and the main window's chat view driving the `idea_*` rows.
//
// A conversation is Claude in its own tmux session (`worktrees~idea~<conv>`)
// with the ideas folder as its working directory, never a place. Its state
// comes from the `ideas:sessions` push (by session name); the list row
// (`idea_conversations`) carries its record: title, start, the history copy
// it started from. An ended conversation reads read-only, with Resume.
import { STATE_WORDS, stateOf, type ConvState, type Expect } from "../desk";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { hasMore, shortError } from "./acterror";
import { ChatPane, type ComposerQuote } from "../ChatPane";
import { ideaChatKey } from "../chat";
import { invoke } from "../ipc";
import { revealOnHost } from "../onhost";
import { IdeaTerminalPane } from "../TerminalPane";
import { useArmed } from "../useArmed";
import { mcpWords } from "../wschats";
import { useEscape } from "../useEscape";
import type { Quote } from "./ideaquote";
import "./chat.css";

export type ConversationAsk = { conv: string; act: "resume" | "rename" | "remove"; n: number };
export type IdeaTalk = { id: string; conv: string | null; n: number; start: boolean };

/** `ideas:sessions`' payload (`worktrees_api::watch::IdeaSessions`). */
export type IdeaSessionsEv = { live: string[]; busy: string[]; waiting: string[]; idea_of: Record<string, string> };
export const NO_SESSIONS: IdeaSessionsEv = { live: [], busy: [], waiting: [], idea_of: {} };

export type Conv = {
  id: string;
  harness: string;
  session_id: string;
  title: string;
  started: string;
  started_from: string;
  session: string;
  state: ConvState;
  /** The idea whose record holds it: this idea, or one merged into it. Its
   *  rows are addressed by this id. */
  owner?: string;
};
/** The id a conversation's rows take. */
const ownerOf = (c: Conv, idea: string) => c.owner || idea;

/** The dot an idea gets in the list: amber while a conversation waits on the
 *  person, green while one works, a ring while one is merely open. */
export function ideaDots(ev: IdeaSessionsEv | null): Map<string, ConvState> {
  const out = new Map<string, ConvState>();
  if (!ev) return out;
  const rank: Record<ConvState, number> = { waiting: 3, busy: 2, running: 1, ended: 0 };
  for (const [session, idea] of Object.entries(ev.idea_of ?? {})) {
    const s = stateOf({ session, state: "ended" }, ev);
    if (rank[s] > rank[out.get(idea) ?? "ended"]) out.set(idea, s);
  }
  return out;
}

function startedWords(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString([], { year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

const errText = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

export function IdeaChat(props: {
  ideaId: string;
  /** The ideas folder (`ideas_list`'s `dir`): what a reply's paths are under,
   *  and where "started from this version" is. */
  dir: string | null;
  sessions: IdeaSessionsEv | null;
  terminalCmd: string;
  /** The engine connection's number: an attach belongs to its socket, so a
   *  new one opens the terminal again. */
  gen: number;
  /** The editor's selection, as a message would quote it; null for none. */
  quote: Quote | null;
  uiRem: number;
  /** A conversation the host asked for (a workspace row or history):
   *  selected once the list has it. `n` makes a second ask for the same one
   *  count. */
  want?: { conv: string; n: number } | null;
  onNotice(msg: string): void;
  /** Main saves the document before the conversation snapshots it. */
  beforeStart?(): Promise<boolean>;
  /** A top-bar request, attempted once even under StrictMode. */
  startAsk?: number;
  actionAsk?: ConversationAsk | null;
  actionDone?(): void;
  selected?(conv: string): void;
  listed?(conversations: Conv[]): void;
  removed?(conv: string): void;
}) {
  const { ideaId, sessions } = props;
  const at = useRef(props); at.current = props;
  const acting = useRef(false);
  const [convs, setConvs] = useState<Conv[] | null>(null);
  const [sel, setSel] = useState<string | null>(null);
  const [menu, setMenu] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [expect, setExpect] = useState<Expect>(null);
  // The terminal pane: shown or not, for whichever conversation is open, and
  // `focus` moves to put the keyboard in it.
  const [term, setTerm] = useState(false);
  const [focus, setFocus] = useState(0);
  const [share, setShare] = useState(0.5);
  const body = useRef<HTMLDivElement>(null);
  // What the person (or a send) last said of a selection: its quote is on or
  // off. Any other selection starts as it says (`Quote.auto`).
  const [chosen, setChosen] = useState<{ key: string; on: boolean } | null>(null);
  const arm = useArmed<"remove">();
  useEscape(() => setMenu(false), menu);

  const refresh = useCallback(async () => {
    try {
      const r = await invoke<{ conversations: Conv[] }>("idea_conversations", { id: ideaId });
      setConvs(r.conversations);
      at.current.listed?.(r.conversations);
      setSel((s) => (s && r.conversations.some((c) => c.id === s) ? s : r.conversations.find((c) => c.id === at.current.want?.conv)?.id ?? r.conversations[0]?.id ?? null));
    } catch (e) {
      props.onNotice(`Could not list this idea's conversations: ${errText(e)}`);
      setConvs([]);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ideaId]);
  // A conversation act's refusal, shown in this panel beside what caused it.
  // Another idea is another panel: switching clears it.
  const [err, setErr] = useState<{ what: string; text: string } | null>(null);
  useEffect(() => { setConvs(null); setSel(null); setMenu(false); setRenaming(null); setErr(null); void refresh(); }, [refresh]);
  // Why a conversation would start without its worktrees tools (no CLI on
  // the host), as a workspace chat says it; read again on a new engine.
  const [noMcp, setNoMcp] = useState<string | null>(null);
  useEffect(() => {
    invoke<{ state?: string; worktrees_bin?: string | null } | null>("mcp_status", { repo: null }).then((s) => setNoMcp(mcpWords(s, "conversation"))).catch(() => setNoMcp(null));
  }, [props.gen]);
  // Asked for one: select it when the list has it, and read the list again
  // if it does not yet (it was started a moment ago, elsewhere).
  const wantConv = props.want?.conv ?? null, wantN = props.want?.n ?? 0;
  useEffect(() => {
    if (!wantConv) return;
    if (convs?.some((c) => c.id === wantConv)) setSel(wantConv);
    else if (convs) void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wantConv, wantN, convs === null]);
  // A conversation that started or ended elsewhere (a terminal, a quit):
  // re-read the list when the live set moves.
  const liveKey = (sessions?.live ?? []).join(",");
  useEffect(() => { void refresh(); }, [liveKey, refresh]);

  // A push that agrees with what this window did ends the expectation.
  useEffect(() => {
    if (!expect || !sessions) return;
    const c = convs?.find((x) => x.id === expect.conv);
    if (!c || sessions.live.includes(c.session) === expect.live) setExpect(null);
  }, [sessions, expect, convs]);
  const cur = useMemo(() => convs?.find((c) => c.id === sel) ?? null, [convs, sel]);
  const state = cur ? stateOf(cur, sessions, expect) : "ended";

  const act = async (what: string, run: () => Promise<unknown>) => {
    if (acting.current) return;
    acting.current = true; setBusy(true);
    // The same act succeeding clears its refusal; another act's stays.
    try { await run(); setErr((x) => (x?.what === what ? null : x)); } catch (e) { setErr({ what, text: errText(e) }); }
    finally { acting.current = false; setBusy(false); void refresh(); }
  };
  const start = () => act("start a conversation", async () => {
    setMenu(false);
    if (at.current.beforeStart && !(await at.current.beforeStart())) throw new Error("Save or reload the open idea first.");
    const r = await invoke<{ conversation: Conv }>("idea_conversation_start", { id: ideaId });
    setExpect({ conv: r.conversation.id, live: true });
    setSel(r.conversation.id);
    at.current.selected?.(r.conversation.id);
  });
  const resume = () => cur && act("resume it", async () => {
    await invoke("idea_conversation_resume", { id: ownerOf(cur, ideaId), conv: cur.id });
    setExpect({ conv: cur.id, live: true });
  });
  const close = () => cur && act("close it", async () => {
    await invoke("idea_conversation_close", { id: ownerOf(cur, ideaId), conv: cur.id });
    setExpect({ conv: cur.id, live: false });
  });
  const remove = () => cur && arm.confirm("remove", () => void act("remove it", async () => {
    await invoke("idea_conversation_remove", { id: ownerOf(cur, ideaId), conv: cur.id });
    at.current.removed?.(cur.id);
    setSel(null);
  }));
  const rename = (title: string) => {
    setRenaming(null);
    if (!cur || !title.trim() || title.trim() === cur.title) return;
    void act("rename it", () => invoke("idea_conversation_rename", { id: ownerOf(cur, ideaId), conv: cur.id, title: title.trim() }));
  };
  const terminal = () => { setTerm(true); setFocus((n) => n + 1); };
  const terminalApp = () => {
    if (!cur) return;
    invoke("open_terminal", { cmd: props.terminalCmd, session: cur.session }).catch((e) => props.onNotice(`Could not open it in a terminal: ${errText(e)}`));
  };
  const setShareTo = (y: number) => {
    const r = body.current?.getBoundingClientRect();
    if (r && r.height > 0) setShare(Math.min(0.85, Math.max(0.15, (r.bottom - y) / r.height)));
  };
  const q = props.quote;
  const quote: ComposerQuote | null = q && {
    label: q.lines,
    text: q.text,
    on: chosen?.key === q.key ? chosen.on : q.auto,
    setOn: (on) => setChosen({ key: q.key, on }),
    // Once is enough: the next message would carry it again unasked.
    sent: () => setChosen({ key: q.key, on: false }),
  };
  const startedFrom = () => {
    if (!cur || !props.dir) return;
    revealOnHost(`${props.dir}/${cur.started_from}`).catch((e) => props.onNotice(`Could not show it: ${errText(e)}`));
  };

  const acted = useRef(0);
  useEffect(() => {
    const a = props.actionAsk;
    if (!a || acted.current === a.n || cur?.id !== a.conv) return;
    acted.current = a.n;
    at.current.actionDone?.();
    if (a.act === "resume") { setMenu(false); void resume(); }
    else if (a.act === "rename") { setMenu(false); setRenaming(cur.title); }
    else { arm.disarm(); setMenu(true); }
    // Rail controls use the very same actions as this panel's buttons.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.actionAsk?.n, cur?.id]);
  const asked = useRef(0);
  useEffect(() => {
    const n = props.startAsk ?? 0;
    if (!n || asked.current === n) return;
    asked.current = n; void start();
    // A top-bar request, not a list refresh, starts one conversation.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.startAsk]);
  useEffect(() => {
    // An old panel may still be painting while an external history request
    // selects another conversation. It must not overwrite that newer request.
    if (cur && !busy && !acting.current && (!at.current.want?.conv || at.current.want.conv === cur.id)) at.current.selected?.(cur.id);
  }, [cur?.id, busy, props.want?.conv]);

  if (convs === null) return <aside className="ix-side ix-chat" data-testid="idea-chat"><p className="ix-quiet">Loading conversations…</p></aside>;

  return (
    <aside className="ix-side ix-chat" data-testid="idea-chat" data-conv={cur?.id} aria-label="Conversations">
      <header className="ix-chat-head">
        {renaming !== null && cur ? (
          <input className="ix-rename" data-testid="idea-conv-rename-input" autoFocus value={renaming}
            onChange={(e) => setRenaming(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter") rename(renaming); if (e.key === "Escape") setRenaming(null); }}
            onBlur={() => setRenaming(null)} />
        ) : (
          <button className="ix-chat-title" data-testid="idea-conv-menu" aria-expanded={menu} aria-haspopup="menu" onClick={() => setMenu((m) => !m)}>
            {/* The row is an inner span: WebKit shrink-wraps a <button> that is
                itself the flex container (AGENTS.md). */}
            <span className="ix-chat-title-in">
              {cur ? <><span className={`ix-dot ix-dot-${state}`} aria-hidden="true" /><span className="ix-chat-name">{cur.title}</span><span className="ix-quiet ix-nowrap">· {STATE_WORDS[state]}</span></> : <span className="ix-chat-name">Conversations</span>}
              <span aria-hidden="true">▾</span>
            </span>
          </button>
        )}
        <div className="ix-tools">
          {cur && state !== "ended" && <button className={`ix-btn${term ? " on" : ""}`} data-testid="idea-conv-terminal" aria-pressed={term}
            onClick={() => (term ? setTerm(false) : terminal())} title="Show this conversation's terminal under the chat">Terminal</button>}
          {cur && state !== "ended" && <button className="ix-btn" data-testid="idea-conv-close" disabled={busy} onClick={() => void close()}>Close</button>}
          {cur && state === "ended" && <button className="ix-btn" data-testid="idea-conv-resume" disabled={busy} onClick={() => void resume()}>Resume</button>}
        </div>
      </header>
      {/* Under the header that holds New conversation, Resume and Close; with
          no conversation yet it is under that button instead (below). */}
      {err && convs.length > 0 && <ActError err={err} dismiss={() => setErr(null)} />}
      {noMcp && <div className="ix-notice" role="status" data-testid="idea-conv-no-mcp">{noMcp}</div>}
      {menu && (
        <div className="ix-chat-menu" role="menu" data-testid="idea-conv-list">
          <button role="menuitem" className="ix-btn ix-btn-primary" data-testid="idea-conv-new" disabled={busy} onClick={() => void start()}>New conversation</button>
          {convs.map((c) => {
            const s = stateOf(c, sessions, expect);
            return (
              <button key={c.id} role="menuitem" className={`ix-chat-row${c.id === sel ? " on" : ""}`} data-conv={c.id} data-state={s}
                onClick={() => { setSel(c.id); at.current.selected?.(c.id); setMenu(false); arm.disarm(); }}>
                <span className="ix-chat-row-in">
                  <span className={`ix-dot ix-dot-${s}`} aria-hidden="true" />
                  <span className="ix-row-title">{c.title}</span>
                  <span className="ix-quiet ix-nowrap">{STATE_WORDS[s]} · {startedWords(c.started)}</span>
                </span>
              </button>
            );
          })}
          {cur && (
            <div className="ix-chat-menu-foot">
              <button className="ix-btn ix-btn-quiet" data-testid="idea-conv-rename" onClick={() => { setMenu(false); setRenaming(cur.title); }}>Rename</button>
              {props.dir && <button className="ix-btn ix-btn-quiet" data-testid="idea-conv-started" onClick={startedFrom} title={cur.started_from}>Started from this version</button>}
              <button className={`ix-btn ix-btn-quiet${arm.armed === "remove" ? " ix-btn-armed" : ""}`} data-testid="idea-conv-remove" disabled={busy} onClick={remove}
                title="Forgets this conversation here. Claude's own transcript is left as it is.">
                {arm.armed === "remove" ? "Remove this conversation?" : "Remove"}
              </button>
            </div>
          )}
        </div>
      )}
      {cur ? (
        <div className="ix-chat-body ix-chat-split" ref={body}>
          <div className="ix-chat-view">
          <ChatPane key={cur.id} repo="" slug="" path={ideaChatKey({ id: ownerOf(cur, ideaId), conv: cur.id })} root={props.dir ?? undefined}
            idea={{ id: ownerOf(cur, ideaId), conv: cur.id }} provider="claude" session={cur.session}
            activity={state === "busy" ? "busy" : state === "waiting" ? "waiting" : ""}
            doneAt={0} paneDraft={null} uiRem={props.uiRem}
            quote={quote} onTerminal={terminal} onOpenPath={() => {}} reloadToken={0} onError={props.onNotice}
            readOnly={state === "ended" ? (
              <div className="ix-chat-ended" data-testid="idea-conv-ended">
                <span>This conversation has ended. Started {startedWords(cur.started)}.</span>
                <button className="ix-btn ix-btn-primary" disabled={busy} onClick={() => void resume()}>Resume</button>
              </div>
            ) : undefined} />
          </div>
          {term && state !== "ended" && (
            <div className="ix-term" data-testid="idea-term" style={{ height: `${share * 100}%` }}>
              <div className="ix-term-bar" role="separator" aria-orientation="horizontal" aria-label="Terminal height" tabIndex={0}
                aria-valuenow={Math.round(share * 100)} aria-valuemin={15} aria-valuemax={85} data-testid="idea-term-bar"
                onPointerDown={(e) => { e.preventDefault(); e.currentTarget.setPointerCapture(e.pointerId); }}
                onPointerMove={(e) => { if (e.currentTarget.hasPointerCapture(e.pointerId)) setShareTo(e.clientY); }}
                onKeyDown={(e) => {
                  const by = e.key === "ArrowUp" ? 0.05 : e.key === "ArrowDown" ? -0.05 : 0;
                  if (!by) return;
                  e.preventDefault();
                  setShare((s) => Math.min(0.85, Math.max(0.15, s + by)));
                }} />
              <div className="ix-term-head">
                <span>Terminal</span>
                {props.terminalCmd.trim() && <button className="ix-btn ix-btn-quiet ix-btn-small" data-testid="idea-conv-terminal-app" onClick={terminalApp}
                  title="Attach to this conversation in your terminal app">Open in terminal app</button>}
                <button className="ix-btn ix-btn-quiet ix-btn-small" data-testid="idea-term-hide" onClick={() => setTerm(false)}>Hide</button>
              </div>
              <IdeaTerminalPane key={`${cur.session}:${props.gen}`} session={cur.session} idea={{ id: ownerOf(cur, ideaId), conv: cur.id }} focusToken={focus} />
            </div>
          )}
        </div>
      ) : (
        <div className="ix-none">
          <p className="ix-none-title">No conversation yet</p>
          <p className="ix-quiet">Talk this idea through with Claude. The idea stays as it is unless you ask for a change.</p>
          <button className="ix-btn ix-btn-primary" data-testid="idea-conv-first" disabled={busy} onClick={() => void start()}>New conversation</button>
          {err && <ActError err={err} dismiss={() => setErr(null)} />}
        </div>
      )}
    </aside>
  );
}

/** A conversation act's refusal: the short line, the engine's whole text
 *  behind Details (wrapped: a session name never runs past the panel), and
 *  Dismiss. Module scope (AGENTS.md: components inside one remount). */
function ActError(props: { err: { what: string; text: string }; dismiss(): void }) {
  const short = shortError(props.err.what, props.err.text);
  return (
    <div className="ix-acterr" role="alert" data-testid="idea-conv-error">
      <div className="ix-acterr-row">
        <span className="ix-acterr-short" data-testid="idea-conv-error-short">{short}</span>
        <button className="ix-btn ix-btn-quiet ix-btn-small" data-testid="idea-conv-error-dismiss" onClick={props.dismiss}>Dismiss</button>
      </div>
      {hasMore(short, props.err.text) && (
        <details className="ix-acterr-more" data-testid="idea-conv-error-details">
          <summary>Details</summary>
          <p className="ix-acterr-full" data-testid="idea-conv-error-full">{props.err.text}</p>
        </details>
      )}
    </div>
  );
}
