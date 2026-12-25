// A terminal under a finger (phone.ts): the keys an on-screen keyboard lacks,
// and a drag that scrolls. Everything goes in where a real keyboard's and a real
// wheel's would (`term.input`, a `wheel` event), so xterm and tmux see nothing new.
import { useEffect, useRef, useState } from "react";
import type { Terminal } from "@xterm/xterm";
import * as Icons from "./icons";

/** What Ctrl makes of one typed character; null where it makes nothing. */
export function ctrlOf(ch: string): string | null {
  if (ch === " ") return "\x00";
  const c = ch.toUpperCase();
  return /^[A-Z[\\\]^_]$/.test(c) ? String.fromCharCode(c.charCodeAt(0) & 0x1f) : null;
}

/** Arrows are ESC O x where a program asked for application cursor keys. */
export const arrow = (dir: "A" | "B" | "C" | "D", application: boolean) => `\x1b${application ? "O" : "["}${dir}`;

/** `useTerm`'s phone half: `map` sees all that is typed on its way to the pty.
 *  One object for the pane's life, because the terminal outlives a turn between
 *  the phone's layout and the other (a resized iPad window). */
export type TouchTerm = { on: boolean; map: (data: string) => string };

/** A sticky Ctrl: on for the next character typed. */
export function useTouchTerm(on: boolean) {
  const armed = useRef(false);
  const [ctrl, show] = useState(false);
  const setCtrl = (v: boolean) => { armed.current = v; show(v); };
  const touch = useRef<TouchTerm>({
    on,
    map: (data) => {
      if (!touch.current.on || !armed.current || data.length !== 1) return data;
      const c = ctrlOf(data);
      if (c === null) return data;
      setCtrl(false);
      return c;
    },
  });
  touch.current.on = on;
  useEffect(() => { if (!on) setCtrl(false); }, [on]);
  return { touch: touch.current, ctrl, setCtrl };
}

/** One finger dragged over the terminal is a wheel. xterm's own touch scroll
 *  moves only its own scrollback, which a tmux pane does not have. */
export function useTouchScroll(on: boolean, host: React.RefObject<HTMLDivElement | null>, epoch: number) {
  useEffect(() => {
    const el = host.current;
    if (!on || !el) return;
    let y = 0, moved = false, one = false;
    const start = (e: TouchEvent) => { one = e.touches.length === 1; moved = false; y = e.touches[0].clientY; };
    const move = (e: TouchEvent) => {
      if (!one) return;
      const t = e.touches[0];
      if (!moved && Math.abs(t.clientY - y) < 8) return;
      moved = true;
      e.preventDefault();
      e.stopPropagation();
      const at = el.querySelector(".xterm-screen") ?? el;
      at.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, deltaY: y - t.clientY, deltaMode: 0, clientX: t.clientX, clientY: t.clientY }));
      y = t.clientY;
    };
    // A drag is not a tap: it must not raise the keyboard.
    const end = (e: TouchEvent) => { if (moved) e.preventDefault(); };
    el.addEventListener("touchstart", start, { passive: true, capture: true });
    el.addEventListener("touchmove", move, { passive: false, capture: true });
    el.addEventListener("touchend", end, { passive: false, capture: true });
    return () => {
      el.removeEventListener("touchstart", start, { capture: true });
      el.removeEventListener("touchmove", move, { capture: true });
      el.removeEventListener("touchend", end, { capture: true });
    };
  }, [on, host, epoch]);
}

export function TermKeys({ term, ctrl, onCtrl }: { term: React.RefObject<Terminal | null>; ctrl: boolean; onCtrl: (on: boolean) => void }) {
  const send = (data: string) => term.current?.input(data, true);
  const go = (dir: "A" | "B" | "C" | "D") => send(arrow(dir, !!term.current?.modes.applicationCursorKeysMode));
  const keyboard = () => {
    const t = term.current;
    if (!t) return;
    if (t.textarea && document.activeElement === t.textarea) t.blur();
    else t.focus();
  };
  const key = (label: React.ReactNode, name: string, run: () => void, on = false) => (
    <button type="button" className={"term-key" + (on ? " on" : "")} aria-label={name} aria-pressed={name === "Control" ? on : undefined}
      onClick={run}>{label}</button>
  );
  return (
    // A press must not take the focus: losing it puts the keyboard away.
    <div className="term-keys" data-testid="term-keys" role="toolbar" aria-label="Terminal keys" onMouseDown={(e) => e.preventDefault()}>
      {key("esc", "Escape", () => send("\x1b"))}
      {key("tab", "Tab", () => send("\t"))}
      {key("ctrl", "Control", () => onCtrl(!ctrl), ctrl)}
      {key("←", "Left", () => go("D"))}
      {key("↑", "Up", () => go("A"))}
      {key("↓", "Down", () => go("B"))}
      {key("→", "Right", () => go("C"))}
      {key("⏎", "Enter", () => send("\r"))}
      {key(<Icons.Keyboard size={18} />, "Show or hide the keyboard", keyboard)}
    </div>
  );
}
