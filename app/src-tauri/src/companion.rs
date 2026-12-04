//! The Ideas companion window (Ideas phase 0, docs/proposals/idea-board-phases.md
//! §5.1). A second window beside `main`, made on demand — tauri.conf.json
//! declares only `main` — which can be maximised or full screen on its own.
//!
//! Its page is `app/companion/index.html`, a build of its own
//! (`vite.companion.config.ts`) that lands in `app/dist/companion/`, so the
//! same `WebviewUrl::App` path is the dev server's page under `tauri dev` and
//! the bundled one in a release. It is one more loopback client of serve
//! through the same door as `main` (`app/src/ipc.ts`), and it never starts
//! serve: its retries are reconnect-only (`reconnect.ts`'s `neverStart`), so
//! `main` alone restarts a lost engine.
//!
//! Its rights are `capabilities/companion.json`, not main's.

use std::path::Path;

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

use crate::winstate::{self, Frame};

/// The window's label: its capability file and its winstate slot name it.
pub const LABEL: &str = "companion";
/// The page, relative to the frontend's root (`devUrl` in dev, `frontendDist`
/// in a build).
const PAGE: &str = "companion/index.html";
/// The default frame and the floor a saved one is clamped to.
const SIZE: (f64, f64) = (1040.0, 720.0);
pub const MIN: (f64, f64) = (480.0, 360.0);

/// Whether a navigation stays in the companion: its own origin and nothing
/// else. The page never leaves itself on purpose, but WebKit can: its context
/// menu's Open Link, and a link preview, load a URL with no DOM event for the
/// page to cancel (measured in a bare WKWebView, 2026-11-23: a prevented click
/// never navigates, Open Link always does). `dev` is the dev server's URL,
/// `None` in a build.
pub fn stays(url: &Url, dev: Option<&Url>) -> bool {
    match url.scheme() {
        "tauri" => url.host_str() == Some("localhost"),
        "about" => url.path() == "blank",
        _ => dev.is_some_and(|d| d.origin() == url.origin()),
    }
}

/// A URL the window refused: a web page opens in the browser, as the page's
/// own links do; anything else is only logged.
pub(crate) fn outside<R: Runtime>(app: &AppHandle<R>, url: &Url) {
    crate::applog("info", &format!("companion: refused to navigate to a {} URL", url.scheme()));
    if !matches!(url.scheme(), "http" | "https") {
        return;
    }
    let (app, url) = (app.clone(), url.to_string());
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = app.opener().open_url(url, None::<&str>) {
            crate::applog("error", &format!("companion: could not open a link in the browser: {e}"));
        }
    });
}

/// Where a companion with no remembered frame opens: beside the main window, on
/// its monitor, on the side with more room; with room on neither, at the bottom
/// right and lower than the main window's header, so what stands at the top of
/// its document (the floated card) is still seen. `None`: no monitor holds it.
pub fn beside(main: Frame, monitors: &[(f64, f64, f64, f64)]) -> Option<Frame> {
    const GAP: f64 = 12.0;
    const LOWER: f64 = 260.0;
    let (cx, cy) = (main.x + main.width / 2.0, main.y + main.height / 2.0);
    let &(mx, my, mw, mh) = monitors.iter().find(|&&(x, y, w, h)| cx >= x && cx < x + w && cy >= y && cy < y + h)?;
    let (left, right) = (main.x - mx - 2.0 * GAP, mx + mw - (main.x + main.width) - 2.0 * GAP);
    let room = left.max(right);
    if room >= MIN.0 {
        let width = SIZE.0.min(room);
        let x = if right >= left { main.x + main.width + GAP } else { main.x - GAP - width };
        let y = main.y.max(my);
        return Some(Frame { x, y, width, height: SIZE.1.min(my + mh - y - GAP).max(MIN.1) });
    }
    let width = SIZE.0.min(mw * 0.6).max(MIN.0);
    let bottom = my + mh - GAP;
    let y = (main.y + LOWER).min(bottom - MIN.1).max(my);
    Some(Frame { x: (mx + mw - GAP - width).max(mx), y, width, height: SIZE.1.min(bottom - y).max(MIN.1) })
}

/// Bring the companion forward, making it first if it is not open. `dir` is
/// the app's config dir, where its frame is kept.
pub fn open<R: Runtime>(app: &AppHandle<R>, dir: &Path, why: &str) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let restore = winstate::enabled_in(dir);
    let dev = if tauri::is_dev() { app.config().build.dev_url.clone() } else { None };
    let (nav, popup) = (app.clone(), app.clone());
    let w = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(PAGE.into()))
        .title("Ideas")
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(MIN.0, MIN.1)
        // As tauri.conf.json sets for `main`: the page owns drag and drop, and
        // the cross-window probe needs the webview's own HTML5 events.
        .disable_drag_drop_handler()
        .on_navigation(move |url| {
            let here = stays(url, dev.as_ref());
            if !here {
                outside(&nav, url);
            }
            here
        })
        .on_new_window(move |url, _| {
            outside(&popup, &url);
            NewWindowResponse::Deny
        })
        .build()
        .map_err(|e| {
            crate::applog("error", &format!("companion: could not open: {e}"));
            e.to_string()
        })?;
    crate::applog("info", &format!("companion: opened ({why})"));
    // With no remembered frame it would open over the main window, and cover the
    // card a floated document leaves there. `attach` then restores one it has.
    if let Some(f) = app.get_webview_window("main").and_then(|m| winstate::frame_of(&m)).and_then(|m| beside(m, &winstate::monitors(&w))) {
        let _ = w.set_position(LogicalPosition::new(f.x, f.y));
        let _ = w.set_size(LogicalSize::new(f.width, f.height));
    }
    winstate::attach(&w, dir, restore, MIN);
    Ok(())
}

/// The `ui-state.json` key of Settings → General → Beta features → Ideas and
/// workspaces (`beta_ideas` in settings.ts, asked through `beta.ts`). Read,
/// never written, like `winstate::SETTING`.
pub const BETA: &str = "beta_ideas";

/// Missing or not a bool ⇒ OFF, matching `DEFAULTS.beta_ideas`: a fresh
/// install, and every install from before the key, has no Ideas.
pub fn beta(ui_state: Option<&serde_json::Value>) -> bool {
    ui_state.and_then(|v| v.get(BETA)).and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Does a companion that was open at the last quit come back at launch? Only
/// with Restore window on (winstate.rs) AND the beta on, both as
/// `ui-state.json` in `dir` says now. `WORKTREES_OPEN_COMPANION` is not this
/// rule's: lib.rs honours it in a debug build whatever the file says.
pub fn reopens_at_launch(dir: &Path, was_open: bool) -> bool {
    let ui = winstate::ui_state_in(dir);
    was_open && winstate::enabled(ui.as_ref()) && beta(ui.as_ref())
}

/// Close the companion if it is open: the beta was turned off, or Dock put back
/// the one document the window was opened for. `close`, not
/// `destroy`: it goes through `CloseRequested` like its own close button, so
/// winstate marks it closed and keeps its frame for when it is next opened.
pub fn close<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    match app.get_webview_window(LABEL) {
        Some(w) => {
            crate::applog("info", "companion: closed (asked)");
            w.close().map_err(|e| e.to_string())
        }
        None => Ok(()),
    }
}

/// `main` is gone: take the companion with it, so the app quits as it always
/// has when its window closes. `destroy`, not `close`: no `CloseRequested`, so
/// winstate keeps it marked open and it comes back at the next launch.
pub fn main_closed<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window(LABEL) {
        crate::applog("info", "companion: main window closed, closing the companion with it");
        let _ = w.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const fn at(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame { x, y, width, height }
    }

    #[test]
    fn a_first_open_does_not_cover_the_main_window() {
        // Room on the right, then on the left: beside it, and off it.
        let mons = [(0.0, 0.0, 2560.0, 1440.0)];
        let r = beside(at(100.0, 80.0, 1200.0, 800.0), &mons).unwrap();
        assert!(r.x >= 1300.0 && r.x + r.width <= 2560.0 && r.y == 80.0 && r.width == SIZE.0, "{r:?}");
        let l = beside(at(1300.0, 80.0, 1200.0, 800.0), &mons).unwrap();
        assert!(l.x >= 0.0 && l.x + l.width <= 1300.0, "{l:?}");
        // A second monitor, left of the first: its own coordinates.
        let two = [(0.0, 0.0, 1440.0, 900.0), (-2560.0, -300.0, 2560.0, 1440.0)];
        let s = beside(at(-2500.0, -200.0, 1200.0, 800.0), &two).unwrap();
        assert!(s.x >= -1300.0 && s.x + s.width <= 0.0, "{s:?}");
        // No room beside it: lower than its header and the card under that, on screen.
        let full = at(0.0, 25.0, 1440.0, 875.0);
        let c = beside(full, &[(0.0, 0.0, 1440.0, 900.0)]).unwrap();
        assert!(c.y >= full.y + 250.0 && c.width < full.width && c.x + c.width <= 1440.0 && c.y + c.height <= 900.0, "{c:?}");
        assert!(c.width >= MIN.0 && c.height >= MIN.1, "{c:?}");
        // A short screen keeps the floor, and the top edge on it.
        let t = beside(at(0.0, 0.0, 1280.0, 600.0), &[(0.0, 0.0, 1280.0, 600.0)]).unwrap();
        assert!(t.y >= 0.0 && t.height >= MIN.1, "{t:?}");
        assert!(beside(at(9000.0, 0.0, 100.0, 100.0), &mons).is_none(), "on no monitor");
    }

    #[test]
    fn the_beta_defaults_off_and_reads_only_a_bool() {
        assert!(!beta(None), "fresh install: no ui-state.json");
        assert!(!beta(Some(&json!({}))), "an install from before the key");
        assert!(beta(Some(&json!({ "beta_ideas": true }))));
        assert!(!beta(Some(&json!({ "beta_ideas": false }))));
        assert!(!beta(Some(&json!({ "beta_ideas": "yes" }))), "garbage is not a yes");
    }

    /// The chat can never take the window away: only the page's own origin is
    /// a place to go, in a build and under `tauri dev`.
    #[test]
    fn the_window_navigates_to_its_own_page_and_nowhere_else() {
        let u = |s: &str| Url::parse(s).unwrap();
        let dev = u("http://localhost:1420");
        for (url, built, served) in [
            ("tauri://localhost/companion/index.html", true, true),
            ("tauri://localhost/companion/index.html#idea:01J", true, true),
            ("http://tauri.localhost/companion/index.html", false, false),
            ("about:blank", true, true),
            ("http://localhost:1420/companion/index.html", false, true),
            ("http://localhost:1421/companion/index.html", false, false),
            ("https://example.com/notes", false, false),
            ("https://tauri.localhost.example.com/", false, false),
            ("tauri://elsewhere/companion/index.html", false, false),
            ("file:///etc/passwd", false, false),
            ("data:text/html,x", false, false),
            ("about:srcdoc", false, false),
        ] {
            assert_eq!(stays(&u(url), None), built, "{url} in a build");
            assert_eq!(stays(&u(url), Some(&dev)), served, "{url} under tauri dev");
        }
    }

    /// The launch rule, read from a real `ui-state.json` in a temp dir: the
    /// companion comes back only when it was open, Restore window is on and
    /// the beta is on.
    #[test]
    fn the_companion_reopens_at_launch_only_with_the_beta_on() {
        let d = std::env::temp_dir().join(format!("wt-companion-beta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let ui = |v: serde_json::Value| std::fs::write(d.join("ui-state.json"), v.to_string()).unwrap();

        assert!(!reopens_at_launch(&d, true), "no ui-state.json: the beta is off");
        ui(json!({ "restore_window": true }));
        assert!(!reopens_at_launch(&d, true), "a file from before the key: off");
        ui(json!({ "restore_window": true, "beta_ideas": false }));
        assert!(!reopens_at_launch(&d, true), "beta off");
        ui(json!({ "restore_window": true, "beta_ideas": true }));
        assert!(reopens_at_launch(&d, true), "beta on, restore on, was open");
        assert!(!reopens_at_launch(&d, false), "it was not open at quit");
        ui(json!({ "restore_window": false, "beta_ideas": true }));
        assert!(!reopens_at_launch(&d, true), "Restore window off");
        ui(json!({ "beta_ideas": true }));
        assert!(reopens_at_launch(&d, true), "Restore window defaults on");
        std::fs::write(d.join("ui-state.json"), b"{not json").unwrap();
        assert!(!reopens_at_launch(&d, true), "an unreadable file is the defaults: off");

        let _ = std::fs::remove_dir_all(&d);
    }
}
