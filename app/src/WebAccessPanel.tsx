// Settings → Remote → Web access (docs/proposals/web-edition.md): this
// computer's app in a browser, over the tailnet. Every act is a console row
// (`web_status`, `web_enable`, `web_disable`, `web_enroll`,
// `web_enroll_decide`, `web_enroll_cancel`, `web_passkey_remove`,
// `web_sign_out_all`) — the same ones `worktrees serve web …` drives, so both
// read and write the one `serve-web.json`. The state shown is `web_status`
// as serve last answered it.
//
// Turning it on needs one tailnet login to let in. The choice is the
// tailnet's own logins that own a device that could open the page: with one,
// it is preselected and one click confirms it; with several, the owner picks.
// The login is only a filter: every browser still needs a passkey.
import { useCallback, useEffect, useState } from "react";
import { invoke, notGranted } from "./ipc";
import { copyToClipboard } from "./clipboard";
import { ConfirmDialog } from "./remoteui";
import { GrantNote } from "./GrantNote";
import { Qr, clock } from "./PairWindow";
import { enrollView, otherPort, parsePort, portTaken, statusEvery } from "./webenroll";
import { api, isWebEdition } from "./webdoor";
import "./RemoteAccess.css";

export type WebStatus = {
  on: boolean;
  serving: boolean;
  url: string | null;
  port: number | null;
  https_port: number;
  login: string | null;
  file_error: string | null;
  error: string | null;
  web_root: boolean;
  tailscale: {
    installed: boolean;
    running: boolean;
    backend?: string;
    name?: string;
    https?: boolean;
    tagged?: boolean;
    logins?: string[];
    error?: string;
  };
  passkeys: { id: string; name: string; created_at: number; last_used: number | null; approved: string[] }[];
  passkeys_error: string | null;
  enrollment: { id: string; stage: string; code: string; name: string | null } | null;
  sessions: { id: string; passkey: string; ends_in: number; stepped_up: boolean }[];
};

type Enroll = { id: string; link: string; qr: { size: number; modules: string }; expires_in: number };

/** The headline and its dot. */
export function webHeadline(st: WebStatus): { dot: "off" | "on" | "warn" | "err"; text: string } {
  if (st.file_error) return { dot: "err", text: `Off: its settings file cannot be read (${st.file_error}).` };
  if (!st.on) return { dot: "off", text: "Off. No browser can reach this computer's app." };
  if (st.serving) return { dot: "on", text: `On, at ${st.url ?? "?"}, for ${st.login ?? "?"}.` };
  return { dot: "warn", text: `On, but not serving: ${st.error ?? "starting"}.` };
}

/** What Tailscale says, in words. */
export function tailscaleWords(st: WebStatus): string {
  const t = st.tailscale;
  if (!t.installed) return "Tailscale is not installed on this computer. Web access is served through Tailscale Serve.";
  if (!t.running) return `Tailscale is not connected (${t.error ?? t.backend ?? "unknown"}). Log in to Tailscale first.`;
  if (!t.https) return `Tailscale is connected as ${t.name ?? "?"}, but the tailnet has no HTTPS certificates: turn on MagicDNS and HTTPS in its DNS settings.`;
  return `Tailscale is connected as ${t.name ?? "?"}${st.serving ? "; Tailscale Serve is mapped to this app" : ""}.`;
}

/** The login the turn-on asks to confirm: preselected only when there is one. */
export function loginChoice(logins: readonly string[], current: string | null): { preselect: string | null; pick: boolean } {
  if (current && logins.includes(current)) return { preselect: current, pick: logins.length > 1 };
  if (logins.length === 1) return { preselect: logins[0], pick: false };
  return { preselect: null, pick: logins.length > 1 };
}

export function WebAccessSection({ onReport }: { onReport: (msg: string) => void }) {
  const [st, setSt] = useState<WebStatus | null>(null);
  const [readErr, setReadErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [choosing, setChoosing] = useState(false);
  const [login, setLogin] = useState<string | null>(null);
  const [portText, setPortText] = useState("8443");
  // The ports refused since the form opened, so none is offered again.
  const [refused, setRefused] = useState<number[]>([]);
  const [confirmOff, setConfirmOff] = useState(false);
  const [removing, setRemoving] = useState<string | null>(null);
  const [enroll, setEnroll] = useState<Enroll | null>(null);
  const [left, setLeft] = useState(0);
  const [copied, setCopied] = useState("");

  const read = useCallback(async () => {
    try {
      setSt(await invoke<WebStatus>("web_status"));
      setReadErr(null);
    } catch (e) {
      setReadErr(String(e));
    }
  }, []);
  useEffect(() => {
    if (notGranted("web_status")) return;
    void read();
    const back = () => void read();
    window.addEventListener("focus", back);
    return () => window.removeEventListener("focus", back);
  }, [read]);
  const every = statusEvery(enroll !== null && (left > 0 || !!st?.enrollment), st);
  useEffect(() => {
    if (notGranted("web_status")) return;
    const t = window.setInterval(() => void read(), every);
    return () => window.clearInterval(t);
  }, [read, every]);
  useEffect(() => {
    if (!enroll) return;
    const until = Date.now() + enroll.expires_in * 1000;
    const tick = () => setLeft(Math.max(0, Math.round((until - Date.now()) / 1000)));
    tick();
    const t = window.setInterval(tick, 1000);
    return () => window.clearInterval(t);
  }, [enroll]);

  if (notGranted("web_status")) return <GrantNote cmd="web_status" label="Web access" refused />;
  if (!st) {
    return (
      <section className="setting ra" data-testid="web-access">
        <label>Web access</label>
        <div className="ra-note">{readErr ? `Web access could not be read: ${readErr}` : "Reading web access…"}</div>
      </section>
    );
  }

  const act = async (cmd: string, args?: Record<string, unknown>, after?: () => void) => {
    setBusy(true);
    setErr(null);
    try {
      const r = await invoke<WebStatus>(cmd, args);
      if (r && typeof r === "object" && "tailscale" in r) setSt(r);
      after?.();
    } catch (e) {
      setErr(String(e));
      const p = portTaken(String(e));
      if (p !== null) setRefused((r) => [...r, p]);
    } finally {
      setBusy(false);
      void read();
    }
  };
  const logins = st.tailscale.logins ?? [];
  const choice = loginChoice(logins, st.login);
  const startChoosing = () => {
    setErr(null);
    setLogin(choice.preselect);
    setPortText(String(st.https_port));
    setRefused([]);
    setChoosing(true);
  };
  const copy = (what: string, text: string) =>
    copyToClipboard(text).then(() => { setCopied(what); window.setTimeout(() => setCopied(""), 2000); }, (e) => onReport(String(e)));
  const startEnroll = async () => {
    setErr(null);
    try {
      setEnroll(await invoke<Enroll>("web_enroll"));
      void read();
    } catch (e) {
      setErr(String(e));
    }
  };
  const port = parsePort(portText);
  const taken = portTaken(err);
  const other = otherPort(refused);
  const h = webHeadline(st);
  const gone = st.passkeys.find((p) => p.id === removing) ?? null;
  const en = enroll && st.enrollment?.id === enroll.id ? st.enrollment : null;
  const view = enrollView(enroll?.id ?? null, st.enrollment);
  const canTurnOn = st.tailscale.running && st.tailscale.https === true && logins.length > 0;

  return (
    <>
      <section className="setting ra" data-testid="web-access">
        <label>Web access</label>
        <div className="ra-status" role="status" data-state={st.on ? (st.serving ? "serving" : "error") : "off"}>
          <span className={`ra-dot ${h.dot}`} aria-hidden />
          <span>{h.text}</span>
        </div>
        <div className="ra-line" data-testid="web-tailscale">{tailscaleWords(st)}</div>
        {st.tailscale.running && logins.length === 0 && (
          <div className="ra-line">No login on this tailnet owns a device that could open the page.</div>
        )}
        {st.on && !st.web_root && (
          <div className="ra-ask"><span className="ra-dot warn" aria-hidden /><div>This engine has no app to serve: start serve with <code>--web-root</code> (the app does it for you).</div></div>
        )}
        {st.serving && st.url && (
          <div className="ra-kv">
            <span>Address</span>
            <code data-testid="web-url">{st.url}</code>
            <button className="ctrl sm" onClick={() => copy("url", st.url!)}>{copied === "url" ? "Copied" : "Copy"}</button>
          </div>
        )}
        {err && <div className="ra-err" role="alert">{err}</div>}
        {!choosing && (
          <div className="ver-actions">
            {!st.on && <button className="ctrl sm" disabled={!canTurnOn} onClick={startChoosing}>Turn on…</button>}
            {st.on && logins.length > 0 && <button className="ctrl sm" onClick={startChoosing}>{logins.length > 1 ? "Change the login or port…" : "Change the port…"}</button>}
            {(st.on || st.file_error) && <button className="ctrl sm ra-danger" onClick={() => { setErr(null); setConfirmOff(true); }}>Turn off</button>}
          </div>
        )}
        {choosing && (
          <div className="ra-picker" data-testid="web-login-picker">
            <div className="ra-field-l">Let in</div>
            {choice.pick ? (
              logins.map((l) => (
                <label key={l} className="ra-cand">
                  <input type="radio" name="web-login" checked={login === l} onChange={() => setLogin(l)} />
                  <span className="ra-cand-txt"><span className="ra-cand-addr">{l}</span></span>
                </label>
              ))
            ) : (
              <div className="ra-line" data-testid="web-login-one">{choice.preselect}, the one login on this tailnet with a device.</div>
            )}
            <label className="ra-field-l" htmlFor="web-port">HTTPS port</label>
            <input id="web-port" className="ra-input" data-testid="web-port" inputMode="numeric" maxLength={5} style={{ width: "6em" }}
              value={portText} aria-invalid={port === null} onChange={(e) => setPortText(e.currentTarget.value)} />
            {taken !== null ? (
              <>
                <div className="ra-note">Something else on this computer uses port {taken}. It was left as it is. Pick another port here.</div>
                {port !== other && <div className="ver-actions"><button className="ctrl sm" onClick={() => { setErr(null); setPortText(String(other)); }}>Use {other}</button></div>}
              </>
            ) : (
              <div className="ra-note">{port === null ? "A port is a number from 1 to 65535." : "Part of the address. Leave 443 free if you want Remote MCP, below: Claude’s apps need it there."}</div>
            )}
            <div className="ra-note">
              Only devices of this login reach the page, through Tailscale Serve, and each browser still signs in with a passkey you add here.
            </div>
            <div className="ver-actions">
              <button className="enter-btn sm" disabled={busy || !login || port === null}
                onClick={() => login && port !== null && act("web_enable", { login, https_port: port }, () => setChoosing(false))}>{busy ? (st.on ? "Changing…" : "Turning on…") : st.on ? "Save" : "Turn on"}</button>
              <button className="ctrl sm" disabled={busy} onClick={() => setChoosing(false)}>Cancel</button>
            </div>
          </div>
        )}
      </section>

      {st.serving && (
        <section className="setting ra" data-testid="web-passkeys">
          <label>Passkeys</label>
          {st.passkeys_error && <div className="ra-err">The passkeys file cannot be read: {st.passkeys_error}</div>}
          {st.passkeys.length === 0 && !st.passkeys_error && <div className="ra-note">None yet. A browser cannot sign in until you add one.</div>}
          {st.passkeys.map((p) => (
            <div key={p.id} className="ra-kv" data-passkey={p.id}>
              <span style={{ overflowWrap: "anywhere" }}>{p.name}</span>
              <span className="ra-note">{p.last_used ? `last used ${new Date(p.last_used * 1000).toLocaleDateString()}` : "never used"}</span>
              <button className="ctrl sm ra-danger" disabled={busy} onClick={() => { setErr(null); setRemoving(p.id); }}>Remove</button>
            </div>
          ))}
          {!enroll && <div className="ver-actions"><button className="ctrl sm" onClick={startEnroll}>Add a passkey</button></div>}
          {view === "qr" && enroll && (
            <div className="ra-picker" data-testid="web-enroll">
              <div className="ra-note">Open this on the device that will hold the passkey, within {clock(left)}. It works once.</div>
              <Qr size={enroll.qr.size} modules={enroll.qr.modules} />
              <div className="ra-kv">
                <code className="ra-link">{enroll.link}</code>
                <button className="ctrl sm" onClick={() => copy("link", enroll.link)}>{copied === "link" ? "Copied" : "Copy"}</button>
              </div>
              <div className="ver-actions"><button className="ctrl sm" onClick={() => act("web_enroll_cancel", {}, () => setEnroll(null))}>Cancel</button></div>
            </div>
          )}
          {view === "claimed" && (
            <div className="ver-actions">
              <span className="ra-note">A browser opened the link and is making its passkey…</span>
              <button className="ctrl sm" onClick={() => act("web_enroll_cancel", {}, () => setEnroll(null))}>Cancel</button>
            </div>
          )}
          {view === "ask" && en && (
            <div className="ra-ask" data-testid="web-enroll-ask">
              <span className="ra-dot warn" aria-hidden />
              <div>
                <div>A browser is adding a passkey{en.name ? ` (${en.name})` : ""}. It shows the code <code className="ra-code">{en.code}</code>.</div>
                <div className="ra-note">Allow it only if that browser shows the same code and it is yours.</div>
                <div className="ver-actions">
                  <button className="enter-btn sm" disabled={busy} onClick={() => act("web_enroll_decide", { id: en.id, allow: true }, () => setEnroll(null))}>Allow</button>
                  <button className="ctrl sm ra-danger" disabled={busy} onClick={() => act("web_enroll_decide", { id: en.id, allow: false }, () => setEnroll(null))}>Deny</button>
                </div>
              </div>
            </div>
          )}
          {enroll && !en && st.enrollment === null && left === 0 && <div className="ra-note">The link ran out.</div>}
          {st.sessions.length > 0 && (
            <div className="ver-actions">
              <span className="ra-note">{st.sessions.length} browser{st.sessions.length === 1 ? "" : "s"} signed in.</span>
              <button className="ctrl sm" disabled={busy} onClick={() => act("web_sign_out_all")}>Sign them all out</button>
            </div>
          )}
        </section>
      )}

      {gone && (
        <ConfirmDialog title={`Remove the passkey ${gone.name}?`} confirm="Remove" danger busy={busy} error={err}
          onConfirm={() => act("web_passkey_remove", { id: gone.id }, () => setRemoving(null))} onClose={() => setRemoving(null)}>
          <div className="ra-line">Browsers signed in with it are signed out now.</div>
          {gone.approved.length > 0 && (
            <div className="ra-line" data-testid="passkey-apps">
              So {gone.approved.length === 1 ? "is the Claude app" : `are the ${gone.approved.length} Claude apps`} it approved: {gone.approved.join(", ")}. To use {gone.approved.length === 1 ? "it" : "them"} again, connect again in Remote MCP and approve with another passkey.
            </div>
          )}
        </ConfirmDialog>
      )}
      {confirmOff && (
        <ConfirmDialog title="Turn off web access?" confirm="Turn off" danger busy={busy} error={err}
          onConfirm={() => act("web_disable", {}, () => setConfirmOff(false))} onClose={() => setConfirmOff(false)}>
          <div className="ra-line">Every browser is signed out now, and Tailscale Serve stops pointing at this app. Passkeys are kept.</div>
        </ConfirmDialog>
      )}
    </>
  );
}

/** "This browser", drawn only in the web edition: end this browser's own
 *  session. Turning web access off or signing everyone out is the host's. */
export function WebSessionSection({ onReport }: { onReport: (msg: string) => void }) {
  const [busy, setBusy] = useState(false);
  if (!isWebEdition()) return null;
  const out = async () => {
    setBusy(true);
    try {
      await api("signout");
      window.location.reload();
    } catch (e) {
      setBusy(false);
      onReport(`Could not sign out: ${e instanceof Error ? e.message : String(e)}`);
    }
  };
  return (
    <section className="setting ra" data-testid="web-session">
      <label>This browser</label>
      <div className="ra-line">Signed in with a passkey to {window.location.host}. It is signed out after 12 hours, or one hour unused.</div>
      <div className="ver-actions"><button className="ctrl sm" disabled={busy} data-testid="web-signout" onClick={() => void out()}>Sign out</button></div>
    </section>
  );
}
