# Ideas in the main window, and pop-out for everything

Research lane `research/ideas-in-main-window`, 2026-12-03, for the owner's ask of
the same day. Read only: no product code changed. Source references are to
`main` at `b8b653f7` (v0.57.0).

Revision 2, the same day, after the owner's answers:

- **D1** yes: a linked idea leaves the Ideas list, and an All ideas list stays.
- **D2** top of Workspaces, "maybe it should be a drawer?": worked out in §2.
- **D4** yes. **D6** yes: everything stays behind `beta_ideas`.
- **D7**: the whole workstream is the fast-follow. It ships when the owner is
  happy, so §0 is one workstream with an order, not a slice that ships early.
- **D3, D5** reopened: pop-out is now for EVERY selection (a lane, a workspace
  chat, an idea), as a window with the top bar, the centre and the right rail,
  and no left nav or left rail. §4 is rewritten for that.

## 0. Recommendation

**One workstream in seven steps. Ideas move into the main window behind a
drawer. Pop-out becomes a general "pane window", a second entry of the main
bundle that hosts the same workbench main draws. The Ideas window's separate
bundle is retired at the end, once ideas pop out through the pane window like
everything else.**

| # | Step | At its end | Size | Files |
|---|---|---|---|---|
| 1 | An idea's view in main | An idea is a selection: top bar, document, an idea-only rail. Back and Forward know it | M | `App.tsx`, `navHistory.ts`, new `app/src/ideas/IdeaView.tsx`, `wsview.ts`, `App.css` |
| 2 | The Ideas drawer | The rail's bulb and ⌘⇧I open a drawer over the nav: unlinked ideas, All ideas, search, New, Adopt, the row menu, drag onto a workspace to link | M | new `app/src/ideas/IdeasDrawer.tsx`; `App.tsx` (rail bulb, keys); `navdrag.ts` |
| 3 | Conversations in main | Talk an idea through beside its document. #746's bulb rows open here, not in the Ideas window | M | move `app/companion/IdeaChat.tsx`, `acterror.ts`, `ideaquote.ts` to `app/src/ideas/`; `IdeaConv.tsx`, `ideaconvs.ts` |
| 4 | Plans, relations, the acts between ideas | Relate, Merge, Split, Combine, Make a plan, Link, the plan's panel | M | move `PlanPanel.tsx`, `IdeaRelate.tsx` to `app/src/ideas/`; `plans.ts` |
| 5 | Lift the workbench out of App | Main draws the same screen through `app/src/workbench/`. Nothing visible changes | **L** | `App.tsx` lines 11127-12253 (the "space": header, terminal, chat, dock, lower slot, reading mode) and the state they read |
| 6 | The pane window | Right click, Pop out, on a place, a workspace chat or an idea. Many at once. A nav click focuses it. Close forgets. Back to main | M–L | new `app/pane.html`, `app/src/pane/main.tsx`; shim `pane.rs`, `capabilities/pane.json`, `winmenu.rs`, `winstate.rs`, `lib.rs`; `ipc.ts`'s `SHIM_COMMANDS`; `engine-route-check.mjs` |
| 7 | Retire the Ideas window | Ideas and memory files pop out through step 6. `app/companion/` is deleted | M | `app/companion/*`, `vite.companion.config.ts`, `companion.rs`, `companion.json`, 15 check scripts (§5) |

**Order and why.**

- Steps 1 to 4 are the ideas work, and need nothing from pop-out. The Ideas
  window's existing Float keeps working beside them.
- Step 5 is a pure refactor and the largest step. It can run in a lane of its
  own **beside** 1 to 4, from the start. Everything in step 6 waits on it.
- Step 6 builds the window once, for all three kinds.
- Step 7 deletes the old window last, so there is never a release with no way
  to float an idea.

If the owner later wants ideas without general pop-out, the cut is after step
4: ship 1 to 4 and keep the Ideas window's Float, with the three rules of §4.3
applied to it (a small change in `companion.rs` and `handoff.ts`).

## 1. How much already exists

**About half of "ideas in the main window" is on `main` today. Almost none of
general pop-out is.**

| Part | Where it is today | In the main window? |
|---|---|---|
| The editor (CodeMirror), loaded on first use | `app/src/doc/editor.ts`, reached only through `loadeditor.ts` | Yes |
| The document pane: Edit and Read, saving, conflicts, history | `app/src/doc/` (`MainDocument.tsx`, `DocumentPane.tsx`, `useDoc.ts`, `ideasave.ts`) | Yes, in a workspace's Plan and Ideas tabs |
| A LINKED idea, edited | `WorkspaceFrame.tsx` `IdeasSide`, `MainDocument` | Yes. Only inside a workspace view (`MainDoc` = `DocTarget & { ws: string; tab }`, `App.tsx:604`) |
| An UNLINKED idea | Ideas window only | **No.** `MainDoc` needs a `ws` |
| The list of all ideas, search, New, Adopt | `Companion.tsx` `IdeaList` | **No** |
| Float to the Ideas window, Dock back | `doc/handoff.ts` (`FLOAT`, `DOCK` over localStorage), `App.tsx:7392` | Yes, for one document |
| An idea's conversations | `app/companion/IdeaChat.tsx`, built on main's own `ChatPane` (`ChatPane.tsx:107`, prop `idea`) | **No.** The chat view is shared; its host is not |
| Bulb rows for a linked idea's conversations (#746) | `IdeaConv.tsx`, `ideaconvs.ts` | The rows yes. A click floats to the Ideas window (`App.tsx:7400`) |
| Relate, Merge, Split, Combine, Remove, versions | `Companion.tsx`, `IdeaRelate.tsx`, logic in `app/src/doc/ideasrelate.ts` | Logic shared; buttons the companion's |
| A place's workbench as a component | Inline in `App.tsx` (lines 11127-12253, about 1,100 lines of JSX, plus the state above it) | It IS main. **Not** reusable by another page yet |
| A second window that reaches serve | The companion: loopback, `neverStart` (`reconnect.ts:21`), its own capability | For one document only |

**Measured on the owner's host (MCP `ideas_list`, `list_workspaces`, today):**
7 documents, 5 ideas and 2 plans. All 7 are linked or assigned. "Jellyfin
Sharing" is linked to two workspaces. So "unlinked ideas" is an empty list
today, and the All ideas list is where every idea is found.

## 2. Where ideas are listed: a drawer, not a nav group

### 2.1 The two shapes

**A. A nav group** (revision 1's proposal), at the top of the Workspaces view:

```
 Workspaces │ All projects
 ▾ 💡 Ideas                          0   +
     All ideas (7) ▸
 ▾ ◈ Worktrees                       3   ⋯
     Memory · Plan · Ideas 3
     CHATS  ● Release order …
 ▾ ◈ Jellyfin                        1   ⋯
 ▸ ◈ Everything Else                 2
```

**B. A drawer** from the left rail's bulb, over the nav column:

```
 rail  drawer (the nav's width, over it)        main (unchanged)
 ┌──┐ ┌──────────────────────────────────┐ ┌─────────────────────────────
 │  │ │ Ideas                        + ✕ │ │ ‹ › ◈ Worktrees …
 │💡│ │ [ search ideas…               ]  │ │
 │● │ │ NOT LINKED                       │ │
 │  │ │   (none: all 7 are linked)       │ │
 │⊕ │ │ ALL                              │ │
 │  │ │ ◐ voice chat        Worktrees 1h │ │
 │⚙ │ │ ○ Jellyfin Sharing  2 ws     5d  │ │
 └──┘ │ ▤ Plan: Worktrees   Worktrees 6d │ │
      │ …                                │ │
      └──────────────────────────────────┘ └─────────────────────────────
```

### 2.2 What the drawer is

- **Opens from** the left rail's bulb (`ideas-rail`, `App.tsx:11003`, which
  today opens the Ideas window) and ⌘⇧I. Both toggle it. File → New Idea
  opens it with a new idea's title selected.
- **Covers** the nav column only: same width, same edge, drawn over it. The
  main area, the right rail and the dock do not move, so no terminal resizes
  (each distinct grid is a SIGWINCH, AGENTS.md). With the nav hidden
  (`hideNav`), it takes the nav's would-be width.
- **Holds** a search field, NOT LINKED (ideas and plans no workspace has),
  then ALL (every idea, each with the workspaces that link it), newest edited
  first. Multi-select, Combine, Adopt and the rows with a `problem` live here.
  This is the companion's `IdeaList`, moved.
- **A row** draws `IdeaGlyph` (its conversations' state), the title, its
  workspaces, the age, and ⇱ when it is popped out (§4).
- **Click a row**: the idea opens in main (§3) and the drawer closes. ⌥-click
  keeps it open.
- **Drag a row onto a workspace**: the drawer goes transparent to the pointer
  while a drag is armed (the `body.dragging .menu-catch` rule, AGENTS.md), so
  the nav's workspace headers under it take the drop. Linking needs no other
  door.
- **Closes on** Escape (one `useEscape` entry), a click outside, a pick, or the
  bulb again.
- **The bulb's dot** carries the drawer's roll-up: amber while any idea
  conversation waits (`ideaWaiting`, `App.tsx:5452`, which it already shows).
- **Both nav views.** It is not tied to Workspaces or All projects.

### 2.3 Compared

| | A. Nav group | B. Drawer |
|---|---|---|
| With the owner's data | One header, a count of 0, one link row | A list of 7 with search, one click from anywhere |
| Nav views | Workspaces only; All projects has none | Both |
| Always visible state | Its header's dot | The bulb's dot, which exists |
| Space | A permanent block above every workspace | None until asked |
| Search, multi-select, Combine | Need All ideas as a second screen in main | In the drawer itself |
| Drag to link | Rows sit beside the targets | Works through the transparent-on-drag rule |
| Code | A fixed header like `EverythingElseHeader`, rows in the nav's tree | One overlay component, the companion's list moved into it |
| New idea | The header's + | The drawer's +, ⌘⇧I, File → New Idea |
| What a real workspace offers that it must not (rename, color, add project, remove, reorder, MCP workspace tools) | Must be kept off a header that looks like one | Nothing looks like a workspace, so nothing to keep off |

**Recommendation: B, the drawer.** The group is empty for the owner today and
would mostly be a doorway to "All ideas" anyway, which is the drawer's own
content. The drawer keeps the bulb's meaning (Ideas live here), keeps the nav
about places and workspaces, and adds no fake workspace for MCP or the
workspace menu to be careful about. Linked ideas still show in their
workspace's Ideas chip and tab (D4), and their conversations as #746's rows.

## 3. An idea selected: top bar, main pane, rail

### 3.1 The selection

Today the main area shows a place (`sel`, `selected`), a workspace (`wsOpen` →
`wsShown`) or Home. Add a third: an idea.

- `Loc` (`navHistory.ts:31`) gains `idea?: { id: string; conv?: string }`.
- `MainDoc` (`App.tsx:604`) lets `ws` be `null` with a new `tab: "idea"`. One
  document at a time, and leaving still runs `leave()`.
- An idea is never `sel`, and `wsShown` is null while one is shown.
- A linked idea clicked inside its workspace opens in the workspace's Ideas
  tab, as today (D4). Its `⋯` offers "Open on its own" for the idea view.

### 3.2 The layout

```
 ‹ ›  💡 voice chat   idea · 2 conversations · linked to Worktrees   [+ Conversation] ⇱ ⋯
 ─────────────────────────────────────────┬──────────────────────────────────────────
 ● brainstorm ▾   [Chat | Terminal] Close │ ‹ › voice chat   Saved  [Edit|Read]  ⋯
 ─────────────────────────────────────────│──────────────────────────────────────────
   the chat view (ChatPane, idea mode)    │ RELATED  Have the app evolve · Plan: Worktrees
                                          │ # voice chat
 [ Message brainstorm…                 ⏎ ]│ …
```

- **No conversation open:** the document is the whole room.
- **A conversation open:** the split of workspace-view-design.md §3.2: chat in
  the middle, document on the `dock_side` side at 46 percent. The workspace
  view already draws exactly this.
- **Top bar:** Back and Forward, the bulb, the title (click to rename), one
  line of facts (idea or plan, conversations, linking workspaces as links), +
  Conversation, ⇱ Pop out, and `⋯` with the row menu's acts.
- **Right rail:** Conversations (state, Resume, Rename, Remove), Related,
  History. It hides Files, Git, PRs, Terminal, Docs and Disk: an idea has no
  place, branch or terminal of its own. Hidden by `RailTab` membership, as
  `wsTabs` hides tabs by beta.
- **A plan** gets the Plan panel as a strip over the document (`strips`).

## 4. Pop out, for everything

### 4.1 What the window shows

```
 pane window: "release-order · worktrees"                        ⇲ Back to main
 ┌──────────────────────────────────────────────────────────────────────────────┐
 │ ‹ ›  ● release-order  feat/release-order ↑2   [Chat|Terminal]  Share  ⋯      │
 ├───────────────────────────────────────────────────┬──────────────────────┬──┤
 │                                                   │ Files  ▸ src/…       │▤ │
 │   the centre: Claude's chat, or the terminal      │                      │⎇ │
 │                                                   │  the dock            │▶ │
 │                                                   │                      │  │
 └───────────────────────────────────────────────────┴──────────────────────┴──┘
   no left rail, no nav
```

The same three regions main draws for the selection: top bar, centre, right
rail with its dock. For a place: the agent's chat or terminal and the place's
dock. For a workspace chat: the workspace view with the chat open. For an
idea: §3.2.

### 4.2 What the window is

A lane's centre needs, from the bundle:

| Part | Needs |
|---|---|
| Terminal attach | `TerminalPane`, `term_open`/`term_write`/`term_resize` rows, a channel per attach, the replay mute, xterm addons (graphemes, search) |
| Chat view | `ChatPane`, `agent_turns`/`agent_prompt`/`agent_send` rows, images (`read_place_image`), the composer's attachments |
| Dock | Files (`FilesPane`, `CodeView`, `DiffView`), shells (`shell_open`, the ring), Docs (`DocsPane`), PRs, the editor for files |
| Top bar | The place snapshot (`list_places` for one project), lifecycle, agent sessions, share (group chat beta), harness restart |
| Events | `sessions:busy`, `sessions:done`, `places:changed`, `ideas:sessions`, `workspaces:sessions` |

Three shapes:

| | A. Grow the companion bundle | B. Main's page with a `?pane=` flag | C. A pane-host entry of the main bundle |
|---|---|---|---|
| What it is | `app/companion/` imports the workbench from `app/src/` and draws it | The whole App, with nav and left rail hidden | `app/pane.html` + `app/src/pane/main.tsx`, a second input of main's vite build, rendering `app/src/workbench/` for one selection |
| Needs step 5 (lift the workbench out of App) | Yes | **No** | Yes |
| Bundle | A second build of the same modules: everything is shipped twice | One | One; the two entries share chunks. The editor stays one lazy chunk (`editor-boundary-check.mjs` holds "exactly one built file") |
| Engine door | Exists: loopback, `neverStart` | Main's boot: would start or restart serve, unless the flag changes the boot | Companion's door, copied: loopback, `neverStart`. Only `main` starts or restarts serve (`reconnect.ts`) |
| Pollers | Only what it mounts | **All of App's**: every `list_workspace` git fan-out, usage, update poll, remote layer. Per window | Only what the selection needs: one project's places, its events |
| `ui-state.json` | Reads only | **Writes it whole** (`saveSettings`, `settings.ts:1090`). Two writers of one whole-blob file lose each other's changes, the exact trap AGENTS.md records | Reads only. Never calls `saveSettings` (a check holds it) |
| Menus and keys | Its own (`Scope::Companion`) | App's keydown handler runs per window; every `Scope::Main` item needs a rethink | A `Scope::Pane` for its few items; zoom is `Scope::Focused` already |
| Capabilities | `companion.json` (narrow) | Main's, unless split | `pane.json`: core, reveal, http(s) open-url, open-path for the dock's "Open in editor"? See D9 |
| Honest cost | Step 5 plus a doubled bundle and a second vite config forever | Low code, but doubled host load and a settings clobber that no suite would catch | Step 5 plus a thin entry (about 300 lines) and the shim's window code |

**Recommendation: C.** It costs step 5, but so does A, and step 5 is worth
doing for App.tsx's sake on its own. B is cheap to write and wrong at run
time: two App instances double the git fan-out on every refresh and fight
over `ui-state.json`.

### 4.3 The three rules, for every kind

1. **Right click, then Pop out.** On a place row, a workspace chat row, an
   idea row (drawer or workspace), and ⇱ in the top bar. A place pops out
   with whatever view it has (chat or terminal); a workspace chat pops out
   that chat; an idea pops out its view.
2. **A nav click on something popped out focuses its window and leaves main
   alone.** The row draws ⇱. Main keeps showing what it showed.
3. **Close forgets.** Nothing is persisted. The next click opens it in main.

Where that state lives, and how it is forgotten:

- The shim keeps a map, in memory only: window label → selection key
  (`place:<repo>/<slug>`, `wschat:<ws>/<conv>`, `idea:<id>`). It is filled
  when a pane window is made and emptied on `Destroyed`.
- Main asks it (`pane_windows` → the map, a new `SHIM_COMMANDS` entry, held by
  `engine-route-check.mjs`) on focus and before acting on a nav click, and
  hears a shim event when a window goes. No localStorage key, so a crash
  leaves nothing stale.
- `window-state.json` gets no slot for pane windows. A new one opens beside
  main (`companion::beside`, which moves to `pane.rs`), cascading by 24 px for
  each one already open. This answers D5 for many windows: no frame is
  remembered.
- `companion::reopens_at_launch` and its call (`lib.rs:507`) are deleted in
  step 7. Until then, step 6 does not touch the companion.

### 4.4 Many windows at once

| Concern | Rule |
|---|---|
| Labels | `pane-<n>`, `n` unique per process (as `term`'s generations are) |
| One per selection | Popping out something already popped out focuses its window |
| Capability | `capabilities/pane.json` with `"windows": ["pane-*"]`. **Assumed**: tauri 2 matches window globs in a capability's `windows`; to check first in step 6 |
| winstate | No slot (§4.3). winstate seeds and writes only the labels it knows, so the file is unchanged for older builds (**read**: `winstate.rs:37-39`) |
| Escape stack | Per page: `useEscape`'s stack is module state, so each window has its own |
| Zoom | Starts at main's `app_zoom`; ⌘+/⌘− act on the focused window (`Scope::Focused`, `winmenu.rs:107`) and are not kept |
| `place_panels` (dock open, tab, width, agent view) | Read from `ui-state.json` when the window opens; changes stay in the window and are forgotten on close. Never written: only main writes that file |
| Dock state (open file, shells) | The window's own, in memory |
| Listen declarations | The window declares only the events its selection needs, and **never a one-shot one** (`app:open-doc`, `worktrees show`), or a `show` could land in a pane window instead of main (`scope::ONE_SHOT`) |
| Engine | Loopback, `neverStart`. Main alone starts or restarts serve. An app-owned serve's idle stop counts loopback sockets (`console_len`), so an open pane window counts as a client, as the companion does |
| `main` closes | Every pane window closes with it and the app quits, as the companion does today (`main_closed`) |
| ⌘` | Already cycles windows (`winmenu.rs` `next_label`); it learns `pane-*` |

### 4.5 The way back to main

**Recommendation: one control in the pane window's top bar, "⇲ Back to main",
that DOCKS**: main selects that thing, then this window closes. Focusing main
without docking is ⌘` and Window → main, which exist.

- Docking is the act people need a button for: it undoes Pop out.
- "Focus main only" as a button would leave this window behind main, which is
  what ⌘` and a click on main already do.
- A dirty document docks through `leave()`: saved first, or the window stays
  with its banner.

### 4.6 What main shows for something popped out

- **Not attached.** Main never attaches the terminal or the dock shells of a
  popped-out place. If main was showing it when it popped out, main shows a
  card in the centre: "release-order is in its own window · Show it · Bring it
  back". Bring it back docks it (§4.5).
- **Why not attach twice.** Two reasons, both read in code:
  - An agent terminal is a tmux client per attach (`term.rs:134`). Our
    sessions run `window-size latest` with `aggressive-resize`
    (`tmux.rs:764-774`), so the pane takes the size of whichever client was
    used last, and the other window shows it clipped or with empty margins,
    flipping on every keystroke.
  - A dock shell has ONE sink (`term.rs:357-370`): a second attach takes it
    and the first goes silent, with no error.
- **Chat view twice** is safe (it reads transcripts, and sends go through the
  place lock), but rule 2 means it does not happen through the nav.

### 4.7 Remote-door windows

**Not in the first cut. Pop out is offered only where `remoteHost() === null`.**

- A remote-door window drives a paired host through its own pinned pipe
  (`main.tsx` `remoteBoot`). A pane window opening its own would be a second
  device connection.
- Step-up is per connection (`serve/stepup.rs`), so every drive act in the
  pane window would ask for step-up again.
- Budgets are per device across connections, so two windows share one.
- Workable later, with the pane window reading `remote_hosts`' chosen host as
  main does. Not needed for the large-display case on this Mac.

### 4.8 Ideas as one case

- An idea pops out like anything else: the pane window draws §3.2's idea view.
- A memory file today floats alone. After step 7 it pops out as its workspace
  view with that file open.
- `doc/handoff.ts`'s ask and answer move to the shim's map (§4.3) and Back to
  main (§4.5). The Ideas window, `FLOAT`, `DOCK` and their check go in step 7.
- **Order** (D7): ideas do not wait for the general window. Steps 1 to 4 ship
  in main while the Ideas window keeps floating them, and step 7 switches them
  over once step 6 exists. The workstream ships as one, so no release carries
  two pop-outs.

### 4.9 Closing a pane window: drafts and live work

- **A draft: the close-time flush saves it (measured).** `useDoc` flushes on
  `visibilitychange`, `pagehide` and `beforeunload` (`useDoc.ts:382`).
  Measured by `(main)` on 2026-12-03 in the Parallels VM: macOS 27 guest,
  v0.57.0 release build, system WKWebView, the Ideas window, one idea in Edit,
  loopback serve. A marker was typed and the window closed at once, 7 runs (4
  by the red button 0.13 to 0.22 s after the keys, 3 by ⌘W in the same
  script). All 7 markers were on disk 0.2 s after the close. `SAVE_PAUSE_MS` is
  800, so the flush wrote them, not the timer.
- **Not measured:** a large document, a slow or remote door, ⌘Q with the window
  open, and a save that fails at close.
- **So no round trip on every close.** Recommended instead, for the one case the
  measurement cannot cover: a close is held only while the page's text can be
  saved NOWHERE (a conflict, a removed idea: `MainDocument`'s `stuck`). The page
  tells the shim when it enters and leaves that state (`pane_hold`, a
  client-local command), and the shim prevents `CloseRequested` only for a held
  window, which then shows its banner. Every other close is immediate. A save
  that fails at close for another reason (the engine gone) is still lost
  without a word; that is today's behaviour for the Ideas window too.
- **A live agent, conversation or shell.** Closing a window detaches; it never
  ends anything (tmux sessions and dock shells keep running, **read**:
  `term.rs:335`, "detach, never kill"). It shows in main as before.

## 5. What gets deleted and what is kept

| Deleted (step 7) | Kept |
|---|---|
| `app/companion/` (Companion, MemoryDoc, main.tsx, zoom.ts, linkguard.ts, companion.css; IdeaChat, PlanPanel, IdeaRelate moved out in steps 3 and 4) | `app/src/doc/` (the pane), `app/src/ideas/` |
| `vite.companion.config.ts`, the companion build in `package.json` | `window-state.json`'s `companion` slot: not written, not read, not erased |
| `companion.rs` (`beside` and `stays` move to `pane.rs`), `capabilities/companion.json` | `menu_ideas` (gates File → New Idea on the beta) |
| `companion::reopens_at_launch` and `lib.rs:507` | `IdeaConv.tsx`'s rows and glyph |
| `doc/handoff.ts`, `doc-handoff-check.mjs` | `beta_ideas` |
| `Scope::Companion` in `winmenu.rs` | |

**Checks that read the companion and move to main or the pane window:**
`ideas-browser.mjs`, `ideas-pane-browser.mjs`, `ideas-sessions-browser.mjs`,
`ideas-workspaces-browser.mjs`, `idea-conv-error-browser.mjs`,
`ideas-relate-check.mjs`, `ideas-quote-check.mjs`, `plans-browser.mjs`,
`documents-float-browser.mjs`, `beta-browser.mjs`, `beta-check.mjs`,
`menu-check.mjs`, `editor-boundary-check.mjs`, `zoom-check.mjs`,
`reconnect-check.mjs`. Move them step by step, not at the end.

**Downgrade** (AGENTS.md, "Retiring a key from `ui-state.json` breaks a
DOWNGRADE"):

- No `ui-state.json` key is added or retired; the pane window never writes it.
- `window-state.json`: the new build leaves the `companion` slot as it found
  it. An older build that finds `open: true` reopens its Ideas window: harmless.
- localStorage `wt.ideas.show`/`wt.main.doc` stop being written. An older
  build's handoff just finds no ask.

## 6. The beta flag

**Recommendation, as the owner decided: ideas in main stay behind
`beta_ideas`.** It is the Ideas feature changing shape, so no second flag.

**General pop-out is a different feature**, for places and chats, and has
nothing to do with Ideas. By the one-flag rule (`beta.ts`) it gets its own
entry: `beta_pop_out`, "Pop out a lane, a chat or an idea into its own
window." Ideas' Pop out then needs both switches. See D8.

`beta.ts`'s Ideas words change to: "Adds Ideas: the lightbulb in the rail opens
them, and ⌘⇧I. …"

## 7. Remote and paired devices

- **Every idea row is console only today**: all `idea_*`, `plan_*`,
  `workspace_*_idea*` and `ideas_list` are `HostConsole`
  (`dispatch.rs:1344-1515`).
- **The remote door does not draw workspaces** (`App.tsx:6959`). Gate the
  drawer and the idea view on `remoteHost() === null` explicitly, as
  `wsTerminalAvailable` is (`App.tsx:5987`).
- **Pop out** is not offered on a remote-door window (§4.7).
- **No row is added for a device, and none is widened.** The shim's
  `pane_windows` is client-local.

## 8. Risks

| Risk | Read or measured | Mitigation |
|---|---|---|
| A save on window close does not complete | Measured, common case: 7 of 7 closes saved (VM, v0.57.0, 2026-12-03, §4.9). Not measured: a large document, a slow or remote door, ⌘Q, a save that fails at close | Hold the close only while the text can be saved nowhere (`pane_hold`, §4.9); no round trip otherwise |
| Step 5 (lifting about 1,100 lines of JSX and the state they read out of App.tsx) regresses main | Read: `App.tsx:11127-12253` | Its own lane, landed alone, no behaviour change; the existing browser checks are its gate |
| A second writer of `ui-state.json` | Read: whole-blob save, `settings.ts:1090`; `loadSettings` can itself save on migration (`settings.ts:1082`) | The pane entry reads with a no-save variant; a check fails on `saveSettings` reachable from `app/src/pane/` |
| A one-shot event lands in a pane window | Read: `scope::ONE_SHOT` goes to every socket that declared it | The pane entry declares none; a check holds its listen list |
| A terminal attached twice fights over size | Read: `window-size latest`, `tmux.rs:774` | Main never attaches a popped-out place (§4.6) |
| A dock shell attached twice goes silent | Read: one sink, `term.rs:357-370` | Same rule |
| Capability globs on window labels | Assumed | Check first in step 6; else one label per kind with a counter in the capability list |
| Mock answers instantly; windows are not in the mock | AGENTS.md | Drive pop-out, close and dock once in `sandbox.sh --app`, by hand |
| App.tsx grows | Read: 13,119 lines | New code in `app/src/ideas/`, `app/src/workbench/`, `app/src/pane/` |

## 9. Decisions for the owner

Decided: D1 yes, D2 top of Workspaces (now: a drawer, below), D4 yes, D6 yes,
D7 one workstream.

1. **D2'. Drawer or nav group?** Recommended: **the drawer** from the rail's
   bulb, over the nav, in both nav views (§2).
2. **D3. One pane window per selection, many at once?** Recommended: **yes**,
   one window per popped-out thing, as many as wanted.
3. **D5. Are pane windows' frames remembered?** Recommended: **no**. Each opens
   beside main, cascaded. "Close forgets" then covers the frame too.
4. **D8. Is general pop-out its own beta (`beta_pop_out`)?** Recommended:
   **yes**, by the one-flag rule. Ideas' Pop out needs both.
5. **D9. Does a pane window get "Open in editor" and "Open in terminal" (main's
   open-path and client-local rows)?** Recommended: **yes**, through
   `onhost.ts` as main does, with `pane.json` carrying exactly those rights.
6. **D10. Back to main docks, or only focuses main?** Recommended: **it docks**
   (§4.5); ⌘` focuses.
7. **D11. Pop out on a remote-door window?** Recommended: **not now** (§4.7).
8. **D12. The workbench lift (step 5) as its own lane, started now, beside the
   ideas steps?** Recommended: **yes**. It is the longest step and gates step 6.

## 10. Suggestions for AGENTS.md (not made here)

- The CodeMirror paragraph says "the Ideas window is the floated form of the
  same pane". After step 7: "a pane window (`app/pane.html`) hosts any
  popped-out selection; it never writes `ui-state.json` and never starts
  serve".
- A Tauri rule: "a pane window never attaches a terminal or a dock shell that
  main also attaches: tmux sizes to the latest client, and a dock shell has
  one sink".
- From §4.9's measurement: a window's close-time flush saves a draft (7 of 7,
  v0.57.0); only a held window, whose text can be saved nowhere, refuses to
  close.
