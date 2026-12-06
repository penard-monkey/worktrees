// Where ⌘F lands, for main and for a place's pane window alike: one rule, so a
// popped lane finds where main would. Moved out of App.tsx (step 6, slice E);
// it reads no state of its own, only what the caller says is on screen.
import type { Settings } from "../settings";
import type { Surface } from "./model";

/** Where ⌘F lands. Follows the surface the user last TOUCHED, not the one that
 *  holds DOM focus: the file tree's rows are plain divs, so clicking a file to
 *  read it leaves `document.activeElement` on `<body>` and a focus-based rule
 *  would send ⌘F to the terminal while the user is looking at the file.
 *
 *  The reader wins outright when it is up (it covers everything else), and the
 *  place's own terminal is the fallback. A dock showing Files with nothing open
 *  is NOT a target — that viewer renders a hint, not a file. */
export function findTarget(s: {
  reading: boolean; dockFile: string | null; dockShown: boolean;
  dockTab: Settings["dock_tab"] | null; mainTermUp: boolean; last: Surface;
  /** The Terminal is in the dock's LOWER slot (Settings → Layout), on screen. */
  lowerUp: boolean;
  /** The dock's Terminal tab has shells: the place's session is up, or the
   *  dock is a workspace's (whose shells need no session). Absent: `mainTermUp`. */
  dockTermUp?: boolean;
}): null | Surface {
  if (s.reading && s.dockFile) return "read";
  // The Terminal tab renders NO shell when the place's session is down (dock
  // shells are swept with it), and a target that mounts no bar is worse than
  // no target: every further ⌘F picks it again and the main pane is
  // unreachable from the keyboard.
  //
  //  Docs is unconditional where the other two are not: its find surface is its
  //  own name filter, which is always mounted. Files needs an open FILE (its
  //  viewer renders a hint otherwise) and Terminal needs a live session.
  //  Plan is NEVER a target: it mounts no find bar, and a target that mounts
  //  none is worse than no target (above) — ⌘F there goes to the terminal.
  const dockOk =
    s.dockShown &&
    (s.dockTab === "terminal" ? s.dockTermUp ?? s.mainTermUp
      : s.dockTab === "docs" ? true
      : s.dockTab === "plan" || s.dockTab === null ? false
      : !!s.dockFile);
  // The lower slot's shells live and die with the session, like the tab's.
  const lowerOk = s.lowerUp && s.mainTermUp;
  if (s.last === "lower" && lowerOk) return "lower";
  if (s.last === "dock" && dockOk) return "dock";
  if (s.mainTermUp) return "main";
  return dockOk ? "dock" : null;
}

/** The surface a pointer or key event happened in, for `findTarget`'s `last`;
 *  null outside every surface (the rail, a header). */
export function surfaceOf(t: EventTarget | null): Surface | null {
  if (!(t instanceof Element)) return null;
  if (t.closest(".reading")) return "read";
  if (t.closest(".dock-lower")) return "lower";
  if (t.closest(".dock")) return "dock";
  if (t.closest(".main")) return "main";
  return null;
}
