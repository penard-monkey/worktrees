// What every pane window does with the app's settings, its zoom and the menu
// bar, whatever it shows (a place, a workspace chat). Kept out of PaneHost so
// each kind of window reads them the one way.
//
// - Settings are READ once (`readSettings`, which writes nothing) and changes
//   stay in this window, forgotten on close: main owns `ui-state.json` whole
//   (pane-boundary-check.mjs holds it).
// - The window's own size (⌘+ / ⌘− / ⌘0, View → Zoom) is kept by the shim
//   under this selection's slot (winstate.rs), as the Ideas window's is.
// - The menu bar: only the zoom items reach a pane window (winmenu.rs, a
//   `Focused` scope); every item of main's is greyed while it is in front.
import { useCallback, useEffect, useMemo, useState } from "react";
import { applySettings, DEFAULTS, readSettings, type Settings } from "../settings";
import { WindowZoom } from "../../companion/zoom";
import { wireMenu } from "../menu";

export function usePaneSettings() {
  const [settings, setSettings] = useState<Settings>(DEFAULTS);
  const [settingsReady, setSettingsReady] = useState(false);
  const [hydratedTick, setHydratedTick] = useState(0);
  // This window's own size (⌘+ / ⌘− / ⌘0, View → Zoom), kept by the shim
  // under this selection's slot (winstate.rs), as the Ideas window's is.
  const zoom = useMemo(() => new WindowZoom(), []);
  useEffect(() => {
    let live = true;
    Promise.all([readSettings(), zoom.load()]).then(([{ settings: s }]) => {
      if (!live) return;
      setSettings(s);
      applySettings(s);
      zoom.inherit(s.app_zoom);
      setSettingsReady(true);
      setHydratedTick((v) => v + 1);
    });
    return () => { live = false; };
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { zoom.key(e); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [zoom]);
  // The menu bar: only the zoom items reach a pane window (winmenu.rs, a
  // `Focused` scope); every item of main's is greyed while it is in front.
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let un: (() => void) | null = null, gone = false;
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => {
      if (!gone) un = wireMenu(getCurrentWindow().label, () => {});
    });
    return () => { gone = true; un?.(); };
  }, []);
  const updateSettings = useCallback((patch: Partial<Settings> | ((prev: Settings) => Partial<Settings>)) => {
    setSettings((prev) => {
      const next = { ...prev, ...(typeof patch === "function" ? patch(prev) : patch) };
      applySettings(next);
      return next;
    });
  }, []);
  return { settings, setSettings, settingsReady, hydratedTick, updateSettings };
}
