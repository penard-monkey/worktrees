import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, listen } from "../ipc";
import { ShellPane } from "../TerminalPane";
import { useEngine } from "../EngineGate";
import * as Icons from "../icons";

// A dock shell is just a ShellPane now — the backend spawns-or-reattaches on
// open, keyed by repo+slug+index (the webview never names one), so there's no
// separate "create the session first" round trip to wait on.

// Terminal tab: several shells per place. Tabs are restored from the shells the
// backend still has running — within a session that survives dock closes and
// place switches, but NOT an app restart (the PTYs are ours, nothing outlives
// the process). A live place defaults to one shell, a closed place to none.
// Only the active shell is mounted; the rest keep running detached, and their
// output is replayed from the backend's ring buffer when you flip back.
// `addToken` bumps → add a tab (⌘⇧T from the global handler).
//
// Inline tab-rename box. Module scope with props, per CLAUDE.md: defined inside
// TerminalTabs it would get a new identity on every render and lose focus after
// the first keystroke. Enter / blur commit, Esc cancels; keys are stopped from
// reaching the global shortcut handler (Esc there closes sheets).
function TermTabRename({ initial, onCommit, onCancel }: {
  initial: string; onCommit: (name: string) => void; onCancel: () => void;
}) {
  const [text, setText] = useState(initial);
  const ref = useRef<HTMLInputElement | null>(null);
  const settled = useRef(false); // Esc unmounts → don't let a trailing blur commit
  useEffect(() => { ref.current?.focus(); ref.current?.select(); }, []);
  const commit = () => { if (settled.current) return; settled.current = true; onCommit(text.trim()); };
  return (
    <input
      ref={ref} className="termtab-rename" value={text} spellCheck={false}
      onChange={(e) => setText(e.currentTarget.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") { e.preventDefault(); commit(); }
        else if (e.key === "Escape") { e.preventDefault(); settled.current = true; onCancel(); }
      }}
    />
  );
}

export function TerminalTabs({ repo, slug, sessionUp, termVersion, focusToken, addToken, hydratedTick, names, onRename, tabs, onTabs, activeTab, onActiveTab, goto, onFront, onError, root, onOpenPath, findOpen, findToken, onFindClose }: {
  repo: string; slug: string; sessionUp: boolean; termVersion: number; focusToken: number; addToken: number;
  /** ⌘-clickable paths in the shells (see `TermLinks`). No `onOpenPath`, no
   *  links: a workspace's shells have no Files tab to open one in. */
  root: string; onOpenPath?: (path: string, line?: number, col?: number) => void;
  /** Bumped once, when persisted settings land — see the restore below. */
  hydratedTick: number;
  names: Record<number, string>; onRename: (index: number, name: string | null) => void;
  tabs: number[]; onTabs: (ids: number[]) => void;
  activeTab: number | null; onActiveTab: (index: number | null) => void;
  /** Navigation history putting a tab back in front. `seq` makes a repeat a new
   *  request. A tab that is gone is not resurrected: the front tab stays. */
  goto?: { id: number; seq: number } | null;
  /** The tab actually in front, every time it changes — restore and fallback
   *  included, which `onActiveTab` deliberately is not. What history records.
   *  `undefined` = not known yet (restoring, or unmounted); `null` = no tab. */
  onFront?: (repo: string, slug: string, id: number | null | undefined) => void;
  onError: (e: unknown) => void;
  /** ⌘F goes to whichever shell tab is showing — only that one is mounted */
  findOpen?: boolean; findToken?: number; onFindClose?: () => void;
}) {
  const [ids, setIds] = useState<number[] | null>(null); // null = restoring
  const [active, setActive] = useState<number | null>(null);
  // exited-but-kept tabs (see the shell:exit listener below) — declared here so
  // the restore can seed it: the exit EVENT is transient and a shell that died
  // while the dock was closed had no listener, so liveness rides on the restore
  const [dead, setDead] = useState<number[]>([]);
  // Bumped when the place's session comes back UP, to re-run the restore below
  // (see the effect that watches `sessionUp`).
  const [upToken, setUpToken] = useState(0);
  const idsRef = useRef<number[]>([]);
  idsRef.current = ids ?? [];
  // Read by the restore and by the stable callbacks below, which must NOT be
  // rebuilt when the remembered tab changes — same reason `names` has a ref.
  const activeTabRef = useRef(activeTab);
  activeTabRef.current = activeTab;
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;
  const onTabsRef = useRef(onTabs);
  onTabsRef.current = onTabs;
  /** Change the tab strip AND remember it, so the tabs you opened are still
   *  there after a restart. Only deliberate edits go through here: the restore
   *  must not write, or a place visited while its session is down would record
   *  the empty strip it is correctly showing.
   *
   *  `shown` and `remembered` are separate because they legitimately differ. A
   *  place whose session is down shows NO tabs — remembered ones are gated out,
   *  since resurrecting tabs for a dead session would be a lie — so if a
   *  deliberate edit wrote the visible strip, the first "+ new terminal" there
   *  would record `[1]` over the `[1,2,3]` you actually have. Callers pass what
   *  to display and, separately, what the record should become. */
  const commitIds = useCallback((shown: number[], remembered: number[]) => {
    setIds(shown);
    onTabsRef.current(remembered);
  }, []);
  /** Sorted union — the record must never lose a tab it already knew about. */
  const withRemembered = (list: number[]) =>
    [...new Set([...tabsRef.current, ...list])].sort((a, b) => a - b);
  const onActiveTabRef = useRef(onActiveTab);
  onActiveTabRef.current = onActiveTab;
  /** Change tabs AND remember it. Every path that moves the front tab goes
   *  through here, so "what I was looking at" is whatever the user last did. */
  const pick = useCallback((id: number | null) => {
    setActive(id);
    onActiveTabRef.current(id);
  }, []);
  const restoringRef = useRef(true);
  const onFrontRef = useRef(onFront);
  onFrontRef.current = onFront;
  const front = ids === null ? undefined : active;
  useEffect(() => {
    onFrontRef.current?.(repo, slug, front);
    // Unmounting (the dock left the Terminal tab) makes it unknown again, or the
    // next mount's first render would read the old front as already restored.
    return () => onFrontRef.current?.(repo, slug, undefined);
  }, [repo, slug, front]);
  // While the restore is in flight there is nothing to pick from — it reads
  // `activeTab`, which history has already written, so it lands there itself.
  useEffect(() => {
    if (!goto || restoringRef.current) return;
    if (idsRef.current.includes(goto.id)) pick(goto.id);
  }, [goto?.seq, pick]);
  // names is read by the restore, which must NOT re-run on every rename
  const namesRef = useRef(names);
  namesRef.current = names;
  const [editing, setEditing] = useState<number | null>(null);
  const labelOf = (id: number) => names[id] || `sh ${id}`;

  // Restore tabs from the live shell registry on mount / place change, UNIONed
  // with the strip this place had last time. Shells do not outlive the app, so
  // that remembered strip is what brings a tab back at all: activating it
  // mounts ShellPane, which spawns a fresh shell — in the tab's LAST directory,
  // which the backend remembers separately (shell-cwds.json). The union is
  // gated on a live session, so a closed place still shows nothing.
  //
  // `names` is unioned in as well, purely for installs that predate the strip
  // being remembered: their only record of a tab is the fact it was named.
  useEffect(() => {
    let alive = true;
    restoringRef.current = true;
    setIds(null); setActive(null); setDead([]); setEditing(null);
    invoke<{ index: number; dead: boolean }[]>("list_shell_sessions", { repo, slug })
      .then((existing) => {
        if (!alive) return;
        const isTab = (n: number) => Number.isInteger(n) && n > 0;
        const remembered = sessionUp
          ? [...tabsRef.current.filter(isTab), ...Object.keys(namesRef.current).map(Number).filter(isTab)]
          : [];
        const union = [...new Set([...existing.map((t) => t.index), ...remembered])].sort((a, b) => a - b);
        const list = union.length ? union : (sessionUp ? [1] : []);
        setDead(existing.filter((t) => t.dead).map((t) => t.index));
        // The remembered tab, if it is still one of the tabs — it can have been
        // closed, or belong to a session that is now down. Restoring does NOT
        // write the fallback back: a place whose remembered tab is temporarily
        // absent should find it again next time, not have it overwritten.
        const want = activeTabRef.current;
        setIds(list); setActive(want != null && list.includes(want) ? want : list[0] ?? null);
        restoringRef.current = false;
      })
      .catch((e) => {
        if (!alive) return;
        setIds(sessionUp ? [1] : []); setActive(sessionUp ? 1 : null); restoringRef.current = false; onError(e);
      });
    return () => { alive = false; };
    // sessionUp intentionally excluded — its transitions are handled below so a
    // flip doesn't clobber the user's tabs mid-session. `upToken` is that
    // handling for down→up: a fresh restore, rather than the raw flip.
    //
    // `hydratedTick` is here for the reason the Files viewer's restore already
    // depends on it: the settings layout effect AWAITS an invoke, so a place
    // entered before it resolves reads DEFAULTS' empty `term_tabs`/
    // `term_tab_names`. The union is then empty and the restore falls back to a
    // single unnamed `sh 1` — while the real strip sits untouched on disk,
    // because the restore deliberately never writes its fallback back. Nothing
    // else re-runs it, so the tabs stay gone until you leave the place and
    // return. Re-running on hydration is safe: the union includes the live
    // shells, so a tab added in that window survives it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repo, slug, upToken, hydratedTick]);

  // When the place's session goes DOWN, Close swept its dock shells too (same
  // rule as the tmux era: scratch shells die with the place) — clear the tabs so
  // the dock reflects reality instead of resurrecting dead ones.
  const prevUp = useRef(sessionUp);
  useEffect(() => {
    if (prevUp.current && !sessionUp) { setIds([]); setActive(null); }
    // …and the other direction, which nothing used to handle: this component is
    // keyed on the PLACE, so entering a place whose session was down does not
    // remount it and the mount-only restore never runs again. The strip stayed
    // empty until you switched places — with the remembered tabs sitting right
    // there in ui-state.json, which reads as the feature being broken.
    if (!prevUp.current && sessionUp) setUpToken((t) => t + 1);
    prevUp.current = sessionUp;
  }, [sessionUp]);

  // A shell that exits on its own (you typed `exit`, or it died) keeps its tab
  // and says so — a tab that silently vanished would look like a bug, and the
  // scrollback is often the thing you wanted to read. (`dead` state lives above,
  // next to `ids`, because the restore seeds it too.)
  useEffect(() => {
    const un = listen<{ repo: string; slug: string; index: number }>("shell:exit", (e) => {
      if (e.payload.repo !== repo || e.payload.slug !== slug) return;
      setDead((d) => (d.includes(e.payload.index) ? d : [...d, e.payload.index]));
    });
    return () => { un.then((f) => f()); };
  }, [repo, slug]);

  const restartTab = (id: number) => {
    // keepCwd — this closes the DEAD shell to make room for a new one in the
    // same tab, so the tab keeps the directory it was last in.
    invoke("close_shell_session", { repo, slug, index: id, keepCwd: true }).catch(onError);
    setDead((d) => d.filter((x) => x !== id));
    setRestartToken((t) => t + 1); // remount the pane → shell_open spawns afresh
  };
  const [restartToken, setRestartToken] = useState(0);
  // A new connection to the engine re-attaches the shell (its key carries it):
  // the same remount a restart uses, and the ring replays behind its seam.
  const engineGen = useEngine().gen;

  const addTab = useCallback(() => {
    if (restoringRef.current) return; // don't add a tab the restore is about to overwrite
    // Numbered above every index this place KNOWS about, not just the ones on
    // screen. With the session down the strip is empty by design while the
    // record still holds [1,2,3], and picking `max(shown)+1` handed the new tab
    // index 1 — so it appeared already wearing tab 1's name and its shell
    // opened in tab 1's remembered directory. A brand-new tab impersonating a
    // tab you cannot see reads as the app being haunted.
    const known = withRemembered(idsRef.current);
    const cur = idsRef.current;
    const next = (known.length ? Math.max(...known) : 0) + 1;
    const shown = [...cur, next];
    commitIds(shown, withRemembered(shown));
    pick(next);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [commitIds, pick]);

  // ⌘T / ⌘⇧T → add a tab. Skip the initial token value so mounting doesn't add
  // one — which is also what lets ⌘T bump the token in the same render that
  // MOUNTS this component (opening the dock on the Terminal tab) without the
  // restore and the bump both producing a tab.
  const firstTok = useRef(true);
  useEffect(() => {
    if (firstTok.current) { firstTok.current = false; return; }
    addTab();
  }, [addToken, addTab]);

  const closeTab = (id: number) => {
    // the tab is going away, so the backend drops its remembered directory too
    // (the counterpart of dropping its name, just below)
    invoke("close_shell_session", { repo, slug, index: id, keepCwd: false }).catch(onError);
    onRename(id, null); // an explicitly closed tab drops its name — otherwise it
                        // would be seeded straight back on the next restore
    const remaining = idsRef.current.filter((x) => x !== id);
    commitIds(remaining, withRemembered(remaining).filter((x) => x !== id));
    if (active === id) pick(remaining.length ? remaining[remaining.length - 1] : null);
  };

  if (ids === null) return <div className="tree-note">…</div>;

  return (
    <div className="termtabs">
      <div className="termtab-strip">
        {ids.map((id) => (
          <span key={id} className={"termtab" + (active === id ? " on" : "") + (dead.includes(id) ? " dead" : "")}>
            {editing === id ? (
              <TermTabRename
                initial={labelOf(id)}
                onCommit={(name) => { onRename(id, name && name !== `sh ${id}` ? name : null); setEditing(null); }}
                onCancel={() => setEditing(null)}
              />
            ) : (
              <button className="termtab-label" data-track="dock.term.tab" title={dead.includes(id) ? "process exited" : "double-click to rename"}
                onClick={() => pick(id)} onDoubleClick={() => setEditing(id)}>{labelOf(id)}</button>
            )}
            <button className="termtab-x" title="close shell" onClick={() => closeTab(id)}><Icons.X size={11} /></button>
          </span>
        ))}
        <button className="termtab-add" title="new terminal (⌘T)" onClick={addTab}><Icons.Plus size={13} /></button>
      </div>
      {active != null ? (
        dead.includes(active) ? (
          <div className="term-empty">
            <div className="term-empty-card">
              <div className="te-title">{labelOf(active)} — process exited</div>
              <button className="enter-btn" onClick={() => restartTab(active)}>Restart shell</button>
            </div>
          </div>
        ) : (
          <ShellPane key={repo + "|" + slug + ":" + active + ":" + restartToken + ":" + engineGen} repo={repo} slug={slug}
            index={active} termVersion={termVersion} focusToken={focusToken}
            root={root} onOpenPath={onOpenPath} onError={onError}
            findOpen={findOpen} findToken={findToken} onFindClose={onFindClose} />
        )
      ) : (
        <div className="term-empty">
          <div className="term-empty-card">
            <div className="te-title">No shells</div>
            <button className="enter-btn with-icon" onClick={addTab}><Icons.Plus size={13} /> new terminal</button>
          </div>
        </div>
      )}
    </div>
  );
}

