//! The sign-in paths of the listener: what a stranger on the internet can
//! reach besides `/mcp`. They answer to the public name alone, and with the
//! door shut they say only that it is.

use hyper::header::{self, HeaderName, HeaderValue};
use hyper::StatusCode;
use serde_json::{json, Value};
use worktrees_core::authz::Capability;

use super::super::web::webauthn::{b64url, unb64url};
use super::http::{refuse, respond, Answer};
use super::oauth::{self, form, No, Offer};
use super::Host;

const HTML: &str = include_str!("page/approve.html");
const JS: &str = include_str!("page/approve.js");
const CSS: &str = include_str!("page/approve.css");
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Where the listener is on the internet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Front {
    /// The host's ts.net name, which is also its passkeys' RP ID.
    pub name: String,
    pub port: u16,
}

impl Front {
    pub fn host(&self) -> String {
        if self.port == 443 { self.name.clone() } else { format!("{}:{}", self.name, self.port) }
    }
    /// The issuer, and the origin of the page.
    pub fn base(&self) -> String {
        format!("https://{}", self.host())
    }
}

/// The path of a request to the public name, its method and its body kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    ResourceDoc,
    ServerDoc,
    Register,
    Authorize,
    Js,
    Css,
    Begin,
    Finish,
    Token,
}

pub fn route(path: &str) -> Option<Route> {
    Some(match path {
        "/.well-known/oauth-protected-resource" | "/.well-known/oauth-protected-resource/mcp" => Route::ResourceDoc,
        "/.well-known/oauth-authorization-server" => Route::ServerDoc,
        "/oauth/register" => Route::Register,
        "/oauth/authorize" => Route::Authorize,
        "/oauth/approve.js" => Route::Js,
        "/oauth/approve.css" => Route::Css,
        "/oauth/approve/begin" => Route::Begin,
        "/oauth/approve/finish" => Route::Finish,
        "/oauth/token" => Route::Token,
        _ => return None,
    })
}

impl Route {
    pub fn posts(self) -> bool {
        matches!(self, Route::Register | Route::Begin | Route::Finish | Route::Token)
    }
    /// Sent by our own page, so it carries our origin; nothing else may.
    pub fn from_page(self) -> bool {
        matches!(self, Route::Begin | Route::Finish)
    }
    pub fn content_type(self) -> &'static str {
        if self == Route::Token { "application/x-www-form-urlencoded" } else { "application/json" }
    }
}

/// An answer the page or the browser reads.
fn file(status: StatusCode, ctype: &'static str, body: String) -> Answer {
    let mut r = respond(status, body);
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(HeaderName::from_static("cross-origin-opener-policy"), HeaderValue::from_static("same-origin"));
    r
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn page(status: StatusCode, body: &str) -> Answer {
    file(status, "text/html; charset=utf-8", HTML.replace("{{BODY}}", body))
}

/// What an offer lets a client do, in the owner's words. The console shows
/// the same lines, so what is signed is what was chosen.
pub fn words(o: &Offer) -> Vec<String> {
    let has = |c| o.grant.allows(c);
    let mut out = Vec::new();
    if has(Capability::Read) {
        out.push("See your projects, places, chats, ideas and plans, and read files in them".into());
    }
    if has(Capability::Write) {
        out.push("Organize them: notes, labels, workspaces, ideas and plans".into());
    }
    if has(Capability::Instruct) {
        out.push("Start lanes and chats, and write to agents. An agent runs commands on your computer, so this is close to giving it a shell".into());
    }
    if has(Capability::Answer) {
        out.push("Answer agents' questions and permission prompts for you".into());
    }
    if o.removes {
        out.push("Remove worktrees, ideas and workspaces".into());
    }
    out.push(match &o.grant.projects {
        worktrees_core::authz::Projects::All => "In every project, and those you add later".into(),
        worktrees_core::authz::Projects::Only(p) if p.len() == 1 => "In the one project you chose".into(),
        worktrees_core::authz::Projects::Only(p) => format!("In the {} projects you chose", p.len()),
    });
    out
}

fn approve_page(o: &Offer, p: &Value) -> String {
    let lines: String = words(o).iter().map(|l| format!("<li>{}</li>", esc(l))).collect();
    let said = p["said"].as_str().filter(|s| !s.is_empty()).map(|s| format!("It calls itself “{}”. ", esc(s))).unwrap_or_default();
    let whither = if p["local"] == true {
        "<p class=\"warn\">The answer goes to a program on the device you are using now, not to claude.ai. Go on only if you just started this from Claude Code on this device.</p>"
    } else {
        "<p class=\"dim\">The answer goes to claude.ai.</p>"
    };
    format!(
        "<h1>Let “{}” into this computer?</h1><p>{said}It will be able to:</p><ul>{lines}</ul>{whither}\
         <p class=\"dim\">Go on only if you started this yourself, in your own Claude account. A link somebody sent you would let them in instead.</p>\
         <button id=\"go\" type=\"button\" data-ask=\"{}\">Approve with a passkey</button><p id=\"said\" role=\"status\"></p><script src=\"/oauth/approve.js\"></script>",
        esc(&o.name),
        esc(p["ask"].as_str().unwrap_or("")),
    )
}

fn token_err(error: &str) -> Answer {
    respond(StatusCode::BAD_REQUEST, json!({ "error": error }).to_string())
}

/// One request to a sign-in path; its method, origin and content type are
/// checked already (`http::route`). Blocks on the passkey file.
pub fn answer(h: &Host, front: &Front, r: Route, query: &str, body: &[u8]) -> Answer {
    let (base, now) = (front.base(), super::clock::Moment::now());
    let object = || serde_json::from_slice::<Value>(body).ok().filter(Value::is_object);
    let ok = |v: Value| respond(StatusCode::OK, v.to_string());
    match r {
        Route::ResourceDoc => ok(oauth::resource_doc(&base)),
        Route::ServerDoc => ok(oauth::server_doc(&base)),
        Route::Js => file(StatusCode::OK, "text/javascript; charset=utf-8", JS.into()),
        Route::Css => file(StatusCode::OK, "text/css; charset=utf-8", CSS.into()),
        Route::Register => {
            let Some(v) = object() else { return token_err("invalid_client_metadata") };
            match h.desk.register(&v, now) {
                Ok(v) => respond(StatusCode::CREATED, v.to_string()),
                Err((error, why)) => {
                    let status = if error == "access_denied" { StatusCode::FORBIDDEN } else { StatusCode::BAD_REQUEST };
                    respond(status, json!({ "error": error, "error_description": why }).to_string())
                }
            }
        }
        Route::Authorize => {
            let Some(q) = form(query) else { return page(StatusCode::BAD_REQUEST, "<h1>That link is damaged</h1><p>Start again in Claude.</p>") };
            // The page shows the offer the ask was made of: read after it, and
            // `Desk::open` drops the ask if the offer changes.
            match h.desk.ask(&q, &base, |id| h.book.signed_in_as(id), now) {
                Ok((_, p)) => match h.desk.door(now) {
                    Some((o, _)) => page(StatusCode::OK, &approve_page(&o, &p)),
                    None => page(StatusCode::FORBIDDEN, &format!("<h1>Not now</h1><p>{}</p>", esc(&sentence(oauth::ERR_SHUT)))),
                },
                Err(No::Page(why)) => page(StatusCode::FORBIDDEN, &format!("<h1>Not now</h1><p>{}</p>", esc(&sentence(why)))),
                Err(No::Back(to)) => {
                    let mut r = file(StatusCode::FOUND, "text/plain; charset=utf-8", String::new());
                    match HeaderValue::from_str(&to) {
                        Ok(v) => r.headers_mut().insert(header::LOCATION, v),
                        Err(_) => return refuse(StatusCode::BAD_REQUEST, "refused"),
                    };
                    r
                }
            }
        }
        Route::Begin => {
            let Some(v) = object() else { return refuse(StatusCode::BAD_REQUEST, "refused") };
            // Which passkeys there are, and whether there are any, is not for
            // a stranger to ask: the browser offers the ones it holds.
            match h.desk.begin(v["ask"].as_str().unwrap_or(""), now) {
                Ok(d) => ok(json!({ "challenge": b64url(&d), "rp_id": front.name, "allow": [], "timeout_ms": 120_000 })),
                Err(e) => refuse(StatusCode::GONE, e),
            }
        }
        Route::Finish => {
            let Some(v) = object() else { return refuse(StatusCode::BAD_REQUEST, "refused") };
            let b = |k: &str| v[k].as_str().and_then(|s| unb64url(s).ok()).unwrap_or_default();
            let given = super::super::web::file::Assertion { credential: b("credential"), client_data: b("client_data_json"), auth_data: b("authenticator_data"), signature: b("signature") };
            let mut asked = false;
            // The browser says which challenge it signed; `finish` whether it
            // is ours, and `check` whether it is what was signed.
            let challenge = serde_json::from_slice::<Value>(&given.client_data).ok().and_then(|c| unb64url(c["challenge"].as_str()?).ok()).unwrap_or_default();
            let r = h.desk.finish(v["ask"].as_str().unwrap_or(""), &challenge, &base, now, || {
                asked = true;
                h.keys.check(&given, &challenge, &base, &front.name)
            });
            match r {
                Ok(to) => {
                    h.audit.mcp("approved", json!({}));
                    ok(json!({ "to": to }))
                }
                Err(e) if asked => {
                    // Why goes to the log: a stranger learns nothing of keys.
                    if h.desk.refused(now) {
                        h.audit.mcp("approve_refused", json!({ "why": e }));
                    }
                    refuse(StatusCode::UNAUTHORIZED, "that passkey was not accepted")
                }
                Err(e) => refuse(StatusCode::GONE, &e),
            }
        }
        Route::Token => {
            let Some(f) = std::str::from_utf8(body).ok().and_then(form) else { return token_err("invalid_request") };
            match h.token(&f, &base, now) {
                Ok(t) => ok(json!({ "access_token": t.access, "token_type": "Bearer", "expires_in": super::book::ACCESS_FOR, "refresh_token": t.refresh })),
                Err("temporarily_unavailable") => respond(StatusCode::SERVICE_UNAVAILABLE, json!({ "error": "temporarily_unavailable" }).to_string()),
                Err(e) => token_err(e),
            }
        }
    }
}

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    let first = c.next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{}.", c.as_str())
}

