---
title: "Pane windows: manual verification checklist"
---

# Pane windows: manual verification checklist

Pop-out windows (`docs/proposals/ideas-in-main-window.md` step 6) are a shim
feature. The red close button, ⌘W, ⌘Q, the menu bar and a real serve restart
reach no browser test: `app/scripts/pane-browser.mjs` drives the mock, where a
pane is a tab. This list is what only the real app can show. Run it in a VM or
a sandbox app (`app/scripts/sandbox.sh --app`), never in the app you work in.

Turn on Settings → General → Beta features → Ideas first. Pop-out is part of it.

## 1. A held window (pane_hold)

A popped idea holds its window while its text can be saved nowhere. To get
there you need a save that fails. Make the ideas folder read-only. A save
writes a temp file beside the idea and renames it over, so the FOLDER's
permission refuses it. The file's own permission would not: a rename replaces
a read-only file. `ideas::tests::a_save_into_a_folder_the_user_cannot_write_fails_in_words`
keeps that true.

```sh
D="${WORKTREES_IDEAS_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/worktrees/ideas}"
chmod u-w "$D"      # every save now fails
# ... drive the checks below ...
chmod u+w "$D"      # put it back
```

1. Pop an idea out (Ideas drawer → right click → Pop out).
2. Run the `chmod u-w` line, then type a word in the popped idea.
3. The document says `Not saved: …Permission denied…`.
4. Press the red close button. The window stays, comes forward, and shows
   the banner "… has text that is saved nowhere, so this window stays open".
5. Press ⌘W. The same.
6. Press **Dock to main**. The same.
7. In main, press **Bring it back** on the card. The same, in the pane.
8. Press ⌘Q. The app does not quit. The held window comes forward with the
   banner. The Dock's Quit and a logout take the same path; to try it without
   logging out, run `osascript -e 'tell application id "net.casadelvalle.worktrees" to quit'`,
   which answers "User canceled". (`app/src-tauri/src/quitguard.rs`: macOS
   sends `terminate:`, which tauri's own exit hook never hears.)
   Press ⌘Q again within five seconds. A native dialog asks "Quit and lose
   the unsaved text in “…”?". Cancel (or Escape) keeps the app open and
   the window held. Return does nothing, so no key quits by accident. Quit quits, and `app.log` says
   `quit guard: quit anyway, the unsaved text in “…” is lost`. This is the
   way out when the held page cannot draw its banner (a hung page). If even
   that fails, ⌥⌘Esc (Force Quit) ends the app; the text is lost.
9. Close main's window. Main hides (a pop-out is open, section 5) and the
   held window stays. Click the Dock icon: main is back.
10. Run the `chmod u+w` line, press **Try again** on the document. It saves.
    The red button now closes the window at once, and ⌘Q quits.

Each refusal writes `pane: pane-<n> kept open, its text is saved nowhere` to `app.log`.

## 2. A workspace chat in its own window

It needs a workspace chat to exist, and starting one starts Claude. So the
machine's Claude must be signed in. There is no seam for this, on purpose: a
chat that never started has no conversation to show.

1. Start a chat in a workspace: the **+** (New chat) beside its name in the nav.
2. Right click its row → Pop out. The window shows the workspace's top bar,
   the chat, and a right rail with the Terminal only. (The full rail waits
   for slice G.)
3. Click the row in main's nav. Its window comes forward. Main is unchanged.
4. In the chat, open a memory link. Main shows the workspace's memory.
5. **Dock to main**. The window closes and main opens the chat.

## 3. Serve restarts with a pane open

A pane window never starts serve. It waits for main's, then catches up.

```sh
pgrep -fl "worktrees serve"    # the app's serve
kill <that pid>
```

1. With a lane popped out, run the two lines above.
2. Main reconnects (it starts a new serve: the app owns it).
3. The pane reconnects without starting a second serve, and its terminal
   attaches again. `pgrep -fl "worktrees serve"` shows ONE serve.
4. Do not do this three times inside a minute: the app treats that as a
   crash loop and stops restarting (`app/src/reconnect.ts`).

## 4. Find (⌘F) in a pane

1. In a popped lane, click its terminal, press ⌘F. The find bar opens on the
   terminal. Escape in the field closes it.
2. Open Files in the pane's rail, open a file, click it, press ⌘F. The bar
   opens on the file.
3. In a popped idea, press ⌘F. The bar opens on the document. In Edit it
   selects each match in the editor. In Read it marks them on the page.
4. Edit → Find… in the menu bar does the same as ⌘F in every one of these.
   In the Ideas window and in a popped workspace chat it is greyed.
5. With the bar open on a popped idea's document and the keyboard in its
   conversation, Escape closes the bar unless the conversation took the key
   first (main does the same).
6. In Edit, search for `foo` in a document holding `İstanbul foo`. The match
   selected is `foo` itself, not one character to its right.

## 5. Closing main with a pop-out open

The owner's rule (2026-12-06): pop-outs keep the app open.

1. Pop a lane out. Close main's window (red button or ⌘W). Main hides; the
   pane stays and the app keeps running. `app.log`:
   `pane: main hidden, 1 pop-out(s) keep the app open`.
2. Click the Dock icon. Main comes back where it was.
3. Close main again, then press **Main window** in the pane. Main comes back.
   Close main again, then press **Dock to main**: main comes back showing the
   lane, and the pane closes. The app does not quit.
4. Close main again, then close the pane. The app quits:
   `pane: the last window closed with main hidden, quitting`.
5. With main hidden and the Ideas window open, closing the last pane does not
   quit; closing the Ideas window then does.
6. Close main with NO pane open: the app quits, as always.
7. With main hidden, ⌘Q quits (a held pane still refuses it, section 1).

8. With main hidden and a lane out, kill serve by pid (section 3's lines).
   Main, still hidden, restarts it at once (`reconnect.ts`'s `panesOut`: a
   main hidden by its close owns the engine while a pane is out); the pane's
   banner shows Reconnecting with **Main window** beside Reconnect now, then
   goes. `pgrep -fl "worktrees serve"` shows ONE new serve. Space kills a
   minute apart: three starts inside a minute stop the retries.

9. Make main full screen with a lane out, click main so it has the keyboard,
   and press ⌘W (full screen hides the red button). Main leaves full screen,
   then hides: `pane: main leaves full screen and hides`. No empty black
   Space is left behind. Click the Dock icon: main comes back full screen.
   (Hiding a window that owns a full-screen Space left that Space behind,
   black, with no menu bar and no Dock to leave it by, until this.)
10. With main hidden and an idea popped out, remove the idea's file from the
    ideas folder. The pane shows "This idea is gone". Press Close: main comes
    back and the app keeps running. With main on screen instead, Close leaves
    main where it is: nothing is pulled in front of you. A pane closing itself (its idea or chat
    removed elsewhere) is never the last window going.

11. As step 9, but click the Dock icon (or the lane's **Main window**) at
    once, while main is still sliding out of full screen. Main comes back
    full screen and stays: a hide that landed after it is undone
    (`pane: main hidden after leaving full screen (…, visible: true)`).
12. As step 9, but close the lane while main is still sliding out of full
    screen. The app quits once the slide ends (`pane: the last window closed
    with main hidden, quitting`), rather than running with no window.

On Linux there is no Dock icon: a pane's **Main window**, or the Ideas
window's **Main window** under its list, brings main back.
