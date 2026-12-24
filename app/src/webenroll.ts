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
