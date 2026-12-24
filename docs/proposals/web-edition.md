---
title: "Proposal — the web edition"
---

# Proposal — the web edition: one cloud VM, a browser, a tailnet

**Status:** proposed 2026-12-21. Nothing here is built. It needs the
owner's answers to §8 before any slice starts.

**What was decided before this draft** (the owner, 2026-12-09 and
2026-12-21):

- The browser becomes the primary UI. One always-on Linux cloud VM runs
  everything: `worktrees serve`, tmux, git, Claude Code, Codex and `gh`. The
  owner is the only user and works from a browser on a client machine.
- The macOS app gets no new investment. It stays, and it keeps shipping from
  the same `main`, until the web edition proves itself (§7.3).
- This reverses Phase 2's "no browser clients over the remote listener"
  ([server-edition-phase2.md](server-edition-phase2.md) §1, §4.4). It does
  NOT reverse "no public exposure". The working assumption is **Tailscale
  only**: no inbound port and a closed security group.
- Agents sign in ON the VM, through the app's own browser terminal (`claude`
  then `/login`, `codex login`, `gh auth login`). Tokens are never copied from
  the client. `claude setup-token` is the fallback.

**Recommended, not yet confirmed:** build it on `main` behind an
off-by-default switch, as Phase 2 was built. No long-lived branch (§7).

**Base.** `main` at `8921c586` (2026-12-21). Every `file:line` is at that
commit. Where this document and the code disagree, the code wins.

**Method.** Every claim that something exists in the repo was read in the
code at the base. Every claim about Tailscale, WebAuthn and the providers
cites the page it came from and the date it was read (2026-12-21). Nothing
was built, deployed or signed up for: no cloud account was available. A
claim that rests on behaviour nobody has measured here says so, and §6 lists
those measurements as spikes.

---

## 0. The decisions, on one page

| # | Question | Recommendation | Section |
|---|---|---|---|
| 1 | How does a browser reach serve? | **Tailscale Serve** terminates HTTPS with the VM's `*.ts.net` certificate and proxies to a NEW listener of serve's, the **web listener**, on loopback. Nothing listens on a public address. | §1.2 |
| 2 | Who is the caller? | Three checks, all required, at every WebSocket upgrade: the tailnet says who the peer is (serve asks tailscaled's LocalAPI `whois` itself and compares it with Serve's header, never trusting the header alone); the peer is the one allowed login; and the browser holds a session made by a **passkey** registered with serve (WebAuthn, RP ID = the VM's full ts.net host name). | §1.3, §1.4 |
| 3 | What does a web session may do? | It is the owner's console: the web edition has no other UI, so `HostConsole` rows must be reachable. Drive-class acts and console rows need a fresh passkey assertion (user verification), reusing Phase 2's step-up rules. | §1.5 |
| 4 | Which Phase 2 rulings does this reverse? | Three, by name: the `tailscale cert` row of §4.2's TLS table, §4.4's "a browser cannot hold the device key", and §1's "browser clients over the remote listener" out of scope. §2.7's rejection of "overlay identity alone" STANDS: the passkey is why. | §1.6 |
| 5 | And the iOS app's mTLS listener? | Unchanged. It binds the VM's tailnet address (`100.x`, in Phase 2's private list) on its own port, pairs as today, and pushes through APNs from the VM. The two listeners share the device registry and audit log and nothing else. | §1.8 |
| 6 | What replaces the desktop shell? | One more door in `ipc.ts`, `webDoor`, and a browser answer for each Tauri plugin and `ClientLocal` row: Web Notifications, `navigator.clipboard`, browser zoom, a host-side file picker, tabs for pop-outs, and the CLI's own update for the app. | §2 |
| 7 | The VM | 8 dedicated vCPU, 32 GB RAM, 320 GB disk. Ubuntu 24.04 LTS. A cloud-init file installs Tailscale, the toolchains, tmux, worktrees, the agents and `gh`; systemd runs serve as a user unit, and tmux in its OWN unit so restarting serve never kills a session. | §3 |
| 8 | Which provider? | **Hetzner CCX33 in Ashburn** on cost (€141.49/month), unless the latency spike says Colombia → Virginia is too slow for typing; then **AWS's new Bogotá Local Zone** (GA 2026-11-20), at roughly twice the price. The owner chooses. | §4 |
| 9 | The switch | `worktrees serve web enable|disable|status`, kept in `<config_dir>/serve-web.json`, off by default, console-only. No `ui-state.json` key: it is host state, as remote access is. | §7.1 |
| 10 | What comes last | Removing the Tauri app's release jobs, and the rebrand, done as a pure RENAME with no behaviour in it. | §7.3 |

---

## 1. Browser auth on a tailnet

### 1.1 What this has to protect, and from whom

The assets are Phase 2's (§1): a shell on the VM is the owner's whole
account there, and on this VM that account also holds Claude's, Codex's and
`gh`'s live credentials. The web edition makes that one account reachable
from a browser, so the attackers change slightly:

- **W1, anything on the tailnet that is not the owner.** A shared node, a
  device of the owner's that is compromised, a mistaken ACL. It can open TCP
  to the VM. It must stop before the engine.
- **W2, a stolen client machine with a live browser session.** It holds a
  session cookie until it expires. It must not be able to do drive-class or
  console acts without the owner's presence.
- **W3, a script running in the page** (an XSS through rendered markdown, a
  hostile image, a bad dependency). It runs with the session. This is the
  attacker §4.4 named when it refused browser clients: "a key the page can
  use is a key that an XSS in the page can use."
- **W4, a malicious repository and a prompt-injected agent.** Phase 2's A3
  and A4, unchanged. The web edition adds no MCP tool and no path an agent
  reaches.
- **Out of scope, as in Phase 2:** a process of the same user on the VM. An
  agent with a shell is one. Tailscale's own control plane is trusted to say
  which login owns which node, which is exactly the trust the iOS app
  already places in it for transport.

### 1.2 The shape: Tailscale Serve in front, a new listener behind

```
browser (client machine, on the tailnet)
   │  HTTPS, *.ts.net certificate (Let's Encrypt)
   ▼
tailscaled on the VM ── `tailscale serve` ── http://127.0.0.1:<web port>
                                               │
                                               ▼
                                  worktrees serve: WEB listener
                                   (its own rule set, §1.7)
                                   ├─ GET /           the built frontend
                                   ├─ POST /auth/...  passkey ceremonies
                                   └─ GET /ws         the engine's WebSocket
```

- **Serve terminates TLS** with a certificate for
  `<vm>.<tailnet>.ts.net` from Let's Encrypt (DNS-01, 90-day certificates;
  [kb/1153](https://tailscale.com/kb/1153/enabling-https), read 2026-12-21).
  It requires MagicDNS and the tailnet's HTTPS feature. That certificate is
  what gives the page a **secure context**, which WebAuthn,
  `navigator.clipboard` and Web Notifications all need.
- **It proxies to a loopback port** (`tailscale serve 3000` proxies to
  `http://127.0.0.1:3000`; [kb/1312](https://tailscale.com/kb/1312/serve),
  "last validated Jan 20, 2026"). The page itself advises the backend to
  "only have the service listen on localhost" so a caller cannot reach it
  around Serve.
- **The web listener is a third listener, never a mode of the loopback
  one.** Loopback trusts the holder of `serve.json`'s token as the console
  and admits `tauri://localhost`; a proxied browser request also arrives
  from `127.0.0.1`. Sharing a port would make "came from loopback" mean two
  different things. Separate port, separate rule set, as Phase 2 kept the
  remote listener apart ("a SECOND listener with its own rule set, never a
  flag on loopback", AGENTS.md).
- **The frontend is served by serve itself, same origin as the socket.** So
  the WebSocket's `Origin` is exactly `https://<vm>.<tailnet>.ts.net`, the
  cookie is first-party, and there is no CORS anywhere. Tailscale Serve could
  serve a static directory too, but then the page and the socket would be
  configured in two places that can drift.
- **No public exposure.** No Funnel (Funnel traffic is public and carries no
  identity headers, kb/1312), no inbound security-group rule, and the web
  port is bound to `127.0.0.1` only.

**Unmeasured, and the first spike (§6, S1):** whether Serve proxies a
WebSocket upgrade, and holds a long-lived socket carrying terminal bytes.
kb/1312 does not mention WebSockets either way. Widely reported to work; it
is the premise of this section, so it is measured first.

### 1.3 Who the peer is: whois, not the header alone

Serve adds identity headers to what it proxies: `Tailscale-User-Login` (the
login name), `Tailscale-User-Name` and `Tailscale-User-Profile-Pic`, and on
v1.92 or later `Tailscale-App-Capabilities` when started with
`--accept-app-caps`. It REMOVES those headers from an incoming request, "to
avoid header spoofing". They are not set for traffic from tagged devices, nor
for Funnel. They ARE set for an external user who accepted a share of the
device (all kb/1312, read 2026-12-21).

A header is a claim made by whatever connected to the port. On this VM,
anything that can connect to `127.0.0.1:<web port>` can write it, and "only
Serve connects here" is a property of the machine's processes, not of the
request. So serve does not trust it alone:

1. **The web listener asks tailscaled itself.** tailscaled's LocalAPI
   answers `WhoIs(remoteAddr)` with the node and the user profile that own a
   tailnet address (`tailscale.com/client/local`, `func (lc *Client)
   WhoIs(ctx, remoteAddr string) (*apitype.WhoIsResponse, error)`, read on
   pkg.go.dev 2026-12-21). It is reached over tailscaled's unix socket, which
   only root and the operator user can use. serve calls it over HTTP on that
   socket (no Go, no new crate: hyper is already in the tree), for the
   ADDRESS of the tailnet peer.
2. **Which address.** The connection serve sees comes from tailscaled on
   loopback, so the peer's tailnet address has to come from the proxy:
   `X-Forwarded-For`, which kb/1312 does not document. If Serve does not set
   it, the whois cannot be asked about the right peer, and §1.3b's variant
   applies. **Spike S2.**
3. **The answer must agree with the header, and both with the allow list.**
   `whois(addr).UserProfile.LoginName == Tailscale-User-Login ==` the one
   login in `serve-web.json`. The node must not be tagged and must not be a
   share (an external user's node is a different owner by definition). A
   disagreement is refused and audited (§1.7).
4. **Asked again at every upgrade, never cached across connections.** A
   revoked node or a removed share stops at its next connect. *(As built,
   §1.9: an answer is kept 30 s per address, because one page load is
   dozens of requests.)*

**All of this is a FILTER, never a credential** (the chat's ruling of
2026-12-21). A request that passes it still needs a passkey session, the
host's own node and loopback included: nothing on the tailnet is trusted
for being there.

**§1.3b, the variant if Serve gives no peer address:** serve binds the
tailnet address itself, with TLS, using the certificate `tailscale cert`
writes, and does the whois on the real peer address of its own socket. Same
identity checks, same passkey, one less moving part (no proxy), at the cost
of serve owning certificate renewal (90 days, kb/1153 says renewal is the
user's job outside an integration). This is a fine design in its own right;
it is second only because Serve already renews the certificate.

**What a tailnet ACL adds.** The tailnet policy should also say that only the
owner's own devices reach the VM's port 443 at all. That is cheap, and it is
the network layer Phase 2 kept under enrollment (§11 Q2). It is not relied
on: the whois check above holds even when the ACL is wrong.

### 1.4 The app-layer key: a passkey registered with serve

Phase 2's R4 asks that "the overlay should not carry the whole burden", and
§2.7 rejected "the overlay's identity alone" because the boundary would then
belong to a third party and a shared node or a mistaken ACL would reach the
engine. That reasoning holds here, so the tailnet check is joined by a key
serve itself enrolled.

**The credential.** A WebAuthn passkey, created by the client's platform
authenticator (Touch ID on a Mac, Windows Hello, a phone, a security key).
Its private half never leaves the authenticator, and the browser binds every
assertion to the page's origin, so a phishing page on another origin cannot
use it. Serve keeps the credential id, its public key, the sign counter and
a name in a new list in `devices.json`, as a device of the owner principal
with `platform: "web"`. That keeps Phase 2's one registry, one revoke, one
audit trail. *(As built, §1.9: a file of its own, `web-passkeys.json`.)*

**The RP ID** is the VM's full host name, `<vm>.<tailnet>.ts.net`. `ts.net`
is on the Public Suffix List, in the private section, with `*.c.ts.net`
(publicsuffix.org list, VERSION 2026-12-18, read 2026-12-21), so a browser
will never let an RP ID be `ts.net` itself. The full host name is the
narrowest choice: no other node in the tailnet can request assertions for
it. **The cost:** renaming the VM or the tailnet changes the origin, and
every passkey must be registered again. That is the same shape as Phase 2's
"rotating the server identity means pairing every device again", and the
answer is the same: an enrollment link from the console.

**Enrollment (the first passkey, and every later one).** No browser can
enroll itself:

1. On the host, in Settings → Web access → **Add a passkey**, or over a
   console the owner already holds (`ssh` through Tailscale, the cloud
   provider's serial console) with `worktrees serve web enroll`: a QR code
   and a copyable one-use link `https://<vm>…/#enroll=<secret>`. The secret
   is 256 random bits in the fragment, so it never reaches a server log,
   good for one claim and 120 seconds (Phase 2's pairing window rules,
   §2.4). **The link alone is not enough**: step 3's confirmation is.
2. The browser opens it. The page passes the tailnet check of §1.3 first,
   then runs `navigator.credentials.create` with user verification required
   and resident key preferred.
3. Serve shows a six-digit comparison code on the page and in the
   setting ("A browser is adding a passkey", the code, **Allow** and
   **Deny**) or at the terminal, and nothing is enrolled until the owner
   allows it there, as Phase 2 decision 1 does on the host.
   A later passkey can also be enrolled from an existing web session with a
   fresh assertion; the console's confirmation then becomes the existing
   session's.

**The session.** A successful assertion (`navigator.credentials.get`, user
verification required) gives a session: an opaque 256-bit id in a cookie
that is `HttpOnly; Secure; SameSite=Strict; Path=/`, named with the
`__Host-` prefix so it is bound to this exact origin. serve keeps the
session in memory, so a restart signs the browser out. It lasts 12 hours
absolute and 1 hour idle. The WebSocket upgrade carries it; handshake v1
then runs unchanged over the socket, keyed with a per-session secret serve
derived at sign-in and handed to the page in the sign-in answer, so
`ipcws.ts` stays the protocol's one client (as the remote door did with the
TLS exporter, AGENTS.md).

**The library.** `webauthn-rs` is the established Rust implementation; it is
not in `Cargo.lock` today. It is checked on OSV at its locked version and
added under `deny.yml`, as Phase 2 required of every new crate (§4.2).
*(As built, §1.9: no new crate. A narrow check on `ring`, which is already
in the tree.)*

### 1.5 What a web session may do: it is the console, with step-up

Phase 2 split callers into the console (loopback, the owner at the desk) and
devices (scoped grants). `HostConsole` rows are loopback-only: host policy,
the MCP installs, `update_cli`, pairing and device administration, trust
allowances. On the VM there is no desk. If the browser cannot reach those
rows, nobody can, short of `ssh`.

So **a web session is a console caller**, `Caller::web_console()`: scope
`"*"`, every capability, `HostConsole` rows allowed. That is a deliberate
widening, and three rules keep it honest:

- **Step-up for every drive-class act and every console row.** Phase 2's
  `stepup.rs` already gates `instruct`, `answer`, `admin` and opening a
  stream, for `VALID_FOR` (300 s) after a proof. The web session proves with
  a fresh passkey assertion (user verification) instead of the iPhone's
  second Secure Enclave key, over the same challenge rows, and the proof is
  bound to the session id instead of a TLS exporter. Console rows join the
  gated set. So W2 (a stolen, unlocked client) and W3 (a script in the page)
  can read, but cannot launch, answer, instruct, open a shell or change
  policy without the owner's finger on the authenticator.
- **A stream that is already open is not re-asked**, as on the phone: the
  terminal keeps working when the 300 s lapse. That is the honest residual
  of W3: a script in a page with an open terminal can type into it. The
  defence is the page itself (§1.7's CSP, no third-party script, the
  markdown and image rules the chat already has), and the audit log.
- **Every web act is an audit record** with the session's passkey device id,
  exactly as a device's acts are, including the refused ones.

*(As built, §1.9: step-up for the console rows that administer the host
only, the default chosen for the first pass.)*

**Open question for the owner (§8 Q3):** whether step-up should be on by
default for console rows only, or also for drive-class acts. Drive-class
step-up costs a touch every five minutes of active driving.

### 1.6 Which Phase 2 rulings this reverses, and why that is acceptable here

| Phase 2 ruling | Where | What changes | Why it is acceptable for a single-user web edition |
|---|---|---|---|
| "A public CA certificate (`tailscale cert`, `*.ts.net`) … Rejected for Phase 2: it authenticates a NAME, and anyone with a valid certificate for that name is trusted." | §4.2, TLS table | The web listener uses exactly that certificate, through Serve. | In Phase 2 the certificate WAS the server's identity, because the client pinned it. Here the certificate only gives the page a secure context; it is not the identity of either side. The server is authenticated by the browser's normal TLS to a name only Tailscale can issue for, and the CLIENT is authenticated by whois plus a passkey, neither of which a mis-issued certificate gives anyone. A browser cannot pin, so no design with a browser client can do better at this layer. |
| "A browser cannot hold the device key (§4.4), so a browser origin is refused remotely." / "a key the page can use is a key that an XSS in the page can use." | §1 out-of-scope list; §4.4 | A browser IS the client, holding a passkey. | A passkey is not a key the page holds: the authenticator holds it, it signs only for this origin, and only with the user present. What the page holds is a session, and §1.5 makes every act that matters need a fresh presence-bound signature. W3 is narrowed to "read, and type into a terminal that is already open", and that residual is written down. |
| "Browser clients over the remote listener" out of scope | §1 | Browser clients exist, but NOT over the remote listener. | The mTLS remote listener's rules are untouched (`remote_origin_ok` still refuses any `Origin`). The browser gets its own listener and rule set (§1.7). |
| "The overlay's identity alone … Rejected." | §2.7 | **Not reversed.** | The passkey is the app-layer key. The overlay check is a second, independent gate. |
| Every device is paired by QR over pinned TLS | §2.2 | A web device enrolls by a one-use link from the VM's console. | Same window rules (one use, 120 s), same comparison code, same confirmation on the host's console. |

Why the single-user premise matters: §1.5 makes a web session the console.
With a second person that would hand them the owner's console. Phase 2's
§2.8 kept room for more principals; if the owner ever adds one, a web
session of a non-owner principal is a scoped DEVICE, never a console, and
§1.5 is revisited.

### 1.7 The web listener's rule set

Pure functions in `serve/policy.rs`, beside the loopback and remote ones,
each refusal closing the socket with nothing written (Phase 2's discipline),
except where a person is waiting on a page (the sign-in page may say "this
browser is not enrolled"):

- **Bind:** `127.0.0.1:<web port>` only, refused at parse for anything else
  (§1.3b's variant binds the tailnet address and reuses `netclass`).
- **Host:** exactly `<vm>.<tailnet>.ts.net` (read from `tailscale status
  --json` at enable, re-read when it changes; the listener pauses until the
  owner confirms a new name, because the passkeys are bound to the old one).
- **Origin:** exactly `https://<vm>.<tailnet>.ts.net` on every upgrade and
  every POST. A missing `Origin` is refused, as on loopback.
- **Identity, at every upgrade:** §1.3's whois, header and allow list, then
  the session cookie.
- **The loopback listener refuses any request that carries
  `Tailscale-User-Login` or `X-Forwarded-For`**: a Serve pointed at the wrong
  port must fail loudly, not reach a listener whose only guard is a token the
  proxy does not have.
- **Responses:** a strict CSP (`default-src 'self'`; no inline script; no
  remote image, which the chat already refuses in `imgsrc.ts`; `connect-src`
  the one origin), `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY`,
  `Cache-Control: no-store` on everything but hashed assets.
- **Limits:** Phase 2's budgets (`serve/budget.rs`) apply per web session as
  per device. Pre-auth bytes and the auth deadline as on loopback.
- **CI witness (R8's shape):** a request with no identity header is refused;
  a forged header whose whois disagrees is refused (with a fake LocalAPI on a
  unix socket); a right identity with no session is refused at the socket;
  a revoked passkey's session ends at once; the web port does not answer on
  any address but loopback. Each shown red first.

### 1.9 As built: the first pass (2026-12-21, branch `docs/web-edition`)

What `worktrees serve web` and Settings → Web access do today, where it
differs from the design above, and what is still open. Measured end to end
on this Mac's tailnet, through the real Tailscale Serve (1.106.5) and a
Chromium virtual authenticator: enroll from the link, the console's Allow
beside the matching code, a passkey sign-in, the app over the socket, a
host-administration act that stepped up first, the mapping gone at serve's
exit and back at its next boot.

**The switch.** `serve-web.json` (0600, strict, `{version, on, port,
https_port, login}`; on must name its login), written only by the console
rows `web_enable`, `web_disable` and their siblings, which Settings and
`worktrees serve web on|off|status|enroll|remove|sign-out` both drive. Off
by default. Turning it on needs Tailscale running with HTTPS certificates,
and ONE login to let in, chosen from the tailnet's own logins that own an
untagged device (shared-in devices, `ShareeNode`, are not offered): with
one, the setting preselects it and one click confirms; with several, the
owner picks. It stays off until a login is confirmed.

**Tailscale Serve is serve's to set up.** `web_enable` binds the web
listener on `127.0.0.1:<port>` (the saved port when it is free, so a reboot
keeps the mapping's target), then maps `https://<node>:<https_port>/` to it
with `tailscale serve --bg`. It refuses a port that Serve already maps to
anything else, and replaces only a mapping to the port its own file named.
A refused change leaves what serves untouched; a move to another free port
removes the old port's mapping.
serve's exit removes the mapping (the name then answers nothing rather than
whatever takes the port next), and boot maps it again, retrying every 30 s
while Tailscale is not up. `web_disable` removes it and ends every session.

**The gate is a filter.** Exact `Host` and `Origin` (Origin required on the
socket and every POST), exactly one `X-Forwarded-For` that is a tailnet
address, `tailscale whois --json` on it (a 5 s deadline, kept 30 s per
address, a failure 5 s), the header agreeing with whois, a tagged node
refused unless it is the host's own node, and the login the file names.
Then a passkey session, always: no bypass for the host's own node or for
loopback. The loopback listener refuses any request carrying a proxy's
headers (`X-Forwarded-For`, `Forwarded`, `Tailscale-User-*`), so a Serve
mapped to the wrong port fails loudly.

**The WebAuthn check is ring, in a narrow scope** (`serve/web/webauthn.rs`,
the chat's agreement of 2026-12-21). webauthn-rs 0.6.3 pulls the `rsa` crate
(RUSTSEC-2023-0071, the Marvin timing attack, unfixed) and about forty more
crates, for features this does not use. The check takes ES256 and `"none"`
attestation ONLY; a strict CBOR reader (no tags, floats or indefinite
lengths, depth and size bounded, no trailing bytes); user presence AND user
verification required; the exact origin and rpIdHash; one-use challenges of
120 s; the signature counter. It is tested against a Chrome virtual
authenticator's real output (`fixtures/chrome-virtual-authenticator.json`)
and a page of refusals, each mutation shown red.

**Passkeys live in `web-passkeys.json`**, not `devices.json`: that file's
every entry is a TLS-paired device with a pin, a scope and a step-up key,
and a passkey is none of those. One owner, at most 32 passkeys; removing one
ends its sessions. The RP ID is the node's full name.

**Sessions** are memory only (a restart signs everyone out): 12 h absolute,
1 h idle, at most 16. The cookie is `__Host-wt` (HttpOnly, Secure,
SameSite=Strict, Path=/) and carries a session id; the page asks `session`
for the session's token, which keys handshake v1 over
`wss://<node>/__worktrees/ws` exactly as serve.json's token does on
loopback. A socket whose session ends closes within 15 s.

**What a session may do.** It is the console (`Caller::console()`). A
console row that administers the host needs a passkey touch within the last
five minutes: serve answers `web-step-up`, the page asks for the passkey
once and sends the request again. Exempt, as daily work: the `idea_*`,
`workspace_*` and `plan_*` rows, and `ideas_list`, `note_visit`,
`project_requests`, `project_request_answer` and the read-only statuses
(`pair_status`, `push_status`, `remote_status`, `remote_candidates`,
`share_requests_list`, `shares_all`, `share_check`, `guests_list`,
`web_status`). A row added later is gated until it is listed. Drive-class
Engine rows are not gated in this pass. **For David to review:** the list is
`STEPUP_EXEMPT` and `STEPUP_EXEMPT_PREFIXES` in `serve/web/mod.rs`; the
chat accepted it as an interpretation of "step-up for console rows only".

**The page** is the app's own build, served from `--web-root` (or
`WORKTREES_WEB_ROOT`). The desktop app hands it to the serve it starts:
tauri embeds the frontend in the binary, so the app writes those assets out
once per build into `<config dir>/web-root/<version>-<hash>/` (a marker
last, older builds' folders removed) and starts serve with
`WORKTREES_WEB_ROOT` set there, unless the environment names one already
(`app/src-tauri/src/webroot.rs`). No second copy of `dist` ships in the
bundle. It is served with a strict CSP, `X-Frame-Options: DENY`,
`no-referrer`, and immutable caching for hashed assets only. It boots on an
https origin outside Tauri: the sign-in or enrollment card first, then the
engine door. `copy_text` takes the browser's clipboard; the other
client-local rows are refused in words, and what asks the shim is not drawn:
Settings' "This window drives" and "Join with a link" (`needsShim`) and the
feedback widget.

**Audit.** Each web access event is a record of kind `web` (`Audit::web`):
`serving`, `off`, `enroll_issued`, `enroll_claimed`, `enroll_refused`,
`enrolled`, `enroll_denied`, `signed_in`, `sign_in_failed`, `stepped_up`,
`step_up_failed`, `signed_out`, `signed_out_all`, `passkey_removed`, with
ids, the peer's tailnet address and whois login and a refusal's reason, never
a secret, a cookie, a challenge or a code. A web session's acts are audited as
any console act, its peer `web <address> session <id>`.

**Open, in this pass:**

- Web sockets count as console connections, so they keep an app-owned
  serve from its idle stop.
- Phase 2's per-device budgets do not apply to a web session (it is the
  console).
- A rename of the node or the tailnet is not watched: the listener keeps
  the name it started with until it is turned off and on.

### 1.8 Alternatives compared

| Option | For | Against | Verdict |
|---|---|---|---|
| **Tailscale Serve + whois + passkey** (§1.2–§1.5) | No inbound port; certificate renewed for us; two independent gates; serve stays one Rust binary; the tailnet is already how the iOS app reaches a host | Depends on Tailscale for transport and one of the two gates; Serve's WebSocket and `X-Forwarded-For` behaviour unmeasured (S1, S2); the VM's name lands in CT logs (kb/1153 says not to use HTTPS "if any of your machine names contain sensitive information") | **Recommended** |
| Passkeys alone, on serve's own TLS | No third party in the auth path | A browser needs a publicly trusted certificate, so a public DNS name and an ACME challenge: DNS-01 on a domain the owner holds (manageable) or HTTP-01 on a public port (breaks "no public exposure"). Without the overlay the login page is on the internet, and every pre-auth bug in serve is reachable by everyone. A self-signed certificate is worse: browsers are expected to refuse WebAuthn behind a certificate error (unmeasured), and clicking through trains the owner to ignore the one warning that matters. | Rejected as the primary; with the overlay underneath it is §1.3b, which IS acceptable |
| Cloudflare Access (+ `cloudflared` tunnel) | No inbound port; an identity provider and MFA in front; a Bogotá point of presence; free under 50 users ([cloudflare.com/…/access](https://www.cloudflare.com/en-gb/sase/products/access/), read 2026-12-21) | Cloudflare terminates TLS, so every terminal byte, diff and agent prompt passes through a third party in the clear; a public hostname and a public login page; the identity is a JWT cookie (`CF_Authorization`) that serve must verify against Cloudflare's keys, so serve's gate is again a third party's; one more account and agent on the VM | Rejected as the primary. A fallback for a client that cannot run Tailscale (a locked-down work machine), behind the same passkey |
| `tsnet` embedded in serve | serve becomes its own tailnet node: no system tailscaled, whois on its own socket, no proxy | `tsnet` is a Go package that "embeds a Tailscale node directly into a Go program" with a userspace gVisor stack (pkg.go.dev, v1.106.7, read 2026-12-21). serve is Rust, so it means a cgo sidecar or the C `libtailscale` bindings: a second toolchain in the release pipeline, a second network stack, a second node to approve | Rejected for now. Revisit only if the system tailscaled becomes the problem |

**The mTLS remote listener (iOS) coexists unchanged.** On the VM it binds
the `tailscale0` address (`100.64.0.0/10` is in Phase 2's private list), on
its own port, with its own rule set; the phone pairs to it over the tailnet
exactly as it pairs to the Mac today, and serve's APNs sender (`serve/push/`)
runs on the VM with the team's `.p8` there. The listeners share
`devices.json` (a passkey is a device beside the phone), the audit log, the
budgets and the kill switch: `remote_disable` ends remote access, and
`serve web disable` ends the web listener; both are console acts, and the
web console can do the first but not the second from inside its own session
without a step-up (disabling yourself is allowed; it is how you lock up).
Phase 2's pairing window becomes reachable from the web console, which is
what a phone needs to pair with a VM nobody sits at.

---

## 2. What the browser must replace

The frontend already runs in a browser against serve: `pnpm dev:serve`
(`app/vite.serve-door.ts`) is that page, and `ipcws.ts` is its client. What
is missing is everything the Tauri shell supplies. `ipc.ts` gains a fourth
door, `webDoor`, held by `engine-route-check.mjs` like the other three, and
`windowOnHost()` answers **false** for it: the browser runs on the client
machine and the engine on the VM, exactly the remote door's situation. Most
of the greying that door already does (§4.4: every path-taking opener and
dialog call through `onhost.ts`) is therefore reused, and this section is
mostly "what replaces the greyed thing".

| Desktop piece | Where it is today | Browser replacement |
|---|---|---|
| The Tauri shell: window, `engine_connect`, `raise_window`, finding or starting serve (`engine.rs`) | `app/src-tauri/src/` | None needed: systemd starts serve (§3.3), the page is served by it, and `webDoor` connects to its own origin. The reconnect policy (`reconnect.ts`) keeps the rule "never start a serve" that the remote door already uses. |
| Native menu bar (`winmenu.rs`) | macOS menu | The page already owns every chord (`winmenu.rs`'s own doc: "an item never does the thing itself"). Chords the browser reserves (⌘W, ⌘T, ⌘N, ⌘Q) need new bindings; the rest work. A command palette replaces the menu's discoverability. |
| Multiple windows: pop-out panes (`pane.rs`, `pane.html`), the Ideas companion (`companion.rs`, `app/companion/`) | Tauri windows | Browser tabs (`window.open` to a route). Both are already separate pages over the same door. Cross-window cycling (⌘\`) becomes the browser's own tab switching. |
| Quit guard (`quitguard.rs`: refuse ⌘Q while a pop-out has live work) | macOS `applicationShouldTerminate:` | Nothing to guard: closing a tab ends no work on the VM. A `beforeunload` prompt only for an unsent draft. |
| Native dialogs (`@tauri-apps/plugin-dialog`, `open` in `App.tsx`, `ProfilesPanel`) | pick a CLIENT path and hand it to a host command | A host-side picker: a modal over `list_dir` (already an engine row) that browses the VM's tree. Uploads that today come from a client path (chat attachments) use `<input type=file>` and the existing attachment upload rows. |
| Opener: `openPath`, `revealItemInDir` (`DocsPane`, `FilesPane`, `TerminalPane`, …) | open a HOST path in a Mac app | The in-app Files pane and the CodeMirror editor (`app/src/doc/editor.ts`) open it in the page. `revealItemInDir` becomes "show in Files". |
| Opener: `openUrl` | system browser | `window.open(url, "_blank", "noopener")`. |
| `open_editor` / `detect_editors` (`ClientLocal`, `crates/worktrees-api/src/editors.rs` scans `/Applications`) | launch VS Code, Zed… on the Mac | A `vscode://vscode-remote/ssh-remote+<vm>/<path>` (or Cursor's, Zed's) link built from the place's path, for a client editor attached over Tailscale SSH; the in-app editor otherwise. The list of editors becomes a setting, not a scan. |
| `open_terminal` (`ClientLocal`) | Terminal.app / iTerm at a path | The in-app dock shell (`shell_open`) is the terminal. An `ssh://` link for a client terminal. |
| `copy_text` (`ClientLocal`) | NSPasteboard | `navigator.clipboard.writeText`, which needs the secure context §1.2 provides and a user gesture. |
| `set_zoom` (`ClientLocal`, WKWebView page zoom) | ⌘+/⌘− | The browser's own zoom, which, like page zoom, reaches the terminal's ResizeObserver refit. The app stops binding ⌘+/⌘−. The persisted step table goes away for this door. |
| Notifications (`tauri-plugin-notification`, `app/src/notifyhost.ts`) | macOS Notification Center | The Web Notifications API while a tab is open (`notifyhost.ts` already guards "a window that cannot notify"). When NO tab is open: Web Push with VAPID from serve, beside the APNs sender in `serve/push/` (a second transport in the same delivery plan), or the iOS app's existing APNs path. Web Push is a later slice; the iOS app covers the gap first. |
| The updater (`tauri-plugin-updater`, `install_app_version`, `plugin-process` relaunch) | updates the .app bundle | The frontend ships INSIDE the CLI release (§7.2). Updating the CLI on the VM (`update_cli`, a console row behind step-up) and restarting the serve unit updates the page; the page sees the version change on reconnect and reloads. `install_app_version` is refused by `webDoor` in words. |
| Keychain and Mac-only secrets | Claude's OAuth token in the login keychain (`claude_usage.rs:165`); profiles' keychain service names (`profile.rs`); the remote door's device key file (Phase 2 §2.1) | On Linux, Claude keeps its token in `~/.claude/.credentials.json` (or `$CLAUDE_CONFIG_DIR/.credentials.json`), and `claude_usage.rs::credentials_file_token` already reads it, `O_NOFOLLOW`, refusing anything wider than 0600 (§6, S6 measures it). A profile's credentials are a file in its own config dir, removed with it. The browser holds no key file at all: its key is the passkey. |
| Keep awake (`keepawake.rs`: IOKit on macOS, `systemd-inhibit` on Linux) | stop the Mac sleeping during work | A cloud VM does not sleep. Hide the control when the host is a server (a `host_kind` fact serve reports). |
| macOS privacy / TCC (`macprivacy.rs`) | explain an EPERM from TCC | Not applicable on Linux; already keyed on the platform. |
| Docs viewer (`open_docs_viewer`, its own loopback port, `docserver.rs`) | opens a loopback URL in the system browser | Proxied under the web origin (`/docs/<route>`) by the web listener, so it inherits the session and the CSP; or a second Serve mapping. Gap 7 of Phase 2 named the same problem for the remote door. Spike S8. |
| Writing Tools crash workaround, WKWebView quirks, `__TAURI_INTERNALS__` | wry-specific | Gone. The browser quirks replace them: the frontend has been driven in Chromium and WebKit by Playwright all along, so this is known ground. |
| App's own `ui-state.json` on the host | whole-blob, page-owned | Unchanged in shape. The page is the only writer, the file lives in the VM's config dir. Per-device view state goes the remote door's way (`remote-ui-state.json`) if the owner uses more than one browser and wants them apart (§8 Q6). |

---

## 3. The VM

### 3.1 Sizing

The VM runs, at once: several Claude Code and Codex sessions (the owner's
working limit is about ten lanes), each a Node process, plus tmux; serve
itself; and Rust builds and the test gates of this repository, which are the
heaviest thing on it. Rules of thumb from this repo, not a benchmark:

- **CPU:** `cargo build --release -p worktrees-cli` and the workspace tests
  are what make a lane wait. Builds run one at a time through `worktrees run
  --slot gate`, so one build should have the whole machine: **8 dedicated
  vCPU**. Shared vCPU is cheaper and much less predictable under a sustained
  link step.
- **RAM:** an agent's Node process plus its MCP children is a few hundred MB
  each; ten lanes is several GB. A linking Rust build with the app crate and
  its WebKit-free deps peaks in the GBs. **32 GB** leaves room for both; 16
  GB is the floor and will swap during a gate with ten lanes up.
- **Disk:** every place has its own `target/` (several GB each in this
  repo) and its own `node_modules`. Ten places is 100 GB+ before caches.
  **320 GB** (a 240 GB system disk plus a volume, where the plan's disk is
  smaller), with the targets swept by `cargo clean` at close-out.
- **Network:** light. Terminal bytes and agent traffic; git; crate and npm
  downloads. 1 TB/month is plenty.

Measure, then resize (spike S9): `guard` and `slots` read Linux's
`/proc/meminfo` and `available_parallelism` already (`guard.rs:201`,
`slots.rs:272`), so the launch guards will report the machine they are on.

### 3.2 The bootstrap (cloud-init)

Provider-agnostic: every provider in §4 takes a cloud-init `user-data` file
on Ubuntu 24.04 LTS. The Tailscale auth key is the only secret, and it is a
**one-use, pre-approved, non-ephemeral key, tagged nothing** (an untagged
node is owned by the owner's login, which §1.3 requires), passed as user data
and expiring in an hour. The agents' credentials are NOT in it: they are made
on the VM afterwards (§3.4).

```yaml
#cloud-config
# web-edition VM bootstrap. Ubuntu 24.04 LTS, any provider.
# Replace <TS_AUTHKEY> (one-use, 1 h expiry) and <OWNER> (the Linux user).
users:
  - name: <OWNER>
    shell: /bin/bash
    groups: [sudo]
    sudo: "ALL=(ALL) NOPASSWD:ALL"   # remove after first login if preferred
    lock_passwd: true
package_update: true
package_upgrade: true
packages:
  [git, tmux, curl, ca-certificates, build-essential, pkg-config,
   libssl-dev, jq, unzip, zsh, ripgrep, fd-find, unattended-upgrades]
write_files:
  - path: /etc/sysctl.d/90-worktrees.conf
    content: |
      fs.inotify.max_user_watches = 1048576
      fs.inotify.max_user_instances = 1024
runcmd:
  # Tailscale: join the tailnet, Tailscale SSH on, nothing public.
  - curl -fsSL https://tailscale.com/install.sh | sh
  - tailscale up --authkey=<TS_AUTHKEY> --ssh --hostname=wt
  - tailscale set --operator=<OWNER>
  # Close everything inbound at the host too (the provider's firewall is the
  # first line; this is the second). tailscale0 and loopback only.
  - ufw default deny incoming
  - ufw allow in on tailscale0
  - ufw --force enable
  # gh, from GitHub's apt repository.
  - curl -fsSL https://cli.github.com/packages/githubcli-archive-keyring.gpg -o /usr/share/keyrings/githubcli-archive-keyring.gpg
  - echo "deb [signed-by=/usr/share/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main" > /etc/apt/sources.list.d/github-cli.list
  - apt-get update && apt-get install -y gh
  # Everything else as the owner.
  - sudo -iu <OWNER> bash -lc 'curl -fsSL https://sh.rustup.rs | sh -s -- -y'
  - sudo -iu <OWNER> bash -lc 'curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/master/install.sh | bash'
  - sudo -iu <OWNER> bash -lc '. ~/.nvm/nvm.sh && nvm install 22 && corepack enable'
  - sudo -iu <OWNER> bash -lc 'curl -fsSL https://claude.ai/install.sh | bash'
  - sudo -iu <OWNER> bash -lc '. ~/.nvm/nvm.sh && npm install -g @openai/codex'
  - sudo -iu <OWNER> bash -lc 'curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/main/install.sh | bash'
  # User units survive logout.
  - loginctl enable-linger <OWNER>
  - sudo -iu <OWNER> bash -lc 'mkdir -p ~/.config/systemd/user'
```

Notes on what it deliberately does not do:

- **No secret but the auth key.** No GitHub token, no Anthropic or OpenAI
  key, no `.p8`. Each is made or placed on the VM by the owner (§3.4).
- **The installers are piped from their vendors' own URLs**, as their docs
  say. A reproducible image (pinned versions, checksums) is a later step, and
  `install.sh` already pins worktrees' own version.
- **`--hostname=wt`** is short on purpose: the name lands in Certificate
  Transparency logs with the tailnet name (kb/1153), and it becomes the
  passkey RP ID, so it should be one the owner never wants to change.
- **Pinning the toolchain to the repo:** a fresh place still needs `nvm use`
  (`.nvmrc`) and `corepack pnpm install` in `app/`, and `git submodule update
  --init --recursive` for bats (AGENTS.md); that is per place, not per VM.

### 3.3 systemd units: serve, and tmux apart from it

**The trap this layout avoids:** with systemd's default `KillMode=
control-group`, stopping or restarting a unit kills every process in its
cgroup. If serve starts the tmux server (it does today, through `tmux::
tmux_launch`), the tmux server and every agent session are in serve's cgroup,
and `systemctl --user restart worktrees-serve` ends every session at once.
So tmux gets its own unit, and serve finds it rather than starting it.

`~/.config/systemd/user/tmux-server.service`:

```ini
[Unit]
Description=tmux server for worktrees sessions

[Service]
Type=forking
ExecStart=/usr/bin/tmux -N start-server ; set-option -g exit-empty off
ExecStop=/usr/bin/tmux kill-server
Restart=on-failure

[Install]
WantedBy=default.target
```

(`-N` is how worktrees calls tmux everywhere, AGENTS.md; `exit-empty off`
keeps the server alive with no session. `tmux -N start-server` refusing to
start a server is exactly what `-N` means, so the unit's first start needs
the plain form: spike S5 settles the exact `ExecStart`.)

`~/.config/systemd/user/worktrees-serve.service`:

```ini
[Unit]
Description=worktrees serve (engine, web listener)
Requires=tmux-server.service
After=tmux-server.service network-online.target tailscaled.service

[Service]
ExecStart=%h/.local/bin/worktrees serve
Restart=on-failure
RestartSec=2
# Belt and braces: even if serve starts a child that should outlive it,
# a restart signals serve alone.
KillMode=process
Environment=PATH=%h/.local/bin:%h/.cargo/bin:/usr/local/bin:/usr/bin:/bin

[Install]
WantedBy=default.target
```

Then, once: `systemctl --user enable --now tmux-server worktrees-serve`,
`worktrees serve web enable --login <owner's tailnet login>`, and
`tailscale serve --bg --https=443 http://127.0.0.1:<web port>` (`--bg` makes
the mapping persist across restarts; kb/1312 does not say so, the CLI
reference does, spike S1 confirms). Agents' PATH: an agent started in a tmux
pane gets the tmux server's environment, so the tmux unit carries the same
`Environment=PATH=…` plus nvm's node bin.

### 3.4 First sign-in, on the VM

From the web app's own dock terminal, after the first passkey:

1. `gh auth login` (device code: the browser on the client opens
   github.com/login/device). Then `gh auth setup-git`.
2. `claude`, then `/login`, which prints a URL to open on the client and
   accepts the code back in the terminal. Fallback: `claude setup-token` on
   the VM, which also prints a URL and takes a code.
3. `codex login --device-auth` where the build supports it (the plain
   `codex login` starts a localhost callback on the VM, which a client
   browser cannot reach; spike S7).
4. The APNs `.p8`, only if the iOS app is to be paired with the VM: copied
   by the owner over Tailscale SSH, never through the page.

---

## 4. Providers

Prices read 2026-12-21 from each provider's own page unless the row says
otherwise. Hetzner shows EUR excluding VAT and no date on its pages; AWS's
own pricing page shows no figures without its calculator, so AWS rows cite
an aggregator and say so.

| | Hetzner Cloud | AWS EC2 | DigitalOcean |
|---|---|---|---|
| Nearest locations to Colombia | Ashburn, VA (ASH); Hillsboro, OR (HIL). Nothing in Latin America. | **Bogotá Local Zone `us-east-1-bog-1a`, GA 2026-11-20**, C7i/M7i/R7i, gp3 EBS, a child of N. Virginia ([AWS announcement](https://aws.amazon.com/about-aws/whats-new/2026/11/aws-local-zone-bogota-colombia/)); N. Virginia `us-east-1`; São Paulo `sa-east-1`; Mexico Central `mx-central-1` (opt-in; [AWS regions](https://docs.aws.amazon.com/global-infrastructure/latest/regions/aws-regions.html)) | Atlanta ATL1, Richmond RIC1, New York NYC1-3, Toronto TOR1. Nothing in Latin America ([regional availability](https://docs.digitalocean.com/platform/regional-availability/), verified 2026-12-17) |
| 8 dedicated vCPU / 32 GB | **CCX33**, 240 GB NVMe: **€141.49/month** excl. VAT in ASH and HIL (€117.99 in Helsinki) ([general-purpose](https://www.hetzner.com/cloud/general-purpose)) | **m7i.2xlarge** (8 vCPU / 32 GiB): **$0.4032/h ≈ $294/month** in us-east-1 ([Vantage](https://instances.vantage.sh/aws/ec2/m7i.2xlarge), "Updated 12/21/2026"); **$0.6426/h ≈ $469/month** in São Paulo ([DoiT](https://www.doit.com/compute/spot/sa-east-1/m7i.2xlarge), undated); **Bogotá: not published** — Local Zone prices "will have different prices than in the parent region" ([Local Zones pricing](https://aws.amazon.com/about-aws/global-infrastructure/localzones/pricing/)) and must be read from the Pricing API or calculator on the day. Plus EBS (320 GB gp3) and egress. | **General Purpose g-8vcpu-32gb**, 100 GB: **$252/month** ([droplet pricing](https://www.digitalocean.com/pricing/droplets)). ATL1 and RIC1 offer only Premium Intel for this family, whose price the page did not yield. |
| 8 vCPU / 16 GB (the floor) | CPX41 (shared AMD), 240 GB: €120.99/month in ASH/HIL ([regular-performance](https://www.hetzner.com/cloud/regular-performance)) | c7i.2xlarge (8 vCPU / 16 GiB): $0.357/h ≈ $261/month in us-east-1 (Vantage) | CPU-Optimized c-8, 100 GB: $168/month (regular CPU, not orderable in ATL1) |
| Billing | Hourly, capped monthly. The June 2026 increase applies to new servers and resizes only. | Per second; Savings Plans cut roughly a third for a one-year commitment (not priced here) | Per second since 2026-01-01, capped monthly |
| Traffic included | "at least 1 TB" in the US, €1/TB beyond | None; egress billed per GB | 6 TB on the 8-vCPU plans |
| Caveats read on the day | **Every product card, the US ones included, showed "This product is currently unavailable. Please check back later."** Prices rose in April and again in June 2026 (CCX up to +173%; secondary sources, e.g. [northflank](https://northflank.com/blog/hetzner-cloud-server-price-increases)). | Local Zones need opting in, and a VPC in the parent region. Fewer services than a region. | No dedicated-CPU plan with 32 GB at the regular price in the Southeast. |

**Latency.** For a browser terminal, round-trip time is what the owner
feels on every keystroke, and nothing on the day measured it from Colombia.
What is known: the Bogotá Local Zone is in the same city as Colombia's main
exchange points; every other option is in the United States; São Paulo is
farther than Virginia in network terms for most Colombian routes, which
reach Brazil through Miami (public RTT tables show Ashburn → São Paulo at
about 101 ms and Miami → São Paulo at 130–141 ms, [hatsnet](https://hatsnet.io/docs/network/latency/regions/north-america-to-south-america),
a modelled dataset; no Bogotá pair was published). Ashburn ↔ Miami is about
28 ms on the same tables. **Spike S9** measures it properly, from the
owner's own connection, before any account is opened: each provider runs
public test endpoints in these locations (Hetzner's `ash-speed` and
`hil-speed` hosts, DigitalOcean's `speedtest-atl1`/`-nyc1` hosts, AWS's
per-region EC2 endpoints), so `ping` and `mtr` from the client machine give
the number for free. Tailscale adds nothing on a direct path and a relay hop
when it falls back to DERP (spike S3).

**Recommendation: Hetzner CCX33 in Ashburn**, if S9 shows a round trip the
owner is comfortable typing over (my guess at the threshold: under ~80 ms)
and Hetzner can actually provision one on the day. It is half the price of
the AWS equivalent, has dedicated vCPUs, and its plan and disk are fixed and
simple. **If Ashburn is too slow, AWS's Bogotá Local Zone** is the only
in-country option of the three, at roughly twice the cost (the exact figure
is S9's other half). DigitalOcean does not win on either axis: no Latin
American region and no dedicated 32 GB plan in the Southeast at a published
price. The choice is the owner's (§8 Q1).

---

## 5. What stays true from Phase 2, on the VM

So that nobody reads "web edition" as "Phase 2 relaxed":

- The dispatch table, its capabilities and objects, the resolver, `Ctx::
  scoped`, the audit log and its chain, the budgets, the path classes, the
  provenance stamps and every agent rule in AGENTS.md apply to a web session
  as to any caller. The only new caller class is §1.5's `web_console`.
- The loopback listener still runs (the CLI and tests use it) with its rule
  set unchanged, plus §1.7's refusal of proxy headers.
- Host policy (`host-policy.json`) decides what agents may do on their own.
  On an always-on VM that matters more, not less: an unattended lane in Codex
  `full` mode is a shell nobody is watching.

---

## 6. Spikes

Each is a measurement, done before the slice that depends on it, recorded in
the slice's PR with the version it was measured on. "Linux" means the VM's
Ubuntu 24.04 unless it says otherwise. Spikes S4–S8 can run in Docker or a
Parallels Linux VM before any cloud account exists; S1–S3 and S9 need a
tailnet node, which can be any Linux box the owner already has on the
tailnet.

| # | Question | How | Blocks |
|---|---|---|---|
| S1 | Does Tailscale Serve proxy a WebSocket upgrade, and hold one open for hours with terminal traffic? Does `--bg` persist across a tailscaled restart and a reboot? | A trivial echo server behind `tailscale serve --bg`; a browser holding a socket overnight; reboot | §1.2, everything |
| S2 | Does Serve set `X-Forwarded-For` (or any header naming the peer's tailnet address)? Exact LocalAPI path and query for whois (`/localapi/v0/whois?addr=` vs `?ip=`), and who may use the socket (`--operator`) | Log every header the backend sees; `curl --unix-socket /var/run/tailscale/tailscaled.sock` | §1.3; if no, §1.3b |
| S3 | Direct WireGuard path from the owner's client to the VM with a CLOSED security group, or a DERP relay? Which relay, at what RTT? | `tailscale ping --verbose`, `tailscale netcheck` from both ends | §4 latency |
| S4 | Passkeys on `<vm>.<tailnet>.ts.net`: create and get in Safari, Chrome and Firefox on the owner's client, with the platform authenticator and a phone. Does a self-signed origin refuse WebAuthn (for §1.8's table)? | A static page served through S1's setup | §1.4 |
| S5 | systemd: does a serve restart leave the tmux server and every pane alive with the units of §3.3? Exact `ExecStart` for a server `-N` will not start; whether `tmux_launch` finds the unit's server and starts no second one | Docker with systemd, or the VM | §3.3 |
| S6 | **Plan usage and launch guards from Linux credentials.** Does Claude Code on Linux write `~/.claude/.credentials.json` at 0600 with `claudeAiOauth.accessToken`, so `claude_usage::credentials_file_token` reads it? Does `quota.rs`'s gate then work? Codex (`codex_usage.rs`, `CODEX_HOME`/`~/.codex`) and kimi (`kimi_usage.rs`) read from `$HOME` already; confirm against a logged-in Linux install. Do `guard`'s memory figures (MemAvailable) and `slots`' core count (`available_parallelism`, which counts SMT threads where macOS counts performance cores, `slots.rs:263`) give sensible defaults on 8 vCPU? | Log in each agent on a Linux box; `worktrees slots`, `worktrees doctor`; a `create_worktree` that the gate should refuse with the probe file | quota, guard |
| S7 | Agent sign-in from a browser terminal: `claude` `/login`, `claude setup-token`, `codex login` (device auth or not), `gh auth login`. Any that needs a localhost callback the client cannot reach? | On the VM through S1's page | §3.4 |
| S8 | Docs viewer under the web origin: proxy `docserver` under `/docs/`, or a second Serve mapping? Its `Host`/`Origin` rules (`docserver::origin_ok`) against a proxied request | Read `docserver.rs`, try both | §2 |
| S9 | Latency from the owner's connection to each candidate (Ashburn, Hillsboro, Atlanta, New York, N. Virginia, Bogotá Local Zone, São Paulo), and the Bogotá Local Zone's m7i.2xlarge price on the day | `ping`/`mtr` to each provider's public test hosts; the AWS Pricing API | §4 |
| S10 | Everything else in the repo that assumes macOS. Read on the base for this draft: `editors.rs` scans `/Applications`; `keepawake.rs` and `macprivacy.rs` are platform-gated already; `diskusage.rs`'s APFS clone accounting (`clone_info`) is `None` off macOS, so disk numbers count clones twice where Linux has reflinks (ext4 has none); `hostenv::default_config_dir` moves the config dir to `~/.config/net.casadelvalle.worktrees` (fine, but every doc that names `~/Library/Application Support` is Mac-only); `profile.rs`'s keychain service names have no Linux meaning; the Claude screen fixtures were all captured on macOS terminals (`claude-screen/2.1.*`), and the prompt readers key on exact rows, so a capture under the VM's tmux and a browser xterm is needed; `AGENTS.md`'s tmux socket-length and `codesign` notes are Mac-only. The bats suite and `cargo test` already run on Ubuntu in CI, which is the strongest evidence the core is portable. | Run the gates on the VM; recapture two or three prompt fixtures through the web terminal | §7 slice 6 |

---

## 7. The switch and the order of work

### 7.1 The switch

**`worktrees serve web`**, with `enable --login <tailnet login>`, `disable`,
`status`, `enroll`, `sessions` and `revoke <id>`, plus console rows
`web_enable`/`web_disable`/`web_status` beside `remote_enable` and friends.
The state is `<config_dir>/serve-web.json` (0600, strict, like
`serve-remote.json`): `{on, login, host, port}`. **Off by default**, and off
means the web port is not bound at all. Disabling keeps the record, so the
next enable reuses the port and the passkeys stay valid.

It is host state, not a beta flag: `BETA_FEATURES` (`app/src/beta.ts`) is
for features a page shows, and this one decides whether a listener exists.
The page needs no flag of its own: `webDoor` exists only in the bundle serve
hands out on the web port.

### 7.2 The order of the build

Each slice is a PR on `main`, gated like every other, the macOS app shipping
from the same `main` throughout.

0. **Spikes S1–S10** (§6), as notes in the slices that need them. S1, S2
   and S9 first: they decide §1.3 vs §1.3b and the provider.
1. **The web listener, refusing everything.** A third listener behind the
   switch, `serve-web.json`, the rule set of §1.7 as pure functions with
   their tests, and the loopback listener's proxy-header refusal. It answers
   nothing yet. CI witness: it binds loopback only and refuses every request.
2. **The frontend, served.** The release builds `app/dist` and ships it in
   the CLI's tarball (or embedded), and the web listener serves it with the
   CSP. `webDoor` in `ipc.ts`, held by `engine-route-check.mjs` and
   `transport-check.mjs`.
3. **Tailnet identity.** The LocalAPI whois client over the unix socket, the
   header comparison, the allow list; a fake LocalAPI for tests; each check
   shown red first.
4. **Passkeys.** `webauthn-rs`, enrollment from the console with a
   comparison code, sign-in, the `__Host-` session cookie, handshake v1 keyed
   by the session secret, revocation, audit records. Passkeys as devices in
   `devices.json`.
5. **The web console and step-up.** `Caller::web_console()`, console rows
   reachable, step-up by passkey assertion through `stepup.rs`'s rows, and
   the audit of every web act.
6. **The browser replacements** of §2, one row or a few per PR: dialogs and
   the host picker, clipboard, zoom, notifications (Web Notifications), tabs
   for pop-outs and the companion, the editor links, the docs viewer, the
   update-and-reload path.
7. **The VM in the repo.** `deploy/vm/cloud-init.yaml` and the two systemd
   units (§3), a `docs/web-edition-setup.md` that a person follows end to
   end, and a manual-checks doc in the style of `docs/codex-manual-checks.md`
   for what no CI runner can do (a real tailnet, a real passkey).
8. **Living on it.** The owner works on the VM for a stretch (two weeks, §8
   Q7) with the Mac app as the fallback. Exit criteria: every item of §2
   works or is consciously dropped; no session lost to a serve restart; the
   audit log shows no unexplained refusal; S6's usage meters read on Linux.
9. **Web Push** (VAPID, a second transport in `serve/push/`), if the iOS app
   does not already cover "a lane is waiting" well enough.

### 7.3 What comes last

Only after step 8's exit criteria hold, and each as its own decision:

- **Removals.** Stop building the macOS and Linux app bundles in
  `release.yml` (the CLI and its embedded frontend keep shipping), then
  delete `app/src-tauri` and the Tauri-only checks, and retire the doors and
  rows only it used (`engineDoor`, `ClientLocal`'s Tauri implementations, the
  quit guard, the menu). The `ui-state.json` keys it alone read stay in the
  blob, per AGENTS.md's downgrade rule. Phase 2's mTLS remote listener stays:
  the iOS app uses it.
- **The rebrand, as a pure rename.** One PR that changes names and nothing
  else, so a review can check it mechanically and a bisect never lands in
  it. What it must not change: the config dir's identifier
  (`hostenv::APP_IDENT`, `net.casadelvalle.worktrees`), `devices.json`'s and
  `serve-web.json`'s locations, the passkeys' RP ID and the audit log's chain,
  each of which a rename would silently orphan. If any of those must move,
  that is a migration with its own PR, before the rename.

---

## 8. Open questions for the owner

1. **Provider.** Hetzner CCX33 Ashburn (cheapest, US) or AWS Bogotá Local
   Zone (in-country, about twice the price), decided after S9's latency
   numbers? Or another provider not compared here?
2. **§1.3 or §1.3b.** If Tailscale Serve does not name the peer (S2), is
   serve owning its own TLS on the tailnet address acceptable? (Recommended:
   yes.)
3. **Step-up scope.** A fresh passkey touch for console rows only, or also
   for every drive-class act (launch, answer, instruct, open a shell), at a
   touch per five minutes of driving?
4. **Session lengths.** 12 hours absolute and 1 hour idle, or other numbers?
5. **The build approach.** On `main` behind `serve web` (recommended), as
   Phase 2 was. Confirm.
6. **Several browsers.** Share one view state (`ui-state.json` on the VM), or
   keep each browser's apart as the remote door does?
7. **The living-on-it period** before removals: how long, and what would make
   you go back to the Mac app?
8. **Cloudflare Access as a fallback** for a client that cannot run
   Tailscale: wanted at all?
9. **The rebrand:** what is the new name, and does the config dir's
   identifier keep the old one (recommended) or migrate?
