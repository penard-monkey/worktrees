// What Settings → Web access draws for an enrollment it issued. Import-free,
// so webenroll-check.mjs loads it as a data: module.

/** The enrollment as `web_status` reports it. */
export type EnrollStatus = { id: string; stage: string };

/**
 * `qr`: the link and its QR, still waiting for a browser. `claimed`: a browser
 * opened the link and is making its passkey. `ask`: its code is shown for
 * Allow or Deny. `none`: nothing of this enrollment is left to draw.
 *
 * `web_status` reports a new enrollment as `issued` from its first poll on, so
 * `issued` must keep the QR: reading any reported enrollment as "a browser
 * opened it" hid the link two seconds after it appeared (2026-12-21).
 */
export function enrollView(issuedId: string | null, reported: EnrollStatus | null): "qr" | "claimed" | "ask" | "none" {
  if (!issuedId) return "none";
  if (!reported || reported.id !== issuedId) return "qr";
  switch (reported.stage) {
    case "issued":
      return "qr";
    case "claimed":
      return "claimed";
    case "pending":
      return "ask";
    default:
      return "none";
  }
}

// ── the HTTPS port (Settings → Web access → Turn on…) ───────────────────────

/** The port offered when `taken` is refused: serve's default, or the one after
 *  it. Never 443, which Remote MCP needs for Claude's apps, nor 10000, the
 *  other port Tailscale Funnel could publish. */
export function otherPort(taken: number | null): number {
  return taken === 8443 ? 8444 : 8443;
}

/** A port as typed, or null: `web_enable` takes 1 to 65535. */
export function parsePort(text: string): number | null {
  const t = text.trim();
  if (!/^\d{1,5}$/.test(t)) return null;
  const n = Number(t);
  return n >= 1 && n <= 65535 ? n : null;
}

/** The HTTPS port a refusal says is someone else's (`tailscale::port_use`) or
 *  on the internet (`web/mod.rs`), or null: only these are answered by another
 *  port. */
export function portTaken(err: string | null): number | null {
  const m = err?.match(/^(?:Tailscale Serve already (?:maps|uses) )?HTTPS port (\d+) (?:to |for something else|is public)/);
  return m ? Number(m[1]) : null;
}
