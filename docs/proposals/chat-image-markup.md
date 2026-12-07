---
title: "Proposal — mark up an image in the chat and send it back"
---

# Proposal — mark up an image in the chat and send it back

**Status:** research, 2026-12-06, `docs/chat-image-markup-research`. **Approved
and built (slices 1–3, 2026-12-06), same branch, on the owner's answers in §9.**
Slice 4 (touch and pen on a device) is the iOS client's, and its pointer basics
are in the editor already.

**The ask** (the owner): "do some research on how we could build in a markup
editor for images in chatview so so that I can markup an image that worktrees
presents me in chat view and sent it back to immediately capture feedback".

**The short answer.** Everything the round trip needs on the HOST already
exists: the chat reads an agent's image through `read_place_image`, and it
already uploads a file and names it in a line through `agent_attach` +
`agent_send` (chat-attachments). So this is a CLIENT feature: a canvas editor
that opens on a chat image, flattens to a PNG, and hands that PNG to the
composer's existing attach path. No new serve row, no new capability, no new
host rule. **Recommendation: hand-roll the editor** (about 750 lines, no
dependency) and send a flattened PNG with numbered pins plus the pins' notes as
plain text in the same message. No library fits this repo's rule and the job
(§3).

Measurements were made in a scratch directory outside the repo,
`~/.cache/worktrees/worktrees/docs-chat-image-markup-research/` (`bundle/`,
`pw/`, `lic/`); §10 lists them.

## 1. What exists today

### 1.1 How a chat image is shown

One rule, two sources (AGENTS.md, "A chat image is the PLACE's").

| Piece | Where | What it does |
|---|---|---|
| `![alt](src)` in a bubble | `app/src/chatImageNode.tsx:10-17` | `chatImageSrc` judges the string; a note for anything not a place image, else `ImageView` with `inline enlarge` |
| The client's restatement of the rule | `app/src/imgsrc.ts:35-54`, `IMAGE_EXTS` at `:20` | Says a refusal without a round trip; keeps a remote URL, `data:` or any scheme from becoming an `<img>`. The host is the authority |
| A Read's thumbnail | `app/src/ChatPane.tsx:515` | `ImageView` with `place` and, for a file outside the place, `call` / `fallbackCall` |
| The loader | `app/src/ImageView.tsx:31-33` (`loadPlaceImage`), `:35-46` (`loadCallImage`), `:54-102` (component) | `read_place_image` / `agent_call_image` through the engine door; cached by place + path + etag (`imagecache.ts`); `unchanged` costs no bytes |
| The drawing | `app/src/ImagePicture.tsx:43` (`data:` URI from the base64), `:55-64` (inline + click to enlarge), `:12-20` (`Lightbox`, `useEscape`) | The bytes only ever reach an `<img>` as a `data:` URI |
| Idea chats | `app/src/ChatPane.tsx:66` | draw only the alt text: no image row for an idea conversation |
| The host row | `crates/worktrees-api/src/files.rs:1386` (`read_place_image`), `:1410` `place_image_at` | resolves under the PLACE's root alone (`safepath::place_image`), opens `O_NOFOLLOW` and holds the (dev, ino) it checked |
| The caps | `crates/worktrees-api/src/files.rs:1030` `READ_BASE64_MAX = 4_000_000`; `crates/worktrees-core/src/safepath.rs:152` `MAX_IMAGE_PIXELS = 40_000_000`; `:136` `IMAGE_TYPES`; `:497` `check_image` | over the byte cap the answer is `truncated` and `ImagePicture` says "image too large to preview" (`ImagePicture.tsx:41`); over 40 MP or an SVG with DOCTYPE/ENTITY it is refused with a note |
| Where agents save | `crates/worktrees-core/src/attach.rs:52` `AGENT_DIR`, `guidance.rs:72` `IMAGE_RULE` | `.worktrees-attachments/agent/`, flat, swept after seven days, excluded from git, does not count toward the 50-file cap |
| A Read of a file OUTSIDE the place | `crates/worktrees-api/src/agents.rs:1722` `agent_call_image` | the picture Claude was shown, from the transcript; **console only** (the body refuses a device) |

So an editor has a trustworthy way to get an image's bytes for every picture the
chat draws, and it is already base64, never a URL.

### 1.2 How the chat sends attachments today

The flow is in `docs/proposals/chat-attachments.md` (§1, §2, §6) and is built.

1. The composer takes files from a paperclip (`ChatPane.tsx:1453`), a paste
   (`:1466-1474`, `clipboardData.files`) or a drop. `addAttachments`
   (`chat.ts:1556`) caps a message at 10 files (`ATTACH_PER_MESSAGE`, `:263`),
   refuses an empty file or one over 40 MiB, then `prepareAttachment` sniffs 12
   bytes. HEIC/HEIF/AVIF is converted by canvas to a JPEG at most 2048 px, and
   `stripJpegMetadata` (`app/src/chat-image.ts:35`) removes every APPn/COM
   segment because WebKit's encoder adds its own.
2. On Send, `sendDraft` (`chat.ts:1744`) uploads each file with
   `agent_attach`, one by one, and only if every upload succeeds sends ONE
   line with `agent_send`: `<text> [attached: <path>, …]` (`attachLine`,
   `chat.ts:277`). A refused upload sends nothing.
3. The host (`agents.rs:1352`, `attach.rs`) decides from the BYTES (PNG, JPEG,
   GIF, WebP, PDF, UTF-8 text), keeps the file as
   `.worktrees-attachments/<yyyymmdd>-<16 hex>.<ext>` (0600, folder 0700,
   `fsx::write_atomic`, git-excluded and the exclusion checked), and answers
   `{path, bytes, sha256, kind, name}`. For an image it also records the upload
   in a ledger (`agents.rs:1363-1368`) so a guest of a shared session can be
   shown the owner's pictures.
4. Limits: **8 MiB** a file (`attach.rs:55`; `chat.ts:253`), **50 files /
   100 MiB** a place (`:57-59`), **7 days** kept (`:61`), **10 files** a
   message, and **4096 bytes** a line for harnesses that take one line
   (`SEND_MAX`; Claude and Codex on the host's own machine take 16 KiB with
   line breaks: `chat.ts:224-227`). A device also has a 64 MiB burst / 256 MiB
   an hour upload budget (chat-attachments §3).
5. Idea chats keep their own store (8 MiB, `idea_attach`) and workspace chats
   write to shared memory (4 MiB); both are console-only rows.

What the sent bubble shows: the text, and the files as NAME-ONLY chips
(`ChatPane.tsx:615-618`, `SentFiles` at `:707`, `attached.ts:3` for the line
shape). Even a photo the owner attached has no thumbnail in its own bubble
today.

### 1.3 What each harness receives

Nothing harness-specific: the message is a line of text naming a path under the
place root, delivered by each harness's own `send` (`harness::Claude::send` is
not used; `agent_send` pastes into Claude, `submit_claude`; the others type).

| Harness | What it does with `[attached: <png path>]` | Evidence |
|---|---|---|
| **Claude** | Reads the file with its Read tool, which returns images. A file inside the place needs no permission | Measured end to end on 2.1.316: it read a 64×64 PNG and answered its colour (chat-attachments §7) |
| **Codex, pi, kimi** | The line is text in their prompt; they read the path with their own tools | Text is certain (`attach.rs` doc: "every harness reads text"). **Whether each opens an IMAGE as an image is not measured anywhere in this repo.** `pi-harness.md:331` only lists an `images?` model capability. §9 asks for a manual check before claiming parity |

Two consequences for this feature. First, a vision-less or text-only model sees
nothing in a PNG, so **the pins' notes must also be text in the message** (§4).
Second, the models downscale large images before looking, so thick strokes and
large labels survive where thin ones do not (not measured here; the editor
scales stroke width to the image, §5).

### 1.4 What a paired device can do on those rows

From `crates/worktrees-cli/src/serve/dispatch.rs`:

| Row | Line | Capability | A paired device |
|---|---|---|---|
| `read_place_image` | `:1108` | `read`, `place(repo, slug)` | yes: a device holds `read`; the resolved file is also judged against the device's path classes (`files.rs:1386`, `allow`) |
| `agent_call_image` | `:1220` | `read`, `place` | **refused in the body**: the file may be anywhere on the host |
| `agent_attach` | `:1189` | `instruct`, `place` | yes, after a fresh step-up; spends the audit's DRIVE budget and the upload budget; stamps `last_remote_attach` (`agents.rs:1371`) |
| `agent_send` | `:1182` | `instruct`, `place`, `session_of` | yes, same step-up and budget |
| `agent_answer_text` | `:1176` | `instruct` (+ `answer` in the body) | text only; cannot carry a file |
| `shared_image` (a guest) | `serve/shareimage.rs` | guest link | read-only; a guest cannot send |

So a paired device (the remote door in a desktop window, or the iOS app) can
mark up and send back any image of a place it may read, with the same step-up it
already needs to send a line; it cannot mark up a Read thumbnail of a file
outside the place, and a guest cannot send at all. The iOS app is a separate
native client (`crates/worktrees-remote/IOS.md`, `ios-mvp.md`); it would use the
same three rows with its own editor (§5.4).

## 2. What the editor has to do

The flow: the agent shows an image; the owner opens it, draws, and with one
action the marked image is in the conversation.

Required minimum toolset: pen, arrow, rectangle, ellipse, text label, numbered
pins, undo/redo, colour, clear. Nice to have, later: move/delete a mark,
highlighter, crop, pinch zoom.

## 3. The editor: build or buy

### 3.1 The repo's rule

AGENTS.md ("Design tokens"): **no UI libraries**, with three admitted
exceptions, each behind a boundary and a check: `marked` (parser, lexer only),
`mermaid` (docs viewer bundle only, `viewer-boundary-check.mjs`) and
CodeMirror 6 (one module, `app/src/doc/editor.ts`, a lazy chunk,
`editor-boundary-check.mjs`). A fourth needs the owner's yes AND a boundary of
its own. **If a library were chosen**, the boundary would be the CodeMirror
shape: one module, `app/src/markup/engine.ts`, the only file naming the
package; a `loadmarkup.ts` that reaches it only through a dynamic `import()`
with destructured names (a namespace import defeats tree-shaking, AGENTS.md);
and a `markup-boundary-check.mjs` that fails on any other importer and, when
`app/dist` exists, on the package appearing in the entry chunk or any static
import.

### 3.2 The candidates

Sizes are `esbuild --minify` of a minimal import, measured in
`bundle/` on 2026-12-06 (raw / gzip). "Unpacked" is the npm tarball, for the two
I did not bundle. License text was read from each package's own file. "Last
push" is GitHub's `pushed_at`.

| | License | Size | Maintained | Touch / pen | Fit |
|---|---|---|---|---|---|
| **marker.js 3** (`@markerjs/markerjs3` 3.10.0) | **"Linkware"**: MIT text plus a clause that the "link back to the Software website displayed during operation … must be retained", else a paid license (`lic/…/LICENSE`) | 140 KB / **24 KB** | npm 2026-03-21, repo pushed 2026-03-21 (9 months quiet), 57 stars, one author | pointer-based UI per its docs; not measured | Closest feature match (arrow, freehand, text, callout, ellipse, highlighter, frame). **The licence is the blocker**: it puts a vendor's link in our UI, or a purchase |
| **Fabric.js** 7.4.0 | MIT | 286 KB / **89 KB** (Canvas, PencilBrush, Rect, Line, Textbox only) | very active (pushed 2026-12-06), 31.6k stars | documents touch; not measured | A full object canvas: selection, transforms, serialize. Far more than needed; 22 MB unpacked |
| **Konva** 10.13.0 | MIT | 199 KB / **61 KB** (not tree-shakeable: default import) | very active (2026-12-04), 15.1k stars | documents touch and pointer events; not measured | A scene graph, with its own React binding. Good for editing shapes, heavier than a 2D-context draw loop |
| **Excalidraw** `@excalidraw/excalidraw` 0.18.1 | MIT | not bundled; **46.8 MB unpacked** | very active | yes (it is a whiteboard) | A whole React app (own state, fonts, locales, hand-drawn style). An image is an element, not the canvas, so an exact-pixel flattened export is a workaround |
| **tldraw** 5.7.0 | **Not open source**: "Not to use the Software in Production Environments" without a license key or commercial agreement; the license also forbids disabling key enforcement (`LICENSE.md`) | not bundled; 16.7 MB unpacked | very active | yes | **Ruled out** for a shipped app without a paid license |
| **Annotorious** `@annotorious/annotorious` 3.10.0 | BSD-3-Clause | 101 KB / **32 KB** | active (2026-11-18), 880 stars | pointer-based | Wrong tool: it annotates REGIONS (rectangle, polygon, ellipse) with text bodies. Its bundle has no freehand or arrow |
| **perfect-freehand** 1.2.3 | MIT | 4.5 KB / **2.0 KB** | quiet but tiny | n/a | Not an editor: a pure function from pointer points to a smooth stroke outline. Optional garnish for the pen (§3.4) |

`react-konva` (MIT) and Roughjs (MIT, hand-drawn look) were checked and add
nothing a canvas 2D context does not.

Nothing here is both permissively licensed, under about 30 KB gzip, and covers
arrows, text and numbered pins. The two that do the whole job cheaply are
Linkware (marker.js) or not licensed for production (tldraw); the permissive
ones are 61–89 KB gzip of a scene graph the feature would use a tenth of, plus a
fourth exception, plus a boundary check, plus WebKit behaviour we do not control.

### 3.3 Hand-rolled minimum

The job is small because the document model is a list of vector ops over one
bitmap, and the same function draws the live view and the export.

- **`app/src/markup/model.ts`** (pure, so a check script runs its real source,
  like `chatimage-check.mjs`): the ops
  (`pen {points}`, `arrow {a,b}`, `rect {a,b}`, `ellipse {a,b}`,
  `text {at,s}`, `pin {at,n,note}`), colour and width, an undo/redo stack of op
  lists (vectors, never bitmaps), `clear`, and `draw(ctx, ops, scale)`: strokes
  smoothed by quadratic midpoints, an arrowhead from the segment angle, a pin as
  a filled numbered circle with a white halo. About 250 lines.
- **`app/src/markup/png.ts`**: `stripPngMetadata` (§6), about 30 lines, the PNG
  twin of `stripJpegMetadata`.
- **`app/src/markup/MarkupEditor.tsx` + `MarkupEditor.css`**: the modal, a stage
  (the `<img>` under a `<canvas>` of the image's own pixel size, scaled by CSS),
  a toolbar, pointer handling (`setPointerCapture`, `touch-action: none`, pen
  pressure), an HTML `<input>` placed over a pin or label for its text. About
  350 lines of TSX and 120 of CSS.
- **`app/scripts/markup-check.mjs`**: runs the real `model.ts` and `png.ts`
  (ops, undo/redo, the export caps, the PNG chunk strip against a WebKit-style
  file with `eXIf`), and holds the constants against `attach.rs`.
- **No host change and no mock change**: the mock already answers
  `read_place_image` and `agent_attach` (`mock/install.ts`, §7 of
  chat-attachments).

**Total: about 750 lines of product code and 250 of check.** No new dependency
in `app/package.json`.

### 3.4 Where a library could still help

`perfect-freehand` (2 KB gzip, MIT, pure function) gives pressure-aware pen
strokes. It is a data-in, data-out helper, closer to `marked`'s door than to a UI
library, but it still needs the owner's yes. **Not in v1**; the quadratic-midpoint
pen is enough for circles and scribbles.

## 4. The round trip

### 4.1 Flattened PNG, or PNG plus text

| | Flattened PNG only | **PNG + the pins' notes as text (recommended)** |
|---|---|---|
| What the agent gets | pixels | pixels and `1: …` lines |
| Text-only or weak-vision model | sees nothing useful | still gets every note |
| A busy screenshot | the marks may be missed or misread | "pin 2 is the header" is unambiguous |
| Cost | none | a text format and a length check |

Both send the same single image. The pins are burned into the PNG as numbered
badges, and the notes ride in the message:

```
Markup of .worktrees-attachments/agent/render.png: 1: too dark; 2: wrong font
[attached: .worktrees-attachments/20261206-1f3a9c2e5b7d0a46.png]
```

- It is one `attachLine` (`chat.ts:277`), so every limit and the
  `typed_line_ok` rule apply unchanged: no control or invisible characters, no
  leading `/ @ ! #`, at most 4096 bytes where a harness takes one line.
  "Markup of" never starts with a refused character.
- Where the harness takes line breaks (`sendRulesFor`, `chat.ts:233`) the notes
  go on their own lines; where it takes one, they are joined with `; `.
- The line names the SOURCE (the agent's own path, which is a path in the place
  already) so the agent knows which of its pictures this answers. The chat can
  also add the source's etag-at-open so a source overwritten since reads as
  "(the image has changed since)". Optional.
- Unpinned marks (circles, arrows, scribbles) have no text; the owner may add an
  overall comment, which goes first.

### 4.2 Where the file is saved, how it is named, linked

- **Through `agent_attach`**, as any attachment: `.worktrees-attachments/
  <yyyymmdd>-<16 hex>.png`, 0600, git-excluded, 7 days, counted in the place's
  50 files / 100 MiB. The host names it; the client's display name
  (`render-markup.png`) is for the chip only and never reaches the filesystem
  (chat-attachments §2.2).
- **The agent's original is never touched.** Neither `read_place_image` nor any
  chat row writes an agent's file, and a marked copy beside it would only invite
  an overwrite race.
- **Linked** by the `[attached: …]` suffix, which the bubble already turns into a
  chip (`attached.ts:3`, `SentFiles`). Slice 3 draws an image chip as a
  thumbnail through `read_place_image` on the stored path, which the place rule
  allows (it is under the place root).
- The upload also lands in the ledger (`agents.rs:1363`), so a guest of a shared
  session sees the marked image the same way as any picture the owner attached.

### 4.3 What the composer does

The editor offers two buttons, both over existing code:

- **Add to message**: the PNG becomes a chip in the composer
  (`addAttachments`, which already sniffs it) and the notes are inserted into the
  draft. The owner may keep typing, add other files, and press Send. Always
  available.
- **Send now**: the one-step ask. When the composer has no draft and no other
  chips, the editor puts the notes into the draft and the PNG into the chips, then
  calls `sendDraft` (`chat.ts:1744`), so the upload-then-send order, the
  "nothing is sent on a failed upload" rule and the pending/echo handling are all
  the existing ones. If the composer holds a draft, **Send now** is replaced by
  Add to message rather than clobbering it.

No refactor of `sendDraft` is needed for either.

### 4.4 While a prompt is waiting, or the agent is working

- **Agent working**: `agent_send` already queues a message to Claude ("Sent while … was working", `ChatPane.tsx:623`). Send now works.
- **A prompt is waiting** (a permission modal, an AskUserQuestion): the composer
  is blocked: `canSend` includes `!props.waiting` (`ChatPane.tsx:1357`),
  `agent_send` refuses a modal, and the answer path `agent_answer_text` is one
  line of text with no file. The editor therefore stays openable, **Send now is
  disabled with the composer's own words** ("Answer the prompt to continue"),
  and **Add to message** still works, because attaching is allowed while a prompt
  waits (chat-attachments §6). Nothing is lost; the owner sends it after
  answering. Sending an image as a prompt's answer is out of scope (§9).

## 5. UX

### 5.1 Where it opens

1. **An image in a bubble** (`chatImageNode.tsx`, `ImagePicture.tsx:55-64`): a
   small pencil button beside the click-to-enlarge button, only when the caller
   passes an `onMarkup` prop. The chat's `useChatImage` supplies it
   (`ChatPane.tsx:66`); a guest's `GuestImage` and an idea chat do not, so those
   views are unchanged.
2. **The enlarged view**: a **Mark up** button in `Lightbox`'s corner.
3. **A Read thumbnail** (`ChatPane.tsx:515`): the same button. For a file outside
   the place the source is `agent_call_image`, which is console-only, so a paired
   device sees no button there.
4. **The Files tab**: not in v1. It has no chat target, so "send it back to whom"
   has no answer without a picker.

The editor opens on the bytes the cache already holds
(`peekPlaceImage`/`peekCallImage`), so opening is instant. It refuses a source
that was `truncated` (over the 4 MB read cap) with words, as `ImagePicture` does.

### 5.2 Modal, not inline

A full-window modal on the Lightbox's shell (`role="dialog"`, `aria-modal`,
`img-lightbox` scrim), because the stage wants the whole window and an inline
canvas in a bubble fights the chat's scroll-follow. **`useEscape`**
(`app/src/useEscape.ts`) takes the Escape key: while a pin's note field has
focus Esc closes the field; otherwise, with marks, the first Esc says "Discard
your marks? Esc again", the second closes; with no marks it closes at once. No
`addEventListener("keydown")` of its own (AGENTS.md).

Keys: P pen, A arrow, R rectangle, O ellipse, T text, N pin; ⌘Z / ⇧⌘Z undo and
redo; ⌘Enter Send now; 1–6 colours. The editor has focus while open, so xterm
never hears them.

### 5.3 Touch and Apple Pencil in a web view

- One code path on **Pointer Events**: `touch-action: none` on the stage,
  `setPointerCapture`, and `pointerType === "pen"` reading `pressure` to widen
  the pen stroke. Pen events work in both engines (`PointerEvent` with
  `pointerType: "pen"`, `pressure` and `altitudeAngle` exist: `pw/probe.mjs`).
- **Palm rejection**: while a pen pointer is down, ignore touch pointers (about
  six lines).
- `getCoalescedEvents` was not detectable in either headless engine
  (`"getCoalescedEvents" in PointerEvent.prototype` was false in both, perhaps
  because the page was not a secure context), so the pen must work without it.
  Feature-detect and use it only if present.
- A pinch zoom/pan for a small target on a phone is slice 4.

### 5.4 The iOS app

The app is a native client (SwiftUI, its own repo). It would use the same three
rows (`read_place_image`, `agent_attach`, `agent_send`, with their step-up) with
its own editor; the natural one there is the system's PencilKit markup, which
gives Pencil, palm rejection and undo for free. Nothing on the host changes for
it, and the message format of §4.1 is the contract between the two editors.
This proposal does not size the Swift side.

### 5.5 What the sent message looks like in the chat

The user bubble shows the line's text (`Markup of render.png: 1: too dark; 2:
wrong font`) and, under it, the file chip. After slice 3 the chip for an image
is a thumbnail of the marked PNG, click to enlarge, loaded through
`read_place_image`, so the owner sees their own markup in the conversation as the
agent received it.

## 6. Security and limits

Run through the lens the repo already applies to chat images (AGENTS.md "A chat
image is the PLACE's"; chat-attachments §4).

**A01 access control, the place-only rule.** The editor reads its source only
through the two rows that already judge it: `read_place_image` (relative or
absolute UNDER the place, `safe_under`, `O_NOFOLLOW`, identity held) and
`agent_call_image` (console only). It never adds a path-taking read; it never
uses `read_file_base64`, whose path is judged against every project. The output
goes only through `agent_attach`, which chooses its own name and folder, so the
editor cannot choose where a file lands.

**Canvas tainting.** An image reaches the canvas only as a `data:` URI built
from base64 (`ImagePicture.tsx:43`); the chat never loads a remote URL
(`imgsrc.ts:38-39`). Measured in Playwright Chromium and WebKit 1.65.2,
`pw/svg.mjs`: a `data:` raster, an SVG with width/height, an SVG with only a
viewBox, an SVG with a `foreignObject` and an SVG whose `<image href>` names a
remote URL **all drew onto a canvas that still exported (`toDataURL` did not
throw)**. The app's own WKWebView was not measured, so the editor must still
catch a throw from export and say so rather than send nothing.

**Sizes.**
- **Load**: the host stops at 4,000,000 bytes (`truncated`) and 40 MP
  (`check_image`); the editor refuses a truncated source. A canvas costs about 4
  bytes a pixel, and the editor holds two (the bitmap and the marks), so 40 MP is
  roughly 320 MB: **cap the editor lower, at 16 MP**, and scale the source down
  to it. 16,777,216 px is, as commonly documented, the area iOS Safari allows a
  canvas; I did not measure that here, only that a 16384×16384 canvas drew in the
  desktop engines.
- **Export**: capped at a 4096 px long edge. Measured exports of a synthetic UI
  screenshot with marks: 1280×860 is 273 KB (Chromium) / 237 KB (WebKit);
  2560×1720 is 567 KB / 512 KB; export took 5–29 ms. That is far under the 8 MiB
  attach cap and the 4 MB read cap. A photo-like image can exceed 8 MiB; the
  export then downscales by 0.75 and retries, never a JPEG fallback without the
  owner saying so.
- **Strokes** are in source pixels, with width a fraction of the long edge, so
  they stay legible after the model downscales.

**SVG sources.** An SVG with a DOCTYPE or ENTITY is already refused by the host
(`check_image`). An allowed SVG is drawn as a raster at a chosen size: a viewBox
without width/height drew at 225×150 in both engines (measured), so the editor
picks the size itself (long edge 2048) rather than trusting `naturalWidth`. The
export is always a PNG; an SVG is never sent back.

**EXIF and metadata on export.** Redrawing onto a canvas drops the source's own
metadata, and the browser applies EXIF orientation at decode, so the source's
GPS and camera data never reach the export. **But the encoder adds its own**:
measured, WebKit's PNG has `IHDR, sRGB, eXIf, IDAT, IEND` (as chat-image.ts
found for its JPEG) and Chromium's `IHDR, IDAT, IEND`. So `png.ts` copies
only `IHDR`, `PLTE`, `tRNS`, `IDAT` and `IEND` whole (the CRCs stay valid) and
refuses a stream it cannot walk. The check script runs it against the WebKit
shape.

**The text the owner types.** Pin notes and the overall comment are the owner's
words and go through the composer's own `draftProblem`/`attachProblem`, which
mirror `typed_line_ok` (no control or invisible character, no leading `/ @ ! #`,
length). Text drawn on the canvas uses `fillText`, never HTML, and the notes
field is a plain `<input>` whose value is read as text. The agent reads the
owner's own words: visible prompt injection is the owner's to write, the same
as a paste (chat-attachments §4.5, L5).

**What a paired device may and may not do.** It may mark up and send any image it
can `read` in a place in its scope, with the step-up and budgets `agent_attach`
and `agent_send` already apply (`instruct`, the audit's DRIVE spend, the upload
budget, the `last_remote_attach` stamp). It may not mark up an
`agent_call_image` picture, and a guest may not send. The audit holds length and
hash, never the image or the notes. **No new row, so no new capability and no
new refusal to design.**

**Other findings.**
- *A source overwritten while it is open*: the editor works on the bytes it
  loaded; the marked copy is a separate file, so nothing is clobbered. The
  optional "(the image has changed since)" note covers confusion.
- *Disk*: every marked send is an attachment (50 files, 100 MiB, 7 days); a
  long markup session at 0.3–0.6 MB each stays inside both.
- *Logging*: do not log the notes or the bytes; `agent_attach`'s record is
  already `{bytes, sha256, kind}`.
- *CSP*: `tauri.conf.json` has `"csp": null`, so no CSP forbids the canvas, but
  no `blob:` URL is needed anyway: the export is `toBlob` → `arrayBuffer` →
  base64 into the existing upload.

## 7. Recommendation: slices

Each slice is shippable by itself and adds no host surface. Sizes are product
code, then check code.

1. **The editor core, from the enlarged view.** `markup/model.ts`, `png.ts`,
   `MarkupEditor`, pen / arrow / rectangle / ellipse / colour / undo / redo /
   clear, the 16 MP and 4096 px caps, "Add to message" (a chip in the composer),
   the `Mark up` button in `Lightbox`. About 500 + 150 lines. Needs a
   `markup-check.mjs`, a harness drive in Chromium and WebKit on the mock (port of
   its own), and no host work.
2. **Pins, labels and Send now.** Numbered pins with notes, text labels, the
   `Markup of …: 1: …` line, Send now through `sendDraft`, the waiting-prompt and
   busy words, the bubble's pencil button. About 250 + 80.
3. **Thumbnails and the Read entry.** Image chips as thumbnails in sent bubbles
   (through `read_place_image`), the Read thumbnail's button, the paired-device
   rule (no button for an `agent_call_image` source). About 150 + 50.
4. **Touch and pen polish.** Pressure width, palm rejection, pinch zoom/pan,
   verified through the remote door on a real iPad Safari-class engine. About 120
   + 30. The native iOS editor is the iOS repo's own slice.
5. **Optional, later**: a select/move/delete tool; `perfect-freehand`; an
   editable vector layer (would need metadata kept, which §6 strips: so re-edit
   starts from the flattened PNG); idea and workspace chats once they draw images.

**Not recommended**: any of §3.2's libraries in v1, and a beta flag unless the
owner wants one (§9, question 5), because the feature adds no host surface and
its entry point is a button that appears only on an image.

## 8. Checks and gates when built

- `markup-check.mjs`: the model, undo/redo, the caps, the PNG strip (against a
  file carrying `sRGB` and `eXIf`, and a truncated one), and the constants
  against `attach.rs` and `files.rs`.
- Harness on the mock, Chromium and WebKit (not Chrome alone: a WebKit-only
  difference in a button's sizing already cost this app a release, AGENTS.md):
  draw with a synthetic `PointerEvent` stream (a pen pointer included), export,
  assert the bytes sniff as PNG with no ancillary chunk, assert the sent line's
  shape, `elementFromPoint` on every toolbar button.
- A manual row in `docs/…-manual-checks.md` per harness (Claude, Codex, pi, kimi):
  attach a marked PNG and ask what it shows. Claude is measured; the other three
  are not (§1.3).
- The app's own WKWebView: export size, taint behaviour and a real pen, by hand
  in the sandbox app, since the mock harness is Chrome and Playwright's WebKit is
  not the app's engine (AGENTS.md).

## 9. Open questions for the owner

1. **Build or buy?** I recommend hand-rolled (§3). A library means a fourth
   exception to "no UI libraries", with the boundary in §3.1, and the permissive
   candidates cost 61–89 KB gzip for features unused. marker.js is the only one
   that fits the job in size, and its licence puts the vendor's link in our UI
   unless we buy one. Your call.
2. **One step or two?** **Send now** sends a message at once; **Add to message**
   only attaches. Should Send now be the default when the composer is empty
   (my recommendation), or should the editor only ever attach?
3. **Are pin notes also sent as text?** Recommended (§4.1), at the cost of a
   message line the agent reads. The alternative is pixels only.
4. **Where does the file live?** Recommended: an ordinary attachment (counts toward 50 files
   and 7 days). The alternative is `.worktrees-attachments/agent/`, which is
   uncapped, but that folder is the AGENT's by convention and a person's file
   there would blur it.
5. **Behind a beta flag?** AGENTS.md says a flagged feature gets its own
   `beta_<name>` and checkbox. There is no new host surface here; I would ship
   unflagged. Say if you want `beta_image_markup`.
6. **Which harnesses must work?** Claude is measured. Do you want me (or a lane)
   to measure Codex, pi and kimi reading a PNG by path before the feature is
   advertised for them? Until then the text notes are the fallback.
7. **Export ceiling.** 16 MP in, 4096 px long edge out, and downscale on over
   8 MiB. OK, or do you want full source resolution for large screenshots?
8. **A prompt is waiting.** Add-to-message only (§4.4). Do you also want a way to
   answer a prompt with the marked image (it would need a file-aware answer row,
   which does not exist: `agent_answer_text` is one line of text)?
9. **Idea and workspace chats.** They draw no images today (`ChatPane.tsx:66`).
   Out of scope here; say if they should get image display first.
10. **iOS.** Same message contract, separate native editor in the iOS repo.
    Should this lane's slices wait for it, or ship desktop first?
11. **Files tab.** Mark up an image there too? It needs a "send to which lane"
    picker; I left it out.

### The owner's answers (2026-12-06)

"1. build it, 2. sure, 3. yes, 4. no beta flag, 5. this should apply to all LLM
options." So: the feature is built, hand-rolled with no dependency (§3), shipped
with no beta flag, and for every harness. Q7–Q11 took the recommendations above
(16 MP in, 4096 px out; no image answer to a prompt; idea and workspace chats
out; desktop first, iOS later; no Files-tab entry). Send now is the default only
when the message box is empty; otherwise the editor only adds (§4.3).

**All harnesses, measured** (2026-12-06): Claude 2.1.337 and Codex 0.174.0 both
open the PNG from the path in the `[attached: …]` line alone (Codex through its
`view_image` tool; rows in `claude-paste-manual-checks.md` §10 and
`codex-manual-checks.md` §9). pi and kimi were not installed here, so they are
unmeasured; their manual-checks docs say how to measure, and until then the
numbered notes in the message are their whole feedback.

## 10. Measurements, and what was NOT measured

All in `~/.cache/worktrees/worktrees/docs-chat-image-markup-research/`, outside
the repo, nothing committed.

- `bundle/run.sh`: esbuild `--minify` bundles of a minimal import of each
  library. Fabric 286 KB / 89 KB gzip, Konva 199 / 61, marker.js 3 140 / 24,
  Annotorious 101 / 32, perfect-freehand 4.5 / 2.0. Excalidraw (46.8 MB) and
  tldraw (16.7 MB) are npm unpacked sizes only.
- `lic/`: the tarballs, to read each LICENSE (marker.js 3.10.0, tldraw 5.7.0
  `LICENSE.md` plus the license it points to at the repo, Annotorious).
- `pw/probe.mjs`: canvas round trip in Playwright 1.65.2 Chromium and WebKit
  (PNG size, export time, PNG chunk list, pointer-event features).
- `pw/svg.mjs`: four SVG data URIs onto a canvas (taint, natural size).

Not measured: the app's own WKWebView (only Playwright's WebKit), a real Apple
Pencil or touch, `getCoalescedEvents`, iOS's canvas area limit, any of the
libraries' touch behaviour (taken from their docs), and Codex/pi/kimi reading a
PNG. No screenshots were taken: nothing visual was prototyped.
