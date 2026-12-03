# Ideas in the main window

Research lane `research/ideas-in-main-window`, 2026-12-03, for the owner's ask of
the same day. Read only: no product code changed. Source references are to
`main` at `b8b653f7` (v0.57.0).

## 0. Recommendation

**Build it in five slices, each landable alone. Keep the Ideas window's bundle,
and shrink it to the pop-out form of one idea.** Most of the parts exist
already; the work is moving them, not inventing them.

| # | Slice | At the end the owner can | Size | Files |
|---|---|---|---|---|
| 1 | The Ideas group and an idea's view | See unlinked ideas in the nav, click one, edit it in the main window with the top bar and rail of an idea | M | `App.tsx`, `navHistory.ts`, new `app/src/ideas/IdeasGroup.tsx` and `IdeaView.tsx`, `wsview.ts`, `App.css` |
| 2 | Conversations in the main window | Talk an idea through beside its document, in the main window. A workspace's bulb rows (#746) open here, not in the Ideas window | M | move `app/companion/IdeaChat.tsx`, `acterror.ts`, `ideaquote.ts` to `app/src/ideas/`; `App.tsx`, `IdeaConv.tsx`, `ideaconvs.ts` |
| 3 | Plans, relations and the acts between ideas | Relate, Merge, Split, Combine, Make a plan, Link to workspace, the plan's panel, all from the main window | M | move `PlanPanel.tsx`, `IdeaRelate.tsx` to `app/src/ideas/`; `App.tsx`; `plans.ts` |
| 4 | Pop out | Right click an idea, Pop out. Its nav row then brings that window forward. Closing it forgets it | S–M | `app/companion/Companion.tsx`, `main.tsx`; shim `companion.rs`, `lib.rs`, `winstate.rs`; `doc/handoff.ts`; `ipc.ts`'s `SHIM_COMMANDS` |
| 5 | Delete the old window's list | The Ideas window has no list of its own; the rail's bulb and ⌘⇧I go to the Ideas group | S | `Companion.tsx` (about 600 of its 1084 lines), `beta.ts`'s words, the checks listed in §5 |

Total: about two releases of a lane's work, or one large one. The owner's "not
a significant lift" holds for slices 1 and 2. Slices 3 and 4 are where the
companion's acts and its window plumbing move, and they carry the risks in §8.

A fast-follow after v0.57.0 can ship slices 1 and 2 alone. The Ideas window
keeps working beside them until slice 5.

## 1. How much already exists

**About half of "ideas in the main window" is on `main` today.**

| Part | Where it is today | In the main window? |
|---|---|---|
| The editor (CodeMirror), loaded on first use | `app/src/doc/editor.ts`, reached only through `loadeditor.ts` (AGENTS.md, third exception) | Yes |
| The document pane: Edit and Read, saving, conflicts, history | `app/src/doc/` (`MainDocument.tsx`, `DocumentPane.tsx`, `useDoc.ts`, `ideasave.ts`) | Yes, in a workspace's Plan and Ideas tabs |
| A LINKED idea, edited | `WorkspaceFrame.tsx` `IdeasSide`, `MainDocument` | Yes. Only inside a workspace view (`MainDoc` = `DocTarget & { ws: string; tab }`, `App.tsx:604`) |
| An UNLINKED idea | Ideas window only | **No.** `MainDoc` needs a `ws` |
| The list of all ideas, search, New, Adopt | `Companion.tsx` `IdeaList` | **No** |
| Float to the Ideas window, Dock back | `doc/handoff.ts` (`FLOAT`, `DOCK` over localStorage), `App.tsx:7392` | Yes |
| An idea's conversations (the chat) | `app/companion/IdeaChat.tsx`, built on main's own `ChatPane` (`ChatPane.tsx:107`, prop `idea`) | **No.** The chat view is shared; its host is not |
| Bulb rows for a linked idea's conversations (#746) | `IdeaConv.tsx`, `ideaconvs.ts` | The rows yes. A click floats to the Ideas window (`App.tsx:7400`) |
| Relate, Merge, Split, Combine, Remove, versions | `Companion.tsx`, `IdeaRelate.tsx`, logic in `app/src/doc/ideasrelate.ts` | Logic is shared; the buttons are the companion's |
| Plan panel, Make a plan, Make workspace, Start work | `PlanPanel.tsx`, logic in `app/src/plans.ts`, `StartWork.tsx` | Partly: the workspace's Plan tab and Review/Start |
| A built-in nav group with nothing to change | `EverythingElseHeader`, `App.tsx:1283` | Yes, a template for the Ideas group |

So the main window can already edit any idea; it cannot list, find, or talk
to one that no workspace links, and it cannot reach an idea's acts.

**Measured on the owner's host (MCP `ideas_list`, `list_workspaces`, today):**
7 documents, 5 ideas and 2 plans. Every one is linked or assigned. "Jellyfin
Sharing" is linked to two workspaces (Jellyfin and Personal). So with the
owner's rule as written, his Ideas group would be empty today. See decision D1.

## 2. The Ideas group in the nav

```
 Workspaces │ All projects
 ▾ 💡 Ideas                          2   + 
     ○ Switch from WO to DIAN       3d
     ◐ voice chat                   1h     ← amber bulb: a conversation waits
     ▤ Plan: Garden                 5d     ← a plan no workspace has
     All ideas (7) ▸
 ▾ ◈ Worktrees                       3   ⋯
     Memory · Plan · Ideas 3
     CHATS  ● Release order …
            💡 voice chat · brainstorm      ← #746, unchanged
     ▸ worktrees …
 ▾ ◈ Jellyfin                        1   ⋯
 ▸ ◈ Everything Else                 2
```

- **Where.** At the top of the Workspaces view. Ideas come before a workspace,
  so they read first. Not in All projects, which lists projects only; the
  rail's bulb switches to Workspaces and unfolds the group (slice 5).
- **Header.** `EverythingElseHeader`'s shape: the fold, a bulb icon carrying
  the roll-up dot (`rollupOf` over its ideas' conversations, `ideaDots`), the
  name, a count, and one **+** (New idea). Nothing else.
- **A row.** Bulb glyph in the dot's slot (`IdeaGlyph`, its state from
  `ideas:sessions`), the title, the age (`age()` from the companion). A plan
  draws the document glyph. A popped-out idea gets a small ⇱ after its title.
- **Which rows.** Ideas linked to no workspace, and plans assigned to none.
  Newest edited first, as the companion's list. Then **All ideas (N) ▸**,
  which opens the full list in the main pane (search, multi-select, Combine,
  Adopt, the rows with a `problem`).
- **A linked idea.** It leaves the group and shows in each workspace that links
  it, through the workspace's Ideas chip and tab, as today. Linked to two, it
  shows in both. That is #746's "reference" rule, which the owner chose on
  2026-12-01.
- **Unlink the last workspace.** It comes back to the group on the next list.
- **Drag.** A row drags onto a workspace header to link it (`navdrag.ts` has
  the kinds already: `ideas-workspaces-browser.mjs` drives them in the
  companion).
- **Right click.** Pop out, Rename, Link to workspace…, Make a plan, Relate…,
  Merge into…, Remove. The same list as the companion's row menu.

**What the Ideas group must NOT offer** (real workspaces have these):

| A real workspace has | The Ideas group |
|---|---|
| Rename, Color (`WS_COLORS`) | No: it is not in `workspaces.json` |
| Add project, drop a project on it, Clone, New project | No. It is not a drop target for projects (no `data-ws-id`) |
| Remove workspace | No |
| Reorder by drag | No. Fixed at the top |
| Memory, Plan, Chats tabs, New chat, a terminal | No. An idea has conversations, not workspace chats |
| MCP `list_workspaces`, `rename_workspace`, `workspace_add_project` | Must not list it. It is a view, not a record: nothing is written to `workspaces.json`, so no MCP tool can see or change it |
| Its own dock (`wsDockKey`) | No |

The group is drawn from `ideas_list` plus `workspaces_list` (both already
fetched by the app). No new engine row.

## 3. An idea selected: top bar, main pane, rail

### 3.1 The selection

Today the main area shows a place (`sel`, `selected`), a workspace
(`wsOpen` → `wsShown`) or Home. Add a third: an idea.

- `Loc` (`navHistory.ts:31`) gains `idea?: { id: string; conv?: string }`.
  Back and Forward learn it, as they learned workspaces.
- `MainDoc` (`App.tsx:604`) lets `ws` be `null` with a new `tab: "idea"`. The
  pane stays one at a time, and leaving still runs `leave()` (save first, and
  refuse to move if the text can be saved nowhere).
- `wsShown` stays null while an idea is shown. An idea is never `sel`.
- A linked idea clicked inside a workspace keeps opening in the workspace's
  Ideas tab, as today. The idea view is for the Ideas group and All ideas.
  **Open question:** whether a linked idea's tab should offer "Open on its own"
  (D4).

### 3.2 The layout

```
 ‹ ›  💡 voice chat   idea · 2 conversations · linked to Worktrees   [+ Conversation] ⇱ ⋯
 ─────────────────────────────────────────┬──────────────────────────────────────────
 ● brainstorm ▾   [Chat | Terminal] Close │ ‹ › voice chat   Saved  [Edit|Read]  ⋯
 ─────────────────────────────────────────│──────────────────────────────────────────
   the chat view (ChatPane, idea mode)    │ RELATED  Have the app evolve · Plan: Worktrees
                                          │ # voice chat
                                          │ …
 [ Message brainstorm…                 ⏎ ]│
```

- **No conversation open:** the document is the whole room, as a workspace
  with no chat (workspace-view-design.md §3.1). The top bar's **+
  Conversation** starts one.
- **A conversation open:** the split of workspace-view-design.md §3.2. Chat in
  the middle, the document on the `dock_side` side at 46 percent. The same
  code: the workspace view already draws exactly this for a workspace chat
  and a memory file.
- **Top bar** (the place header's slot): Back and Forward, the bulb, the
  title (click to rename, as the place title), one line of facts (idea or
  plan, how many conversations, which workspaces link it, each a link), **+
  Conversation**, **⇱ Pop out**, and **⋯** with the row menu's acts.
- **The right rail** (`DOCK_RAIL`, `RailTab`). An idea has no place, branch,
  git, files tree, PRs or terminal. So the rail shows ONE tab group:
  - **Conversations**: the idea's conversations, each with its state, Resume,
    Rename, Remove (the companion's menu in `IdeaChat.tsx`, as a list).
  - **Related**: relations, the plan it is in, linked workspaces.
  - **History**: the document's versions (`idea_versions`), today a pane mode.
  The rail hides Files, Git, PRs, Terminal, Docs, Disk and the place's
  workspace tab. Hiding is by `RailTab` membership, the rule `wsTabs` already
  uses for betas.
- **A plan** gets the Plan panel (Projects, Work, Review, Start) where the
  companion draws it today: a strip over the document (`strips`). It needs no
  new surface.

## 4. Pop out

### 4.1 Keep the companion bundle

**Recommendation: keep `app/companion/` as the popped-out window, cut down to
one document and its conversations.** Do not make a second window of the main
bundle.

| | Keep the companion bundle | A second main-bundle window |
|---|---|---|
| Engine door | Exists: loopback client, `neverStart` retries, so only `main` restarts serve (`companion.rs` header) | Main's boot would need a "do not start serve" mode and a page that is not App |
| Capabilities | `capabilities/companion.json`: core, reveal, http(s) links only. Narrow on purpose | Would inherit main's (opener, dialog, updater, process) unless a second capability file is written |
| Menus, ⌘ keys | `winmenu.rs` routes `Scope::Companion` already | App's keydown handler would run twice |
| Handoff | `doc/handoff.ts` Float and Dock, with a virtual-clock check | Same handoff, or a new one |
| Size of App | Unchanged | App.tsx is 13,119 lines; a second instance is a second poller, nav, usage meter |
| Cost | Delete its list (§5) | New window code, a capability file, boot changes |

The shared parts already live in `app/src/`: the document pane, `ChatPane`,
`useDoc`. After slices 2 and 3 move `IdeaChat`, `PlanPanel` and `IdeaRelate`
to `app/src/ideas/`, the companion is a thin host over the same modules,
which is what workspace-chats.md §4.5 asked for ("one source, two builds").

### 4.2 The behaviour

- **Pop out** is on the nav row's right-click menu, the idea view's top bar
  (⇱) and its `⋯`. It is today's Float: save here first; if the save fails,
  nothing moves (`MainDocument`'s `float`).
- **One window, one idea.** Popping out a second idea replaces the first
  window's idea, through the same ask: if the window holds unsaved text it
  refuses, and the refusal is said where the new idea still is (the handoff's
  `ok: false`). This keeps one `companion` label, one capability, one
  winstate slot. A window per idea is D3.
- **The main pane after Pop out** shows today's card ("…is in its own
  window · Show the window · Open it here"). Other ideas and places work.
- **A nav click on a popped-out idea** brings the window forward
  (`open_companion`, which already unminimizes, shows and focuses) and does
  NOT change the main pane. The ⇱ on the row says why.
- **Close forgets.** Closing the window ends the popped-out state, and the
  next click opens the idea in the main window.

### 4.3 Where "popped out" lives, and how it is forgotten

Nothing about it is persisted. Two places hold it today or would:

1. **`window-state.json`'s `companion.open`** (the shim's file, not
   `ui-state.json`). Today a companion open at quit comes back at launch
   (`companion::reopens_at_launch`, called at `lib.rs:507`). **Delete that
   call.** Keep writing `open` and the frame, so the window still opens where
   it was. The frame is a convenience, not "popped out".
2. **Which idea the window holds.** Main needs it for the nav's ⇱ and the
   focus-on-click. Today main keeps `floated` in React state only, and it is
   never cleared when the window closes, because main is never told
   (**checked**: no event, no shim query; the card is "words, not a lock").
   Proposed:
   - The window writes `wt.ideas.held = {id, at}` to localStorage when it opens
     a document and removes it on `pagehide`. Main hears the `storage` event.
   - Main also asks the shim once on focus and before acting on a click
     (`companion_open` → bool, a new `SHIM_COMMANDS` entry, with
     `engine-route-check.mjs` updated), so a key left by a crash is not
     believed. No window, no popped-out state.
   - Main's `floated` is cleared when either says the window is gone.

So "cleared on close" is in the window's `pagehide` and in main's state, and
nothing survives a restart.

### 4.4 What closing the window does to a draft and a chat

- **A draft.** `useDoc` flushes on `pagehide` and `beforeunload`
  (`useDoc.ts:382`). A save is a socket round trip, and whether it completes
  inside a closing WKWebView is **not measured**. Safer, and proposed: the
  shim handles `CloseRequested` for `companion`, prevents it, asks the page to
  `leave()` (the same save-and-say used by Dock), and destroys the window on
  the answer or after a bound (2 s). Text that cannot be saved keeps the
  window open with its banner. That is the pane's existing rule.
- **A live chat.** A conversation is its own tmux session
  (`worktrees~idea~<conv>`). Closing the window does not end it
  (**checked**: only `idea_conversation_close` does). It keeps running and
  shows in the main window's idea view, its bulb in the nav.
- **`main` closes.** The companion goes with it (`companion::main_closed`),
  unchanged.

### 4.5 Two windows on one idea

Allowed today and kept: blur saves, a clean copy reloads on the other's save,
and a dirty one gets the "changed under you" banner (workspace-view-design.md
§4.6, measured there). With slice 4 the nav no longer opens a popped-out idea
in main, so the case needs the card's **Open it here** on purpose.

### 4.6 Memory files

The companion also floats a workspace's memory files (`MemoryDoc.tsx`,
`MemorySide`). Keep that: it is the same one-document window. Pop out from a
memory file follows the same close-forgets rule.

## 5. What gets deleted and what is kept

| Deleted (slice 5) | Kept |
|---|---|
| `Companion.tsx`'s `IdeaList`, its filter, multi-select, row menu, combine/plan pickers (moved to main in slice 3) | The companion bundle, `vite.companion.config.ts`, `companion.json`, `companion.rs` (`open`, `close`, `beside`, `stays`) |
| `companion::reopens_at_launch` and its call at `lib.rs:507` | `window-state.json`'s `companion` slot (frame, `open`, zoom) |
| The rail bulb's "open the Ideas window" and ⌘⇧I's: both now show the Ideas group | `doc/handoff.ts` (`FLOAT`, `DOCK`) and `doc-handoff-check.mjs` |
| Window → Ideas, File → New Idea's routing to the companion (`menu_ideas`, `winmenu.rs`): New Idea makes one in main | `menu_ideas` itself (it gates the File item on the beta) |
| `openIdeaConv`'s float (`App.tsx:7400`): a bulb row opens the conversation in main | `IdeaConv.tsx`'s rows and glyph |

**Checks that read the companion and must change with it:** `ideas-browser.mjs`,
`ideas-pane-browser.mjs`, `ideas-sessions-browser.mjs`,
`ideas-workspaces-browser.mjs`, `idea-conv-error-browser.mjs`,
`ideas-relate-check.mjs`, `ideas-quote-check.mjs`, `plans-browser.mjs`,
`documents-float-browser.mjs`, `beta-browser.mjs`, `beta-check.mjs`,
`menu-check.mjs`, `editor-boundary-check.mjs`, `zoom-check.mjs`,
`reconnect-check.mjs`. Most drive the companion page against the mock; they
move to driving main, which is the bulk of slice 5's work.

**Downgrade** (AGENTS.md, "Retiring a key from `ui-state.json` breaks a
DOWNGRADE"):

- No `ui-state.json` key is added or retired. `beta_ideas` stays.
- `window-state.json`: the new build stops reading `companion.open` and keeps
  writing it. An older build reopens a companion that was open at the last
  quit. Harmless: it opens its own list, as it always did.
- localStorage: `wt.ideas.held` is new; an older build ignores it. `FLOAT` and
  `DOCK` keys are unchanged, so an older companion still answers a newer main.
- An older companion with a newer main: the older one still has its list, so
  nothing is lost in either direction.

## 6. The beta flag

**Recommendation: stay behind `beta_ideas`. No new flag.** This is the Ideas
feature changing shape, not a second feature, so the one-flag rule ("a second
feature never goes under an existing flag", `beta.ts`) is not crossed.

- Off: no Ideas group, no idea view, no Pop out, no rail bulb (as today).
- `beta.ts`'s `what` text changes: "Adds Ideas to the nav (the Workspaces
  view) … and a window to pop one out into."
- `wsview.ts`'s rule that Plan and Ideas tabs are Ideas' stays.
- Linked conversations (#746) stay under `ideas && chats` (`ideaConvsOn`,
  `App.tsx:6931`), unchanged.

If the owner wants to try the main-window form while the old window stays the
default, that would be a new entry (`beta_ideas_main`), with its own
checkbox. I do not recommend it: two forms of one feature to test against.

## 7. Remote and paired devices

- **Every idea row is console only today.** All `idea_*`, `plan_*`,
  `workspace_*_idea*` and `ideas_list` rows are `HostConsole`
  (`dispatch.rs:1344-1515`). A paired device's grant reaches none of them.
- **The remote door does not draw workspaces at all**: `App.tsx:6959` sets the
  list to null when `remoteHost()` is set. The Ideas group is drawn from the
  same data plus `ideas_list`, so it is absent there too. Gate it on
  `remoteHost() === null` explicitly, as `wsTerminalAvailable` is
  (`App.tsx:5987`), rather than by accident.
- **Pop out on a remote-door window:** none. The companion is a loopback
  client of this machine's serve.
- **Nothing moves to a device.** This change adds no row and widens none.

## 8. Risks

| Risk | Read or measured | Mitigation |
|---|---|---|
| A save on window close does not complete | Assumed: flush on `pagehide` is in code, its completion in a closing WKWebView is not measured | The shim's `CloseRequested` round trip (§4.4); measure it in the sandbox before slice 4 lands |
| App.tsx grows again | Read: 13,119 lines | New code in `app/src/ideas/`; App holds only the selection and the nav slot |
| A stale "popped out" key sends clicks to a window that is gone | Read: main is never told today | `companion_open` shim check before acting (§4.3) |
| The owner's Ideas group is empty | Measured: 7 of 7 linked or assigned | All ideas (N) row always present; D1 |
| `MainDoc.ws` nullable touches every `mainDoc.ws` read | Read: about 28 lines in App.tsx read a document's `.ws` | One helper; `tsc` finds every site |
| Mock answers instantly | AGENTS.md | Drive the pop-out and close path in `sandbox.sh --app` once, by hand |
| The companion's browser checks are the larger part of slice 5 | Read: 15 scripts | Move them slice by slice, not at the end |

## 9. Decisions for the owner

1. **D1. Does a linked idea also stay in the Ideas group?** Recommended: **no**,
   as you said; the group always ends with **All ideas (N) ▸**, the one place
   that lists every idea. (Today every one of your 7 is linked, so without
   that row the group is empty.)
2. **D2. Where is the Ideas group?** Recommended: **top of the Workspaces
   view**, folded state kept like a workspace's. Not in All projects; the rail
   bulb switches views.
3. **D3. One popped-out window, or one per idea?** Recommended: **one**, the
   second Pop out replacing the first (refused while it holds unsaved text).
   A window per idea needs per-label capabilities, winstate slots and menu
   routing; it can follow if one is not enough.
4. **D4. A linked idea, clicked in its workspace: workspace tab or idea view?**
   Recommended: **its workspace's Ideas tab, as today**, with "Open on its
   own" in its `⋯` for the idea view (conversations, relations).
5. **D5. Does the frame of the popped-out window stay remembered?**
   Recommended: **yes**. "Forget" covers whether it is popped out, not where
   it sat.
6. **D6. Beta.** Recommended: **stay behind `beta_ideas`**, no new flag (§6).
7. **D7. Ship order.** Recommended: **slices 1 and 2 as the fast-follow**,
   3 to 5 in the release after. The Ideas window keeps its list until 5.

## 10. Suggestions for AGENTS.md (not made here)

- The CodeMirror paragraph names "the Ideas window is the floated form of the
  same pane". After slice 5, add: "the Ideas window holds one document and
  its conversations; ideas are listed only in the main window's nav".
- A line under the Tauri rules: "the companion's close is a round trip
  (save, then destroy); a window that closes on its own may lose a save".
  Only once §4.4 is measured.
