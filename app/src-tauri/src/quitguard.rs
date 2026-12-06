// Quitting while a pane window holds text that is saved nowhere (pane.rs's
// `pane_hold`) must be refused on EVERY path, and on macOS the usual hook does
// not hear them. ⌘Q is muda's predefined Quit, which sends `terminate:`; the
// Dock's Quit and a logout send the same. tao 0.35.3's app delegate answers
// only `applicationWillTerminate:`, which cannot cancel, so tauri never raises
// a preventable `RunEvent::ExitRequested` and `lib.rs`'s `prevent_exit` is
// never asked. Measured in the VM on 2026-12-04: a held pane, ⌘Q, and the app
// quit with the word unsaved.
//
// AppKit asks the delegate `applicationShouldTerminate:` first, so the guard
// adds that one method to tao's delegate class (as `run`'s setup adds one to
// wry's webview class for Writing Tools): Cancel while a pane is held, the
// held window brought forward and the refusal logged (`pane::exit_requested`),
// and Now otherwise, which is what AppKit does with no such method.
use std::time::{Duration, Instant};

use tauri::{AppHandle, Wry};

/// AppKit's `NSApplicationTerminateReply`.
pub const TERMINATE_CANCEL: usize = 0;
pub const TERMINATE_NOW: usize = 1;

/// A second quit this soon after a refused one asks, natively, whether to
/// quit anyway: the way out when the held page cannot answer (a hung script, a
/// web process that never comes back), where the banner is never drawn.
pub const ESCAPE_WITHIN: Duration = Duration::from_secs(5);

/// What a quit gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Nothing is held: quit.
    Now,
    /// Refused; the held window comes forward and says why.
    Cancel,
    /// Refused a moment ago and asked again: the native question.
    Ask,
}

/// The verdict for a quit at `now`, given whether a pane is `held` and when
/// the last quit was refused.
pub fn decide(held: bool, last_refused: Option<Instant>, now: Instant) -> Verdict {
    if !held {
        return Verdict::Now;
    }
    match last_refused {
        Some(t) if now.saturating_duration_since(t) <= ESCAPE_WITHIN => Verdict::Ask,
        _ => Verdict::Cancel,
    }
}

#[cfg(target_os = "macos")]
static APP: std::sync::OnceLock<AppHandle<Wry>> = std::sync::OnceLock::new();
/// When the last quit was refused (main thread only, but a static).
#[cfg(target_os = "macos")]
static LAST_REFUSED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// Answer one `applicationShouldTerminate:`.
#[cfg(target_os = "macos")]
fn answer(app: &AppHandle<Wry>) -> usize {
    let title = crate::pane::first_held(app);
    let now = Instant::now();
    let verdict = {
        let mut last = LAST_REFUSED.lock().unwrap_or_else(|p| p.into_inner());
        let v = decide(title.is_some(), *last, now);
        *last = if v == Verdict::Cancel { Some(now) } else { None };
        v
    };
    match (verdict, title) {
        (Verdict::Cancel, _) => {
            crate::pane::exit_requested(app);
            TERMINATE_CANCEL
        }
        (Verdict::Ask, Some(t)) => {
            if ask_to_lose(&t) {
                crate::applog("warn", &format!("quit guard: quit anyway, the unsaved text in “{t}” is lost"));
                TERMINATE_NOW
            } else {
                crate::applog("info", "quit guard: quit anyway? no");
                crate::pane::exit_requested(app);
                TERMINATE_CANCEL
            }
        }
        _ => TERMINATE_NOW,
    }
}

/// The native question (NSAlert, run modally: AppKit's own way to answer a
/// terminate). True: quit. AppKit gives the button titled Cancel the Escape
/// key and so no Return default (measured in the VM): no key quits by accident.
#[cfg(target_os = "macos")]
fn ask_to_lose(title: &str) -> bool {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    unsafe fn ns(s: &str) -> *mut AnyObject {
        let c = std::ffi::CString::new(s.replace('\0', "")).unwrap_or_default();
        match AnyClass::get(c"NSString") {
            Some(cls) => objc2::msg_send![cls, stringWithUTF8String: c.as_ptr()],
            None => std::ptr::null_mut(),
        }
    }
    unsafe {
        let Some(cls) = AnyClass::get(c"NSAlert") else { return false };
        let Some(alert): Option<Retained<AnyObject>> = objc2::msg_send![cls, new] else { return false };
        let _: () = objc2::msg_send![&*alert, setMessageText: ns(&format!("Quit and lose the unsaved text in “{title}”?"))];
        let _: () = objc2::msg_send![&*alert, setInformativeText: ns("Its window cannot save it. Cancel keeps the app open so you can copy it.")];
        let _: *mut AnyObject = objc2::msg_send![&*alert, addButtonWithTitle: ns("Cancel")];
        let _: *mut AnyObject = objc2::msg_send![&*alert, addButtonWithTitle: ns("Quit")];
        // NSAlertSecondButtonReturn: the second button added, Quit.
        let r: isize = objc2::msg_send![&*alert, runModal];
        r == 1001
    }
}

/// Add `applicationShouldTerminate:` to the app delegate's class. Once, at
/// setup, on the main thread (tao made the delegate before setup runs).
#[cfg(target_os = "macos")]
pub fn install(app: &AppHandle<Wry>) {
    use objc2::runtime::{AnyClass, AnyObject};
    if APP.set(app.clone()).is_err() {
        return;
    }
    unsafe {
        let Some(ns_app) = AnyClass::get(c"NSApplication") else {
            crate::applog("warn", "quit guard: no NSApplication class");
            return;
        };
        let shared: *mut AnyObject = objc2::msg_send![ns_app, sharedApplication];
        let delegate: *mut AnyObject = if shared.is_null() { std::ptr::null_mut() } else { objc2::msg_send![shared, delegate] };
        if delegate.is_null() {
            crate::applog("warn", "quit guard: the app has no delegate, so quitting is not guarded");
            return;
        }
        let cls = (*delegate).class();
        if add_to(cls) {
            crate::applog("info", &format!("quit guard: on ({})", cls.name().to_string_lossy()));
        } else {
            // The class answers it already (a tao that grew one): ours is not
            // in place, and a held pane would be lost to ⌘Q. Say so.
            crate::applog("warn", &format!("quit guard: {} already answers applicationShouldTerminate:, so a held pane does not stop ⌘Q", cls.name().to_string_lossy()));
        }
    }
}

/// The added method. A panic must not unwind into AppKit: answer Now, as
/// AppKit would with no such method. Before `install` (in tests): Now.
#[cfg(target_os = "macos")]
extern "C" fn should_terminate(_this: &objc2::runtime::AnyObject, _sel: objc2::runtime::Sel, _sender: *mut objc2::runtime::AnyObject) -> usize {
    std::panic::catch_unwind(|| APP.get().map(answer).unwrap_or(TERMINATE_NOW)).unwrap_or(TERMINATE_NOW)
}

/// Add `applicationShouldTerminate:` to `cls`. False: it answers it already.
#[cfg(target_os = "macos")]
unsafe fn add_to(cls: &objc2::runtime::AnyClass) -> bool {
    use objc2::runtime::{AnyClass, AnyObject, Sel};
    // NSUInteger, then self, _cmd and the NSApplication argument.
    let types = std::ffi::CString::new(format!("{}@:@", <usize as objc2::encode::Encode>::ENCODING)).expect("no interior nul in an objc type encoding");
    objc2::ffi::class_addMethod(
        cls as *const AnyClass as *mut AnyClass,
        objc2::sel!(applicationShouldTerminate:),
        std::mem::transmute::<extern "C" fn(&AnyObject, Sel, *mut AnyObject) -> usize, unsafe extern "C-unwind" fn()>(should_terminate),
        types.as_ptr(),
    )
    .as_bool()
}

#[cfg(not(target_os = "macos"))]
pub fn install(_app: &AppHandle<Wry>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_replies_are_appkits() {
        // AppKit's values, not ours to pick.
        assert_eq!((TERMINATE_CANCEL, TERMINATE_NOW), (0, 1));
    }

    /// The method really lands on a class and answers: without `add_to`'s
    /// `class_addMethod` nothing else would notice (nothing in CI runs the app;
    /// api-boundary-check.mjs holds lib.rs's one `install` call).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_guard_lands_on_a_delegate_class_and_answers() {
        use objc2::rc::Retained;
        use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder};
        let sel = objc2::sel!(applicationShouldTerminate:);
        let cls: &AnyClass = ClassBuilder::new(c"WtQuitGuardProbeDelegate", AnyClass::get(c"NSObject").expect("NSObject")).expect("a fresh class").register();
        assert!(!cls.responds_to(sel), "a plain class does not answer it");
        assert!(unsafe { add_to(cls) }, "added");
        assert!(cls.responds_to(sel), "the delegate class now answers applicationShouldTerminate:");
        assert!(!unsafe { add_to(cls) }, "a class that answers it already keeps its own");
        let obj: Retained<AnyObject> = unsafe { objc2::msg_send![cls, new] };
        let ok: Bool = unsafe { objc2::msg_send![&*obj, respondsToSelector: sel] };
        assert!(ok.as_bool());
        // Nothing installed in a test: no app to ask, so it answers Now.
        let r: usize = unsafe { objc2::msg_send![&*obj, applicationShouldTerminate: std::ptr::null_mut::<AnyObject>()] };
        assert_eq!(r, TERMINATE_NOW);
    }

    #[test]
    fn a_second_quit_soon_after_a_refusal_asks() {
        let t = Instant::now();
        assert_eq!(decide(false, None, t), Verdict::Now);
        assert_eq!(decide(false, Some(t), t + Duration::from_secs(1)), Verdict::Now, "nothing held: quit, whatever came before");
        assert_eq!(decide(true, None, t), Verdict::Cancel, "the first refusal shows the banner");
        assert_eq!(decide(true, Some(t), t + Duration::from_secs(2)), Verdict::Ask, "again, soon: ask");
        assert_eq!(decide(true, Some(t), t + ESCAPE_WITHIN + Duration::from_millis(1)), Verdict::Cancel, "again, later: a first refusal");
    }
}
