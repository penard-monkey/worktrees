import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { invoke } from './ipc';
import { useEscape } from './useEscape';
import { createLeftOff, emptyLeftOff, leftOutText, localDay, type Digest, type DigestArgs, type DigestRow, type LeftOffState } from './leftoff';
import * as Icons from './icons';

const fetchDigest = (args: DigestArgs) => invoke<Digest>('digest', { ...args });
const logDigest = (message: string) => { void invoke('log_event', { level: 'info', msg: `left off: ${message}` }).catch(() => {}); };

/** One row in the panel and on Home. Hue is a dot; every word uses text tokens. */
export function LeftOffRow({ row, highlighted = false, onPick }: { row: DigestRow; highlighted?: boolean; onPick: () => void }) {
  return <button className={'lop-row' + (highlighted ? ' highlighted' : '')} onClick={onPick} data-repo={row.repo} data-slug={row.slug}>
    <span className="lop-row-body">
      <span className="lop-project"><span className={'lop-dot ' + row.reason} aria-hidden />{row.project}</span>
      <span className="lop-title">{row.title}</span>
      <span className="lop-line">{row.line}</span>
    </span>
  </button>;
}

/** A return whose digest failed (a socket mid-reconnect at launch) is asked
 *  once more after this long, and then let go until the next return. */
const RETURN_RETRY_MS = 15_000;

export function useLeftOff(on: boolean, returned: { since: number } | null, shown: () => void, select: (repo: string, slug: string) => void, settled: () => void) {
  const [state, setState] = useState<LeftOffState>(emptyLeftOff);
  const callbacks = useRef({ shown, select, settled });
  callbacks.current = { shown, select, settled };
  const [controller] = useState(() => createLeftOff({
    day: localDay, fetch: fetchDigest, log: logDigest, change: setState,
    shown: () => callbacks.current.shown(), select: row => callbacks.current.select(row.repo, row.slug),
  }));
  useEffect(() => { controller.enable(on); return () => controller.dispose(); }, [controller, on]);
  useEffect(() => {
    if (!on || !returned) return;
    let gone = false, timer = 0;
    const done = (how: string) => { if (!gone && how !== 'stale') callbacks.current.settled(); };
    void controller.returned(returned.since).then(how => {
      if (gone) return;
      if (how !== 'error') { done(how); return; }
      timer = window.setTimeout(() => { if (!gone) void controller.returned(returned.since).then(done); }, RETURN_RETRY_MS);
    });
    return () => { gone = true; window.clearTimeout(timer); };
  }, [controller, on, returned]);
  useEffect(() => {
    if (!on || !state.day) return;
    // Calendar midnight, including 23/25-hour DST days. A late timer after sleep
    // still compares the current local day before keeping an icon alive.
    const midnight = new Date(); midnight.setHours(24, 0, 0, 0);
    const timer = window.setTimeout(controller.expire, midnight.getTime() - Date.now() + 1);
    return () => window.clearTimeout(timer);
  }, [controller, on, state.day]);
  return { state, controller };
}

export function LeftOffPanel({ state, controller, anchor, side, avoidBubble = false }: {
  state: LeftOffState; controller: ReturnType<typeof createLeftOff>; anchor: HTMLElement | null; side: 'left' | 'right';
  /** The update bubble is up. It shares this corner (both grow up from the
   *  rail), so the panel sits above it rather than under it. */
  avoidBubble?: boolean;
}) {
  const [position, setPosition] = useState<{ x: number; bottom: number } | null>(null);
  // Escape is the panel's only while focus is inside it (the owner, 2026-12-06).
  // It opens without taking focus, beside a terminal or a composer whose Esc
  // (interrupting Claude, leaving vim) must still reach them, and it can open
  // late over a dialog whose own Escape must still close it. On the stack only
  // while focused, it is the top entry exactly then. The close button always works.
  const [focusIn, setFocusIn] = useState(false);
  useEscape(controller.shrink, focusIn);
  const boxRef = useRef<HTMLElement | null>(null);
  // Focus can leave with no blur: WebKit fires no focusout when the focused
  // element is removed (a row replaced by What else), so after every render the
  // panel checks it still holds focus, and while it believes so, focus landing
  // anywhere else (the terminal, a composer) gives Escape back at once.
  useEffect(() => {
    if (focusIn && !boxRef.current?.contains(document.activeElement)) setFocusIn(false);
  });
  useEffect(() => {
    if (!focusIn) return;
    const away = (e: FocusEvent) => { if (!boxRef.current?.contains(e.target as Node | null)) setFocusIn(false); };
    document.addEventListener('focusin', away, true);
    return () => document.removeEventListener('focusin', away, true);
  }, [focusIn]);
  useLayoutEffect(() => {
    if (!anchor) return;
    const bubble = avoidBubble ? document.querySelector<HTMLElement>('[data-testid=update-bubble]') : null;
    const place = () => {
      const r = anchor.getBoundingClientRect();
      let bottom = Math.max(8, window.innerHeight - r.bottom);
      // Until the bubble has placed itself it is hidden and its box means nothing.
      if (bubble?.isConnected && bubble.style.visibility !== 'hidden') {
        bottom = Math.max(bottom, window.innerHeight - bubble.getBoundingClientRect().top + 8);
      }
      setPosition({ x: side === 'left' ? r.right + 10 : window.innerWidth - r.left + 10, bottom });
    };
    place();
    const observer = new ResizeObserver(place);
    observer.observe(anchor.parentElement ?? anchor);
    // Its first notification comes after the bubble's own layout effect has
    // placed it, and again whenever its text changes its height.
    if (bubble) observer.observe(bubble);
    window.addEventListener('resize', place);
    return () => { observer.disconnect(); window.removeEventListener('resize', place); };
  }, [anchor, side, avoidBubble]);
  const page = state.page;
  if (!page) return null;
  const leftOut = leftOutText(page.left_out);
  return <section ref={boxRef} className="lop-panel" aria-label="Where you left off" data-testid="left-off-panel"
    onFocus={() => setFocusIn(true)}
    onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setFocusIn(false); }}
    style={position ? { [side]: position.x, bottom: position.bottom, maxHeight: `calc(100vh - ${position.bottom + 8}px)` } : { visibility: 'hidden' }}>
    <div className="lop-head"><h2>Where you left off</h2><button className="icon-btn" aria-label="Shrink where you left off" title="Shrink to the rail" onClick={controller.shrink}><Icons.X size={14} /></button></div>
    <div className="lop-rows">{page.rows.map((row, i) => <LeftOffRow key={JSON.stringify([row.repo, row.slug])} row={row} highlighted={state.highlight === i} onPick={() => controller.pick(i)} />)}</div>
    {leftOut && <p className="lop-note">{leftOut}</p>}
    {state.exhausted && <p className="lop-note">That’s everything for now.</p>}
    <div className="lop-actions"><button className="ctrl" onClick={controller.next}>Next</button><button className="ctrl" disabled={state.busy} onClick={() => void controller.more()}>{state.exhausted ? 'First page again' : 'What else'}</button></div>
  </section>;
}

/** Home's section. With `on` false it is exactly `children` (the resume list)
 *  and asks nothing. On, it asks the digest (no since: the current ranked
 *  list) and keeps `children` until the answer has rows, so a pending read,
 *  an error, a host from before the row or an empty answer all leave Home as
 *  it was. */
export function LeftOffHome({ on, select, children }: { on: boolean; select: (repo: string, slug: string) => void; children: ReactNode }) {
  const [page, setPage] = useState<Digest | null>(null);
  useEffect(() => {
    if (!on) { setPage(null); return; }
    let gone = false;
    fetchDigest({ limit: 5 }).then(page => {
      if (gone) return;
      if (page.rows.length) setPage(page);
      else logDigest('empty Home digest');
    }).catch(e => { if (!gone) logDigest(`Home: ${String(e)}`); });
    return () => { gone = true; };
  }, [on]);
  if (!on || !page) return <>{children}</>;
  const leftOut = leftOutText(page.left_out);
  return <section className="lop-home" aria-label="Where you left off" data-testid="left-off-home">
    <div className="resume-h">WHERE YOU LEFT OFF</div>
    <div className="lop-rows">{page.rows.map(row => <LeftOffRow key={JSON.stringify([row.repo, row.slug])} row={row} onPick={() => select(row.repo, row.slug)} />)}</div>
    {leftOut && <p className="lop-note">{leftOut}</p>}
  </section>;
}
