//! What the iPhone app reads by its words is part of the protocol.
//!
//! A phone is updated on its own time, and it matches some of the host's
//! phrases: `ChatImage.tsx` draws "only on <host>" for an answer that starts
//! `outside this place`, `modelSwitch.ts` and `newPlace.ts` do the same with
//! theirs. A reword there breaks a phone nobody can update from here, so those
//! keep the words Worktrees 0.63 sent, "place" included, and so do the other
//! model-switch, stop and send refusals and the ones about naming a place.
//! Riverpup's own window says "lane" by rewording them where they arrive
//! (`app/src/hostwords.ts`; `hostwords-check.mjs` holds the two together).
//!
//! This is not every refusal. Others (plans, project requests, shares, the
//! viewer, files, some of a launch's output) are only shown as text, and may
//! say "lane".
//!
//! Read from the source, not provoked one by one: the rule is about the words.

use std::path::Path;

/// (file under `crates/`, words it must hold), as 0.63 sent them.
const SAID: &[(&str, &str)] = &[
    // The iOS app matches these (its `src/model.ts`, `src/modelSwitch.ts`,
    // `src/newPlace.ts`, `src/screens/ChatImage.tsx`, `src/session.ts`).
    ("worktrees-core/src/safepath.rs", "outside this place: {path}"),
    ("worktrees-core/src/safepath.rs", "outside this place: {shown}"),
    ("worktrees-core/src/safepath.rs", "in place {}'s tree, not (main)'s: {shown} (the chat of (main) shows only (main)'s own files)"),
    ("worktrees-core/src/safepath.rs", "not a file in this place: {shown}"),
    ("worktrees-api/src/agents.rs", "no agent is running in this place"),
    ("worktrees-api/src/agents.rs", "no agent this place launched is running in "),
    ("worktrees-api/src/agents.rs", "agent_model_switch changes a Codex lane's model; Claude's is changed with /model"),
    ("worktrees-api/src/agents.rs", "this Codex lane is driven through its screen ({why}), so its model is changed in its terminal"),
    ("worktrees-core/src/ops.rs", "is already checked out in worktree '{}'"),
    ("worktrees-core/src/ops.rs", "The place is ready; to launch anyway"),
    ("worktrees-core/src/ops.rs", "The place is ready. To start Codex anyway"),
    ("worktrees-core/src/ops.rs", "exists but is not a registered worktree"),
    ("worktrees-core/src/ops.rs", "changed since confirmation"),
    // Shown as they are, or read by a client this repository does not hold.
    ("worktrees-cli/src/serve/resolve.rs", "no such place: {slug}"),
    ("worktrees-cli/src/serve/resolve.rs", "not a place root: {raw}"),
    ("worktrees-cli/src/serve/resolve.rs", "not a place slug: {raw:?}"),
    ("worktrees-cli/src/serve/shareimage.rs", "outside this place: {path}"),
    ("worktrees-api/src/agents.rs", "this lane is not driven through an app-server"),
    ("worktrees-api/src/agents.rs", "this Codex lane runs on its own app-server: change its model or effort with agent_model_switch"),
    ("worktrees-api/src/agents.rs", "this place has no Codex rollout yet"),
    ("worktrees-api/src/agents.rs", "has a session file worktrees can't read ({})"),
    ("worktrees-api/src/digest.rs", "not on this device: the digest lists every project's places"),
    ("worktrees-api/src/disk.rs", "not a place: {slug}"),
    ("worktrees-api/src/disk.rs", "no place {slug}"),
    ("worktrees-api/src/files.rs", "not a place: {slug}"),
    ("worktrees-api/src/files.rs", "only a place under .worktrees/ can ask (main) about its plan"),
    ("worktrees-api/src/files.rs", "refusing to put the place name {slug:?} in a prompt"),
    ("worktrees-api/src/keepawake.rs", "this computer has nothing Worktrees can hold sleep off with"),
    ("worktrees-api/src/ops.rs", "no such place: {slug}"),
    ("worktrees-api/src/projects.rs", "{shown}: worktrees never writes inside .git, for any caller"),
    ("worktrees-api/src/projects.rs", "{shown}: worktrees never writes this file directly"),
    ("worktrees-api/src/term.rs", "no such place: {slug}"),
    ("worktrees-core/src/attach.rs", "does not resolve to the place's own folder"),
    ("worktrees-core/src/attach.rs", "no place at {}"),
    ("worktrees-core/src/codexdrive.rs", "this lane has no app-server"),
    ("worktrees-core/src/codexdrive.rs", "the lane's thread could not be read"),
    ("worktrees-core/src/codexdrive.rs", "the lane is in a state this build does not know ({o})"),
    ("worktrees-core/src/codexdrive.rs", "the lane's turn changed while sending; nothing was sent"),
    ("worktrees-core/src/codexlane.rs", "this Codex lane is not on its own app-server, so its model cannot be switched from here"),
    ("worktrees-core/src/lineage.rs", "no such place: {slug}"),
    ("worktrees-core/src/lineage.rs", "no such place to move it under: {target}"),
];

/// How a reword of the ones above reads: none may come back beside the kept
/// words in these files.
const REWORDED: &[(&str, &str)] = &[
    ("worktrees-core/src/safepath.rs", "outside this lane"),
    ("worktrees-core/src/safepath.rs", "in lane {}'s tree"),
    ("worktrees-cli/src/serve/resolve.rs", "such lane"),
    ("worktrees-cli/src/serve/resolve.rs", "not a lane"),
    ("worktrees-cli/src/serve/shareimage.rs", "outside this lane"),
    ("worktrees-cli/src/serve/shareimage.rs", "\"in lane "),
    ("worktrees-api/src/agents.rs", "running in this lane"),
    ("worktrees-api/src/agents.rs", "a Codex worker's model"),
    ("worktrees-api/src/agents.rs", "this Codex worker"),
];

fn shipped(file: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join(file);
    let src = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    // The code alone: a test's or a comment's copy of the words says nothing.
    let code = src.split("\n#[cfg(test)]\nmod tests").next().unwrap();
    code.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_words_an_installed_phone_matches_are_kept() {
    let lost: Vec<String> = SAID.iter().filter(|(f, w)| !shipped(f).contains(w)).map(|(f, w)| format!("{f}: {w}")).collect();
    assert!(lost.is_empty(), "reworded or gone; an installed phone may match these:\n  {}", lost.join("\n  "));
    let back: Vec<String> = REWORDED.iter().filter(|(f, w)| shipped(f).contains(w)).map(|(f, w)| format!("{f}: {w}")).collect();
    assert!(back.is_empty(), "say it as 0.63 did, and reword it in app/src/hostwords.ts:\n  {}", back.join("\n  "));
}
