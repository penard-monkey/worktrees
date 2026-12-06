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

/// Does the window showing `key` draw a find bar (⌘F, Edit → Find)? A lane and
/// an idea do; a workspace chat does not, so the menu greys Find there.
pub fn finds(key: Option<&str>) -> bool {
    !key.is_some_and(|k| matches!(parse_key(k), Ok(Key::WsChat { .. })))
}

/// A window in the map without building one (winmenu's tests).
#[cfg(test)]
pub fn put_for_test(label: &str, key: &str) {
    PANES.lock().unwrap().insert(label.into(), key.into());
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

/// Bring main forward, as `raise_window` does, and out of hiding.
pub fn raise_main<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let w = app.get_webview_window(winstate::MAIN).ok_or("no main window")?;
    // Cleared BEFORE the show, not on main's Focused event: Dock to main
    // raises main and then closes the pane, and that Destroyed can arrive
    // before the focus does, which would read as the last window gone.
    MAIN_HIDDEN.store(false, Ordering::SeqCst);
    let r = focus(&w);
    if r.is_ok() && WAS_FULL_SCREEN.swap(false, Ordering::SeqCst) {
        let _ = w.set_fullscreen(true);
    }
    if r.is_err() && !w.is_visible().unwrap_or(true) {
        // The show failed and main is still off screen: keep saying so, or
        // the last pane closing would leave an app with no window.
        MAIN_HIDDEN.store(true, Ordering::SeqCst);
    }
    r
}

// ── closing main while pop-outs are open (owner, 2026-12-06) ────────────────
// Pop-outs keep the app open: closing main while a pane window is open HIDES
// main rather than destroying it. Main stays alive, so it keeps owning
// ui-state.json and the engine's connection (serve's idle stop counts it).
// The Dock icon (macOS reopen), a pane's Main window and Dock to main show
// it again (`raise_main`). The app quits when the last window is gone: main
// hidden, no pane, and no Ideas window. The Ideas window does NOT keep main
// alive by itself: closing main with only it open closes both, as before.

/// Is main hidden by a close (not merely minimized)?
static MAIN_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Main was full screen when its close hid it: it comes back full screen.
static WAS_FULL_SCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Does closing main hide it, given how many pane windows are open?
pub fn main_close_hides(panes_open: usize) -> bool {
    panes_open > 0
}

/// After a window went: is it the last one, so the app quits? `main_visible`
/// is the window's own answer: `MAIN_HIDDEN` is a copy of that fact, and a
/// main on screen is never "gone", whatever the copy says (Dock to main's
/// queued show landing after main's own close hid it).
pub fn last_window_gone(main_hidden: bool, main_visible: bool, panes_left: usize, companion_open: bool) -> bool {
    main_hidden && !main_visible && panes_left == 0 && !companion_open
}

/// Does a Dock click show main? When it is hidden by the flag OR by fact (a
/// show that failed left the flag cleared and main off screen).
pub fn reopen_shows_main(main_hidden: bool, main_visible: bool) -> bool {
    main_hidden || !main_visible
}

/// Does a `pane_close` from `caller` show main before the close? A pane
/// closing ITSELF (its chat or idea removed elsewhere) does: nobody closed a
/// window, so it must not be the last window going while main is hidden. The
/// app quits only when a person closes the last window.
pub fn self_close_shows_main(caller: &str, _main_hidden: bool, main_visible: bool) -> bool {
    // Only a main that is off screen (the window's answer, which wins over the
    // flag): a visible one is not pulled in front of the person for a close
    // nobody clicked. A minimized main counts as present (`main_visible`).
    is_pane(caller) && !main_visible
}

/// What the full-screen hide thread does once it ends (`close_main_hides`).
#[derive(Debug, PartialEq)]
pub enum AfterHide {
    /// Main was brought back meanwhile, but a hide landed after that: show it.
    Show,
    /// Main is hidden: if every other window went meanwhile, quit
    /// (`window_gone`), or a running app would have no window (Linux has no
    /// Dock to bring one back).
    CheckLast,
    Nothing,
}

pub fn after_full_screen_hide(main_hidden: bool, main_visible: bool) -> AfterHide {
    match (main_hidden, main_visible) {
        (true, _) => AfterHide::CheckLast,
        (false, false) => AfterHide::Show,
        (false, true) => AfterHide::Nothing,
    }
}

/// Main's close was asked and not refused: hide it instead when pop-outs are
/// open. True: hidden, so the close must be prevented.
pub fn close_main_hides<R: Runtime>(app: &AppHandle<R>) -> bool {
    if !main_close_hides(windows().len()) {
        return false;
    }
    let Some(w) = app.get_webview_window(winstate::MAIN) else { return false };
    MAIN_HIDDEN.store(true, Ordering::SeqCst);
    if w.is_fullscreen().unwrap_or(false) {
        // Ordering out a window that owns a full-screen Space leaves that
        // Space behind, black and empty, with no menu bar and no Dock to leave
        // it by (measured in the VM, macOS 27). So main leaves full screen
        // first and hides once it has; `raise_main` puts it back.
        WAS_FULL_SCREEN.store(true, Ordering::SeqCst);
        if w.set_fullscreen(false).is_ok() {
            std::thread::spawn(move || {
                // tao reports "not full screen" as the exit STARTS, and AppKit
                // orders the window back in when the slide ends, undoing a hide
                // sent meanwhile (measured in the VM). So the hide is repeated
                // while main shows, for as long as the transition can take,
                // and stops the moment main is brought back (Dock, Main window).
                let t0 = std::time::Instant::now();
                let mut hides = 0;
                while MAIN_HIDDEN.load(Ordering::SeqCst) && t0.elapsed() < std::time::Duration::from_secs(4) {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    if !w.is_fullscreen().unwrap_or(false) && w.is_visible().unwrap_or(false) && MAIN_HIDDEN.load(Ordering::SeqCst) {
                        let _ = w.hide();
                        hides += 1;
                    }
                }
                let app = w.app_handle().clone();
                let (hidden, visible) = (MAIN_HIDDEN.load(Ordering::SeqCst), main_visible(&app));
                crate::applog("info", &format!("pane: main hidden after leaving full screen ({hides} hide(s), visible: {visible})"));
                match after_full_screen_hide(hidden, visible) {
                    // Brought back while a hide was in flight: show it again.
                    AfterHide::Show => { let _ = raise_main(&app); }
                    // The last pane may have closed during the slide, when
                    // main still showed and `window_gone` did not quit.
                    AfterHide::CheckLast => window_gone(&app),
                    AfterHide::Nothing => {}
                }
            });
            crate::applog("info", &format!("pane: main leaves full screen and hides, {} pop-out(s) keep the app open", windows().len()));
            return true;
        }
        WAS_FULL_SCREEN.store(false, Ordering::SeqCst);
    }
    if let Err(e) = w.hide() {
        MAIN_HIDDEN.store(false, Ordering::SeqCst);
        crate::applog("warn", &format!("pane: could not hide main, closing it: {e}"));
        return false;
    }
    crate::applog("info", &format!("pane: main hidden, {} pop-out(s) keep the app open", windows().len()));
    true
}

/// A pane window or the Ideas window is gone: with main hidden and nothing
/// else open, the app quits (through its usual exit, so serve is stopped).
pub fn window_gone<R: Runtime>(app: &AppHandle<R>) {
    let hidden = MAIN_HIDDEN.load(Ordering::SeqCst);
    let visible = main_visible(app);
    let companion = app.get_webview_window(crate::companion::LABEL).is_some();
    if last_window_gone(hidden, visible, windows().len(), companion) {
        crate::applog("info", "pane: the last window closed with main hidden, quitting");
        app.exit(0);
    }
}

/// The Dock icon was clicked (macOS reopen): a hidden main comes back.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn reopen<R: Runtime>(app: &AppHandle<R>) {
    if reopen_shows_main(MAIN_HIDDEN.load(Ordering::SeqCst), main_visible(app)) {
        let _ = raise_main(app);
    }
}

/// Is main on screen, by the window's own account? A minimized main counts
/// (it is in the Dock, not gone); no main counts as not on screen.
fn main_visible<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(winstate::MAIN)
        .map(|w| w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false))
        .unwrap_or(false)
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
///
/// `pane_hold` is async: it runs on the pool while `Destroyed` runs on the main
/// thread, so a hold sent by a failing save can land after its window is gone.
/// A hold for a window no longer in `PANES` is refused, under `PANES`' lock
/// (`destroyed` takes the two in the same order), or the stale entry would
/// refuse every quit with no window left to save from.
pub fn hold(label: &str, why: Option<&str>) -> Result<(), String> {
    if !is_pane(label) {
        return Err("only a pane window holds its close".into());
    }
    let panes = PANES.lock().unwrap();
    hold_in(&panes, &mut HELD.lock().unwrap(), label, why)
}

/// `hold` over the two maps it is given.
pub fn hold_in(panes: &BTreeMap<String, String>, held: &mut BTreeMap<String, String>, label: &str, why: Option<&str>) -> Result<(), String> {
    match why {
        Some(w) => {
            if !panes.contains_key(label) {
                return Err(format!("{label} is not an open pane window"));
            }
            let w: String = w.chars().filter(|c| !c.is_control()).take(HOLD_MAX).collect();
            held.insert(label.to_string(), if w.trim().is_empty() { "A document".into() } else { w.trim().to_string() });
        }
        None => {
            held.remove(label);
        }
    }
    Ok(())
}

/// Drop every hold whose window is not `live`, and say which went. The belt
/// to `hold`'s braces: a quit or main's close is never refused for a window
/// that is not there to save from.
pub fn prune(held: &mut BTreeMap<String, String>, live: impl Fn(&str) -> bool) -> Vec<String> {
    let gone: Vec<String> = held.keys().filter(|l| !live(l)).cloned().collect();
    held.retain(|l, _| !gone.contains(l));
    gone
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
    let held = held_live(app);
    let found = if label == winstate::MAIN { held_among(&held, held.keys().map(String::as_str)) } else { held_among(&held, std::iter::once(label)) };
    match found {
        Some((l, why)) => {
            refuse(app, &l, &why);
            true
        }
        None => false,
    }
}

/// The title held by the first held window, holds with no window let go first.
/// Asks nothing of any window (the quit guard's question).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn first_held<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    held_live(app).into_values().next()
}

/// The holds, after letting go of any whose window is gone.
fn held_live<R: Runtime>(app: &AppHandle<R>) -> BTreeMap<String, String> {
    let mut h = HELD.lock().unwrap();
    for l in prune(&mut h, |l| app.get_webview_window(l).is_some()) {
        crate::applog("warn", &format!("pane: {l} was held with no window, let go"));
    }
    h.clone()
}

/// The app is asked to quit: refused while any pane is held.
pub fn exit_requested<R: Runtime>(app: &AppHandle<R>) -> bool {
    close_requested(app, winstate::MAIN)
}

/// A pane window is gone: forget that its selection was out (§4.3 rule 3).
pub fn destroyed<R: Runtime>(app: &AppHandle<R>, label: &str) {
    // PANES, then HELD, as `hold` takes them: a hold can never land between.
    let was = {
        let mut panes = PANES.lock().unwrap();
        HELD.lock().unwrap().remove(label);
        panes.remove(label).is_some()
    };
    winstate::detach(app, label);
    if was {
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
/// §4.6), or a pane closing itself (`caller`, then main is shown first:
/// `self_close_shows_main`). Nothing is emitted but the `pane:changed` its
/// `Destroyed` sends. False: none holds it.
pub fn close_key<R: Runtime>(app: &AppHandle<R>, caller: &str, key: &str) -> Result<bool, String> {
    let label = holder(&PANES.lock().unwrap(), key);
    if let Some(l) = label.as_deref() {
        if let Some(why) = HELD.lock().unwrap().get(l).cloned() {
            return Err(refuse(app, l, &why));
        }
    }
    let w = label.and_then(|l| app.get_webview_window(&l));
    if w.is_some() && self_close_shows_main(caller, MAIN_HIDDEN.load(Ordering::SeqCst), main_visible(app)) {
        // Before the close, so the pane's Destroyed finds main on screen.
        let _ = raise_main(app);
    }
    match w {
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
        let panes: BTreeMap<String, String> = [("pane-901", "idea:a"), ("pane-902", "idea:b")].map(|(l, k)| (l.to_string(), k.to_string())).into();
        let mut held = BTreeMap::new();
        hold_in(&panes, &mut held, "pane-901", Some("  Voice chat\u{7} ")).unwrap();
        hold_in(&panes, &mut held, "pane-902", Some(" ")).unwrap();
        assert_eq!(held.get("pane-901").map(String::as_str), Some("Voice chat"));
        assert_eq!(held.get("pane-902").map(String::as_str), Some("A document"));
        assert_eq!(held_among(&held, ["pane-1", "pane-901"].into_iter()), Some(("pane-901".into(), "Voice chat".into())));
        assert_eq!(held_among(&held, ["pane-1", "pane-2"].into_iter()), None, "an unheld pane closes at once");
        hold_in(&panes, &mut held, "pane-901", None).unwrap();
        hold_in(&panes, &mut held, "pane-902", None).unwrap();
        assert_eq!(held_among(&held, ["pane-901", "pane-902"].into_iter()), None, "let go, it closes");
    }

    /// Closing main with a pop-out open hides it; the app quits only when
    /// the last window is gone (owner, 2026-12-06).
    #[test]
    fn pop_outs_keep_the_app_open_and_the_last_window_quits_it() {
        assert!(!main_close_hides(0), "no pop-out: main closes, the app quits as always");
        assert!(main_close_hides(1) && main_close_hides(3), "a pop-out open: main hides");
        assert!(last_window_gone(true, false, 0, false), "main hidden, the last pane closed: quit");
        assert!(!last_window_gone(true, false, 1, false), "another pane is still open");
        assert!(!last_window_gone(true, false, 0, true), "the Ideas window is still open");
        assert!(!last_window_gone(false, false, 0, false), "main is showing: a pane closing never quits");
        // The flag is a copy of a fact the window holds; the window wins
        // (a Dock to main's queued show that landed after main's own close).
        assert!(!last_window_gone(true, true, 0, false), "the flag says hidden, main is on screen: no quit");
        assert!(reopen_shows_main(true, false) && reopen_shows_main(false, false), "the Dock icon shows main hidden by flag or by fact");
        assert!(!reopen_shows_main(false, true), "a main on screen: the Dock icon does nothing of ours");
    }

    #[test]
    fn the_full_screen_hide_ends_with_main_shown_or_the_last_window_checked() {
        assert_eq!(after_full_screen_hide(false, false), AfterHide::Show, "brought back, then a late hide: show it again");
        assert_eq!(after_full_screen_hide(true, false), AfterHide::CheckLast, "hidden: the last pane may have closed during the slide");
        assert_eq!(after_full_screen_hide(false, true), AfterHide::Nothing, "brought back and on screen");
        assert_eq!(after_full_screen_hide(true, true), AfterHide::CheckLast, "flag says hidden, still showing: window_gone asks the window too");
    }

    #[test]
    fn a_pane_closing_itself_shows_main_first() {
        // A popped chat or idea removed elsewhere closes its own window with no
        // click: that must not be the last window going, so main comes back.
        assert!(self_close_shows_main("pane-1", true, false), "a pane closing itself while main is hidden shows main");
        assert!(self_close_shows_main("pane-1", false, false), "…hidden by fact, whatever the flag says");
        assert!(!self_close_shows_main("pane-1", false, true), "main on screen: it is not pulled in front of the person");
        assert!(!self_close_shows_main("pane-1", true, true), "main on screen: the window's answer wins over the flag");
        assert!(!self_close_shows_main(winstate::MAIN, true, false), "main's Bring it back closes the pane and main is already there");
        assert!(!self_close_shows_main("companion", true, false));
    }

    /// A hold that lands after its window is gone (pane_hold is async,
    /// Destroyed is not) would refuse every quit with nothing to save from.
    #[test]
    fn a_window_that_is_gone_never_holds_the_app() {
        let panes: BTreeMap<String, String> = [("pane-7".to_string(), "idea:a".to_string())].into();
        let mut held = BTreeMap::new();
        assert!(hold_in(&panes, &mut held, "pane-8", Some("Gone")).is_err(), "no such window: refused");
        assert!(held.is_empty());
        hold_in(&panes, &mut held, "pane-8", None).unwrap(); // letting go is always fine
        hold_in(&panes, &mut held, "pane-7", Some("Here")).unwrap();
        held.insert("pane-9".into(), "Stale".into());
        assert_eq!(prune(&mut held, |l| l == "pane-7"), ["pane-9"]);
        assert_eq!(held_among(&held, held.keys().map(String::as_str)), Some(("pane-7".into(), "Here".into())), "the live hold still refuses");
        assert_eq!(prune(&mut held, |_| false), ["pane-7"]);
        assert!(held.is_empty(), "no window, no hold: the quit goes through");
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
