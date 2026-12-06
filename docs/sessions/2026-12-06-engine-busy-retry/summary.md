# Engine busy: from a bare toast to a request that waits and is sent again

- **Date:** 2026-12-03 to 2026-12-06
- **Place:** `weird-busy-message`
- **Branches:** `weird-busy-message` (PR [#748](https://github.com/penard-monkey/worktrees/pull/748), squash `e3906c43`), `feat/engine-busy-retry` (PR [#762](https://github.com/penard-monkey/worktrees/pull/762), squash `996733a1`)
- **Release:** none yet (both under `[Unreleased]`)
- **Planning files:** `planning.tar.gz` beside this summary (the #748 investigation's plan; the #762 work was briefed by `(main)` and has no plan of its own)

## What shipped

**#748: congestion in the bottom rail.** A request refused `busy` showed a bare
"busy" toast. Now:
- The bottom rail shows "Engine busy · N requests refused · <command>", with a dismiss button.
- Its hover gives the time and the outstanding count.
- No arguments are kept.

Files: `app/src/ipc.ts` (`engineBusyState`, `listenEngineBusy`, `clearEngineBusy`), `app/src/App.tsx`, `app/src/App.css`.
Checks: `app/scripts/engine-busy-browser.mjs`, `transport-check.mjs`.

On review, the rail's words moved to `--txt-hi` and the hue into a 7 px `--warn` dot ("an accent token is a FILL, not text"). The browser check now holds the text to 4.5:1 in all six themes, against the strip's composited background.

**#762: a request refused `busy` waits and is sent again** (`app/src/ipc.ts`, the one door):
- **Retry:**
  - A `busy` refusal is held and resent, no sooner than a backoff (100 ms doubling to 1.6 s).
  - It goes once per reply that comes back (`credit`), or once when nothing is in flight. With no reply to wait for, it goes anyway after 1.6 s.
  - Past 15 s from the first refusal, the caller gets `busy` and the rail calls the request refused.
  - Only `busy`: `rate` and `start-budget` reject at once.
- **Streams** (`STREAM_ROWS`, keyed like serve's `dispatch::lane`) have ONE request in flight at a time, always:
  - Writes waiting together go as one write, up to 256 KiB.
  - A write given up as `busy` takes the keys queued behind it with it, except `term_close` and `shell_detach` (`ENDS_STREAM`).
- **Reads:** a held read (`READ_ROWS` minus `JOIN_NEVER`) is joined by an identical read, unless the held one is already being resent.
- **Lost connection:** a lost or reconnected engine rejects what is held. Nothing is resent on a new connection.
- **Rail:** "Engine busy · waiting to send N".
- **Checks:** `engine-route-check.mjs` holds `READ_ROWS`, `STREAM_ROWS` and `streamOf` against dispatch.rs. `transport-check.mjs` has cases (a) to (n) on its virtual clock.

## Decisions

- **Hold in the client, no serve change.** serve answers `busy` only at admission:
  - `budget.rs` `admit_at` and `take_input`.
  - `conn.rs:1464`, where `lanes.run` hands the job back unrun.

  The body never ran, so a resend cannot do an act twice. This was confirmed in code, and again by review.
- **Client-serial streams, always, not only after a refusal.** Serve admits frames as they come, so a key sent while the one before it was being refused could be admitted first. Only one-in-flight per stream guarantees order without a protocol change.

  The cost was measured (see Verification): about +100 ms median and +200 ms p95 on a 200 ms round trip, invisible on loopback and LAN. The owner approved client-serial on 2026-12-06.
- **Polls coalesce, not opt out.** Identical held reads share one request. That needs no call-site change and can't be forgotten by a new poll.

  Mutations are never joined. Two reads are excluded because they make something new on every call: `new_profile_id` (a new id) and `open_docs_viewer` (a viewer).
- **Pace by replies, not by the backoff tick.** The first version resent everything on the same tick: 400 requests at once took 6.6 s and serve counted 2,772 refusals. Pacing by replies took the same flood to 1.06 s.

## Dead ends / gotchas

- **The release app LOSES keys under congestion, and this is what #762 fixes.** In the VM, a second client flooded serve while text was typed into the app:
  - 0.57.0 lost 679 of 2,400 bytes. serve.log said `client 2: in_flight cleared; 1167 request(s) refused`, and the page logged `ui: unhandledrejection: busy`: its pipelined fire-and-forget `term_write`s had piled past the cap.
  - The branch build lost nothing, and its connection never reached the cap.
- **macOS's tty refuses a line over 1,024 bytes** (`MAX_CANON`). A long typing test without newlines stalls in `cat`: tmux's own `send-keys QQ Enter` is dropped too, and only Ctrl-C gets through. It looks exactly like a client that stopped sending. Put a newline in any typed payload under 1 KB.
- **transport-check's `loadIpc` was never fresh per call.** esbuild strips the random comment that was meant to make each `data:` URL unique, so every load shared one module. The hold's per-stream state leaked between tests. The marker is now a statement.
- **A virtual clock that jumps to the end before firing timers** lands a timer armed inside the jump later than real time would. Advance in steps when a timer re-arms.
- **My merge of origin/main dropped two CHANGELOG bullets** (#757's, #758's). I compared main against #748's content instead of the MERGE BASE, so main's own additions looked like nothing. Review caught it. Audit a merge with `git diff origin/main HEAD -- <file>` and read every `-` line, including ones starting `--` (my first grep, `^-[^-]`, skipped exactly those bullets).
- **A misdirected first run in the VM:** `$V type` typed into the app before the terminal had focus, and a stray Ctrl-D ended the session. Click into the xterm and confirm with `capture-pane` before typing.

## Verification

- **Gates** (both PRs, latest on `969121d6`):

  | Gate | Result |
  |---|---|
  | `tsc --noEmit` | 0 errors |
  | `app/scripts/*-check.mjs`, from the repo root in a loop | 115 pass |
  | `transport-check.mjs` | 405 ok |
  | `cargo test -p app --lib` | 87 passed |
  | `cargo test -p worktrees-api`, without `WORKTREES_VIEWER_JS` (on #748) | 422 passed |
  | `engine-busy-browser.mjs` | Chromium and WebKit at 720 and 1440 px |

- **Red runs.** Every new transport case was shown red first, against the previous commit or under a mutation:
  - no stream queue, no join, no join-at-refusal, no dropHeld, rate treated as busy, no room gate, no credit, no deadline, args in the rail, no coalescing, the 256 KiB cap;
  - stale join, retry without credit, keys after a hole, a resize between writes, queued requests on a lost engine, a non-busy error on the in-flight request, close and detach after a hole.
- **Flood** (isolated serve from `server-stack.sh`, private tmux): 400 `tmux_check` requests at once against loopback's cap of 64.

  | How sent | Result | Time |
  |---|---|---|
  | Raw socket, no hold | 64 ok, 336 `busy` | — |
  | Through the hold, identical requests (held as one) | 400 answered | 305 ms |
  | Through the hold, distinct requests | 400 answered | 1.06 s |

- **Latency** (a delay proxy, +100 ms each way, 200 keys into a dock shell; median / p95):

  | Added delay | Typing rate | Old | New |
  |---|---|---|---|
  | none | 10 keys/s | 4 / 5 ms | 3 / 4 ms |
  | none | 30 keys/s | 3 / 3 ms | 3 / 10 ms |
  | 100 ms each way | 10 keys/s | 203 / 204 ms | 302 / 324 ms |
  | 100 ms each way | 30 keys/s | 203 / 204 ms | 303 / 401 ms |

  Every run arrived in order.
- **Real app in the VM** (`macOS-guest`, bundle built with `make install-app`):
  - Normal use: typing at about 1,700 chars/s, a 4 KB paste and `yes | head -5000`, in a lane terminal and in a dock shell. All byte-identical, rendered cleanly, no panics.
  - Under the flood: the branch build was intact and the release build lost keys (above).
- **Tools**, for re-running any of this, are in `~/.cache/worktrees/worktrees/weird-busy-message/tools/`:
  - `flood.mjs` and `vmflood/`: the flood;
  - `lat.mjs`: the latency probe with its delay proxy;
  - `ks.sh`: types a file through System Events in the VM;
  - `checks.sh`: the check-script loop.

## Follow-ups

In ROADMAP:
- The serve-side alternative to client-serial streams.
- Review nits 5, 6 and 9.
- The VM's `pre-busy-retry` snapshot and the branch build left in it.
