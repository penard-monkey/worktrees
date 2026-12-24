// Wiring the worktrees MCP server into the user's claude — Settings → Claude,
// and the passive card on Home.
//
// Both surfaces render from ONE `McpStatus`, fetched by App and passed down, so
// the card and the panel can never disagree about what is installed. The verdict
// itself is computed in `worktrees_core::mcpsetup` and shared with the CLI's
// `worktrees mcp --status`; nothing here re-derives it, and the `state` switch
// below is the only place each case's words live.
//
// What the server is FOR, in one sentence, because both surfaces have to say it:
// it lets a Claude session create, inspect and close worktrees as tools instead
// of reinventing them with raw git. The orchestrator pattern this repo runs on
// (a session in `(main)` briefing sessions in the other places) needs the
// mutating half, which is why "full" is the default the buttons offer.
import { useEffect, useState } from "react";
import { invoke } from "./ipc";
import { copyToClipboard } from "./clipboard";
import * as Icons from "./icons";
import { useArmed } from "./useArmed";

/** Mirrors `mcpsetup::Entry`. */
export type McpEntry = {
  command: string;
  args: string[];
  mutations: boolean;
  command_ok: boolean;
  ours: boolean;
};

/** Mirrors `mcpsetup::State`, kebab-cased by serde. */
export type McpState =
  | "not-applicable"
  | "installed"
  | "read-only"
  | "stale"
  | "foreign"
  | "renamed"
  | "elsewhere"
  | "absent"
  | "cli-missing";

/** Mirrors `mcpsetup::Status`. */
export type McpStatus = {
  state: McpState;
  ai_cmd: string;
  claude_bin: string | null;
  worktrees_bin: string | null;
  user: McpEntry | null;
  /** The key `user` is under: `riverpup`, or the old `worktrees`. */
  user_key: string | null;
  /** Ours is also under the old key while `user` is under the new one. */
  also_old: boolean;
  /** Claude permission rules naming the old tools, `<where>: <rule>`. */
  old_rules: string[];
  found_in: ("user" | "local" | "project" | "profile")[];
  command: string | null;
  config_path: string;
};

/** Mirrors `mcpsetup::Outcome`. */
export type McpOutcome = { ok: boolean; output: string; status: McpStatus };

/** One line for the current state, plus how alarmed to look. The panel is the
 *  only surface that renders it now — the release-notes band says what the
 *  OFFER is (`offers.ts`), which is a different sentence on purpose: one
 *  describes a machine, the other proposes a thing to do. */
function verdict(s: McpStatus): { tone: "ok" | "warn" | "off"; line: string } {
  switch (s.state) {
    case "installed":
      return { tone: "ok", line: "Connected — Claude can create, inspect and close lanes here." };
    case "read-only":
      return {
        tone: "warn",
        line: "Connected, but read-only. Claude can look at your lanes and cannot create or close one.",
      };
    case "stale":
      return {
        tone: "warn",
        line: `Configured, but the binary it points at is gone (${s.user?.command ?? "?"}). Every Claude session fails to start it.`,
      };
    case "foreign":
      return {
        tone: "warn",
        line: `Another MCP server is already registered under the name “riverpup” (it runs ${s.user?.command ?? "?"}). Nothing here will touch it.`,
      };
    case "renamed":
      return s.also_old
        ? {
            tone: "warn",
            line: "Set up twice, as “riverpup” and under the old name “worktrees”, so every Claude session starts it twice. Re-install to keep one.",
          }
        : {
            tone: "ok",
            line: "Connected under the old name “worktrees”. It works; re-install to rename it “riverpup”.",
          };
    case "elsewhere":
      return { tone: "ok", line: `Already configured (${s.found_in.join(", ")}) — nothing to do.` };
    case "absent":
      return { tone: "off", line: "Not set up. Claude has no way to drive your lanes directly." };
    case "cli-missing":
      return {
        tone: "off",
        line: "The riverpup CLI is not installed, and the server needs it. Install the CLI under Updates first.",
      };
    case "not-applicable":
      return { tone: "off", line: `Your AI command is ${s.ai_cmd}, not claude — this does not apply.` };
  }
}

/** Settings → Claude. The permanent home: the real state, the actions, and the
 *  command spelled out for anyone who would rather run it themselves. */
export function McpSection({ status, repo, offerPending, onSilenceOffer, onChanged, onReport, mutationsDefault = true }: {
  status: McpStatus | null;
  /** "Let Claude create and close worktrees" before the user ticks it: the
   *  policy preset's suggestion (settings-reorg §5.2). */
  mutationsDefault?: boolean;
  /** The project in focus, or "" — only used to check the local/project scopes. */
  repo: string;
  /** Is this still an un-taken, un-silenced offer (`offers.ts`)? If so this
   *  panel can END it, because it is where taking the offer lands you: the
   *  band that sent you here closed on the way, and the dock rail's offers
   *  button stays lit by exactly this fact until it is set up or silenced.
   *  Same `silenceOffer` as the band's "Don't show again" — one behaviour,
   *  offered where you are standing. */
  offerPending: boolean;
  onSilenceOffer: () => void;
  onChanged: (s: McpStatus) => void;
  onReport: (msg: string) => void;
}) {
  // App's startup probe runs with NO repo — it feeds the offer registry, which
  // is a machine-level question and has no project in focus. The local and project
  // scopes can only be consulted with one, so the panel re-reads on mount with
  // the repo in hand. ON DEMAND, never on a timer: the same discipline `doctor`
  // keeps, for the same reason — nothing here belongs on the poll path.
  useEffect(() => {
    invoke<McpStatus>("mcp_status", { repo: repo || null }).then(onChanged).catch(() => {});
    // `onChanged` is App's setState, stable; re-running on it would loop.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repo]);

  const [busy, setBusy] = useState<"" | "install" | "remove">("");
  const [log, setLog] = useState("");
  const [picked, setMutations] = useState<boolean | null>(null);
  const mutations = picked ?? mutationsDefault;
  const [copied, setCopied] = useState(false);
  // Two clicks, and the arm expires (useArmed): an arm forgotten must not
  // remove the server on a stray click minutes later.
  const arm = useArmed<"remove">();

  const run = async (kind: "install" | "remove") => {
    if (busy) return;
    setBusy(kind);
    setLog("");
    try {
      const cmd = kind === "install" ? "mcp_install" : "mcp_uninstall";
      const o = await invoke<McpOutcome>(cmd, { repo: repo || null, mutations });
      setLog(o.output + (o.ok ? "\n✓ done" : "\n✗ did not take effect"));
      // The RE-READ status, never an assumption that the click worked — the same
      // rule `update_cli` follows (an installer that exits 0 without changing
      // anything is the failure that looks like success).
      onChanged(o.status);
    } catch (e) {
      setLog(`✗ ${String(e)}`);
      onReport(String(e));
    } finally {
      setBusy("");
      arm.disarm();
    }
  };

  const copy = () => {
    if (!status?.command) return;
    copyToClipboard(status.command)
      .then(() => { setCopied(true); setTimeout(() => setCopied(false), 1400); })
      .catch((e) => onReport(String(e)));
  };

  if (!status) return <section className="setting"><label>Claude MCP server</label><div className="hint">Checking…</div></section>;
  const v = verdict(status);
  const installed = status.state === "installed" || status.state === "read-only" || status.state === "stale" || status.state === "renamed";
  // `foreign` is the one state with a user-scope entry and no button: we do not
  // delete a server we did not write, and core refuses it anyway.
  const canAct = status.state === "absent" || status.state === "stale" || status.state === "read-only" || status.state === "renamed";
  const verb = status.state === "stale" ? "Repair" : status.state === "read-only" ? "Re-install" : status.state === "renamed" ? "Rename to riverpup" : "Set up";

  return (
    <section className="setting" data-testid="mcp-server">
      <label>
        Claude MCP server
        {status.state === "stale" && <span className="upd-tag">broken</span>}
        {status.state === "absent" && <span className="upd-tag">not set up</span>}
      </label>
      <div className="hint">
        Lets a Claude session manage lanes as tools — list them, read their status, create and close
        them — instead of driving git by hand. Installed once, for every project: the server works out
        which repo it is in from the session's directory.
      </div>

      <div className={"mcp-verdict mcp-" + v.tone}>
        {v.tone === "ok" ? <Icons.Check size={14} /> : <Icons.TriangleAlert size={14} />}
        <span>{v.line}</span>
      </div>

      {installed && status.user && (
        <div className="ver-rows">
          <div className="ver-row">
            scope <b>user</b>{status.user_key && <> · name <b>{status.user_key}</b></>} ·{" "}
            <span className="ver-path" title={status.user.command}>{status.user.command}</span>
          </div>
          <div className="ver-row">
            tools <b>{status.user.mutations ? "read + write" : "read-only"}</b>
            {status.user.mutations && " — create, close and remove lanes"}
          </div>
        </div>
      )}

      {canAct && (
        <>
          <label className="tier-toggle setting-check">
            <input type="checkbox" checked={mutations} onChange={(e) => setMutations(e.currentTarget.checked)} />
            Let Claude create and close lanes
          </label>
          {/* Said plainly, because the guard is thinner than it looks: the
              destructive tools ask for a `confirm: true` argument, and the model
              is the one that sets it. What actually holds is that it happens in
              a pane you are watching. */}
          <div className="hint">
            Unticked, Claude can only read. Ticked, it can also create lanes and close or remove them —
            removing one discards uncommitted work in it. Turn this off if you want to watch before you trust it.
          </div>
        </>
      )}

      <div className="ver-actions">
        {canAct && (
          <button className="ctrl sm" disabled={!!busy || !status.claude_bin} onClick={() => run("install")}>
            {busy === "install" ? "Working…" : `${verb}${status.claude_bin ? "" : " (claude not found)"}`}
          </button>
        )}
        {status.command && (
          <button className="ctrl sm" onClick={copy}>{copied ? "Copied" : "Copy command"}</button>
        )}
        {/* Ends the SUGGESTION, not the feature: the panel stays exactly as it
            is, still says what is not set up and still offers to do it. All
            this retires is the nudging — the band and the rail's offers button. */}
        {offerPending && (
          <button className="mcp-dismiss" onClick={onSilenceOffer}>Stop suggesting this</button>
        )}
        {installed && status.state !== "foreign" && (
          <button
            className={"ctrl sm danger" + (arm.armed ? " armed" : "")}
            disabled={!!busy || !status.claude_bin}
            onClick={() => arm.confirm("remove", () => void run("remove"))}
          >
            {busy === "remove" ? "Removing…" : arm.armed ? "Remove?" : "Remove"}
          </button>
        )}
      </div>

      {status.command && (
        <>
          <div className="hint">
            {status.claude_bin
              ? "The button runs exactly this — we never edit Claude's config file ourselves:"
              : "`claude` is not on this app's PATH, so run this yourself in a terminal:"}
          </div>
          <pre className="update-log mcp-cmd">{status.command}</pre>
        </>
      )}

      {status.old_rules.length > 0 && (
        <>
          {/* Read, never written: the files are Claude's and the user's. A rule
              names a tool by its server's name, so after the rename the old
              rules stop matching and Claude asks again. */}
          <div className="hint">
            These permission rules name the tools by the old name (mcp__worktrees__…). Once the server is
            renamed, change each to mcp__riverpup__…, or Claude will ask again for those tools:
          </div>
          <pre className="update-log mcp-cmd">{status.old_rules.join("\n")}</pre>
        </>
      )}

      {log && <pre className="update-log">{log}</pre>}
      <div className="hint">Servers are recorded in {status.config_path}. Restart a Claude session for a change to reach it.</div>
    </section>
  );
}
