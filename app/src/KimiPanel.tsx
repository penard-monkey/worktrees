// Settings → Kimi: which kimi a pane will get, whether its lanes get the
// Worktrees tools, the models kimi's config declares (and the one to preselect)
// — and, under Settings → Agent policy since the regroup (settings-reorg §3.2),
// the repos whose kimi lanes start trusted.
//
// Nothing here writes kimi's own files. The MCP choice is worktrees' own
// `kimi_mcp` setting: each kimi launch then writes (or removes) the server in
// the place's `.kimi-code/mcp.json` (core `kimiplace`). The allowance is
// `[trust] kimi` in ~/.config/riverpup/config.toml — the user's act, from here
// or `worktrees trust kimi`.

import { useCallback, useEffect, useState } from "react";
import { invoke } from "./ipc";
import type { Settings } from "./settings";
import { ModelPicker, modelArg, type ModelOption } from "./ModelPicker";
import { useArmed } from "./useArmed";

export type KimiMcpMode = "off" | "read-only" | "mutations";

export type KimiMcpStatus = {
  state: "mutations" | "read-only" | "off" | "cli-missing" | "kimi-missing";
  mode: KimiMcpMode;
  kimi_bin: string | null;
  worktrees_bin: string | null;
  file: string;
  /** `env` while $RIVERPUP_KIMI_MCP (or $WORKTREES_KIMI_MCP) decides: Settings cannot change it then. */
  source: "env" | "config";
  config_path: string;
};

export type KimiLaunchTrust = { env: [string, string] | null; source: "allowance" | "shadowed" | "ask"; allowed: boolean; shadowed: boolean };

export type KimiStatus = {
  kimi_bin: string | null;
  /** Why the model list is empty, when it is (core `kimimodels::catalog`). */
  models_reason: string | null;
  mcp: KimiMcpStatus;
  allowed: string[];
  repo_root: string | null;
  repo_allowed: boolean;
  launch: KimiLaunchTrust | null;
};

const MCP_VERDICT: Record<KimiMcpStatus["state"], string> = {
  mutations: "Connected — kimi workers can report, wait for and message other lanes, and create or close lanes.",
  "read-only": "Connected with read-only tools.",
  off: "Not connected to kimi.",
  "cli-missing": "Install the riverpup CLI first (Settings → Updates).",
  "kimi-missing": "kimi is not installed.",
};

/** What decided the trust of a kimi lane in the repo in focus, in words. */
export function kimiTrustText(t: KimiLaunchTrust): string {
  switch (t.source) {
    case "allowance": return "Allowed below: kimi workers here start trusted, for that launch only.";
    case "shadowed": return "kimi asks here even though the repo is allowed: an MCP server named riverpup or worktrees that is not Riverpup's own would answer a trusted worker (the repo's .mcp.json, or a .kimi-code/mcp.json it ships).";
    default: return "kimi asks, once per lane: \"Trust this folder?\". The lane's dot shows it as waiting until you answer it in the terminal.";
  }
}

export function KimiMcpSection({ onReport, onStatus, offerPending = false, onSilenceOffer, mutationsDefault = true, "data-focus": focusId }: {
  onReport: (text: string) => void;
  /** "Allow create and close tools" before the user ticks it. */
  mutationsDefault?: boolean;
  "data-focus"?: string;
  /** Every status read or handed back — App keeps the `kimi-mcp` offer in step. */
  onStatus?: (s: KimiMcpStatus) => void;
  offerPending?: boolean;
  onSilenceOffer?: () => void;
}) {
  const [status, setStatusRaw] = useState<KimiMcpStatus | null>(null);
  const setStatus = (s: KimiMcpStatus) => { setStatusRaw(s); onStatus?.(s); };
  const [busy, setBusy] = useState(false);
  // The box's starting value is the policy preset's suggestion
  // (settings-reorg §5.2: unticked under Cautious); the user's tick wins.
  const [picked, setMutations] = useState<boolean | null>(null);
  const mutations = picked ?? mutationsDefault;
  // Disconnect is two clicks (settings-reorg §6 item 3): every kimi lane loses
  // its tools at its next launch.
  const arm = useArmed<"off">();
  // eslint-disable-next-line react-hooks/exhaustive-deps -- one read per mount
  useEffect(() => { invoke<KimiMcpStatus>("kimi_mcp_status").then(setStatus).catch((e) => onReport(String(e))); }, []);
  const set = async (mode: KimiMcpMode) => {
    setBusy(true);
    try { setStatus(await invoke<KimiMcpStatus>("kimi_mcp_set", { mode })); }
    catch (e) { onReport(`kimi MCP: ${String(e)}`); }
    finally { setBusy(false); }
  };
  const on = status && (status.mode === "mutations" || status.mode === "read-only");
  const fromEnv = status?.source === "env";
  return <section className="setting" data-focus={focusId} data-testid="kimi-mcp">
    <label>Riverpup tools</label>
    <div className="hint">Connect the Riverpup tools to kimi workers, the same server Claude, Codex and pi use.</div>
    <div className="hint" data-testid="kimi-mcp-state">{status ? MCP_VERDICT[status.state] : "Checking…"}</div>
    {fromEnv && <div className="hint warn" data-testid="kimi-mcp-env">RIVERPUP_KIMI_MCP (or the older WORKTREES_KIMI_MCP) is set in the environment the app was started from, and it decides this — the buttons below cannot change it until it is unset.</div>}
    {status && status.state !== "kimi-missing" && <>
      {!on && <label className="tier-toggle setting-check"><input type="checkbox" checked={mutations}
        onChange={(e) => setMutations(e.currentTarget.checked)} />Allow create and close tools</label>}
      <div className="ver-actions">
        {!on && <button className="ctrl sm" data-testid="kimi-mcp-install" disabled={busy || fromEnv || !status.worktrees_bin}
          onClick={() => set(mutations ? "mutations" : "read-only")}>{busy ? "Working…" : "Set up kimi"}</button>}
        {on && <button className="ctrl sm" disabled={busy || fromEnv} data-testid="kimi-mcp-toggle"
          onClick={() => set(status.mode === "mutations" ? "read-only" : "mutations")}>
          {status.mode === "mutations" ? "Make read-only" : "Allow create and close"}</button>}
        {on && <button className={"ctrl sm danger" + (arm.armed ? " armed" : "")} disabled={busy || fromEnv} data-testid="kimi-mcp-remove"
          onClick={() => arm.confirm("off", () => void set("off"))}>{arm.armed ? "Disconnect — sure?" : "Disconnect"}</button>}
        {offerPending && onSilenceOffer && <button className="mcp-dismiss" onClick={onSilenceOffer}>Stop suggesting this</button>}
      </div>
      {arm.armed && <div className="hint">Every kimi worker loses the Riverpup tools at its next launch.</div>}
      <div className="hint">kimi has no setting Riverpup can add a server to without editing kimi's own files, so each kimi launch writes it into the lane itself, as <code>{status.file}</code> — kept out of git, and never written over a <code>.kimi-code/mcp.json</code> the repo has. A running kimi picks a change up at its next launch, or <code>/new</code>.</div>
      <div className="hint">Saved as <code>kimi_mcp</code> in {status.config_path}. Also: <code>riverpup mcp --install --ai kimi [--read-only]</code>.</div>
    </>}
  </section>;
}

/** `kimi_status` for `repo` and the allowance write; `kimi_version` on its
 *  own (it starts a kimi process, which nothing on a dialog's path may wait
 *  for — "" while asking, null when it could not be read). */
export function useKimiStatus(repo: string | null, onReport: (msg: string) => void) {
  const [status, setStatus] = useState<KimiStatus | null>(null);
  const reload = useCallback(() => {
    invoke<KimiStatus>("kimi_status", { repo }).then(setStatus).catch((e) => onReport(`kimi: ${String(e)}`));
  }, [repo, onReport]);
  useEffect(() => { reload(); }, [reload]);
  const allow = async (root: string, on: boolean) => {
    try {
      await invoke("set_kimi_allowed", { repo: root, allow: on });
      reload();
    } catch (e) { onReport(`kimi allowance: ${String(e)}`); }
  };
  return { status, reload, allow };
}

/** Settings → Kimi → kimi: which kimi a pane gets. */
export function KimiInstallSection({ status }: { status: KimiStatus | null }) {
  const [version, setVersion] = useState<string | null>("");
  useEffect(() => {
    invoke<string>("kimi_version").then(setVersion).catch(() => setVersion(null));
  }, []);
  return (
    <section className="setting" data-testid="kimi-install">
      <label>kimi</label>
      {!status ? <div className="hint">reading…</div> : status.kimi_bin ? <div className="ver-rows">
        <div className="ver-row" data-testid="kimi-version">kimi <b>{version === "" ? "…" : version ?? "version unknown"}</b> · <code>{status.kimi_bin}</code></div>
      </div> : <div className="hint">Kimi Code is not installed. Install it from kimi.com/code, then sign in with <code>kimi login</code>.</div>}
      <div className="hint">kimi takes no prompt when it starts, so a brief's opener is typed into kimi once its prompt is empty — never over a question or into text you are typing — and given up on after ten minutes. <code>riverpup doctor --kimi</code> says how the last one went.</div>
    </section>
  );
}

/** Settings → Kimi → Models: what kimi's config declares, and the default. */
export function KimiModelsSection({ settings, status, onChange, onReport }: {
  settings: Settings;
  status: KimiStatus | null;
  onChange: (patch: Partial<Settings>) => void;
  onReport: (msg: string) => void;
}) {
  const [models, setModels] = useState<ModelOption[] | null>(null);
  useEffect(() => {
    invoke<ModelOption[]>("agent_models", { harness: "kimi" }).then(setModels).catch((e) => { setModels([]); onReport(`kimi models: ${String(e)}`); });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one read per mount
  }, []);
  return (
    <section className="setting" data-testid="kimi-models">
      <label>Models</label>
      {models === null ? <div className="hint">reading kimi's models…</div>
        : models.length === 0 ? <div className="hint" data-testid="kimi-models-empty">{
          status?.models_reason === "no config.toml" ? "kimi has no config.toml yet — run kimi once (and kimi login) to create it."
            : status?.models_reason === "config.toml unreadable" ? "kimi's config.toml could not be read. kimi itself will say why when it starts."
            : "kimi's config.toml declares no models."}</div>
        : <div className="ver-rows">{models.map((o) => (
          <div className="ver-row" key={modelArg(o)}>
            <code>{modelArg(o)}</code>{o.model.label && <> — {o.model.label}</>}{o.meta.context && <> · {o.meta.context}</>}
          </div>
        ))}</div>}
      <label className="sub">Default model</label>
      <ModelPicker harness="kimi" value={settings.default_models.kimi ?? ""} options={models} testid="kimi-default-model"
        onChange={(m) => onChange({ default_models: { ...settings.default_models, kimi: m || undefined } })} />
      <div className="hint">Preselected when you start kimi, in this window. Left on the CLI's default, kimi uses its own <code>default_model</code>. Only the model list is read from kimi's config, never the rest of it.</div>
    </section>
  );
}

/** Settings → Agent policy → Kimi: the repos whose kimi lanes start trusted.
 *  A Revoke is two clicks (settings-reorg §6 item 3). */
export function KimiTrustSection({ status, allow }: {
  status: KimiStatus | null;
  allow: (root: string, on: boolean) => void;
}) {
  const arm = useArmed<string>();
  return (
    <section className="setting" data-testid="kimi-trust">
      <label>Kimi</label>
      <label className="sub">Folder trust</label>
      <div className="hint">kimi asks to trust every folder it has not seen, and every lane is a new folder. Answering "Trust and continue" lets the repo's <code>.mcp.json</code> start its servers inside kimi.</div>
      {status?.launch && <div className="hint" data-testid="kimi-trust-source"><b>This repo:</b> {kimiTrustText(status.launch)}</div>}
      <label className="sub">Allowed repos</label>
      {status?.allowed.length ? <div className="ver-rows">{status.allowed.map((r) => (
        <div className="ver-row" key={r}><code>{r}</code>
          <button className={"ctrl sm danger" + (arm.armed === r ? " armed" : "")} data-testid="kimi-revoke"
            onClick={() => arm.confirm(r, () => allow(r, false))}>{arm.armed === r ? "Revoke — sure?" : "Revoke"}</button></div>
      ))}</div> : <div className="hint">None. kimi workers in an allowed repo start trusted, with no prompt — code from that repo's MCP servers runs inside kimi.</div>}
      {arm.armed && <div className="hint">A kimi worker in that repo asks "Trust this folder?" again from its next start.</div>}
      {status?.repo_root && !status.repo_allowed && (
        <div className="ver-actions">
          <button className="ctrl sm" data-testid="kimi-allow-repo" onClick={() => allow(status.repo_root!, true)}>
            Allow {status.repo_root.split("/").pop()}
          </button>
        </div>
      )}
      <div className="hint">Kept in ~/.config/riverpup/config.toml as [trust] kimi. It trusts each launch only and is never written into kimi's own trust records, so it does not reach a kimi you run by hand. Also: <code>riverpup trust kimi [--revoke]</code>.</div>
    </section>
  );
}
