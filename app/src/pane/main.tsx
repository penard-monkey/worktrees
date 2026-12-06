// A pane window's entry (docs/proposals/ideas-in-main-window.md §4.2, step 6):
// `app/pane.html`, a second input of main's own vite build, so the two pages
// share chunks. It hosts the workbench main draws, for ONE selection, with no
// nav and no left rail (`PaneHost.tsx`).
//
// Like the Ideas companion it is one more loopback client of this host's
// `worktrees serve` through the same door as main: `engine_connect` for the
// port and token, its own socket and handshake v1, and `neverStart`, so main
// alone starts or restarts serve. No remote door: pop-out is not offered on a
// window that drives a paired host (D11), and a pane window never opens a
// second device connection. No feedback, no guest connections, no update
// poll: those are main's.
import React from "react";
import ReactDOM from "react-dom/client";
import type { SocketDeps } from "../ipcws";
import type { RetryEnv } from "../reconnect";

/** As main.tsx's: everything a socket to serve is built from but the port and
 *  the token, which come from `engine_connect` alone. */
function socketDeps(onError: (msg: string) => void): Omit<SocketDeps, "port" | "token"> {
  return {
    version: __WT_VERSION__,
    crypto: window.crypto,
    WebSocket: window.WebSocket,
    setTimeout: (fn, ms) => window.setTimeout(fn, ms),
    clearTimeout: (h) => window.clearTimeout(h as number),
    atob: (s) => window.atob(s),
    onError,
    warn: (m) => console.warn(`[ipc] ${m}`),
    origin: window.location.origin,
    remedy: "The main window restarts the engine; this window reconnects to it on its own.",
  };
}

/** As main.tsx's: a hidden window defers its retries until it is seen. No
 *  `panesOut`: that is main's, the window that restarts the engine. */
function retryEnv(): RetryEnv {
  return {
    now: () => performance.now(),
    setTimeout: (fn, ms) => window.setTimeout(fn, ms),
    clearTimeout: (h) => window.clearTimeout(h as number),
    random: () => Math.random(),
    visible: () => document.visibilityState !== "hidden",
  };
}

async function boot() {
  let gated = false;
  if (import.meta.env.VITE_MOCK) {
    // The design harness: the fake backend the main page installs, so the
    // page renders against it. It answers `pane_self` from this tab's hash.
    await import("../mock/install");
  } else if ("__TAURI_INTERNALS__" in window) {
    const { engineDoor, openDoor, tauriDoor } = await import("../ipc");
    const { connectSocket } = await import("../ipcws");
    // `start` is always false here (`neverStart`), and the shim obeys it.
    const door = engineDoor(
      tauriDoor,
      async ({ reason, start, manual, onLost, onPhase }) => {
        const onPhaseCh = tauriDoor.channel<string>(onPhase);
        const ep = await tauriDoor.invoke<{ port: number; token: string; owned: boolean; started: boolean }>("engine_connect", { reason, start, manual, onPhase: onPhaseCh });
        const sock = connectSocket({ ...socketDeps(onLost), port: ep.port, token: ep.token });
        return { sock, owned: ep.owned, started: ep.started };
      },
      retryEnv(),
      { neverStart: true },
    );
    openDoor(door);
    document.addEventListener("visibilitychange", () => door.visibility());
    void door.connect();
    gated = true;
  }
  // The DEV marker (devmarker.ts), as in the main window.
  if (import.meta.env.VITE_MOCK || "__TAURI_INTERNALS__" in window) {
    const { tauriDoor } = await import("../ipc");
    const { mountDevMarker } = await import("../devmarker");
    void mountDevMarker((c) => tauriDoor.invoke(c));
  }
  const { PaneHost } = await import("./PaneHost");
  const { EngineGate } = await import("../EngineGate");
  const { AppErrorBoundary } = await import("../AppErrorBoundary");
  const { invoke } = await import("../ipc");
  // This window never starts the engine; main does, even while hidden by its
  // close (reconnect.ts `panesOut`). The banner offers the way there.
  const toMain = (
    <button className="enter-btn sm" data-testid="engine-main-window" onClick={() => { invoke("raise_window").catch(() => {}); }}>
      Main window
    </button>
  );
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <AppErrorBoundary where="pane window">
        {gated ? <EngineGate extra={toMain}><PaneHost /></EngineGate> : <PaneHost />}
      </AppErrorBoundary>
    </React.StrictMode>,
  );
}

void boot();
