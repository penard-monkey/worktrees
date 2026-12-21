//! The web edition's listener (`docs/proposals/web-edition.md`): the app
//! served to a browser over the tailnet, behind Tailscale Serve, a whois
//! check and a passkey. Off by default; on only by a console act
//! (`worktrees serve web enable`, or Settings → Web access).

pub mod file;
pub mod gate;
pub mod session;
pub mod tailscale;
pub mod webauthn;
