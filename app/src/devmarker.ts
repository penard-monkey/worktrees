// The DEV marker: every window of a build that is not an installed release
// says so, with its version, its identifier and the tmux server it uses
// (src-tauri/src/devguard.rs decides, and `dev_build` answers null for a
// release). On 2026-12-03 a stale debug build ran against the real tmux
// server, looked like a stray sandbox, and its sessions, which were every
// lane's real ones, were closed to make it go away. A marker in the window
// makes such a copy obvious before anyone closes anything in it.
//
// Plain DOM, outside React: it is the same in the main window, a pane window
// and the Ideas companion, and no app state can unmount it. Fixed and
// pointer-transparent except for the pill itself, so it moves no layout. Hue
// is in the frame and a dot only; the words take `--txt-hi` (AGENTS.md: an
// accent token is a fill, not text).

export type DevMarker = {
  version: string;
  ident: string;
  tmux: string;
  /** Run as the real app on purpose (`WORKTREES_DEV_ALLOW_REAL=1`). */
  allow_real: boolean;
};

export function markerText(m: DevMarker): string {
  const real = m.allow_real ? " · AS THE REAL APP" : "";
  return `DEV v${m.version} · ${m.ident} · tmux ${m.tmux}${real}`;
}

export const MARKER_ID = "wt-dev-marker";

/** Ask the shim, and draw the marker when it answers with one. Never throws:
 *  an older shim without `dev_build` (or the dev stack, which has no shim)
 *  draws nothing. */
export async function mountDevMarker(invoke: <T>(cmd: string) => Promise<T>, doc: Document = document): Promise<DevMarker | null> {
  let m: DevMarker | null = null;
  try {
    m = await invoke<DevMarker | null>("dev_build");
  } catch {
    return null;
  }
  if (!m || doc.getElementById(MARKER_ID)) return m;
  const warn = m.allow_real ? "var(--danger, #e06c75)" : "var(--warn, #e0af68)";
  const root = doc.createElement("div");
  root.id = MARKER_ID;
  root.setAttribute(
    "style",
    `position:fixed;inset:0;pointer-events:none;z-index:2147483647;box-shadow:inset 0 0 0 2px ${warn};`,
  );
  const pill = doc.createElement("div");
  pill.setAttribute(
    "style",
    [
      "position:absolute;left:50%;bottom:6px;transform:translateX(-50%)",
      "max-width:calc(100% - 24px);display:flex;align-items:center;gap:6px",
      "padding:2px 8px;border-radius:999px;pointer-events:auto;cursor:default",
      `background:var(--bg-panel, #1f2335);border:1px solid ${warn};color:var(--txt-hi, #c0caf5)`,
      "font:600 11px/16px ui-monospace, SFMono-Regular, Menlo, monospace;white-space:nowrap;overflow:hidden;text-overflow:ellipsis",
      "box-shadow:0 1px 4px rgba(0,0,0,.35)",
    ].join(";"),
  );
  const dot = doc.createElement("span");
  dot.setAttribute("style", `flex:none;width:7px;height:7px;border-radius:50%;background:${warn}`);
  const text = doc.createElement("span");
  text.setAttribute("style", "overflow:hidden;text-overflow:ellipsis");
  text.textContent = markerText(m);
  pill.title = `${markerText(m)}\nThis is not an installed release. Inspect its tmux server with: tmux -S ${m.tmux} ls\nClick to move this to the top or bottom.`;
  // It may sit over something you need: a click moves it to the other edge.
  pill.addEventListener("click", () => {
    const top = pill.style.top === "6px";
    pill.style.top = top ? "" : "6px";
    pill.style.bottom = top ? "6px" : "";
  });
  pill.append(dot, text);
  root.append(pill);
  doc.body.append(root);
  return m;
}
