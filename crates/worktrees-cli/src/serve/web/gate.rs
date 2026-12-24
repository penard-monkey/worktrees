//! The web listener's identity gate, as pure functions over strings
//! (`docs/proposals/web-edition.md` §1.3, §1.7) — the same shape as
//! `policy.rs`, so the tests live here.
//!
//! Every request, before anything else, answers three questions:
//!
//! 1. **Is it the name we serve?** `Host` is exactly the host's ts.net name
//!    (with `:<port>` unless the HTTPS port is 443), and a request that
//!    carries an `Origin` carries exactly ours. The WebSocket and every POST
//!    must carry it.
//! 2. **Did it come through Tailscale Serve, and from where?** Serve sets
//!    `X-Forwarded-For` to the peer's tailnet address and REPLACES any the
//!    client sent (measured, S2), so a lawful request has exactly one value,
//!    one address, and that address is a tailnet one. Anything else —
//!    missing, a list, a name — did not come through Serve as measured.
//! 3. **Who is that peer?** `tailscale whois` on the address — never the
//!    `Tailscale-User-Login` header alone, which anything able to connect to
//!    the loopback port could write. Allowed: the one login of
//!    `serve-web.json` on an untagged node, or this host's OWN node (a tagged
//!    host carries no user identity, so a browser on the host itself would
//!    otherwise be turned away; it still needs the passkey like any other).
//!    When Serve did send the header, it must agree with whois.
//!
//! **The gate is a FILTER, never a sign-in.** The listener is on 127.0.0.1,
//! and any process on this host can connect to it and write whatever
//! `X-Forwarded-For` it likes, naming the owner's own device; whois will
//! vouch for that address. So the gate only turns away what plainly did not
//! come from the owner's tailnet devices through Serve. What lets anyone in
//! is the passkey session (`session.rs`), required on every route but the
//! sign-in page itself, with NO bypass: not for this host's own node, not for
//! loopback, not for a request whose identity header and whois agree.

use std::net::IpAddr;

use super::tailscale::Whois;

/// What the gate was told about the listener.
pub struct Expect<'a> {
    /// The host's ts.net name, lower case, no trailing dot.
    pub name: &'a str,
    pub https_port: u16,
    /// The one login allowed in.
    pub login: &'a str,
    /// This host's own tailnet addresses.
    pub own_ips: &'a [IpAddr],
}

impl Expect<'_> {
    /// The `Host` a browser sends for our URL.
    pub fn host(&self) -> String {
        match self.https_port {
            443 => self.name.to_string(),
            p => format!("{}:{p}", self.name),
        }
    }

    /// Our origin, as a browser serializes it.
    pub fn origin(&self) -> String {
        format!("https://{}", self.host())
    }
}

/// Who got through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub addr: IpAddr,
    pub login: String,
    /// The request came from this host's own node.
    pub own_node: bool,
}

/// Why a request was refused: a short, fixed word for the log and the audit,
/// never an echo of what the request said.
pub type Why = &'static str;

/// Questions 1 and 2: the name, and the forwarded peer.
pub fn forwarded(host: Option<&str>, origin: Option<&str>, xff: Option<&str>, need_origin: bool, e: &Expect) -> Result<IpAddr, Why> {
    if host != Some(e.host().as_str()) {
        return Err("host");
    }
    match origin {
        Some(o) if o != e.origin() => return Err("origin"),
        None if need_origin => return Err("origin"),
        _ => {}
    }
    let xff = xff.ok_or("not through tailscale serve")?;
    if xff.contains(',') {
        return Err("forwarded twice");
    }
    let addr: IpAddr = xff.trim().parse().map_err(|_| "forwarded peer")?;
    if !tailnet_addr(addr) {
        return Err("forwarded peer is not a tailnet address");
    }
    Ok(addr)
}

/// Tailscale's address ranges: CGNAT `100.64.0.0/10` and its ULA
/// `fd7a:115c:a1e0::/48`.
pub fn tailnet_addr(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(v) => {
            let o = v.octets();
            o[0] == 100 && (64..128).contains(&o[1])
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
        }
    }
}

/// Question 3: whois's answer for `addr`, against the allow list. `header` is
/// Serve's `Tailscale-User-Login`, when it sent one.
pub fn identity(addr: IpAddr, who: &Whois, header: Option<&str>, e: &Expect) -> Result<Peer, Why> {
    if let Some(h) = header {
        if h != who.login {
            return Err("identity header disagrees with whois");
        }
    }
    let own_node = e.own_ips.contains(&addr);
    if own_node {
        return Ok(Peer { addr, login: who.login.clone(), own_node });
    }
    if who.tagged {
        return Err("a tagged node");
    }
    if who.login != e.login {
        return Err("not the allowed login");
    }
    Ok(Peer { addr, login: who.login.clone(), own_node })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: [IpAddr; 2] = [
        IpAddr::V4(std::net::Ipv4Addr::new(100, 118, 62, 78)),
        IpAddr::V6(std::net::Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0x9d01, 0x3ed1)),
    ];

    fn ex(port: u16) -> Expect<'static> {
        Expect { name: "host.tail0.ts.net", https_port: port, login: "owner@example.com", own_ips: &OWN }
    }

    fn who(login: &str, tagged: bool) -> Whois {
        Whois { login: login.into(), node: "n".into(), tagged }
    }

    #[test]
    fn the_name_and_the_origin_are_ours_exactly() {
        let e = ex(443);
        let ok = |h, o, need| forwarded(Some(h), o, Some("100.101.102.103"), need, &e);
        assert!(ok("host.tail0.ts.net", Some("https://host.tail0.ts.net"), true).is_ok());
        assert!(ok("host.tail0.ts.net", None, false).is_ok(), "a GET of the page carries no Origin");
        assert_eq!(ok("host.tail0.ts.net", None, true), Err("origin"), "the socket and a POST must");
        assert_eq!(ok("host.tail0.ts.net:443", None, false), Err("host"), "one spelling");
        assert_eq!(ok("evil.example", None, false), Err("host"));
        assert_eq!(ok("host.tail0.ts.net", Some("https://evil.example"), false), Err("origin"));
        assert_eq!(ok("host.tail0.ts.net", Some("http://host.tail0.ts.net"), false), Err("origin"));
        let e = ex(8471);
        assert!(forwarded(Some("host.tail0.ts.net:8471"), Some("https://host.tail0.ts.net:8471"), Some("100.101.102.103"), true, &e).is_ok());
        assert_eq!(forwarded(Some("host.tail0.ts.net"), None, Some("100.101.102.103"), false, &e), Err("host"));
    }

    #[test]
    fn the_peer_is_one_tailnet_address_that_serve_named() {
        let e = ex(443);
        let f = |x| forwarded(Some("host.tail0.ts.net"), None, x, false, &e);
        assert_eq!(f(None), Err("not through tailscale serve"));
        assert_eq!(f(Some("100.101.102.103, 6.6.6.6")), Err("forwarded twice"));
        assert_eq!(f(Some("host.example")), Err("forwarded peer"));
        assert_eq!(f(Some("192.168.1.5")), Err("forwarded peer is not a tailnet address"));
        assert_eq!(f(Some("127.0.0.1")), Err("forwarded peer is not a tailnet address"));
        assert!(f(Some("fd7a:115c:a1e0::3")).is_ok());
        assert!(f(Some("100.127.255.255")).is_ok());
        assert!(f(Some("100.128.0.1")).is_err(), "outside 100.64.0.0/10");
    }

    #[test]
    fn whois_decides_and_the_header_may_only_agree() {
        let e = ex(443);
        let mini: IpAddr = "100.101.102.103".parse().unwrap();
        assert!(identity(mini, &who("owner@example.com", false), None, &e).is_ok());
        assert!(identity(mini, &who("owner@example.com", false), Some("owner@example.com"), &e).is_ok());
        assert_eq!(identity(mini, &who("guest@example.com", false), None, &e), Err("not the allowed login"), "a shared-in guest");
        assert_eq!(identity(mini, &who("owner@example.com", true), None, &e), Err("a tagged node"), "a tagged node is nobody's");
        assert_eq!(
            identity(mini, &who("guest@example.com", false), Some("owner@example.com"), &e),
            Err("identity header disagrees with whois"),
            "a forged header loses to whois"
        );
        // This host itself: tagged, its pseudo-login, and still the host.
        let me = identity(OWN[0], &who("host.tail0.ts.net", true), None, &e).unwrap();
        assert!(me.own_node);
        assert!(identity(OWN[1], &who("host.tail0.ts.net", true), None, &e).unwrap().own_node);
    }
}
