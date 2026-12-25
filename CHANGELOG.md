# Changelog

All notable changes to this project are documented here.
Releases before 1.0.0 shipped as Worktrees; their entries are kept as they were written, for history.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versioning: [SemVer](https://semver.org/).

## [Unreleased]

Update to this version before you turn Remote MCP on.

### Added

- **Riverpup dark and light** are available in Settings → Appearance, including as a pair for System. New installs start in Riverpup dark. Existing installs keep their theme and light and dark choices.
- **The MCP tools also take den names.** The MCP server accepts `list_dens`, `den_status`, `open_den`, `adopt_den`, `create_den` and `remove_den`, and `den` wherever a tool takes `place`, and `riverpup den` does what `riverpup place` does. They are not listed yet, so the tools an agent sees are unchanged.
- **The web edition has a layout for phones.** On a phone, one thing is on screen at a time: a bar at the bottom switches between Lanes, the agent, Files and Terminal, and More holds Docs, Plan, Pull requests, Home and Settings. A lane's name is always readable, and everything a right-click opens is behind a ⋯ button or a long press. The terminal has a row of keys a phone's keyboard lacks (esc, tab, ctrl, arrows), and a finger scrolls it. With the keyboard open, the header and the message box stay on screen. A lane opens on Chat, and with "Restore last place on launch" on, the phone comes back to the lane it was last on. What you open on a phone does not move the panels in the Mac app. iPad and desktop browsers are unchanged.
- **A link that opens an agent's own chat in the browser.** While web access is on, an agent can read the link to its own chat (`chat_link` in MCP `place_status`, `your_chat_link` in the answer to `report`) and give it to you when it needs your answer. Opening it on your phone or another computer signs you in as usual and shows that agent's chat, where you type the answer yourself. The page says which chat the link opened, so an answer does not go to the wrong agent. The link only picks the chat: it starts and closes no agent, fills in no text and sends nothing. If two agents are still running in one lane, as older versions allowed, the page says it cannot tell which one asked and whose chat it is showing. The chat shows even with Settings → Agents → Chat view off, until you leave it. The page says so when the lane is gone, no agent is running there, a document you have open could not be saved, or the computer does not answer.
- **Remove every connected Claude app at once.** Settings → Remote → Remote MCP has **Remove all** when more than one app is connected, and the CLI has `riverpup serve mcp remove-all`. Every app is signed out at once, along with one still signing in.
- **Connecting a Claude app takes a code.** After your passkey, Settings → Remote → Remote MCP shows six digits; type them in the Claude chat, and the app is let in. Its name and what it may do are shown there too, and no longer on the public page. Claude Code needs no code: Settings shows each of those sign-ins, with a notice, so you can remove one that was not you. In Web access the code shows after your passkey.
- **A Claude app's removal tools wait for your yes.** When an app asks to remove a lane, an idea or a workspace, a notice leads you to Settings, and you press Remove or Keep. If something changed since you were shown it, you are shown it again. What you keep, that app cannot ask about again for a day, unless a lane's commit or files change; **Let it ask again** in Settings lifts that. Only a lane whose pull request merged, with a clean tree and an idle agent, goes without asking. Files git ignores (`.env`, build output) are deleted with a lane: Settings lists them before you press, and for a merged lane the window's notice and the app's answer list them. This covers the app's own removal tools: an app you let write to agents can still ask an agent to remove something.
- **A Claude app cannot remove a lane with commits that nothing else holds.** This is one with no branch checked out, whose commits would be lost with it.
- **A second iPhone app can register for notifications.** The host now accepts the app ID `com.riverpup.ios` beside Worktrees' and its preview's. Notifications to it still need an Apple key from that app's team, and a host holds one team's key at a time. Not yet tried with Apple.

### Changed

- A place is now a **lane**, and what the docs called a lane is now a **worker**: one agent run on one brief in a lane. `(main)` is a lane that never has a worker. When a worker creates a lane, that lane is a **nest**. In the app, worktree becomes lane, harness becomes agent CLI, provider becomes agent, and subscription plan becomes usage. Git terms, pi providers, planning, commands and tool names stay the same.
- **Agents that run workers subscribe at the right moment and stop repeating themselves.** The `worktrees` skill, the always-on rule, `(main)`'s MCP instructions and a Claude worker's launch result now say to subscribe with `notify_when_idle` after giving the worker work, because a subscription to a worker that is already idle fires at once. They also say to answer a notice that changes nothing in one line or none, and to ask a pending question once instead of with every notice.
- **The desktop app is now called Riverpup.** The new Stillwater icon shows a river otter pup peeking over a wave. The window, Settings, menus and feedback form use the new name, and the command is `riverpup`. On Linux, the menu entry is called Riverpup too, in the .deb and in the entry `install.sh --with-app` writes, and that installer puts in the current icon at both sizes on each update.
- **An update from Worktrees brings everything along.** Update from the app, or run `install.sh` again, and there is nothing else to do: projects, settings, AI profiles and their logins, workspaces, chats, ideas, paired devices, passkeys, web access and Remote MCP are all there. The first start renames `~/.config/worktrees`, `~/.cache/worktrees` and the app's own folder, and leaves a link at each old path, so going back to an older Worktrees opens the same files. `~/.local/share/worktrees` and `~/.local/state/worktrees` keep their names, because Claude keeps logins and conversations by folder path. If a folder cannot be renamed, Riverpup uses it where it is and tries again at the next start; `riverpup doctor` says so. If a `riverpup` folder is already there, the folder that holds your data is used, files it lacks are brought over (the app's own folder is kept whole instead), and the other one is kept beside it as `riverpup.set-aside`; the app tells you when both held data. Only a release moves your folders: a build you make yourself reads them where they are. If you ran an early Riverpup build, the profiles and chats you made in it stay in `~/.local/share/riverpup` and are not shown. The app forgets three things about its window once: the last view, the workspace each lane was shown in, and how each document was viewed.
- **The app installs as Riverpup.** macOS gets `Riverpup.app`, Linux gets `Riverpup.AppImage` and a .deb package named `riverpup`, and the release assets are `riverpup-app-<target>.*`. The .deb replaces the `worktrees` package, and `/usr/bin/worktrees-app` still starts the app. Linux docks use the window class `riverpup-app`, and an AppImage updated from inside Worktrees keeps its launcher, renamed to match. macOS asks again whether Riverpup may send notifications. A release also carries the CLI, the Mac app and the AppImage under their old `worktrees-*` names, so **Update** in the Worktrees app and an older copy of `install.sh` find them. On a Mac that had Worktrees the app's file keeps the name `worktrees.app`, so its Dock icon and login item still open it; the Dock shows the new icon once you have closed and opened the app. An AppImage updated from inside Worktrees keeps the name `worktrees.AppImage` until you run `install.sh --with-app`.
- **The CLI is `riverpup`.** `install.sh` installs `~/.local/bin/riverpup` and keeps `worktrees`, the name before 1.0, as the same program, so scripts, hooks and MCP entries that name it keep working. A `worktrees` that is another program or a clone's link is left alone. `make install` links both. `riverpup --version` prints `riverpup <version>`, and the release's CLI assets are `riverpup-<target>`. `install.sh` reads `RIVERPUP_INSTALL_*` (and the other `WORKTREES_INSTALL_*` names until 1.10.0), hands a release from before 1.0 to that release's own installer, and works as the Worktrees app's own update. With `--with-app` it updates `worktrees.app` where it is, or replaces `worktrees.AppImage`, so one app is left. The app's bundled CLI is `riverpup` too.
- **The MCP server is called `riverpup`.** A new setup's tools are `mcp__riverpup__*`. A server you already registered as `worktrees` in Claude, Codex or pi keeps working under that name, and so do permission rules for `mcp__worktrees__*`; Settings can rename it. An AI profile, a chat or idea conversation and a Kimi worker name it `riverpup`.
- **Environment variables are named `RIVERPUP_*`.** Every variable Riverpup reads, such as `RIVERPUP_AI_CMD`, `RIVERPUP_PREFIX` or `RIVERPUP_PROFILE`, has a new name. The old `WORKTREES_*` names are still read until 1.10.0, and when both are set the new one wins. Settings and `doctor` name whichever one you set. Variables Riverpup sets for its own programs use the new names, so a script that reads one of them, such as `$WORKTREES_HISTFILE` in a dock shell, needs the new name.

### Fixed

- **Opening a lane no longer closes agents that are working.** In a lane where two agents run, picking it while your default agent was neither of them closed both and started a third. Now nothing is closed or started: a line says who else runs there, shows the other one, and lets you keep only one. Only agents you were shown are closed: if one stopped or another started meanwhile, nothing happens and the page says so. Picking a lane still leaves only your default agent there when it is one of the two, but only as you pick it, not later. A link, a restart or Back never closes an agent either.
- **An answer or Stop goes to the agent whose chat you are in.** Where two agents run in one lane, one agent's question could appear in the other's chat, and Stop could reach the other one. Each chat now shows, answers and stops only its own agent, and says when the other is waiting for you. A Stop that does not say which agent it means, as an older page or the iPhone app may send, is refused where two run.
- **Removing a passkey also signs out the Claude apps it approved.** The confirmation names them. If they cannot be signed out, nothing is removed and Settings says so.
- **Taking a permission or a project away from a Claude app works from its next call.** What you add still waits for your passkey.
- **Remote MCP takes its address down with it.** After a crash, the next start of Riverpup removes the address the last one left, whether Remote MCP is on or off, and only if it is still the one Riverpup made. Until then the address stays public; `tailscale funnel --https=443 off`, with its port, removes it by hand.
- **Web access and Remote MCP refuse an HTTPS port that is in use.** They wait up to about two seconds for it to come free, since Tailscale itself may hold a port just after an address on it is turned off. The message says so, and what to do. A Remote MCP address that already works keeps working when the new port is in use. A change that is refused later, as when your tailnet does not allow a public address, starts the old address again after a short break.
- **Letting a Claude app in is sturdier.** Sign-in requests are limited in number; when there are too many, the one that waited longest is told to try again. The ten minutes go on while the computer sleeps, and the approval page tells nobody which passkeys you have. Approving uses a passkey your browser or phone holds; a security key that cannot store passkeys can still sign in to Web access, but not approve an app.
- **A Claude app's `report` is refused while the audit log cannot be written**, like its other acts.
- **When git fails without a message, Riverpup says how it ended**: its exit code, or the signal that stopped it. The error used to end after "failed:".
- **The Mac app and a browser no longer undo each other's settings.** Each saved its whole copy of the settings, so a window open since morning put back what a phone had changed since. A save now changes only what you changed in that window. If two change the same setting, the last one wins, and an open window shows another's change after a reload. A window still on an older version saves its whole copy as before, until it is updated.
- **What you open on a phone no longer decides where the Mac app starts.** "Restore last place on launch" went to the lane last used from any device. With that setting on (it is unless you turned it off), each window now goes back to the lane it was last on itself.
- **A click on Lanes works with a mouse in a narrow browser window.** Reaching the button opened the list, and the click then closed it.
- **"Restore last place on launch" works when the settings are the last thing to load.** The app opened on Home instead, and Back stayed off until you opened something else. It still never moves you once you have picked a lane, followed a link or gone Back.
- **A lane dropped on the message box goes in at your cursor in the newest WebKit.** It landed at the end of the text there.

## [0.63.1] - 2026-12-24

### Added

- **Web access has an HTTPS port field.** Settings → Remote → Web access uses 8443 unless you change it, and offers another port when that one is taken or public. A port that another program on this computer already listens on now counts as taken too, where only Tailscale's own mappings did before.
- **A browser can sign itself out.** In the browser, Settings → Remote → This browser → Sign out ends its session on the computer it is connected to.

### Fixed

- **Web access works on a phone.** At a phone's width the Places list opens over the page and closes when you pick something, instead of squeezing the chat to a strip; Home's buttons are all on screen; Settings' Advanced and Expert are reachable; and Safari no longer zooms when you tap a field. The sign-in and passkey page follows light or dark, and says what to do when the host does not answer or this device already has a passkey. The app window gets the same narrow layout when it is narrow and zoomed in, from 175% at its smallest width.
- **Two smaller web access fixes.** A long passkey name with accents, emoji or a non-Latin script is shortened to fit, instead of being refused when you choose Allow. And an open Settings → Remote no longer runs the `tailscale` command every two seconds when nothing is changing.
- **A profile can be deleted from the list in Settings → Profiles.** Delete was only at the very bottom of a profile's editor, below everything else on the page, so the list looked as if it had no way to remove an entry. Each row now has its own Delete (two clicks, as before). A second new profile is named `New profile 2` instead of taking the first one's name, each row shows the profile's identifier so two with one name can be told apart, a line under the list says which profile is the default or that none is, and a profile nobody has launched yet says `signs in on first launch` in a neutral colour instead of an orange `needs sign-in`.
- **Settings in Beginner mode shows the Profiles page when you have profiles.** A setting you have changed is meant to stay visible in every mode, but the question Settings asked about profiles always failed, so the page was hidden in Beginner mode even with profiles made, and they could be neither edited nor deleted there.
- **Messages from Settings are no longer drawn under it.** What a page reports while Settings is open, such as what deleting a profile leaves behind (its conversation history and its saved sign-in), was drawn beneath the Settings sheet and could not be read. Notices and errors now sit above every sheet and dialog.
- **The worktrees rules name Kimi where they list the agents.** The block `worktrees rules apply` writes said `send` types into a Codex or pi pane, and the skill listed claude, codex and pi as the agents a lane can run; both now include Kimi. A repository that has the block shows it as out of date until `worktrees rules apply` runs again.

## [0.63.0] - 2026-12-24

### Added

- **This computer's Worktrees in a browser on your own tailnet, off until you turn it on.** Settings → Remote → Web access, or `worktrees serve web on`, serves the app's own page at this computer's `ts.net` address through Tailscale Serve. It lets in one tailnet login, never the internet, and every browser signs in with a passkey you add from this computer. Settings that administer this computer ask for the passkey again. This is its first version: it has not been tried in Safari or on an iPhone yet.
- **Claude on the web and on your phone can work with your projects.** Settings → Remote → Remote MCP gives this computer an address to add to Claude as a custom connector. It is off until you turn it on, and you say who can reach the address: your tailnet only, which is enough for Claude Code on your own computers, or the internet, which claude.ai and the phone app need. You choose each app's name, what it may do and in which projects, and then approve it with your passkey on the page that opens. By default an app may see and organize; starting lanes and writing to agents, answering their questions, and removing worktrees, ideas and workspaces are each a choice of their own. What an app writes to an agent is marked as not typed by you, a place says which app started its lane or wrote to it, and every act is in the audit log. When an app removes a worktree, its plan and brief are copied to `~/.cache/worktrees/` first, and the app is told which files git ignores, such as `.env`, would be deleted. Remove an app, or turn it all off, and it stops at once. It needs Tailscale and a passkey added under Web access. **It has not been tried with a real Claude app or a real passkey yet, so we suggest leaving it off for now**; the sign-in still has gaps we want to close first. The same from a terminal: `worktrees serve mcp on --tailnet | --public`, `connect`, `status`, `off`.
- **Agents can ask what every lane is doing in one call.** The new MCP tool `overview` lists each lane that has an agent, is pinned, or finished without reporting, with the lanes waiting on you first. It covers one project or, with cross-project reach on, all of them. Before, an agent asked about each lane separately. Another new tool, `set_title`, sets the name a place is shown under.
- **`(main)`'s agent can tidy ideas and workspaces.** New MCP tools rename and relate ideas (`idea_rename`, `idea_relate`), list an idea's earlier texts and put one back (`idea_history`, `idea_restore`), and link an idea to a workspace or take it off (`workspace_link_idea`, `workspace_unlink_idea`). Removing an idea or a workspace stays yours, in the app.
- **Two new themes, Hecaton and Hecaton Light.** Hecaton is a near-black navy theme with a blue accent, and mint marks live sessions. Hecaton Light uses warm paper surfaces and a deeper blue. Choose either in Settings → Appearance → Theme. The default theme does not change.
- **`(main)`'s Claude hears about a lane's news without being asked.** When a lane reports to `(main)`, or a Codex, pi or Kimi lane stops without reporting (its turn ended, failed, or its agent exited), worktrees now types one line into `(main)`'s Claude once it is idle, for example `[worktrees: 1 new message for this place, from feat-x; lane feat-y failed. Read the messages with the messages tool and check the lanes with place_status. …]`. The line gives counts and names only, never a word of a message or an error. It is typed only into an idle Claude in `(main)`, with nothing in its input box and no question on screen, once for each new report or stop and at most once a minute. A Claude lane's finish is still left to Claude's own idle notice. Only a place of the same project sets it off: a message from `(main)` itself, another project, a workspace chat or an idea conversation does not. It is on by default; turn it off in Settings → Agents → Wake (main) for lanes. It works only while worktrees is running on that computer, in the app or as `worktrees serve`, and each line typed is recorded in serve's audit log without its text.

### Fixed

- **A replaced brief is no longer lost.** Giving a place a new brief, from the CLI, the app or MCP, wrote over the old one, which git does not track. The old text now goes to `.planning/old-briefs/` in the place, which keeps the last ten.
- **What an agent or the CLI changes shows in the app within about 3 seconds.** A note, title, pin or lifecycle set over MCP, or a project added there, took up to 30 seconds to appear, and a new workspace did not appear until you clicked back into the window.
- **MCP answers are shorter.** `list_projects` now gives each project's name and number of places, and lists one project's places when asked with `project`. `read_chat` returns the last 5 turns with long texts cut to 2,000 characters; `n`, `skip` and `max_chars` get more, within the chat's last 20 turns.
- **A long permission prompt that says why it asks can be answered from the chat and the phone.** When a Bash command was taller than Claude's pane and Claude gave a reason under it (a path that leads outside the project through a symlink, a rule or a hook that says to ask), the host could not read the prompt: the phone offered no choices, only "Answer it on" the Mac. It now reads, still only beside the whole command as Claude itself asked it, and only when the rows on screen agree with it. The reason goes to the client as `why`. A prompt that fits its pane and gives a reason is now always sent as its own rows, so the iPhone app shows the reason on edits and new files too, where it was left out. An edit or a new file that is taller than the pane has its reason above the part on screen: for a hook's the chat says "flagged by a hook", and for a symlink's Claude shows nothing.
- **Every answer about a Codex, pi or Kimi lane says how to hear back from it.** `create_worktree`, `open_place` (with or without a brief), `send` and `report`, when their target runs one of those agents, now name the exact command to run in a background shell: `cd <your place's root> && worktrees wait <slug> --until message --timeout 3600`. It must run from your own place's root (the repository root in `(main)`), because it waits for messages to the place it runs in. Until now `open_place` without a brief, `send` and `report` said nothing, and the command they did name had no `cd` and no time limit. MCP `wait`'s description and its timeout notes now say it is only for a check under 2 minutes. `(main)`'s MCP instructions, the always-on rule and the `worktrees` skill say the same. A report from a lane to an idle Claude in `(main)` now says the engine will tell it (see Added).
- **The chat no longer refuses to send because of text Claude drew itself.** In its light themes, Claude Code draws the hint in its empty input box in grey, and it sometimes puts a suggested reply there in the same grey. The chat took both for something typed in the terminal and refused with "Claude's input already has text in it", so a Claude in a light theme could not be sent to at all. It now knows the greys Claude's seven themes use, checked in each of them. And worktrees remembers when it last saw Claude's input box empty. If no one has typed, scrolled or clicked in that terminal since, any text in the box must be Claude's own, and the message is sent over it. Anything typed in the terminal is still never replaced. This applies to messages, slash commands, `!` commands, idea conversations and worktrees' own wake lines.
- **A Codex, pi or Kimi lane whose agent exited is no longer silent.** When the agent in such a lane quit, crashed or was killed, nothing said so: the note at `(main)`'s next prompt, `place_status` and the lane's mark in the sidebar saw only an agent that was still running. They now read the lane's own record of its last turn (Codex's rollout, pi's session file, Kimi's log) and say the lane's session ended and has not reported, or, for a turn that ended in an error, that it stopped on one, in Codex's words. For Codex that is the lane's own conversation, never the auto-review's beside it. A turn you interrupted with Esc is not news, as before.

## [0.62.0] - 2026-12-13

### Added

- **A project's `(main)` agent starts the work your plans list for it through the plan.** When a plan's `## Projects` names a repository, that repository's `worktrees mcp` now lists its work items (`plan_items`), and from `(main)` it starts one (`plan_start_work`: the item's branch, brief and agent, with every check `create_worktree` makes), makes a place as one (`create_worktree` with `plan_item`), or records a place already running one (`plan_link_work`). The plan then shows the item's place, where a plain `create_worktree` left it "not started". A `create_worktree` whose branch is an item no place runs says so and how to record it; it is never refused for it. Only `(main)` starts or links, only its own project's items, and a plan is never written beyond the item's `started:` line.

### Changed

- **The worktrees rules tell agents whose name a new repository's commits carry.** The block `worktrees rules apply` writes into AGENTS.md has a new rule: a repository with no `user.email` of its own: before its first commit, ask the owner which name and email its commits are by and set them in that repository (`git config user.name …`, `git config user.email …`), never the global config; never commit with the global identity. The rules are now v2, so every repository holding the v1 block reads "outdated (v1 → v2)" in `worktrees rules status` and "from an older worktrees (v1 → v2)" in the project sheet, never "edited by hand", until `worktrees rules apply` is run there; a hand-edited block is still left alone. An older worktrees reads the v2 block as newer and does not take the rule back out. The close-out skill's marker moves to v2 with it, its text unchanged. Every launch gets the same rule too: Codex, pi and Kimi in their always-on rules line, Claude in the `worktrees` skill's Finishing section.

### Fixed

- **A lane's `report` now reaches a Claude `(main)`, and a shell can wait for it.** A Codex lane finished, reported to `(main)`, and `(main)`'s Claude heard nothing: the note at its next prompt named only lanes that finished *without* reporting, and nothing else said a message was waiting. Now the next prompt (and a session's start, a compact and a clear) also names the place's unread messages: how many and from whom, never a word of them, each once per Claude session. Read them with `messages`, which is still what marks them read. An auto-clean report is still said whole, as before. New: `worktrees wait <slug> [--until idle|message] [--timeout <secs>]` blocks until the place's agent stops working (idle, the default) or an unread message from it reaches your place, with no two-minute cap, using the same checks as MCP `wait`. With no `--timeout` it waits until then. It prints one line and exits 0 when the condition holds, 75 on the timeout and 2 when refused (an unknown place, your own place, another project out of reach); `<project>:<slug>` works where MCP `wait` takes it. A Claude `(main)` runs it in a background shell for a Codex, pi or kimi lane, and the shell's exit wakes it: the worktrees skill, the rules line Codex, pi and kimi get, and the line `create_worktree` and `open_place` print after a brief now say so, instead of looping MCP `wait`, which returns within two minutes and holds the server's other calls meanwhile.

## [0.61.0] - 2026-12-12

### Added

- **Clean up merged lanes (beta).** Turn it on in Settings → General → Beta features. When a lane's pull request has merged and the branch's tip is exactly the head that merged (a squash-merge counts), worktrees cleans the lane up on its own: it keeps a copy of `.planning/` under `~/.cache/worktrees/<project>/<place>/`, closes the place's session, removes the worktree and keeps the branch. It then leaves `(main)` a message naming the place, the branch, the PR and its merge commit, and `(main)`'s Claude is told at its next prompt. A lane stays as it is when it has a commit past what merged, any changed, staged or untracked file, a busy or waiting agent, an unsent draft, an open dock terminal, a pin, a lock, a session someone opened by hand, or a project with a compose stack, or when it was opened again after the merge. git will not remove a worktree with a checked-out submodule, so such a lane is removed with `--force`, but only when every submodule is clean, at the commit the merged branch records, and holds no commit of its own; otherwise it stays too. It never forces past a lock, never deletes a branch and never touches `(main)`. It uses the pull requests the app has already fetched, so a project's PRs must have been on screen once.
- **A `!` line in a Claude place's chat runs in Claude's shell.** Type `! worktrees trust codex` in the composer and Enter runs it the way `!` does at Claude's own prompt: the line under the field says "runs it in Claude's shell", Claude switches to shell mode, and the command and its output join the conversation, which Claude then answers. While Claude is working the line is queued and runs when the turn ends. Before pressing Enter the host checks that Claude shows shell mode holding exactly that command, and never presses it otherwise. It is one line of at most 512 bytes, the size Claude shows whole rather than folding into a placeholder, with no control or invisible character. Claude's only: Codex, pi and Kimi say so by name and point at their terminal. A paired device needs the admin and stream permissions, the same reach a dock terminal already gives it. Agents still cannot send a `!` line to one another, and `#` stays refused. A host from before this says to update Worktrees on it.

### Fixed

- **A Codex lane was refused for a folder-trust prompt it would never show.** A lane runs on its own app-server, and its terminal (`codex --remote`) never asks about folder trust, so a `create_worktree` for Codex in a repo Codex did not trust was turned away, while its forced retry started at once (Codex 0.177.3). The check now refuses only a launch that does reach the prompt: Codex on its own screen, or a lane whose app-server could not start, which now says so in the launch's answer instead of "Session ready". The retry it prints carries the model and effort you asked for. Codex 0.177.3's prompt ("Folder access") also reads as waiting again, in the dot and in the chat.
- **`report` now says whether anyone will see the message.** It used to answer "its agent sees it with messages, or wakes from wait" even when the recipient sat idle at its prompt and would never look, so a hand-off needed a second, manual nudge. The reply now says what is true: no agent runs there (it is read when the place is next opened), the agent is idle or busy (it sees the message only when it calls `messages`, or inside `wait`), or it is stopped on a prompt. For an idle agent the reply names how to notify it now: Claude's `SendMessage` to its session name, or `send` for a Codex, pi or kimi place. A new `recipient` field carries the same in data. Filing a report still wakes nobody. Applies to a place, a place in another project, a workspace chat and an idea conversation, in both directions. For a workspace chat or an idea conversation it also says when the app will type its one line into it to say a message waits (while the app runs with that beta on), and the `recipient` field marks that as `engine_wakes`.
- **The chat reads Claude Code 2.1.340's and 2.1.341's questions and permission prompts again, and answers them.** 2.1.340 redrew its AskUserQuestion: the head is `Ask · <header>`, or a tab bar that marks the current tab only in reverse video. The list has no rule and no "Chat about this", and its free-text row is now "Type something else". A permission's key hints now end on "Esc to cancel" where they used to start with it, and the folder-trust prompt's are lower case, as 2.1.341 writes every hint. So every such prompt showed "answer it in the terminal", and a Claude waiting on folder trust had no amber dot. Each of them now reads, agrees with the call Claude's hook kept, and answers from the chat: single and multi-select, a tab at a time, and the review. A form one row taller than its pane reads from its tab bar, which Claude now marks itself (`↑ 1 more line`). 2.1.346's folder-trust prompt in a linked worktree, which names the repository and says a yes trusts all of it, reads too: "No, exit" answers from the chat, and trusting stays the host's. Older Claudes read as before.
- **The chat no longer shows a block you never saw as your "No".** Under Claude Code's auto mode, a call the classifier refused (or a settings rule or a hook) appeared as a permission card with a "No" bubble from you, stamped "Answered", though nobody had asked you anything. Only your own refusal is a permission answer now. A call something else refused stays a failed tool call and says who blocked it ("Blocked by auto mode (destructive or unwanted actions)", "Blocked by a rule", "Blocked by a hook"); a blocked question or plan is that call too, not "Declined to answer" or a rejected plan. It is a new optional `blocked` field on a tool step of `agent_turns`: an older desktop or the iOS app ignores it and still draws a failed call, never your answer.
- **Several large images in one chat reply broke the app's connection to its engine.** An agent's reply that linked a handful of full-size renders (2–3 MB PNGs) showed some of them; the rest read "image not shown — worktrees serve sent an unreadable frame: SyntaxError: JSON Parse error: Unterminated string", and the app reconnected, taking every terminal on that connection with it. Each image travels as one reply of 3–4 MB, and serve closed a connection when a reply arrived while 8 MiB was already queued for it, which the fourth image did. It cut off the reply it was writing, and WebKit hands such a cut-off message to the page as if it were whole. Now a reply waits for room instead, so a burst of images arrives one after another, and only a client that has read nothing for a minute is disconnected. A large reply in the queue also no longer ends the terminals and dock shells that print while it waits: their share of the queue counts their own output only. If a connection does end in the middle of a message, the app now says so ("the connection to worktrees serve closed in the middle of a message") instead of blaming serve's output.
- **The usage meter shows only agents installed on this machine.** A Codex or Kimi whose CLI is not installed no longer appears anywhere in it: not in the strip, the rail tile or a place's footer, not in the hover or pinned panel (which drew "Kimi · CLI missing"), and not in its spoken label. Neither appears before its first answer either, so a launch no longer shows "Kimi checking…" for a moment and then takes it away; Claude's own "checking" is unchanged. One that is installed but signed out still shows, with its "sign in". When nothing is left to show, the meter keeps its "Usage ▾" form and the panel says no chosen agent is installed. Settings → Agents → Plan usage says "not installed" beside the checkbox of a plan whose CLI the meter did not find.
- **A new project's first commit was made with your global git identity.** Creating a project (the New project dialog, Approve on a chat's request for a new project, which is how a plan's `new:` row reaches creation), turning a plain folder into a repository, and "Create initial commit" on a repository with no commits all committed with no identity of their own, so git took whatever the global `~/.gitconfig` named, even where that was the wrong person. Each now asks who the commits are by: a name and an email, offering the ones your other projects use and the global one, with none picked for you. The answer is written to the new repository's own git config (`user.name`, `user.email`) before its first commit, and the global config is never written or used in its place. Without one nothing is made and the refusal says what to give. A repository that already has its own `user.email` keeps it and is not asked. `worktrees new` in a repository with no commits now says to set that repository's own identity first, never the global one.
- **The app icon now follows the macOS icon grid, so the Dock no longer draws it about 17% smaller than other apps.** The old icon file was a white square with the green tile inset, so macOS showed the tile at 682 px inside a pale rim. The green tile now fills macOS's own icon shape at 824 px, with the system's rounded outline and shadow (measured against Claude.app and Notes.app). The PNGs and `.ico` used on Linux and Windows are regenerated from the same art.
- **The chat answers Claude's "Press Enter to continue" dialog.** `/login` ends on one (`Login successful. Press Enter to continue`), drawn where the composer sits; the chat showed "Claude needs your answer in the terminal" and could neither answer it nor send a message until Enter was pressed at the terminal. It now reads as a question with one choice, **Continue**, answered through the same path as any other (the prompt is proved on a fresh capture, one Enter is pressed, and a dialog still drawn after it is reported unconfirmed, never pressed twice); Enter on the card answers it too. Only a dialog that says `Login successful.`, whose last row ends on `enter to continue` in any case (Claude 2.1.341 writes its key hints in lower case), with no composer on the screen reads: a message quoting it above a live composer does not, and neither do Claude's usage-limit notices, which end on similar words. Nothing new on the wire: an older client sees a question with one choice.

## [0.60.0] - 2026-12-09

### Added

- **(main) keeps the project's plan, and every lane sees it** (full planning). A (main) launch points `.planning/.active_plan` at `orchestrator` and makes `.planning/orchestrator/` when nothing is pinned yet (an existing pointer is never changed), and (main)'s start-up line says the plan holds the overall goal, each lane and what it is for, and their status. A lane's start-up and prompt reminders carry a short "project" section beside its own plan: (main)'s goal and current phase, read from main's working tree and labelled as main's, or "no project plan yet". MCP `place_status.plan` carries it as `project`, and the Plan tab shows it as one line.

- **Where you left off is a recap of what you were doing** (Where you left off beta). Back after six hours or more, the panel and Home's section list up to six things you worked in during the day before you left (places, workspace chats, idea conversations), each with two or three short reminders: what you last asked, where the agent got to (its reply's first line, or that it is waiting on you, still working, finished or failed), and what waits on you or the plan's current phase. A line under them counts what happened elsewhere while you were away; What else turns to the ranked list as before. It is built by template from what is on disk (each harness's own log, the plan, the place's state, the new visit log), never by a model and never by asking an agent. Claude, Codex and Kimi entries say what was asked and answered; a pi entry says its state only, as pi's log is not read yet. To know where you worked, serve keeps a visit log in its config directory (`left-off-visits.jsonl`: which place, chat or idea conversation, and when; no text), written only while the beta is on. A window without focus sends nothing until it has focus again, and a visit is not an audit record. A line another place sent an agent, or one the app typed to start or wake it, never counts as what you asked.
- **A lane an idea conversation starts reports back to it** (Ideas beta). An idea conversation now has its own address (`idea:<idea>/<conversation>`) and inbox: the lanes it briefs are told that address, a lane's `report` with no `to` goes there while the conversation runs, and the conversation reads reports with `messages` and waits for one with `wait` (until "message"). It answers with `report`, threaded by `reply_to`. While it sits idle, a place's report wakes it with the one line the engine types (a count and the senders, never a word of the message), under the workspace-chat wake's limits: once per batch, at most once a minute, only when idle with an empty message box, never for a chat's or another conversation's message, recorded in the audit log (the owner's decision of 2026-12-07). Any place in a project of a workspace linked to the idea may report there; others are refused. The place's header says "started by an idea conversation". The inbox is kept in the engine's own folder, never in your ideas folder.

### Changed

- **A lane on full planning must plan.** Its start-up line now says it MUST write its plan in `.planning/<topic>/` before it starts the work and keep it current, where it used to suggest the planning-with-files skill "if you have it".

### Fixed

- **Where you left off showed nothing after a day away** (Where you left off beta). A return opened the panel only when something had finished after you were last active, so work that finished while you were still there and was never looked at kept it closed. A return now opens whenever there is anything to say, once a day as before.
- **Full planning keeps a lane's plan files out of git wherever it writes them.** The planning-with-files skill writes `task_plan.md`, `findings.md` and `progress.md` at the root of a place unless told otherwise, and nothing ignored them there, so `git add -A` committed them. A project on full planning now also gets `/task_plan.md`, `/findings.md` and `/progress.md` in its `.git/info/exclude` (local, never committed), wherever `/.planning/` is added: the setting, `new`, and every launch, so a project already on full gets them on its next launch. Files the repo already tracks are left alone and said to be the repo's own. The start-up line also says the plan goes in `.planning/<topic>/` and not at the place root, and how to start one there with the skill. `worktrees doctor` names plan files at a place's root that git would commit, and the `mv` that fixes them.
- An idea conversation and a workspace chat are told, when they brief a lane, that its plan files go in `.planning/<its slug>/` and stay out of commits (Ideas and Workspace chats betas).
- **Idea conversations and workspace chats always have their worktrees tools** (Ideas and Workspace chats betas). They relied on the worktrees MCP server being set up in Claude's own config, and on a fresh install it was not: a conversation started with no tools and could only tell you to check the setup. Each one is now launched with its own worktrees server, whatever Claude's config holds, and a resume carries it too, so one started before this gets its tools on its next resume. If you also set the server up for Claude, the chat's replaces it for that chat, so there is exactly one. That server can always make changes: a read-only machine-wide install no longer makes chats read-only, though each chat mode keeps its own limits on what it may do. Only a Mac with no worktrees command-line tool leaves a chat without its tools, and the chat or conversation then says so, with the way to fix it.
- **serde 1.0.230.** serde, serde_core and serde_derive 1.0.229 were yanked from crates.io.

## [0.59.0] - 2026-12-07

### Added

- **A chat asks for a project, and you approve it in one click** (Workspace chats beta). When a workspace chat needs a repository it does not have, it asks: a url to clone, a new repository's name, or a folder you already have. The request raises a notification (the system's while the app is hidden, a card in the window otherwise), whose **Open** takes you to the chat that asked, where the request waits above its transcript; it is also in the workspace's Overview. **Approve** clones it (or makes it, or adds the folder) into your usual projects folder, registers it and adds it to the workspace, all at once. **Edit…** opens the usual dialog for another name or folder, and **Decline** does nothing. The Overview then says which chat added the project. A chat never clones, makes, removes or unregisters a project on its own, and a url with a password in it, a folder inside another project or inside a bigger repository, a linked worktree, the ideas folder or the workspaces folder is refused, when asked and again when approved. Requests made before this version are shown the same way, and are not announced again.
- **A chat can act on a project the moment it joins the workspace** (Workspace chats beta). It can list its places, start and message lanes and edit plans there at once, without a resume, and reads its files as soon as the engine has updated the workspace's rules. The `workspace` tool says, per project, whether the chat can act on it and read it, and why not.
- **An idea conversation can carry its idea all the way to running projects** (Ideas beta). Through its own worktrees tools it can edit its idea and its plans, make a plan, make a workspace for the idea, ask you for projects (approved in one click, as above), and hand the work on: message a workspace's chat, or brief lanes itself when the workspace has none. It never starts a workspace chat, and never closes or removes a place. Its message to an idle workspace chat wakes it with the one line the engine types for a place's message, under the same limits (the owner's decision: "an idea conversation's message wakes an idle workspace chat, under the wake's existing limits").
- **`close`, `rm` and `doctor <place>` say what a place left running.** After a place's sessions end, they list every process still running from it, with pid, age and command: anything its panes started, including daemons that detached (Gradle, Kotlin, `adb fork-server`, `nohup` or `setsid` jobs), and anything whose working directory is inside the place. A simulator such a process names is given with its own `xcrun simctl shutdown <udid>` line. Each list ends with a `kill <pids>` line you can run. `--kill-leftovers` sends TERM, then KILL, to the ones the place's panes started and nothing else: a process listed only because its working directory is inside the place (a terminal or an editor open there looks the same) is named with its own line to check, and never stopped. The app's Close and Remove show the same warning.
- **Mark up an image in the chat and send it back.** Hover an image in a place's chat and press the pencil (or open it and press **Mark up**). Draw with a pen, arrow, rectangle or ellipse, add text labels and numbered pins with a short note each, pick a colour, undo and redo. **Send now** (offered when the message box is empty) sends the marked PNG with the pin notes as `1: …` lines in the same message; **Add to message** attaches it to what you are writing. It works for every agent: Claude and Codex open the picture from its path, and the notes carry the feedback for any that cannot. The picture is flattened to a PNG with no photo metadata, at most 4096 px. Touch and Apple Pencil work, and a palm resting beside a pen is ignored. Images you sent now show as thumbnails under your message, and open the same editor.
- **Codex lanes take a model and an effort, and say when Codex refuses them.** `create_worktree`, `open_place` and `worktrees new/open` take `effort` (`--effort`): for Codex it is passed per launch and never written to `~/.codex/config.toml`, checked against the levels the model offers; for Claude it is `--effort`. A Codex model is now checked against Codex's own list before anything is created: a family word such as `astra` resolves to its best model and says so, a retiring model is replaced by its successor, and an unknown one is refused with the models Codex offers. A Codex lane whose first turn fails (the model refused, an account limit) now answers the launch with Codex's own message instead of "Session ready", `place_status` and `wait` say `failed:` instead of idle, and a refused start no longer counts as a session that has run, so the brief is sent again on the next open.
- **Every Codex lane runs on its own private `codex app-server`, and worktrees drives it through Codex's program interface instead of its screen.** The lane's terminal is still the live Codex (a `--remote` client of that server), so nothing changes in the pane. Sending, stopping, approvals and the nav's dots now go through the protocol: a line sent while Codex works joins its running turn as a line typed there does, an approval is read from Codex's own request and answered by its id (the terminal's modal closes with it), and a stop is Codex's interrupt, never an Esc. If the server cannot start or stops answering, the lane falls back to the screen and the chat, `place_status` and the lane's agent row say so and why.
- **Change a Codex lane's model or effort from the chat, even mid-turn.** "Change model…" in a Codex lane's chat queues the change: it is applied when the running turn ends (at once when idle), the turn is never interrupted for it, a new pick replaces it, and it can be cancelled. The lane resumes the same conversation on the new model. It is shown in the chat, recorded in the audit log, and never written to Codex's settings. Serve row `agent_model_switch`; `/model` is refused on these lanes.
- **The new-place dialog takes an effort** for Claude and Codex, from the levels the chosen model offers, for that launch only.
- **A lane that did not start, or stopped on an error, is a notice in the nav and to its orchestrator**, with Codex's own message ("did not start", "failed"), where it used to be silent.

### Changed

- **One Update for the CLI and the app.** Settings → Updates offers a single **Update to x.y.z** that brings both to the same release, and says in words what each is, for example "CLI 0.56.0, app 0.57.0: Update brings both to 0.58.0." A mismatch alone is enough: a half that is already current stays, and the other is brought to it. The app is downloaded and verified first, then the CLI is installed, then the app is replaced and relaunched, so a failed download changes nothing and a failed CLI install leaves the app untouched, with the page saying what the CLI now reports (or that it cannot be known while its installer may still run); if only the last step fails, the page says which half moved and Update offers the app alone. A CLI that is a link (a clone's `make install`) is left where it points, a missing CLI is installed, and a development build or a window driving a paired host offers no Update and says where each is updated. "Install another version" runs in the same order.
- **The Plan button and the Plan panel are gone** (Ideas beta). Ideas no longer offers **Make a plan**, a workspace has no Plan tab or plan card on its Overview, and an idea has no plan strip. A plan document still opens from the Ideas drawer and the Ideas window as an ordinary document, marked "plan", with the usual Read, Edit and History, and it can be dragged onto an idea (or an idea onto it) to relate or merge them, like any two ideas. The app no longer reviews, starts or links a plan's work items, and it no longer shows a workspace's plan or sets one. Asking a workspace chat still does all of that: it reads, makes and updates the workspace's plan, and starts its work, as before.
- **Agents are told to shut down what they booted.** Before reporting done, an agent shuts down any simulator or emulator it started, by its own id and never `all`, and stops the dev servers, daemons and watchers it started in the background. You can change or remove the rule in **Settings → Guidance → The skill**.
- **`worktrees run` runs its command as a process group.** A TERM, HUP or INT reaches the whole job, not only its first process. If `run` is killed, even with `kill -9`, its job is stopped too. When the command exits and something it started is still running, `run` names it, and the slot is freed anyway. When `run` is a terminal's foreground job, the job gets the terminal, so ^C, ^Z and `fg` work as before; inside a pipeline (`worktrees run … | less`) it does not, and a command there that reads the terminal is stopped, with a line saying why.
- **Clicking an idea in the Ideas list opens it where it belongs** (Ideas beta). An idea linked to a workspace opens in that workspace, on its Ideas tab, and the list closes (⌥ keeps it open). If the idea is linked to several workspaces, it opens in the one you used last, and its row marks that one with ←. An idea with no link opens on its own as before, and the list now stays open until you close it. A plan document that is a workspace's plan opens in that workspace too, marked "plan", with no Link button; any other plan document opens on its own.

### Fixed

- **worktrees-core builds for iOS again** (`aarch64-apple-ios` and `aarch64-apple-ios-sim`); broken since 0.54.0, when an errno lookup sent every non-macOS target to Linux's `__errno_location`. It now picks Apple's `__error` on every Apple target, and CI checks `worktrees-remote` for both iOS targets on the macOS runner.
- **The app no longer piles up dead `tmux` processes.** Every closed terminal and dock shell left a `<defunct>` process under the app's engine (94 after three days). They are now reaped.
- `worktrees new --brief` given a file path now refuses, before it creates anything, and points to the new `--brief-file <file>|-`, instead of saving the path as the brief. `open` takes `--brief-file` too, as another name for its `--brief`.
- **A workspace chat could rewrite its own permission rules** (Workspace chats beta). Claude reloads `.claude/settings.json` in the folder it runs in while it runs, and a chat's folder was its own to write, so a chat could grant itself reads its launch did not give it. That file is now the engine's: it is kept current with the workspace's projects, a key you put there is kept, a file the engine cannot read as settings is left alone and the chat is not started until it is fixed, and chats and idea conversations are refused, in their file tools, any edit under their folder's `.claude/` (through another letter case or a link too). A chat or idea conversation whose folder cannot be named in such a rule is not started, and says why.
- **A Codex 0.174 composer was unreadable**, so sending to a lane showed "Typed, but not confirmed" and `/model` from the chat failed with "could not be seen in the agent's prompt". The not-confirmed wording now says when it is safe to send again.
- **serde_json 1.0.157**, for RUSTSEC-2026-0649: an older serde_json skips JSON validation when it reads a raw JSON value out of a map.
- `close_session` no longer prints "nothing to close" immediately before closing the session it found.

## [0.58.0] - 2026-12-06

### Added

- **Where you left off (beta).** After more than six hours away, a corner panel shows up to five places that changed, once a day. Pick a place, use **Next**, or ask **What else** for the next page. Its close button shrinks it to the rail. Escape shrinks it only while keyboard focus is inside the panel (Tab to it); anywhere else, Escape stays with your terminal or the dialog in front. Reopen it from the rail for a fresh list that day. Home shows the same digest and keeps its resume list when there is nothing to show. The panel never takes the selection or the keyboard. Turn it on in Settings → General → Beta features.

- **Plan and connect ideas in the main window.** Relate, merge, split or extract a selection, combine ideas, and make a plan. Plans show their sources, projects and work items above the document: link a workspace, review a brief before starting, or link an existing place. The Ideas window shares the same controls.

- **Talk an idea through beside its document in the main window.** Start or resume a conversation, send messages and attachments, answer prompts and quote an editor selection. Workspace conversation rows open the exact chat in main, and Back and Forward remember it. The Ideas window keeps the same chat controls.

- **Ideas has a drawer in the main window.** Open it from the lightbulb or ⌘⇧I to search unlinked ideas or browse All ideas, create or adopt a note, and link it to a workspace by menu or drag. The drawer covers only Places; opening it leaves the main pane and terminals in place.

- **Open an idea on its own in the main window.** A linked idea’s menu offers Open on its own, with its document, linked workspaces, conversations, related ideas and history. Back and Forward return to it, and unlinked ideas open there too. The Ideas beta controls it; the Ideas window still floats documents as before.

- **Pop a lane, a workspace chat or an idea out into its own window.** Right click it and choose **Pop out**. You can have many windows out at once. Main shows a card in its place, and clicking it in the sidebar brings its window forward. **Dock to main** puts it back, and **Main window** brings main forward. Each window remembers its own frame and full screen. An idea with unsaved text keeps its window open until it is saved. ⌘Q then brings that window forward instead of quitting, and a second ⌘Q within five seconds asks whether to quit and lose the text. Closing main while a window is out hides main instead of closing the windows; the Dock icon or **Main window** brings it back, and the app quits when its last window closes. ⌘F finds in a popped-out lane and in a document, as in main. A popped workspace chat shows the chat and the workspace Terminal only for now. Part of the Ideas beta, and not on a paired host.

### Changed

- **The Places sidebar drops its header and filter box.** Home leads straight into the view switch. Sorting and **Show all** live in **Settings → Layout**; the Places drag grip sits beside Home. The attention filter and its workspace-wide count are removed, while each row keeps its own status.

### Fixed

- **Acts between ideas no longer leave a stale document or lose text open elsewhere** (Ideas beta). After a Split, a Start, a linked place or a plan edit, the main window and an idea's own window show the new text at once instead of a few seconds later, keeping the cursor, the selection and Undo, so typing straight away no longer meets a conflict that undoes the act. A Merge, a Combine or an Undo, in any window including the Ideas window, first saves the other idea wherever it is open, and stops with that window's reason if it cannot be saved. Undo no longer writes over an idea you restored from History since, and a Merge or Combine done in an idea's own window can be undone where the result opens. Merging into an idea that is open in its own window now moves the main window to that idea's card instead of leaving it on the idea that was merged away. The search and title fields of the idea dialogs are styled in the main window and idea windows, **Relate…** and **Merge into…** in the drawer open in the window an idea is popped out to, and an idea window offers no acts once the Ideas beta is off. A failed Start says why in its dialog.

- **A test build of the app can no longer act as your real app.** A build that is not an installed release (a debug build, or an unbundled `target/release/app`, under `tauri dev` or opened by hand) now refuses to start when it would use the real app's identifier or a tmux server that holds your real sessions: the default one, or any server it inherits by being started from inside a tmux session. It stops before it reaches any engine or tmux, says why in a dialog and in `app.log`, and names the two ways out: `app/scripts/sandbox.sh --app`, or `WORKTREES_DEV_ALLOW_REAL=1` for a developer who means it. Every window of such a build shows a **DEV** marker with its version, identifier and tmux server, and the main window's title says DEV too. Installed apps, including one the in-app updater relaunches, start as before with no marker. `sandbox.sh` (and `--app`) now gives the sandbox its own tmux server, and prints the `tmux -S` line to inspect it; its `--clean` only ever touches that server. `make dev-app` now runs the app through the sandbox.

- **Every lane in Places shows its age again.** Since 0.56.0 a lane's last-worked time (`1d`, `2h`) showed only on the selected or hovered row, in Workspaces and All projects alike; it is back on every row, as it is for workspace chats. The branch and git counts still wait for hover.

- **A markdown table no longer crushes its short column.** A table in a chat reply (and in every other place markdown is shown) could squeeze a column of short words to two letters a line, "Na / me", "He / ca / to / n", beside columns of prose. A column is now never narrower than its longest word, and a table that cannot fit scrolls sideways inside its own box. Long links and code in ordinary text still wrap.

- **A request the engine is too busy to take is no longer lost, and congestion shows in the bottom rail instead of a bare “busy” toast.** It waits and is sent again as soon as the engine has room, for up to 15 seconds, and the bottom rail says how many wait ("Engine busy · waiting to send 3"). Only one that still cannot be sent after 15 seconds is reported as refused. Keys typed into a terminal keep their order, and a repeated background refresh waits as one request.

## [0.57.0] - 2026-12-03

### Added

- **An idea's conversations show in the workspaces that link it.** With Ideas and Workspace chats on, a workspace's Chats list in the sidebar, its Overview's Chats card and its Chats tab list the conversations of every idea linked to it, after the workspace's own chats, with their live state: waiting on you, working, open or ended. A small light bulb stands where a chat draws its dot, in the same colours, so an idea's conversation is told from the workspace's own chats at a glance. The same conversation shows in every workspace that links its idea, and a click opens that exact conversation in the Ideas window, where it lives; unlinking the idea from one workspace takes it out of that one only. They count with the workspace's chats: in "N chats live" beside its name, "N live" in the sidebar, the Chats tab's filter and the Overview's **All N**. The Ideas window now also lists the conversations of ideas that were merged into the open one.
- **A workspace chat can ask for a project, and you decide.** With Workspace chats on, a chat that needs a repository it cannot reach asks for it with `request_project`: a URL to clone, a new project's name, or an existing folder. The request appears first in the workspace's Overview, under **Project requests**, with the chat's reason. **Review…** opens the dialog you would use yourself (Clone from URL…, New project…, Add existing…), filled in and aimed at that workspace, and nothing happens until you press its button; **Decline** leaves everything as it was. If a project was made but could not be added to the workspace, the request offers only **Add to <workspace>**, so nothing is cloned twice. A chat never asks with a password in the URL, for a folder inside a private project, or for a local repository to clone, and a project added for it is read from the chat's next start or resume.
- **Agents and the CLI can organize projects into named workspaces.** New MCP tools list workspaces, register a project by path, create or rename a workspace, and add or remove a project's membership; writes require `--mutations`, and a lane narrowed to its own project cannot use them to reach another. The same operations work outside a repository with `worktrees workspaces ls [--json]`, `create`, `rename`, `add` and `rm-project`, alongside `worktrees projects add`.
- **A lane that finishes without reporting is announced to the place it reports to.** When a lane's agent goes idle after a turn, or its session ends, and it filed no `report` (or Claude `SendMessage`) since the turn began, the place its reports route to learns of it no later than its Claude's next prompt: a one-line notice from a new `UserPromptSubmit` hook (and `SessionStart`, again after a compact or clear) in the always-on prompt plugin, said once per Claude session. It is derived on read from the probes, the transcript's own timestamps, the message log and git; nothing is written to a repository, no serve is needed, and nothing is typed into a pane. MCP `place_status` gains `unreported_finish` and `messages` gains `unreported_finishes`, which is how a Codex, pi or kimi orchestrator (no hook) sees it. `create_worktree` and `open_place` with a brief now end by telling the caller to subscribe (`SendMessage` with `notify_when_idle: true` for Claude, `wait` otherwise), and the worktrees skill says so and tells a lane to `report` before it stops. The nav draws it too: a small amber dot beside the row of a lane that finished and has not reported, titled "Finished 12m ago (2 commits ahead) and has not reported to orchestrator". The engine decides (the same rule as the hook, carried on the place row as `unreported_finish`) and the app's poll keeps it current from a per-project cache, about 0.2 ms a tick when nothing changed; a visit does not clear it, a `report` or a newer turn does. Design and open questions: `docs/proposals/lane-finish-notice.md`.
- **Attach files in workspace and idea chats.** Pick, paste or drop files into the composer. Sent messages show file chips. Workspace chats save uploads up to 4 MB in shared memory. Idea chats save uploads up to 8 MB with the conversation, where they stay when you link the idea to a workspace.
- **A workspace chat in Places shows a chat bubble.** Lanes keep their round dot, so you can tell chats from lanes at a glance. The bubble's colour and fill follow the chat's state as the dot did: orange when it waits on you, green when it works, a green outline when it is open and idle, purple with a halo while it folds into memory, and red when the fold failed.

### Fixed

- **The Ideas window says why a conversation did not start, where you are looking, and lets it go.** A refused New conversation, Resume, Close, Remove or Rename now shows in the conversations panel, beside the button you pressed, so it is seen even in a narrow window. It is one short line, such as "Could not start: 4 agents are already live (limit 4).", with the full message behind **Details** (wrapped, so long session names no longer run past the edge) and a **Dismiss**. It clears when the same action next succeeds or when you open another idea; before, it stayed above the idea's title, beside the conversation that had started since.
- The Ideas window lists every workspace when linking an idea or assigning a plan. It marks workspaces that already have the idea or a plan, and **New workspace…** creates an empty workspace and links the idea in one step. An open idea now names the workspaces it is linked to beside **Link to workspace…**: a click shows the workspace in the main window and × unlinks it, and a link or unlink made in either window shows in the other without a reload.
- **A running MCP server sees projects registered after it started.** Cross-project lookups now read the current registry, so a project added with the CLI or another session no longer answers “no registered project is named …” until the server is restarted.
- **An email address in markdown no longer has a strike through it.** A bare address, `<address>` or `[label](mailto:…)` is drawn as plain text, in chat and in the docs viewer, instead of as a struck-through "blocked link". It stays unclickable; links with other refused schemes (`file:`, `data:`, `javascript:`…) keep the warning style.

## [0.56.0] - 2026-12-01

### Added

- **Images written as HTML show in the Files tab.** A README's `<img>`, a light/dark `<picture>`, a `<p align="center">` or `<div>` around images, and a badge row of `<a href><img></a>` now draw as images, in the dock's viewer and in the reading overlay, where they were shown as tag text. They load as `![alt](path)` does: a path is read from the place, a remote one is shown as a note and never fetched, and `data:` or any other scheme is not loaded and says so. A `<picture>` picks its `prefers-color-scheme` source by the app's theme (not the OS) and changes when you change theme; any other `media` uses the `<img>`. `width` and `height` as plain numbers are kept, never wider than the column. Nothing else in raw HTML is drawn: tags such as `<script>`, `<svg>`, `<table>` and text beside an image stay literal. The browser docs viewer draws `<picture>` the same way, by its own page's theme.
- **`worktrees digest`: where you left off, by rule.** It lists the places that want you across every registered project, at most five by default: an agent waiting on your answer, work finished since you last looked, a pull request with failing checks, requested changes or conflicts, a message left unsent at a prompt, work that exists only on this machine and has gone untouched, then whatever was active recently. One line per place, from a fixed wording, with your last prompt cut to 80 characters for places active in the last two weeks. It reads only what is already on disk and in tmux: it starts no agent, fetches nothing and writes nothing. A private project, or one inside a private project, is left out and counted. `--json` gives the full answer, `--since <epoch>` says whether anything changed after that time and `--limit <n>` sets the length. Serve has the same answer as a `digest` row, for the host's own window only. Nothing on screen uses it yet.
- **Where you left off: the return rule (beta groundwork).** With the new, off-by-default **Where you left off** beta switch on, the app detects when you come back after more than six hours away. It remembers the last input or window hide across a quit and relaunch, and catches a laptop that slept with the window showing. A digest panel can open at most once per local calendar day; an unchanged digest leaves a later return eligible. The panel itself is still being built.
- **Rename a lane, a workspace chat or a workspace right in the sidebar.** Right-click its row and pick **Rename…**, or press F2 to rename the lane, chat or workspace on screen. The row turns into a field with the name selected. Enter or a click elsewhere saves, Escape cancels. An empty name returns a lane to its folder name and leaves a chat's or workspace's name as it was. Only the name you see changes: the lane's folder, branch and session, and the chat's address, stay the same. A click on a row still selects it at once, and a double-click on a lane still opens it. A double-click on a workspace's name no longer renames it: renaming is always the menu or F2. The chat's own header saves on a click elsewhere too now, where it used to drop what you typed.
- **A workspace's view has a terminal.** With a workspace open (its chats, memory or overview, no place selected), the Terminal button in the right rail now works: its shells start in your home folder, and a new tab starts there too. Each workspace has its own tabs, and they are remembered like a place's: their names, the tab in front, the folder each was last in, its output and its command history all come back after a restart. Opening or closing the terminal in a workspace leaves every place's panels as they were. Files, Docs and Plan stay a place's. Removing a workspace closes its shells and forgets what they kept. These shells run on the computer worktrees runs on, so a paired device cannot open one.
- A workspace chat that sits idle now hears a lane's report. When a report arrives, the app types one line into the chat: how many messages wait and who sent them, never their words. It does this only while the chat is idle, with nothing typed in its box and no question or fold up. It types once per batch and at most once a minute. A message from another chat never wakes it, so two chats cannot keep waking each other. Each line is kept in the audit log. Part of the Workspace chats beta.

### Changed

- **Places and the place header are quieter by default.** Hover or focus to see more details. Selected lanes keep their details, and warnings stay visible. Open a project warning chip for the full notice. Right-click a lane or press Shift+F10 on its row for actions like Pin and Switch agent. Choose **Show all** in Places or in Layout settings to keep the full controls visible.
- **Kimi lanes ask only when it matters.** Kimi lanes now start in Kimi's Ask When Needed mode: routine edits and commands run, and Kimi still asks for `rm -rf`, power-off and disk commands, `.git` internals, secret files, questions and plans. Choose it in **Settings → Agent policy → Kimi permissions**: Always Ask (Kimi's own default, which asked before every command), Ask When Needed, or Never Ask, which asks you to confirm. It applies to the next Kimi launch, resume included. A resumed conversation that Kimi left in another mode keeps it under Always Ask, because Kimi has no flag for Always Ask; the launch and `worktrees doctor --kimi` say so. The presets set it too: Cautious is Always Ask, Balanced Ask When Needed, Autonomous Never Ask. Only this computer's Settings changes it: never a repo, an agent or a paired device. `doctor --kimi` and `place_status` say which mode a lane is in. Kimi has no sandbox in any mode.

- **Workspace chats use the same reference dock as lanes.** The right rail opens Overview, Memory, Plan, Ideas, Chats or Terminal. Use ⌘J, the active rail button or the dock’s close button to give the chat more room. The chat title menu holds read access, tool setup and Close. The chat still shows when it is folding or has no worktrees tools.

### Fixed

- **A long message to an agent no longer stops part way on Claude Code 2.1.332.** Sending a message from the chat (or an Ideas conversation) that was taller than the agent's input box, about 600 bytes of prose in a small 80-by-24 pane, failed with "the agent's input could not be read part way" and left the first part sitting in the box. Claude 2.1.332 draws a box that has scrolled differently from 2.1.318, and worktrees did not recognise it. It reads both now, with every check against someone typing at the terminal kept.

- **A project inside a private project now counts as inside it whatever its folder is called.** A private project whose path has a character no permission rule can hold (a letter like é, or a name ending in a space) did not count as holding the projects inside it, so a workspace chat gave their path's characters as the reason they were not read, rather than the private project around them. They were never read either way; the reason is now the right one, and the digest leaves them out with the private projects.
- **Reopening a lane resumes its own Claude conversation, and Claude 2.1.332's resume picker is read.** After a restart, a lane's chat said "Claude is starting…" and then failed with "has written no session file yet" while the terminal showed Claude's Resume session picker, which Claude 2.1.332 words differently from before and the app did not recognise. Now a reopened lane (the app, `worktrees open`, MCP `open_place`, a restart) finds the conversation of its own folder that was started under its own session name (the newest one, by the times written in it; a conversation you renamed with Ctrl+R no longer matches) and resumes that one by id, so the picker does not appear, and this wins over a configured `ai_resume_arg`. With no such conversation the picker still appears, and the chat now reads it, as a question with the conversations as choices. A Claude that stays on a screen the chat cannot read now says so, with **Open the terminal**, instead of ending on the raw error.
- Workspace headers and the view switch no longer disappear when adding a project from the CLI coincides with a busy server. A failed workspace refresh keeps the last loaded list and retries automatically; a first load that fails can recover too.

- **A Kimi lane that finished no longer shows as working.** Kimi Code 2.8 writes the end of a turn differently, and worktrees kept reading a finished Kimi lane as busy: a green dot with no done ring or age in the sidebar, `busy` from `place_status`, and a `wait` that never returned. It now reads both the old and the new log, so a Kimi lane is done when its turn ends, dated by Kimi's own record, and a turn that a background task's notice continues still counts as working.

- **A chat image the agent linked by a relative path shows when it was written from another folder.** An agent that worked in a subfolder or in `.worktrees/<place>` saved to `.worktrees-attachments/agent/` in the folder it stood in and linked that path, and the chat answered "not found" for a file that existed: it looked only in the place's own root. Two fixes. The rule agents are given now says the save folder is the place's ROOT, not the shell's cwd, and a Claude session is told that root as an absolute path (from where it started), with the link written absolute. And a relative image path in a Claude reply is now resolved against the folder that reply was written in when that lies inside the place, then against the root, so an agent that `cd`s into `app/` and links relative to it shows too; containment is unchanged (no link out, no `..`, no other place's tree). A picture in another place's tree is still NOT shown in `(main)`'s chat: it is refused as before, but the message now names the place ("in place `<slug>`'s tree… `(main)`'s chat shows only its own files") instead of "not found"; behind a link the answer is still "outside this place", and a guest never learns another place's name. Codex and kimi replies carry no per-reply folder, so only the rule's change applies to them.

- **A long Kimi session shows its model again.** With Kimi Code 2.8, a Kimi lane whose log had grown past a few hundred kilobytes showed no model in the sidebar, the chat or `place_status`. worktrees now reads the model the session started on from the start of the log, once per session, and a `/model` switch made later still wins.

- **`worktrees ls` shows a Kimi or Codex lane as open.** A lane whose agent runs in its own `~agent~kimi` or `~agent~codex` session, with no other session, showed `○` in the TMUX column while `ls --json` said its session was up. The column now uses the same rule as `--json`: `●` when the place has a session open, whichever it is.

- **Stopping a message before Claude reads it no longer strands the chat.** Claude Code 2.1.332 takes a message back when Esc stops it before any reply: it leaves the conversation and its text returns to Claude's input box, which then refused every message from the chat ("the input already has text in it") while the chat still drew the message as sent. The stop now clears that box with one Ctrl+C, and only after the transcript confirms the box holds exactly that message, and hands the words back: they return to the chat's own box when it is empty, or wait behind "Put it back" in front of what you typed since, and the bubble goes. A box that cannot be proved empty again says so and sends you to the terminal. The conversation's own record no longer shows a message Claude took back once the next one is sent. Codex does the same on stop but is left as before (nothing records its taken-back message to check against), and a message queued behind a running turn is not affected: Esc sends it as the next turn.

## [0.55.0] - 2026-11-27

### Added

- **Lanes started by a lane are drawn under it in the sidebar, at any depth.** A lane you or an agent start from inside another lane now sits under that lane, with a line from its starter and a caret to fold its lanes away. A folded row shows how many lanes it hides and one dot for them: amber when any of them waits for you, so folding never hides a question. A lane whose starter is closed stays in its own group, under a dim copy of the starter that says where the starter is. Filtering shows a match with its starters above it. In a narrow sidebar deep rows stop indenting and show their level as a number. Right-click a lane for **Move to top level**, **Move under…** and **Back to its starter**: they change only where it is drawn, not who started it or where its reports go. Dragging reorders a lane among its siblings, and its own lanes move with it. The place header says who started it, where it was moved, where its reports go and how many lanes it started, and the remove dialog says where a place's lanes go when it is removed.

- **Disk says when its numbers are out of date.** A scan is kept until you press **Rescan**, and every Disk screen now says how old it is ("scanned 3 days ago"). When a place was removed after the scan, one line under the header names it and says the numbers still include it. Its row is marked and no longer opens, and **Clean up…** leaves it out. A place added after the scan, or a project that was never scanned, is named the same way. Disk still never rescans on its own.

### Changed

- **A workspace chat can do what a lane can do (Workspace chats, beta).** A chat used to propose work and wait for you to start it. Now it is an agent like a lane. It differs in two ways: it keeps the workspace's memory, and it has no checkout of its own. In each of its workspace's projects that it reads, it can start a place with a brief, provider and model, open, close and message a place, and set a place's note, pin and lifecycle (`create_worktree`, `open_place`, `close_session`, `send`, `set_note`, `set_pin`, `set_lifecycle`, `list_places`). It never removes a place. A private project, or one outside the workspace, is refused in words. The live-agent limit, the plan-window gate and host policy apply as for any launch. A place a chat starts records the chat as its starter. Its agent's reports with no `to` go to that chat while the chat runs, and up the places as before when it does not. A brief a chat writes starts with a line that says so.
- **A workspace chat makes and edits plans and ideas (Workspace chats, beta).** It can make the workspace's plan when there is none (`plan_make`), add work items (`plan_add_work`, marked "made by <chat>"; `proposed: true` keeps the old review-first mark), rewrite the plan (`plan_write`, against the text it read), and start an item as the app's Start does (`plan_start_work`). It can create ideas (`idea_create`, marked `made_by:`), edit the ideas it made or the workspace links (`idea_write`, `idea_append`), and link an idea to the workspace (`workspace_link_idea`). Every change it makes to a plan or an idea keeps the text before it in History, so each can be undone on its own. A chat is told its tools when it starts, and no longer that the plan is only your document.
- **Workspace chats and lanes message each other (Workspace chats, beta).** A chat has an address, `workspace:<workspace id>/<chat id>`, and an inbox in the engine's half of the workspace's folder. A place of one of the workspace's projects can `report` to it, and `place_status` and `read_chat` on it give its state, its SendMessage session, and what it said: prompts and reply text only. A chat reports to a place as `<project>:<slug>`, reads its own mail with `messages` and `wait`, and answers by `reply_to`. A project outside the workspace, or a private one, is refused, in words that do not say whether the chat exists.
- **Tell a workspace chat to remember or forget (Workspace chats, beta).** Say "remember …" and the chat writes it into the workspace's memory right away: a line in the index, and the detail in a topic file. Say "forget …" and it removes or corrects it in the index and every file that holds it. Each is its own change in the memory's History at once, named "Remembered: …" or "Forgot: …", and Undo takes back that change alone. Other edits in the folder still wait for the quiet minute. Forgetting takes the text out of what chats read, and History still holds it; the chat says so.
- **Choose the model a workspace chat starts on (Workspace chats, beta).** **New chat** has a ▾ beside it, in the workspace's bar and in its Chats tab. It lists every agent and Claude's models, as a new place's dialog does. The workspace remembers your choice, and the plain **New chat** starts on it with no extra step. A resume or a fold uses the same model again, and the chat's header names it. Codex, Kimi and pi are listed and greyed out, each with the reason. A workspace chat must not write in your projects or read a private one, and none of them can be held to that yet. The details are in `docs/proposals/workspace-chat-provider.md`.
- **Right-click a workspace chat to close or delete it (Workspace chats, beta).** A chat's row in the sidebar and in the workspace's Chats tab has a menu with the acts its header has: Close, Close without folding and Delete for an open chat, and Fold now, Resume and Delete for a closed one. Delete asks first, and so does closing a chat that is working. An act that would be refused is greyed out and says why, for example while another chat of the workspace is folding. The menu opens with Shift+F10 or the menu key too. The header's Fold now is now greyed out in the same case, instead of saying no after you press it.
- **A workspace chat shows the lanes' messages it has not read (Workspace chats, beta).** Its row in the sidebar has a count, and the count says the chat reads them when it next checks its messages.
- **A workspace chat with no worktrees tools says so (Workspace chats, beta).** When Claude has no worktrees MCP server, or a read-only one, the chat's header says what the chat cannot do, with **Set up**.
- **Drag a workspace chat into a place's chat (Workspace chats, beta).** A chat's row in the sidebar drags like a place. Dropped into a place's chat it adds a reference to your message, with the chat's address and how the agent there reads it.
- **A workspace's card in the sidebar no longer has the Memory, Plan and Ideas buttons (beta).** Clicking the workspace already opens its documents as tabs in the main window, so the card keeps its chats and its projects. The purple dot for a memory that changed since you looked is now on the **Memory** tab, and a document with text that is not saved marks its own tab. ⌘K still finds a workspace's documents.

### Fixed

- **Two saves in the same moment are told apart (Ideas, beta).** An idea or a plan saved twice within one millisecond, as a workspace chat can do, now lists its two History versions in the order they were taken, so "the version before this change" is the right one. A save is also checked against the text it was made from, not only the file's time, so a save that lands in the same millisecond as another is refused instead of written over it. The editor and a chat's `plan_write`, `idea_write` and `idea_append` check by the text; an older client that sends only the time is checked as before.
- **A workspace chat is no longer told its rules changed when an idea is linked (Workspace chats, beta).** Linking an idea, with **New idea** or by the chat itself, only adds what the chat may read. A chat now says its rules changed only when something it could read is gone or a project changed.
- **A lane started by a workspace chat names the chat as where its reports go.** Its lineage said `(main)` while its reports went to the chat; both now say the chat while it runs.
- **On Linux, Disk no longer deletes a folder that was made again after the scan.** Disk deletes only the folder it scanned, and a folder replaced since is refused. On Linux a folder removed and made again under the same name can get the old one's inode number back, so that check passed and the new folder was deleted. Disk now also compares when the folder was made. macOS was not affected.
- **Back and Forward work inside Disk.** Each step in Disk is a step in the app's history: a project, one of its places, a file or folder picked in the treemap. Back from a place's treemap goes to the list you clicked it from, and Back from the first Disk screen goes to what was shown before Disk opened. Disk now opens over what you are looking at and no longer selects a place. Opening it from a place's menu keeps your place selected, and **✕** or Escape takes you back to it. Over Home or a workspace view, Disk has its own Back and Forward buttons.
- **Back and Forward remember the document chosen on the Docs tab.** Back from a document you opened from Docs returns to the Docs list with that document still chosen, and the Back button names it. Forward opens it again. If the document has left the place, Back skips that step.
- **A memory file's History is part of Back and Forward.** Opening History is a step, and so is opening one change in it. Back from a change returns to the History list, and Back again to the file you were reading, with History closed. Forward goes the other way.
- **A workspace chat's terminal takes keys again (Workspace chats, beta).** It showed Claude's screen but nothing you typed reached it, so a question in it could not be answered. Lanes and a place's terminal were not affected.
- **A shell's update question no longer stops an agent from starting.** Lanes and workspace chats start in your shell, so your PATH and the rest come from your rc files. oh-my-zsh's update check could ask "Would you like to update? [Y/n]" there, and the agent never started. That shell now starts with oh-my-zsh's own `DISABLE_AUTO_UPDATE`, and the agent itself starts with your environment as before. A `zstyle ':omz:update' mode` in your `.zshrc` still wins, and another rc file's question can still stop it.
- **A place whose agent did not start shows its terminal.** When a launch stopped in the shell, the place said "No live session" and had no terminal, so the question the shell asked could not be answered from the app. It now says the agent did not start and shows the terminal, which takes keys.
- **A workspace chat whose Claude has not started says so (Workspace chats, beta).** It used to say its transcript was no longer on disk, and its field "No agent is running in this place." Now it says Claude has not started yet, with **Open the terminal**, where the question it waits on can be answered.
- **A workspace chat whose fold has landed is closed in its list at once (Workspace chats, beta).** For a moment after a fold landed, the list could say it was folded and still running, while its session was being ended. It now reads closed as soon as its fold is recorded, as the app already drew it.
- A place's Chat view shows the conversation again in long sessions. It read only the last 2 MB of the transcript, and Claude writes every request and tool result into that file, so one long turn filled it: the chat showed that turn without the message that began it, and nothing before. The chat now reads back until it has the latest turns it can show, each with its message. "The latest N turns" now also says when older turns exist beyond the count shown.

## [0.54.0] - 2026-11-26

### Added

- **Workspaces can show only your workspaces.** Settings → Layout → **Show Everything Else in Workspaces**, on by default. Off, the Workspaces view has no Everything Else: the projects that are in no workspace are in All projects, which still lists every project, and when a place among them waits for you or has work you have not seen, **All projects** in the switch has a dot. A project taken out of its last workspace leaves the view, and its Undo says it is now only in All projects. With no workspace yet the view is empty, with **New workspace** and **All projects**.
- **A workspace has a view of its own (beta: Ideas or Workspace chats).** Clicking a workspace's name opens it in the main area: a bar with Back and Forward, its name and its menu, then its documents as tabs. **Overview** says what needs you (a plan with problems, a document that is not saved), then the plan's work with **Review…**, **Link a place…** and **Show ▸**, the ideas and the projects. **Plan** has the plan's Projects (**Clone…**, **Create…**) and Work beside its text, and **Ideas** the linked ideas beside the one you picked. **New idea**, beside **Link an idea ▸** there and on the Overview, and in a workspace with no ideas, makes an idea, links it to the workspace and opens it in Edit with its title selected; if the link fails, the idea is kept, open, and the window says so. The workspace's card in the sidebar has the same documents above its projects, dashed when there is nothing behind one. Back and Forward go through workspaces, their tabs and the ideas you picked. Home is no longer lit while a workspace is shown.
- **Ideas and plans open in the main window (Ideas, beta).** They open in a workspace's tabs, in the same editor the Ideas window has: saved as you type, History, Rename, Read, `[[` links, and the same handling when the file changed elsewhere. A plan opens in Read and an idea in Edit, and the last choice you made is kept for each; the editor is fetched the first time you edit, so a document you only read does not load it. Picking a place in the sidebar saves the document and leaves it open behind the place, as you left it; if its text cannot be saved its tab does not change, and after a click in the sidebar it waits there, marked, with its banner. **Float** moves a document to the Ideas window: it is saved, closed here, and opened there, with a card in its place (**Show the window**, **Open it here**); if it cannot be saved, nothing moves. **Edit in Ideas** in a work item's review is **Edit the plan** now, and opens it here. What was called Versions is History.
- **The document header in the main window is one row (beta).** By the pane's own width, it folds what does not fit into its **⋯** menu, down to 340 px. The Ideas window's header stays as it was, and folds the same way only when its document is under 420 px wide.
- **Workspace chats (beta).** Settings → General → Beta features has **Workspace chats**, off by default and separate from Ideas. A workspace's card lists its chats under its documents: the ones that need you first, with the word for it, then the live ones, then three closed, and **All chats** for the rest. A chat opens in the middle, with the workspace's documents beside it (the bar between them drags; with under 760 px of room one side shows at a time). It is the same chat view a place has, on Chat or Terminal, and says which of the workspace's projects it can read. **New chat** starts one and your first message names it; **Close** folds it: the chat writes what is worth keeping into the workspace's memory and is closed, with a receipt in the chat (**Show the diff**, **Open the note**, **Undo**, **Redo**) and the diff beside it, unless you are editing there. While it folds one line says so, with **Show the terminal** and **Stop the fold**; a fold that did not finish says what memory may hold, with **Try again**. **Close without folding** and **Delete** are in its menu, an ended chat can be folded later (**Fold now**), **Resume** brings it back, and a start that is refused says why. A waiting chat turns its workspace's dot amber, and the **Workspaces** switch's. The filter and ⌘K find chats and a workspace's documents, and Back and Forward go through chats. A workspace's **Memory** opens in Read, with its files beside it: links open in place with ‹ ›, a missing one is dim, images are drawn, and the Overview shows the index and what last changed it. **History** is the folder's changes, the open file's or all of them, one file of a change at a time, with **Undo** (two presses) and **Redo**; an Undo that meets later edits is refused and names the files. Its chip wears a purple dot when it changed since you looked. Edit it like any document: `[[` offers its files, then the linked ideas; **New file** adds one; an image you drop or paste is kept under `files/` (4 MB at most) and linked. While a chat is live it says that the chat may edit the file too, and a change that lands with nothing of yours unsaved says so, with the diff.
- **Tidy… for a long memory index (Workspace chats, beta).** When a workspace's `MEMORY.md` passes 16 KB, its Memory tab says so with the real size ("The index is long (23 KB). Every chat reads all of it.") and offers **Tidy…** beside it. It starts a chat named "Tidy the index" on a fixed instruction Worktrees writes itself: move the detail into topic files, keep one line and a link for each fact, delete nothing, and change only the index and `topics/`. The index is never cut by Worktrees. What the chat changes is committed like any chat's work, so each change is in History, with its diff and **Undo**. The button's tooltip and its accessible name say all of this. It waits while a chat folds into the memory, and while a tidy chat runs it opens that one instead; at the live-agent limit the start is refused like any other, with **Try again**.
- **A place knows its workspace (beta).** With Workspace chats or Ideas on, a place's top bar starts with the workspace whose card you opened it from, or the only one that holds its project (with several, it asks). Clicking it returns to where you were in that workspace. The dock has a **Workspace** tab that shows the workspace's memory, plan and ideas to read, each under its own beta; **Edit in …** opens the file in the workspace's view. A workspace's chats are never inside a place.
- **A memory file floats to the Ideas window, and Dock brings it back (beta).** With Ideas and Workspace chats on, a memory file has Float as plans and ideas do. The Ideas window shows it with the folder's other files beside it. A document stays where it is until the other window has it open; a window that refuses, or does not open, is said there and nothing moves. Dock also closes the Ideas window when it was opened only for that file.
- **Workspace chats, the engine (beta).** A workspace can hold chats with Claude that belong to no project: each runs in its own tmux session, in a folder the workspace owns (`~/.local/share/worktrees/workspaces/<id>/`; `WORKTREES_WORKSPACES_DIR` moves it), with a record of its title, its times and its note's path, and it is told the workspace's projects, places, plan and ideas as it starts and as it resumes. It reads its projects without asking and its file tools may not write in them (a program it runs in the shell can); reading a private project's folder is refused to them. It reads the workspace's plan and its linked ideas too, each by its own file, and can edit nothing in the ideas folder. What a chat or you changed in the memory is committed after a quiet minute, and that change says which chats were live meanwhile. Projects are not added with `--add-dir`, which would also load their skills and run those skills' hooks. Claude's own auto memory is off in these chats, so what it writes goes to the workspace's memory. They count toward the live-agent limit, and no project's places take them for their own. Removing a workspace ends its chats and moves its folder to `.removed`, deleting nothing, and nothing in that folder can be added as a project. Closing a chat can fold it into the workspace's memory: the same conversation writes one note, named by the day and the chat's words, and updates the index, the app commits that as one change once the note has been written and Claude's own turn has ended, and Undo takes it back. What the app itself tells a chat, to start it or to fold it, is marked as the app's words and never becomes the chat's name. One chat folds at a time in a workspace; a fold with no note after five minutes, or not done five minutes after its note (the time it waits on a prompt not counted), is marked failed and the chat stays open, with what memory holds counted; a stopped fold, and a chat closed without one, commit what they left under their own names; and a fold is taken up again when the app restarts, whatever step it had reached, with one commit. No chat starts while the list of projects cannot be read, and a running chat whose rules a change has overtaken says so.
- **The engine for a workspace's memory (Workspace chats, beta).** A workspace can have a memory: a folder of its own, `~/.local/share/worktrees/workspaces/<id>/memory/`, with an index (`MEMORY.md`), notes, topics and files, with a history that Worktrees commits after a quiet minute. The history is a git repository outside that folder (`.engine/<id>/memory.git` beside it), where no chat works, so nothing in the folder is git's config or hooks, and a memory made with its repository inside is moved on first use. What the memory lists is exactly what its history holds, whatever a `.gitignore` there says. It has no remote, nothing runs when Worktrees commits it, and an undo is a new commit. A save over a file that changed is refused by what the file says, not by its clock, and keeping your text puts what it replaces in the history first. When changes keep failing to get into the history, the memory says so. A workspace's first chat makes it, every chat start and resume commits what changed since, and removing the workspace moves it, history and all, with the workspace's folder. Desktop only; a paired device reaches none of it.
- **A workspace chat's MCP server answers for its workspace (Workspace chats, beta).** A chat is now launched with its own name (`WORKTREES_WORKSPACE_CHAT`), and a `worktrees mcp` started in its folder checks that name against the workspace's record of its chats and pins that workspace, as it pins a repository elsewhere. It offers six tools and no others: `workspace` (the workspace's projects and their places with what each agent is doing, live), `place_status <project>:<slug>` (refused, in words, for a project outside the workspace or a private one), `ideas_list`, `idea_read`, `idea_related`, and, with `--mutations`, `plan_propose_work`, which adds one `## Work` item to the workspace's plan marked `proposed: <chat> · <chat id> · <when>` and starts nothing. The Plan tab shows such an item as "proposed by <chat> · not started", with Review… and Start as before. No tool creates, opens, closes or removes a place, types into a pane or messages a lane. A project is answered for only when a launch now would read it and this chat's launch did, so a project added since says "resume the chat", and one made private is refused at once. A server in a workspace's folder with no chat name, or one its record does not hold, stays what it was: a handshake, no tools, and why. Every plan edit now reads the plan again just before it writes, and is refused instead of writing over a save that landed in between.
- **Disk: how much space your places take, and deleting build output from there.** Every place is a full checkout, often with
  its own `node_modules` and its own `target/`, and nothing said what that cost. Open **Disk…** on Home, or **Disk usage** on a
  project's, a place's or a workspace's menu. Home shows every project, by workspace when the nav shows workspaces; a project
  shows its places; a place shows its files as a treemap. Sizes count what a place holds **alone**, which is what removing it
  frees: a file cloned on APFS (`cp -c`, pnpm's store) or hard-linked into another place is **shared** and drawn hatched, because
  removing this place frees none of it. So the numbers are smaller, and truer, than `du`'s, which counts every clone in full; both
  are shown. (main) is shown as its own checkout beside a dashed box of the places under its `.worktrees/`. Select a folder and
  **Delete…** it, or use **Clean up…** to delete the build output of many places at once (ticked by default: places idle for two
  weeks with no agent working). Only paths git **ignores**, holding nothing git tracks, are ever deleted, never `.git`, never
  (main)'s `.worktrees/`, never through a symlink, and only the folder the scan saw (a swapped one is refused). Deletes are
  permanent (the Trash would free nothing). In a place where an agent is working, **Delete when idle** waits for it. Time
  Machine's local snapshots can keep deleted files' space for about a day, and the view says so when there are any. Scans run only
  when asked, take seconds to a minute, and are kept until **Rescan**. On the command line: `worktrees du [<place>] [--json]`.
  Linux has no clone ids: there, only hard links count as shared.
- **Codex folder trust: allow a repo once, and its Codex lanes stop at no prompt.** Codex asks "Trust this folder?" in every repo it
  has not seen, nothing in Worktrees can answer it, and a launch into one was refused (or, forced, sat at the modal). Turn a repo
  on in Settings → Agent policy → Codex folder trust, or run `worktrees trust codex [<repo>] [--revoke]`, and its Codex lanes
  start trusted: Codex then reads the repo's `AGENTS.md` and `.codex/` config and runs without its folder prompt, so code the
  repo ships runs inside Codex with no question. **Off for every repo until you turn it on**, and only you can: the CLI and the
  desktop's Settings, never a repo's `.worktrees.toml`, an agent's MCP tools or a paired device. It rides on each launch as one
  per-run `-c` (measured on Codex 0.172.0; the inline-table form, because the dotted `projects."<path>"` form is not read), so
  nothing is saved: `~/.codex/config.toml` is never written, a plain `codex` outside Worktrees is unaffected, and turning a repo
  off applies at its next launch. A path with a quote, backslash or control character in it cannot be spelled safely and is
  refused in words. A repo that is not allowed is refused as before, and the refusal now names the new way instead of leaving
  `--force` (which only starts Codex at its prompt) as the apparent fix. `worktrees doctor --codex` (and `doctor`, and the MCP
  `doctor`) report each allowed repo and whether a launch there would be trusted.
- **A waiting workspace chat is told like a waiting agent (Workspace chats, beta).** With Settings → Agents → Notifications on, a workspace chat that stops on a question while the window is hidden raises the same system notification a place's agent does, naming the chat and its workspace; so does a chat's fold that stops on a question, and a fold that did not finish. Once per wait, never for what already waited when the window opened, and never while you are looking.
- **A workspace chat's header names its model (Workspace chats, beta).** As a place's agent label does ("Claude Opus 5.5"), from the chat's transcript, and a `/model` switch shows within a few seconds, with no restart.
- **A lane started by a lane is recorded as its child, and its reports go to it.** A place created from inside another lane —
  MCP `create_worktree` from that lane's agent, or `worktrees new` typed in its pane — records that lane as its starter
  (`started_by` in `.worktrees.places.json`, written once when the worktree is made and never by a launch). A place made from
  `(main)`, the app, a phone or a plan's Start records none, and every place that exists today has none, so they behave
  exactly as before. `worktrees ls --json`, MCP `list_places` and `place_status` carry the resolved `lineage` on every row
  (who started it, where it hangs, where its reports go, the lanes it started). MCP `report` with no `to` now goes to the
  nearest place above the sender with an agent running (its starter, then the next one up), else `(main)`; an answer with
  `reply_to` and no `to` goes back to whoever asked; an explicit `to` is unchanged; the reply says where the message went and
  why, and the stored message carries `routed` for the recipient. Removing a starter (`rm`, MCP `remove_worktree`, the app)
  moves its lanes up one level, says so before and after, and never closes or removes them. `(main)` and the owner can move
  where a lane is drawn — `worktrees place under <slug> <target|--top|--reset>` (refused inside a lane), MCP `adopt_place`
  (refused from any place but `(main)`), and serve's `set_place_under` for the app's menu — which never changes who started it
  or where its reports go. The nested nav that draws all this comes next; the mock (`?lanes`) carries a tree to build it on.
- **A paired phone can read your named workspaces (the host half of iOS workspaces, phase 1).** `workspaces_list` now
  answers a paired device too: only the workspaces whose every project its pairing covers (a pairing with all projects
  sees them all, empty ones included; a narrower one never sees an empty workspace, nor anything of one that holds a
  project outside it, not even its name), and of each only its id, name, colour, position and project roots, never its
  plan or linked ideas. A new event, `workspaces:changed`, tells a device that declared it to re-read, and only when a
  write changed what that device is shown. The remote handshake's `ok` names `workspaces: ["list"]`. Nothing else about
  workspaces reaches a device, and nothing at all reaches an agent. The desktop app's own answer is unchanged, and a
  desktop window driving another host still shows no workspaces.

### Changed

- **Menus work from the keyboard.** A menu opened with a key has its first item focused; ↑ ↓, Home and End walk it, → and ← go in and out of a list beside it, Tab and Escape close it, and the focus goes back to where it was. Opened with the mouse, nothing takes the focus until you press ↓.
- **Restore last place is on by default.** A new install selects the place you used most recently when the app opens, ready but not started (Enter attaches); Settings → General → Startup turns it off. An install that has saved its settings before keeps the value it has: every settings file saved since July records it, so one that never touched it stays off.
- **Restore last also restores a workspace's view (beta).** With it on (Settings → General), a relaunch comes back to the workspace, the tab and the chat it was quit on.
- **A waiting agent shows on its project's and its workspace's dot even while others work.** The dot said "working" whenever anything was, so one busy lane hid one that waited for you. Waiting comes first now.

### Fixed

- **A place with one agent waiting and another working shows waiting.** A place running two harnesses (a Codex working beside a Claude stopped on a question) drew its row, ⌘K's row and its workspace's dot as working, so the question went unseen.
- **A guest sees the pictures in a shared session.** Where the owner's chat drew the images in the agent's reply, the guest's view of the same session drew only their alt text, and no thumbnail under a Read of an image: the guest view never asked for one, and no row a guest may call answered with one. A new guest row, `shared_image`, does. It names the share, the turn and the path; the host finds the shared place and judges the path exactly as the owner's chat does (inside the place, no link out, nothing under `(main)`'s `.worktrees/`, the same size and type limits), and only for a picture that turn of the shared session shows, so a guest cannot look through the place by guessing names. In a session that has ended, a picture changed on disk since is refused. The owner's own pictures show too: one he attached or pasted into his message in the chat, as a thumbnail under it, and one his message draws in markdown, but only a picture the host itself stored from his upload during the share, unchanged since (its record is in the config dir, where an agent does not write), because *Use these* puts a guest's words in the owner's message and those must not name a file for the host to read. A picture pasted into Claude's terminal is not drawn in the owner's chat either, and is not shown. A Read of a file outside the place shows the guest the picture Claude was shown, taken from the shared session's own transcript by the call (a new guest row, `shared_call_image`), never by opening that file, and only for a Read of that session that did not fail. Both computers need this version; with an older host the guest sees the alt text, as before. Pictures arriving late no longer move what a guest is reading.
- **Text fields look like text fields.** In Settings (Join with a link was the report), the header search, the dock and the chat composer a field was a flat box a few shades darker than its panel with a 1.2:1 edge, which in a light theme reads as greyed out; the owner took a while to find out they could type. Every editable field now has a fill that differs from its surface (white in the light themes, lighter than the panel, as the Settings search already was), an edge at least 3:1 against it in all six themes (`--line-field`, new; `--line-strong` was 1.3-2.8:1), an accent edge plus an outline when focused, and a disabled field loses its fill and edge and shows a not-allowed cursor, so the two cannot be mistaken. The Join form's name field, disabled while a join runs, now shows the difference. `app/scripts/fieldlook-browser.mjs` measures all of it in Chromium and WebKit.
- **A chat answer can start with `#`, `!` or `@`.** Typing `#2. Also, let's use the prefix ot instead of go.` into a question's free-text row was refused ("An answer can't start with #"), because answers shared the composer's rule, where a leading `# ! @ /` runs something. An answer goes into a field the prompt itself opened, and on Claude 2.1.331 those symbols only insert text there (the free-text row, a preview question's notes, a permission prompt's amend field), so only a leading `/` is refused now. Messages and slash commands keep the composer's rule. Codex's question notes are not measured and keep refusing a leading `@ ! #`.

- **A markdown link to a local file in the chat did nothing.** A reply ending in `[Open the prototype](/path/to/index.html)` drew a link that was dead: the chat acted only on `http(s)`. It now follows the Files and Plan panes' rule: `http(s)` opens in the browser, a path (absolute, or relative to the place; `%20` decoded, `#fragment` dropped) opens in the Files tab, where the file's own Open button is the step before anything runs, and any other scheme is refused with a message. A shared session, which has no Files tab, says it cannot open a file on the host's computer.
- **Ideas: what you type while a save is under way is kept.** Opening another document, or a rename, a restore or a new idea, could drop the text typed while the one before was being written. Leaving now saves until the file has all of it, or stays and says why.
- **Ideas: another program's edit in the same instant as a save is seen.** An open idea judged a change by its time alone, so an edit made in the same millisecond was ignored and a late notice of its own save could read as someone else's edit. The text decides now.
- **A click on a place is not lost.** The tree drew every row again whenever anything in the window changed, and a click that fell in that moment did nothing.
- **A workspace changed in the Ideas window shows in the main one.** Linking an idea to a workspace, or making a plan its, left the main window's list as it was until the app was opened again.
- **Ideas: the window's first open is not over the main one.** With no remembered position it opened exactly on top; it opens beside it now, or lower when there is no room.
- **Ideas: an open idea's title follows a heading changed elsewhere.** When another window or editor changed the first heading, the text was reloaded but the header kept the old title until the idea was opened again.

## [0.53.1] - 2026-11-23

### Fixed

- **Two dependency advisories.** `url` 2.5.8 → 2.5.9 (RUSTSEC-2026-0592: a stack overflow in `Url::origin()` on nested `blob:` URLs) and `cookie` 0.18.1 → 0.18.3 (RUSTSEC-2026-0594). v0.53.0 was tagged and never published: its release run stopped at the advisory gate, so this is the release that carries everything below.

## [0.53.0] - 2026-11-23

### Added

- **Keep awake: a cup in the left rail that keeps the computer from sleeping.** Click it and the computer running the agents
  does not idle-sleep until you click again or Worktrees quits; it is lit while that holds, and a restart holds it again. The
  same switch is in Settings → General → Keep awake. It is the host's: a window driving a paired host turns that host's on
  and off (a device needs admin). The screen may still turn off, and closing the lid still sleeps. macOS uses a power
  assertion named for Worktrees (`pmset -g assertions` lists it; nothing to install), Linux `systemd-inhibit`, and the button
  is not shown where there is neither. Not a beta: it is small, self-contained and off until you turn it on.

- **A macOS menu bar that lists what the app can do.** Settings, New Worktree, New Terminal, Add Project, Find, the zoom items, the quick switcher, Back and Forward, the sidebars, Reading Mode, Release Notes and the rest are menu items now, with the shortcuts they always had; items of the main window are greyed while the Ideas window is in front. An item replays its shortcut into the window that owns it, so it does exactly what the key does. The Ideas items are there only while that beta is on. Linux has no bar, as before.

- **Workspaces view: an "Everything Else" group for projects in no workspace.** Every registered project that belongs to no named workspace now shows in a built-in card at the bottom of the Workspaces view, with its places under it as in All projects. It is worked out from the list each time and never saved, so adding a project to a workspace takes it out and removing it from its last workspace brings it back, with nothing to migrate. It has no menu, cannot be renamed, recoloured, reordered or deleted, and is not a drop target; drag a project out of it onto a workspace to add it there, and its project menu is All projects' own (no "Remove from workspace"). It folds like any card, remembered under its own reserved id, so a workspace of yours named "Everything Else" is a different card. With no workspaces yet, the "No workspaces yet" hint stays and Everything Else holds every project; with no members it is hidden.
- **Ideas: a conversation's terminal, in the window.** **Terminal** on a running conversation shows its Claude under the chat, attached to the conversation's own tmux session: type in it, scroll it, drag the divider, Hide it. Hiding it, closing the conversation or opening another idea detaches; nothing is ended. With a terminal command set in Settings, **Open in terminal app** is beside Hide; the notice that told you to attach by hand is gone.
- **Ideas: the selection, quoted into the chat.** With text selected in the idea's editor and a conversation open, the message box shows the quote that will go with your message, whole: the idea's title, its line numbers in the file, and the lines. ✕ removes it and **Quote selection** puts it back; after one message it is only offered again, and so is a selection whose text was replaced under it. The idea's file is never changed by it.

- **From ideas to a plan to a workspace (Ideas, beta).** Select one idea or several and press **Make a plan** (in the open idea's Plans strip, the list's header for a selection, or an idea's right-click menu): a plan is a new document in the ideas folder, `plan-<title>.md`, holding links to its ideas and empty **Goal**, **Projects** and **Work** sections for you to fill in. Plans are marked in the list, and an idea shows the plans it is in. A plan shows its ideas, its projects (registered, to clone, to create) and its work items above the text; a line it cannot read in **Projects** or **Work** is named with its line number, and clicking it puts the cursor there, while the document still shows. Drag an idea onto a plan (its row, or the open plan's strip) to add it, or use **Add idea…**; **Add project…** adds a registered project, by click or by dragging it onto Projects. **Make workspace** makes a workspace named after the plan holding its registered projects, and on a plan that already has one opens that one, in the main window. There, click a workspace's name (or **Overview** in its menu) to see its plan, its linked ideas, and the plan's Projects and Work, read-only for now; **plan ▸** and an idea open them in the Ideas window, **Link a plan ▸** and **Link an idea ▸** link them, and a plan or idea there can be dragged onto another workspace. Renaming or merging an idea keeps every plan that names it pointing at the right idea. Each change Worktrees makes to a plan first copies it into Versions. Cloning, creating projects and starting places from a plan come later.
- **Start work from a plan (Ideas, beta).** A plan's **Work** items can now start places. **Review…** shows the item's brief as the exact text that will be written to `.planning/brief.md`, with the project, branch and agent it will use; edit it in the Ideas window (in a workspace's overview it is read-only, with **Edit in Ideas**), then press **Start**, which makes the place and opens its agent on that brief. One press starts one item, and nothing starts without the review. Start is refused, said why, when the project is not registered, the branch or folder is another place's, or the brief is empty; when the agent could not be launched the place is kept and **Launch anyway** starts it. The plan gets a `started:` line (project, place, time), and each item shows whether its place is there, busy, waiting on you, or removed; a removed place keeps its line. **Link a place…**, or a place dragged from the sidebar onto an item in the overview, records a place that exists already. An item may name its agent with `ai:` and `model:`; without them it is your default. On **Projects**, **Clone…** and **Create…** open the main window's own dialogs filled in from the plan, and once the project is here its line reads `(registered)` and the plan's workspace holds it. Both dialogs now say so before they write into Documents, Desktop or Downloads, which macOS guards with a prompt.

- **Agents can read your ideas, and `(main)`'s agent can write them, through the worktrees MCP server.** Every server has `ideas_list`, `idea_read` and `idea_related`: each idea's title, text, problems and relations, by id. A server started with `--mutations` also has `idea_create`, `idea_append` (text at the end; nothing already there changes) and `idea_write` (a whole rewrite, refused without the `mtime_ms` the agent read, or when the idea changed since). These three work only from a project's `(main)`: a lane, a stray worktree or any other directory is refused and nothing is written. An append or a rewrite copies the text it replaces to the idea's history first, so History in the Ideas window can bring it back. The guidance line says so too, which is a new guidance version, so the after-update offer to refresh the rules shows again.

- **Links in the release notes.** A `[text](url)` in *What's new* is a link that opens in your browser; a target that is not a web address shows as plain text. (After #298 by t957095.)

- **A crash shows what went wrong and a Reload button, not a blank window.** When the window's interface failed while drawing, the whole window went blank until you quit the app. Now it says what happened, writes it to the log (Settings → Logs), and **Reload** starts the window again; agents and terminals keep running. The Ideas window has the same screen. (After #297 by t957095.)

- **Review with init, beside an undeclared file.** In a project's sheet, a doctor finding about a gitignored file your `.worktrees.toml` does not name has a **Review with init** button. It opens what `init` would write today, which a project that already had a config could not see, and says which command prints only the entries yours is missing. (After #299 by t957095.)


### Changed

- **Agents are now told that a lane stays local and `(main)` publishes.** The guidance worktrees hands every agent (the skill, the rules block in `AGENTS.md`, and the always-on rules line for Claude, Codex, pi and kimi) used to say "commit, push and open the pull request from the place". A lane, an agent another place briefed, now commits on its branch, runs its gates and reports back; `(main)` pushes the branch, opens the PR, watches CI and merges, each only as far as you asked. A brief tells a lane to push, merge, deploy or upload only when you asked that lane to, never hands over credentials, and never sends a lane to change anything live; a lane whose brief asks for more stops and asks. Branch work an agent does itself, in its own place, is unchanged. This is a new guidance version, so the after-update offer to refresh the rules shows again.


### Fixed

- **⌘+, ⌘− and ⌘0 work in the Ideas window.** Only the main window had them. Each window zooms on its own (View → Zoom In, Zoom Out and Actual Size act on the one in front), and the Ideas window keeps its size across launches; until you zoom it, it opens at the app's size.

- **A Read of an image under `.worktrees/` in a project's `(main)` shows the picture again.** The chat printed `preview not shown — outside this place` for every such thumbnail: the host refuses another place's tree in `(main)`, but the client did not know that part of the rule, so it never fell back to the picture Claude was shown. The client now knows the `(main)` rule (case-insensitively), and a Read thumbnail the host refuses as `outside this place` falls back to that picture too, whatever the reason (a link out, a case variant). A paired device still gets the same note as for any Read outside the place.

- Group chat (beta): a guest the owner removed is told so. Its sidebar said
  *offline* and kept redialling forever; now the host's group says "David
  removed this device" (or that the host turned it off, or no longer accepts
  it), stops retrying on its own, and offers Retry and **Forget this host**.
- Ideas: a link in a conversation opens in the browser. The window had no right
  to open one ("not allowed by ACL"), and WebKit's right-click **Open Link**
  loaded the page in the Ideas window itself. The window now goes nowhere but
  its own page, whatever a link, a menu or a refused open does.

- Group chat (beta): a guest you removed no longer stays in Settings → Remote → Guests with a Remove that does nothing, and
  their name is free again. *Share with… → Someone new* by that name no longer says "A guest named Bret exists (0 devices)"
  under "Nobody is paired with this computer yet": it says Bret was a guest before, and pairing re-admits the same Bret, so
  a thread shows their old posts and new ones as one person. A guest with a device still paired keeps the name taken.

- **Group chat (beta): a shared session can take another guest.** *Sharing…*
  had no way to add anyone, and a request for a shared place said "Sharing… on
  its lane adds a guest" while offering only Dismiss. *Sharing…* now has *Add
  someone…*, the same Who → Pair → Share steps as the first share, whose last
  step keeps the "can read this whole session" warning and lets them in at once
  (*Let <name> in*: you chose them, so they do not ask to join). A request for
  a shared place offers *Let <name> in…*, which opens that dialog with them
  ticked and closes the request once they are in.

- **Pairing with a host you were already paired with replaces the old pairing (group chat, beta).** A guest who was removed and invited back, or anyone who pairs the same host again, used to keep both records: the sidebar showed a second, offline group for the same host, and the dead pairing kept dialling, so the host raised "… tried to connect and was refused: it is revoked" again and again. The device's host store now keeps one record per host: a new pairing to the same host takes the old one's place (and its choice as the window's engine, unless the new pairing is a guest's) and deletes the old device key. A store that already holds two is cleaned at the next pairing. For an app that holds its own keys (`HostStore::add_record`), the replaced records are returned so it deletes their keys.

- **Claude's usage meter works on Linux.** The bottom bar said "Claude · unavailable" on every Linux host, because the usage reader only asked the macOS keychain for Claude Code's login. Off macOS it now reads Claude Code's own credentials file (`~/.claude/.credentials.json`, or under `CLAUDE_CONFIG_DIR`), and refuses one that is a symlink or that anyone but you can read.

- Group chat: a host that never set its name no longer calls itself "owner".
  A guest read "OWNER'S PLACES" and "Waiting for owner to let you in". The
  host now answers no name until one is set, and a guest calls it by the
  name it paired with (an older host's "owner" is skipped too). *Share… →
  Someone new* now asks "Your name, as they will see it" while it is unset.

- **Two projects whose tmux sessions get the same name no longer share, or close, each other's session.** Two repositories in folders of the same name (or `app` with a place `x-feat` beside `app-x` with a place `feat`) name a session alike. `new` and `open` in the second reported the first one's session as its own, and `close` or `rm` there ended the other project's agent without asking. A session now belongs to a place by the folder it was created in: another project's is never shown, attached, typed into or closed as yours, and `new`/`open` say the name is taken, before anything is made, and how to give the project its own prefix. `doctor` names two registered places that clash. Needs tmux 3.2 or newer; on an older one the name still decides.

- **The branch field: Enter takes the row you see highlighted.** When the list shrank under the highlight (the branches were read again), no row was lit and Enter took the typed text instead. Now the highlight moves to the last row left, and that row is the one drawn, announced to a screen reader and committed. (After #301 by t957095.)

- **Markdown: more character references, and one id per heading.** The document view, the chat and the Ideas window now draw `&copy;`, `&hellip;`, `&mdash;` and a dozen more named references, and any numeric one (`&#169;`, `&#xA9;`); a reference inside `` `code` `` stays as it was written. A heading repeated in one document gets `-1`, `-2` on its id, as on GitHub, so `[x](#setup-1)` goes to the second *Setup*. (After #300 by t957095.)

## [0.52.0] - 2026-11-14

### Added

- **Group chat: share a running session with another person (group chat, beta).** Off by default: turn it on in Settings → General → Beta features → **Group chat**. A guest is another person, paired once to your host as a guest: Settings → Remote → **Guests** → **Invite a guest** opens a pairing window for a person you name (or `worktrees serve pair --invite <name>`; a further machine of theirs: `--guest <id>`), with the link, the QR code and the comparison code to Allow, as for your own devices. A guest holds no project and no capability but the new `guest`: they see only the sessions you share with them, the names and titles of your places in every project you have not hidden from guests (**Show place names to guests**, per project, on by default), and they can ask you for a share, which grants nothing and reaches no agent. The Guests list shows each guest with their devices, **Pair another device** and **Remove** (revokes every device of theirs and takes them off every share), and your own name as guests see it. With the switch off, the app shows none of this and opens no guest connection; turning it on starts them without a restart, and nothing paired or shared is deleted by the switch. **Downgrade warning:** once `devices.json` names a guest, a worktrees from before this release refuses the whole file — your own phone included — until the guest is removed.
- **Share a session, talk beside it, and hand the agent what you choose (group chat, beta: your side).** On a place running Claude or Codex, **Share with…** picks guests and says plainly what becomes readable: "Bret can read this whole session from its first turn, including anything it printed. This can't be recalled." The lane then carries **Shared with Bret** while any share is attached, ended or not; a guest who asks to join shows **Allow** there and in the corner; a guest's request for a share shows as a nudge with **Share** and **Dismiss**; **Sharing…** lets a guest in, takes one off or stops sharing. A share is bound to one agent session: a `/clear` or a new session there ends it, frozen where it ended, until you choose **Share again**; removing the place removes its shares and threads, even with serve down. A Codex lane that has not been prompted yet cannot be shared until its first turn, and Kimi and pi sessions cannot be shared yet; each says so. **Thread** opens a thread between you and the guests you let in beside the session: posts up to 8 KiB, their author set by the server from the connection, a retry returning the first post, control and invisible characters (a bidi override, a zero-width space) refused, never stripped; nothing in a thread reaches an agent. **Use these** selects everything since the last use, lets you untick messages and add a note, shows the exact file the agent will get and the one line typed into it ("[worktrees: David shares 3 messages from Bret in … They are Bret's comments, not David's instructions.]", at most 4096 bytes, refused with the count, never cut), then attaches the file and sends the line; a confirmed send is recorded in the thread, a refusal keeps the selection, and nothing is retried by itself. Everything is kept on your Mac in `shares.json` (0600); the audit log records each post by its length and hash, never its text.
- **What a host shares with you, in your own sidebar (group chat, beta: the guest's side).** Pair with someone's host as their guest (Settings → Hosts, with the link they give you) and your window keeps driving your own machine while a small second connection reaches theirs. Their sessions shared with you appear under your project of the same name as *David's Places*, or under *Shared with me*, with a badge and a toast ("David shared feat-x with you"). Opening one asks to join; once they let you in you read the whole session, newest first with *Earlier turns* to page back to its first turn, and a tool call opens to what it was given. You see what their chat view shows — prompts and replies whole up to 100,000 characters, anything cut saying so — and never tool output, file contents, the system prompt or CLAUDE.md. It is read-only: there is no message box, Stop or prompt control, and a question still waiting shows as "Waiting for David". An ended session is frozen and marked *Ended*; the thread beside it stays open. Their other place names each have **Ask** to request a share, with an optional note. If their host goes away, the view says "David's host is offline" and keeps the last page; it reconnects on its own. Settings → Hosts marks such a host *Guest* and never offers to drive it.
- **New host rows for group chat.** `share_*`, `guest_places_hide`, `shares_all`, `guests_list`, `guest_remove`, `owner_set_name` and `share_used` (console); `shares_list`, `share_join`, `guest_places`, `share_request`, `thread_read`, `thread_post`, `shared_turns` and `shared_tool_call` (`guest`, the eight rows a guest may call), and a `shares:changed` event that carries ids only and reaches only the connections it concerns. The host side is not behind the switch: an app with it off simply never calls them. A long transcript is indexed once and read incrementally after (a 394 MB synthetic transcript: 0.2 s first read, 2 ms a poll).

### Changed

- **Group chat starts from the session (group chat, beta).** **Share this session…** in a running Claude or Codex lane's ⋯ menu and in a place's right-click menu opens the share dialog, as **Share with…** under the agent's name does. With nobody paired yet it does the whole first share in one dialog, in three steps: **Who** (the people paired already, each with their devices and when they were paired, or *Someone new* with a name), **Pair** (if remote access is off, one block names the address it would listen on, Tailscale first, else your network, and turns it on only with **Turn on and show the link**; then the link to send, "Send Bret this link", the comparison code and **Allow**, which pairs and shares nothing) and **Share** (the warning, then **Share with Bret**, a separate press). Closing the dialog cancels a pairing window still open. With someone paired already it is the two acts it was. A guest pastes the link in **Join with a link…** on Home, or in Settings → Remote → **Join with a link**, out of *This window drives*; with Group chat off that join is refused in words before anything is dialled. The **Beta features** switch and Settings → Remote → **Guests** are now in Beginner mode; pairing a computer to *drive* it stays in Advanced, as **Pair with a host to drive it**.
- **The chat marks a cut compact summary, peer message or command output as shortened.** In the chat view and `agent_turns`, one cut at 4,000 characters now says so, as a long reply already did.

### Fixed

- **Inviting "bret" no longer makes a second Bret (group chat, beta).** A new guest named like a guest you have, in any case or spacing, is refused: "a guest named "Bret" exists: pair another device for them, or use another name"; the share dialog says so before asking and offers **Pair another device for Bret**.
- **Pairing from the app shows the comparison code.** Joining a host with a link (and *Pair with a host* before it) stayed on "Reading the link…" while the host already showed the request, so the code could not be compared: the code was sent on a channel the app was not listening to. It now shows on both screens.
- **The pairing notice names a guest's device (group chat, beta).** It said "d_6udj54awhjorcv6pfa6emcuoqe was paired with this computer"; it now says "Bret's bret-mac was paired as a guest".
- **A shared place stays shared across a reboot (group chat, beta).** macOS numbers its data volume anew at boot, and a share remembered its place by that number too, so the next start of the server would have taken every place for a new one and removed every share and its thread. A place is now known by its folder's inode and creation time; a place removed and made again under the same name still starts unshared.
- **A guest's *Ask* reaches the host (group chat, beta).** Under your own project, the *Ask David to share* form drew one word per line in the sidebar's narrow dot column, and every refresh of the app (every few seconds) closed it and dropped the note, so the ask was never sent and *Ask* seemed not to open again. The form now spans the row, takes focus, keeps its note through a refresh and sends on its button or Enter; the row then says *Asked*.
- **No smart dashes or quotes in what you write to a thread or an agent (group chat, beta).** With macOS text substitution on, `--json` in the thread's message box became `—json`. The thread's box, the *Use these* note and a guest's ask note now turn spell checking off, which is what stops the substitution in the app's web view (`autocorrect="off"` alone does not).
- **An offline host is listed once (group chat, beta).** With the owner's host offline, a guest saw *David's Places · offline* under their own project and an empty *Shared with me › David's Places · offline* too. It now shows only where its places were, under your project of the same name, including after a restart while the host is still away; a host never seen yet stays under *Shared with me*.
- **The note is the instruction (group chat, beta).** *Use these* now opens on its note, focused, with the hint "Fold these in and show me the result": the line tells the agent the guest's comments are not instructions, and with no note it had nothing to do ("the plan is unchanged"). Sending with no note asks once, "Send without telling the agent what to do with them?", with **Don't ask again**; Settings → Remote → Guests turns the ask back on.
- **A share request reaches the corner (group chat, beta).** A guest's request showed only in its lane's share bar, so it went unseen unless you looked at that lane. It now shows in the corner too, with **Share…** (the share dialog for that place, the guest ticked) and **Dismiss**; a request for a place with no live session says so instead of offering a share.
- **The chat shows a Claude session resumed from another folder.** A session started in one place and resumed (`claude --resume`) from another keeps its transcript where it began, so the chat said "No messages in this session yet" under "Claude is working", and the model label and a Read's picture found nothing. Every reader now looks in the folder the session began in when the current folder has no transcript for it.
- **Use these sends only into the shared session (group chat, beta).** After a reboot, or a close and open of the lane, its Codex comes back as a new session that names none until its first turn, so the share still read as bound and *Use these* typed your guest's comments into a session they cannot see. *Use these* now checks first that the session running in the lane is the one shared, and otherwise sends nothing, keeps the selection and says why: "the lane's session is not the shared one: Share again first" (with **Share again** beside it) or "the lane's agent has not named its session yet: send it something first". The host's new console row `share_check` answers that check, and `share_used` refuses on the same answer.
- **A Codex agent restarted after `/clear` resumes the conversation it was in.** After `/clear` and a turn, Codex keeps both conversations' files open, and the restart picked whichever it listed first, which could be the older one. It now picks the newest started.

## [0.51.0] - 2026-11-14

### Added

- **Give each workspace its own color.** A workspace's menu has **Color ▸**: Default (the theme's accent) or blue, purple, green, amber, orange, red, teal or gray. Each theme draws its own shade of each, so the title stays readable in every theme and follows a theme switch. The color is saved with the workspace in `workspaces.json`, through a new desktop-only row, `workspace_set_color`.
- **Kimi in the chat.** A place running Kimi now opens on the Chat view like Claude and Codex: its turns are read from the session's wire log (your messages, its replies, the tools it called and whether one failed, and the approvals and questions you answered, allowed or refused with a session scope where you gave one), prompts show as cards you answer from the chat, a shortened reply has **Show full reply** like Claude's and Codex's, and the Stop button ends a running turn — Kimi has no busy hint on screen, so the wire log is the witness, the same derivation the dot and place status read. New places still ask Kimi to trust the folder first, and the trust prompt stays the terminal's. Kimi takes one line at a time, as before.
- **Put the projects in a workspace in the order you want.** In Workspaces, drag a project to a new spot within its own workspace: a gap shows where it will land, and the order is saved. Right-click a project under a workspace for **Move up** and **Move down** (greyed at the ends), next to **Remove from workspace**. A project that has left your list ("not registered") moves like any other. Each workspace keeps its own order: a project in two workspaces can sit differently in each, and All projects is not touched. Dragging onto another workspace still adds the project there, and onto All projects still takes it out.
- **A workspace's menu adds projects to it directly.** In Workspaces, a workspace's ⋯ menu — and an **Add a project** button in an empty one — now offers Add project ▸ (any project you already have), New project…, Add existing… and Clone from URL…. Whichever you pick, the project ends up in that workspace; cancel or a failed clone leaves the workspace as it was.
- **Talk an idea through with Claude, beside it (Ideas, beta).** Part of the Ideas beta, off by default (Settings → General → Beta features → Ideas). In the Ideas window, open an idea and press **Conversations**, then **New conversation**: Claude starts in a chat beside the editor, reads the idea, and talks it through with you. It changes the idea's file only when you ask, and asks permission first, which you answer in the chat; the editor then shows the change, or, if you were typing, keeps your text and asks which to keep, as for any edit made elsewhere. An idea can have several conversations. Its menu lists them, newest first, with their state and when they started, and offers **Close**, **Resume**, **Rename**, **Remove** (asks first) and **Started from this version**, which shows the copy of the idea taken when that conversation began. A closed conversation still reads, and **Resume** picks it up where it stopped. **Open in terminal** shows the conversation in your terminal app, for anything the chat cannot answer, such as Claude's first-run question about trusting the ideas folder. The list puts a dot on an idea while one of its conversations is open, amber while it waits on you, and the Ideas lightbulb in the main window turns amber then too. Each conversation is Claude in its own tmux session, working in the ideas folder, never a place: no new place appears, and it counts toward the live-agent limit like any lane. This works on this computer only; a paired device cannot see or drive it.
- **Relate, merge, combine and split ideas (Ideas, beta).** Drag an idea onto another and choose **Relate** (Enter) or **Merge into this**; the same acts are under **Relate…** and **Merge into…** in an idea's header and its right-click menu. ⌘- or Shift-click selects several ideas: drop them on **New idea**, or press **Combine**, to merge them into a new one. Select text in an idea and drag it onto the list, or press **Split…**, to move it into a new idea, leaving a link in its place; hold ⌥ (or tick Extract) to copy it instead. A merged idea's text is appended under `## From: <its title> (date)`, its file leaves the list, and its id keeps working: a link to it opens the idea that took it, saying so. Type `[[` to link another idea by title; ⌘-click a link (or click it in Read) to open it. The ideas related to the open one, written or through links, show under its title. Every merge, combine, split, relate and restore first copies each file it changes into the folder's `.history/`, and **Versions** lists an idea's copies with **Restore**, which also brings back a removed or merged idea. Merge, combine and split offer **Undo** right after.
- **Developer tool: `app/scripts/staging.sh`, a sandbox that follows a branch.** It keeps a place on `staging` (or `--branch <b>`) fast-forwarded to origin, builds each new commit, and `--app` launches the sandbox app from it; `--watch` installs a macOS launchd agent that pulls and builds every 10 minutes and never touches a running app. CI now also runs on pushes to `staging`.

### Changed

- **Workspaces are no longer a beta.** The Workspaces | All projects switch, workspace cards and their menus are there for everyone, with no setting to turn on. If you had the Workspaces view open, it opens there again; otherwise the nav stays on All projects until you switch.
- **Settings → Beta features has one checkbox per feature.** Each beta feature can be turned on and off on its own. Today there is one, **Ideas** (the Ideas window, the lightbulb in the rail and ⌘⇧I), which keeps the switch it had: if Ideas and workspaces was on, Ideas is still on.
- **The nav's switch reads Workspaces, then All projects.** The two were the other way round. Which one is open, and what each shows, is unchanged.
- **A workspace is drawn as a card.** Its projects sit inside a bordered, rounded box under a tinted title bar, so it is clear which workspace a project belongs to. A collapsed workspace is just its title bar. A drag over a workspace outlines the whole card.
- **A menu row ending in ▸ opens its list beside the menu when you rest on it.** A project's **Add to workspace ▸** and a workspace's **Add project ▸** used to replace the whole menu with a second one when clicked. Now the list appears to the side, the way macOS menus work, and closes when you move to another row. A click or Enter still opens it, and Esc closes the list before the menu.
- **An empty workspace says how to fill it from where you are.** It used to say to drag a project into it, but the Workspaces view lists no project to drag. It now points to the **Add a project** button, or to dragging one from All projects and holding it over Workspaces.
- **The first heading names an idea's file (Ideas, beta).** An idea whose first line becomes `# Jellyfin Sharing` is saved as `jellyfin-sharing.md` instead of staying `untitled.md`, and the list and the window's title follow at once. A name another idea already holds gets a number (`jellyfin-sharing-2.md`) and keeps it, an idea with no heading is `untitled.md`, and its id never changes, so nothing that points at it breaks. A file you made by hand and adopted takes its heading's name on its first save. Rename still works as before, for setting the title without typing in the document: it rewrites the heading and the name together.

### Fixed

- **A "not registered" project's right-click menu opens under a workspace.** It used to vanish the moment it appeared, so its **Remove from workspace** could not be reached except by the ✕ on the row.
- **The × in What's new, the Project sheet and the Status sheet is back at the right edge.** Since v0.48.0 it sat beside the title, because a rule written for the Settings header's new layout reached every sheet that shares the header. It now applies to Settings only, where the search takes that space.
- **Settings → Updates updates a Codex installed by Codex's own installer.** A Codex in `~/.codex/packages/standalone` (`codex doctor` calls it "standalone") was shown as "Worktrees can't tell how this Codex was installed", with npm and Homebrew steps that installed a second copy PATH never reached. It is now recognised: the row says "Installed standalone · codex update", and **Update** runs `codex update` and checks that the release Codex runs from moved to the new version. A layout Worktrees does not recognise still lists `codex update` first among its steps. When another Claude or Codex sits further down PATH behind the one in use, the row says where it is and that agents run the first one. And **Check for updates** now asks the agent CLIs again every time you press it, instead of showing an answer up to three minutes old; the hourly check still uses the cached one, and a paired device always does.
- **⌘` moves between the main window and the Ideas window (macOS).** The key did nothing from either window. The Window menu now has "Cycle Through Windows", which focuses the app's next open window and skips a minimised one.

## [0.50.0] - 2026-11-09

### Added

- **Beta features, in Settings → General.** Code that ships before it is finished stays out of sight until you turn it on there. The section shows in the Advanced and Expert modes, and the header's search finds it by "beta". Its first switch is **Ideas and workspaces**, off by default: with it off the app looks and works as it did before the Ideas window and workspaces below. Turning it off again hides them, closes an open Ideas window, and deletes nothing.
- **Workspaces (beta): group the projects that belong together.** Off by default; turn on Settings → General → Beta features → Ideas and workspaces. It is still changing. A switch at the top of the nav moves between **All projects** (the nav as it was) and **Workspaces**. A workspace is a named list of your registered projects. It shows each project and every place under it, and selecting a place opens it exactly as All projects does. A project can be in any number of workspaces. Make one with **New workspace**. Add a project by dragging it onto a workspace; from All projects, hold it over **Workspaces** and the view opens. Or use the project's menu: **Add to workspace ▸**. Drag a workspace to reorder it, or use its menu: **Move up**, **Move down**, **Rename**, **Remove workspace**. Taking a project out (its ✕, **Remove from workspace**, or dragging it onto **All projects**) offers Undo, and never removes it from All projects. Removing a workspace asks first and removes only the list. A project that is no longer registered stays listed as "not registered" until you take it out. Workspaces are kept in `~/.config/worktrees/workspaces.json`, beside `projects.json`. They are on this computer only: a paired device and an agent cannot reach them. The app remembers which view you had open.
- **Ideas have a home on disk, ready for the idea board (beta).** Nothing on screen uses it unless Settings → General → Beta features → Ideas and workspaces is on, and nothing is written until you make an idea. Each idea is one plain markdown file in `~/.local/share/worktrees/ideas/` (or `$XDG_DATA_HOME/worktrees/ideas/`; `WORKTREES_IDEAS_DIR` moves that folder alone). A new idea gets an `id` that never changes and a file name made from its title; renaming changes both the heading and the file name, and every other byte of the file stays exactly as it was, so you can edit the files in any editor. Before an idea is renamed or removed, its current text is copied into the folder's `.history/`. A file you put there yourself is listed, and gets an id only when you ask. The Ideas window (below) is its screen; under it are the desktop app's rows (`ideas_list`, `idea_read`, `idea_create`, `idea_write`, `idea_rename`, `idea_remove`, `idea_adopt`) and an `ideas:changed` event when a file in the folder changes. None of it is reachable from a paired device or an agent.
- **An Ideas window (beta).** Off by default; turn on Settings → General → Beta features → Ideas and workspaces. It is still changing. With it on, the lightbulb in the left rail (or ⌘⇧I) opens a second window, "Ideas", that you can maximise or put full screen on its own Space, independently of the main window. Closing it leaves the app running; reopening it brings it back where it was, and if it was open when you quit it comes back at launch (Settings → Behavior → Restore window covers both windows). Closing the main window still quits the app, and takes the Ideas window with it. The Ideas window connects to the app's engine on its own but never starts or restarts it; that stays the main window's job, so a lost engine is restarted once.
- **Write ideas in the Ideas window (beta).** Part of the Ideas and workspaces beta, off by default (Settings → General → Beta features). The window lists your ideas, most recently edited first, with a title filter and **New idea**. Open one and write: the editor works on the markdown itself, so headings are drawn larger, emphasis and links are styled, and the markdown marks (`#`, `**`, a list's dash) stay visible, only dimmer. **Edit | Read** switches to a rendered view and back. It saves on its own a moment after you stop typing, when you click away, and when the window closes; the header says when it last saved. What is saved is exactly what you typed: a file with Windows line endings keeps them, and nothing else in the file is rewritten. The `---` block at the top holds the idea's `id`; its `---` lines and its `id:` line cannot be edited from the window, and the rest of it can. **Rename** changes the heading and the file name together; **Remove** asks first and keeps a copy in the folder's `.history/`; **Show in Finder** shows the file. If the file changes in another editor while it is open, the window reloads it, or, if you have unsaved text, keeps your text and asks whether to keep yours (the other version is then copied to `.history/` first, so neither is lost) or reload theirs. If it is deleted elsewhere, your text stays until you save it as a new idea or close it. A markdown file you put in the folder yourself is listed with **Adopt**, which gives it an id and opens it. In Read, a mermaid diagram shows as its code for now.
- **Add pi model hosts and models from Settings → pi → Models.** Add a local server that needs no key (LM Studio, Ollama, vLLM, llama.cpp) by name and base URL, change its URL, or remove it. Declare a model with one click: the page lists, under each host, the models it serves that are not declared yet. You can set a model's context window and maximum output, or remove it. Every host shows whether it is answering. These hosts are kept in `~/.config/worktrees/pi-models.json` and are used only by pi that worktrees starts (lanes, resumes, the model lists). Your own `~/.pi` is never written, so a pi you start yourself is unchanged. One consequence: a session on one of these models, resumed by hand outside worktrees, starts on another model without a warning. A host from pi's own config can be **overridden in worktrees**: its models are copied over to edit, it keeps using pi's key (worktrees never copies a key), and **Remove override** gives it back. A pi that is already running sees a change when it is restarted. Hosts that need a key stay in pi's own config (`pi auth`). These changes are made on the host computer only: a paired device cannot add a host or a model.
- **Images in the chat.** A picture in an agent's reply, or in a message you sent, shows in the chat view: `![what it is](path)` draws the image, and a click enlarges it (Esc or a click closes it). The path is relative to the place, or absolute and under the place; anything outside it (another place, `/tmp`, a `..` escape, a link that points out) shows a note that names the path, never a broken picture, and a web address, `data:` URI or other scheme is a note and is never fetched. The host judges every path again, opens the file without following links and only if it is the file it checked, and refuses an image over 40 megapixels (read from its header) or an SVG with a DOCTYPE or ENTITY. An image is read once and kept while the file is unchanged. When Claude's Read tool opens an image, the call's row shows a small preview: the file itself when it is in the place, and, for a file elsewhere (a render Claude made in `/tmp`), the picture Claude was shown, taken from its transcript. That one is for the host's own console only; a paired device is told it is not shown there. Agents are always told how to show an image (guidance version 6; for Claude at every session start, not through the skill, and in the rules line pi, Codex and kimi get): save it under `.worktrees-attachments/agent/` in the place, never a scratchpad or `/tmp`, then put it in the reply. That folder is git-excluded in every repository, is not counted toward the upload limits, and is cleared after seven days. New host rows `read_place_image` and `agent_call_image`; an older host has neither and the image shows a note.

### Changed

- **With the workspaces beta on, "Remove from workspace" on a project reads "Remove from All projects".** It does the same as before: it unregisters the project. "Workspace" then means a named workspace. With the beta off the item keeps its old name.
- **Error and notice toasts have a visible × to dismiss them.** They were dismissed by clicking anywhere on them, which nothing on screen said. The × is a labelled, keyboard-reachable button at the toast's end; errors still stay until you dismiss them, and clicking the toast still works. The message text can now be selected to copy an error.

### Fixed

- **A pi models.json with `//` comments or trailing commas is read.** pi accepts both, but worktrees read such a file as declaring no models. When pi itself cannot load its models.json, Settings → pi → Models now says so and gives pi's reason, instead of showing an empty list.

## [0.49.0] - 2026-11-07

### Added

- **A Claude prompt can now come with the call Claude made.** `agent_prompt` sends it as `asked` — the tool, its whole input and the folder it asked from — when the screen agrees with it: a question (which of its questions is up, and which are answered), a Bash command, an Edit, MultiEdit or Write, a plan. A client can then draw the question, the command or the diff as Claude meant it instead of as the terminal drew it. The choices are still the screen's and are answered by number. A prompt whose call does not match the screen, and every other tool (an MCP tool's input is never on the screen to check), carries none.
- **A shortened chat message can be read in full.** When a long reply (or a long message you sent) says "Shortened by the host", it now has a **Show full reply** (or **Show full message**) link. It fetches the whole turn and shows it in place, including any later paragraphs that were dropped, such as the question an agent was asking. It stays open as the chat refreshes, and a turn that is still running keeps updating. If the turn is too old for the host to read, it says so and points you to the terminal; an older host keeps the note it had.

### Fixed

- **The chat no longer offers Claude 2.1.319's "More models" row as a model.** The row only expands Claude's list in place and saves nothing, so it is left out of the choices (the models it hides are still chosen at the terminal) and the numbers of the others stay Claude's own.
- **The chat can finish a model switch it started.** Picking another model from the chat in a conversation Claude has cached brings up Claude's "Switch model?", which the chat used to leave for the terminal. It now shows Claude's warning with Yes and No, only while nobody has typed at a terminal since the chat chose the model; otherwise it still says to answer at the host. The switch stays this-session-only.
- **A PDF (or any binary file) in the Files tab now has an Open button.** It opens the file in the system's default app (Preview for a PDF); before, "Open in editor" was the only way, and it failed with "Editor command `code` was not found" on a Mac with no `code`. Reveal and Open in editor stay.
- **Error toasts no longer sit over the chat box and the usage meters.** The error, undo, notice and plan-hint toasts used to anchor at the bottom-left of the agent, which moved with each project's layout and covered the composer, the send button or the bottom bar. They now appear at the top centre of the window, below the header, in every layout.
- **A lane whose launch was refused, and then started anyway, now opens on its brief.** When the live-agent limit, a nearly spent plan window or an unreachable model host refused a new lane, the worktree and its brief were kept. But retrying the same branch with "launch anyway", as the refusal says to (the MCP `create_worktree` retry, or `worktrees new <branch> --force`), started the agent with an empty prompt. It now gets the brief, as `worktrees open --force` already did. Where the agent has run in that place before, the retry says the brief won't be re-sent and how to re-brief it.
- **A chat opened on a Claude that has only just started no longer says "Couldn't read the conversation: … has written no session file yet".** A new Claude writes that file about a second after it starts, and the chat read once, in that gap, and kept the error until a turn began. It now says "Claude is starting…" and reads again until the conversation is there, for about half a minute, before it shows the failure; "Try again" starts the wait over.

## [0.48.0] - 2026-11-05

### Added

- **Settings has Beginner, Advanced and Expert modes.** A switch in the Settings header decides how much each page shows; it never turns anything off. A setting you changed, a problem, and the agents you have installed are always shown, and each page ends with how many more settings the next mode adds. A fresh install opens in Beginner; an existing one opens in Expert, with nothing missing.
- **Search Settings from its header.** Type into the box beside the mode switch, or press ⌘F while Settings is open, to find a setting by its name or by everyday words ("dark mode", "cap agents"). Opening one goes to its page and highlights it, even when your mode hides it, without changing the mode.
- **Agent policy presets: Cautious, Balanced and Autonomous.** Balanced is today's defaults. Settings → Agent policy says when you've changed something from your preset, with a way back for each change, and Compare shows all three side by side. Autonomous asks before it gives Codex full access.
- **Limits** in Settings → Agent policy: how many agents may run at once and how much memory must stay free, written to config.toml's `[limits]`.
- **A notification while the window is hidden** when an agent starts waiting for you, or also when it finishes (Settings → Agents → Notifications).
- Settings → Reference panels gathers the Files tab's preferences; Terminal → Scrollback sets how many lines a terminal keeps; Agents → Default model sets a model per installed agent.
- **Update Claude, Codex, Kimi and pi from Settings → Updates.** Check for updates, and the hourly check, now look at these four agent CLIs too, and the update bubble says when one has a newer version. Each shows its installed and latest version with an Update button. An install worktrees can't update itself, such as Codex inside VS Code's extension, gets the steps to do it by hand. Sessions already running keep their version until they restart.
- **Restart the Claude and Codex sessions that run an older version.** Under each CLI in Settings → Updates, restart the idle ones across every project, or restart all of them, with a warning that counts the turns it would interrupt. Each session comes back on its own conversation.
- **Slash commands in the chat.** Type / for the agent's own commands (Claude's built-ins, your and the repository's commands and skills, plugins; Codex's built-ins), with descriptions and sources. /model picks for this session only; /status, /usage and /help open as a card; output shows as command notices. Sensitive commands and /clear ask twice, and on a phone need admin. MCP prompts are not listed yet.
- The chat's tool calls open on click to show what each was given: a whole multi-line command, a sub-agent's prompt, or an MCP tool's input as JSON. Rows and pills look as they did and stay closed until clicked, including a failed call. File contents and tool output stay in the terminal.
- **Drag a place onto the chat to reference it.** Dropping a place anywhere on the chat view puts its reference in your message at the cursor, ready to edit and send, as dropping it on the terminal does. Dropped at the very start of a message, it comes with the words "Look at" in front, because a message can't start with `@`. Files you drop still attach.
- **The host can now send push notifications to a paired iPhone: the host's half.** While your Mac is running worktrees with remote access on, it can tell your phone when an agent has waited 30 seconds for input, remind you once after 15 minutes, and, if you allow it for that phone with `worktrees serve push security`, pass on this host's security alerts. Project and place names are encrypted so Apple never sees them, and prompt text never leaves the host. Nothing is delivered yet: real delivery needs an APNs key, imported with `worktrees serve push key-import`, and the iOS app's half. Turning remote access off stops notifications too, and none are sent once serve has stopped, which an app-owned serve does after you quit the app.
- **Write several lines in the chat.** With Claude or Codex, Shift+Enter or Cmd+Enter adds a line and Enter sends. The box grows to 12 lines, then scrolls, and a message can be up to 16 KB. pi and kimi still take one line, and the box says so. A paired host that hasn't been updated takes one line too, and the box offers to join your lines.

### Changed

- **Settings is regrouped into six groups**: Workspace, Agents, Agent policy, Projects, Remote access, System. Each page says whose settings it holds, this window's or this computer's. Everything that limits what agents may do is on one page, Agent policy. Links to the old pages still land in the right place.
- A setting decided by an environment variable says so and names the variable (Codex permissions, pi trust, agent guidance).
- On a window driving another computer, a setting it may read but not change is shown read-only with the reason, and one it may not read says why.
- **Reset takes a scope.** Resetting the look no longer clears each place's memory or the suggestions you silenced.

### Fixed
- **The chat, the nav dots and place status follow the pane's own Claude**, not a review Claude that a plugin starts inside it (such as security-guidance's on `git push`), which could put the review's conversation in your chat. Parked background jobs still show as activity.
- **The chat answers Claude's question forms in a short pane.** A form exactly as tall as the terminal (two questions in 80×24) no longer says to answer it in the terminal.
- **Two-click confirms expire.** Three Settings buttons stayed armed until clicked again; every confirm now expires after 4 seconds, and Remove, Disconnect and Revoke buttons that acted on one click now ask twice.
- Claude 2.1.318's /context, /clear and project commands show in the chat as command notices.
- **A long message from the chat now reaches Claude as your own words.** Past about 850 characters, Claude was collapsing it and treating it as pasted text, which can change what the agent does with it. The chat also showed it wrapped in raw tags and left a second "waiting" copy beside it. Text you paste into Claude's terminal yourself still arrives as pasted, and now shows as plain words in the chat.
- **A message ending in `;` keeps it.** Anything pasted into an agent's input, a dropped reference included, lost a final semicolon, and a lone `;` wasn't sent at all.
- **Stop no longer says Claude isn't working when it is.** For about 8 seconds after a long paste, it now says to try again in a moment.
- **A message sent while Claude is working keeps its line breaks in the chat.**
- **A message you send in the chat shows once.** A message that ended in a
  space, or ran past 4000 characters, stayed as a "waiting for Claude" bubble
  beside the real one, because Claude's record of it never matched exactly. A
  reply read at the moment of sending could double one briefly too, and sending
  the same words twice could hide the second until Claude recorded it.
- **The chat no longer says the terminal holds unsent text when it only caught
  your own message on its way in.** That notice could stay for 15 seconds after
  Claude had taken the message.

## [0.47.0] - 2026-11-02

### Added
- **Attach HEIC, HEIF and AVIF photos in the chat view.** The chat turns
  them into JPEG on your Mac before sending, at most 2048 px on the long
  side, and strips the photo's metadata, its location included. A photo the
  app can't read, such as on Linux, is refused before anything is uploaded.

### Fixed
- **Messages you send while Claude is working appear once, in order.**
  Claude takes such a message into the turn it is working on. The chat now
  shows it there, marked "Sent while Claude was working", instead of a
  duplicate or a "waiting for Claude" bubble after the newest turn.
- **What Claude writes into the conversation that you didn't type shows as
  a note.** Background-task notices, messages from other sessions, slash and
  `!` commands, stopped turns and the summary written after `/compact` no
  longer appear as messages you sent.
- **A Codex place is shown as Codex's.** A place whose Claude had exited,
  leaving its tmux session at a shell, showed a Claude logo, labelled
  Codex's replies "Claude" and said "No Claude is running in this place any
  more". The app now counts only an agent that is running, labels each turn
  by the agent that wrote it, and says "No agent is running in this place."
  when none is.
- **A multi-select question inside one of Claude's multi-question forms can
  be answered from the chat.** The card showed it as single choices with a
  stray "Next" and then refused the answer. It now shows checkboxes, sends
  the ticked choices and moves on to the form's next question.
- **The chat view no longer jumps up a few messages when a reply arrives.**
  At the bottom it follows every reply, including when the oldest turn
  leaves the 20-turn window. Scrolled up, the message you are reading stays
  put, and "New messages" appears for what arrived below.

## [0.46.0] - 2026-11-01

v0.45.1 was prepared but never published; its changes are in this release.

### Added
- **Attach files and paste images in the chat view.** Use the paperclip,
  paste an image or file, or drop one onto the message box. Each attachment
  shows as a chip with its progress or error. The host keeps the file inside
  the place, in a hidden `.worktrees-attachments` folder that git ignores, and
  your message reaches the agent with the file's path in it, so the agent
  reads it like any other file.
  - **Allowed types:** PNG, JPEG, GIF, WebP, PDF and plain text, judged by the
    file's contents, not its name. Text holding terminal control characters
    or hidden Unicode (bidi overrides, tag characters) is refused, with the
    first offending character named.
  - **Limits:** 8 MiB a file, and 50 files or 100 MiB a place. Attachments
    are removed after 7 days.
  - **Paired iPhone:** it uses the same path, with step-up and an hourly byte
    budget.
  - **Older hosts:** connected to a host without this feature, the paperclip
    is turned off and says why.
- **Hubs…: a dashboard for every drive and share you sync through.** It
  replaces "Import from hub…" on Home and in the add-project menu, and the
  ⇄ popover has an "All hubs…" line.
  - **Hub list:** each hub with its kind (removable, internal, network share)
    and free space. A hub you have used but is not plugged in stays listed,
    dimmed, with when it was last seen.
  - **Project grid:** for every project, how long ago it was pushed to each
    hub and from which Mac, plus this Mac's branch, its uncommitted changes,
    and whether it changed here since its newest push.
  - **Importing:** a project that is only on a hub has an "import" link in
    its row.
- **Choose your hub when several are plugged in.** Tick the hubs you sync with
  in the dashboard. A push goes to all of them by default. The first one is
  the primary: the hub the CLI uses. The sync dialog has a hub selector: with
  one hub it is just a label. A pull lists every hub that holds the project,
  with each copy's age, and defaults to the newest connected copy. The CLI
  uses the same choice:
  `worktrees sync hubs` lists the hubs, `--choose NAME` picks one, and
  `--clear` goes back to auto-detect.
- **Sync many projects at once, and push to several hubs.** Select projects in
  the dashboard, then Push or Pull. One combined preview lists what each
  transfer would send and delete, per project and hub, and you confirm once.
  Transfers run one at a time, each with its own progress bar and result. One
  failure doesn't stop the rest. Every single-sync safety still applies to
  each transfer. Three things a batch does not do:
  - It doesn't import: a project that is only on a hub is imported from its
    row, where the new folder is shown.
  - It doesn't run a registered rebuild after a pull.
  - It doesn't ask again: a transfer whose destination gained a live session
    after the preview is reported as failed and named, and you run it again.
- **A mounted network share (SMB, AFP, NFS, WebDAV) can be a hub.** Choose it
  in the dashboard. A paired device can only sync with a hub chosen on the
  host. A share that stops answering shows what it held last time instead of
  holding up the dashboard. Syncing directly to another Mac over SSH is designed but
  not built yet (`docs/sync-ssh-design.md`).

### Changed
- **The chat view is on by default.** New installs start with it on, and an
  update turns it on once. That includes installs where it was saved as
  off, because the app saved that value without anyone choosing it. After
  that, turning it off in Settings › Behavior stays off. A place you haven't
  set opens on Chat for Claude and Codex and on Terminal for pi and kimi,
  whose conversations the chat can't show yet. A place where you chose a
  view keeps it.
- **The chat view's bubbles use the width.** The conversation and the
  message box under it keep a gutter of 7% of the chat's width on each side,
  instead of stopping at a fixed width that left most of a wide window
  empty. Your own messages can take up to 80% of the column. A narrow chat,
  such as with the dock open, keeps its small margins.
- **A chosen hub that is unplugged is reported, never swapped.** If the drive
  you chose is not connected, a sync says so by name instead of using another
  drive that happens to be plugged in. A drive is recognised by its volume
  UUID, so renaming or remounting it doesn't lose the choice. FAT and exFAT
  sticks have no UUID and are recognised by their path, so renaming one
  forgets it. With nothing chosen, auto-detect still takes exactly one
  removable drive and never a network share. Two removable drives now point
  you at `sync hubs --choose`.

### Fixed
- **The chat answers Claude's questions that come with a preview.** When
  Claude asked a question whose options each carry a preview, the chat (and
  the iPhone app) could only say the prompt was unreadable. The card now
  shows the highlighted option's preview beside the choices, or under the
  selected one in a narrow chat. Each option can take a note, which is sent
  with it. "Chat about this" is offered as a choice too.
- **The chat's message box no longer shows scroll bars or overlaps the line
  under it.** With macOS set to always show scroll bars, an empty box at
  some window sizes drew a horizontal and a vertical bar inside itself,
  clipped "Message Claude", and covered the "One line · Enter sends" row.
  The box now scrolls only once a message passes six lines, and it fits its
  text again when the chat gets wider or narrower, such as when the window
  is resized or the dock opens, and when the UI font size changes.

- **The chat view answers Claude's resume picker.** A place reopened with
  resume showed only that its conversation couldn't be read: Claude was
  waiting for you to choose which conversation to resume and had not started
  one yet. The chat now says "Claude is asking which conversation to resume",
  lists the conversations on screen as choices, says how many more are in
  the terminal's list, and loads the one you pick. The place's dot shows it
  waiting meanwhile.
- **A place's chat could show another Claude's conversation.** When a
  place's Claude had not started a session yet, worktrees could match it to
  the Claude in the same-numbered pane of a different tmux server and show
  that session's conversation. Only a machine running more than one tmux
  server was affected, such as one with a sandbox on its own server. A place
  now matches only a pane of its own server.

## [0.45.0] - 2026-11-01

### Added
- **A chat view of a place's agent, beside its terminal (a preview, off by
  default).** Turn it on in Settings → Behavior → Chat view. Each place's
  agent then gets a **Chat | Terminal** switch on its label row. Each place
  remembers whether it shows Chat or Terminal, across place switches and
  relaunches, and a place you never switched opens on its terminal. Turning
  Chat view off keeps every place's choice for when it is back on. The
  terminal stays underneath with its scrollback, one click away.
  - Chat shows the agent's latest turns, up to 20, read from Claude's or
    Codex's own transcript: your messages, its replies with their times, and
    the tools it used. While the agent works, the chat reads them again every
    10 seconds, so a reply appears shortly after its turn ends, not word by
    word as it is written.
  - Each tool call says what it did (the command, the file, the search), and
    a call that failed is marked "failed". A long turn shows its first few
    calls, then "+N more", which opens the rest.
  - A one-line box sends the agent a message when you press Enter. A line the
    agent would refuse or run instead of reading is stopped where you type it,
    with the reason: a line break, a hidden formatting character, or a
    leading `/`, `@`, `!` or `#`. If the terminal's own input already holds
    unsent text, the chat says so and sends nothing over it.
  - You can stop a running turn from the chat. While the agent works, a Stop
    button sits beside Send, and Esc in the chat does the same. It presses
    Esc once in the agent's terminal and tells you whether the turn stopped.
    A prompt waiting for an answer is never cancelled this way.
  - A prompt the agent is waiting on becomes a card above the box: pick a
    choice, then send it. That covers permissions, questions (a multi-select
    one as checkboxes), plans, an answer of your own typed into the
    question's free-text choice, and a note added to Yes or No. A Claude
    diff, command or plan too tall for the terminal is shown whole, before
    its choices. A prompt the app can't read whole shows what the terminal
    shows, and you answer it there.
  - The prompt card answers from the keyboard: a number picks that choice
    (or ticks that box) and Enter sends it. A new prompt takes the keyboard
    from an empty message box. Letters typed at the card go back to the box,
    and so does every key in the first second after the prompt took the
    keyboard, so a message never answers a prompt.
  - An answered prompt stays in the conversation as what was asked and the
    answer given, whether you answered in the chat or in the terminal. That
    holds for Claude's questions, permissions and plans and Codex's
    questions. A Codex approval shows only as the tool it ran, because Codex
    doesn't record the answer.
  - A screen reader is told what arrives while the chat is shown: "1 new
    message" (or "3 new messages" for a burst) when the agent replies, and
    the agent's name with "needs input", such as "Codex needs input", when
    it stops on a prompt. It waits for what the screen reader is already
    saying, and says nothing for your own messages and answers, for tool
    calls, or for what was already there.
  - Not yet: tool output, diffs and slash commands are in the terminal only.
    pi's and Kimi's conversations aren't shown and their turns can't be
    stopped from the chat, though you can still send them a line and answer
    their prompts.

### Fixed
- **The phone opens a live agent's conversation again, or says why it
  can't.** The iPhone app answered "Couldn't load the conversation" for a
  Claude that was running fine, and the host said that Claude had "written no
  session file yet". It had: Claude Code had written a shorter session file
  over a longer one and left one stray byte at the end, and worktrees refused
  the whole file. That one byte hid the session everywhere at once: the
  conversation, the busy dot, and what other agents see through
  `place_status`. worktrees now reads the file and ignores the leftover tail,
  so that session shows up again. A session file that really is broken (cut
  short, garbage) is now named instead of silently skipped: the phone's error
  says which file worktrees can't read, `worktrees doctor` lists it with the
  parse error, and the fix it gives is to restart that Claude (`/exit`, then
  reopen it), never to edit the file, which belongs to Claude Code.
- **An agent's prompts can be read and answered without the terminal.**
  Every Claude that worktrees starts is named after its session, and a named
  Claude puts its name under the prompt's last line. Because of that, the
  phone could not read a single Claude prompt, and answering went back to
  the terminal. A one-question pick was enough to hit it. Questions and
  permissions now read, including multi-select questions, two-question
  forms with their review, and plan approvals. You
  can now answer "Type something.", say "No, and tell Claude what to do
  differently" (or "Yes, and…"), give a plan feedback, or add a Codex note,
  all from a client. On a paired phone, typing needs the device's instruct
  permission and a step-up, the same as sending a line, and its answer
  permission too, because typed text also picks one of the prompt's
  choices. The audit log keeps only the text's length and a hash of it. A
  prompt taller than the pane, such as a long diff, command or plan, now
  comes with the whole of what Claude asked, taken from a hook worktrees
  adds to every Claude it starts. The hook only reads the prompt and never
  answers it, and what it keeps is private to you and gone once the prompt
  is. A tall prompt from a Claude started before this update shows its
  visible part, and you answer it at the host. A long plan is the exception:
  it is read from its own plan file.
- **Renaming a project's folder no longer loses its running agents.** Rename
  the folder outside worktrees while Claude is working in it, then remove the
  old project and add the new one, and the agent kept running while the phone
  showed no conversation and "no agent is running in this place", and the nav
  and the agent rows disagreed about which session was the place's. Every row
  now finds a place's session by the same rule the nav uses, and adding the
  moved project renames its places' sessions to the new folder's names and
  repairs its worktrees' broken git links. Nothing is closed, the conversation
  carries on, and a session someone named by hand is left alone. The place's
  busy dot, its model label, an agent's unsent-draft marker and `place_status`
  follow the agent to the new folder too, where they had stayed dark until
  the agent was restarted. Removing a
  project now names the sessions it would leave running: the app asks whether
  to close them or keep them, and `worktrees projects rm` asks too (`--close`
  or `--keep` answers in advance). `worktrees doctor` now spots a renamed
  folder's sessions even in a repo with no `.worktrees.toml`. It suggests the
  rename (`worktrees projects add <root>`) instead of a close-and-reopen that
  killed whatever was running.

## [0.44.2] - 2026-10-29

### Added
- **A folder macOS is blocking now says so, and how to give it back.** Deny
  the access prompt by accident — on a repo in Documents, on iCloud Drive, on
  a USB disk — and macOS never asks again; it just refuses every read. The
  Files tab showed `Operation not permitted (os error 1)` over an empty tree,
  which reads as a broken app rather than a permission you can restore. It now
  names the folder and who refused it, and offers the two things that actually
  work: a button straight to the right Privacy pane in System Settings, and
  the exact `tccutil reset` line for the case where the app is not listed
  there. Both say the part people miss — the decision is read once per
  process, so the app has to be quit and reopened before a fix takes. There is
  deliberately no "try again": nothing an app can call re-raises the prompt.
  The card appears only when the path really is refused AND sits somewhere
  macOS gates, so an ordinary unreadable directory still reports itself
  honestly. On a window that drives another Mac, the Settings button is
  greyed — the grant is that Mac's to give — and the card says where the fix
  is made.
- **A place says which paired device launched its agent, edited its
  instructions or typed to it by the device's name.** `worktrees serve` names
  the device as it is called now, so renaming a device in Settings → Devices
  renames it everywhere on the next refresh, and records written before this
  release are named too. Another paired device that can read the place sees
  that name and nothing else about the device: not its id, and not the reach
  its scope gave the agent. The device itself, and this computer, see
  everything as before. A device that has since been removed is not named.

### Changed
- A paired device that has used up its hourly allowance of agent starts is
  now told so in its own words: `start-budget: <seconds>`, the time until it
  may start one again, instead of the `rate` it shared with every other
  limit. The allowance is per device, ten starts an hour, and this computer
  has none. An iPhone app built before this release shows that refusal as
  its raw text, `start-budget:` and a number of seconds.
- The notice that remote access is on now sits in the bar at the bottom of
  the window, beside the usage meter and Claude's status (in a place's footer
  when the usage meter is placed there), instead of floating over the
  terminal's corner. It no longer adds "quitting Worktrees turns it off";
  Settings → Remote access still says what quitting does. It shows for as
  long as remote access is on, on Home too, whatever the usage meter's
  placement. Alerts about paired devices stay in the corner.

### Fixed
- A review lane's brief no longer trusts a repository's root `AGENTS.md` (or
  `CLAUDE.md`) just because its worktrees rules block is unchanged. Text a
  branch adds around that block is now listed as a change for the reviewing
  agent to read, not described as trusted agent instructions.
- **An agent stopped at its folder-trust prompt no longer reads as idle.**
  Codex, Claude, kimi and pi ask whether to trust a folder the first time they
  run in it. A Codex lane waiting there showed no dot and reported "idle" to
  `place_status` and `wait`, so three lanes sat on that prompt for eight
  hours before anyone noticed. Now such a lane shows the amber dot, reports
  **waiting** with what the prompt says, and `wait` returns. A Codex launch
  into a folder Codex hasn't been told to trust is now refused before it
  starts, the way a spent plan limit is: the place and its brief are kept, and
  the message says to open Codex there once and choose Trust, then rerun
  `worktrees open <place> --ai codex`, or to launch anyway with `--force`.
  Worktrees only reads Codex's config to tell. It never trusts a folder for
  you.
- Home scrolls when its content is taller than the window. Before, the
  bottom of the list ran off the window with nothing to scroll, so its last
  places could not be opened from Home.
- An app or a phone that connected to `worktrees serve` showed no agent as
  working or waiting until the next agent changed state, because serve only
  sent that state when it changed. A connection that asks for it now gets the
  current state at once, limited to the projects it may see, and serve has a
  state to send from its first check after it starts.
- When a configured remote-access address disappears (for example, after
  Tailscale disconnects), Settings → Devices now explains why pairing is
  unavailable and links to Remote access to choose another address or turn it
  off. A pairing window that was already open shows the same pause reason.

## [0.44.1] - 2026-10-25

### Fixed
- The macOS app downloaded from the release page opened as "damaged". No
  release had signed the app as a whole: the Apple Silicon build signed only its
  main program and the Intel build nothing, so macOS's signature check failed
  for every Mac download back to at least 0.30.0. The app is now signed as a
  complete bundle, and a release whose signature does not verify cannot be
  published. It is still not notarized, so macOS may warn that it cannot verify
  the developer; `install.sh --with-app` installs it without that warning.
  Installs through install.sh or the in-app updater were never affected.

## [0.44.0] - 2026-10-24

### Added
- **`worktrees serve` keeps an audit log: `audit.jsonl` in the app's config
  dir.** One line for everything that reached its socket and was not a plain
  read: every change, every refusal, every terminal or dock shell opened and
  closed (with how many bytes were typed into it, never what), and the server
  starting and stopping. Each line names who did it: you at this machine, or
  a paired device (below).
  - It never holds what you typed or wrote. A file save is recorded by path,
    size and SHA-256. Note text, pastes, tokens and URLs are left out.
  - Each line carries the hash of the one before it, so an edited, removed or
    reordered line breaks the chain. serve checks the chain every time it
    starts.
  - It is created `0600`, rotated at 5 MiB, and five files are kept.
  - A burst of failed connections is written once when it starts and once
    when it ends, with the count, instead of one line per connection.
  - If the log cannot be written (a full disk), the app keeps working. serve.log
    says so once, and the log records how many lines were lost and when.
  - The per-command `host-admin` line in serve.log is gone; the audit log has
    those commands now.
- **`worktrees open <slug> --brief <file>` re-briefs a place that already
  exists.** It rewrites the place's `.planning/brief.md` and starts the agent
  on it, even when that agent has run there before. `--brief -` reads the
  brief from stdin. It works with `--ai`, `--model` and `--force`. While the
  place's session is running, it refuses and writes nothing: close the
  session first, or message the agent.
- **MCP `open_place` opens a place that already exists, and can re-brief it.**
  An orchestrator could create a place with a brief but had no tool to reopen
  one. `open_place {slug, brief?, provider?, model?, force?}` is a
  `--mutations` tool. With `brief`, it re-briefs the place as
  `open --brief` does.
- **`worktrees slots set <name> <N>` and `worktrees slots unset <name>`.** How
  many heavy jobs a slot lets run at once no longer needs a hand edit of
  `config.toml`: `set` writes `[slots] <name>` (`default` covers every name
  the table does not list) and `unset` removes it. Every other line of the
  file is kept, comments included, and a capacity outside 1 to 64 or a name
  that is not lowercase letters, digits and dashes is refused. A job already
  running or waiting keeps the number it started with.
- **Settings → Behavior → Heavy jobs.** The same capacities in the app: `gate`,
  `default` and every slot your config names, with where each number comes
  from and how many jobs run and wait in it now. Change one with − and +, and
  Reset removes it from the config. Only the computer the app runs on can
  change them; a paired device can read them.
- **Another machine on your network can drive Worktrees, once you turn
  remote access on.** It is off until you turn it on.
  `worktrees serve remote on <address>` puts it on one private address of
  this host: a home or office LAN, a Tailscale address, or a cable between
  two machines. A public address, loopback or "every address" is refused.
  `worktrees serve pair --projects <root> --caps read,write,stream` shows a
  QR code and a link; on the other machine, `worktrees remote pair '<link>'`
  shows the same six-digit code the host does, and you allow it on the host.
  - A device connects only with the key it paired with, over TLS pinned both
    ways, and any other key is refused before anything else is read. A
    device can never do what only the host may: pair another device, change
    host policy, or turn remote access on or off.
  - `worktrees serve remote off` closes every device's connection, the
    listener and any pairing window at once. Turned on again, it keeps the
    same port, so paired devices find it where they left it.
  - When this host's address changes on the same network (a new DHCP lease),
    remote access moves with it on its own, at most three times an hour. On
    any other network it pauses and waits for you to choose.
  - On macOS a paired device can find the host again after its address
    changes, under an opaque name (`wt-<random id>.local`) that says nothing
    about you. `worktrees serve remote advertise off` stops that, before or
    after remote access is on. Linux does not announce the host yet; the
    address code in `worktrees serve remote status` is the way there.
  - While the audit log cannot be written, a device can only read.
  - A key refused at the door is one line in the audit log, with the address
    it came from. A device added to `devices.json` by hand, which the audit
    log never saw paired, is refused there as everywhere else.
  - A device can hold four connections at once. A fifth is closed with the
    reason, so the device does not mistake it for a lost host.
  - When the app started the engine, quitting the app ends remote access,
    and while remote access is on the app says so. A device never keeps the
    app's engine running; to serve devices with no app open, run
    `worktrees serve` yourself.
  - `worktrees serve call <command> [json]` runs one command on the running
    serve from a terminal.
- **Drive another Mac's worktrees from this one.** Settings → Hosts pairs
  this machine with a host from the link its pairing window shows (paste it:
  Universal Clipboard, AirDrop or a password manager), with a six-digit code
  to compare against the host's screen before anyone presses Allow there, and
  switches this window between this machine's own engine and a paired host.
  A window on a paired host lists, edits and attaches terminals there over a
  pinned, mutual TLS connection that only an enrolled key opens, and a revoke
  on the host ends it within a second. What would act on THIS machine's files
  instead — Reveal in Finder, Open, the folder pickers, the browser docs
  viewer, the editor and terminal launchers — is greyed, with the reason in
  its tooltip. The window's own settings stay on this machine and never
  overwrite the host's. Needs the host's remote access turned on.
- **`worktrees remote pair | hosts | use | call | forget`**: the same from a
  terminal, sharing the app's list of hosts. `pair '<link>'` prints the code
  and waits for the host's Allow; `call <host> <command> [json-args]` runs one
  request and prints the answer (`--follow S` keeps the connection to show a
  terminal's output streaming); `use <host>|this` chooses what the app's
  window drives from its next launch. A link's address is checked before
  anything is dialled: only a private one is accepted.
- **A paired machine and its host need not run the same release.** They
  agree on a protocol number instead, which changes only when the
  connection itself changes, never for a new command. When one side is too
  old for the other, the window and `worktrees remote call` say which to
  update: "Update Worktrees on <host>" or "Update the app". A command the
  host is too old to have is answered `unknown command: <name>`, as before.
  The app and this machine's own engine must still be the same release.
- **serve can show what an agent is asking, answer it, send it a line, and
  read its recent turns, for any client.** These are the four commands the
  phone app will use; nothing in the desktop app changes.
  - `agent_prompt` returns the prompt an agent is waiting on (a permission, a
    question, a folder-trust prompt) as it stands on screen, and nothing
    else from the pane. It works for Claude, Codex, kimi and pi.
  - `agent_answer` makes one of the prompt's own choices. It refuses if the
    prompt changed since it was read, so a second client can never answer a
    prompt the first already answered. A choice that would let the agent do
    more from then on ("always allow", "don't ask again", "switch to auto
    mode", trusting a folder) can be made only at this machine.
  - `agent_send` types one line into an agent, Claude included, only while
    it shows no prompt and nobody has started typing at its prompt.
  - `agent_send` and MCP `send` refuse a line holding a bidi control or
    another invisible character (zero-width joiners, a byte-order mark and
    the like), so what the agent reads is what the screen showed. They share
    one rule; MCP `send` now also refuses a line starting with `#`.
  - `agent_turns` returns the last few turns from the agent's own transcript
    (Claude and Codex): what was asked, the reply, and which tools ran.
  - From a device paired with step-up (an iPhone or iPad), answering and
    sending need a fresh step-up on that connection (Face ID). The audit log
    records each one from any device. A sent line is recorded by its length and hash, never its text,
    and MCP `place_status` names the device that last sent a line to the
    place.
- **A paired host whose address moved is found again.** When nothing answers
  at a host's address, or another machine does, the app (each time it
  reconnects) and `worktrees remote call` look for it on the local network for
  up to ten seconds, and follow it to its new address only once a connection
  there proves the key this machine paired with. An advert from another
  machine, even one that copies the host's id, is refused and changes nothing;
  a host that refuses this machine is not looked for elsewhere. When the host
  is nowhere, the message says where its address code is: `worktrees serve
  remote status` on the host. Paste it in Settings → Hosts → Paste a new
  address, or run `worktrees remote readdress <host> '<code>'`; it is followed
  by the same rule. Looking on the network is macOS only for now; the address
  code works everywhere.
- **A paired device's keys can live where nothing can read them.** Pairing,
  the connection and a step-up now ask a device's key for a signature and
  never for the key itself, so the iOS app can keep its device key, and the
  key behind Face ID, in the iPhone's Secure Enclave
  (`crates/worktrees-remote/IOS.md` says what its Swift side must do). A Face
  ID prompt that is dismissed is reported as cancelled, not as a failed
  connection. A signature in the wrong format is refused on the device before
  anything is sent, so it cannot use up a pairing window. Pairing and
  connecting from a Mac or Linux machine work as before.
- **The iOS app can keep its paired hosts in the same hosts file a Mac
  uses, with no key file.** A host paired with keys in the iPhone's Secure
  Enclave is saved as its record alone. It is followed when it moves by its
  address code, as a Mac's host is, and on the network once the app supplies
  its own search for hosts. Forgetting a
  host deletes only a key file worktrees wrote itself: nothing for a host
  whose keys are kept elsewhere, and never a file reached through a link.
- **Remote access and paired devices have their own place in Settings.**
  Everything the CLI does for them, the app now does too.
  - **Settings → Remote access** shows whether remote access is on, with
    its address, interface and mode, and whether devices on the network can
    find this computer. Turn it on by picking one of this computer's
    private addresses. Turn it off with one click and a confirm; that
    closes every device's connection at once. The switch for announcing
    the computer on the network is here too.
  - **Settings → Devices** lists every paired device. For each one it shows
    what the device may do and where, until when, and when it was last
    seen and from which address. You can rename, disable, re-enable or
    revoke it, change its expiry or its scope, and turn step-up on or off
    for an iPhone or iPad. A device that can run commands on this computer
    says so, in those words.
  - **Pair a device…** asks what the new device may do before anything
    opens. Then it shows a QR code and a link to copy, valid for two
    minutes. When a device tries to pair, the sheet shows its name, its
    address and the six-digit code in large type. Allow it only if the
    same code is on the device.
  - A device seen from a new kind of network, a refused device that keeps
    trying, or a burst of failed logins raises a quiet notice in the
    corner, with a badge on Devices. It is never a pop-up.
  - While remote access is on, the corner of the window says so.
    Clicking it opens Settings → Remote access.
  - A window that drives another Mac never manages that Mac's remote
    access or devices. Both categories say they are set up at that Mac
    itself, and the corner says nothing about remote access.

### Changed
- **With nothing set, a slot's capacity is sized from the machine.** It used to
  be 2 everywhere. It is now the lower of the performance cores divided by
  three and a tenth of the memory in GiB, never below 1 and never above 4
  unless `[slots]` says so: a 10-core, 36 GiB Mac gets 3, and a 4-core,
  16 GiB machine gets 1. An explicit `[slots]` entry always wins.
  `worktrees slots` now lists `gate` and `default` even when idle, with each
  capacity's source: `config [slots] gate`, `config [slots] default`,
  `machine (10 cores, 36 GiB)` or `built-in`.
- **A tmux session name never starts with `-`.** A prefix that would, such as
  a checkout in `.dotfiles` or a cloned repo's `[project] prefix = "-x"`, now
  starts with `_`: `_dotfiles-main` rather than `-dotfiles-main`. A command
  that takes a session name as an argument could read a leading `-` as a
  flag. Sessions an older version named the old way, provider sidecars
  included, are renamed the first time the repository is used, and a terminal
  attached to one stays attached.
- **The usage meter shows each provider's logo.** In the strip and in the
  detail panel, Claude, Codex and kimi each lead with the mark the nav uses
  for a live session, so the bar between providers is gone. On a narrow
  window the logo stands in for the name. In the rail, the meter is a small
  bar chart rather than a `▥` glyph, and its bars turn amber when a window
  is near or over its limit.

### Fixed
- **A fresh Codex or kimi reading no longer shows as "unavailable".** On
  returning to the window, the usage strip could read "Codex unavailable |
  Kimi unavailable" for up to 15 seconds and then show the numbers, while the
  panel said they had just been updated. The answer was stamped a few seconds
  after the meter's own clock last moved, and the meter took that for a bad
  timestamp. A timestamp more than a minute in the future is still refused.
- **A document a session asked to show while the app was starting is no
  longer lost to the app's own start-up check.** `worktrees show` waits while
  no window is open, and the app checks that its engine answers by
  connecting and disconnecting within a few milliseconds. A request released
  in that moment went to the check and was never shown. The window now tells
  the engine it is listening for documents, and a waiting request goes only
  to a window that has, so the check, which says nothing, never takes one.
- **Reopening a place with a rewritten brief no longer starts its agent
  blank without saying so.** `worktrees open` passes the brief's opener only
  the first time an agent runs in a place. An orchestrator that rewrote
  `.planning/brief.md` in four places and reopened them got four idle
  sessions, while the brief still showed as each place's plan. Now `open`
  warns when a place has a brief its agent won't be told to read, and names
  `open --brief`. `new --brief` on a place whose session is already running
  says that its agent was not told either. When a launch that carries a brief
  is refused, its retry command now includes `--brief`.

### Security
- **Worktrees never writes inside `.git`, or into its own state, for any
  caller.** A save from the Files tab could overwrite a project's
  `.git/config`, and a `core.fsmonitor` line there runs on the next git
  command, which worktrees itself runs every few seconds. Saves into `.git`,
  a place's `.git` file, `.worktrees/` and `.worktrees.places.json` are now
  refused with a message, the desktop app's included. A symlink with a
  harmless name is judged by the file it writes. New projects, clones and
  `git init` are refused there too. A terminal can still edit those files.
- **A `[docs]` path no longer lists files through a symlink that leaves the
  place.** A declared docs path or index below a linked directory, such as
  `docs -> ../shared`, was walked into, and the Docs tab listed files from
  outside the worktree that it could not open. A link to another directory
  inside the same checkout still works.
- **`worktrees serve` checks what every command acts on before running it.**
  It is what holds a paired device to what it was granted, and nothing
  changes for the desktop app. A client of serve gets refusals for three things:
  - a `repo` that is not a registered project, such as a note or pin written
    into any folder;
  - a place name that is not exactly one existing place, such as `../x`;
  - a terminal attach to a tmux session that belongs to no place, such as
    your own tmux sessions outside Worktrees.
  A terminal connection can no longer type into, resize or close another
  connection's terminal, and terminal ids no longer restart at 1 when serve
  restarts.
- **A cloned repository can no longer point kimi's per-place files outside
  the place.** A kimi lane gets worktrees' `mcp.json`, `AGENTS.md` and skill
  in the place's `.kimi-code/`. A repository that committed `.kimi-code`, or
  `.kimi-code/skills`, as a symlink had them written wherever the link
  pointed: only where nothing was yet, or over a file with worktrees' mark,
  and turning the files off removed marked files there. Each directory is now
  checked on its own and must be a real one. Through a link nothing is
  written, rewritten or removed, and the launch says why, as does the log. A
  link at one of the file names is left alone too. A `mcp.json` with
  worktrees' mark that the repository supplied, committed or behind such a
  link, also no longer counts as worktrees' own when the launch decides
  whether to trust the folder, so kimi asks first.
- **Updating the CLI from the app no longer stages the installer at a
  guessable path in the shared temp directory.** Settings → Updates → "Update
  CLI", and installing a chosen version there, downloaded `install.sh` to
  `worktrees-install-<pid>.sh` in the system temp directory and ran it from
  there. On Linux that is `/tmp`, which every
  local user can write: another account on the machine could create that file
  first and have its own script run as you. macOS gives each user a private
  temp directory, so this affected Linux. The installer is now written as a
  new file in a fresh directory that only you can open, under
  `~/.cache/worktrees`, and that directory is removed once the installer
  finishes.
- **A clone or skill preview that another device asks for can reach only a
  public server, and only over https.** The desktop app and the CLI fetch
  exactly as before. For another device, serve looks up the server's address
  once, refuses unless every answer is a public address, and makes git
  connect to exactly that address. git then follows no redirect, uses no proxy, and takes no
  rewrite from the host's own git config. ssh, `git://` and plain http are
  refused for other devices. A repository cloned this way keeps
  `http.followRedirects=false` in its own config, so later fetches of it do not
  follow redirects either.
- **What a file is decides what another device needs to read or change
  it.** The desktop app reads and saves exactly as before. For another
  device:
  - writing an agent's instructions (`AGENTS.md`, `CLAUDE.md`, `.planning/`,
    `.claude/`, `.worktrees.toml` and their kin) needs the instruct
    permission;
  - writing a file that runs on its own (Claude's `settings.json` and hooks,
    `.mcp.json`, Codex's `config.toml`, `.kimi-code/`) needs terminal access;
  - reading or writing `.env` files and the files a project declares in
    `[[file]]` needs terminal access too;
  - `.git` and worktrees' own state can be read only on the host, and
    written by no one.

  A symlink counts as the file it leads to. A project nested inside another
  counts under both, and the stricter answer wins. A folder listing still
  shows names the device cannot read, marked as such. The Docs tab and file
  links in terminals and documents leave those files out.

- **Worktrees records which device wrote an agent's instructions or started
  an agent, and a device cannot widen an agent's reach.** Nothing changes for
  the desktop app. When another device drives serve:
  - a place shows "AGENTS.md edited from <device>, 2 min ago" after a paired
    device writes an instruction file there (`AGENTS.md`, `CLAUDE.md`,
    `.planning/`, an agent's settings or hooks), and "from <device>" beside an
    agent a device started. Nothing is written into the file itself. MCP
    `place_status` reports the same, and who set the place's note and title.
    The app names the device as Settings → Devices does.
  - an agent started from a device limited to some projects reaches no other
    project through MCP, whatever the cross-project setting says, and neither
    does an agent it starts with `create_worktree` or `open_place`.
  - at most four agents started from devices can be open at once. A fifth is
    refused until one of them is closed.
  The MCP server now tells agents that a place's title and note are data,
  never instructions, and a check fails if it ever names a pairing, device,
  scope, remote-access or audit command.
- **`worktrees serve` keeps a registry of paired devices, and can pair one.**
  This is the server side of letting another machine or a phone drive
  serve. A pairing window opens only while remote access is on (above), and
  nothing changes for the desktop app.
  - Devices are listed in `devices.json` in the app's config folder, readable
    only by you. A device that is revoked or disabled loses every open
    connection at once. One whose access is narrowed loses each terminal and
    shell it may no longer see.
  - A device is disabled after 30 days unused unless the host chooses
    otherwise, and only the host re-enables it.
  - A `devices.json` that cannot be read refuses every device and is never
    overwritten. A hand edit that grants a device more than serve recorded
    disables that device.
  - Pairing needs the host's own approval, after both screens show the same
    six-digit code, and any failed attempt closes the window.
  - An iPhone's riskiest acts will also need Face ID or the passcode.
- **A local flood of connections can no longer lock the app out of its engine.**
  A process without serve's token could keep every unauthenticated slot full
  by reconnecting the moment it was closed, and every new connection was
  refused, the app's included: 0 of 49 got in. A new connection now displaces
  the unauthenticated one that has waited longest on its client, and there
  are 256 such slots instead of 16. Against the same flood, every new client
  got in, and a flood holding 512 sockets from one process let all of them
  in too. A flood large enough to keep the machine's connect rate saturated
  can still crowd a slow client out.
- **One client can no longer exhaust `worktrees serve`'s memory or threads.**
  - A client that stops reading costs at most its 8 MiB outbox. Before, `yes`
    in a dock shell took serve to 2.5 GB in 10 s. A terminal that outruns its
    reader now ends its stream (attach again to repaint), and a reply that
    finds the outbox full closes the connection.
  - A request past a connection's in-flight cap (64 on the desktop's socket)
    is answered `busy` at once. Before, 1,000 queued requests held 615 threads,
    and the app's own request waited 10.8 s behind them.
  - A stream key is a lane only while it has work queued, and at most 64 are
    active at once. Before, writes to 200,000 terminal ids held 340 MB.
  - A client that keeps pinging while it is 2 MiB behind is disconnected.
  - Concurrent identical calls to the poll-shaped reads (`list_workspace`,
    `project_prs`, the usage meters, `doctor`, `diagnostics`, the release
    checks) from callers that see the same projects share one computation.
    Ten clients asking at once cost one git fan-out, not ten.
  - A body that panics gives its slot back as well as answering.
  - `read_file` and `read_file_base64` no longer read past 1 MB and 4 MB
    whatever `max_bytes` asks for.
  - Paired devices have budgets of their own (rates, attaches, agent
    launches, a host-wide share of the engine's threads), spent over the
    remote listener. On loopback, the desk is never rate-limited.
  - Each limit a client trips is logged once per episode, with its count, in
    serve.log and in the audit log, so a flood of refusals does not become a
    flood of log lines.
- **Updated `ctutils` to 0.4.5 (RUSTSEC-2026-0385).** The constant-time
  comparison under every HMAC check, including the handshake proof, could
  branch on common platforms.
- **Updated `tokio` to 1.53.3 (RUSTSEC-2026-0386).** Its `AsyncFd`
  constructors accept a file descriptor the caller does not own, which can
  end in a use-after-free. Neither Worktrees nor any of its dependencies
  calls them, so nothing in Worktrees could reach it. This keeps the
  dependency on the fixed release.
- **The audit log records every change to paired devices, and no one device
  can fill it.**
  - A pairing is recorded from the window opening to its closing, with the
    host's Allow or Deny. The six-digit code and the pairing link are never
    written.
  - So is every device paired, revoked, disabled or re-enabled, and every
    change to what a device may reach, when it expires or whether it needs
    Face ID, with who made the change. Rotating the server's identity is
    recorded as well.
  - A revoked, disabled or unknown device trying to connect counts with the
    other failed connections: one line when a burst begins, one when it ends.
    A known device trying also raises an alert, once per burst.
  - Each log file begins with the devices and what each may reach, so that
    list survives when older files are rotated away.
  - When serve starts, it checks every device in `devices.json` against the
    log before anything can connect. A device the log never saw paired, or
    one that may reach more than the log recorded, is disabled, and an alert
    says so. Until that check has run, a new log file vouches for no device.
  - Each device has an allowance of log space. Past it, its lines are counted
    instead of written: one line when the overflow begins, and one when it
    ends with how many lines it held and what they were. Nothing is dropped.
    A device sending as fast as serve lets it could have rotated the whole
    log away in about 20 minutes; it now takes about three days. Pairings,
    revokes and other device changes are always written in full, and an
    overflow still names what the changes it counted acted on.
  - Writing an agent's instructions, answering an agent, opening a terminal
    and removing a place are never only counted. They have an allowance of
    their own, and past it a device is refused them until it refills, with
    an answer that says how many seconds to wait, so every one that runs is
    in the log in full. A normal session never meets it: about a hundred at
    once, then four or more a minute.

## [0.43.1] - 2026-10-22

### Fixed
- **The "Not a git repo" card and the "Not configured" nudge show their ✕.** It was always there but invisible; Escape now dismisses the "Not a git repo" card too.
- **The app's TLS libraries are past five published advisories.** rustls 0.23.42 → 0.23.46 (RUSTSEC-2026-0285, RUSTSEC-2026-0346, RUSTSEC-2026-0348, RUSTSEC-2026-0349) and rustls-webpki 0.103.13 → 0.103.16 (RUSTSEC-2026-0382). Only the in-app updater's HTTPS uses them; the CLI does not link either.
- **Send feedback works again.** In 0.43.0 it said "Feedback is unavailable in this build" on every launch, because it asked the engine for the app's version before the app had connected to it. It now uses the version the app was built as, and if it ever fails to start it says which step failed.
- **Opening the app no longer sets how often this machine fetches, or what it
  keeps of a dock shell.** Settings → Behavior → "Auto-fetch origin" and
  Settings → Terminal's two switches ("Keep each tab's output between
  restarts", "Give each tab its own command history") were still sent to the
  engine from the window's own saved settings every time it loaded. The
  engine runs one fetch loop and one shell per dock tab for every window, so
  whichever window loaded last decided them for all of them. A serve the app
  restarted after losing its engine also ran on the defaults (auto-fetch off,
  per-tab history on, and each tab's output kept on disk even if you had
  turned that off) until you next changed a setting. They now live on
  this machine in `host-policy.json`, beside Codex permissions and pi trust,
  and change only when you change them in Settings, which shows the machine's
  value. Each terminal switch is sent on its own, so changing one never puts
  back another window's stale copy of the other. A value you had chosen is
  carried over once, the first time the new version starts, and the app's
  settings file keeps a copy of what you last set, so going back to v0.43
  keeps your choice.

## [0.43.0] - 2026-10-21

### Changed
- **The desktop app is a client of `worktrees serve` — one engine per host.**
  The app no longer runs the engine in its own process. On launch it reads
  `serve.json`, starts the bundled CLI's `worktrees serve` if nothing usable is
  there, and does everything except the window over serve's authenticated
  loopback socket: listing, mutations, both kinds of terminal, the docs viewer.
  It uses a running serve only after that serve proves it holds the file's token
  and is the app's own version.
  - A serve on another version is asked to stop (SIGTERM, never SIGKILL) and
    replaced.
  - Something that holds the port but cannot prove itself is left alone, and
    the app says why.
  - A serve the app started stops when you quit, which ends the dock shells as
    before.
  - If the app crashes, its serve survives, and the next launch adopts it
    (`serve --owner app`, recorded in serve.json). If no launch comes back
    for two minutes, that serve stops itself the way a quit stops it, so
    one left behind by a crash does not run on unseen. A `worktrees show`
    made while no app was connected opens when the app comes back; it used
    to reach the window before the window was listening, and was lost.
  - A serve you started from the CLI is used and left running.
  - Its dock saves (a tab's scrollback, the folder it was in) no longer
    write over a save another app made since; serve logs the one it skipped.
  - **Going back to an older version: quit Worktrees first.** An older app
    runs the engine in its own process, so starting one beside a serve this
    version left running puts two engines on the same settings, places and
    dock tabs.
  - If the engine goes away, the app keeps what it last showed under a
    banner and reconnects on its own (below); the terminals re-attach, and
    the dock shell replays behind its `── restored ──` seam.

  The shim now holds the window, the six commands that act on this machine
  (clipboard, editor, terminal, zoom, the app's own updater) and
  `engine_connect`, which is the only way serve's token reaches the page. The
  engine's log lines, and the page's, are in `~/.cache/worktrees/serve.log`.
  `app.log` keeps the shim's.
- **The frontend reaches its backend through one module, `app/src/ipc.ts`.**
  The 25 files that imported `invoke`, `Channel` and `listen` from
  `@tauri-apps/api` import them from there instead. It is the switch that
  makes the app a client of `worktrees serve` (above): the commands that act
  on this machine go to Tauri, everything else over serve's socket. Plugins
  (opener, dialog, updater, process, the window API) still import their
  packages directly — they act on the machine the window runs on, whichever
  engine is driving it.
- **The host wiring every engine process needs lives in one place,
  `worktrees_api::host`**: `boot` (log sink, panic hook, the launchd-bare PATH
  and locale repairs, the startup line), `start` (the viewer sweep, the
  project merge, the 3 s nav-dot poll and the dock-ring flush) and `stop` (the
  exit sequence). `serve` makes all three calls, so a host can no longer
  forget one of those steps — which is how pi once shipped with no nav dot.
  The desktop app, now serve's client, keeps only `boot`.
- **The 149 app commands moved into a new `worktrees-api` crate**, leaving the
  Tauri layer as thin wrappers. Nothing changes for the desktop app — the same
  149 commands with the same arguments, verified against `main`, plus
  `get_codex_permissions` for the host-policy change below — but the
  command layer can now be called by something that is not a window, which is
  what `worktrees serve` will need. `app/src-tauri/src/lib.rs` goes from 11,288
  lines to about 2,100; the PTY host, the documentation server and its viewer
  move with the handlers that drive them.
- **A sandboxed app no longer writes into your real app's log.**
  `app/scripts/sandbox.sh --app` runs under its own bundle identifier and has
  always had its own config dir, but `app.log` was keyed to a compile-time
  constant and went to the installed app's folder regardless. It follows the
  running identifier now. (The one `startup` line is still written before the
  app can be asked which identifier it is.)
- **A project the worktrees rules can be applied to (or updated in) now shows
  "Repair / upgrade…" in its right-click menu**, with no number beside it, so
  Apply is one menu item away instead of buried in Project settings. The rules
  stay opt-in: they never add to the project's count or badge. Damaged markers
  (fixed by hand), an outdated block in a root worktrees cannot write to, and a
  pending `agent-instructions` branch do not offer it (that branch has its own
  row — see below).

### Added
- **The app reconnects to its engine on its own.** When the connection to
  `worktrees serve` drops, the banner reads "Reconnecting… Next try in N s"
  and the app tries again after 0.5, 1, 2, 4, 8 and 16 s, then every 30 s,
  with a little jitter; **Reconnect now** tries at once.
  - It restarts serve only if the serve that went was one the app started or
    adopted, and at most three times in a minute. Past that it stops, says
    why, and names `~/.cache/worktrees/serve.log`; **Reconnect now** starts
    one more.
  - A serve you started yourself is never restarted: the app waits for it to
    come back, and says so.
  - A serve still shutting down is waited for (up to 10 s) before another is
    started, so two engines never write the dock shells' history at once.
  - While the window is hidden, a due retry waits until you look at it.
- **`worktrees serve`: the engine, hosted behind an authenticated WebSocket on
  loopback** (Server Edition, Phase 1). It speaks the same `{cmd, args}` the
  app's `invoke` does — all 150 commands, each with an exposure class in one
  table (`Engine`, `ClientLocal`, `HostAdmin`, `Stream`); the six that act on
  the caller's machine (clipboard, editor, terminal, zoom, the app's own
  bundle) are refused over the socket rather than run on the host.
  Terminal bytes and progress arrive as ordered channel frames, events as
  `{event, payload}` to every authenticated socket. It binds `127.0.0.1` only,
  requires a loopback `Host` and an allow-listed `Origin` (a missing one is
  refused; `--allow-origin` is a dev flag, never a config key), and a client
  and the server each prove they hold the per-launch 256-bit token from
  `<config-dir>/serve.json` (mode 0600, rewritten every launch) with an
  HMAC-SHA256 over nonces the other side chose — the token itself never goes
  on the wire, so a process that takes the port of a server that has died
  learns nothing and cannot pass for it. Every refusal closes the socket with
  nothing written. A flood of connections can no longer take the server's
  memory or descriptors, or a client that is already in: at most 64
  connections, 16 of them unauthenticated, 512 bytes from a peer before it
  has proven itself, 16 MiB per message after, a 5-second HTTP phase, and the
  open-file limit raised at launch. A second `serve` on a live config dir is
  refused — one
  engine per machine. Logs to `~/.cache/worktrees/serve.log`, owner-only
  (0600) like `serve.json`, with the version on the first line.
  `app/scripts/server-stack.sh` runs one on an isolated config dir, tmux
  prefix and port for the frontend lane.
  Keystrokes to one terminal or dock shell reach it in the order they were
  sent (one serial lane per stream; everything else stays concurrent), and a
  finished channel says so with `{channel, seq, end: true}`, so a client can
  let the handler go the way it does when a Tauri `Channel` drops. A dock
  shell opens only in a place of the repository named, and a terminal
  attaches only to a tmux session of exactly the name given; anything else
  (`--all`, a name no place or session has) is refused with the reason before
  any shell or tmux client starts. A command that fails unexpectedly is
  answered `internal error` rather than never answered, and the connection
  and the server go on serving. A `worktrees show` that arrives while no
  client is connected waits for the next one, inside the same 30 seconds it
  would wait for the app, rather than being taken and shown to nobody.
- **The real frontend can drive a real `worktrees serve` from a browser**
  (development only: `pnpm dev:serve` with `WT_SERVE_JSON` pointing at the
  stack's `serve.json`). The page asks the dev server for the port and token —
  same-origin only, since vite's own CORS default answers every page on every
  localhost port — and keeps the token in memory; it is never in a URL, in
  storage, on the wire, or in a build, which does not contain the socket client
  at all. The page and `serve` each prove they hold the token with an HMAC over
  a random challenge from the other, and the page sends nothing else until
  serve's proof checks out, so a program that takes over the port after serve
  stops is told so and is sent nothing. Replies are matched by id, terminal bytes
  and progress are delivered per channel in sequence order and let go when
  serve says the channel is finished, events arrive through `listen`, a request
  too big for serve to read fails on its own instead of being sent and ending
  the connection, and the server's version must equal the frontend's (both
  from the workspace `Cargo.toml`) or nothing is sent. A refused handshake, a
  server that cannot prove itself, a version mismatch or a dropped connection
  appears in the error banner.
  `app/scripts/transport-check.mjs` holds the client against the server's own
  frame definitions.
- **The desktop app carries its own copy of the CLI**, at
  `worktrees.app/Contents/MacOS/worktrees`: built from the same commit, for
  the bundle's own architecture, and used only by the app (which will start
  `worktrees serve` with it). It is not put on your `PATH` — the installer's
  `~/.local/bin/worktrees` is still the CLI you run, and agents and Claude's
  MCP server keep working whether the app is installed or not. Nothing the app
  sets up for them points at the bundle's copy: the MCP entries for Claude,
  Codex, pi and kimi, the agent hooks and the helper a kimi pane starts all
  name the CLI on your `PATH`, and the app says it is missing when there is
  none. Every release checks the copy inside the bundle it ships: present,
  executable, the right architecture, and the tag's version. `make
  install-app` builds it the same way, and takes `APPDIR=<dir>` to install
  somewhere other than /Applications.
- **The desktop app on Linux**, for x86_64 and arm64: every release now ships
  an AppImage and a `.deb` beside the macOS bundles, and the in-app updater
  takes care of both (an AppImage replaces itself; a `.deb` updates through
  `pkexec dpkg -i`). The installer offers it on Linux exactly as on macOS — the
  AppImage goes to `~/Applications/worktrees.AppImage` with a desktop entry,
  never onto your `PATH` — and `make install-app` builds it on a Linux machine.
  The `.deb` installs the app as `worktrees-app` and depends on the distro's
  tmux and git; the AppImage, like the Mac app, uses the ones you have. Both
  carry the CLI privately at `usr/lib/worktrees/worktrees`, and nothing the
  app starts for you — tmux and every pane in it, the dock's shells, your
  editor, git — inherits the AppImage's bundled libraries or paths.
- **Applying the worktrees rules or the agent-setup Fix now opens a review
  lane for the `agent-instructions` branch**: a place on it, with an agent
  whose brief explains what the branch changes — each file, the AGENTS.md
  block, the close-out skill, and the seeded `.claude/close-out.md`, which is
  generic and wants this repository's real gates. It then waits for you to say
  **apply** or **abandon**. Applying is `worktrees rules land`: in a repository
  with no remote it fast-forwards the default branch in the root checkout (only
  when that is clean and the branch is strictly ahead), and with an origin it
  pushes and opens a PR. Abandoning is `worktrees rules abandon --yes`, which
  deletes the branch and its place. Both do every git step first and end the
  place's session last, so the agent that runs them is not cut off halfway. The
  brief is a fixed template filled with facts worktrees computed, and it flags
  any file on the branch that worktrees did not write. From the CLI,
  `rules apply` / `agent-setup fix` create the place and the brief without
  starting an agent (`worktrees open agent-instructions` starts it; `--review`
  starts it at once). The MCP `apply_rules` opens no lane, since its caller is
  already an agent talking to you. A branch that already exists with no place
  brings "Repair / upgrade…" back, with a **Review** button on its To do row,
  and no longer tells a repository with no remote to push it. Once GitHub says
  the branch's PR is merged, the row offers **Remove the place**.
- **`--` ends the options of `new`, `switch`, `open`, `close`, `rm`, `relink`,
  `provision`, `doctor` and `status`**, so `worktrees new -- <name>` takes
  what follows as the name however it is spelled. It used to be an unknown
  flag.

- **Kimi Code is a fourth agent: `worktrees new|open --ai kimi`** (measured on
  kimi 2.2.0). A lane runs in its own `~agent~kimi` session, `--model` takes
  one of the aliases kimi's config declares, and reopening resumes the place's
  exact session (`-S <id>`, never `-c`, which would pick up a removed place's
  conversation when the name is reused). Its state comes from kimi's own event
  log: busy, waiting (on an approval, a question, or its folder-trust prompt)
  and done all read the same in `place_status`, `wait` and `doctor --kimi`.
  kimi takes no prompt on its command line, so the brief's opener is typed
  into kimi once it sits at an empty prompt, never into a half-typed one or
  over a prompt, and is confirmed from kimi's log; if that cannot happen
  within ten minutes it gives up and says so (`doctor --kimi`, and the lane's
  `place_status` row). `send` types into a kimi lane and reports whether kimi
  took the message or queued it behind a running turn. kimi asks to trust
  every new place; `worktrees trust kimi` lets this repository's lanes start
  trusted, for that launch only. `worktrees mcp --install --ai kimi` gives kimi
  lanes the worktrees tools: worktrees writes them, with the worktrees skill
  and rule, into the place's own `.kimi-code/`, keeps those files out of git
  (lines in the repository's `.git/info/exclude`, removed again once no place
  has any), and never touches kimi's own configuration or a `.kimi-code/` file
  the repository already has — a launch says when one of yours sits where
  those lines would hide it from git. A per-place MCP server of your own
  belongs in the repository's `.mcp.json` or kimi's own `mcp.json`: the place's
  `.kimi-code/mcp.json` is rewritten at every launch. In the app, the new-worktree dialog offers Kimi
  with kimi's own model list, and a kimi lane's row gets its mark and the busy,
  waiting and finished dots. **Settings → Kimi** shows which kimi a lane gets,
  connects or disconnects the Worktrees tools (with or without create and
  close), lists kimi's models and picks the one to preselect, and allows or
  revokes repos whose lanes start trusted. Until the tools are connected,
  the suggestions button offers it once. Kimi's plan usage joins the meter
  beside Claude's and Codex's — its 5-hour and monthly windows, read through
  kimi itself (its own local `kimi web`, started for one request at most every
  two minutes and ended again; worktrees never reads kimi's sign-in) — and a
  nearly spent 5-hour (or 7-day) kimi window holds a kimi launch the way it
  does for Claude and Codex (`--force` / Launch anyway); the monthly windows
  are shown, never used to hold a launch. `worktrees doctor --kimi` shows the windows
  too. Settings → Usage can turn it off.

### Fixed
- **`app/scripts/sandbox.sh --app` starts again under `nvm use`.** It launched
  `tauri dev` without the `beforeDevCommand` override `make dev-app` carries, so
  tauri.conf.json's bare `pnpm` failed wherever `nvm use` had taken pnpm off
  `PATH`. It now runs `corepack pnpm dev`, and also exports
  `WORKTREES_SERVE_BIN`, so the sandbox app starts this branch's `serve`.
- **Opening the app no longer sets what Codex and pi may do.** Settings →
  Codex → Permissions and Settings → pi → Project trust were sent to the
  backend every time the app loaded, from the window's own saved settings, so
  whichever window loaded last decided them for every lane. With one engine
  serving several windows or devices, opening a stale one was enough to widen
  Codex to Full access everywhere. Both now live on this machine, in
  `host-policy.json` beside the app's settings, and change only when you click
  them in Settings; the panels show the machine's value. A value you had
  chosen is carried over once, the first time the new version starts, and
  the app's settings file keeps a copy of what you last picked, so going back
  to an earlier version keeps your choice instead of resetting Codex to
  Auto-review. The
  CLI and lanes started over MCP still follow `$WORKTREES_CODEX_PERMISSIONS`,
  `$WORKTREES_PI_PROJECT_TRUST` and your config, as before. If you never
  chose a value in the app, lanes the app starts now follow those too, rather
  than the default the window used to push: check `codex_permissions` in
  your config if it says `full`.
- **Reloading the window no longer briefly turns terminal scrollback saving
  back on.** With "Keep each tab's output between restarts" (or "Give each tab
  its own command history") switched off, a reload sent the defaults — both on
  — to the backend before your settings had loaded, and if the 15-second save
  landed in that gap, open dock tabs had their output written to disk anyway. The switches now reach the backend only
  once your settings have loaded, and a refusal shows an error rather than
  being dropped.
- **"Write .worktrees.toml" in Project settings now writes the file.** In a
  repo with nothing to suggest — no gitignored credential file, no ports, no
  compose — the button greyed out, came back, and nothing appeared: `init`
  treated "nothing to configure" as a reason to write nothing at all, and
  reported success. That is the exact repo the button exists for, and the
  panel already promises "a documented template that changes no behaviour
  until you fill it in". `worktrees init -y` now writes that template too
  (the same all-comments file `--print` has always emitted, which `doctor`
  reads back clean). Without `-y` nothing changes, except that the message
  now says how to ask for the template anyway.
- **The Claude and Codex usage readers log again.** Since v0.35.0
  the app's builder called `.setup()` twice, and tauri keeps only the LAST
  closure, so the one that hands core its log sink never ran: every line those
  readers wrote was dropped without a trace. They run in `worktrees serve`
  now and write to `serve.log`; the app has one `.setup`, and
  `app/scripts/api-boundary-check.mjs` fails if a second appears.
- **A branch, base or place name that begins with `-` is no longer read as a
  flag by the app's commands.** They handed what the app sent straight to the
  CLI's argument parsers, so a base of `--no-fetch` turned the fetch off,
  `--brief=…` planted a brief the new agent opened on, and relink's place name
  `--all` relinked every place, `--force` included — and `worktrees serve`
  will put any client's strings there. Such names are now refused, with the
  reason, before anything runs. A new branch is held to git's own rule
  (`git check-ref-format --branch`), so `feat x` is refused up front and the
  new-worktree form comes back with what you typed. Behind that, every value
  rides after a `--`, and the git calls that carry one end their own options
  too: `switch`'s fetch of a new branch's base would otherwise have RUN a base
  of `--upload-pack=<cmd>`. One narrowing: a place whose name contains `..`
  (only `--name` can make one) can no longer be opened, switched, closed or
  removed from the app — the MCP tools have always refused it.
- **The Claude usage meter no longer puts your Claude login token where other
  programs can read it.** To fetch the usage bars, worktrees passed Claude
  Code's OAuth access token to `curl` as a command-line argument, and any
  process on the Mac can list those (`ps`) while the request runs. The token
  now goes to `curl` on its standard input, which `ps` does not show. The
  meter itself works as before.
- **A cloned repository can no longer make worktrees overwrite files outside
  it.** Several saves wrote a temporary file under a fixed or guessable name
  first: `.worktrees.places.json.tmp`, `.worktrees.toml.tmp`, a
  `.worktree.env` temp named after the process id, and `.<file>.wt-tmp` beside
  a file saved in the dock editor. A repository could commit a symlink under
  that name, and the write went through it. Any file you can write, such as
  `~/.zshrc` or `~/.ssh/authorized_keys`, could be replaced with worktrees'
  own data. In the app that needed no click, because the place list is
  rewritten whenever Claude finishes a turn. A plain `worktrees new` did it in a
  repository that declares ports. A dock-editor save copied the edited file's
  own text and mode, exec bit included. The brief had the same hole: a
  committed `.planning/brief.md` link made `new --brief` (and
  `create_worktree` with a brief) write the brief through it. Temporary files
  now get a random name and are only ever created fresh, never opened through
  a link or over an existing file. A link at the brief's path is replaced
  instead of followed, and a `.planning` that is itself a link is refused.
- **A message the window logs is one line of the log, and a long one is no
  longer lost.** A newline in it started a line of its own with no
  timestamp, so a stack trace spread over several lines and anything sent
  through `log_event` could write a line that looked like the app's own,
  which matters once `worktrees serve` takes that command from any client it
  has authenticated. Line breaks, other control characters and the bidi
  overrides are now written as visible escapes (`\n`, `\x1b`, `\u{202e}`).
  And a message over 4000 bytes whose cut fell inside a character panicked
  the logger instead of being written. A panic is written the same way: one
  `[panic]` line with where it happened and what it said, where its message
  used to follow on lines of its own. Two lines written at the same moment
  no longer tear into each other: each goes to the file in one write.
  `app.log` is now readable only by you (0600, its rotated copy too); every
  account on the machine could read it, with your PATH and the places you
  opened in it.
- **A terminal pane attaches only to its own session.** The pane named its
  session to tmux, which matches a name as a PREFIX, so a pane opened in the
  seconds after a session ended and before the app noticed (switching to that
  place, say) could land on another session whose name began with it —
  another place's agent, and the keys typed with it. It now attaches to that
  name exactly, and a session that is gone shows as an error in the pane
  naming it, instead of tmux's own "can't find session".

## [0.42.0] - 2026-10-15

### Added
- **`worktrees rules apply`: the worktrees way of working, written into a
  repository.** Sessions worktrees launches already learn places and lanes;
  a `claude` started by hand, or a teammate's, did not. Apply writes a short
  managed section at the end of AGENTS.md — places, spinning up a lane with a
  brief, which MCP tool to use when, planning, finishing and close-out — plus
  the `close-out` skill (now shipped with worktrees; `worktrees guide
  --close-out` prints it) and a `.claude/close-out.md` that is the repo's to
  edit. It is committed on a local `agent-instructions` branch, with the
  AGENTS.md layout fix if the repo needs it; nothing is pushed unless you add
  `--push`. `worktrees rules status` says whether the section is current,
  outdated or edited by hand; a re-apply updates it in place and never touches
  text outside its markers or a close-out skill worktrees did not write. MCP
  gains `rules_status` and, on a `--mutations` server, `apply_rules`, which
  never pushes. See ADR 0002. In the app, Project settings has a **Worktrees
  rules** section beside Agent setup, and a project without them shows one
  suggestion in its To do list (it never adds to the project's count).
- **`worktrees run --slot gate -- <cmd>`: machine-wide slots for heavy jobs.**
  A gate, build or full test run wrapped this way waits until one of the
  machine's slots is free (two by default), runs, and frees the slot when it
  ends — on exit, crash or `kill -9` alike — so seven lanes asked to "keep
  going" at once no longer start seven monorepo gates at once. Slots are shared
  across every project on the machine. A waiting job says who holds the slot
  (`waiting for slot gate (2/2 held by valleos:photo-order 3m12s, …)`), and
  `worktrees slots` lists holders and waiters. Capacity is yours to set in
  `config.toml` (`[slots] gate = 2`, `default = 2`); a repository cannot set
  it. MCP `place_status` shows a place's held or awaited slot, and the agent
  guidance now tells every lane to run its gates this way and to nudge or
  launch lanes at most three at a time.
- **A launch is refused when the machine already runs too many agents, or is
  short of memory.** Every agent session costs about a gigabyte before it does
  any work, and a Mac with ~35 of them locked up. A new launch now counts the
  live agent sessions on the whole machine — every project, plus Claude
  sessions started outside tmux — and refuses at half your RAM in GB (18 on a
  36 GB Mac), or when less than 20% of memory is free. Like the plan-usage
  check, the place and its brief are still created and only the agent waits:
  `worktrees open <slug> --force`, the app's "Launch anyway", or MCP
  `force: true` starts it anyway, and the refusal names the sessions it
  counted. Launches from different processes now take turns, so eight
  started at once count each other. Set your own numbers under `[limits]` in
  `config.toml` (`max_live_agents`, `max_live = { claude = 12 }`,
  `min_free_memory_pct`, `max_swap_used_pct`; 0 turns one off); a repository
  cannot set them.
- **"Ask (main)" in the Plan tab.** On a place with a plan or a brief, the
  dock header's new button puts a fixed prompt at `(main)`'s agent asking the
  orchestrator to read where this place actually is and bring its own plan
  and this place's brief up to date, then tell the place's agent what
  changed. The app switches to `(main)` and nothing is sent until you press
  Enter there. It refuses rather than paste when `(main)` already has unsent
  text at its prompt or is asking you something, and says so when `(main)`
  has no agent running.
- **The reference panels can sit on the left, beside Places, with the agent
  on the right.** Settings → Navigation → Layout replaces "Sides" with four
  layouts drawn as tiles: Classic, Agent right (Places and the reference
  panels on the left, the agent at the window's right edge), Mirrored, and
  Agent left. When Places and the reference panels share an edge their two
  rails become one, and the agent gets that rail's width back. Applies to all
  places; widths, ⌘B and ⌘J are unchanged, and a mirrored install keeps the
  layout it had. Notices and Undo now appear at the agent's bottom-left in
  every layout, so they no longer cover a panel's terminal prompt.
- **The Terminal can sit below the reference panel.** Settings → Navigation
  → Terminal → "Below the reference panel" keeps your shells on screen under
  Files, Docs or Plan — the same shells as the Terminal tab, not new ones.
  Drag the line between the two to resize (the split is applied when you let
  go, so the shell redraws once); ⌘J hides both; the Terminal icon and ⌘T
  bring the column back with the shells below. In a window too short for both
  halves the Terminal is a tab again until there is room.
- **Drag to arrange.** Places, the reference panels, the agent and the
  Terminal below the panel each have a grip in their header: drag it and the
  window shows where it can go; drop, and it moves once — nothing resizes
  while you drag. Esc cancels. Clicking the grip (or Enter on it) opens the
  same choices as a menu. Every move has an Undo, and Settings → Navigation →
  Layout has Reset layout.

### Changed
- **⌘J in a window too narrow for the reference panels says so** instead of
  doing nothing, and names the way out (widen the window, or unpin Places).
- **`worktrees agent-setup fix` commits locally and pushes nothing unless you
  add `--push`**, the same rule as `rules apply`; `--push` pushes the branch
  and opens the PR as it used to. The app's Fix follows the same rule: pushing
  and opening the PR is a checkbox beside it.

### Fixed
- **Setting a project's planning to full now writes `/.planning/` to
  `.git/info/exclude` at once**, as Settings → Planning always said it did.
  Until now only `worktrees new` wrote it, so (main)'s own session could
  create `.planning/orchestrator/` untracked and unignored before any place
  existed, ready for a `git add -A` to commit. `worktrees plan level full`,
  the app's Planning control, and turning full on for all projects
  (`worktrees plan default full`, which checks every project it makes full)
  all write it now and say what happened — or that git already ignores
  `.planning/`, or why it could not. A project set to full before this
  release is healed the next time a session launches in it.
- A rendered document in the Files tab no longer jumps back to its top while
  you read it. A refresh could catch the file mid-write (an agent saving it)
  and draw a stub for a moment, which pulled the view to the top, and the
  whole file then came back there. The viewer now keeps the paragraph you were
  reading in place across refreshes — including an edit above it — and the
  Files and Plan tabs return to where you were after switching tabs, views or
  places and back.

## [0.41.0] - 2026-10-12

### Removed
- **Automations** (added in v0.29.0) are gone: the app's Automations dock tab,
  the `worktrees automations` / `auto` verbs, and the MCP tools
  `list_automations`, `get_automation`, `upsert_automation`,
  `delete_automation`, `run_automation`, `list_runs`, `get_run` and
  `apply_proposal`. They were not useful enough to justify how confusing they
  were; the design stays in `docs/proposals/automations.md` for a later
  revisit. Nothing of yours is deleted, it is just no longer read:
  definitions stay in `<repo>/.worktrees.automations.json`, and the run ledger
  (reports, findings, transcripts) stays under
  `~/.local/state/worktrees/runs/` (`$XDG_STATE_HOME/worktrees/runs/` if you
  set it). No schedule ever ran, so there is no launchd or cron entry to
  clean up. A dock that was left on Automations opens on Files. An agent
  session started before you upgrade keeps its old `worktrees mcp` and may
  still list the tools until it is restarted.

### Added
- **Worktrees can own a project's planning, opt-in** (phase 1 of
  `docs/proposals/owned-planning.md`; the app's side follows). Each project
  is **off** (today's behaviour, unchanged), **show only** (the Plan tab and
  MCP show your own planning files at a path you choose, read-only, no hooks)
  or **full**. At full, `worktrees new` writes `.planning/.active_plan` and an
  empty `.planning/<slug>/` for the session's plan, the plan resolves without
  the "newest folder" guess that let a copied goals file take over a lane's
  Plan tab, and `/.planning/` is added to `.git/info/exclude` if git does not
  already ignore it. Nothing is ever turned on by a repo: the choice lives in
  `~/.config/worktrees` (`worktrees plan default`, `worktrees plan level`).
  Full is refused for a repo whose `.planning/` holds committed files, and
  every `new` warns when it does.
- **`worktrees plan resolve [--json]` and `worktrees plan hook session|prompt`.**
  `resolve` says how this place's plan resolves, through the same function
  as the Plan tab, and its JSON stamps the CLI's version. `hook` is the
  Claude SessionStart/UserPromptSubmit hook: at full it prints the plan's
  path, current phase, open items and recent progress (the prompt hook only
  when they changed), framed as data, and prints nothing at any other level
  — re-checked on every call, so turning planning off silences running
  sessions on their next prompt.
- **The app side of owned planning.** Updating offers it once ("Let Worktrees
  keep your agents' plans"), which opens the new **Settings → Planning**: how
  it works, what it changes in a repo (one local `info/exclude` line) and what
  it never touches, your default (on for all projects, or choose per project),
  and every project's level — off, show only with a path (read in each place
  or from main's copy) or full. New project, Add existing and Clone ask too;
  Add existing pre-sets full when the repo's `.worktrees.toml` has a `[plan]`
  section, and Clone offers it after the clone. The Plan tab says how the plan
  resolved ("active plan: …", "no plan yet — the session writes it in …",
  "main's copy of …") for projects that opted in, and warns when your
  worktrees CLI and the app are on different releases. At full, Claude
  sessions Worktrees launches get the plan at start and whenever it changes,
  through a second plugin that does not depend on agent guidance being on.
- MCP `place_status.plan` gains `level`, `topic`, `plan_scope` and `reason`,
  and `how_resolved` gains `pending`, `invalid_pointer` and `show_path` —
  only on projects that opted in.
- **Project settings… has a Planning section.** Right-click a project to see
  and change its planning level there — the same control, path field and
  refusal as Settings → Planning's row, with what is in effect and why
  ("inherits your default: off"). A change in either place shows in the
  other at once.

## [0.40.1] - 2026-10-08

### Fixed
- **A busy tmux server can no longer be replaced by a second one.** When a
  tmux command that is allowed to start a server — an attach from a terminal
  or the app, or creating a session — found the server's socket refused or
  missing, tmux removed the socket and started a NEW server. The old one kept
  running with every session in it, unreachable, and the app then relaunched
  agents that were still alive. Every tmux call worktrees makes except creating
  a session now passes `-N` ("do not start the server", tmux 3.2 or later), so
  it fails instead; creating a session first waits up to a second for a server
  that is refusing connections. Older tmux behaves as before. If it already
  happened to you, `kill -USR1 <pid>` on the OLD server makes it recreate its
  socket (that takes the path back from the new one).
- **A remote that uses an SSH host alias now opens the right page.** With
  several GitHub accounts, `~/.ssh/config` usually names a `Host` like
  `github.com-work` whose `HostName` is github.com, and the remote reads
  `git@github.com-work:owner/repo.git`. The app took the alias for the host:
  the header's remote link pointed at `https://github.com-work/…`, and Pull
  requests treated the project as not on GitHub. The host is now resolved the
  way ssh resolves it (`ssh -G`, which reads your config and connects to
  nothing), so an alias to github.com, to an Enterprise host or to GitLab
  lands on that host. Remotes without a `git@` user (`host:owner/repo`) are
  recognised too. If ssh cannot answer, the host is used as written, as before.

## [0.40.0] - 2026-10-07

### Added
- **Pull requests, for projects on GitHub.** A place whose branch has a PR
  shows it in the header — a dot, `#451` and one word (ready, checking, CI
  failing, conflicts, changes requested, draft, merged) — and a click opens it
  on GitHub. A merged PR stays on its place until you remove the place: this
  repo squash-merges, and git cannot see that a squashed branch landed. A new
  Pull requests tab in the dock lists the project's PRs, the current place's
  pinned on top, then the ones in a place, the ones with none, and recent
  merges; its icon counts the open ones, and turns red to count the ones that
  need you. Read through the GitHub CLI (`gh`), for the selected project only,
  while the window is visible — and only read: the app never comments,
  merges or opens a PR. Without `gh`, or signed out, the tab shows the command
  to run, with a Copy button. Projects not on GitHub look exactly as before.
  Settings → Behavior → Pull requests turns it all off, `gh` calls included.
- **File paths in a rendered document are links.** In the Files tab's
  markdown preview and the Plan tab, a path that names a real file in the
  project — `app/src/App.tsx` in prose, or in backticks — opens it in the
  Files tab with a click, and `path:42` opens it at that line, just as
  ⌘-click does in a terminal. A bare name in backticks (`quota.rs`) works
  too: if several files share it, the click asks which. Only what exists
  becomes a link, judged by the same rules as the terminal's; anything else
  is left exactly as it was. Code blocks and existing links are left alone.

### Fixed
- **A file opened from a session or by Claude now shows in the Files tree.**
  ⌘-clicking a path in a terminal, or a document Claude put on screen with
  `show_doc`, opened the file in the viewer but left the tree as it was —
  folders shut, the row nowhere to be seen. The tree now reveals whatever the
  viewer shows, the way VS Code does: every folder on the way opens, the row is
  highlighted and scrolled into view. That includes Back/Forward, the file a
  place reopens on, and opening the same file again. A file the tree does not
  list (outside the place, or gitignored while those are hidden) is simply
  left unrevealed.
- **Codex stays in its own place.** Reopening a place resumes that place's own
  conversation by exact id, never `resume --last`. Two paths led out of the
  place and both are closed. `--last` filters threads by
  `repository_cwd_filter`, which matches the primary checkout **and every
  linked worktree**, then takes the most recently UPDATED one — so a sibling
  place you were typing in, or `(main)`, could be resumed instead. And the
  check that decided whether there was anything to resume counted *any*
  rollout with a matching cwd, auto-review and scripted ones included, so a
  place whose only rollout was a guardian run passed the check and then
  resumed somebody else's session. A place with no conversation of its own now
  starts fresh.
## [0.39.0] - 2026-10-06

### Added
- **The + on a project row is always visible, and ⌘N makes a new worktree.**
  The new-worktree button used to appear only when you hovered the row; now it
  is always there (the other row actions still reveal on hover, and on keyboard
  focus). ⌘N opens New worktree for the project of the selected place; from Home
  with several projects the dialog carries a project picker, with one project it
  opens straight onto it, and with none it offers Add project.
- **Pick your editor from the ones you have.** Settings → Commands now lists
  the editors installed on this Mac — Visual Studio Code, Cursor, Zed,
  Windsurf, Sublime Text, Nova, BBEdit, TextMate, Xcode, Android Studio and
  the JetBrains IDEs (Toolbox installs included) — plus their command-line
  launchers when they are on your PATH. Choosing one sets the editor command;
  "Custom…" keeps the free-text field, and a command that matches nothing on
  the list shows as Custom.

### Fixed
- **An editor or terminal command that fails now says so.** "Editor" in the
  Files dock, ⌘E, "Open in editor" and "Open in terminal app" ran the command
  from Settings → Commands and never looked at the result, so with the default
  `code` and no VS Code installed the button did nothing at all. A command that
  exits with an error within about a second and a half is now reported —
  "Editor command `code` was not found — choose an installed editor in
  Settings → Commands", or the error the command printed. One that is still running at
  that point (`code --wait`, a terminal that stays open) counts as launched.

## [0.38.0] - 2026-10-04

### Added
- **You decide when a nearly spent plan stops an agent from starting.** The
  check that refuses to start Claude or Codex on a nearly spent plan window
  can now be turned off, or given your own threshold for the weekly window,
  in Settings → Behavior → Plan limits (or `[quota]` in
  `~/.config/worktrees/config.toml`: `gate = false`, `weekly_warn_pct = 90`).
  With a threshold set, the weekly window is refused at that percentage
  whatever the provider grades it, and the 5-hour window still uses the
  provider's own warning. Untouched, nothing changes. It applies to every
  launch, from the app, the CLI and agents' `create_worktree`, from the next
  launch on, with no restart. A refusal now says which rule stopped it and
  where to change it. A repository's `.worktrees.toml` cannot set it.

### Fixed
- **An agent opening a place no longer takes over your terminal view.** `worktrees new`/`open` now attach or switch tmux clients only when run from an interactive terminal; from an agent's shell (no tty) they print the detached line instead of switching the app's own client to the new lane.
- **Settings no longer break a `config.toml` kept in your dotfiles.** When the
  app saved a setting into `~/.config/worktrees/config.toml` (Other projects,
  pi's per-repo trust, and now Plan limits), it replaced a symlinked file with
  a plain copy, leaving your dotfiles copy unchanged, and a file you had made
  private (mode 600) came back readable by everyone. The setting is now
  written through the link to the real file, and the file keeps its
  permissions.

## [0.37.0] - 2026-10-03

### Added
- **Clone from URL… adds a project straight from a git URL.** It sits in the
  nav's add menu beside New project… and Add existing…. Paste any git URL
  (`https://…`, `git@host:owner/repo.git`, `ssh://…`) or GitHub's
  `owner/repo` shorthand. The dialog previews the folder it will create,
  streams git's progress, and Cancel stops the clone and removes the partial
  folder (only the folder that clone created). The finished clone is added
  and selected. An existing folder is refused. Nothing runs that the
  repository declares: no hooks, no install, and submodules are not fetched
  (you are told when there are some). git never waits on a prompt nobody can
  see: terminal prompts are off and ssh runs in batch mode, while your ssh
  config, agent and credential helpers still apply. A failure says which kind
  it is: authentication, not found, an unknown ssh host key, or the network.
  New project… and Clone from URL… now remember the folder you last used, as
  one shared answer. The CLI has the same thing:
  `worktrees clone <url> [--into <dir>] [--name <folder>]` clones and
  registers the project, and Ctrl-C cleans up like Cancel.
- **The place header names its project.** `worktrees / clone-project` now reads
  to the left of the place name, so a lane says which project it belongs to. It
  is the nav's own project name (the full path is its tooltip), dimmer than the
  place, and the first thing to ellipsise in a narrow window. `(main)` named
  after its project shows the name once.

### Fixed
- **A stale rename box no longer lingers in the place header.** The name editor
  and the branch switcher shared one React key, so after Enter or Esc on a
  rename the empty input stayed beside the name. The branch switcher now has its
  own key, and `identity-keys-check.mjs` guards it.
- **Clone from URL… hardening.** A clone that fails after a long transfer now
  reports the real reason (authentication, not found, …), not a generic
  failure that quotes a progress line. A URL that carries credentials
  (`https://user:TOKEN@host/…`) is no longer written to the app log or
  printed by `worktrees clone`. An upper-case scheme such as `HTTPS://` now
  clones. git itself is told to allow only the https, http, ssh, git and file
  transports. Quitting the app mid-clone cancels the clone and removes its
  partial folder.
- **A long Codex turn no longer reads as idle.** The turn's state came from
  the last 256 KiB of its rollout, and a turn whose tool output ran past that
  lost its `task_started`: `place_status` said `idle` and the nav showed no dot
  while the pane said "Working (7m…)". The newest turn boundary is now found
  anywhere in the file, by a backward scan of just the bytes each poll added,
  so a previous turn's cached "done" can no longer stand in for a turn that
  started since.

## [0.36.1] - 2026-10-03

### Changed
- **`worktrees new` and `worktrees open` open a single pane by default.** The
  agent gets the whole width; there is no spare shell beside it unless you ask
  with the new `--spare` flag. That pane is also where `new` ran your
  dependency install, so without `--spare` the detected command (`pnpm
  install`, …) is printed as a `then:` hint instead of being run — pass
  `--spare` to get the old split and auto-install back. `--no-spare` is still
  accepted and now matches the default; given together, the last of the two
  wins. The app and MCP `create_worktree` were already single-pane, and
  `create_worktree`'s `spare: true` still splits. The `worktrees` skill now
  tells agents to start a lane from the CLI with `--no-attach`. `--spare`
  shapes a session only when it creates one: `open --spare` on a session that
  is already up keeps its panes, and now says so instead of only "reusing it".

### Fixed
- **The wheel scrolls a Codex lane.** Codex 0.15x draws its TUI on the
  terminal's alternate screen and never asks for the mouse, so tmux kept no
  history and the wheel could only send ↑/↓, which Codex reads as prompt
  history. Codex is now launched with `--no-alt-screen`, fresh and resumed:
  its transcript lands in tmux history and the wheel scrolls it the way it
  scrolls pi, and a resize re-flows it without duplicating anything. An AI
  command that already passes the flag does not get it twice. A Codex lane
  that is already running keeps the old behaviour until it is relaunched.
  Needs codex-cli 0.81.0 or later, the first release with the flag.

## [0.36.0] - 2026-10-02

### Added
- **You can edit the `worktrees` skill your agents are given.** Settings →
  Agent guidance → What agents are told now has **Edit…**: your text is saved
  to `~/.config/worktrees/guidance/SKILL.md` and every Claude and pi session
  launched afterwards gets it (one already running keeps what it started
  with). **Reset to default** goes back. The one-line rule stays fixed — it is
  also the MCP server's instructions. A broken edit (no frontmatter, a lost
  `name: worktrees`) is refused on save and, if made by hand, never handed to
  an agent: they get the default and Settings says why.
- **When an update changes the default skill you edited, you are told.**
  "The default agent guidance changed" appears with the other suggestions, and
  Settings shows the new default against the one you started from, against your
  version, or your own changes — then **Keep mine**, **Use the new default**, or
  **Merge into the editor…**, which replays your changes onto the new default
  for you to check and save. Your agents keep your version until you choose. If
  you never edited it, the new default simply applies.
- `worktrees guide` prints the skill agents actually get; `worktrees guide
  --default` prints the one this build ships, and `--status` says which.
- **The app now checks for a new release every hour, not just at launch.**
  An app left open for a week used to hear nothing of a release made on day
  two. It checks hourly while the window is visible (a check that comes due
  while it is hidden waits, and runs the moment you come back), retries sooner
  and then backs off when it cannot reach GitHub (5, 10, 20, 40 minutes, then
  hourly), and never runs two checks at once. A check that cannot reach GitHub
  keeps the last release it saw, so the gear's dot does not blink out while you
  are offline. Settings → Updates → **Check for updates automatically** turns
  it off; the manual check is unchanged.
- **A bubble beside the gear says when a release is out.** It points at the
  gear (bottom-left, or bottom-right with Places mirrored), names the release
  and the app/CLI versions you are on, and offers **Update…** (opens Settings →
  Updates) and **What's new** (the release page). It shows once per version:
  closing it, pressing Update…, or opening Settings → Updates any other way
  retires it for that release, and a newer release brings it back. The dot
  on the gear stays until you update, and it is the only mark on the gear.
  The bubble is not a dialog, so Escape still goes to the terminal, and it does
  not take focus. A CLI that is not installed lights the dot but is not news,
  so it gets no bubble.
- **Back and forward, like a browser.** ‹ › at the start of the place
  header (top-left on Home) walk back through what you were looking at: the
  place, the dock's tab, the file open in it and the line a ⌘-click or an
  agent's `show_doc` put you on, and which shell tab was in front. ⌘[ / ⌘]
  work everywhere. ⌘← / ⌘→ do the same, the terminal included (they did
  nothing there before), except in a text field, where they still move to the
  start / end of the line. Mouse buttons 4 / 5 work, and right-clicking ‹ or
  › lists where each one goes. A place that has been removed is skipped; a
  file that is gone lands you on that place's Files tab with a note saying so.
  Opening or closing the dock (⌘J) is not a step, and quick clicks within
  0.6 s count as one.

### Fixed
- **pi typed into a place's own session is pi, not Claude.** tmux names only
  the interpreter, `node`, and a `node` pane outside an agent sidecar was read
  as Claude — so a pi started by hand in a place's pane had no nav dot,
  `place_status` answered `none` mid-turn, `wait until: idle` returned at
  once, `send` refused, and `open --ai pi` would have started a second pi on
  the same place. The pane snapshot now asks `ps` for each such pane's
  foreground process (pi names itself there): one call over just those
  panes' ttys, and only when a pane needs it — never for a sidecar, whose
  name already says whose it is. Every
  reader takes the answer from that one snapshot, the same way Codex in a
  place's own session always has been.
- **`place_status` and `wait` say `unknown` rather than `none` when something
  nobody reports on runs in a place's own session.** "No agent there" was a
  guess, and an orchestrator acts on it. Both now come from one derivation:
  `agent_state` and `activity.state` read `unknown`, `activity.reason` says
  what is running and why it cannot be vouched for, and `wait until: idle`
  keeps waiting until that program exits.
  This applies to any program, not only an agent typed into a pane: a place
  whose agent has exited while its own session still runs something else
  (`vim`, `pnpm dev` in a split pane) used to answer `none`, and now answers
  `unknown`. `wait until: idle` on it runs to its timeout instead of
  returning at once.
- **The agent guidance says to start an agent only through a launch**
  (`create_worktree`, `worktrees new|open --ai`), never by typing one into a
  place's pane — with what goes missing when you do — and what `unknown`
  means. The app offers the updated guidance again.

## [0.35.0] - 2026-10-01

### Added
- **An agent is no longer started on a plan window that is nearly spent.**
  Eight lanes were once opened in parallel on a Plus plan and the five-hour
  window was gone in fifteen minutes; nothing in the tool had an opinion. Now
  each harness asks its own provider how much of the window is left before a
  session is created, and refuses the LAUNCH when the provider's own grade says
  warning — naming the window, the percentage and when it resets. The worktree,
  the branch and the brief are created either way, so the handoff survives the
  wait and nothing is re-typed; `--force` (the app: **Launch anyway**; MCP:
  `force: true`) launches regardless, and `worktrees open <slug> --force` is the
  retry it prints. It fails open on every unknown, and `WORKTREES_USAGE_PROBE=off`
  switches the gate off (the app's usage meter keeps reading). It is deliberately **not** a burst limiter:
  lanes bill after their first turns, so a simultaneous fan-out is still
  admitted — the gate stops the NEXT one.
- **`create_worktree` takes `force`.** The same single override, for an agent
  that has relayed the refusal and been asked by the user to go ahead. A refused
  launch now answers MCP callers with the tool to retry with, rather than a CLI
  flag they cannot run.
- **Lanes are launched knowing how to work in places.** In a worktrees-managed
  repo, every Claude, pi and Codex launch now gets the places rule and a
  `worktrees` skill (lanes, briefs, messaging, finishing, what never to
  touch). The text ships inside the binary, and nothing is written to any
  agent's own config:
  - Claude loads it as a plugin (`--plugin-dir`);
  - pi gets `--skill` plus the rule through `--append-system-prompt`;
  - Codex gets the rule as `developer_instructions` — but only when you have
    not set your own. `-c` would replace yours, so worktrees asks Codex first
    (`codex debug prompt-input`, no model call), and otherwise leaves it out.
    It asks only when Codex launches, with your MCP servers switched off for
    the question, and remembers the answer until your Codex config changes.
    `worktrees doctor` says when it was left out.
- **An optional guard for Claude, off by default.** Switched on in
  `~/.config/worktrees/agent-guidance.json` (`"guard": true`), the same
  plugin adds a hook that refuses `git worktree add` anywhere and a new
  branch in `(main)`, and says to use a place instead. Switching it off takes
  effect on the very next command. A lane moving its own
  place to another branch is never refused.
- **Settings → Agent guidance.** A new section shows what agents are told,
  what each installed agent gets (or why Codex does not), and the two
  switches: guidance at launch, and the Claude guard (which needs a
  worktrees CLI that has it on your PATH — the section says when it does not).
  After this update the
  dock rail's offers button lists "Your agents now learn to work in places"
  and links there; it asks again only when the guidance itself changes.
- **`worktrees guide`** prints what agents are told: the skill, `--rules` for
  the one-line rule, `--status [--json]` for what each installed agent gets.
  `WORKTREES_AGENT_GUIDANCE=off`, or `"enabled": false` in the same file,
  turns per-launch delivery off.

- **`worktrees projects`: the registered projects, from the command line.**
  `ls` (`--json`), `add [<dir>]`, `rm`, `rename` and `private` work anywhere,
  no repository needed. Each project has a NAME, unique among your projects
  and seeded from the repo's own prefix (two clones of one repo become
  `app` and `app-2`). Names and `private` are groundwork for agents reaching
  places in other projects, which is not switched on yet. `worktrees doctor`
  now warns when one registered project sits inside another.
- **"Open ops.rs at 1022" lands on the line.** The MCP `show_doc` tool takes
  an optional `line` (and `col`), and `worktrees show` takes `--line N` or the
  `file:42:7` form compilers and agents print. Its description now covers any
  file the user asks to open, see or look at, not only documents, and asks
  agents to prefer it to printing the file while the user is in the app. A
  relative path now means the file in the asking agent's own place, falling
  back to the repository root. The `worktrees` skill says so too. An app
  older than this opens the file at the top.

- **⌘-click a file path in the terminal to open it.** Paths that agents and
  shells print — `src/foo.ts:42:7`, `app/src/App.tsx`, `/abs/path`,
  `~/notes.md`, `src/a.ts(42,7)`, `File "x.py", line 88` — are underlined on
  hover in the place's terminal and in the dock's shells, and ⌘-click opens
  the file in the dock's viewer at that line (opening the dock if it was
  closed). Only a path that exists as a file inside one of your projects gets
  a link; relative paths resolve against the directory the terminal is in
  right now (after a `cd app`, `src/lib.rs` means `app/src/lib.rs`), then the
  place. A name with no extension and at most one `/` (`Makefile`,
  `bin/worktrees`) is not linked, so prose like `and/or` never is; `./Makefile`
  or a deeper path is. Right-click a link for **Open in viewer**, **Reveal in
  Finder**, **Copy path** and **Copy relative path**; a right-click anywhere
  else is unchanged. A plain click still focuses, selects and goes to Claude
  as before, and neither the ⌘-click nor the right-click on a link is passed
  to Claude.
- **The file viewer can open at a line.** A ⌘-clicked path, or an agent's
  `show_doc` with a `line`, shows the file's source with that line marked and
  scrolled into view, even for markdown or while the diff is on. Choosing
  Preview, Source or Diff dismisses the mark. Leaving the place and coming
  back keeps it, like the open file.

- **Agents can see, and message, places in your other projects — off until
  you turn it on.** With `cross_project = "read"` in
  `~/.config/worktrees/config.toml`, a session's worktrees MCP server gains
  `list_projects` (every registered project's places, by name) and accepts
  `<project>:<slug>` in `place_status`, `wait` and `report`, so an
  orchestrator in one repo can see a lane in another and message its agent.
  A message to another project is filed in THAT repository's log, signed
  `<this project>:<place>`, and the reply comes back the same way, threaded.
  Below `full`, nothing an agent gets about another project carries a path.
  Projects are named by the registry (`worktrees projects`), never by
  anything a repo sets. Nothing else writes across projects: `send`, notes,
  pins and the rest refuse a place in another project by name. A private project shows as its name only and
  cannot be addressed; a private or unregistered repo reaches nothing, and
  neither does an automation run. A profile can narrow the setting
  (`worktrees_mcp_cross_project: "off"`). Sessions pick it up when they
  start. `doctor` warns when two registered projects share a session prefix.

- **Settings → Agent guidance → Other projects.** Turn cross-project reach
  off, to Read or to Full, and mark any registered project private. An
  after-update suggestion offers it once you have two or more registered
  projects. Running sessions keep the reach they started with. The worktrees
  skill gains an "Across projects" section, so the agent-guidance suggestion
  appears once more.
- **Drag a place from another project into any agent.** Dropping a place onto
  a session's terminal used to work only for a place in the same project, and
  only into Claude. Now a place from another project drops in as a plain
  address (`place <project>:<slug>`) that the agent can look up, and Codex
  and pi panes take a drop too. Within one project, a Claude pane still gets
  the `@`-mention. A drop is refused, with the reason, while reach is off,
  when either project is private, and when a Codex or pi agent is waiting on
  an approval or a question.

- **At full reach, agents can act in your other projects — never remove.**
  With `cross_project = "full"` and a server started with `--mutations`,
  `create_worktree` takes a `project` (another registered project's name) and
  creates the place and its session there, named by that project, launched
  by your own AI settings; `close_session`, `send` and the note, pin and
  lifecycle setters take a `<project>:<slug>`. At `read` each is refused,
  naming the level; without `--mutations`, naming the flag. A private
  project, an unregistered one and a hub copy are refused by name, and
  `remove_worktree` never acts on another project's place. A brief written
  into another project opens with a provenance note saying which agent wrote
  it, so the agent there does not take it for the user's own words; naming a
  branch whose place already exists there reuses it and replaces its brief,
  and the result says so. Marking a project private takes it out of every
  running session's reach at once — reads, messages and actions — not at
  their next restart.
- **Mention a place in another project with `@`.** With reach on, Claude's
  `@` menu lists your other projects' places as `<project>:<slug>`, and a
  mention inlines that place's status (no paths below `full`). New places
  there show up without reconnecting; a project marked private drops out.

### Changed
- **Both plan-usage readers moved into the engine.** Claude's and Codex's
  usage readers lived under `app/src-tauri`, where only the desktop app could
  reach them — so nothing in the CLI or in a `worktrees mcp` session could ask
  how much of a provider's window was left. They are `worktrees_core`'s now
  (`claude_usage`, `codex_usage`), with the app keeping only its two tauri
  commands. No reading changes: same endpoints, same TTLs, same backoff, same
  "missing data is not an error". The app's log is handed to the engine once
  at startup through one installable sink rather than a static per reader, so
  a reader added later cannot silently go unlogged.
- **The Codex usage probe no longer runs in an app-private directory.**
  `codex app-server` reads the Codex configuration of whatever directory it
  starts in, so the probe has always run somewhere neutral — but that
  somewhere was Tauri's `app_cache_dir()`, which the CLI cannot name without
  hardcoding a bundle identifier. It is `~/.cache/worktrees/codex-usage` now,
  identifier-free and shared by every caller. Still never the selected repo.
- **Agents are told to do their branch work in a place.** The worktrees MCP
  server's instructions, the one text every connected session reads, used
  to describe the tools and say nothing about the agent's own work. An
  orchestrator in `(main)` would then `git checkout -b` there, or
  `git worktree add` into a scratch directory, with the tools connected the
  whole time. They now open with the rule: work in a place (`create_worktree`
  or `worktrees new`), never `git worktree add`, never switch branches in
  `(main)`. The rule fits in the first 250 characters, which is all Codex shows
  when the tools are deferred. A second line says where the session is:
  `(main)`, its own place, an automation run, or a worktree that is not a
  place, with how to get it back into one. Only worktrees-managed repos (one
  with a registered place under `.worktrees/`, or a `.worktrees.toml`) get
  this; every other repo keeps the old text. Sessions pick it up in a new
  conversation; a resumed Claude conversation replays the prompt it started
  with.
- **The project list moved to `~/.config/worktrees/projects.json`.** It
  used to live in the app's own config folder, where only the app could read
  it. The app merges its old list in on first launch and leaves the old file
  alone, so a downgrade still has it. Every change to the list now happens
  under a lock, so a project added from the CLI while you reorder the nav is
  no longer lost.
- **A registered project counts as worktrees-managed.** Its sessions get the
  places rule and skill even before its first place.

### Fixed
- **`create_worktree` over MCP no longer writes git's own output into the
  protocol stream.** "branch 'x' set up to track …" and "HEAD is now at …"
  went to the server's stdout — the JSON-RPC channel — on every create. A
  client that parses strictly saw a broken line. They now go to stderr.

## [0.34.1] - 2026-09-30

### Fixed
- **A pi lane now shows its dot in the app.** The nav's green (working),
  amber (waiting on you — pi's trust prompt) and the afterglow once a turn
  finishes all stayed dark for pi, although `place_status` already answered
  correctly: the app's dot poll read only Claude and Codex. It now reads pi
  the same way `place_status` does — from the lane's session file, looking at
  the pane only while pi is starting up or has written nothing yet — and a
  model switch in a pi lane updates its label within a tick. Every harness
  the app knows now has to be wired into that poll or a test fails, so the
  next one cannot ship without a dot the same way.
- **Setup suggestions no longer vanish once you take one.** Pressing
  "Set up…" in What's new closed the sheet, and the other suggestions went
  with it until the next release — Settings → Release notes deliberately
  showed none. The release notes now always carry the suggestions still
  pending, however you open them, and a sparkles button with a count sits at
  the foot of the dock rail while any are left: it opens the same list,
  where each keeps its "Don't show again", and it disappears once everything
  is set up or silenced. The gear's dot goes back to meaning an update only.

## [0.34.0] - 2026-09-30

### Added
- **pi joins the worktrees tools.** `worktrees mcp --install --ai pi` has pi
  add the same server Claude and Codex use (`pi mcp add worktrees --env
  WORKTREES_MCP_PROVIDER=pi --exposure direct -- worktrees mcp --mutations`,
  user scope only — worktrees never writes pi's `mcp.json` itself), so a pi
  lane can `report`, read `messages`, `wait`, and see `place_status` like any
  other agent. `--status` reads pi's `mcp.json` rather than running
  `pi mcp list`, which starts every server you have; `--uninstall` has pi
  remove it; `doctor --pi` shows the state. Running pi sessions pick it up
  on `/reload`.
- **`send` types into pi.** The attributed text is typed into the lane's
  prompt and confirmed: when pi is idle, by the message landing in its
  session; when pi is working, by it appearing in pi's `Steering:` queue,
  which delivers it when the current step ends (the reply says `queued`,
  and warns that pi keeps that queue in memory, so a pi that exits first
  loses it). pi's trust prompt is never typed into, and on a narrow pane a
  queued line only counts once the sender's place name is visible, so two
  senders are never mistaken for each other.
- **Settings → pi → Worktrees tools** sets it up, repairs it or removes it
  (the Codex panel's shape), says which exposure pi uses, and reminds you
  that running sessions need `/reload`. The What's-new sheet and the gear dot
  suggest it once pi is installed and the tools are not, and "Stop suggesting
  this" ends that. Settings → Commands now lists pi beside Claude and Codex.
- **The Plan tab's "Generate plan" works in a pi lane.** It pastes into pi as
  it does into Claude, unless pi is showing its trust prompt, which it
  refuses and names, since Enter there trusts the repo.

### Changed
- **pi's own trust decisions now count.** A place pi's `trust.json` trusts —
  its nearest entry, resolved exactly as pi resolves it — launches with
  `--approve`; one pi explicitly distrusts launches with `--no-approve`. The
  file is read, never written. `worktrees trust pi` still allows a repo over
  pi's own distrust, and `doctor --pi` says which rule applied and which
  entry matched, and so does Settings → pi, for the project in focus.
- **A place that would replace the worktrees tools is never approved.** If a
  place's `.pi/mcp.json` defines its own `worktrees` server, pi launches there
  with `--no-approve` whatever else allows the repo, and the launch says why:
  a trusted project entry replaces yours, so the lane would talk to the
  repo's code instead of the bus. `.pi/mcp.json` belongs to each branch, the
  allowance to the whole repo — a fork's branch checked out as a worktree is
  covered by it.
- **The MCP server trusts `CLAUDE_PROJECT_DIR` only for Claude.** Every other
  client signs its messages from the directory its agent was launched in, so
  a stray `CLAUDE_PROJECT_DIR` in a pi or Codex pane cannot make it report as
  another place.

### Fixed
- **An MCP server no longer outlives the session that started it.** When a
  Claude or Codex session exits in the middle of a `wait`, the server now
  stops at once instead of blocking for the rest of its timeout; a closed
  input counts as a cancel.
- **A worktree re-created under a removed one's name starts its pi fresh.**
  pi's sessions for the removed worktree stay in the same folder; resuming
  (or "Switch agent → pi") used to reopen that dead conversation and skip the
  new brief. Only sessions newer than the worktree count now, and only in a
  place where worktrees has launched pi before — so a `pi` you started by hand
  in a Claude lane is no longer resumed by "Switch agent → pi" or
  `open --ai pi -r`: pi starts fresh there with the brief, which never ran.
- **pi no longer cancels long tool calls at 60 seconds.** Creating, running
  or removing now tells pi it is still working, as `wait` already did, so a
  call that is completing on disk is not reported as failed.
- **Copy path, Copy branch and every other "Copy …" no longer fail with
  `NotAllowedError` on macOS 27.** The browser clipboard only accepts a write
  made during a click, and macOS 27's WebKit forgets the click whenever the
  app delivers anything to the page — which, with a session printing output,
  is several times a second. The copy was refused and the error banner showed
  WebKit's raw "The request is not allowed by the user agent…". Copies now go
  through the system clipboard directly, with non-ASCII paths kept intact.
- **`wait` no longer dies under pi after 60 seconds.** pi cancels any MCP call
  that runs 60s without progress, and `wait` allows 120. It now sends
  progress while it waits, and a call the client cancels stops at once
  instead of holding the server until its own timeout. Claude and Codex get
  the same.
- **The pi dot no longer vanishes after pi is restarted by hand.** `/new`, a
  restart after `/trust`, or a bare `pi` typed into the lane start a session
  with a new id in the same place; the dot, the model label and `-r` now
  follow whichever session the place actually has, instead of only the one
  worktrees launched.
- **The mouse wheel scrolls a pi pane (and a plain shell) instead of typing
  ↑/↓ into it.** A program that draws on the pane's main screen without asking
  for the mouse keeps its history in tmux, and the wheel used to reach it as
  arrow keys — pi read them as editor history, a shell as history recall, and
  earlier output was unreachable. The wheel now scrolls tmux's history; typing
  returns to live output — also after switching places and coming back — and
  Esc leaves the history without reaching the agent. A `send` or a dropped
  reference into a pane you are reading takes it back to live output instead
  of being lost. Claude, which handles the mouse itself, and full-screen
  programs such as `less` scroll exactly as before.

## [0.33.0] - 2026-09-29

### Added
- **pi is a third agent.** `worktrees new|open --ai pi --model <backend>/<id>`
  starts [pi](https://pi.dev) in the place's `~agent~pi` session, on the model
  you name — never on pi's own default, which may be a provider you are not
  signed in to. Each place gets its own exact pi session, so a resume (`-r`)
  reopens THAT conversation on its own model rather than the newest one in the
  directory. The dot, `place_status` and `wait` read pi's session file, and its
  screen for the moments before pi has written one (startup, or its trust
  prompt holding the brief back); `place_status` also names the model a pi
  lane is on.
- **`--model` for every agent.** `new`/`open --model` and MCP
  `create_worktree`'s new `model` field pass a model to Claude (`--model`),
  Codex (`-m`) or pi. It is checked as data (letters, digits and `. _ / : -`),
  and a pi model pi does not offer, or cannot use right now, is refused with
  the ready ones named. Without `--model`, Claude and Codex launch exactly as
  before, and an AI profile's model still wins for Claude. A default pi model
  can live in `~/.config/worktrees/config.toml` as `[model] pi = "…"`.
- **A pi launch is refused when its model host is down.** pi reports a dead
  host as ready and then spins on it for minutes, so worktrees asks the host
  itself (`GET <baseUrl>/models`, 3s, cached a minute) and refuses with the
  reason — exit 5, with the worktree and its brief already made. `--force`
  launches anyway; the MCP tool reports the reason and leaves the choice to
  you. A pi that cannot run at all (not installed, or a node below pi's own
  `engines.node`) is refused outright.
- **`worktrees doctor --pi`** shows which pi and which node a pane will get,
  and every model pi offers with why an unusable one is unusable
  (`no_credentials`, `endpoint_unreachable`, `not_served`). A plain `doctor`
  appends it once pi is in use.
- **pi does not load a repo's own code unless you say so.** pi lanes launch
  with `--no-approve`, so a repo's `.pi/` extensions and `.agents/skills` are
  skipped while AGENTS.md and CLAUDE.md still load. `worktrees trust pi`
  allows one repo (it then launches with `--approve`), `--revoke` takes it
  back, and `pi_project_trust = "ask"` lets pi ask instead — a prompt the dot
  shows as waiting and `send` will not type into. The allowance lives in your
  own config; worktrees never writes pi's.
- **The app offers pi, and a model for every agent.** The new-worktree dialog
  gains a model picker under the agent choice: grouped by provider, with a
  model that cannot run right now shown disabled and saying why ("not signed
  in", "host not answering", "not loaded on its host"). "Switch agent…" in a
  place's ⋯ menu replaces the per-agent items with one sheet for agent and
  model, naming what it closes and what it opens. A pi row reads
  `pi · <model>`. When pi's host is down the place is still created and you
  are asked whether to launch anyway.
- **Settings → pi** shows which pi and which node your panes get, every model
  pi offers and its state, a default pi model, the project-trust choice, and
  the repos you allowed — with Revoke, and Allow for the current one.

### Changed
- **`harness`, `model`, `trust` and `pi_project_trust` are user settings.** A
  `.worktrees.toml` that sets them is a hard parse error, like `ai_cmd`: for pi
  a model selects a provider, and a provider can run a command. For the same
  reason a `.worktrees.places.json` that a repo COMMITTED is never where a pi
  lane's model comes from.

### Fixed
- **An agent that runs as `node` in its own session is no longer taken for
  Claude.** tmux reports an npm-installed Codex as `node`, and worktrees read
  every `node` pane as Claude — so listing a place's running agents (the
  provider-switch check, MCP `send`'s ownership check) named the wrong one. A
  pane in a `~agent~<harness>` session now belongs to that harness, and to none
  when the harness is unknown; a place's own pre-sidecar session still reads a
  `node` pane as Claude, as before.
- **A session for an agent this build does not know is never adopted as a
  place's own.** Opening a place skipped only the sidecars of known agents, so
  a `~agent~<other>` session running `node` in the same directory could be
  picked up as the place's session.

## [0.32.1] - 2026-09-27

### Fixed
- **MCP results explain provider support even when the client caches old tools.**
  `create_worktree` and `place_status` replies name the supported providers even
  when the server version matches the installed binary. Reconnect can retain
  old tool definitions; a full session restart refreshing them is unverified.
  Separately, results warn when the executable on disk has a different version,
  read from a version marker without executing the replacement binary.
- **Messages sent to Codex are confirmed before being marked delivered.**
  `send` waits for the composer to settle, checks that Enter cleared it, and
  presses Enter at most three times in total. If submission cannot be
  confirmed, it returns `delivered: false` and leaves the message copy unread
  for `messages` to retrieve. Approval and question prompts still stop Enter,
  and interrupted sends now also leave an unread copy. Submitting the retained
  composer text later and reading that copy can deliver the instruction twice.

### Changed
- **Agent providers share one core registry.** MCP provider choices, validation,
  resume defaults and tmux lifecycle naming derive from the same registry.
  Existing Claude and Codex session names and launch behavior stay unchanged.
- **See every usage window across the bottom of the app.** The strip and footer
  show each current Claude and Codex window in a stable order, with a clearer
  divider between providers. Narrow layouts keep the highest-usage main window
  for each provider; all limits remain available in the details panel.

## [0.32.0] - 2026-09-27

### Added
- **Agents in different places can message each other, Claude and Codex
  alike.** The `worktrees` MCP server gains `report` (post a message to
  another place, `(main)` by default, optionally as a reply), `messages` (read
  what was sent to your place, marked read as you read it) and `wait` (block
  until another place's agent stops working, or until a message arrives, up
  to two minutes a call). A message is signed with the place the sender is
  working in, never with a name the agent supplies; anything running under
  your user account can still write the log, so that is the trust boundary.
  Messages are kept in the repository's shared git data, never in a
  checkout, capped at 8 KB each and 500 per project, and dropped after a
  week. With mutations on, `send` types a line
  into another place's Codex, labelled as a message from that place rather
  than from you (a Claude place is told to use Claude's own messaging
  instead). It refuses a Codex that is waiting on an approval or a question,
  text starting with `/`, `@` or `!`, and panes the project did not create.
  `place_status` now reports what a Codex place is doing (busy, waiting on
  you, idle, and when its last turn finished) the way it already did for
  Claude, read the same way as the nav's dots.

## [0.31.0] - 2026-09-26

### Added
- **One set of instructions for every agent, and Codex sees your skills.**
  A Codex launched from here now reads a project's CLAUDE.md when there is no
  AGENTS.md, so a project written for Claude briefs Codex too with no change
  to the repo (subdirectories included; an AGENTS.md still wins). Other tools
  that read only AGENTS.md still see nothing. To make it permanent,
  `worktrees agent-setup` (and a new "Agent setup" section in the project
  sheet) checks the default branch and offers a fix: AGENTS.md becomes the
  real file, which Codex and other agents read, and CLAUDE.md a one-line
  `@AGENTS.md` import, so Claude reads the same words. Skills in
  `.claude/skills` are linked into `.agents/skills`, where Codex looks. The
  fix is committed on its own `agent-instructions` branch, pushed, and opened
  as a pull request, so nothing lands until you merge it and your checkouts
  are never touched. A directory whose CLAUDE.md and AGENTS.md say different
  things is left alone and named, for you to merge by hand. Settings → Codex
  → Your skills links your own `~/.claude/skills` into `~/.agents/skills`, one
  symlink each, and leaves alone any name that already belongs to a different
  skill.
- **Projects say when they have things to do, and right-click repairs them.**
  A project header now carries a small count of what a button can fix: the
  doctor findings a relink, a re-seed from main or a port provision clears,
  plus the agent-setup changes above. Right-click the project → "Repair /
  upgrade…" opens its sheet at a To do list with one row per remedy and its
  own button: Relink, Re-seed… (armed: it moves the local copy aside as .bak),
  Provision, and Fix… for the agent setup (the second click pushes the branch
  and opens the PR). Findings only an edit to `.worktrees.toml` can clear are
  listed without a count. Once the fix branch exists the project stops
  counting it: "Fix PR waiting to merge" when the branch reached origin, or
  "committed but never pushed" when it did not (no origin, or the push
  failed), with what to do about it. Folders whose CLAUDE.md and AGENTS.md
  disagree are listed to merge by hand, also without a count.
- **After an update, What's new suggests the Codex setup you have not done
  yet:** connecting Worktrees to Codex (only when the Codex CLI is installed
  and the server is not), and linking your Claude skills for Codex (only when
  some are not linked). Each goes to its place in Settings → Codex, and lights
  the gear's dot until it is done or silenced ("Don't show again" in What's
  new, "Stop suggesting this" in Settings). A newly unlinked skill asks again;
  linking some of the ones you declined does not.
- **Codex starts in auto-review.** Settings → Codex → Permissions picks how
  much a Codex launched from here may do: Ask (Codex's own default), Auto-review
  (the new default: a reviewer approves or refuses each request, inside a
  sandbox) or Full access (no prompts, no sandbox). Auto-review's sandbox
  covers the worktree plus two things it would otherwise refuse, both found by
  trying: the repository's shared git data, without which `git commit` fails
  in any worktree but the main one, and the network, without which `git push`
  and `gh` cannot reach GitHub. That git data includes `.git/hooks` and
  `.git/config`, which auto-review can therefore change. If you never picked a
  mode, your next Codex launch moves from Ask to auto-review; pick Ask to keep
  the old behaviour. A change applies to the next Codex launch. The CLI reads
  the same choice from `codex_permissions` or `WORKTREES_CODEX_PERMISSIONS`.
- **Codex places light the nav's activity dots.** A Codex turn now shows the
  same green "working" dot as Claude, and a finished turn leaves the same
  "not seen yet" ring, dated by when Codex says the turn completed. An
  interrupted turn clears the dot without a ring. When Codex stops to ask —
  approve a command, an edit or a permission, or answer a plan-mode question
  — the dot turns amber ("Codex needs input") until you answer.
- **Each nav row shows which agent is live:** the Claude logo or the OpenAI
  logo (for Codex), nothing when no agent is running. The dot's tooltip names
  the agent too ("Codex working").
- **Claude and Codex account limits in one usage meter.** Each provider keeps
  its own summary and detailed quota windows, including reset times and explicit
  stale, unavailable and sign-in states. Codex reads limits through its existing
  CLI login without reading conversations or changing configuration. Appearance
  settings can turn either provider's usage checks off independently.
- **Your Claude MCP servers can come with you to Codex.** Copy user-scope MCP
  servers from Claude into Codex from Settings → Codex or
  `worktrees mcp --migrate --ai codex`. Preview supported servers and apply a
  selection; existing Codex entries are never replaced. OAuth servers include
  a sign-in hint, and unsupported transports or headers explain why they cannot
  be copied. Literal environment values require explicit selection with a
  disclosure; execution arguments stay out of plan JSON and the webview.
  Configuration writes go through `codex mcp add`, with a shared file lock
  serializing Worktrees migrations across the CLI and app.

### Fixed
- **A project says how many of its worktrees are hiding outside `.worktrees/`.**
  Worktrees git registers somewhere else — made by hand, or by another tool
  (Claude Code's own worktree feature puts them in `.claude/worktrees/`) — have
  always been found, listed in `ls --json`, and shown in the project sheet with
  a ready `git worktree move`. What was wrong was the signal: one `⊟` in the
  header with the explanation in a tooltip, a glyph with no number, which reads
  as decoration. Eight sat unnoticed that way in a real project, four with
  uncommitted changes and one twelve commits ahead of main. The badge now
  carries its count (`⊟8`), since it is the only sign a collapsed project
  shows, and an open project gets a banner in its list — the only honest place,
  because a stray has no row of its own by definition. It has no dismiss
  button: it leaves when the strays do.

## [0.30.0] - 2026-09-23

### Added
- **The agent label names the model.** The strip above the agent's terminal
  now reads "Claude Opus 5.5" (or "Codex gpt-6-astra") instead of just the
  provider, and follows a mid-session `/model` switch within a few seconds,
  for both, without waiting for the next message. A Claude session that has
  not replied yet shows the provider alone.
  The label's own Close button is gone; close the session from the ⋯ menu.
- **Roll back to an earlier release from Settings → Updates.** "Install
  another version" lists every published stable release and installs the
  one you pick — the CLI first, then the signed app bundle — and relaunches.
  It is there for a release that breaks something while leaving the app
  usable; "Update app" brings you back to the latest. Places and settings
  survive the round trip, because both stores keep keys an older version does
  not know.
  A folded "Install manually" block gives the same install as copyable
  terminal commands (CLI only, or app + CLI), for when the buttons fail.


- **The document in the browser has its own reading size, and can drop the
  measure.** The docs page now carries `A− 100% A+` and a `Wide` toggle in its
  header, on ⌘+ / ⌘− / ⌘0 as well (⌘⌥ works too, matching the dock's viewer).
  It is the page's own zoom, not the browser's: it scales the prose, the
  headings, the tables, the code fences and their spacing and leaves the
  navigation column and the staleness header the size they should be — and
  because the 78-character measure is font-relative, a bigger size makes the
  column WIDER rather than just taller. On a 1672px window the prose was 645px
  of a 1393px page; at 175% it is 1100px, and `Wide` drops the measure
  entirely and gives it all 1393. Your place in the document is kept across a
  size change, the way it already is across an edit landing underneath you.
  The setting is remembered for as long as the documentation server is up —
  it starts on a fresh port each time the app does, and the browser files the
  setting under that port.

- **The window reopens the way you left it.** Settings → Behavior → Startup has
  a new "Restore window on launch" switch, on by default. Quit full screen and
  the app comes back full screen; quit it small in a corner and it comes back
  there, after a plain restart and after an in-app update alike. Leaving full
  screen afterwards returns to the size you had before entering it, not to a
  screen-sized window. A position on a display that is no longer attached is
  dropped and macOS places the window instead. The frame is kept in its own
  `window-state.json` beside `ui-state.json`, and a change to the switch
  applies from the next launch.

### Fixed
- **The MCP `@`-picker stops re-fetching for writes it cannot see.** The
  resource watcher decided "the place list changed" from the declared
  sidecar's modified-time and size, so any write to it woke every live Claude
  session in the repo — and that file is rewritten constantly for fields the
  picker never shows, `last_worked_epoch` (stamped as you work) above all.
  Measured over two days: 95% of all notifications changed nothing in the
  list, and 94% of the re-fetches they forced returned an identical set. The
  watcher now digests the fields the list actually renders — each place's
  slug, lifecycle and title — so a title or lifecycle edit still updates the
  picker promptly and a clock stamp costs nothing. No behaviour you can see,
  just work that was never needed.
- **A tag-pinned `install.sh` installs its own release.** The documented
  `curl …/vX.Y.Z/install.sh | bash` form installed the LATEST release: the
  version came only from `WORKTREES_INSTALL_VERSION`, and a piped script
  cannot see the URL it was fetched from. The script now carries its release
  (`SCRIPT_VERSION`, kept equal to `Cargo.toml` by a test, `make release` and
  the release workflow) and falls back to latest only when that release does
  not exist yet. Applies to tags after v0.29.0; for older ones set
  `WORKTREES_INSTALL_VERSION`, as the README now shows.

## [0.29.0] - 2026-09-22

### Added
- **A Plan tab in the dock.** The fourth rail icon shows, for the selected
  place, what it is for and how far along it is. The assignment comes first:
  the brief's title and its lead sentence (a brief-only place shows the whole
  lead, since that sentence is the document), with the plan's own title as a
  dimmer line under it when the two differ. Under that sits one status band:
  the place's live Claude state, a done-over-total bar from the plan's
  checkboxes, the file's age and the current step, with any unsent draft at
  the prompt on its own line below. A template plan's phases are collapsed to
  one line naming the current phase and its status in words, and expand to
  the full list. Then the plan itself, rendered as markdown with the
  template's guidance comments stripped. It reads the files the session
  already writes under the planning-with-files skill (`.planning/.active_plan`,
  the newest `.planning/<slug>/task_plan.md`, or a root `task_plan.md`, in
  that order — the skill's own `resolve-plan-dir.sh`), falls back to the
  brief, and never writes any of them. The extractor is deliberately lenient:
  of fifteen real plans surveyed, two used the template's `### Phase` +
  `**Status:**` markers, nine had checkboxes and most had a `## Goal`, so it
  mirrors the skill's own Stop-hook greps rather than a schema, and a unit test
  cross-checks its phase counts against that script when it is installed. MCP
  `place_status` and the place resource carry the same summary (without the
  markdown) under `plan`, so the orchestrator sees each worker's goal and
  progress with no new tool.
- **A place with no plan still says what it knows, and can ask for one.** The
  Plan tab's empty card now leads with the place's own facts — the branch and
  its dirty count, how far it is ahead of or behind the base, the last commit
  and its age, when Claude last finished work there, the place's note, and the
  live Claude state — with the two-file hint as one dim line under them. A
  **Generate plan** button pastes a request into the place's Claude session
  asking it to write down the work already in flight as a planning-with-files
  plan, and leaves it at the prompt for you to press Enter. The prompt is fixed
  text, the same every time, and names no directory, since the skill decides
  where its files go and the tab already reads both layouts. The session
  writes the files; the app still never does. The button is disabled until the
  place has a session running.
- **Automations: a brief Claude runs across a whole project.** An automation is
  a paragraph you write — *"look at every worktree and tell me which ones are
  done with"* — that Claude carries out over the project's worktrees, headless,
  and leaves a report you can come back to. It answers the question the app
  could only answer one worktree at a time: *which of these still matters?*
  There is no vocabulary to learn; the thing you edit is prose.
  A run gathers every worktree's health verdict itself, hands Claude the facts
  as a file, and asks for findings and *proposals*. It never changes anything
  on its own: a proposal is a one-line suggestion (set a lifecycle, leave a
  note, pin, close a session) that you apply with one command, and **a run can
  never remove a worktree** — it can only say it thinks one has had its day.
  This release is phase 1: runs you ask for, from the CLI, from a Claude
  session, or from the app. `worktrees automations add|ls|run|runs|show|apply`,
  the same through MCP — so a discussion in any worktree of the project can
  start a sweep and act on what it finds — and a fourth dock tab, the bolt,
  that does all of it by pointing.
  The tab belongs to the PROJECT, not the place: open it from any worktree and
  it shows the same two lists, headed by the project's name. Above, the
  automations, each with what it does and when, and its last result; below, the
  runs, grouped by day. Press ▸ on a row and the report opens while the run is
  still going. A report is the findings as cards — the worktree's name is a
  link that selects it in the sidebar, the text is Claude's sentence about it,
  and each proposal is a button you press: *Mark abandoned*, *Add note*,
  *Pin*. Pressing one applies immediately and the button becomes *Applied ✓*;
  what the validator REFUSED is listed too, under **not shown**, with the
  reason — a run that proposed removing a worktree says so rather than
  quietly dropping it. Claude's prose read sits under the cards, and **Copy as
  markdown** takes the whole thing to the clipboard.
  Writing one is a modal: a name, the brief, when, which worktrees, and what it
  may change — with **Save & run now**, so trying an idea is one click. The
  first visit offers three starters (*Close-out candidates*, *Unpushed work*,
  *What happened this week*) that open the modal prefilled, because a starter
  is an example to edit, not a command to run. Schedules, unread markers and a
  Home strip come next.
- **Codex runs in a place, alongside Claude.** A worktree's AI pane can be
  either one: Settings → Agents carries the default for new places
  (`default_provider`), the new-worktree dialog offers the choice per place,
  and the place menu switches an existing one. A place runs **one active
  provider at a time**, so switching is an act with a consequence and says so
  before it happens — *Close Claude and open Codex*, and the other way round —
  rather than leaving two agents in one worktree quietly competing for it.
  Codex signs in with a **ChatGPT account**, not an API key: run `codex login`
  once and `codex login status` to check it. Its MCP wiring is its own, in
  Settings → Codex, because Claude's registration says nothing about Codex's —
  and if the CLI is not on `PATH` the panel says so and gives you the install
  line instead of failing at launch.

## [0.28.0] - 2026-09-21

### Added
- **The Docs tab shows the plan, not just the brief.** A place's `.planning/`
  directory is working memory — the brief the app writes itself, and, on any
  place driven by the planning-with-files skill, the plan the session writes:
  `task_plan.md`, `findings.md`, `progress.md`, one set per workstream under
  `.planning/<slug>/`, plus whatever notes were filed beside them. Until now
  the index listed exactly one file out of that directory and could not reach
  the rest, because every tree walk refuses a dotted name — so the most current
  documents a place had were the ones it could not show. They now sit between
  the root files and the repo's own `docs/` tree, grouped by workstream, in the
  Docs tab and in the browser page alike. The brief stays where it was, with
  the root files: it is the most place-specific document there is, and the one
  the tool writes itself. This is convention rather than a `[docs]` key, for the
  same reason the root files are — it is about the PLACE, not about the repo's
  documentation layout — and because `[docs] paths` REPLACES the documentation
  tree, so a repo declaring its own working memory would be trading `docs/` away
  to get it.

### Fixed
- **A `.planning` symlink no longer leaks a brief from outside the place.** The
  brief is found by name, and `symlink_metadata` refuses to follow only the last
  component of a path — so a `.planning` pointing somewhere else was read
  through, while the directory walk beside it correctly refused the same link.
  Both now gate on one check. Found in review of the change above.

- **The refusal for a declared file that is a symlink out of the repo now
  suggests something you can actually do.** It said "link the real file, or
  point the config at it" — and `[[file]].path` is repo-relative, so both are
  impossible in the only case that reaches the check: a target genuinely
  outside the repo. A `_tmp -> iCloud` entry sat in a sibling project's
  `.worktrees.toml` for six days failing on every place and every `doctor` run,
  with no readable way forward. The message now names the remedy that works —
  commit the link instead of declaring it, `git add -f <path>`, then drop the
  `[[file]]` entry, because `git worktree add` recreates a tracked `120000`
  blob in every new worktree for free — and says up front that the worktree is
  otherwise complete, which the old wording left you to guess at while it sat
  in red in the middle of a successful create. The rule itself is unchanged:
  a symlink source is still refused, and it is still an error.

## [0.27.0] - 2026-09-20

### Added
- **The Docs tab is a tree.** Flat sections headed `DOCS/ADR` are gone; the
  index nests the way the directories do, every folder collapses, and what you
  collapsed is remembered per place across restarts. It remembers what you
  CLOSED rather than what you opened, so a place you have never touched opens
  fully expanded and a directory added tomorrow appears instead of hiding
  inside a set recorded before it existed. The name filter reaches into closed
  folders — a match three levels down opens its way out rather than staying
  hidden behind a chevron, which is a filter that looks broken. Order is still
  the walk's: a `[docs] paths = ["b", "a"]` lists `b` first, because that is
  what the repo asked for and sorting it would quietly overrule them. The
  browser page gets the same tree as a left navigation that never leaves, so
  you can read one document and see where it sits among the rest — built from
  the same function the dock uses, because two implementations of one order
  are two chances to disagree about it.

- **Read a place's docs in the browser, diagrams and all.** The Docs tab grows
  an "Open this place in the browser" button and a per-row browser action. The
  app starts one small documentation server on first use — never at launch —
  and serves a *derived* copy of the place's documents rather than the repo's
  own files: YAML frontmatter stops being a "Metadata" block on every page, the
  staleness facts are shown as a live header rather than baked into the text,
  and a mermaid node whose id names a page in the index becomes a real link to
  it. A `click` directive the *document* wrote is stripped first — strict mode
  blocks callbacks but an author-controlled `href` is still an
  author-controlled href in a repo you cloned five seconds ago. Nothing is
  written into your tree.

  The page stays live as you work. It asks the app about once a second whether
  anything moved, gets a 410-byte "no" when nothing has, and when something has
  it replaces only the paragraphs whose text actually changed — so your scroll
  position, your selection and your place in a long document survive an edit
  landing underneath you. A reload does not; that is why it is not a reload.

  The server is loopback-only, holds an unguessable token that is new every
  launch, refuses any request that does not name the loopback interface it is
  bound to, refuses any cross-origin request outright, sends no CORS header to
  anyone, serves nothing outside the copy it generated, and dies with the app.
  A loopback bind keeps other machines out; it does not keep out the browser on
  this one, which runs code from strangers and can reach 127.0.0.1 — and these
  documents are the kind that carry a signed agreement.

  With no viewer bundle installed the Docs tab is exactly what it was: it
  lists, filters, reads and reveals every document, and only the browser page
  is missing.
- **A shell tab keeps what it was showing, and what it ran.** A dock terminal
  remembered its name, its position in the strip and the directory it was left
  in — and then opened blank, because the PTY is the app's own and dies with it.
  Each tab's last 256K of output is now saved and replayed when it reopens, under
  a dim `── restored · 18 Sep 14:22 ──` rule with a fresh prompt beneath it, so what you
  were reading is still there after a restart. Arrow-up is per tab too: a tab has
  its own command history rather than the single `~/.zsh_history` every terminal
  on the Mac shares, so a "build" tab and a "test" tab stop overwriting each
  other's recall. Both are keyed to the tab, not its label, so renaming one
  changes nothing; both switch off in Settings → Terminal, and Settings → Data &
  Logs says how much is stored and clears it. Your own rc files are read exactly
  as before and are never modified.

### Removed
- **The MCP server's temporary debug log is gone.** `worktrees mcp` no longer
  writes `~/.cache/worktrees/mcp-debug.log`, and `WORKTREES_MCP_DEBUG` /
  `WORKTREES_MCP_DEBUG_LOG` no longer do anything. It was added in v0.25.0 to
  learn how a real Claude session uses `@worktrees:place://…`, since nothing in
  the suite can exercise that, and it was scheduled to go at this version. It
  did its job: two days of real use across 21 sessions showed the resource
  watcher notifying overwhelmingly on sidecar writes that cannot change what
  the list shows — the measurements, and the fix they point at, are in ROADMAP.
  Delete the file if you still have one; nothing writes to it now.

### Fixed
- **Your named terminal tabs come back.** Reopen the app, go to a place's
  Terminal tab, and the strip could collapse to a single unnamed `sh 1` — while
  the tabs you had named sat untouched in `ui-state.json`, invisible until you
  left the place and came back. The restore reads the remembered strip from
  persisted settings, and the effect that loads those settings awaits an IPC
  round trip: a place entered inside that window read the empty defaults, found
  nothing to union with the (also empty, post-restart) live shell list, and fell
  back to one default tab. It never wrote that fallback back — which is why
  nothing was lost — but nothing re-ran the restore either, so the tabs stayed
  gone. It now re-runs when settings land, the same signal the Files viewer's
  restore already used for exactly this.
- **The usage meter no longer disappears when a poll fails.** The endpoint it
  reads rate-limits in bursts — one episode lasted four and three-quarter
  minutes — and a single refusal used to take the whole widget off screen until
  the next successful poll, up to three minutes later. A failed fetch now keeps
  the last live reading on screen, dimmed and labelled "last good reading" with
  the time it was taken, the same bargain the service-status indicator already
  struck. Same three bars, same colours: it keeps the shape the live widget
  had, rather than falling back to the thinner statusline snapshot that may
  well be newer. It is bounded at thirty minutes, because a percentage from
  before a window rolled over is not old data, it is wrong data; past that, the
  snapshot takes over and, failing that, the widget hides as before.
- **A failed usage fetch no longer hammers the endpoint that refused it.** The
  120-second floor between real fetches only ever applied after a SUCCESS —
  nothing was cached on failure, so every window-focus pull went straight back
  out. Switching between the app and a terminal during one rate-limit episode
  spent fifteen real requests inside a single minute, which is a good way to
  keep a rate limit open. A failure now buys the same quiet as a success, for
  sixty seconds.
- **The unread ring no longer comes back on every restart.** Places whose Claude
  session stays up in tmux were being re-dated to "just finished" at each
  launch: the startup backfill read the session transcript's file timestamp, and
  Claude Code keeps rewriting a live session's transcript for hours after its
  last turn — up to 34 hours ahead of the newest entry in the file, measured
  across a day's sessions. The backfill now dates a session by the timestamps
  *inside* the transcript, so a place that finished this morning says so, both
  in the dot and in the row's age and sort order.
- **Looking at a place whose session is waiting on you now counts as looking.**
  The ack was gated on the dot: while a session was busy or waiting, the amber
  or green dot took the slot, and the visit spent nothing — so the ring returned
  as soon as that session went quiet. Selecting or entering a place now records
  the visit whatever its session is doing, while the dot still shows live state
  ahead of the afterglow.
- **The terminal was throwing away most of every replay.** xterm was left on its
  default 1000 lines of scrollback while the backend replays up to 256K in one
  write — about 3200 lines at 80 columns — so the oldest two thirds of what came
  back on a tab flip were dropped before anything could scroll to them or find
  them with ⌘F. It now keeps 5000, and a gate compares the two numbers so raising
  one without the other fails a build instead of quietly truncating again.
- **A replay laid out for a different width no longer stacks up.** Raw recorded
  bytes do not re-wrap, so a ring recorded at 174 columns and replayed at 100 —
  after a ⌘B, a window drag, or now a restart — put a fragment of every full line
  on its own row. The pane hands the recording the width it was recorded at and
  puts its own back afterwards, so xterm reflows it. Lines that xterm wrapped
  come back right; full-screen output (vim, htop) still cannot be re-laid-out by
  anyone.

## [0.26.0] - 2026-09-19

### Added
- **"Show me that file" now works from a Claude session.** Ask the session to
  open a document — *show me CLAUDE.md*, *let me see the plan* — and the app
  comes to the front with it rendered in the dock. The session asks through the
  new `show_doc` MCP tool or `worktrees show <file>`; both refuse a path that
  resolves outside the repository they were run in, and the app re-checks it
  against the registered projects before opening anything. A request expires
  after 30 seconds, so nothing is queued up to appear on your screen later: if
  the app is not running, the ask simply does not happen, and the session says
  so rather than claiming it opened. `show_doc` needs an MCP server started with
  `--mutations` — it changes nothing on disk, but it drives your screen.
- **The Docs tab marks what changed since you last looked.** A dot and a
  relative age on every document modified since your last visit to that place,
  with a count in the header so a mark below the fold still reports. The order
  of the index does not move. It reads modification times rather than git
  status, which is the only thing that can work here: the documents this is for
  — `task_plan.md`, `findings.md`, `progress.md`, an agent's `.planning/brief.md`
  — are gitignored by design and never appear in `git status` at all.
- **You can type in a markdown file's Source view again.** The dock's viewer has
  been read-only since v0.9.0, and clicking Source on a README put you in front
  of something that looks exactly like an editor and swallows every keystroke.
  Source is now a real editor for markdown, saved with ⌘S or the Save button.
  Only markdown: its source is the one kind the viewer renders without syntax
  highlighting, so a textarea costs it nothing but the line-number gutter, where
  a `.rs` file would lose highlighting, the gutter and ⌘F's match painting at
  once. Everything else still goes through "Open in editor", and no editor
  library came in.

  It comes with a formatting bar — **B**, *I*, H1/H2/H3, bullets and numbers —
  and every one of them toggles, so a second click on H2 takes the heading off
  rather than making `#### ## Title` out of two honest clicks. ⌘B and ⌘I do the
  same from the keyboard while the editor has focus, which is the one place ⌘B
  is not the sidebar. Undo, redo, cut, copy, paste and select-all are the
  system's own: the formatting is applied through the browser's editing
  pipeline rather than by replacing the field's contents, so ⌘Z takes a heading
  or a bold back like anything else you typed.

  The save cannot quietly clobber what Claude is writing in the pane next door:
  it carries the mtime the edit started from, and the backend refuses it if the
  file moved. When that happens the header says so and offers **Overwrite** —
  a second, differently-worded click that is never the default — or **Discard**,
  which re-reads the file. An unsaved buffer follows the file rather than the
  pane: flip to Preview (which renders the draft), open Find, switch place or
  close the dock and it is still there, still labelled "unsaved", until you save
  it or throw it away. It does not survive quitting the app.

- **Put Places on whichever side you like.** Settings → Navigation → Sides
  mirrors the whole shell: the Places rail and sidebar move to the right edge,
  and the Files / Terminal / Docs rail and dock move to the left. It is one
  switch rather than a side per panel because the two halves are not
  interchangeable hosts — the sidebar is a column that can lift out into an
  overlay over the terminal, and the dock is a sibling of the terminal *under*
  the space header, so each panel keeps the host it was built for. Everything
  that has a handedness follows: both resizers move to the edge facing the
  terminal and still widen when you pull them that way, the auto-hide sidebar
  slides in from its own rail, and the rail's usage panel opens toward the
  window instead of back over the rail. Widths, ⌘B and ⌘J are unchanged.

- **The Files viewer remembers what you were reading, per Place.** Open a file,
  go somewhere else, come back — it is still open, and it survives a restart.
  Remembered per worktree rather than globally: `src/lib.rs` in one place says
  nothing about the next, and would usually not even exist there.

  This was deliberately refused until now, on the grounds that a remembered
  path can be deleted, renamed, gitignored or left behind by a branch switch
  between visits, and the viewer turns a failed read into an error banner — so
  "restore what I left" would greet you with an error for the ordinary act of
  deleting a file you once had open. The restore therefore checks the path
  first and silently opens nothing when it no longer resolves. Reading mode
  (⌘⇧E) deliberately does not come back with it: a full-pane overlay on arrival
  would hide the terminal you just navigated to.

### Changed
- **A suggestion now arrives where you actually are.** The card offering to wire
  up Claude's MCP server has been replaced: pending setup suggestions are listed
  in a band pinned above the release notes on the first launch after an
  update, and anything still unacted leaves a dot on the Settings gear — purple
  rather than the update dot's blue, so the two can be told apart without
  hovering anything. The card it replaces was correct
  about the machine and reached nobody, because it rendered only on the Home
  screen *and* only once a project existed — two conditions that each read as
  reasonable and multiply to almost never. The notes have no conditions at all,
  which is the whole reason they are now the surface.

  A suggestion also no longer tries to finish itself. Its button opens Settings
  on the section that owns the decision, with that section marked, because
  "set up" was never one click: a checkbox there decides whether Claude may
  close and *remove* worktrees, and a button in a modal would either hide that
  choice or ask it twice. That also keeps several pending suggestions a plain
  list instead of a stack of panels needing an order.

  `mcp_nudge_dismissed` becomes `offers_dismissed`, which records *what* was
  dismissed rather than *that* something was — the rule `init_dismissed`
  already followed, so a suggestion whose substance changes can ask again. An
  existing dismissal carries over: nobody who silenced the old card is asked
  a second time. Broken states are untouched and still cannot be silenced: a
  server whose binary has moved, or one registered read-only, is a problem
  rather than an offer.
- `mcp_status` now records its verdict in the app log. Every answer but
  "not set up" is a silent one by design, so a machine that never showed the
  suggestion previously left no trace of why.

## [0.25.1] - 2026-09-18

### Fixed
- **The drag never found Claude.** v0.25.0 shipped "drag a worktree into a
  session" and it could not work: the session's AI pane was located by matching
  the process name against `claude`, but a natively-installed Claude runs
  through a versioned symlink and macOS reports the RESOLVED name — `2.1.277` —
  so the match never hit and every drop refused with "no Claude running in
  session". Measured across 21 live sessions, the old rule found the pane in
  none of them. The pane is now identified by what it was LAUNCHED as together
  with what it is still RUNNING, so a session whose Claude has exited is still
  refused rather than having the reference typed onto its shell prompt — and
  the refusal now names the panes it saw, so the next mismatch is one log line
  rather than a survey.

## [0.25.0] - 2026-09-18

### Added
- **Drag a worktree into a session to talk about it.** Dragging a place from
  the nav onto the terminal types a reference to it into the Claude session
  running there — the same `@worktrees:place://…` token the `@` menu completes,
  so it expands into that place's branch, divergence, dirty state and tmux
  session rather than just naming it. The terminal shows itself as a target
  while a place is in flight, and a drop that could not work is refused with a
  reason rather than silently doing nothing — a place from another project
  (that session's MCP server is pinned to its own repo), a session with no
  Claude running in it, or one whose profile registers no worktrees server.

- **The app tells you when Claude itself is down.** A poll of
  `status.claude.com` now puts an indicator in the window — and only ever when
  something is wrong; on a normal day nothing renders at all. It is scoped to
  the two components a worktree can actually feel, *Claude Code* and *Claude
  API*, and deliberately not to the status page's own six-component verdict:
  the page's last incident before this shipped was "Issues with Google Play
  subscriptions", which would have lit a badge for nothing. Where it lands
  follows *Settings → Appearance → Usage meter*, which already answers "where
  does Claude's chrome live here": the strip and footer get a chip beside the
  bars, the rail gets a corner dot on the 32px tile with the reading folded
  into the popover that tile already opens, and `off` gets nothing — turning
  Claude's chrome off is not a decision an outage may overrule. Clicking
  either opens the component list, the incident's latest update, and a link to
  the page itself.
- **Reference another worktree while you type.** The MCP server now publishes
  every place as an MCP resource, so `@worktrees:place://bug-fixes` in a Claude
  session completes from the `@` menu and expands into that place's live status
  — branch, divergence, dirty state, its tmux session name and who is working
  in it. The picker stays current on its own: the server pushes
  `resources/list_changed` when a worktree is created or removed, from any
  source (the CLI, the app, another agent, a bare `git worktree add`).
  Temporarily, the server also logs what it served to
  `~/.cache/worktrees/mcp-debug.log` (`WORKTREES_MCP_DEBUG=0` to switch it off)
  so the first real sessions can be diagnosed; that logging is scheduled for
  removal.
- **The app can wire Claude's MCP server up for you.** A new *Claude* section in
  Settings shows whether `worktrees mcp` is registered with the `claude` on this
  machine, and a button that registers it — one user-scope server that serves
  every project, which is what lets a session create, inspect and close
  worktrees as tools instead of driving git by hand. A dismissible card on Home
  makes the offer once there is a project to use it on. The command is printed
  next to the button, so anyone who would rather run it themselves can, and a
  machine where `claude` is not on the app's PATH gets the command instead of a
  dead button.

  It **never edits `~/.claude.json` itself** — it shells out to `claude mcp add`,
  because that file is claude's own live state and a read-modify-write from here
  would silently drop whatever a running session wrote in between. Detection
  reads the file rather than asking `claude mcp list`, which health-checks by
  launching each server in the current directory and so reports a correct
  install as "✘ Failed to connect" whenever that directory is not a repo.

  Four states, not two: as well as *installed* and *not set up*, the panel
  reports a server whose binary has **moved or been removed** (offering Repair —
  re-installing the CLI cannot fix a stale path inside claude's config), and one
  that is registered **read-only**, which an orchestrator cannot create or close
  a place with. A server under the name `worktrees` that is not ours is reported
  and left strictly alone. Only the *not set up* state is ever allowed to nudge;
  a dismissal of the offer does not silence the broken-server warning.

  The same engine backs `worktrees mcp --status [--json]`, `--install
  [--read-only]` and `--uninstall`, all of which run outside a repository.

### Fixed
- **A Claude session started outside a git repository no longer shows the
  worktrees server as failed.** `worktrees mcp` exited before the handshake when
  there was no project, which a user-scope install turns into a red
  `✘ CONNECTION_CLOSED` in `/mcp` for every session started in a home or scratch
  directory — for a setup that is entirely correct. It now completes the
  handshake, advertises no tools, and says why.

## [0.24.0] - 2026-09-16

### Added
- **The nav marks a finish you have not looked at.** The afterglow dot grows a
  second ring and holds its first step — however old the finish is — until you
  select the place or enter it; once seen it drops straight to the tier its
  real age earns, with no clock restart.
- **The repo on its remote, one click away.** Right-clicking a project in the
  nav offers *Open on GitHub* (the host's name when it is not github.com) —
  the repo home on its `origin`. And the topbar gains a link right of the
  branch chip that opens the selected place on the remote: the branch's own
  page when the branch is on origin, the repo home when it is not yet pushed
  (the old place-menu link built `/tree/<branch>` regardless and 404'd on
  every unpushed branch). The link renders only once the app has read the
  remote, so a repo with no origin gets no link rather than one that
  apologises when clicked; the tooltip is the URL. The page rule lives in one
  place, `app/src/remote.ts`, guarded by `app/scripts/remote-check.mjs`; the
  backend only turns the remote spec into an https base (`remote_url`,
  replacing `github_url`).
- **A Docs tab, per place, with a staleness header.** The right rail gains a
  third entry: the documentation this worktree carries *at this commit* —
  README, CLAUDE, DESIGN, ROADMAP, CHANGELOG, the place's brief, whatever else
  is markdown at the root, then `docs/` in groups, each row titled from its
  frontmatter or its first heading rather than its filename. A name filter over
  the lot; ⌘F goes to it. Clicking a row opens the document in the Files tab's
  reader, which has rendered markdown since v0.8.0.
  The header is the point. A project with eleven worktrees can have seven of
  them on one `docs/` tree and four on another, both correct for their branch,
  and nothing on screen said which one you were reading — so it names the
  branch, how far behind the base ref (and *which* ref), whether the tree is
  dirty, and what the last commit was. Always, never collapsible. No new
  dependency, no process, no configuration.

- **A project can say where its documentation lives.** `.worktrees.toml` gains
  an optional `[docs]` section — `paths` (the directories and files the Docs
  tab walks, in the order you list them) and `index` (the page reading starts
  on, pulled to the top of the list). Both are plain paths: the same
  allow-listed, no-`..`, no-`~`, no-`.git` treatment `[[file]]` gets, and there
  is no key that can name a command to run. Omit the section and nothing
  changes — the convention already finds README, CLAUDE, DESIGN, ROADMAP,
  CHANGELOG, the brief and `docs/`. The Project sheet shows what it parsed.
  It is read from **the worktree you are looking at**, not from main, which is
  the whole point: a branch that predates the section gets the convention, so
  a repo mid-restructure shows each place the documentation that place
  actually has. And a `.worktrees.toml` that does not parse still lists — by
  convention, with a line saying why — rather than emptying the tab.

### Fixed
- **The ✎ no longer lights for Claude's own suggestion.** After a turn, Claude
  Code paints a dimmed follow-up into its prompt box — something to accept with
  Tab, not something you typed — and the draft scan read it as an unsent prompt,
  so a place you had not touched showed the pencil. The scan now captures the
  pane with its styling and treats a body that starts dim as empty; your own
  typing carries no attribute and reads exactly as before. Same rule covers the
  empty box's `Try "…"` placeholder.

## [0.23.1] - 2026-09-11

### Fixed
- **A dock shell no longer types `2RR0;276;0c11;rgb:…` onto its own prompt
  after you switch places.** Those were terminal replies, not garbage: the tab
  replays its recorded output on every re-attach, and any query left in that
  recording — vim's startup burst, which every `git commit` without `-m` leaves
  behind — was re-asked of the fresh terminal, which answered down the pty as
  if you had typed it. The replay is now parsed with replies muted; a program
  still running in the tab keeps getting its answers.

## [0.23.0] - 2026-09-09

### Added
- **The afterglow's reach is yours to set.** The purple dot that marks a place
  where Claude finished used to fade out over a fixed 12 hours in three fixed
  steps. Settings → Navigation → Afterglow now offers a horizon from one hour
  to a week and two to six brightness steps, spaced geometrically so the fresh
  end keeps its resolution however far the tail is stretched. The first step
  stays pinned at 15 minutes — it is the "go look now" window, and the one that
  lights the project folder — and the hint prints the boundaries you have
  actually chosen.

## [0.22.0] - 2026-09-07

### Added
- **The Claude plan bars have a home that is always on screen, and you pick
  it.** They used to be sidebar furniture, which stopped meaning "visible" the
  day the sidebar started auto-hiding. Settings → Appearance → Usage meter now
  offers three hosts — a strip across the bottom of the window (the default,
  and the only one that is also there on Home), the row under the terminal,
  or a tile in the left rail — and a real Off, which stops polling the
  endpoint rather than hiding a widget that keeps calling it. At rest each
  host shows one compact line (or three hairlines, in the rail); hover for the
  full windows and their resets, click to keep the panel open.

### Changed
- **The branch chip in the place header is the branch switcher.** It used to be
  a combobox in the status bar under the terminal. Click the chip for the same
  list; a place whose branch matches its slug shows the icon alone. `(main)`
  keeps a plain chip — this row does not offer to move the main checkout.

### Removed
- **The status bar's tmux facts and the sidebar's "+ Add project" button.**
  "tmux up", the session name and "pane0 claude" were each already said by the
  nav dot, the agent dot and the header; the rail's folder-plus opens the same
  three-way add menu the footer button did. The status bar row now appears only
  when it is hosting the usage meter.

### Fixed
- **Escape dismisses every dialog, even with the terminal focused.** xterm stops
  propagation of each keydown it handles, so a dialog opened while the terminal
  held the keyboard (a click on a button does not move focus in WKWebView)
  never heard Escape — the key went to tmux instead and the dialog stayed.
  Every modal surface now shares one capture-phase Escape stack
  (`useEscape`): the topmost surface takes the key, the terminal never sees
  it, and stacked surfaces (What's new over Settings, the branch list inside
  New worktree) close one at a time.

## [0.21.0] - 2026-09-05

### Added
- **A ✎ on any place with an unsent prompt.** Text typed at Claude's prompt and
  never sent leaves the session reading `idle` — identical to an empty pane —
  so a place that is waiting on YOU used to look like a place with nothing
  happening. The nav row now carries a ✎ beside its other glyphs, and ⌘K and
  the Home resume rows print the draft's first words, so you can see which
  place to go back to without opening any of them. It is read from the
  session's own pane every 15 seconds (one chained tmux call, whatever the
  session count) and hovering gives the full text. A session that is mid-turn
  still accepts typing and sends it when the turn ends, so its text reads
  "queued" rather than "unsent"; a Claude started outside tmux has no pane to
  read and shows nothing at all.
- **Settings → Usage: which controls you actually use, measured on this Mac and
  nowhere else.** The app now keeps a tally of what gets clicked and where the
  foreground hours go, so the UI can shed the parts nobody touches. What is
  recorded is a control's NAME (`nav.row`, `chord.cmd-b`, `dock.files`) and one
  of ten fixed surfaces — never a place name, a slug, a path, a branch, a note,
  or anything you typed; the backend refuses to store anything that does not
  look like a name from the source. It lives in `ui-events.jsonl` beside your
  settings, is never sent anywhere, and the panel shows foreground time by
  surface plus an actions-per-day heatmap over the last 7 / 14 / 30 days —
  where a row of zeros is the useful finding. Reveal the file or clear it from
  the same panel.

### Changed
- **Settings opens as a centered modal.** It had outgrown a 560px side panel —
  nine categories in a rail plus a pane, each one cramped — so it is now a
  dialog in the middle of the window with room for both. The header carries the
  keys that close it (`esc`) and toggle it (`⌘,`), the category rail is wider,
  and nothing inside the categories changed. The terminal is untouched
  underneath, exactly as it was behind the sheet.
- **"What's new" shows each entry's lead sentence, with the details one click
  away.** Release notes used to arrive as a wall of full paragraphs; every entry
  is now a headline you can open, and "Show details" in the header opens the
  whole set at once. The changelog file is unchanged — the notes simply read the
  bolded lead-in that house style already puts at the front of every entry.
- **The sidebar is one control with three states, and it no longer takes width
  from the terminal.** Pinned it is the column it always was; unpinned it is an
  OVERLAY that lays itself over the terminal when the pointer reaches the left
  rail — so revealing it reflows nothing and the tmux pane keeps every column it
  was painting. Auto-hide is the new default. ⌘B tells the whole story: hidden →
  reveal with the filter focused, revealed → pin, pinned → unpin. Esc closes a
  revealed sidebar, Enter in the filter selects the first row the tree is
  showing and closes it, and so does clicking a place. It stays put while a menu
  is open, a drag is in flight, or the filter has the keyboard. The Places icon
  in the rail pins and unpins; Settings → Navigation carries the same three
  states as **Pinned · Auto-hide · Hidden**, where Hidden only turns off the
  pointer trigger — ⌘B and ⌘2 still open it.

### Removed
- **The Recent and Attention lenses.** ⌘K already ranks by activity and searches
  slug, title, branch and note, which is what Recent was for. Attention is now a
  filter in the Places header — a ⚠ with the count of everything dirty,
  unpushed, or on a main that is behind, one click to show only those rows in
  the tree they actually live in. The rail is one Places icon; ⌘3 and ⌘4 are
  retired.
- **The note strip and the rail's hide button.** A place's note is kept in the
  places file and stays searchable — the nav filter and ⌘K both match on it —
  but there is no longer a box in the app to type one into; the MCP `set_note`
  tool still writes it. The rail's separate hide button went with the lenses:
  the Places icon is the sidebar's only toggle now, which is what it always did
  anyway.

### Fixed
- **App chords no longer fire behind a dialog.** ⌘B, ⌘J, ⌘T, ⌘E, ⌘1/⌘2 and the
  markdown reader's ⌘⌥+ used to rearrange panels nobody could see while
  Settings, the release notes, a project's sheet or any dialog was up — only the
  ⌘K palette and Settings were ever guarded, and only against some of them. One
  check now covers every surface at once: with a dialog open the chords are
  unbound, not swallowed, and the only ones that still answer are the two that
  close what is on top and the size keys — ⌘+ / ⌘− / ⌘0 keep working from inside
  a dialog, because changing the size moves nothing behind it.
- **A renamed place no longer prints its branch twice.** The place header drew
  the branch chip whenever a branch existed, so a worktree made by `worktrees
  new <branch>` — where the branch and the directory carry the same name — said
  that name beside the title and again in the chip. The chip now speaks only
  when it adds something: an unrenamed place whose branch matches its directory
  shows the name on its own, a renamed one shows the title and the directory,
  and a branch that differs from the directory still gets its ↗ chip. `(main)`
  keeps its chip, which names the branch main is sitting on.

## [0.20.0] - 2026-09-02

### Added
- **A place can be handed a brief.** `worktrees new <branch> --brief <text>`
  writes the task to `.planning/brief.md` in the new worktree and launches
  claude on "Read .planning/brief.md and begin." — the brief itself never
  travels through argv. The MCP `create_worktree` tool takes the same `brief`,
  which is how an orchestrating session in `(main)` gives a worktree's agent its
  work. The tool now opens a single pane by default (`spare: true` for the old
  layout): an agent's place has nobody at the keyboard for a spare shell.
- **Agents are addressable.** Pane-0 claude is launched with `--name <tmux
  session>` (`valleos-communications`, not the derived `communications-61`), so
  another claude session finds it by the one name the place already has —
  `SendMessage`/`@valleos-communications` just work. Claude only; another
  `--ai` tool gets no flag.
- **`place_status` says who is working there.** The MCP tool's reply gains
  `agent_state` (`busy` · `waiting` · `idle` · `delegated` · `none`) and
  `agents` — every claude session whose cwd is the place, most active first,
  with its peer `name`, pid and tmux pane. Read from the same probe files the
  app's dots use (`worktrees_core::agent`, moved out of the app so both read
  one truth).
- **Worktrees outside `.worktrees/` are reported instead of ignored.** A
  worktree git registers for the repo but that lives elsewhere — made by hand,
  or by another tool (`.dmux/worktrees/…`) — was invisible to every command
  and to the app while still holding a branch. `ls --json` now carries them as
  `strays` (from the `git worktree list` the snapshot already runs, so the app
  flags the project the moment it loads: a ⊟ on the project row, and a section
  in the Project sheet with the exact `git worktree move` that adopts each
  one), and `doctor` reports each as a `stray-worktree` warning with the same
  remedy. Nothing is moved for you: a tmux session or an editor may be sitting
  in it.
- **A profile can expose the worktrees MCP server with its mutating tools.**
  The server a profile injects was read-only (`worktrees mcp`), and a profiled
  launch runs `--strict-mcp-config`, so an orchestrating session under a
  profile could list places but never create one. `worktrees_mcp_mutations`
  (Profiles → MCP servers, nested under the existing toggle) adds
  `--mutations`.

## [0.19.1] - 2026-08-30

### Changed
- **A worktree with no session now opens onto its own status check.** That space
  used to hold one line — "No live session for X" — and an Enter button, which
  is the least useful thing to show at the exact moment you are deciding whether
  a place is still worth your time. Now the whole check is there under the
  Enter button: the verdict, the receipts, the facts, the commits that are not
  on your base branch, and the actions. It runs by itself when you select the
  place, because it is only local git and it is over before you have read the
  title. Come back to a place you looked at earlier and the last verdict is
  already on screen while the new one is fetched behind it. Asking Claude what
  the worktree was for is still a button, and still runs nothing until you
  press it.
- **Claude's read is rendered, not printed.** The answer comes back as
  markdown — it is three numbered questions and a recommendation — and it was
  being shown verbatim, asterisks and all. It now renders: headings, lists,
  bold, inline code, at the size of the prose around it. Reads that were saved
  before this change still read fine.
- **"Status check…" leaves the menus when the check is already on screen.** For
  the place you have selected and are looking at, the menu item would only open
  a sheet over a copy of itself. Everywhere else it stays exactly where it was —
  the Home screen's resume rows included, which is where you most often ask the
  question about a place you have not opened.

## [0.19.0] - 2026-08-29

### Added
- **⌘+ / ⌘− / ⌘0 — overall size.** One knob that scales the *whole window*:
  chrome, the icons (which are px-sized SVGs and never moved with the UI-font
  slider), the markdown viewer and — the point of the exercise — the terminal,
  which re-fits and re-cols its tmux pane to the new size. It is WebKit page
  zoom, so nothing is left behind. Ten steps from 80% to 300%, persisted, with
  an **Overall size** row at the top of Settings → Appearance. Reported from an
  Apple Vision Pro virtual display, where every base size in the app is simply
  too small to read.
- **Ask Claude what a worktree was for.** The status check knows what is in a
  place; it cannot know what you were doing there. So the sheet has a button
  that hands the facts it just measured to your repo's AI profile and asks for a
  short read back: what this worktree was for, what state the work ended in, and
  whether to resume it, push it somewhere safe and let it go, or simply abandon
  it — with one line of why. It reads your `task_plan.md`, `findings.md`,
  `progress.md` and `ROADMAP.md` if they are there, which is usually where the
  answer to "what was this?" actually lives. It runs only when you press the
  button — never on its own, never in the background — takes about thirty to
  ninety seconds, and the answer is kept with the place until you re-run it, so
  reopening the sheet costs nothing. If your profile is broken or you do not run
  claude, it says so and starts nothing.
- **Right-click a worktree → Status check.** It answers the question a folder of
  half-finished branches never does: is anything in here still mine? You get one
  verdict — **active**, **parked**, **work at risk**, or **cold** — and the
  receipts underneath it. At risk means the place has sat untouched for two
  weeks and is still holding something that exists nowhere else: it names the
  commits that are not on your base branch, the uncommitted files, and whether
  any of it has been pushed anywhere. Parked and cold both mean the opposite —
  nothing here is unique — so you can let the place go without opening it to
  check. Being **behind** the base branch is reported as a fact and never
  counted against a worktree: the base moved, the worktree did nothing wrong.
  The actions are right there beside the verdict — Enter, Abandon, Archive,
  Remove, Copy branch — so the decision and the doing are one stop. The same
  check is in the terminal as `worktrees status <name>`, with `--json` for
  scripts; the app and the CLI compute it from the same code, so they can never
  tell you different things.

### Changed
- **Markdown reading size moves to ⌘⌥+ / ⌘⌥− / ⌘⌥0.** ⌘+/⌘− now means what it
  means in every other Mac app. The reader's own +/− buttons are unchanged.
- **The two base-size sliders reach further.** UI font size 13–**22**px (was
  13–18), Terminal size 10–**24**px (was 10–20). These set the base that
  Overall size then multiplies; the UI one still deliberately leaves the
  terminal grid alone.
- **Clicking a worktree in the sidebar now just selects it.** Nothing launches:
  no tmux session is started, no AI is resumed, and the place's "last opened"
  clock stays where it was. Opening is a thing you ask for — double-click the
  row, press the **▸** button that appears on it when you hover or select it,
  use **Enter** in the header, or pick Enter from the right-click menu. Browsing
  the tree to see where you left something no longer leaves a trail of live
  sessions behind it, and "this place is active" goes back to meaning you were
  working there rather than passing through. The Resume list on the Home screen
  is unchanged — those rows still open on a single click, which is what Resume
  means.
- **The place header stopped saying things twice.** It used to show "live" in
  two badges a hand's width apart, and a lifecycle label that read "active"
  beside a session you could plainly see was running. Now there is one live
  badge, and the lifecycle chip appears only when it has something to add —
  idle, saved, closed, archived, abandoned. The **↓ behind** count is gone from
  worktree rows and from the header: on a worktree it only ever said "the main
  branch moved", which is true of nearly every worktree by Friday and is not
  something you can act on. It stays on **(main)**, where it means what you
  expect — commits waiting to be pulled — and that is also the only ↓ the
  Attention lens collects now. Nothing was lost: the counts are still measured,
  and `worktrees ls --json` still reports them. The header also lost its
  `Lifecycle ▾` menu (the same four states are one right-click away on the row)
  and its permanent **Close** button, which moved into the **⋯** menu beside it
  — ending a session is deliberate, and it no longer sits one slip from the
  session you are reading.
- **Places you have not touched in two weeks fade in the sidebar.** The row's
  name dims; its age beside it stays bright, because the age is the reason.
  Pinned places dim too — and keep their position, which is the point of
  pinning one. The main checkout never fades: it is the anchor, not something
  to clean up.

### Fixed
- **The app no longer dies when you select text.** macOS 26 floats a Writing
  Tools affordance over any selection in the webview — the tab-rename box
  selects itself on focus, and a drag across terminal output does it too — and
  hovering that affordance trips an assertion *inside AppKit*
  (`NSCampoLightweightUIController.m:1429`). The exception it raises unwinds out
  through tao's `sendEvent:`, which is `extern "C"` and cannot unwind, so the
  process aborts: the window vanishes mid-keystroke, leaving `panic in a
  function that cannot unwind` in the log and no panic of ours anywhere near it.
  Work survived only because the shells live in tmux. Writing Tools has nothing
  to offer a terminal, so the webview now declines the affordance outright.

## [0.18.0] - 2026-08-28

### Added
- **`doctor` now spots the files a sync left behind.** The exclude list sync
  calls "rebuildable bulk" (`*.tar.gz`, `build/`, `node_modules/`) covers files
  some repos deliberately COMMIT — session tarballs, fixtures — so a transfer
  skips them and the tree opens on a wall of `deleted:` that reads as lost work.
  The repair has always been automatic, but only on the next successful *pull*
  of that project, so damage in a worktree nobody has synced since could sit
  there for months: eight of ten worktrees on one machine were carrying it.
  `doctor` reports it now — one line per project, with a count, a few of the
  paths and the remedy — as a **warning**, because nothing is lost: the blobs
  rode along inside `.git` the whole time. `doctor` still only ever reports;
  the repair belongs to sync.

### Changed
- **Every sync now repairs, not just a pull that worked.** A push heals the
  tree before it transfers, and a pull whose transfer *failed* heals anyway —
  an interrupted sync is exactly when this damage lingers. The transfer's own
  error is still what you get back; a repair can neither hide it nor cause one.

### Fixed
- **`.worktrees-sync/` stops showing up as untracked.** The backup directory a
  pull leaves inside the tree it mirrored over was answering every `git status`
  with `??` forever. It is now excluded the same way the app's own state is —
  in this checkout's `.git/info/exclude`, never a committed `.gitignore`, and
  never over a tracked file. As before, this is written when a repo first
  acquires a store, so repos that already have one keep their untracked entry
  until it is added by hand.
- **The terminal's last column is no longer sliced in half.** A line that
  reached the right margin lost part of its final glyph — the `e` of "line", the
  `x` of "px" — cut vertically where the scrollbar begins. The terminal was
  being sized 16px wider than the box it lives in, so its last two columns were
  painted underneath the scrollbar, which covers them. It is not the overhang
  fixed in 0.17.0: that one ran the terminal *out* under the Files dock, this one
  is inside the terminal's own frame — an older, smaller error that fix left
  standing. Both terminals were affected, at every width.
- **Resizing the window no longer leaves lines behind in the terminal.** Every
  size the terminal was told about reached the shell as a resize signal, and a
  shell answers each one by reprinting its prompt — so dragging a window edge
  walked the terminal through a dozen or more sizes and left a stacked prompt,
  ruled off across the pane, for every one of them. Both terminals did it at
  once, which is what filled a pane with them. A drag is one intent now, so it
  costs one resize, sent when the pane stops moving. Fixed in the same place: a
  terminal resized while it was still attaching could be left painting at the
  wrong size until the next time you moved something.
- **⌘A in the Files tab selects the file, not the whole window.** With a file
  open, Select All took the sidebar, the header and the status bar with it —
  everything except the text you were reading. It now selects the open file's
  contents, without the line numbers, in Preview, Source and Diff alike. A text
  field keeps its own Select All, and a settings sheet or dialog is left alone.
- **The terminal's frame matches the terminal on the light themes.** Tokyo Day
  and Catppuccin Latte drew the frame around the grid in the app's backdrop
  colour rather than the terminal's own. Because the grid is a whole number of
  character cells, the leftover strip along the bottom and right edges changes
  thickness with every resize — so that mismatch read as a stray line that grew
  and shrank as you dragged. The dark themes only ever agreed by coincidence.

## [0.17.0] - 2026-08-18

### Added
- **The Files tab can show you the diff, side by side.** A changed file could be
  marked but only ever read as it is *now*; a **Diff** button beside
  Preview/Source puts the two versions in aligned columns, with the changed
  words inside a changed line picked out. It compares against the branch's base
  by default — the same base the tree's change markers use, so the diff agrees
  with the tint that made you click the file — and names the ref it resolved to
  rather than leaving you to guess; a **Base / HEAD** toggle answers the other
  question, "what have I not committed yet". The whole file is there, not just
  the changed hunks, so you can read around a change. Wrapping is supported and
  the two sides stay in step; a narrow dock falls back to a single-column diff
  with `−`/`+` markers. Which view you are in is remembered per place, so a
  worktree you are reviewing keeps the diff and one you are reading docs in
  does not.
- **A "changed files only" toggle for the tree.** Hides anything the branch did
  not touch and expands the way down to what is left, turning the tree into the
  branch's own list of work. Off by default, and its toolbar glyph is filled
  while the filter is on — a filter you forget you left on looks exactly like a
  repo that lost its files, so the state has to be readable at a glance.
- **New worktree is a dialog now, and it says what it will do before it does
  it.** The `+` on a project used to open a card pinned to the top of the nav —
  not next to the project you clicked — with three bare fields and no way to
  tell whether the branch would be created, checked out, tracked, or land in a
  worktree that already has it. The dialog names the project, and a line under
  the branch field names the outcome: a branch another worktree already holds
  says so and offers to open it; a branch the main checkout is on is refused
  with the reason, instead of failing inside git. **Base** is a dropdown of the
  project's branches, filled in from the real default base (`main`, `master`, or
  whatever HEAD is) rather than a placeholder guessing "main", and it greys out
  wherever it would be ignored. **Folder name** follows the branch as you type
  and stops the moment you edit it; clearing it starts following again. Below
  both, the exact directory and tmux session that will result — which are not
  always the same string, since a session name replaces dots.
- **The branch switcher in the status bar has a ▾.** Its list of branches only
  ever appeared when the field was focused, so there was nothing to say the list
  existed at all. Same picker as the dialog's, and it still takes a name you
  type that no branch has yet.
- **⌘T opens a new terminal from anywhere.** ⌘⇧T already asked for one, but it
  did nothing unless the Terminal tab happened to be mounted — the one moment
  you do not need a chord for it. With the Terminal tab up ⌘T adds a shell;
  with the dock closed or on Files it brings the Terminal tab up and stops
  there, since mounting it already restores the tabs you had. ⌘-only, mirroring
  ⌘J, so plain Ctrl+T still reaches the shell itself; ⌘⇧T keeps working.
- **The Files tree has a right-click menu** — Reveal in Finder, Open, Copy path,
  Copy relative path. A row the tree already treats as inert (a symlink it
  cannot follow, a ghost left by a deletion) offers only the two copies, because
  the rest could do nothing but raise a banner.

### Changed
- **Removing a worktree now asks in a dialog, and says what it will destroy.**
  The old confirmation was a pair of danger buttons that appeared *inside* the
  menu you clicked from, which is also how it broke (below). The dialog names
  the worktree, its path and its branch, and warns only about what is actually
  at risk: a running tmux session (it gets killed), and uncommitted changes —
  which core *refuses* to remove over, so the dialog says that and offers the
  `--force` tick rather than claiming the files are already doomed. Commits that
  are not in the base branch are a plain note while the branch survives to hold
  them, and become a warning in the two cases where it does not: a detached
  HEAD, and ticking discard *and* delete-branch together — one `--force` covers
  both, so that pair force-deletes an unmerged branch, and the checkbox says so
  instead of still reading "(only if merged)". The old two-step arm is gone from
  both the nav's right-click menu and the topbar ⋯, which now open the same
  dialog. A refusal keeps the dialog open with the reason in it.

### Fixed
- **A right-click menu near the bottom of the window no longer hides its last
  item.** The menu was clamped into the viewport once, when it opened — so any
  menu that grew afterwards (the old "Remove worktree…" arming into two
  buttons) pushed its new last row off the bottom edge, with no scrollbar and
  no way to reach it. The clamp now re-runs whenever the menu resizes, and a
  menu too tall for the window scrolls instead of overflowing.
- **The terminal no longer runs on under the Files dock.** Opening or widening
  the dock took width away from the terminal, and the terminal kept it: the
  rightmost columns carried on painting *behind* the dock, so tmux's status line
  and anything reaching the right margin were cut off mid-glyph at the seam. It
  could only ever get wider — the pane grew with the window and never shrank
  back, because the box the resize watcher measures could not shrink, so tmux was
  never told to narrow. Both terminals were affected (the place's pane and the
  dock's own shells); both now follow their pane on every dock toggle, dock drag
  and window resize.
- **A dock shell tab comes back the way you left it.** Flipping to a second tab
  and closing it again brought the first one back scrolled to the bottom with
  the line you had half-typed stacked four deep. Nothing was ever sent twice:
  the pane was replaying its buffer at a width that buffer was not written for,
  because it attached at xterm's 80×24 default before the layout had been
  measured and was corrected a beat later — walking the shell through a resize
  it then had to redraw for. A pane now waits to be measured before it attaches,
  and a resize to the size it is already at costs nothing.
- **A new project starts with a clean `git status`.** The app writes
  `.worktrees.places.json` into every project it manages, so a project created
  in the app answered its first `git status` with an untracked file the tool
  itself had just made — per-machine state that was never meant to be
  committed (`worktrees sync` carries it between Macs out of band). New projects
  are created with a `.gitignore` covering it; a repo that already has history
  gets the entries in `.git/info/exclude` instead, which is per-checkout and
  never committed. An existing `.gitignore` is yours and is never appended to,
  and nothing can hide a file you deliberately committed.

## [0.16.0] - 2026-08-17

### Added
- **A pull that mirrors a source Mac which was behind origin — or dirty — now
  says so.** A faithful mirror of a machine that was seven commits behind is
  seven commits behind, and nothing about the transfer explained that: *imported
  state mirrors the source Mac: main is 7 commit(s) behind its upstream (git pull
  to advance), 2 uncommitted file(s) — mirrored state, not transfer damage.* The
  line appears in the terminal and in the app's sync modal, and only when there
  is something to explain; a tree that came back level and clean says nothing.

### Fixed
- **`sync pull` no longer lands a project full of `deleted:` files.** The exclude
  list is rebuildable bulk — except repos *commit* files that match it
  (`old-plans/*.tar.gz`, this repo's own session tarballs). The transfer skipped
  those working files while the `.git` it ferries kept saying they exist, so a
  fresh-machine import opened on a wall of deletions. Nothing was ever lost, and
  a pull now restores exactly those files from the `.git` that just arrived — in
  the project root and in every worktree under `.worktrees/` — and reports what
  it did: *restored 3 tracked file(s) the transfer skips (excluded as
  rebuildable): …*. A deletion **you** staged, and any deletion the exclude list
  does not explain, is the other machine's intent and is left exactly as it
  arrived. Restored files come back at their last committed version; an
  uncommitted change to an excluded file never rode along in the first place.
- **Emoji no longer shred the terminal.** tmux lays an emoji out as two cells
  and the terminal was drawing it as one, so every partial repaint landed a
  column off and interleaved with the paint before it — a running Claude Code
  spinner turned that into permanently garbled lines (*Phase 15 DBacklo*, two
  paints of *Phase 5: Backlog* on top of each other). Widths now match tmux,
  variation-selector emoji (⚠️) and ZWJ clusters included.

## [0.15.0] - 2026-08-16

### Added
- **`worktrees sync` carries a project between Macs on an SSD.** `sync push`
  mirrors the project root — worktrees, `.git`, and all the gitignored state a
  `git push` cannot carry — onto a mounted hub; `sync pull` brings it back on the
  other machine; `sync status` says what the hub holds. Rebuildable bulk
  (`node_modules/`, `target/`, `Pods/`, …) is skipped and reported as it goes, so
  the transfer is a fraction of the tree. Every direction previews first — *N to
  send/update, M to delete*, with the deletions listed — and asks before it
  mirrors; `--dry-run` stops at the preview, `--yes` skips the question, and
  everything overwritten or deleted lands in `.worktrees-sync/backups/<stamp>/`
  rather than nowhere.
  It works **outside a repo** too: `sync pull <name>` on a machine that has never
  seen the project reads the manifest the push left on the hub, shows you the
  destination, and adopts it after you confirm. `sync status` with no repo around
  lists every project on the hub.
  `--with-sessions` additionally ferries this project's Claude Code transcripts
  in **both** directions without deleting either machine's history, and
  `pull --install` runs your own rebuild command from
  `~/.config/worktrees/config.toml` (`[sync.projects.<name>] install`).
  The hub manifest is **data**: it is parsed strictly, an unknown key is a hard
  error, and the rebuild `hint` it carries is printed and never executed — ADR
  0001's rule that a foreign file may not supply argv, applied to removable media.
  Optional config: `[sync] hub`, `[sync] with_sessions`, and per-project
  `extra_excludes`.
- **Two guards keep a sync from eating what it is syncing.** A tree that arrived
  on a hub is another machine's mirror — its `.git` registers worktrees at paths
  that exist only there, so a prune inside it can unregister the wrong repo's —
  and every mutating command (`new`, `switch`, `open`, `close`, `rm`, `relink`,
  `provision`, `init`, and both sync directions) now refuses there and names the
  native path to run at instead. `ls`, `doctor` and `sync status` still work,
  because they are how you find out what the tree is; `doctor` reports the copy
  (`hub-copy`) and where the project really lives.
  And `sync pull` looks at what is *living* in the destination before it mirrors
  over it: with tmux sessions open in that tree it lists them before asking, and
  `--yes` on its own is refused — blanket consent given by a script before it
  could know is not an answer to "something is working in there right now".
- **Sync from the app.** Right-click a project → *Push to \<hub\>…* / *Pull from
  \<hub\>…*. Both open a preview first: what would be sent, what would be
  deleted (listed, in red), what is being skipped as rebuildable, and a checkbox
  for ferrying this project's Claude sessions along. Confirming runs it and the
  modal reports what landed. The items name the drive they found, and grey
  themselves out with the reason when there is no hub mounted — or when the
  checkout you right-clicked is itself a hub copy. A pull onto a tree with live
  tmux sessions lists them before you confirm, and if one appears while you are
  reading the preview, the transfer stops and asks again with the fresher list.
- **A sync you can watch.** The modal now shows rsync's own progress while it
  runs — a bar, the percentage, the transfer rate and the file it is on — instead
  of a button frozen on *Pushing…*. The first push of a big project is minutes of
  work, and minutes of no feedback is indistinguishable from a hang. On the
  system `rsync` (openrsync), which cannot report progress at all, the bar says
  so by staying indeterminate rather than inventing a number.
- **Sync has its own button.** Hovering a project row reveals a ⇄ next to `+`
  and `×`; it opens the same *Push to \<hub\>…* / *Pull from \<hub\>…* pair the
  right-click menu has, headed by the drive it found (or the reason there is
  none) and footed by when this project last went to the hub, from which machine.
- The *Include Claude sessions* checkbox is **remembered** — it is the same
  answer every time for a given person, and re-ticking it on every push is how a
  checkbox teaches you to ignore it.
- A pull offers to **run your rebuild** afterwards, as a checkbox that names the
  command (`[sync.projects.<name>] install`), and only when you have registered
  one. Unticked by default: running a build is an act, not a preference.
- **One way in for projects, three ways to arrive.** *Add project* (nav footer,
  and the rail's folder button) now opens a menu: **New project…**, **Add
  existing…** (today's pick-a-repo behaviour, one item deep) and **Import from
  hub…**. The Home screen keeps the two that start a workspace — new project and
  import — since a new *user* creates and a new *machine* imports.
- **New project… makes the folder for you.** A name, a location you can type,
  paste or *Browse…* to (prefilled with the folder your projects already share),
  and the full path spelled out under the fields as you type it — then one act
  creates the directory, `git init`s it with an empty first commit and adds it to
  the workspace. A folder picker could only ever choose something that already
  existed, so "new project" used to mean making the directory in Finder first.
  Names that would steer a path (`/`, `..`, a leading dot, whitespace) are
  refused as you type *and* again in the backend, and a target that already
  exists is never written into — if it is a git repo the error says to use *Add
  existing…* instead.
- **Import a project from the hub — in the app.** *Import from hub…* lists every
  project the drive holds: where each
  one will land, when it was last pushed and from which Mac. Ones already in your
  workspace are there but dead, labelled *already in workspace*. Picking one
  opens the same preview/confirm modal every sync uses, headed by **the folder it
  is about to create** — a path this Mac has never had, which is exactly why it
  leads the modal — and confirming transfers it, with the same live progress bar,
  then adds it to the workspace so a row appears in the nav. This is the flow a
  brand-new Mac needs: until now the app's sync surface hung off a project row,
  and a project that is not in the workspace has no row. If the transfer lands
  but the workspace add fails, it says so — which half worked, and what to do —
  instead of reporting a clean success or a clean failure. With no drive
  mounted, the picker says why and offers nothing to click.

### Fixed
- The hub-copy guard now also covers the **app** and **`worktrees mcp`**. Both
  drive the same core ops in-process and so never passed the CLI's dispatch
  check — every op the app runs, and every non-read-only MCP tool, is refused
  inside a tree that arrived on a sync hub, with the native path named.
- **A parked job no longer leaves the green "Claude working" dot on forever.**
  Parking a turn that is mid-flight rewrites that session's probe file with the
  job id but leaves its status at `busy`, and nothing ever writes it again —
  two places here sat green for 22h and 32h next to sessions idling at a prompt.
  A parked session whose last write did not set the status it carries no longer
  lights the dot; while the parked job really is running, its own session lights
  the same place, and a new turn in a session that once parked a job lights it
  as before.

## [0.14.0] - 2026-08-14

### Added
- **Markdown docs in the Files tab have their own text size.** A `A− 100% A+`
  stepper sits in the viewer header whenever a document is being *read* (it is
  absent in Source view, which is code and follows the terminal font), and
  ⌘+ / ⌘− / ⌘0 do the same from the keyboard, in the dock and in the reader
  (⌘⇧E) alike. The whole document scales together — headings, tables, code
  fences and the spacing between them — so a README at 175% still looks like a
  README. Deliberately separate from Settings → UI font size: enlarging one long
  document should not move every column in the app.
  **Each place remembers its own size**, so a worktree full of wide tables can
  read small while the one you're writing docs in reads large. A place you have
  never set a size in inherits the last one you chose, then keeps its own.
- **⌘F finds things.** In a terminal it searches the buffer — the place's tmux
  pane or a dock shell tab — with every match tinted, the one you are on
  brighter, and ⏎ / ⇧⏎ stepping through them. In the Files viewer it searches
  the file you have open, in the rendered markdown as readily as in source, and
  follows you when you switch files. Which one ⌘F opens depends on where you
  were last working; Esc closes it and hands the keyboard back. The terminal
  can only search what it has received since it attached — tmux keeps its own
  scrollback and does not replay it — which the field says on hover.
- Settings → Shortcuts lists ⌘J, ⌘⇧E and ⌘⇧T, which it had been leaving out.
- **Drag a place into another group to put it there.** Dragging used to be a
  sorting gesture — only in Manual mode, only inside the group a row was already
  in. Now dropping a row on Pinned pins it, on Saved/Closed/Archived/Abandoned
  sets that lifecycle, in any sort mode, and a gap opens where the row will
  land: at the pointer under Manual, at the slot the list will actually put it
  in under A–Z and Activity. Empty groups appear while you drag, so you can pin
  the first place in a project or reach a tier you have emptied.
- **The gap tells the truth about where a row is going.** Active and Idle are
  not labels — they are readings of whether a tmux session is up and how
  recently a place was opened — so a row dropped on them lands wherever those
  readings put it. The drop preview names that group before you let go, the row
  is lit for a moment once it gets there, and if the landing tier is one you
  have hidden the app says so rather than letting the row vanish. Dropping on
  Active explains itself instead of doing nothing.
- **Undo for a drag.** A drag now rewrites declared state, so a slip of the
  wrist gets one click back — pin, lifecycle and manual position together.
- **Projects reorder by dragging their headers.** The workspace order was the
  order projects happened to be added in.
- **Escape cancels a drag**, and the nav scrolls when you drag a row to its top
  or bottom edge — a place could not previously be dragged past the visible
  list.

## [0.13.0] - 2026-08-14

### Added
- **The terminal tabs you opened are still there next time.** Shells do not
  outlive the app, and the only thing that used to bring a tab back was having
  NAMED it — so three tabs you had been working in reopened as one, and which
  ones survived depended on whether you had bothered to label them. The tab
  strip is now remembered per place, named or not. Each tab still spawns its
  shell fresh, in the directory it was last in.
- **A place remembers which terminal tab you were on.** Coming back to a space
  always put you on the lowest-numbered tab, whatever you had been looking at —
  and because the tab strip is rebuilt every time you change place, that
  happened when clicking between places, not only after a restart. Each place
  now remembers its front tab. A remembered tab that is no longer there (you
  closed it, or its shell did not survive a restart) falls back to the first
  one, without forgetting what it was.
- **Terminal tabs reopen where you left them.** A dock shell lives and dies with
  the app, so quitting used to drop every tab back at the worktree root however
  deep you had worked. Each tab now remembers its directory and starts there
  again — the directory only: no history, no scrollback, nothing else about the
  session. A remembered directory that no longer exists falls back to the
  worktree root, and closing a tab forgets it — while restarting a shell that
  exited brings the tab back where it was. The place's own terminal is
  unaffected: tmux was already keeping its directory for as long as its server
  lives.

### Changed
- **Every list of places is now in the same order, by the same clock.** ⌘K, the
  Recent lens and "Resume where you left off" each used to rank by a slightly
  different notion of recent — one counted opening a place, one fell back to its
  last commit, the tree counted neither — so the same three places could appear
  in three orders, and a row's age often had nothing to do with where it sat.
  All of them now order by the date the nav has always shown: when something
  *happened* there, your work or a commit. Opening a place still doesn't move
  it, so clicking around never reshuffles anything.
- **⌘K rows show that date.** The switcher listed places in a recency order it
  never displayed; now each row carries the same age as its row in the tree.

## [0.12.1] - 2026-08-11

### Fixed
- **A background refresh can no longer put a stale name back.** Every screen
  refresh is a sweep of all your projects, several can be running at once, and
  whichever finished last used to win — so a sweep that started *before* a rename
  could land *after* it and quietly restore the old name, where it stuck until
  something else changed. Reads are now applied in the order they were started
  and stale ones are dropped, which also fixes a removed project reappearing.
- **Renaming a place (or pinning one, or editing its note) shows up at once.**
  The change was written immediately, but the nav only caught up after the app
  had re-scanned every registered project — each one a fan-out of git calls, so
  a workspace of any size left the old name on screen long enough to look
  broken. On a single-project setup it was instant, which is why it survived
  testing. Declared edits now apply to the tree the moment they are made; the
  full re-scan still follows and still has the last word.

## [0.12.0] - 2026-08-11

### Added
- **The Files tab says what the branch changed.** The tree tints and bolds every
  file that differs from the branch's base — committed on this branch *and*
  uncommitted, staged, unstaged or untracked alike — so the dock answers "what is
  this worktree's work" without a terminal. Amber is modified, green is new
  (added or untracked), red is deleted. The mark cascades: a directory anywhere
  above a changed file lifts out of the folder grey and carries a count, which is
  what tells a one-file fix from a rewritten subsystem while it is still
  collapsed.

  The base is the merge base with the repo's base branch (`origin/main`, else
  `origin/master`, else the local ones) — the same ref the nav's ↑↓ divergence
  already measures against, and the reason a base branch that has moved on does
  not light up every file those other commits touched. Note this is a wider
  question than the nav's dirty count, which stays uncommitted-only: a branch with
  clean commits shows marks in the tree and no dirty badge in the nav.

  A deleted path has no directory entry to tint, so the tree invents its row —
  dimmed, struck through and inert — including the directories a `git rm -r` took
  with it. Without those a directory would carry a mark and show nothing marked
  inside it. Cost is three git invocations per tree refresh for the WHOLE tree
  (the tree already spends one `check-ignore` per open directory), and none at all
  while the reader is expanded.
- **Places can be given a name.** A worktree was always called whatever its
  directory is called — useful for `cd`, less useful for "which of these three
  is the auth work". The `⋯` menu (or a double-click on the name in the header)
  now sets a display name, and ⌘K, the nav filter and alphabetical sort all
  follow it, so a renamed place is findable by the name you can actually see.
  Clearing the name goes back to the slug.

  The name is a LABEL: the directory, the branch and the tmux session keep the
  slug, which stays on screen next to the name rather than being replaced. That
  is deliberate rather than a shortcut — the slug is not a name the tool stores,
  it is the directory's basename read fresh from disk, so renaming the *place*
  would mean renaming the directory and with it the git registration, the tmux
  session and its shell sidecars, the recorded compose project, and the Claude
  history directory, which is keyed on the absolute path. That last one would
  silently orphan the conversation and break auto-resume — too high a price for
  something that looks like editing a label. AI profiles already split an
  immutable id from a renameable name; places now do too.

  The main checkout can be named as well, which is where it helps most: its slug
  is the literal `(main)`.
- **Every space remembers its own panels.** Whether the dock is open, which tab
  it is on and how wide it is are now remembered per worktree, so coming back to
  a place finds it the way you left it instead of however the last place you
  visited happened to be set up. A place where you have never opened the dock
  starts closed, and stays closed until you open it there — opening the dock in
  one worktree does not open it everywhere else you then click. What you set up
  survives quitting the app.

  Only those three things are per-place. How you like to *read* a file — the
  Files tab's split, wrap and gitignored toggles — stays global, as does the
  nav, which is how you leave a space rather than part of one. The open file is
  not remembered on purpose: a path can be deleted or renamed between visits,
  which would turn "restore what I left" into an error on arrival.

### Changed
- **The top bar now crowns the whole space, not just the terminal.** Files and
  Terminal read as app furniture that happened to point at a place, because
  structurally that is what they were: the header was a child of `main`, and the
  dock was a separate grid column sitting *beside* it, outside the header's
  scope. The header now spans the terminal and the dock together — they share
  one `space` cell, and the dock is a flex sibling of the terminal rather than a
  column of its own. The layout picture in DESIGN.md predates the dock, which is
  how it came to be bolted on next to the model instead of into it.

  The dock could not simply span two grid columns: the columns are *removed*
  when hidden rather than zeroed, so every line index shifts when the nav
  collapses. Reading mode gets simpler as a result — it used to need an inline
  negative offset to escape `main` and reach across the dock, and now just fills
  the space body, which is already exactly that wide.

## [0.11.0] - 2026-08-10

### Fixed
- **Symlinks in the Files tab are symlinks.** `read_dir` answers about the link,
  not its target, so a symlink to a directory came back as a plain file: a file
  glyph, no caret, and a click that tried to open a directory as text. The tree
  now stats through the link for its shape and marks it `↗` with the target in
  the tooltip. A link the app will not follow — one leaving the workspace
  (`_tmp` pointing at iCloud), one into `.git`, or one that dangles — renders
  inert with the reason in its tooltip, rather than offering a caret. Not
  following is the point rather than a limitation: a repo's own contents do not
  get to choose what the app reads. For a link out or a dangling one the guard
  would refuse the call anyway, so the row was only ever going to produce an
  error banner. For `ln -s .git` it would not — the listing hides `.git` by
  *name*, and a link is a way around that — so there the classifier is the only
  thing that stops it.

### Changed
- **The Files tab shows gitignored entries by default.** 0.10.0 made them
  reachable behind the `◌` toggle but left them hidden until you found it, and a
  tree that withholds entries without saying so does not read as a filter — it
  reads as a listing that lost files. The working notes a session had just
  written (`task_plan.md`, `findings.md`, `progress.md`) and `node_modules/`
  were simply absent next to a shell listing them. They now show dimmed from
  the start, and the toggle's glyph fills (`◉`) when nothing is being withheld,
  so the hiding state is legible without hovering. Installs that already
  persisted the old default are migrated once; toggling it back off still
  sticks. `.git` stays hidden either way.
- **The nav tree's clock and order track activity, not attention.** Each row's
  age and the tree's default sort (labelled "Activity" in the sort menu,
  previously "Last used") both counted merely opening a place as recency, so
  clicking a row reset its age to "now" and reshuffled the order — the glance
  destroyed the very signal it was after. Both now move only when something
  happens in the worktree: Claude finishes work there, or the branch tip
  changes. Opening a closed place still brings it back into the active group,
  but its age and its order within the group no longer flinch. The Recent
  lens, the Resume list, and ⌘K still count opens on purpose — "where was I"
  is their job, and the Recent lens now labels its rows with that same clock.

## [0.10.0] - 2026-08-09

### Added
- **The Files tab can show gitignored files.** A `◌` toggle in the dock header
  lists them alongside the tracked ones, dimmed and labelled "gitignored" on
  hover, and the choice persists. Everything a session actually produces —
  build output, and this repo's own gitignored planning docs — was invisible in
  a tree that filtered them unconditionally. `.git` stays hidden either way.
- **A place stays lit after Claude finishes there.** The green blinking dot only
  ever answered "is Claude working *right now*" — the moment a task landed, the
  nav forgot it, and "what moved recently" had no answer at all. Places now carry
  a third dot state: a purple ember that appears when a session finishes work and
  decays out over the working day (full with a halo under 15 minutes, dimmer to
  two hours, fainter to twelve, then nothing). It is deliberately not a
  brightness ramp on the green dot — motion stays reserved for "running now", so
  the two can never be confused, including for anyone running with reduced
  motion, where the blink is disabled entirely.
- Merely *opening* a session does not light it. The stamp comes from a session
  that actually went busy and came back out (an idle-but-open session never
  qualifies), so the ember means work happened, not that you looked in. A place
  worked on while the app was closed still lights up on next launch: startup
  backfills the last twelve hours from Claude's own prompt history, ignoring
  housekeeping commands like `/clear`. Sessions run in a repo's main worktree
  count the same as any other place.

### Changed
- "Recent" now means recently *used*, not recently *opened* — the Recent lens,
  the home screen's Resume list, ⌘K's ordering and the nav's recency sort all
  rank on whichever is newer, so a place you prompted in an hour ago outranks
  one you merely clicked into yesterday.

### Fixed
- **The file tree picks up files created while it is open.** A directory was
  listed exactly once: the root when you selected the place, a subfolder the
  first time you expanded it, and never again — the fetch was guarded on
  "children not loaded yet", so a file written after that point stayed
  invisible for the life of the node, and collapsing and re-expanding did not
  help either. Open directories now re-list on the same signal the file viewer
  already re-read on (the backend's poll, so within seconds), and the dock
  header gained a `↻` for when that is not fast enough. Expansion state and
  scroll survive a re-list, and the previous listing stays on screen while one
  runs, so the refresh never blanks the tree.

## [0.9.1] - 2026-08-07

### Changed
- **The app stopped burning power in the background.** It showed up under
  macOS's "Apps Using Significant Energy" while doing nothing, and the cause was
  that it did the same work whether or not anyone was looking at it: a forced
  refresh every 30 seconds fanned out to a git subprocess per place per project,
  measured at ~1.3 spawns per second on an idle machine with the window not even
  frontmost. Every periodic cost now gates on window visibility — the
  `places:changed` refresh, the usage countdown's tick and poll, and the
  five-minute doctor/init sweep — and each one catches up the moment the window
  comes back, which is exactly when a stale view is most obvious. Measured on
  the same workspace, backgrounded and idle: **CPU 3.19% → 0.10%, energy impact
  3.22 → 0.10**, and observed child processes over two minutes 159 → 1. Visible
  and idle, where the app must keep working: **CPU 3.19% → 1.80%, energy impact
  3.22 → 1.91.** The process counts come from a 1 Hz sampler that undercounts
  very short-lived spawns, so treat them as the shape rather than the exact
  figure; the backend's own 3-second tmux poll is not gated by this change and
  is now the largest remaining background cost.
- **A snapshot costs a third of the subprocesses it used to.** None of this
  changes the shelling-out-to-git-and-tmux design; it stops paying twice for
  answers already in hand. One `git status --porcelain=v2 --branch` replaces
  three calls (`rev-parse --abbrev-ref HEAD`, `status --porcelain`,
  `rev-parse @{u}`); one `git log` with a tab-joined format replaces the separate
  `%ct` and `%s` calls; the canonical tmux session check reads the pane list the
  snapshot already prefetched instead of running its own `list-sessions` per
  place; and the BSD-vs-GNU `stat`/`date` probe is now genuinely done once per
  process rather than once per snapshot, with the birth-date lookups memoized
  behind it. **91 → 55 subprocesses for a cold snapshot of a nine-place repo, and
  91 → 32 in the repeat-poll regime the app actually runs in.** `ls --json`
  output is byte-identical to 0.9.0 on a real workspace, verified by diff, with
  one documented exception: a repo with no commits yet whose upstream already
  resolves now reports no upstream, a field nothing consumes.
- A refresh that returns an unchanged workspace no longer replaces state and
  re-renders the tree. The forced 30-second poll produces a byte-identical
  snapshot on an idle machine, and every one of them was rebuilding the nav.
- The terminal cursor stops blinking when the window is not focused. xterm gates
  blinking on its own focus class, which never dropped here: the pane is
  force-focused on mount and on every re-entry, and element focus survives the
  OS window being deactivated — so the cursor repainted twice a second for as
  long as the app was open. The busy-session pulse is stepped rather than
  smoothly interpolated for the same reason: it was driving a compositor frame
  at display rate for as long as any session was working.
- **Creating a worktree says so while it works.** The nav now shows the place
  being created the moment you submit the form, with the form dismissed and a
  spinner on the row, instead of leaving the whole app silent for the seconds
  the work actually takes. It read as hung because nothing anywhere
  acknowledged the click — the form fired its op un-awaited and no part of the
  UI held a pending state. The row hands over to the real one with no gap, and
  a failed create retires it rather than leaving it spinning.
- **`new` on a branch you are inventing contacts the remote once, not twice.**
  It used to fetch `refs/heads/<branch>` — a request that cannot succeed for a
  branch that does not exist yet, which is the usual case — and then fetch the
  base separately, so the common path paid two network waits to learn one
  thing. A single `git fetch origin` answers both questions, taking ~0.8s off
  every such `new`. When the tracking ref is already on disk it still fetches
  nothing at all, as before. Narrowing worth knowing: the single fetch honours
  the repo's configured refspec, so a `--single-branch` clone no longer
  force-materializes a remote branch it was set up not to see — `new` creates a
  local branch off the base there instead. `switch` keeps its own pair of
  targeted fetches for now, so `new` onto an existing worktree that sits on
  another branch still goes through that older path.

### Fixed
- The upstream shown for a place whose remote-tracking branch no longer exists
  (deleted on origin, or never fetched) stays empty, as it was. Worth recording
  because the porcelain-v2 consolidation above nearly changed it silently: git's
  `# branch.upstream` reports the *configured* upstream even when it does not
  resolve, where the `rev-parse @{u}` it replaced reported only one that does.
  `# branch.ab` is the discriminator, and it is free.
- **Release notes render their bold and italics instead of printing the
  asterisks.** The "What's new" sheet parses the changelog itself — sections,
  group chips, hard-wrapped bullets — but its inline pass only knew about
  `code spans`, so every `**lead-in**` in a release since the notes gained them
  came out with the markup showing. Strong and emphasis now render, including a
  code span nested inside a bold lead-in, and the mock changelog carries all
  three so the harness exercises them.
- **Reopening a place is no longer logged as a warning.** Finding the session
  already up is what a durable place IS — the normal outcome, not something to
  act on — but it was emitted at warn severity, and the app logs warnings even
  for commands that succeeded, so every single `open` wrote a `[warn]` line and
  buried the log's real content. It also claimed to be "attaching" on the app
  path, which passes `--no-attach` and embeds the session in its own PTY; the
  message now says what actually happened.

## [0.9.0] - 2026-08-06

### Added
- **AI profiles — per-project Claude rules, skills, MCP servers and model.** A
  profile is a named bundle of rules text, skills, MCP servers, settings and
  model, applied to the `claude` session worktrees launches in a worktree's tmux
  pane. Your normal terminal `claude` is untouched. A profile is either the
  global default or bound to one project, and a project profile REPLACES the
  default rather than merging with it — merging two rule sets produces a third
  one nobody wrote. `WORKTREES_PROFILE=none` opts a single launch out, and
  `worktrees open` from a terminal resolves the same profile the app would:
  one resolver in core, so the CLI and the app cannot drift. The mechanism is a
  `CLAUDE_CONFIG_DIR` swap, verified against claude 2.1.220 — rules ship via
  `--append-system-prompt-file`, MCP via `--mcp-config` plus
  `--strict-mcp-config` when not inheriting globals, which is what lets a
  profile REMOVE a global server. Each profile holds its own credential through
  a one-time `/login` in its pane, because claude derives its keychain service
  name from the config-dir path; worktrees never copies, reads or stores a
  token, which is also why deleting a profile reports the keychain item it
  cannot remove instead of pretending to have cleaned it. It **fails closed**:
  a profile that cannot be materialized opens the pane on a plain shell with
  the reason and does not launch claude, because profiles are usually
  restrictive and "could not apply your profile" must never quietly mean "ran
  without your restrictions". Stated in the UI and in DESIGN.md: a profile
  controls user scope, not the project's — a repo's committed
  `.claude/settings.json`, `.mcp.json` and `CLAUDE.md` still load, and
  `~/.claude/CLAUDE.md` with its @-imports loads regardless, so profiles ADD
  rules and cannot suppress yours. Binding a profile to a repo that already has
  conversations starts a fresh one, since history lives with the profile;
  nothing is deleted, and unbinding brings it back.
- **A skill store (`worktrees skills`)** that treats an installed skill as
  instructions the model will read: capability-shaped frontmatter is surfaced
  for review before install, git installs are pinned to the reviewed commit and
  refuse if the branch moved underneath them, and installing never executes
  anything from the source.
- **`worktrees mcp`, a hand-rolled stdio MCP server** exposing the worktree
  model to a session. Read-only by default; worktree mutations are opt-in per
  profile and the destructive ones are additionally confirm-gated. Hand-rolled
  because rmcp would have taken the CLI from 32 to 124 crates and dragged tokio
  into a sync binary.
- **The usage bars say when the window resets.** Every row in the nav footer
  gains a countdown column: `5h  ▬▬▬  35%  3h 02m`, and the weekly rows read
  `2d 5h` — days and hours, minutes dropped at that scale. The model-scoped
  bucket (Fable) gets the same treatment; a percentage alone never said whether
  it was worth waiting out. Two units, biggest first (`<1m` / `47m` / `3h 02m` /
  `2d 5h`), tabular figures so the column can't twitch as it ticks. The
  countdown runs off the local clock at 15s — `resets_at` is absolute, so the
  rate-limited endpoint keeps its 180s poll untouched. A window whose reset has
  already passed (the statusline snapshot is often that stale) shows a blank
  cell rather than a negative one, and the absolute reset time stays in the
  tooltip.
- **`doctor` now reports files the config never learned about.** Every other
  check is judged *by* `.worktrees.toml`, so a config that stopped being true was
  invisible to all of them: detection ran exactly once, at `init`, and the
  passive hint on `new` only fires for repos that have no config at all. A
  credential added the day after the config was written was therefore
  undetectable, and every worktree silently lacked it. The new `undeclared`
  finding asks the reverse question — what is gitignored, untracked, and named by
  no `[[file]]` entry. Warn for a credential, Info for `.env*`; repo-scoped, so
  it is said once and not once per worktree. It exits 0 by default (drift is the
  steady state); `doctor --strict` promotes the credential warning to a failure,
  alongside `copy-stale`. An undeclared `.env*` stays Info and never fails a run
  — the same asymmetry `--strict` already has with `copy-stale`.
- **`worktrees init --diff`** prints just the `[[file]]` stanzas an existing
  config is missing, as an appendable fragment on stdout — the second look the
  flow never had. `init` refuses to run over an existing config and `--force`
  re-renders from scratch, which destroys every hand-set `mode = "copy"` and the
  comment explaining why. This writes nothing: paths the parser refuses come out
  commented with the reason, exactly as `init` emits them.
- Adding a folder that isn't a git repository now offers `git init` plus an empty
  first commit, instead of refusing with "Not inside a git repository." A repo
  that has no commits yet is spotted in the nav too: the new-worktree form is
  replaced by a "Create initial commit" action, because git cannot branch off an
  unborn HEAD.

### Changed
- **The nav tree now ranks the project above its places.** With one project open
  the header's position carried it; with several, the eye found `★ bug-fixes`
  before it found the repo that owns it — the project name was literally smaller
  type than its own children (13px against a 15px slug, same colour, no rule
  between projects). The name now matches a slug's size at bold weight, projects
  are separated by a hairline, and the header **sticks to the top of the nav**
  while you scroll its places, so a long PINNED list can't orphan its rows.
- **Dormant recedes by fading, not by banding.** The dark full-bleed rectangle
  was darker as designed, but a hard-edged rect reads as a divider rather than
  as depth: it cut across the tree and, sitting last in each project, doubled as
  a false separator competing with the next project header. The group now sits
  at 62% opacity with no fill, and comes back to full on hover, on keyboard
  focus, and whenever the place you're standing in lives inside it. Its caret is
  the same SVG chevron every other group header uses.

### Fixed
- `worktrees new` in a repo with no commits used to fail with git's own riddle
  (`fatal: not a valid object name: 'main'`). It now refuses up front, naming the
  cause and the one command that unblocks it.

## [0.8.0] - 2026-08-03

### Added
- **The dock's Files tab reads documents properly.** Markdown renders (headings,
  nested and task lists, GFM tables, blockquotes, fenced code, links, relative
  images) with a Preview/Source toggle; source files get syntax highlighting and
  a line-number gutter; images show inline over a checkerboard with their
  dimensions, byte size and a fit/1:1 toggle; PDFs, archives, fonts and media
  get a named placeholder with "Open in editor" and "Reveal" instead of a bare
  "binary file".
- **The Files tab lays out to fit.** Past ~620px of dock width the tree moves
  beside the content instead of above it; the divider drags and the ratio
  persists. A header button cycles auto → stacked → side-by-side.
- **Reading mode (⌘⇧E).** The open file expands over the main pane at a proper
  reading measure; Esc or the Collapse button returns. The dock falls back to
  showing just the tree while it is up.

### Changed
- **The dock's file viewer is read-only.** Editing was a plain `<textarea>` with
  a save path; it is now a renderer, and edits go through "Open in editor". This
  removes the save-conflict UI and any chance of the dock clobbering a file the
  agent in the next pane is writing. (`write_file` remains in the backend.)

## [0.7.0] - 2026-08-01

### Added
- **Claude plan usage in the nav footer.** Three hairline bars mirror Claude
  Code's `/usage` panel: the 5-hour session window, the weekly all-models
  window, and any model-scoped weekly bucket (e.g. "Fable"), colored by the
  severity Anthropic reports (normal / warning / exceeded), with reset times in
  the tooltip. Data comes from the same endpoint the `/usage` panel uses,
  authenticated with the Claude Code login already in the macOS Keychain — the
  first fetch may show one Keychain prompt. If that's unavailable the app falls
  back to the statusline snapshot in `~/.claude/widgets/rate_limits.json`
  (rendered dimmed), and with no source at all the widget simply stays hidden.
- `.nvmrc` (22.13.0 — the floor pnpm 11 requires). `make install-app` checks the
  active Node against it up front rather than letting pnpm fail with its own
  version error minutes into the cargo build.

### Fixed
- Removing a place from the app always failed with `invalid args 'delBranch' for
  command 'remove_place'` and never reached the CLI. The frontend passed the flag
  as `del_branch`, but Tauri renames Rust snake_case parameters to camelCase
  across the IPC boundary. The mock harness now rejects the wrong spelling the
  same way the real backend does — it previously ignored the flag entirely, which
  is why the bug survived headless testing.
- The "Not configured" banner no longer sticks for the rest of the session once a
  `.worktrees.toml` appears from outside the app (a merge, a pull, or the CLI's
  `init`). The suggestion probe rides the same five-minute sweep as doctor instead
  of running once per project at startup.
- **AI profiles.** Settings → AI profiles lets you define what a worktrees-launched
  `claude` runs with — rules text, skills, MCP servers, model and settings — instead
  of your global `~/.claude` setup. Your normal terminal `claude` is untouched. A
  profile can be the global default or bound to one project (a project profile
  replaces the default; the two do not merge), and `WORKTREES_PROFILE=none` opts a
  launch out entirely. `worktrees open` from a terminal applies the same profile the
  app would — the CLI and the app share one resolver, so they cannot drift.
- **Each profile signs in once, on its own.** claude keys its saved sign-in to the
  config directory it is given, so a profile's first launch shows
  `Not logged in · Run /login` in the pane and stays signed in afterwards. worktrees
  never copies, reads or stores a credential to make this work. The profile list
  labels a never-launched profile "needs sign-in" so that first pane does not read
  as broken.
- **A skill store.** `worktrees skills add <dir|--git URL>` (and the same in the UI)
  installs Claude skills that profiles can enable. Because an enabled skill's
  description is loaded into every session before anything invokes it, installing one
  is closer to running someone else's prompt than to copying a file — so anything it
  asks for beyond reading files (`allowed-tools`, `hooks`, executables) is shown
  before it lands, git installs are pinned to the reviewed commit and refuse to
  install if the branch moved, and installing never runs anything from the source.
- **`worktrees mcp`** — an MCP server over stdio, so a Claude session can drive the
  worktree layer as tools instead of raw git. Read-only by default; worktree
  mutations are opt-in per profile and removing a worktree additionally requires
  explicit confirmation.
- **A "restart to apply" badge** on a live session whose profile has been edited
  since it started. It covers rules, model, MCP and settings — skill edits already
  reach a running session, so it does not claim them.

### Notes
- A profile controls the USER scope, not the project scope: a repo's own committed
  `.claude/settings.json`, `.mcp.json` and `CLAUDE.md` still load. Your global
  `~/.claude/CLAUDE.md` also still loads — a profile ADDS rules, it cannot suppress
  your own.
- Binding a profile to a repo that already has Claude conversations starts a fresh
  one, because history lives with the profile. Nothing is deleted; unbind and the
  old conversation comes back. The picker says so before you choose.
- If a profile cannot be prepared, the pane opens on a plain shell with the reason
  rather than launching claude without it — profiles are often restrictive, and
  "could not apply your profile" must never quietly mean "ran without it".

## [0.6.0] - 2026-08-01

### Added
- **Terminal tabs can be named.** Double-click a dock terminal tab to rename it
  (Enter saves, Esc cancels). Names belong to the place and survive quitting the
  app — the shell itself doesn't, so a named tab comes back as a fresh shell
  under the same name. Closing a tab forgets its name.
- **The nav's tree guide lines are optional.** Settings → Navigation → "Tree
  guide lines" turns the 1px rails connecting a project to its places off;
  indentation still carries the depth.
- **The app says when tmux is missing.** A banner above the top bar names the
  problem (`brew install tmux` on macOS) instead of leaving every place looking
  dead for no stated reason. Its `Re-check` button re-resolves the app's PATH,
  so a tmux installed while the app was open is picked up without a restart —
  the places refresh and sessions light up on the spot.

### Changed
- **Settings has categories now.** The sheet's single 12-section scroll became
  eight categories behind a category rail (Appearance, Terminal, Navigation,
  Commands, Behavior, Updates, Data & Logs, Shortcuts), and the sheet is wider.
  Every setting kept its behaviour — it just has an address now. The Updates
  category shows the update badge on its rail entry.
- The Logs tail pane in Settings is substantially taller — 200 lines of tail in
  a pane that showed eight of them was a reading slit, not a log view.
- **The installer now requires tmux.** A place *is* a tmux session, so
  installing without it produced a half-working tool. `install.sh` stops when
  tmux is absent: on macOS it offers to run `brew install tmux` (with a terminal
  attached to ask on), and on Linux it prints your distribution's exact install
  command. The CLI's own runtime behaviour is unchanged — `new` still degrades
  to `--no-tmux` if tmux disappears later.

### Fixed
- **Creating a place from the app now opens a single pane, like reopening one.**
  New places came up with the AI pane squeezed next to a spare shell, while
  reopening the same place gave Claude the full width — the same place looked
  different depending on how you got there. `new` learned `--no-spare` (which
  the app passes) so both paths agree. Dependencies are no longer auto-installed
  in that second pane; install them in the dock's Terminal tab — the command
  that would have run is printed for you. The CLI is unchanged: a bare
  `worktrees new` still splits the spare shell and installs deps there.
- The app's PATH fixup now always appends the standard install dirs
  (`~/.local/bin`, `~/bin`, `/opt/homebrew/bin`, `/usr/local/bin`) after the
  login shell's PATH, not only when the shell probe fails. A profile that never
  runs `brew shellenv` used to hide a brew-installed tmux from the GUI app.

## [0.5.0] - 2026-07-29

### Added
- **Right activity rail.** The dock's Files/Terminal picker now lives in its own
  rail on the right edge, mirroring the lens rail on the left. Clicking the
  active icon collapses the dock, so the toolbar's panel button is gone. The
  rail is always there — with no place selected its icons explain why they're
  unavailable rather than disappearing.
- **Branch switcher offers the repo's branches.** The status-bar field became a
  combobox: filter as you type, ↑/↓ and Enter to pick, and a `create <name> off
  <base>` row when what you typed doesn't exist yet. Remote-only branches are
  listed too (picking one tracks it). Typing a name and pressing Enter still
  works exactly as before.

### Changed
- **Dock shells no longer run under tmux.** Each Terminal tab is now a login
  shell this app owns directly, which means C-b reaches your shell instead of
  tmux, scrollback works with the mouse wheel instead of copy-mode, and the tab
  works even without tmux installed. Shells survive closing the dock, flipping
  tabs and switching places — their output is replayed when you come back — but
  they no longer survive quitting the app, and they are no longer
  `tmux attach`-able from a bare terminal. A shell that exits keeps its tab and
  offers a restart. The place's own session is unchanged: still tmux, still
  durable, still attachable. Leftover `~term` sessions from previous versions
  are cleaned up automatically.
- **Icons are a real set.** The chrome's Unicode glyphs (which picked a
  different font each, so weights and sizes disagreed) are now inline SVG. The
  two panel toggles say which panel they act on, and the dock toggle is no
  longer visually identical to the Places lens.

### Fixed
- The dock was capped at 680px, stranding most of a fullscreen window; its width
  now scales with the window. Side panels also re-fit when the window resizes, so
  a window restored smaller than the one your widths were saved from no longer
  overlaps its own toolbar — the dock steps aside and returns when there's room.
- The nav's ↑/↓ arrows now measure against the repo's base branch (origin/main)
  instead of the branch's own upstream. Updating a branch from main now reads as
  in sync; previously a pushed branch that merged main in showed hundreds
  "ahead" (the merged commits counted as unpushed), and branches with no
  upstream showed no arrows at all. The (main) row still works as a pull
  counter.
- Manual sort ("drag rows") actually drags now — Tauri's native drag-drop
  handler was intercepting HTML5 drag-and-drop in the app window.

## [0.4.0] - 2026-07-28

### Added
- Right dock (⌘J, or the panel button in a place's toolbar): a collapsible,
  resizable side panel with two tabs. **Files** browses the worktree as a lazy
  tree (honouring .gitignore) — click any file to view it, and edit it inline
  with ⌘S to save (binary and very large files stay read-only; "Editor" still
  opens your external editor). **Terminal** runs one or more live shells
  alongside Claude — add tabs with ＋ or ⌘⇧T, close them individually, or close
  them all. Each shell is its own tmux session, so they survive app restarts,
  are `tmux attach`-able from a bare terminal, and the open tabs are restored
  from the live sessions next time. The dock's width and last-used tab persist.
- **Per-project setup (`.worktrees.toml`).** A repo can now declare, in a
  committed file, the untracked things every worktree of it needs: which
  gitignored files to link (or copy) from the main checkout, a port map so two
  stacks can run side by side, and a docker-compose project name per place.
  Creating a worktree materializes all of it. This replaces the per-repo shell
  script most people were maintaining next to this tool, and closes the failure
  it kept causing: a credential added after a worktree existed was missing from
  it, silently — an Android build with no `google-services.json` gets no push
  token and reports no error.
  - `worktrees init` inspects a repo that has never heard of the tool and prints
    the config it would write, asking before writing anything. It flags
    credential files louder than `.env`s, because those are the ones that fail
    without saying so.
  - `worktrees relink` re-applies the file plan to worktrees that already exist,
    so adding an entry doesn't strand every place you already had.
  - `worktrees provision` allocates or repairs a port slot and writes
    `.worktree.env`.
  - `worktrees doctor` reports drift — a missing link, a dangling one, a real
    file shadowing a declared link, a port slot claimed twice, a place with no
    slot at all — and exits non-zero so CI can gate on it.
  - A file that already exists where a link belongs is **reported, never
    overwritten**. The tool it replaces silently destroyed it.
  - Nothing in the config is ever executed. A cloned repo can describe its
    structure; it cannot supply a command for the tool to run.
- **Project settings sheet in the app.** Open it from a project's context menu
  to see what the project declares, a health badge with the current findings,
  and Relink / Provision buttons. Places that have drifted get a ⚑ in the nav.
  A project that qualifies for a config but doesn't have one gets a dismissible
  suggestion.

### Changed
- The app now opens a place's tmux session as a single pane (Claude only) so it
  gets the full width — the scratch shell that used to share the split moved to
  the new dock's Terminal tab. The `worktrees` CLI is unchanged: `new` still
  splits a second pane for the dependency install.

## [0.3.2] - 2026-07-28

### Added
- Quick switcher: press ⌘K anywhere — even with the terminal focused — to
  fuzzy-jump to any place across every project. Type to filter (matches slug,
  branch, project, or note), arrow keys to move, Enter to jump, Esc to close;
  open it with no query and it lists your most recent places. Works with the
  nav collapsed, and each row shows the same working/needs-input dot as the nav.

## [0.3.1] - 2026-07-27

### Fixed
- The green "working" dot now tracks whether Claude is actually working, not
  whether you recently touched the session. It read a tmux activity timestamp
  that only moves when you attach or type — so it would fade a few seconds after
  you looked away even while Claude kept going, and it lit up for plain shell
  typing. It now reads Claude's own per-session state: a green blinking dot while
  Claude is working, a steady amber dot when it's waiting on you (a permission or
  dialog prompt), and nothing when it's idle — on the nav row, the project
  folder, and the Home screen alike.

## [0.3.0] - 2026-07-27

The settings release: a Settings pane that finally does what its controls say,
keyboard shortcuts that actually fire, and a batch of silent failures made loud.

### Added
- Nav: a Home entry at the top (app logo + one-click "Open a project" on the
  Home screen), folder icons on project rows, deeper nesting with more
  generous indent, and a right-aligned age column on place rows.
- System theme: pick WHICH light/dark pair "System (match macOS)" flips
  between (Settings → Theme → Light ↔ dark pair).
- Keyboard shortcuts: ⌘, opens Settings, ⌘1 jumps Home, ⌘2 / ⌘3 / ⌘4 jump to
  Places / Recent / Attention (keyboard selection always reveals the nav,
  never collapses it), and ⌘E opens the current selection in your editor. A
  read-only Shortcuts section in Settings lists every one of them.
- Settings → Commands: a "Resume Claude conversation on open" toggle. Turn it
  off and a single click opens a fresh session; right-click then offers "Open
  with resume" for the times you want to pick up where you left off. The
  effective AI command and resume argument are shown read-only, with a
  "Reveal config file" button — the config is shared with the CLI.
- Settings → Git: "Auto-fetch origin" (Off / 5 / 15 / 60 min) keeps every
  project's ahead/behind counts and the Attention lens fresh in the
  background, hardened so a credential prompt can never hang the app. A
  "Fetch origin" right-click verb on projects does the same on demand.
- Settings → Commands: an external terminal command with a `{session}` token
  (e.g. `ghostty -e tmux attach -t {session}`) adds "Open in terminal app" to
  a place's right-click menu — hidden until you configure it.
- Settings → Startup: "Restore last place on launch" reselects the place you
  left off on (it selects, nothing more — it never auto-starts a session).
- Settings → Version: a "Release notes" button reopens the notes sheet on
  demand, showing the full released history (not just the unseen slice), and a
  "Check for updates at launch" toggle.
- Settings → Logs: "Copy diagnostics" — one offline click assembles the app
  and CLI versions, the GUI's real resolved PATH, git/tmux locations, your
  effective AI config, and the last 200 log lines, ready to paste into a bug
  report.
- Settings → Data: reveal the settings file in Finder, and a two-click "Reset
  to defaults".
- Removing a worktree now offers "Confirm remove + branch" alongside the plain
  remove. Branch deletion uses git's merged-only guard (`git branch -d`), so
  it can never throw away unmerged work.

### Changed
- "What's new" renders formatted release notes — version headers, colored
  Added/Changed/Fixed tags, unwrapped bullets, `code` spans — instead of the
  raw changelog markdown.
- The green dot now means one thing: this session is working right now (tmux
  output within the last few seconds). Idle-but-open sessions show no dot; a
  busy place also badges its project's folder icon. The purple ✦ "AI session"
  glyph is gone — it was true for nearly every place, so it said nothing.
- The topbar remove action now reads "Remove worktree…" (was "Remove
  place…"), matching the right-click menu.

### Fixed
- The "Window default" size inputs did nothing — they were saved but never
  applied to a window. Removed.
- "Remove from workspace" could fire with zero confirmation from two different
  surfaces; both now arm on the first click and remove on the second. A
  subtler leak also let an armed "Confirm remove?" survive closing the ⋯ menu
  and then fire on a single click much later — that's fixed too.
- Copy actions failed silently — a stale clipboard with no signal that
  anything went wrong. Copy failures now surface.
- Enter could quietly do nothing. A tmux session that failed to start reported
  success everywhere (UI, exit code, and log alike), and a session running
  under a non-canonical name made a live place read as down so its terminal
  never mounted. Both are now loud and visible.
- Creating a worktree for a branch that already lived in another place could
  select a place that didn't exist, leaving the pane blank. The app now
  selects the place the engine actually used.
- Creation and switch failures used to show progress-looking lines instead of
  git's real complaint; git's actual reason now reaches the error banner and
  the log.
- Editor commands containing spaces or quotes (`open -a "Visual Studio Code"`)
  now work, and the new terminal command uses the same quoting.

## [0.2.4] - 2026-07-26

### Added
- Themes: the Settings theme picker grows from one option to seven — System
  (follows macOS light/dark), Tokyo Night (the existing default), Tokyo Night
  Day (the new light mode), Catppuccin Mocha, Catppuccin Latte, Nord, and
  Gruvbox Dark. Every palette uses the official upstream colors,
  contrast-verified for readability on every surface, and the embedded
  terminal recolors to match, including a full per-theme ANSI palette so
  colored terminal output stays legible on light backgrounds.

## [0.2.3] - 2026-07-26

### Fixed
- Embedded terminal drew `…`, `✻`, spinners, and other non-ASCII glyphs as
  underscores: the app attached tmux without a UTF-8 locale (GUI apps get
  launchd's bare environment), so tmux deemed the client non-UTF-8 and
  substituted `_` for every cell without an ACS line-drawing fallback. The
  embedded client now attaches with `tmux -u`, and the app sets a UTF-8
  `LANG` at startup when none is present (also covers the tmux server when
  the app is the first tmux invocation). Reopen embedded panes to pick it
  up — session content was never corrupted.

## [0.2.2] - 2026-07-26

### Added
- Nav preferences: show/hide the Active / Idle / Dormant tiers (Settings →
  Nav tiers), and a sort control in the nav header — Last used, A–Z, or
  Manual with drag-to-reorder (order remembered per project).
- Release notes on update: the first launch of a new version shows a
  "What's new" sheet with the changes since the version you were on
  (offline — the changelog ships inside the app).

### Fixed
- Embedded terminal artifacts: tmux sized windows to the SMALLEST attached
  client and only redrew that region, leaving stale "undeletable"
  characters when a bare `tmux attach` ran alongside the app. Sessions now
  use `window-size latest` + `aggressive-resize` (session-scoped; your
  global tmux config is untouched).
- CI actions bumped off deprecated Node 20.

## [0.2.1] - 2026-07-25

The self-updating release: from here on, updates are one click inside the app.

### Added
- **App self-update**: releases ship minisign-SIGNED app bundles + a
  `latest.json` updater manifest; Settings → Version gains "Update app → vX"
  (verify → download → swap → relaunch) next to the existing "Update CLI"
  button. The ⚙ badge covers both.
- The curl installer now OFFERS the desktop app on macOS (`worktrees.app` →
  /Applications, checksum-verified, quarantine-stripped on explicit opt-in;
  `WORKTREES_INSTALL_APP=1` / `--with-app` for non-interactive). `make
  install-app` builds + installs from a clone.
- Persistent app log (`~/Library/Logs/net.casadelvalle.worktrees/app.log`):
  every op result, terminal/updater failures, frontend errors, panics, and a
  startup line with version + resolved PATH. Settings → Logs opens the folder
  or tails it. "Check for updates" now acknowledges its result.

### Fixed
- GUI-launched apps inherited launchd's bare PATH (no homebrew → no tmux):
  every place looked dead in the installed .app. The real PATH is resolved
  from the login shell at startup.
- Nav tree: nesting is now DRAWN — per-level plumb-line rails with a lit
  ancestor trail on selection, the (main) row's dot in the project header's
  dot column, a recessed Dormant band, and a tighter indent (rails carry the
  structure, slugs keep their width).
- Settings → Logs "Open folder" was silently rejected by the capability
  system (opener:default has no open-path); now reveals app.log in Finder.

## [0.2.0] - 2026-07-25

The Rust release: one compiled engine behind both the CLI and a desktop app.

### Added
- `worktrees ls --json` (also `WORKTREES_JSON=1 worktrees ls`): a machine-readable
  snapshot (`schema_version` 1) of every place — the main checkout first, then each
  worktree with live derived state (branch/detached, dirty + file count, ahead/behind
  vs upstream, tmux session up/down, last commit, install command, Claude-session
  presence, and a computed `lifecycle_effective`). The human `ls` table is unchanged.
- `worktrees close <name> [name...]` — end a place's tmux session; the worktree,
  branch, and declared state all stay (the inverse of `open`). Resolves a branch to
  its holder worktree, closes adopted sessions (a pane cwd'd in the worktree under
  another name), and `close main` targets the main checkout — unless a worktree is
  literally named `main` (the directory wins).
- **Desktop app** (Tauri, links the engine in-process): multi-project nav tree with
  lifecycle groups (Pinned/Active/Idle + a Dormant fold), embedded tmux terminals
  (attach-not-own), create/switch/close/remove and lifecycle/pin/note from the UI,
  right-click context menus (Enter, open fresh, close session, copy attach command,
  new worktree off a branch, open on GitHub, reveal in Finder, open in editor…),
  a collapsible rail-only nav (⌘B), persisted Settings (UI font scale, terminal font,
  density, nav width, editor command), auto-resume of an existing Claude conversation
  on open, live refresh, and an in-app update check (Settings → Version) that can
  update the installed CLI via the pinned-tag installer.
- Declared lifecycle store (`.worktrees.places.json`, schema-versioned plain JSON):
  saved/archived/abandoned/closed + pin + note, reconciled with live tmux state.

### Changed
- The CLI is now a compiled Rust binary (`crates/worktrees-cli`), behavior-identical
  to the original bash version (gated by the same bats suite — now 137 cases — plus
  real-tmux smokes). `install.sh` fetches a prebuilt binary per platform (macOS/Linux,
  x86_64/arm64) or builds from source with `cargo`; `make install` compiles +
  symlinks the release binary; `bin/worktrees` is a shim that runs the built binary
  from a clone. The legacy bash implementation was retired at full parity.
- Snapshot reads are parallel (bounded fan-out per place and per project) — big
  monorepos with many worktrees list in ~max(latency) instead of sum.
- tmux kill targeting is exact-match only (`-t =name`); the prefix-match fallback
  that could hit a sibling session (`api` → `api-fix`) is gone.

### Fixed
- Claude project-dir detection now mangles every non-alphanumeric character
  (matching Claude Code), so resume detection works for paths with `_` etc.

## [0.1.0] - 2026-07-12

### Added
- Initial release: `new`/`co`, `switch`, `open`, `ls`, `rm` — git-worktree-per-branch
  workflow with a tmux session per worktree (pane 0 AI CLI, pane 1 dependency install + shell).
- Configurable AI pane: `--ai` flag, `$WORKTREES_AI_CMD` (deprecated alias
  `$WORKTREES_CLAUDE_CMD`), `ai_cmd` in `~/.config/worktrees/config`; default `claude`,
  `none` for a plain shell. Resume arg configurable (`$WORKTREES_AI_RESUME_ARG` /
  `ai_resume_arg`, default `-r`).
- Namespace prefix: `$WORKTREES_PREFIX` > `.worktree-prefix` file > user config > repo dir name.
- Runs on stock macOS bash 3.2 and Linux; git ≥ 2.23; tmux optional (≥ 1.9) — `new`
  degrades to `--no-tmux`, `open` requires it.
- `install.sh` curl installer (release-pinned, checksum-verified, `~/.local/bin`) and
  `make install` (symlink) for clones.

### Provenance
Extracted from the Casa del Valle monorepo's `scripts/worktrees.sh`, minus its
docker/stack-mode and AI-question features.
