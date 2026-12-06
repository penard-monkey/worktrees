//! Pane windows: a lane, a workspace chat or an idea popped out of `main` into
//! a window of its own (docs/proposals/ideas-in-main-window.md §4, step 6).
//!
//! Each is a second entry of main's own build, `app/pane.html`
//! (`app/src/pane/main.tsx`), which hosts the same workbench main draws for
//! ONE selection, with no nav and no left rail. Like the Ideas companion it is
//! one more loopback client of serve that never starts it (`neverStart`), and
//! it reads `ui-state.json` but never writes it: `main` owns that file whole.
//!
//! What is popped out lives HERE, in memory only (§4.3): a map from the window
//! label (`pane-<n>`, unique per process) to the selection key it shows
//! (`place:<repo>/<slug>`, `wschat:<ws>/<conv>`, `idea:<id>`). It is filled when a window is built
//! and emptied on `Destroyed`, so closing a pane window forgets that it was out
//! and a crash leaves nothing stale. Main hears every change as `pane:changed`
//! (sent to main alone) and asks `pane_windows` when it mounts.
//!
//! Its rights are `capabilities/pane.json` (`"windows": ["pane-*"]`, a glob:
//! tauri 2.11's authority resolves each entry as a `glob::Pattern`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

use crate::winstate::{self, Frame};

/// Every pane window's label starts with this, and `pane.json` names it.
pub const PREFIX: &str = "pane-";
/// The page, relative to the frontend's root, as `companion.rs`'s.
const PAGE: &str = "pane.html";
/// The default frame and the floor. Wider than the companion's: a lane's
/// centre and its dock side by side.
const SIZE: (f64, f64) = (1200.0, 800.0);
const MIN: (f64, f64) = (640.0, 420.0);
/// How far each further window with no frame of its own is moved, so two
/// opened in a row do not sit exactly on each other (§4.3).
const CASCADE: f64 = 24.0;
/// The longest key taken: a repo path and a slug, with room to spare.
const KEY_MAX: usize = 2048;

/// The event main hears for any change to the map (the map itself).
pub const CHANGED: &str = "pane:changed";
/// The event main hears for Dock to main (`Docked`), then selects it.
pub const DOCK: &str = "pane:dock";
/// The event main hears when a pane window asks main to show ANOTHER selection
/// (a link out of the window, §4.11): main selects it and comes forward.
pub const SHOW: &str = "pane:show";

/// label → key. A `static`, not Tauri state: the shim manages only the window
/// tracker, the Engine and the remote door (api-boundary-check.mjs).
static PANES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
/// label → the title of the document whose text can be saved nowhere (§4.9,
/// `pane_hold`). Only these closes are refused; every other is immediate.
static HELD: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
/// The event a held window hears when a close was refused, so it says why.
pub const HELD_EV: &str = "pane:held";
/// The longest hold reason kept (a document's title).
const HOLD_MAX: usize = 160;
/// The next label's number. Never reused within a process, so a late event
/// from a closed window can never be taken for a new one's.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// What a key names (§4.3): a place, `place:<repo>/<slug>` (the repo an
/// absolute path, the slug its last segment), or a workspace chat,
/// `wschat:<ws>/<conv>` (two ids). The page builds the key; the shim never
/// trusts it further than this, and uses it only as a map key and, for a
/// place, a window title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key<'a> {
    Place { repo: &'a str, slug: &'a str },
    WsChat { ws: &'a str, conv: &'a str },
    /// An idea (or a plan), `idea:<id>`.
    Idea { id: &'a str },
    /// A workspace's own view, `ws:<id>`: never popped out, only shown in
    /// main from a chat's window (its memory, a change, §4.11).
    Ws { id: &'a str },
}

/// An id inside a key: what the engine's ids are made of (ULIDs, and a
/// workspace's), with room to spare. Never a `/`, so the split is exact.
fn id_ok(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// What `key` names, or why it is refused.
pub fn parse_key(key: &str) -> Result<Key<'_>, String> {
    if key.len() > KEY_MAX || key.chars().any(char::is_control) {
        return Err("not a pane key".into());
    }
    if let Some(rest) = key.strip_prefix("place:") {
        let (repo, slug) = rest.rsplit_once('/').ok_or("not a place key")?;
        if !repo.starts_with('/') || slug.is_empty() {
            return Err("not a place key".into());
        }
        return Ok(Key::Place { repo, slug });
    }
    if let Some(rest) = key.strip_prefix("wschat:") {
        return match rest.split_once('/') {
            Some((ws, conv)) if id_ok(ws) && id_ok(conv) => Ok(Key::WsChat { ws, conv }),
            _ => Err("not a workspace chat key".into()),
        };
    }
    if let Some(id) = key.strip_prefix("idea:") {
        return if id_ok(id) { Ok(Key::Idea { id }) } else { Err("not an idea key".into()) };
    }
    if let Some(id) = key.strip_prefix("ws:") {
        return if id_ok(id) { Ok(Key::Ws { id }) } else { Err("not a workspace key".into()) };
    }
    Err("only a place, a workspace chat or an idea can pop out here".into())
}

/// A key a window may pop out: a place, a workspace chat or an idea, not a
/// workspace's own view.
pub fn poppable(key: &str) -> Result<(), String> {
    match parse_key(key)? {
        Key::Ws { .. } => Err("a workspace's view does not pop out".into()),
        _ => Ok(()),
    }
}

/// What a pane window asks main to show (`pane:show`, §4.11): a selection,
/// and for a workspace, the memory note or the change to open in it.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Show {
    pub key: String,
    pub memory: Option<String>,
    pub change: Option<String>,
}

/// `Show`, checked: the key parses; a note and a change only beside a
/// workspace key; the note a relative path inside the memory folder (no
/// `..`, no control character), the change a commit id.
pub fn show(key: &str, memory: Option<String>, change: Option<String>) -> Result<Show, String> {
    let ws = matches!(parse_key(key)?, Key::Ws { .. });
    if (memory.is_some() || change.is_some()) && !ws {
        return Err("only a workspace opens a note or a change".into());
    }
    if let Some(m) = memory.as_deref() {
        let ok = (1..=512).contains(&m.len()) && !m.starts_with('/') && !m.chars().any(char::is_control) && m.split('/').all(|c| !c.is_empty() && c != "..");
        if !ok {
            return Err(format!("not a memory note: {m:?}"));
        }
    }
    if let Some(c) = change.as_deref() {
        if !((4..=64).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err(format!("not a commit: {c:?}"));
        }
    }
    Ok(Show { key: key.to_string(), memory, change })
}

/// The longest window title main may give (a chat's title and its workspace).
const TITLE_MAX: usize = 160;

/// What a window asks of the pane map (lib.rs's `pane_*` commands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Open,
    Focus,
    Windows,
    /// Close the window holding a key.
    Close,
}

/// May `caller` ask it? Opening, focusing and reading the map are main's:
/// a pane window has no nav to pop out from or focus with. A pane window may
/// close ITSELF (its place went away, PaneHost's Close), and no other.
/// `own`: the key the caller's window holds, when it is a pane window.
pub fn may(caller: &str, ask: Ask, key: &str, own: Option<&str>) -> bool {
    caller == winstate::MAIN || (ask == Ask::Close && is_pane(caller) && own == Some(key))
}

/// `may` for the calling window, as an error a command can return.
pub fn check(caller: &str, ask: Ask, key: &str) -> Result<(), String> {
    let own = PANES.lock().unwrap().get(caller).cloned();
    if may(caller, ask, key, own.as_deref()) {
        Ok(())
    } else {
        Err(format!("{caller} may not ask {ask:?} of the pane windows"))
    }
}

/// The `window-state.json` slot a selection's pane window records under.
pub fn slot_of(key: &str) -> String {
    format!("{}{key}", winstate::PANE_SLOT)
}

/// Its kind's fallback slot: `pane-last:place`, `pane-last:wschat`, ….
pub fn last_of(key: &str) -> String {
    format!("pane-last:{}", key.split_once(':').map_or(key, |(k, _)| k))
}

/// The window's title for a key. A place's is `<slug> · <project folder>`,
/// from the key. Only main knows a chat's title, so it passes one (`given`),
/// taken as text: control characters dropped, trimmed, cut to `TITLE_MAX`.
pub fn title_of(key: &str, given: Option<&str>) -> String {
    let given = given.map(|t| t.chars().filter(|c| !c.is_control()).take(TITLE_MAX).collect::<String>().trim().to_string());
    match parse_key(key) {
        Ok(Key::Place { repo, slug }) => {
            let project = repo.trim_end_matches('/').rsplit('/').next().unwrap_or(repo);
            format!("{slug} · {project}")
        }
        Ok(Key::WsChat { .. }) => given.filter(|t| !t.is_empty()).unwrap_or_else(|| "Workspace chat".into()),
        Ok(Key::Idea { .. }) => given.filter(|t| !t.is_empty()).unwrap_or_else(|| "Idea".into()),
        Ok(Key::Ws { .. }) | Err(_) => "worktrees".into(),
    }
}

/// A pane window names itself again: an idea renamed while it is out. The
/// title passes through `title_of`, as at the open, so a place keeps its own.
pub fn retitle<R: Runtime>(app: &AppHandle<R>, label: &str, title: &str) -> Result<(), String> {
    if !is_pane(label) {
        return Err("only a pane window renames itself here".into());
    }
    let key = windows().get(label).cloned().ok_or("this window shows nothing")?;
    let w = app.get_webview_window(label).ok_or("no such window")?;
    w.set_title(&title_of(&key, Some(title))).map_err(|e| e.to_string())
}

/// The label of the window that holds `key`, if one does.
pub fn holder(map: &BTreeMap<String, String>, key: &str) -> Option<String> {
    map.iter().find(|(_, k)| k.as_str() == key).map(|(l, _)| l.clone())
}

/// Is `label` a pane window's?
pub fn is_pane(label: &str) -> bool {
    label.strip_prefix(PREFIX).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The map as it is now: label → key.
pub fn windows() -> BTreeMap<String, String> {
    PANES.lock().unwrap().clone()
}

/// The key the window `label` shows, if it is a pane window.
pub fn key_of(label: &str) -> Option<String> {
    PANES.lock().unwrap().get(label).cloned()
}

fn changed<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit_to(winstate::MAIN, CHANGED, windows());
}

fn focus<R: Runtime>(w: &tauri::WebviewWindow<R>) -> Result<(), String> {
    let _ = w.unminimize();
    let _ = w.show();
    w.set_focus().map_err(|e| e.to_string())
}

/// Bring the window holding `key` forward. False: none holds it.
pub fn focus_key<R: Runtime>(app: &AppHandle<R>, key: &str) -> Result<bool, String> {
    let label = holder(&PANES.lock().unwrap(), key);
    match label.and_then(|l| app.get_webview_window(&l)) {
        Some(w) => focus(&w).map(|()| true),
        None => Ok(false),
    }
}

/// Bring main forward, as `raise_window` does.
pub fn raise_main<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let w = app.get_webview_window(winstate::MAIN).ok_or("no main window")?;
    focus(&w)
}

/// Pop `key` out: focus the window that already holds it (one per selection,
/// §4.4), else build one. Answers the window's label.
pub fn open<R: Runtime>(app: &AppHandle<R>, key: &str, title: Option<&str>) -> Result<String, String> {
    poppable(key)?;
    if let Some(l) = holder(&PANES.lock().unwrap(), key) {
        if let Some(w) = app.get_webview_window(&l) {
            focus(&w)?;
            return Ok(l);
        }
    }
    let label = format!("{PREFIX}{}", NEXT.fetch_add(1, Ordering::Relaxed));
    // In the map BEFORE the page loads, so its first `pane_self` finds it.
    let open_before = {
        let mut m = PANES.lock().unwrap();
        let n = m.len();
        m.insert(label.clone(), key.to_string());
        n
    };
    let dev = if tauri::is_dev() { app.config().build.dev_url.clone() } else { None };
    let (nav, popup) = (app.clone(), app.clone());
    let built = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(PAGE.into()))
        .title(title_of(key, title))
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(MIN.0, MIN.1)
        // As tauri.conf.json sets for `main`: the page owns drag and drop.
        .disable_drag_drop_handler()
        .on_navigation(move |url| {
            let here = crate::companion::stays(url, dev.as_ref());
            if !here {
                crate::companion::outside(&nav, url);
            }
            here
        })
        .on_new_window(move |url, _| {
            crate::companion::outside(&popup, &url);
            NewWindowResponse::Deny
        })
        .build();
    let w = match built {
        Ok(w) => w,
        Err(e) => {
            PANES.lock().unwrap().remove(&label);
            crate::applog("error", &format!("pane: could not open {label}: {e}"));
            return Err(e.to_string());
        }
    };
    crate::applog("info", &format!("pane: opened {label}"));
    // Its own frame and full screen, else the last of its kind (§4.10), when
    // Restore window is on; with nothing to restore, beside main, cascaded past
    // the ones already open.
    let placed = match app.path().app_config_dir() {
        Ok(dir) => {
            let held: Vec<Frame> = windows().keys().filter(|l| **l != label).filter_map(|l| app.get_webview_window(l)).filter_map(|o| winstate::frame_of(&o)).collect();
            winstate::attach_pane(&w, &dir, winstate::enabled_in(&dir), MIN, &slot_of(key), &last_of(key), &held)
        }
        Err(e) => {
            crate::applog("warn", &format!("pane: no config dir, frame not kept: {e}"));
            false
        }
    };
    if !placed {
        if let Some(f) = app.get_webview_window(winstate::MAIN).and_then(|m| winstate::frame_of(&m)).and_then(|m| beside(m, &winstate::monitors(&w), open_before)) {
            // Beside main may hang off a small screen: all of it on the visible area.
            let f = winstate::fit(f, &winstate::work_areas(&w), MIN, winstate::bar(&w));
            let _ = w.set_position(LogicalPosition::new(f.x, f.y));
            let _ = w.set_size(LogicalSize::new(f.width, f.height));
        }
        winstate::settle(&w);
    }
    changed(app);
    Ok(label)
}

/// The companion's placement beside main (its size, until frames are kept), moved
/// `CASCADE` px down and right for each pane window already open.
pub fn beside(main: Frame, monitors: &[(f64, f64, f64, f64)], open_before: usize) -> Option<Frame> {
    let f = crate::companion::beside(main, monitors)?;
    let step = CASCADE * open_before as f64;
    Some(Frame { x: f.x + step, y: f.y + step, ..f })
}

/// A pane window holds itself (`why`: the document's title) while its text can
/// be saved nowhere, and lets go (`None`) when it can again (§4.9). Only a
/// pane window holds, and only itself.
pub fn hold(label: &str, why: Option<&str>) -> Result<(), String> {
    if !is_pane(label) {
        return Err("only a pane window holds its close".into());
    }
    let mut h = HELD.lock().unwrap();
    match why {
        Some(w) => {
            let w: String = w.chars().filter(|c| !c.is_control()).take(HOLD_MAX).collect();
            h.insert(label.to_string(), if w.trim().is_empty() { "A document".into() } else { w.trim().to_string() });
        }
        None => {
            h.remove(label);
        }
    }
    Ok(())
}

/// The first held window among `labels`, if any: what refuses a close.
pub fn held_among<'a>(held: &BTreeMap<String, String>, mut labels: impl Iterator<Item = &'a str>) -> Option<(String, String)> {
    labels.find_map(|l| held.get(l).map(|w| (l.to_string(), w.clone())))
}

/// The held window brought forward and told that a close was refused.
fn refuse<R: Runtime>(app: &AppHandle<R>, label: &str, why: &str) -> String {
    if let Some(w) = app.get_webview_window(label) {
        let _ = focus(&w);
    }
    let _ = app.emit_to(label, HELD_EV, why);
    crate::applog("info", &format!("pane: {label} kept open, its text is saved nowhere"));
    format!("“{why}” has text that is saved nowhere. Copy it or save it first.")
}

/// A close was asked of window `label` (its red button, ⌘W, or main's):
/// `true` when it must be refused. A pane refuses while IT is held; main
/// refuses while ANY pane is, because closing main destroys them all.
pub fn close_requested<R: Runtime>(app: &AppHandle<R>, label: &str) -> bool {
    let held = HELD.lock().unwrap().clone();
    let found = if label == winstate::MAIN { held_among(&held, held.keys().map(String::as_str)) } else { held_among(&held, std::iter::once(label)) };
    match found {
        Some((l, why)) => {
            refuse(app, &l, &why);
            true
        }
        None => false,
    }
}

/// The app is asked to quit: refused while any pane is held.
pub fn exit_requested<R: Runtime>(app: &AppHandle<R>) -> bool {
    close_requested(app, winstate::MAIN)
}

/// A pane window is gone: forget that its selection was out (§4.3 rule 3).
pub fn destroyed<R: Runtime>(app: &AppHandle<R>, label: &str) {
    HELD.lock().unwrap().remove(label);
    winstate::detach(app, label);
    if PANES.lock().unwrap().remove(label).is_some() {
        crate::applog("info", &format!("pane: closed {label}"));
        changed(app);
    }
}

/// Is `act` one main may be asked to run after a Dock: an act whose dialog
/// lives in main (`app/src/pane/keys.ts`'s `paneActOk`, the same shape).
pub fn act_ok(act: &str) -> bool {
    match act {
        "enter" | "remove" | "status" => true,
        _ => act
            .strip_prefix("open:")
            .or_else(|| act.strip_prefix("switch:"))
            .is_some_and(|h| (1..=16).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_lowercase())),
    }
}

/// What main hears on Dock: the key, and the act if one rides along.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Docked {
    pub key: String,
    pub act: Option<String>,
}

/// Dock to main (§4.5): main selects this window's selection, runs `act` if
/// one is given (an act whose dialog is main's), comes forward, and this
/// window closes.
pub fn dock<R: Runtime>(app: &AppHandle<R>, label: &str, act: Option<String>) -> Result<(), String> {
    let key = key_of(label).ok_or("not a pane window")?;
    if let Some(why) = HELD.lock().unwrap().get(label).cloned() {
        return Err(refuse(app, label, &why));
    }
    if let Some(a) = act.as_deref() {
        if !act_ok(a) {
            return Err(format!("not an act main runs: {a}"));
        }
    }
    app.emit_to(winstate::MAIN, DOCK, Docked { key, act }).map_err(|e| e.to_string())?;
    let _ = raise_main(app);
    if let Some(w) = app.get_webview_window(label) {
        w.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Close the window holding `key`, from main ("Bring it back" on main's card,
/// §4.6): main already shows the selection, so nothing is emitted but the
/// `pane:changed` its `Destroyed` sends. False: none holds it.
pub fn close_key<R: Runtime>(app: &AppHandle<R>, key: &str) -> Result<bool, String> {
    let label = holder(&PANES.lock().unwrap(), key);
    if let Some(l) = label.as_deref() {
        if let Some(why) = HELD.lock().unwrap().get(l).cloned() {
            return Err(refuse(app, l, &why));
        }
    }
    match label.and_then(|l| app.get_webview_window(&l)) {
        Some(w) => w.close().map(|()| true).map_err(|e| e.to_string()),
        None => Ok(false),
    }
}

/// `main` is gone: every pane window goes with it, so the app quits as it
/// always has when its window closes.
pub fn main_closed<R: Runtime>(app: &AppHandle<R>) {
    for label in windows().into_keys() {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.destroy();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_names_one_place_and_nothing_else() {
        assert_eq!(parse_key("place:/Users/me/repo/feat-x").unwrap(), Key::Place { repo: "/Users/me/repo", slug: "feat-x" });
        assert_eq!(parse_key("place:/r/(main)").unwrap(), Key::Place { repo: "/r", slug: "(main)" });
        assert_eq!(parse_key("wschat:01JWS/01JCONV").unwrap(), Key::WsChat { ws: "01JWS", conv: "01JCONV" });
        assert_eq!(parse_key("ws:01JWS").unwrap(), Key::Ws { id: "01JWS" });
        assert_eq!(parse_key("idea:01JIDEA").unwrap(), Key::Idea { id: "01JIDEA" });
        assert!(poppable("idea:01JIDEA").is_ok());
        assert!(parse_key("idea:").is_err() && parse_key("idea:a/b").is_err() && parse_key("idea:../x").is_err());
        assert!(poppable("place:/r/x").is_ok() && poppable("wschat:w/c").is_ok());
        assert!(poppable("ws:w").is_err(), "a workspace's view never pops out");
        assert!(parse_key("ws:").is_err() && parse_key("ws:a/b").is_err());
        for bad in ["", "place:", "place:/r/", "place:relative/x", "wschat:w", "wschat:/c", "wschat:w/", "wschat:w/c/d", "wschat:w/c d", "wschat:../c",
            "place:/r/x\n", "place:/r/\u{7}x"] {
            assert!(parse_key(bad).is_err(), "{bad:?}");
        }
        assert!(parse_key(&format!("place:/{}/x", "a".repeat(KEY_MAX))).is_err(), "too long");
    }

    #[test]
    fn a_link_out_names_a_note_or_a_change_only_for_a_workspace() {
        assert_eq!(show("ws:w", Some("notes/a.md".into()), None).unwrap().memory.as_deref(), Some("notes/a.md"));
        assert_eq!(show("ws:w", None, Some("abc123".into())).unwrap().change.as_deref(), Some("abc123"));
        assert!(show("place:/r/x", None, None).is_ok() && show("wschat:w/c", None, None).is_ok());
        assert!(show("place:/r/x", Some("MEMORY.md".into()), None).is_err(), "a note needs a workspace");
        assert!(show("wschat:w/c", None, Some("abc1".into())).is_err(), "a change needs a workspace");
        for bad in ["", "/etc/passwd", "../x.md", "notes/../../x", "notes//x", "a\nb"] {
            assert!(show("ws:w", Some(bad.into()), None).is_err(), "{bad:?}");
        }
        for bad in ["", "abc", "xyz123", "abc1234;rm", &"a".repeat(65)] {
            assert!(show("ws:w", None, Some(bad.into())).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_a_pane_holds_and_a_hold_names_what_refuses_a_close() {
        assert!(hold("main", Some("x")).is_err() && hold("ideas", Some("x")).is_err() && hold("pane-", Some("x")).is_err());
        hold("pane-901", Some("  Voice chat\u{7} ")).unwrap();
        hold("pane-902", Some(" ")).unwrap();
        let held = HELD.lock().unwrap().clone();
        assert_eq!(held.get("pane-901").map(String::as_str), Some("Voice chat"));
        assert_eq!(held.get("pane-902").map(String::as_str), Some("A document"));
        assert_eq!(held_among(&held, ["pane-1", "pane-901"].into_iter()), Some(("pane-901".into(), "Voice chat".into())));
        assert_eq!(held_among(&held, ["pane-1", "pane-2"].into_iter()), None, "an unheld pane closes at once");
        hold("pane-901", None).unwrap();
        hold("pane-902", None).unwrap();
        assert_eq!(held_among(&HELD.lock().unwrap(), ["pane-901", "pane-902"].into_iter()), None, "let go, it closes");
    }

    #[test]
    fn a_title_is_the_slug_and_its_project() {
        assert_eq!(title_of("place:/Users/me/worktrees/release-order", Some("ignored")), "release-order · worktrees");
        assert_eq!(title_of("nonsense", Some("x")), "worktrees");
        // A chat's title is main's, taken as text.
        assert_eq!(title_of("wschat:w/c", Some("  Release order · Q4\u{7}\n ")), "Release order · Q4");
        assert_eq!(title_of("wschat:w/c", Some(" \n")), "Workspace chat");
        assert_eq!(title_of("wschat:w/c", None), "Workspace chat");
        assert_eq!(title_of("idea:i", Some(" Voice chat ")), "Voice chat");
        assert_eq!(title_of("idea:i", None), "Idea");
        assert_eq!(title_of("wschat:w/c", Some(&"a".repeat(500))).len(), TITLE_MAX);
    }

    #[test]
    fn only_mains_own_acts_ride_a_dock() {
        for a in ["enter", "remove", "status", "open:claude", "switch:pi", "open:codex"] {
            assert!(act_ok(a), "{a}");
        }
        for a in ["", "close", "open:", "open:Claude", "switch:a-b", "open:claude;rm", "remove ", &format!("open:{}", "a".repeat(17))] {
            assert!(!act_ok(a), "{a:?}");
        }
    }

    #[test]
    fn labels_are_pane_and_a_number() {
        assert!(is_pane("pane-1") && is_pane("pane-42"));
        for l in ["main", "companion", "pane-", "pane-x", "panes-1", "pane-1a"] {
            assert!(!is_pane(l), "{l}");
        }
    }

    #[test]
    fn one_window_holds_a_selection() {
        let mut m = BTreeMap::new();
        m.insert("pane-1".to_string(), "place:/r/a".to_string());
        m.insert("pane-2".to_string(), "place:/r/b".to_string());
        assert_eq!(holder(&m, "place:/r/b").as_deref(), Some("pane-2"));
        assert_eq!(holder(&m, "place:/r/c"), None);
    }

    #[test]
    fn each_further_window_is_cascaded() {
        let mons = [(0.0, 0.0, 3840.0, 2160.0)];
        let main = Frame { x: 100.0, y: 80.0, width: 1200.0, height: 800.0 };
        let a = beside(main, &mons, 0).unwrap();
        let b = beside(main, &mons, 1).unwrap();
        assert_eq!((b.x - a.x, b.y - a.y), (CASCADE, CASCADE));
    }

    #[test]
    fn a_pane_records_under_its_selection_and_its_kind() {
        assert_eq!(slot_of("place:/r/x"), "pane:place:/r/x");
        assert_eq!(last_of("place:/r/x"), "pane-last:place");
        assert_eq!(last_of("wschat:w/c"), "pane-last:wschat");
        assert_eq!(last_of("idea:01J"), "pane-last:idea");
    }

    #[test]
    fn only_main_opens_focuses_and_reads_and_a_pane_closes_only_itself() {
        let k = "place:/r/x";
        for ask in [Ask::Open, Ask::Focus, Ask::Windows, Ask::Close] {
            assert!(may("main", ask, k, None), "main may {ask:?}");
            assert!(!may("companion", ask, k, None), "the companion may not {ask:?}");
        }
        for ask in [Ask::Open, Ask::Focus, Ask::Windows] {
            assert!(!may("pane-1", ask, k, Some(k)), "a pane may not {ask:?}");
        }
        assert!(may("pane-1", Ask::Close, k, Some(k)), "a pane closes itself");
        assert!(!may("pane-1", Ask::Close, "place:/r/y", Some(k)), "and no other");
        assert!(!may("pane-1", Ask::Close, k, None), "nor one it does not hold");
        assert!(!may("pane-x", Ask::Close, k, Some(k)), "nor a window that is not a pane");
    }
}
