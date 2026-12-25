---
title: "Proposal — layouts for the web edition: iPhone, iPad, desktop browser"
---

# The web edition on an iPhone, an iPad and a desktop browser

**Status:** findings and proposal, 2026-12-24. The first iPhone layout is on
main (#828), so the iPhone findings below describe the page before it. The iPad
and desktop layouts are not started. The iPhone version follows the suggested answers to choices 1 to 3 until
David decides; 4 and 5 are not built. Every name in the pictures is sample data.

## The short version

- **iPhone: reading and chatting work; most of the rest does not.** Files,
  the extra terminals, Docs, Plan and Pull requests cannot be opened at all.
  Nothing behind a right-click can be reached. The agent's terminal opens
  with the keyboard over its lower half.
- **iPad: close.** Sideways, three columns fit and work. Upright, the side
  panels work only while Places is closed, and the keyboard hides the box you
  type in. Right-click menus cannot be reached.
- **Desktop browser: works.** What is missing is what people expect from a web
  page: Back, links and bookmarks.
- **One thing affects all three:** a browser and the Mac app save the same
  settings file, whole. Whichever saves last wins.
  *(Fixed in #828: a save now changes only what that window changed.)*

## How this was checked

| What | How |
|---|---|
| Long press, the keyboard, page size, tapping | Safari on iOS 27.2, in the iPhone 17 and 11-inch iPad Air simulators, with sample data |
| Every control's size and whether it can be tapped | Playwright's WebKit at 390×844, 390×664, 844×390, 820×1180, 1180×820 and 1280×800 |
| Scrolling the terminal, browser shortcuts, Back, shared settings | Read in the code, not tried |

**Not checked:** a real iPhone or iPad, a real agent's terminal in iOS Safari,
sign-in on these screens, a keyboard attached to an iPad, dragging dividers by
finger, and Android.

## iPhone

![Four iPhone screens as they are today](img/web-layouts/found-iphone.png)

**Works:** Home, opening Places, opening a lane, reading the chat, typing and
sending, switching between Chat and Terminal, Settings.

**Cannot be reached:**

- **Files, Terminal (your own shells), Docs, Plan, Pull requests, Workspace.**
  Their icons are drawn but off, because a panel needs a window 748 wide.
- **Every right-click menu.** A long press in iOS Safari selects text and never
  asks for a menu. So a lane cannot be renamed, pinned, closed, removed or
  given another agent.
- **Terminal history.** It scrolls only from a mouse wheel.
- **Esc, Tab, Ctrl and the arrows.** The iOS keyboard has none of them, and
  agents ask questions that need them.

**Awkward:**

- Opening a lane on its terminal brings the keyboard up at once. It covers 330
  of the page's 714 points, which is where an agent draws its input. iOS does
  not tell the page to shrink, so the terminal stays full size behind it.
- Typing in chat pushes the header off the top of the screen.
- Two icon strips take 88 of 390 points, and the usage bar another 25 down the
  page.
- The lane's name is cut to nothing beside "live" and "restart to apply".
- Nearly every button is under half of Apple's 44-point minimum. In Places,
  "new worktree" (23×13) sits beside "remove project" (19×13).
- Hints name keys a phone lacks: "esc hide", "⌘B pin", "Shift+Enter".
- Turned sideways, Places takes 300 points and the messages get about 200 of
  height.

### Proposed

![Mock-up: Places, chat, terminal with a key row, and a place's menu](img/web-layouts/mock-iphone.png)

- **One thing on screen at a time, full width.** Both icon strips and the usage
  bar go.
- **A bar at the bottom:** Places, Agent, Files, Terminal, More. More holds
  Docs, Plan, Pull requests, Workspace, Home, New project and Settings.
- **A header that always shows the lane's name**, a way back, and ⋯.
- **⋯ opens what a right-click opens on the Mac**, as a sheet from the bottom.
  Rows in Places have one too.
- **The page shrinks to the space above the keyboard**, so the header and what
  you type into are both on screen. The bottom bar steps aside while you type.
- **Over the terminal's keyboard, a row of keys:** esc, tab, ctrl, arrows, and
  one that puts the keyboard away.
- **The keyboard waits for a tap.** Opening a lane never raises it.
- **A finger scrolls the terminal's history.**
- Everything you tap is 44 points high.

## iPad

![iPad upright: the keyboard over the message box, and Files beside the chat](img/web-layouts/found-ipad.png)

**Works:** Home. Sideways: Places, chat and Files side by side. Upright: chat
and one panel, while Places is closed.

**Cannot be reached:** right-click menus by finger, and terminal history. With
Places open and upright, every side panel. On an iPad mini upright (744 wide),
the side panels at any time.

**Awkward:** upright, the keyboard opens with the lane and hides the message
box completely. The lane's name is cut to "mess…". Buttons are as small as on
the phone.

### Proposed

![Mock-up: iPad upright and sideways](img/web-layouts/mock-ipad.png)

- **Sideways:** today's three columns.
- **Upright:** Places slides over the page and closes when you pick a lane, so
  a side panel always has room, on the mini too.
- **Shared with the iPhone:** ⋯ in place of right-click, the page shrinking
  above the keyboard, the terminal key row, finger scrolling, no keyboard until
  you tap, bigger buttons.
- **With a keyboard and trackpad attached** it behaves as the desktop does.
- **In a narrow split view** it uses the iPhone layout.

## Desktop browser

![The desktop browser today](img/web-layouts/found-desktop.png)

**Works:** all three columns, right-click menus, the terminal, the side panels.

**Awkward:**

- **Back leaves the page.** There is one address for everything, so a lane
  cannot be linked, bookmarked or opened in a second tab.
- **Some shortcuts belong to the browser.** ⌘N and ⌘T open a browser window
  and tab, not a worktree and a terminal.
- **Reveal in Finder and Open in editor** cannot work from another machine.
  They are refused today; they should not be offered.

### Proposed

![Mock-up: a desktop browser with an address per lane](img/web-layouts/mock-desktop.png)

- **The Mac app's layout stays.**
- **An address per lane,** so Back, Forward, bookmarks and tabs work.
- **The tab's title** names the lane and counts the agents waiting on you.
- **Other shortcuts** for the ones the browser keeps, shown in the menus.
- **What only works on the Mac is hidden.**

## What the Mac app would see

| Change | Mac app |
|---|---|
| iPhone layout | Nothing. It is drawn only on a touch screen under 600 wide or on a phone turned sideways. The Mac window is never narrower than 900 and has no touch screen |
| iPad layout | Nothing. Touch screens only |
| Addresses, tab title, browser shortcuts | Nothing. Web edition only |
| Separate layout settings for each device (choice 1) | A phone would no longer be able to change what the Mac shows |

The code is shared, so each step carries a check that the desktop layout is
unchanged.

## Choices for David

1. **Should each device keep its own layout?** Today, opening Files on one
   changes what the other shows next time it starts, and two open at once can
   undo each other's settings. *Suggested: yes, for what is open and which lane
   you were in. Theme and the rest stay shared.*
2. **Are Places, Agent, Files, Terminal and More the right five** for the
   bottom of the phone? *Suggested: yes. If you rarely open a shell from the
   phone, Pull requests could take Terminal's spot.*
3. **Should a lane open on Chat on the phone,** even if the Mac last showed its
   terminal? *Suggested: yes, once choice 1 is in. Until then it opens on
   whatever was last used.*
4. **May addresses contain project and lane names?** They would show in browser
   history. *Suggested: yes; the site is only on your own network.*
5. **Do you want an icon on the Home Screen** that opens without Safari's bars?
   It gives the page about 100 more points. *Suggested: yes, after the first
   version, once sign-in has been tried on a real iPhone.*

## Order

1. iPhone, first version (done, #828).
2. David tries it on a real iPhone.
3. iPad, which reuses most of it.
4. Desktop browser: addresses first.
