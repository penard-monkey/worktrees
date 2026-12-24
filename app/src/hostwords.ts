// The host's words, in Riverpup's.
//
// A refusal's words are part of the protocol: an installed phone reads some of
// them, so the host keeps saying "place" and "worktrees" exactly as Worktrees
// did (crates/worktrees-cli/tests/device_words.rs holds them). This window
// calls the same thing a lane, so it says so here: `ipc.ts` rewords a rejected
// call and a failed command's output on the way in, `ImagePicture` what a
// guest's own socket brings. A host from any version reads the same.
//
// The fixed words only, never what a refusal quotes: a path or a branch may
// itself say "place". No import, so any check can load this file.
//
// NOT here: `no agent is running in this place` and `no agent this place
// launched is running in `, which chat.ts matches (`AGENT_ERR`) and words.

/** [the host's fixed words, ours]. `at: "start"`, unless they sit inside a
 *  longer line of the CLI's output. */
export const HOST_WORDS: readonly { host: string; ours: string; at: "start" | "any" }[] = [
  { host: "outside this place: ", ours: "outside this lane: ", at: "start" },
  { host: "not a file in this place: ", ours: "not a file in this lane: ", at: "start" },
  { host: "no such place: ", ours: "no such lane: ", at: "start" },
  { host: "no such place to move it under: ", ours: "no such lane to move it under: ", at: "start" },
  { host: "no place at ", ours: "no lane at ", at: "start" },
  { host: "not a place root: ", ours: "not a lane's folder: ", at: "start" },
  { host: "not a place slug: ", ours: "not a lane's name: ", at: "start" },
  { host: "not a place: ", ours: "not a lane: ", at: "start" },
  { host: "only a place under .worktrees/ can ask", ours: "only a lane under .worktrees/ can ask", at: "start" },
  { host: "refusing to put the place name ", ours: "refusing to put the lane name ", at: "start" },
  { host: "this place has no Codex rollout yet", ours: "this lane has no Codex rollout yet", at: "start" },
  { host: "this lane is not driven through an app-server", ours: "this worker is not driven through an app-server", at: "start" },
  { host: "this lane has no app-server", ours: "this worker has no app-server", at: "start" },
  { host: "the lane's thread could not be read", ours: "the worker's thread could not be read", at: "start" },
  { host: "the lane is in a state this build does not know", ours: "the worker is in a state this build does not know", at: "start" },
  { host: "the lane's turn changed while sending", ours: "the worker's turn changed while sending", at: "start" },
  { host: "this Codex lane is driven through its screen", ours: "this Codex worker is driven through its screen", at: "start" },
  { host: "this Codex lane runs on its own app-server", ours: "this Codex worker runs on its own app-server", at: "start" },
  { host: "this Codex lane is not on its own app-server", ours: "this Codex worker is not on its own app-server", at: "start" },
  { host: "agent_model_switch changes a Codex lane's model", ours: "agent_model_switch changes a Codex worker's model", at: "start" },
  { host: "this computer has nothing Worktrees can hold sleep off with", ours: "this computer has nothing Riverpup can hold sleep off with", at: "start" },
  { host: "has a session file worktrees can't read (", ours: "has a session file Riverpup can't read (", at: "any" },
  { host: "worktrees never writes inside .git, for any caller", ours: "Riverpup never writes inside .git, for any caller", at: "any" },
  { host: "worktrees never writes this file directly", ours: "Riverpup never writes this file directly", at: "any" },
  { host: "The place is ready", ours: "The lane is ready", at: "any" },
];

/** `in place <slug>'s tree, not (main)'s: …`, whose slug sits in the middle. */
const IN_TREE = /^in place (.+?)'s tree, not \(main\)'s/;

export function hostWords(said: string): string {
  if (IN_TREE.test(said)) return said.replace(IN_TREE, (_, slug) => `in lane ${slug}'s tree, not (main)'s`);
  let out = said;
  for (const w of HOST_WORDS) {
    if (w.at === "start") {
      if (out.startsWith(w.host)) return w.ours + out.slice(w.host.length);
    } else if (out.includes(w.host)) {
      out = out.split(w.host).join(w.ours);
    }
  }
  return out;
}

/** A command's answer with its `output` reworded, when it says it failed. */
export function hostAnswer<T>(v: T): T {
  const r = v as { ok?: unknown; output?: unknown } | null;
  if (!r || typeof r !== "object" || r.ok !== false || typeof r.output !== "string") return v;
  const output = hostWords(r.output);
  return output === r.output ? v : { ...v, output };
}
