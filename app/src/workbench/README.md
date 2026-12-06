# Workbench host contract

`Workbench` is a module-scope component for the selected place, workspace
chat or standalone idea. It renders the top bar, agent terminal/chat, dock,
lower shell slot, reading overlay and the separate right rail. It has no nav, left rail, Home
implementation, workspace list, selection store or navigation history.

`WorkbenchProps` is the exact typed contract. A host supplies:

- Selection (`sel`, `selected`, agent sessions and provider), its project
  snapshot and workspace breadcrumb/chat facts. These are read snapshots, not
  a request to mount App's global polling.
- Read access to hydrated `settings` and effective per-selection `eff`, layout
  measurements, beta gates, activity snapshots and refresh/focus tokens.
- Navigation and action callbacks (Back/Forward buttons, select/open place or
  workspace, lifecycle/title, menus, errors, opening files and external tools).
- Settings and panel write callbacks: `updateSettings`, `updatePanels`, chat
  view, shell tab names/order/selection and Docs collapse state. Only the host
  persists these. A future read-only settings host must supply local-state or
  no-op callbacks; this module never imports `saveSettings` or `loadSettings`.
- Optional surrounding content as `home`, `diskView` and `workspace` nodes.
  Main supplies its existing Home/Disk views and `WorkspaceContent`, which
  renders the shared WorkspaceFrame and document/memory panels from explicit
  props, including the IdeaView wrapper in its one document slot. A host that
  has none supplies null. WorkspaceFrame already owns the workspace's centre;
  its portal target is supplied through `setWorkspaceDockBody` as before.
- Idea selection is host-owned: `ideaShown` tells Workbench to suppress Home.
  WorkspaceContent receives `ideaShown`, `ideaOpen`, `ideaHistory`, `ideasTick`,
  `wsList`, `navButtons`, `showIdea`, `openWsOverview`, `floatHand`,
  `setIdeaOpen` and `setIdeaHistory`. These retain main's IdeaView actions and
  document/history lifecycle. App owns `ideaOpen`/`ideaShown`/`showIdea`, the
  idea history reset, beta/console gates and navigation history; it passes an
  empty dock rail for an idea. WorkspaceContent never installs another ideas
  listener or selection store.
- The installed engine door/context (`ipc.ts` and `EngineGate`), shared by
  TerminalPane, ChatPane and the supporting controls. The host boots/provides
  that door. Workbench never starts serve or installs another global poll.

App retains the nav/left rail, selection state, history and keyboard/menu
routing, whole-blob settings writer, project/workspace/agent activity polls,
shared listeners, arrangement state and host-level dialogs. State that those
paths also use (file selection, reader/find state, per-place panels and focus
signals) remains in App and is passed through props. TerminalTabs owns shell
strip restoration/state and its existing shell-exit listener; the branch,
rename, usage/status popovers and tmux banner own their existing local state.
No poll or listener is duplicated by the extraction.

Supporting components and shared snapshot types live beside Workbench.
Selectors, test ids, keys and terminal mounting rules are unchanged. Source
checks use `app/scripts/app-source.mjs` to follow the real imported workbench
modules rather than silently losing coverage when a body leaves App.tsx.

Main also owns `ideaTalk` (the selected conversation and a serial for explicit
open/start requests). WorkspaceContent passes it and the chat preferences to
IdeaView; the shared IdeaChat reports selections and refreshed conversation
records back through callbacks. History stores the conversation id, never the
request serial. MainDocument keeps its single editor and offers its selection
as a quote only while the standalone idea chat is visible. Both hosts reuse
the same idea chat actions; starting from main saves the document first.
