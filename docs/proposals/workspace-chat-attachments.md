# Attach files in a workspace chat

Phase 1 proposal, 2026-12-01. Code references are against base `32461557`.

Add the existing paperclip, paste and drop flow to the host window's workspace
chats. Store the files in workspace memory, send their relative paths through
`workspace_send`, and render them with the existing sent-file chips.

## 1. Storage and lifetime

Save each upload as
`<workspaces root>/<workspace id>/memory/files/<yyyymmdd>-<16 lowercase hex>.<ext>`.
All chats in a workspace start in the same workspace root. The
`chats/<conv>/` folder holds that conversation's instructions and context.
The workspace design puts files under `memory/files/` and applies a 4 MB
per-file cap. Core implements that as **4 MiB (4,194,304 bytes)**. Use the
configured workspaces root and the existing workspace memory store. Start and
resume already make the memory if it is missing.
[Workspace layout](workspace-chats.md#L55-L75) ·
[Workspace attachment policy](workspace-chats.md#L231-L249) ·
[Memory put decision](workspace-chats.md#L598-L605) ·
[Memory constants](../../crates/worktrees-core/src/memory.rs#L76-L90) ·
[Chat startup](../../crates/worktrees-api/src/memory.rs#L155-L179)

| Policy | Lane uploads | Workspace chat uploads proposed here |
| --- | --- | --- |
| Directory | Place's `.worktrees-attachments/` | Workspace's `memory/files/` |
| Decoded bytes per file | 8 MiB | 4 MiB, the existing memory cap |
| Aggregate upload limits | 50 files and 100 MiB per place | Memory has no attachment-specific aggregate cap. Its existing history scan limits still apply. |
| Lifetime | Seven days, swept on upload and by serve at start and hourly | Files stay in memory until the person or agent removes them. The same memory history rules apply as for other files. |
| Composer | Up to 10 files, same file kinds and photo conversions | Same, with the converted result subject to the destination's 4 MiB cap |

The two designs disagree on size, aggregate limits and expiry. Use the
workspace memory policy for storage and the lane policy for the composer and
byte classification. Memory's regular quiet-minute and fold history applies,
so a file can enter History even if a later upload or the send fails. The
composer retains successful upload paths for a send retry. A chat close or
removal leaves its files in shared workspace memory. Workspace removal moves
the folder aside. The person or agent can remove live files through the
existing memory workflow, and removing a live file can leave the earlier
version in history.
[Lane limits](chat-attachments.md#L203-L209) ·
[Sweep schedule](../../crates/worktrees-api/src/agents.rs#L1387-L1401) ·
[Memory history](../../crates/worktrees-api/src/memory.rs#L24-L35) ·
[Memory scan bounds](../../crates/worktrees-core/src/memory.rs#L444-L481) ·
[Chat removal](../../crates/worktrees-core/src/workspacechats.rs#L443-L449) ·
[Workspace retirement](../../crates/worktrees-api/src/workspaces.rs#L161-L196)

## 2. Upload row

Add `workspace_attach: HostConsole [console, workspace_chat(conv, id)]`.
It takes `{id, conv, name, data}` and answers in the same shape as
`agent_attach`: `{path, bytes, sha256, kind, name}`. The resolver checks
the registered workspace and the chat record that belongs to it. Take the
workspace lifecycle lock and recheck membership before writing, so the
upload serializes with removal. As with lane upload, the disk write can
succeed before a harness is ready to receive the message. The row is
console-only, like `workspace_send` and `workspace_memory_put`.
[Lane dispatch](../../crates/worktrees-cli/src/serve/dispatch.rs#L1189-L1194) ·
[Workspace dispatch](../../crates/worktrees-cli/src/serve/dispatch.rs#L1501-L1545) ·
[Resolver exposure and objects](../../crates/worktrees-cli/src/serve/resolve.rs#L405-L419) ·
[Workspace chat resolution](../../crates/worktrees-cli/src/serve/resolve.rs#L704-L716) ·
[Lifecycle lock](../../crates/worktrees-api/src/workspacechats.rs#L35-L50)

Reuse the lane's base64 size check before decoding, its byte classifier, its
display-name cleaning and its generated basename. Parameterize the decoded
limit with `memory::MAX_FILE_BYTES`. Accept PNG, JPEG, GIF, WebP, PDF and
UTF-8 text with the existing text checks. Keep the desktop HEIC, HEIF and
AVIF to JPEG conversion and its existing input bounds and wording. The stored
image must also pass the memory writer's existing image guard. Use the
existing `attach-size` and `attach-type` tokens and a workspace-specific
folder phrase for `attach-unsafe`. The lane's seven-day quota wording
applies to lane errors.
[Decode and classifier](../../crates/worktrees-core/src/attach.rs#L107-L231) ·
[Display names and stored shape](../../crates/worktrees-core/src/attach.rs#L293-L314) ·
[Photo preparation](../../app/src/chat.ts#L1540-L1588) ·
[Refusal wording](../../app/src/chat.ts#L312-L331)

Reuse the memory writer's `wslock`, pinned no-follow directory traversal and
`fsx::write_atomic_in`. Choose a free generated name under that lock with
the lane's bounded collision retry. The client's filename is display data.
The host constructs the only write path, validates the relative shape through
`safepath`, and carries the stricter memory component rules through the
pinned open. The chat path never enters argv. Keep the existing Memory-tab
put API and its filename behavior. The attach audit should record the
workspace and conversation ids, decoded byte count, hash and result kind.
For invalid encoding or oversized input use encoded length as the lane
audit does. Keep filenames and contents out of the audit.
[Memory path rules](../../crates/worktrees-core/src/memory.rs#L336-L371) ·
[Memory put body](../../crates/worktrees-core/src/memory.rs#L1341-L1374) ·
[Atomic writer](../../crates/worktrees-core/src/fsx.rs#L72-L89) ·
[Lane generated name](../../crates/worktrees-core/src/attach.rs#L347-L362) ·
[Attachment audit](../../crates/worktrees-cli/src/serve/audit.rs#L2209-L2225) ·
[Audit result kind](../../crates/worktrees-cli/src/serve/audit.rs#L2336-L2341)

## 3. Send and sent bubble

The client uploads in order and puts only the paths returned by serve in
the existing suffix. An attachment-only draft keeps the existing lead-in.

```text
Compare these. [attached: memory/files/20261201-0123456789abcdef.png, memory/files/20261201-fedcba9876543210.txt]
```

The paths are relative to the workspace launch directory. Keep
`attachLine`, the current message validation and the existing
`workspace_send` → `agents::send_at` flow. A refused upload leaves the draft
and successful upload paths in place and sends no message. The attachment
row writes bytes and has no terminal action. Keep the worst-case suffix size
check before upload, using the applicable path prefix and the existing
generated basename.
[Send format and preflight](../../app/src/chat.ts#L249-L301) ·
[Upload and retry](../../app/src/chat.ts#L1613-L1638) ·
[Send flow](../../app/src/chat.ts#L1721-L1766) ·
[Workspace send](../../crates/worktrees-api/src/workspacechats.rs#L430-L437) ·
[Common send guard](../../crates/worktrees-api/src/agents.rs#L1107-L1144)

The desktop and guest copies of `splitAttached` currently match only
`.worktrees-attachments/<generated-name>`. Move parsing to the dependency-free
`attached.ts` module and make the allowed prefix depend on the chat: a
workspace bubble accepts a list of generated `memory/files/` paths, and place
and guest bubbles keep the lane shape. The idea slice adds its conversation-relative prefix. Both the pending and transcript bubbles use the applicable
parser and the same `SentFiles` renderer. Update `chatimage-check.mjs`'s
textual regex equality assertion to check the shared parser and the
place-only guest behavior. Extend `chatmirror-check.mjs` to exercise both
round trips, size calculations and rejection of mixed or unrecognized paths.
The guest server's attachment reader stays place-only.
[Desktop parser](../../app/src/chat.ts#L280-L288) ·
[Guest parser](../../app/src/attached.ts#L1-L20) ·
[Desktop bubble call sites](../../app/src/ChatPane.tsx#L610-L674) ·
[Regex equality guard](../../app/scripts/chatimage-check.mjs#L235-L240) ·
[Mirror assertions](../../app/scripts/chatmirror-check.mjs#L396-L441) ·
[Guest host parser](../../crates/worktrees-cli/src/serve/shareimage.rs#L209-L225)

## 4. Thumbnail and workspace scope

Desktop sent-file chips show the file's icon and basename. That meets
desktop lane parity without a read RPC. If the owner asks for image previews
in sent chips, the existing `workspace_memory_image: HostConsole [console,
workspace(id)]` can read the validated attachment from memory after stripping
the fixed `memory/` prefix. It takes paths relative to memory, opens them
through its pinned traversal, and applies the existing size and image checks.
`read_place_image` resolves a registered place and has no workspace locus.
Agent reply images and Read-tool thumbnails are outside this slice.
[Sent-file renderer](../../app/src/ChatPane.tsx#L700-L718) ·
[Workspace memory image row](../../crates/worktrees-cli/src/serve/dispatch.rs#L1538-L1545) ·
[Memory image read](../../crates/worktrees-core/src/memory.rs#L1214-L1233) ·
[Place image body](../../crates/worktrees-api/src/files.rs#L1386-L1404)

## 5. Idea conversations

The owner included idea conversations on 2026-12-02. Store their uploads
in `<ideas root>/.desk/<idea id>/<conv id>/files/<generated-name>` and
send the same path relative to the Ideas root, which is Claude's launch
directory. Use the lane's 8 MiB per-file cap and the shared 10-file composer
limit. Attachments stay with their conversation through close and resume.
Deleting the conversation removes its folder and uploads. Removing the idea
currently closes its live conversations and leaves their on-disk records
available if the idea is restored. Apply that same lifecycle to the uploads.

Add `idea_attach: HostConsole [console, idea_conv(conv, id)]`, with the
same request and response fields as `workspace_attach`. Validate the
conversation, open its existing directory without following symlinks, and
write through the pinned atomic writer. The existing `idea_send` carries
the generated paths. The sent bubble recognizes only paths for its own idea
and conversation and uses the existing file chips.

Linking or unlinking an idea changes workspace membership. The attachment
lives under the stable idea and conversation ids, so a future workspace
surface for linked idea chats can use the original idea target, records and
paths directly. Each workspace chat's own uploads still belong to its
workspace memory. Linking an idea does not copy its uploads there.
[Ideas root launch](../../crates/worktrees-core/src/ideasessions.rs#L285-L306) ·
[Idea conversation paths and removal](../../crates/worktrees-core/src/ideasessions.rs#L127-L150) ·
[Idea conversation removal](../../crates/worktrees-core/src/ideasessions.rs#L217-L223) ·
[Idea removal](../../crates/worktrees-api/src/ideas.rs#L74-L83) ·
[Idea send](../../crates/worktrees-api/src/ideasessions.rs#L161-L168)

## 6. Harnesses and their access

| Harness | Workspace launch today | Can read this upload in a workspace chat? |
| --- | --- | --- |
| Claude | Supported. Start and resume launch in the workspace root. | Yes by the launch layout. `memory/files/` is under its working directory. Its start instructions already identify memory by absolute path. Verify a live read in the isolated Phase 2 smoke test. |
| Codex | Refused. Its sandbox does not restrict reads of private projects. | No supported workspace session exists. Local file readability alone would leave the project privacy issue unresolved. |
| Kimi | Refused. There is no launch rule that keeps it out of project files. | No supported workspace session exists. |
| pi | Refused for the same missing launch control. | No supported workspace session exists. |

The workspace picker and launch validator use the same refusal table.
Claude's launch permission settings govern external project and document
reads. An upload in its workspace adds no external read grant.
[Harness refusals](../../crates/worktrees-core/src/workspacechats.rs#L458-L482) ·
[Picker](../../crates/worktrees-api/src/workspacechats.rs#L89-L101) ·
[Workspace launch cwd](../../crates/worktrees-core/src/workspacechats.rs#L1522-L1543) ·
[Claude tmux start](../../crates/worktrees-core/src/desksessions.rs#L449-L473) ·
[Start instructions](../../crates/worktrees-core/src/workspacechats.rs#L549-L565) ·
[Permission rules](../../crates/worktrees-core/src/workspacechats.rs#L970-L1009)

## Phase 2 slices

1. **Storage, dispatch and audit.** Start with failing core/API tests for
   exact bytes and extension, the 4 MiB boundary, malformed or refused
   content, traversal and folder links, generated-name collisions, and
   survival after chat removal. Add serve tests for console success,
   cross-workspace chat ids, paired-device and guest refusal, and audit
   redaction. Add the row and update the dispatch total (328 → 329),
   console count (140 → 141), and IPC inventory. Confirm memory still
   records the upload through its normal history flow.
   [Dispatch total](../../crates/worktrees-cli/src/serve/dispatch.rs#L1628-L1633) ·
   [Capability counts](../../crates/worktrees-cli/src/serve/dispatch.rs#L2062-L2085) ·
   [IPC inventory](../../app/src/ipc.ts#L527-L550)
2. **Shared composer and transcript.** Make mirror tests fail first on
   the workspace suffix, scope, cap and retry behavior. Add the mock row
   with the shared type and refusal cases and transcript echo via its
   existing `workspace_send`. Update the existing workspace browser test's
   no-paperclip assertion. Drive Chromium and WebKit against `pnpm dev:mock`
   on a port other than 1420. Cover pick, paste, drop, a refused file and
   retained draft, attachment-only send, and the pending and transcript
   chips. Check lane and idea behavior and the separate old-host fallback.
   [Mock workspace send](../../app/src/mock/install.ts#L5409) ·
   [Mock lane upload](../../app/src/mock/install.ts#L6674-L6718) ·
   [Existing browser harness](../../app/scripts/workspace-chats-browser.mjs#L129-L180)
3. **Integrated verification.** In an isolated engine and tmux session, send
   a small file through a real workspace chat and verify Claude reads the
   exact bytes via the relative path. Run the relevant mirror and boundary
   checks and the repository gates from the documented working directories.
   Use `worktrees run --slot gate --` for heavy commands and unset
   `WORKTREES_VIEWER_JS` for CLI and API tests. Add one entry under
   `[Unreleased]` → `### Added`, verify each heading appears once in that
   section, then commit locally and report the results.
   [Repo gates](../../AGENTS.md#L871-L910) ·
   [Frontend and Rust gate notes](../../AGENTS.md#L1024-L1041)

## Implementation order

Commit the workspace feature first. In a separate commit, add the idea row
and reuse the same composer, routing, classifier, and attachment chips.
Show idea-specific storage, dispatch, mirror, and Chromium and WebKit browser
tests failing before the idea implementation. Include close/resume,
conversation removal, and stable attachment paths after linking in the
storage and lifecycle coverage.

The 2026-12-02 go confirms the workspace policy. Files saved through the
composer become durable workspace memory at 4 MiB per file, including files
already uploaded before a message fails. They can be seen by other chats in
the workspace and retained in local memory history. Desktop file chips are
the proposed release surface. The release uses file chips in both chat types.
