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
use tauri::{AppHandle, Wry};

/// AppKit's `NSApplicationTerminateReply`.
pub const TERMINATE_CANCEL: usize = 0;
pub const TERMINATE_NOW: usize = 1;

/// The reply for a quit asked while `held` says whether a pane holds its text.
pub fn reply(held: bool) -> usize {
    if held { TERMINATE_CANCEL } else { TERMINATE_NOW }
}

#[cfg(target_os = "macos")]
static APP: std::sync::OnceLock<AppHandle<Wry>> = std::sync::OnceLock::new();

/// Add `applicationShouldTerminate:` to the app delegate's class. Once, at
/// setup, on the main thread (tao made the delegate before setup runs).
#[cfg(target_os = "macos")]
pub fn install(app: &AppHandle<Wry>) {
    use objc2::runtime::{AnyClass, AnyObject, Sel};
    if APP.set(app.clone()).is_err() {
        return;
    }
    extern "C" fn should_terminate(_this: &AnyObject, _sel: Sel, _sender: *mut AnyObject) -> usize {
        // A panic must not unwind into AppKit: answer Now, as AppKit would.
        std::panic::catch_unwind(|| APP.get().map(|a| reply(crate::pane::exit_requested(a))).unwrap_or(TERMINATE_NOW))
            .unwrap_or(TERMINATE_NOW)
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
        // NSUInteger, then self, _cmd and the NSApplication argument.
        let types = std::ffi::CString::new(format!("{}@:@", <usize as objc2::encode::Encode>::ENCODING))
            .expect("no interior nul in an objc type encoding");
        let added = objc2::ffi::class_addMethod(
            cls as *const AnyClass as *mut AnyClass,
            objc2::sel!(applicationShouldTerminate:),
            std::mem::transmute::<extern "C" fn(&AnyObject, Sel, *mut AnyObject) -> usize, unsafe extern "C-unwind" fn()>(should_terminate),
            types.as_ptr(),
        );
        if added.as_bool() {
            crate::applog("info", &format!("quit guard: on ({})", cls.name().to_string_lossy()));
        } else {
            // The class answers it already (a tao that grew one): ours is not
            // in place, and a held pane would be lost to ⌘Q. Say so.
            crate::applog("warn", &format!("quit guard: {} already answers applicationShouldTerminate:, so a held pane does not stop ⌘Q", cls.name().to_string_lossy()));
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn install(_app: &AppHandle<Wry>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_pane_cancels_the_quit_and_none_lets_it_go() {
        assert_eq!(reply(true), TERMINATE_CANCEL);
        assert_eq!(reply(false), TERMINATE_NOW);
        // AppKit's values, not ours to pick.
        assert_eq!((TERMINATE_CANCEL, TERMINATE_NOW), (0, 1));
    }
}
