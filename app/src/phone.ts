// Is this a phone, and how much of its screen can be drawn on?
//
// The phone layout (docs/proposals/web-edition-layouts.md) is for a FINGER on a
// small screen. Both halves matter: the Mac app zoomed to 200% is 450 CSS px
// wide, and an iPad is a finger on a large one. The screen's shorter side, not
// the window's height, tells a phone turned sideways: a keyboard shrinks the
// window on Android, and must not flip the layout.
import { useEffect, useState, useSyncExternalStore } from "react";

export const PHONE_MAX = 600;

export const phoneAt = (coarse: boolean, width: number, screenW: number, screenH: number) =>
  coarse && (width < PHONE_MAX || Math.min(screenW, screenH) < PHONE_MAX);

export const isPhone = () => typeof window !== "undefined" && !!window.matchMedia
  && phoneAt(window.matchMedia("(pointer: coarse)").matches, document.documentElement.clientWidth || window.innerWidth, window.screen.width, window.screen.height);

const watch = (cb: () => void) => {
  const mq = window.matchMedia("(pointer: coarse)");
  window.addEventListener("resize", cb);
  mq.addEventListener("change", cb);
  return () => { window.removeEventListener("resize", cb); mq.removeEventListener("change", cb); };
};
export const usePhone = () => useSyncExternalStore(watch, isPhone);

/** What a keyboard takes at least; a browser's own bars take less. */
const KEYBOARD_MIN = 150;

/** Draw the page in what the keyboard leaves. iOS does not resize a page when
 *  its keyboard opens (measured on 27.2: `innerHeight` stays 714, only
 *  `visualViewport` goes to 384) and scrolls it instead, header and all. So the
 *  page takes the visual viewport's height, and the scroll is undone.
 *  Answers whether the keyboard is up. */
export function usePhonePage(on: boolean): boolean {
  const [keyboard, setKeyboard] = useState(false);
  useEffect(() => {
    const root = document.documentElement;
    const vv = window.visualViewport;
    if (!on) return;
    root.dataset.phone = "";
    let tallest = 0, width = 0;
    const fit = () => {
      // Pinched in: the visual viewport is a window on the page, not its size.
      if (vv && vv.scale > 1.01) return;
      const h = vv?.height ?? window.innerHeight;
      if (window.innerWidth !== width) { width = window.innerWidth; tallest = 0; }
      tallest = Math.max(tallest, h, window.innerHeight);
      root.style.setProperty("--phone-h", `${h}px`);
      setKeyboard(tallest - h > KEYBOARD_MIN);
      if (window.scrollY || vv?.offsetTop) window.scrollTo(0, 0);
    };
    fit();
    vv?.addEventListener("resize", fit);
    vv?.addEventListener("scroll", fit);
    window.addEventListener("resize", fit);
    return () => {
      vv?.removeEventListener("resize", fit);
      vv?.removeEventListener("scroll", fit);
      window.removeEventListener("resize", fit);
      delete root.dataset.phone;
      root.style.removeProperty("--phone-h");
      setKeyboard(false);
    };
  }, [on]);
  return on && keyboard;
}

/** The lane this window was last on, kept in its own browser or app: the host's
 *  "last used" is whatever any device did last. One per host it drives. */
const LANE_KEY = "wt.lane";
type Lane = { repo: string; slug: string };
const laneKey = (host: string | null) => (host ? `${LANE_KEY}@${host}` : LANE_KEY);
export function lastLane(host: string | null): Lane | null {
  try {
    const v = JSON.parse(window.localStorage.getItem(laneKey(host)) ?? "null");
    return typeof v?.repo === "string" && typeof v?.slug === "string" ? { repo: v.repo, slug: v.slug } : null;
  } catch { return null; }
}
export function keepLane(host: string | null, at: Lane | null) {
  try {
    if (at) window.localStorage.setItem(laneKey(host), JSON.stringify({ repo: at.repo, slug: at.slug }));
    else window.localStorage.removeItem(laneKey(host));
  } catch { /* no storage: the host's last used */ }
}

const HOLD_MS = 450;
const HOLD_SLOP = 10;

/** A long press opens what a right-click opens. iOS Safari never sends
 *  `contextmenu` for one (measured on 27.2), so it is sent from here, and only a
 *  menu that took it (`preventDefault`) also takes the finger's lift: a press on
 *  a row that has no menu stays a tap, and text stays selectable. */
export function useLongPress(on: boolean) {
  useEffect(() => {
    if (!on) return;
    let timer = 0, x = 0, y = 0, took = false;
    const drop = () => { clearTimeout(timer); timer = 0; };
    const start = (e: TouchEvent) => {
      drop();
      took = false;
      if (e.touches.length !== 1 || !(e.target instanceof Element)) return;
      const at = e.target;
      if (at.closest("input, textarea, [contenteditable=true], .term-host")) return;
      ({ clientX: x, clientY: y } = e.touches[0]);
      timer = window.setTimeout(() => {
        timer = 0;
        const ev = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 2 });
        took = !at.dispatchEvent(ev);
      }, HOLD_MS);
    };
    const move = (e: TouchEvent) => {
      const t = e.touches[0];
      if (t && Math.hypot(t.clientX - x, t.clientY - y) > HOLD_SLOP) drop();
    };
    // Prevented, the lift makes no click: the row under the menu stays unopened.
    const end = (e: TouchEvent) => { drop(); if (took) { took = false; e.preventDefault(); } };
    document.addEventListener("touchstart", start, { passive: true });
    document.addEventListener("touchmove", move, { passive: true });
    document.addEventListener("touchend", end, { passive: false });
    document.addEventListener("touchcancel", drop);
    return () => {
      drop();
      document.removeEventListener("touchstart", start);
      document.removeEventListener("touchmove", move);
      document.removeEventListener("touchend", end);
      document.removeEventListener("touchcancel", drop);
    };
  }, [on]);
}
