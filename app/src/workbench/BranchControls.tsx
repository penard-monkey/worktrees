import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "../ipc";

import * as Icons from "../icons";
import { useEscape } from "../useEscape";

// Rename-in-place for the space header's name.
//
// ⚠ MODULE SCOPE, and it has to be: a component defined inside App() gets a new
// identity on every render, so React would unmount and recreate this input —
// and the 3s poll renders App constantly. It would lose focus, the caret, and
// any partial edit, roughly once per keystroke's worth of polling.
//
// Uncontrolled + committed on blur, matching the note strip. Enter commits,
// Escape reverts; both blur, so `done` guards against the blur handler firing a
// second commit after the key already handled it.
export function TitleEditor({ initial, slug, onCommit, onCancel }: {
  initial: string;
  slug: string;
  onCommit: (v: string) => void;
  onCancel: () => void;
}) {
  const done = useRef(false);
  return (
    <input
      className="title-input"
      defaultValue={initial}
      autoFocus
      spellCheck={false}
      aria-label={`Name for ${slug}`}
      placeholder={slug}
      onFocus={(e) => e.currentTarget.select()}
      onBlur={(e) => { if (!done.current) { done.current = true; onCommit(e.currentTarget.value); } }}
      onKeyDown={(e) => {
        if (e.key === "Enter") { done.current = true; onCommit(e.currentTarget.value); }
        else if (e.key === "Escape") { done.current = true; onCancel(); }
        else return;
        e.preventDefault();
        e.stopPropagation(); // never let Enter/Escape reach the global keydown
      }}
    />
  );
}

// ── branch combobox ──
//
// A combobox, NOT a <select>: `switch` is DWIM — local branch → switch,
// remote-only → track it, anything else → create it off the default base — so a
// picker that only offered existing branches would delete the create path.
// Typing stays first-class; the list just means you no longer have to remember
// the name.
//
// The ▾ is not decoration. Without it this is an input with a placeholder and
// nothing anywhere says a list exists — the popover opened on FOCUS, which you
// can only discover by clicking into a box you believe you have to type into.
//
// Module scope with props, per CLAUDE.md: it holds local state and input focus,
// both of which a component defined inside App() would lose on every render.
// The TEXT is deliberately the parent's: the switcher clears it only on a
// SUCCESSFUL switch, which is knowledge this component does not have.
export type BranchList = { branches: string[]; current: string; default_base: string };

export function BranchCombo({
  value, data, placeholder, exclude, inputClass, ariaLabel, testid,
  drop = "up", allowCreate = true, disabled = false, autoFocus = false, openOnFocus = true,
  onChange, onOpen, onCommit,
}: {
  value: string;
  /** null = not loaded yet (the pop says so). The PARENT owns the fetch: one
   *  list can back two fields, and only the parent knows when to invalidate. */
  data: BranchList | null;
  placeholder: string;
  /** A branch to drop from the list — the switcher hides the one you are on. */
  exclude?: string;
  inputClass: string;
  ariaLabel: string;
  testid?: string;
  /** Which way the popover grows. "up" for the status bar (last row of the
   *  window); "down" inside a dialog, where up would leave the box off-screen. */
  drop?: "up" | "down";
  /** The DWIM "create X off base" row. Off for a field that must name something
   *  that ALREADY resolves — a base is a start point, not a thing to invent. */
  allowCreate?: boolean;
  disabled?: boolean;
  autoFocus?: boolean;
  /** Whether merely focusing the field opens the list. True in the status bar,
   *  where the field exists to be typed in and the pop has empty space above it.
   *  False in a dialog: the branch field autofocuses on open, and a list dropped
   *  over the fields below it before you have typed anything hides the very
   *  things the dialog was built to show. Typing and the ▾ still open it. */
  openOnFocus?: boolean;
  onChange: (v: string) => void;
  /** First open / first keystroke — the parent's cue to fetch lazily. */
  onOpen: () => void;
  /** Enter, or a row picked with the mouse. */
  onCommit: (v: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [hi, setHi] = useState(0);
  const boxRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  // Per-INSTANCE ids: two combos can be on screen at once (the dialog's Branch
  // and Base), and a duplicated id would point every input's activedescendant
  // at the same list.
  const uid = useId();
  const listId = `${uid}-list`;
  const optId = (i: number) => `${uid}-opt-${i}`;

  const q = value.trim();
  const matches = (data?.branches ?? [])
    .filter((b) => b !== exclude && b.toLowerCase().includes(q.toLowerCase()))
    .slice(0, 50);
  const exact = matches.some((b) => b === q);
  const creating = allowCreate && q.length > 0 && !exact;
  // the create row is last, so ↓ from the top walks real branches first
  const options: { branch: string; create: boolean }[] = [
    ...matches.map((b) => ({ branch: b, create: false })),
    ...(creating ? [{ branch: q, create: true }] : []),
  ];
  // The highlighted row. `hi` is where the arrows and the pointer left it, and
  // the list can shrink under it (a re-read of the branches), so every index
  // into `options` uses `at`: the row drawn lit, the row announced and the row
  // Enter commits are one row, and it exists. -1 = no rows.
  const at = Math.min(hi, options.length - 1);

  // One row, and it is the exact thing already typed: there is nothing to pick.
  // Left visible it would cover whatever sits under the field — in the dialog
  // that is the verdict line, i.e. the answer you typed the branch to get.
  const useless = options.length === 1 && !options[0].create && options[0].branch === q;
  const showPop = open && !useless;
  // Only a VISIBLE pop owns Escape: while it shows, it is above the dialog
  // hosting this field on the Escape stack, so one press closes the list and
  // not the dialog; once it is gone the dialog gets the next press.
  useEscape(() => setOpen(false), showPop);

  const commit = (branch: string) => {
    const b = branch.trim();
    if (!b) return;
    setOpen(false);
    onCommit(b);
  };

  const show = () => { setOpen(true); onOpen(); };

  // click-away — the popover floats over the terminal, so it must not linger
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!boxRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  // ⚠ Every branch below tests `showPop`, NEVER `open`. The suppression above
  // leaves `open` true while nothing is on screen, and a key handler that
  // believed `open` would let an INVISIBLE popover eat the keypress: Enter on
  // the sole exact match (i.e. checking out an existing branch, the common
  // case) silently committed the value it already had and swallowed the submit,
  // and Escape closed a popover the user could not see instead of the dialog.
  // Both then needed a second press that looked like the first had been ignored.
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!showPop) { show(); return; }
      const d = e.key === "ArrowDown" ? 1 : -1;
      // From the row on screen, not from a stale index past the end of the list.
      const n = options.length;
      setHi((i) => (n ? (Math.min(i, n - 1) + d + n) % n : 0));
      return;
    }
    if (e.key === "Enter") {
      // A highlighted row wins; otherwise the raw text does, so Enter still
      // works exactly as it did before the list existed.
      commit(showPop && at >= 0 ? options[at].branch : value);
      // Picking from a VISIBLE list is the whole keypress. Without this the
      // dialog hosting the field would also read it as "submit", so choosing a
      // branch would create the worktree before you had touched base or name.
      // No visible list lets it through, which is what makes Enter still submit.
      if (showPop) e.stopPropagation();
    }
  };

  return (
    <div className={"combo" + (drop === "down" ? " down" : "") + (disabled ? " off" : "")} ref={boxRef}>
      <input
        ref={inputRef}
        className={inputClass}
        placeholder={placeholder}
        value={value}
        role="combobox"
        aria-expanded={showPop}
        aria-label={ariaLabel}
        aria-autocomplete="list"
        aria-controls={showPop ? listId : undefined}
        // Focus never leaves the input, so WITHOUT this the arrow keys are
        // silent to a screen reader and Enter commits a row it never announced.
        aria-activedescendant={showPop && at >= 0 ? optId(at) : undefined}
        data-testid={testid}
        spellCheck={false}
        autoCapitalize="off"
        autoCorrect="off"
        disabled={disabled}
        autoFocus={autoFocus}
        onFocus={() => { if (openOnFocus) show(); else onOpen(); }}
        onChange={(e) => { onChange(e.currentTarget.value); setHi(0); show(); }}
        onKeyDown={onKey}
      />
      <button
        className="combo-caret"
        type="button"
        tabIndex={-1}
        disabled={disabled}
        title="show branches"
        aria-label="show branches"
        // Never let the caret take focus off the field — a click that blurs the
        // input while opening its own popover reads as the list flickering.
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => { if (open) { setOpen(false); return; } show(); inputRef.current?.focus(); }}
      >
        <Icons.ChevronDown size={12} />
      </button>
      {showPop && (
        // The notes sit OUTSIDE the listbox: a `role="listbox"` may only contain
        // options, and "loading branches…" is not one.
        <div className="combo-pop">
          {data === null && <div className="combo-note">loading branches…</div>}
          {data !== null && options.length === 0 && (
            <div className="combo-note">{data.branches.length ? "no branch matches" : "no other branches"}</div>
          )}
          <div role="listbox" id={listId} aria-label={ariaLabel}>
            {options.map((o, i) => (
              <button
                key={(o.create ? "new:" : "b:") + o.branch}
                id={optId(i)}
                className={"combo-item" + (i === at ? " hi" : "") + (o.create ? " create" : "")}
                role="option"
                aria-selected={i === at}
                // mousedown, not click: the input's blur would tear the row out
                // from under the click
                onMouseDown={(e) => { e.preventDefault(); commit(o.branch); }}
                onMouseEnter={() => setHi(i)}
              >
                {o.create ? (
                  <>create <b>{o.branch}</b> off {data?.default_base}</>
                ) : (
                  o.branch
                )}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

// Status-bar branch switcher — the combo above plus the one thing it cannot
// know: whether the switch it just asked for actually landed (the text is
// cleared only if it did).
/** The branch chip in the place header, which is also the branch SWITCHER.
 *
 *  It used to be a combobox parked in the status bar under the terminal. That
 *  row is gone unless it is hosting the usage meter, and a control you can only
 *  reach in one of four Appearance settings is not a control — so the chip that
 *  already names the branch became the thing you click to change it.
 *
 *  `showText` is the header's `showBranch`: false when the branch equals the
 *  slug, which is most worktrees. The button stays either way and drops to the
 *  icon alone there, because the name beside it is already the branch's name. */
export function HeaderBranch({ repo, slug, branch, showText, onSwitch, onError }: {
  repo: string; slug: string;
  branch: string | null;
  showText: boolean;
  onSwitch: (branch: string) => Promise<boolean>;
  onError: (e: unknown) => void;
}) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [data, setData] = useState<BranchList | null>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);
  // In flight, so `data` is still null — without this the first open can fire
  // TWO `git for-each-ref`: the click calls load(), and the combo's autofocus
  // re-enters onOpen before the first invoke has resolved. Cleared in `finally`
  // so a FAILED read is retried on the next open.
  const loading = useRef(false);

  // FIXED, not absolute, and focused with `preventScroll`. Both halves are load-
  // bearing, and both were found by hit-testing rather than by looking:
  //
  //  · `.identity` is `overflow: hidden`, so an absolutely-positioned popover
  //    anchored inside it is CLIPPED to a 17px-tall strip — the combo's own
  //    branch list dropped clean out of the box, invisible and unclickable,
  //    while `getBoundingClientRect` still reported a perfectly sensible box.
  //  · focusing the input then made the browser scroll `.identity` (hidden is
  //    still programmatically scrollable) to reveal it, which pushed the place
  //    NAME off the left of the header. `preventScroll` is what stops that.
  useLayoutEffect(() => {
    if (!open) { setPos(null); return; }
    const place = () => {
      const w = wrapRef.current, p = popRef.current;
      if (!w || !p) return;
      const wr = w.getBoundingClientRect();
      const pw = p.offsetWidth;
      const m = 8;
      setPos({
        left: Math.max(m, Math.min(wr.left, window.innerWidth - pw - m)),
        top: wr.bottom + 6,
      });
    };
    place();
    const ro = new ResizeObserver(place);
    if (popRef.current) ro.observe(popRef.current);
    window.addEventListener("resize", place);
    popRef.current?.querySelector("input")?.focus({ preventScroll: true });
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", place);
    };
  }, [open]);
  // The combo owns Escape while its LIST is showing (it sits above this entry
  // on the Escape stack); the next press reaches here and closes the popover.
  // Two presses with the list open, one without — and never a bare field left
  // behind with no key to dismiss it.
  useEscape(() => setOpen(false), open);

  // Reset when the place changes — a half-typed branch belongs to the place it
  // was typed in. (App also keys this component by place, so this is the belt;
  // the key is the braces.)
  useEffect(() => { setText(""); setData(null); setOpen(false); }, [repo, slug]);

  // Lazy: one `git for-each-ref` when the switcher is first opened, not on every
  // place selection.
  const load = () => {
    if (data || loading.current) return;
    loading.current = true;
    invoke<BranchList>("list_branches", { repo, slug })
      .then(setData)
      .catch(onError)
      .finally(() => { loading.current = false; });
  };

  return (
    <div className="branch-wrap" ref={wrapRef}>
      <button
        type="button"
        className={"branch btn" + (showText ? " hi" : "")}
        data-testid="branch-chip"
        aria-label="switch branch"
        aria-expanded={open}
        title={`on ${branch ?? "?"} — click to switch branch`}
        onClick={() => { if (!open) load(); setOpen((v) => !v); }}
      >
        <Icons.GitBranch size={12} />
        {showText && <span className="branch-name">{branch}</span>}
        <span className="branch-caret">▾</span>
      </button>
      {open && (
        <>
          {/* The app's own outside-click catcher, so this popover closes the way
              every other one does. `body.dragging` neutralises it. */}
          <div className="menu-catch" onClick={() => setOpen(false)} />
          <div
            className="branch-pop"
            ref={popRef}
            // Off-screen until the first measurement lands, so it is never
            // painted at 0,0 for a frame on its way to the chip.
            style={pos ? { left: pos.left, top: pos.top } : { left: -9999, top: -9999 }}
          >
            <BranchCombo
              value={text}
              data={data}
              placeholder="switch branch…"
              exclude={data?.current}
              inputClass="switchto"
              ariaLabel="switch branch"
              testid="switch-branch"
              // "down", not the status bar's "up": the header is the FIRST row of
              // the window, and a list opening upward from here has nowhere to go.
              drop="down"
              onChange={setText}
              onOpen={load}
              onCommit={async (b) => {
                if (!(await onSwitch(b))) return;
                setText("");
                // The list is now stale in the one way that shows: `current` still
                // names the branch we just LEFT, so reopening would hide it and
                // offer the branch we are on. Drop it and let the next open re-read.
                setData(null);
                setOpen(false);
              }}
            />
          </div>
        </>
      )}
    </div>
  );
}
