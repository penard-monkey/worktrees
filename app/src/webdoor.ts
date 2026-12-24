// The web edition's door (docs/proposals/web-edition.md, `serve/web/`): this
// page, served by `worktrees serve` itself behind Tailscale Serve, in a browser
// on another machine of the tailnet.
//
// Before anything else the page needs a passkey session: the tailnet login
// and serve's whois are only a FILTER, and every browser — the host's own
// included — signs in with a passkey enrolled from the host's console
// (Settings → Web access, or `worktrees serve web enroll`). The session's
// cookie is HttpOnly; the page learns the session's TOKEN from `session` and
// uses it only as handshake v1's HMAC key, exactly as the app uses serve.json's.
//
// Then it is the console, over `wss://<this host>/__worktrees/ws`, with three
// differences from the app: no Tauri, so the client-local rows are the
// browser's (the clipboard) or refused in words; no host paths (`setAway`);
// and serve answers a host-administration row with `web-step-up` until a
// passkey was touched in the last five minutes, which this door does once and
// then sends the request again.

import type { Door, InvokeArgs } from "./ipc";

export const API = "/__worktrees/web/";
export const WS_PATH = "/__worktrees/ws";
/** serve's refusals (`web::ERR_STEPUP`, `web::ERR_SIGNED_OUT`). */
export const ERR_STEPUP = "web-step-up";
export const ERR_SIGNED_OUT = "web-signed-out";

/** Is this page the web edition: served over https by serve, not in the app? */
export function isWebEdition(): boolean {
  return typeof window !== "undefined" && window.location.protocol === "https:" && !("__TAURI_INTERNALS__" in window);
}

// ── base64url, as the host's `webauthn::b64url` ─────────────────────────────

export function b64url(buf: ArrayBuffer | Uint8Array): string {
  const b = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  let s = "";
  for (const c of b) s += String.fromCharCode(c);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function unb64url(s: string): Uint8Array<ArrayBuffer> {
  const t = s.replace(/-/g, "+").replace(/_/g, "/");
  const bin = atob(t + "=".repeat((4 - (t.length % 4)) % 4));
  const out = new Uint8Array(new ArrayBuffer(bin.length));
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** No answer at all: the usual cause on a phone is Tailscale being off. */
export const UNREACHABLE = "The host did not answer. Check that Tailscale is connected on this device and that the host is awake.";

/** A passkey refusal in words that say what to do next. `making`: the link was
 *  spent by the attempt, so the way on is a new one. */
export function passkeyWords(e: unknown, making: boolean): string {
  const name = e instanceof Error ? e.name : "";
  if (making && name === "InvalidStateError") return "This device already has a passkey for this host (iCloud Keychain shares it between your devices). Continue, and sign in with it.";
  const again = making ? " The link is used up: ask the host for a new one." : " Try again.";
  if (name === "NotAllowedError") return "The passkey was cancelled or timed out." + again;
  return (e instanceof Error ? e.message : String(e)) + (making && name !== "Error" ? again : "");
}

// ── the JSON ops ─────────────────────────────────────────────────────────────

export class WebError extends Error {
  constructor(readonly status: number, message: string) {
    super(message);
  }
}

export async function api<T>(op: string, args: Record<string, unknown> = {}): Promise<T> {
  let r: Response;
  try {
    r = await fetch(API + op, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(args),
      credentials: "same-origin",
      cache: "no-store",
    });
  } catch {
    // The browser's own words are "Load failed" (Safari).
    throw new Error(UNREACHABLE);
  }
  const text = await r.text();
  let j: { err?: string } & Record<string, unknown> = {};
  try {
    j = text ? JSON.parse(text) : {};
  } catch {
    throw new WebError(r.status, text || `HTTP ${r.status}`);
  }
  if (!r.ok) throw new WebError(r.status, typeof j.err === "string" ? j.err : `HTTP ${r.status}`);
  return j as T;
}

type Begin = { challenge_id: string; challenge: string; rp_id: string; allow: string[]; timeout_ms: number };

async function assertion(b: Begin): Promise<Record<string, string>> {
  const cred = (await navigator.credentials.get({
    publicKey: {
      challenge: unb64url(b.challenge),
      rpId: b.rp_id,
      allowCredentials: b.allow.map((id) => ({ type: "public-key" as const, id: unb64url(id) })),
      userVerification: "required",
      timeout: b.timeout_ms,
    },
  })) as PublicKeyCredential | null;
  if (!cred) throw new Error("no passkey was chosen");
  const r = cred.response as AuthenticatorAssertionResponse;
  return {
    challenge_id: b.challenge_id,
    credential: b64url(cred.rawId),
    client_data_json: b64url(r.clientDataJSON),
    authenticator_data: b64url(r.authenticatorData),
    signature: b64url(r.signature),
  };
}

export async function signIn(): Promise<void> {
  const b = await api<Begin>("signin_begin");
  await api("signin_finish", await assertion(b));
}

export async function stepUp(): Promise<void> {
  const b = await api<Begin>("stepup_begin");
  await api("stepup_finish", await assertion(b));
}

type Claim = { claim: string; code: string; challenge: string; rp_id: string; user_id: string; user_name: string; exclude: string[]; timeout_ms: number };

/** Enroll this browser's passkey with the one-use secret from the link. The
 *  code is shown so the person can compare it with the host's; nothing is
 *  enrolled until the host's console allows it. */
export async function enroll(secret: string, name: string, onCode: (code: string) => void): Promise<"allowed" | "denied" | "expired"> {
  const c = await api<Claim>("enroll_claim", { secret });
  onCode(c.code);
  const cred = (await navigator.credentials.create({
    publicKey: {
      challenge: unb64url(c.challenge),
      rp: { id: c.rp_id, name: "Worktrees" },
      user: { id: unb64url(c.user_id), name: c.user_name, displayName: c.user_name },
      pubKeyCredParams: [{ type: "public-key", alg: -7 }],
      excludeCredentials: c.exclude.map((id) => ({ type: "public-key" as const, id: unb64url(id) })),
      authenticatorSelection: { residentKey: "preferred", userVerification: "required" },
      attestation: "none",
      timeout: c.timeout_ms,
    },
  })) as PublicKeyCredential | null;
  if (!cred) throw new Error("no passkey was made");
  const r = cred.response as AuthenticatorAttestationResponse;
  await api("enroll_attest", { claim: c.claim, client_data_json: b64url(r.clientDataJSON), attestation_object: b64url(r.attestationObject), name });
  for (;;) {
    await new Promise((res) => setTimeout(res, 1000));
    const s = await api<{ stage: string }>("enroll_status", { claim: c.claim });
    if (s.stage === "allowed" || s.stage === "denied" || s.stage === "expired") return s.stage;
  }
}

/** The signed-in session's token, the handshake's HMAC key. */
export async function sessionToken(): Promise<string> {
  const s = await api<{ token: string }>("session");
  return s.token;
}

// ── the door ────────────────────────────────────────────────────────────────

/** The browser's half of the client-local rows. `copy_text` is refused so
 *  `copyToClipboard` takes its web fallback (clipboard.ts, the one file on
 *  `navigator.clipboard`); the rest act on the machine the app runs on, which
 *  a page cannot reach. */
export const webLocal: Door = {
  invoke: async <T>(cmd: string): Promise<T> => {
    if (cmd === "set_zoom") return undefined as T; // the browser's own zoom
    if (cmd === "detect_editors") return [] as T;
    throw `${cmd} is not available in a browser: it acts on the machine the app runs on`;
  },
  listen: () => Promise.resolve(() => {}),
  channel: <T>(onmessage?: (response: T) => void) => ({ onmessage: onmessage ?? (() => {}), toJSON: () => "__CHANNEL__:0" }),
};

/** One step-up at a time, whoever asks. */
let stepping: Promise<void> | null = null;

/** `door` with serve's step-up answered: a passkey touch, then the request
 *  again, once. A step-up the person cancels is the request's refusal. */
export function withStepUp<D extends Door>(door: D, step: () => Promise<void> = stepUp): D {
  const invoke = async <T>(cmd: string, args?: InvokeArgs): Promise<T> => {
    try {
      return await door.invoke<T>(cmd, args);
    } catch (e) {
      if (e !== ERR_STEPUP) throw e;
      stepping ??= step().finally(() => (stepping = null));
      try {
        await stepping;
      } catch (why) {
        throw `this needs your passkey again, and it was not given (${why instanceof Error ? why.message : String(why)})`;
      }
      return door.invoke<T>(cmd, args);
    }
  };
  return Object.assign(Object.create(Object.getPrototypeOf(door)), door, { invoke }) as D;
}

// ── the sign-in page, before the app mounts ─────────────────────────────────

function el<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, string> = {}, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (text !== undefined) e.textContent = text;
  return e;
}

/** Show the sign-in (or enrollment) card until the page holds a session. */
export async function signedIn(root: HTMLElement): Promise<void> {
  const secret = new URLSearchParams(window.location.hash.slice(1)).get("enroll");
  if (secret) {
    history.replaceState(null, "", window.location.pathname + window.location.search);
    await enrollCard(root, secret);
  }
  for (;;) {
    let st: { passkeys: boolean; session: unknown };
    try {
      st = await api<{ passkeys: boolean; session: unknown; login: string; peer: string }>("state");
    } catch (e) {
      await retryCard(root, e instanceof Error ? e.message : String(e));
      continue;
    }
    if (st.session) return;
    await signInCard(root, st.passkeys);
  }
}

const CARD_CSS = `
:root { color-scheme: light dark; background: Canvas; color: CanvasText; }
.web-card { box-sizing: border-box; max-width: 26rem; margin: 12vh auto 0; padding: 1.5rem; font: 16px/1.45 system-ui, sans-serif; }
.web-card h1 { font-size: 1.35rem; margin: 0 0 1rem; }
.web-card input, .web-card button { box-sizing: border-box; display: block; width: 100%; min-height: 44px; margin: 0 0 .75rem; font: inherit; border-radius: 10px; }
.web-card input { padding: 0 .75rem; border: 1px solid GrayText; background: Field; color: FieldText; }
.web-card button { border: 0; background: #2f6fed; color: #fff; font-weight: 600; cursor: pointer; }
.web-card button:disabled { opacity: .45; cursor: default; }
.web-card p { margin: 0 0 1rem; }
.web-card [hidden] { display: none; }
.web-card .web-code { font-size: 2rem; letter-spacing: .2em; text-align: center; font-variant-numeric: tabular-nums; margin: 1rem 0 .5rem; }
.web-card .web-code:empty { display: none; }
`;

/** Nothing answered: say so, and try again when told to. */
function retryCard(root: HTMLElement, why: string): Promise<void> {
  return new Promise((done) => {
    const box = card(root, "Worktrees");
    const again = el("button", {}, "Try again");
    again.onclick = () => done();
    box.append(el("p", { role: "alert" }, why), again);
  });
}

function card(root: HTMLElement, title: string): HTMLElement {
  root.replaceChildren();
  const box = el("div", { class: "web-card" });
  // The page has no stylesheet yet: App.css comes with the app. 16px fields,
  // or Safari on a phone zooms the page to the one being typed in.
  root.append(el("style", {}, CARD_CSS));
  box.append(el("h1", {}, title));
  root.append(box);
  return box;
}

function signInCard(root: HTMLElement, hasKeys: boolean): Promise<void> {
  return new Promise((done) => {
    const box = card(root, "Worktrees");
    if (!hasKeys) {
      box.append(el("p", {}, "No passkey is enrolled for this host yet. On the host, open Settings, choose Advanced, then Remote → Web access → Add a passkey (or run `worktrees serve web enroll`), then open the link it gives on this device."));
      const again = el("button", {}, "Check again");
      again.onclick = () => done();
      box.append(again);
      return;
    }
    const msg = el("p", { role: "status" });
    const go = el("button", {}, "Sign in with your passkey");
    go.onclick = async () => {
      go.disabled = true;
      msg.textContent = "";
      try {
        await signIn();
        done();
      } catch (e) {
        msg.textContent = passkeyWords(e, false);
        go.disabled = false;
      }
    };
    box.append(go, msg);
    go.focus();
  });
}

/** A first name for a new passkey: the kind of device, from the user agent. */
export function deviceWord(ua: string): string {
  for (const [re, word] of [[/iPhone/, "iPhone"], [/iPad/, "iPad"], [/Android/, "Android"], [/Macintosh|Mac OS X/, "Mac"], [/Windows/, "Windows PC"], [/CrOS/, "Chromebook"], [/Linux/, "Linux"]] as const) {
    if (re.test(ua)) return word;
  }
  return "Browser";
}

function enrollCard(root: HTMLElement, secret: string): Promise<void> {
  return new Promise((done) => {
    const box = card(root, "Add a passkey");
    box.append(el("p", {}, "This link adds a passkey for this device. Nothing is added until you allow it on the host, where the same code will be shown."));
    const name = el("input", { value: deviceWord(navigator.userAgent), "aria-label": "Passkey name", maxlength: "64" });
    const go = el("button", {}, "Make a passkey");
    const code = el("p", { class: "web-code" });
    const msg = el("p", { role: "status" });
    go.onclick = async () => {
      go.disabled = true;
      try {
        const r = await enroll(secret, name.value, (c) => {
          code.textContent = c;
          name.hidden = go.hidden = true;
          msg.textContent = "On the host, check that it shows this code, then choose Allow.";
        });
        msg.textContent = r === "allowed" ? "Allowed. Sign in with it next." : r === "denied" ? "The host denied it: nothing was added." : "The link ran out: ask the host for a new one.";
        const next = el("button", {}, "Continue");
        next.onclick = () => done();
        box.append(next);
      } catch (e) {
        code.textContent = "";
        msg.textContent = passkeyWords(e, true);
        const next = el("button", {}, "Continue");
        next.onclick = () => done();
        box.append(next);
      }
    };
    box.append(name, go, code, msg);
  });
}
