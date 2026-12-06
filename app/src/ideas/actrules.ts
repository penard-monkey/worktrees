// The rules of the acts between ideas that the windows share: when an Undo may
// run (Merge, Combine, Split), where a drawer ask goes, when a Split is stale.
// No import at runtime: ideas-acts-check.mjs loads it as a `data:` module.
//
// - The record is kept in localStorage, which every window of this machine
//   shares, not only in the hook that made it: a Merge or a Combine done in a
//   pane window lands on an idea MAIN shows (the pane's own idea is gone), and
//   Undo is offered where the survivor is open (review of #757, finding 4).
// - Undo writes nothing unless every idea it would write is as the act left it:
//   the target and any idea the act made, by their mtime; and a source it would
//   recreate must still be merged away. A source restored by hand from History,
//   and maybe edited since, is live again, and Undo would write over it
//   (finding 5).

export type UndoRecord = {
  /** Where Undo is offered: the idea the act left the person on. */
  id: string;
  restore: { id: string; version: string }[];
  remove: string[];
  expected: { id: string; mtime: number }[];
  at: number;
};
/** What `idea_read` answers, or `null` when there is no such idea. A merged-away
 *  id lands on the idea that took it, under that idea's id. */
export type Seen = { id: string; mtime: number; title: string } | null;

export const UNDO_KEY = "wt.ideas.undo";
/** An Undo nobody pressed is not offered for ever. */
export const UNDO_TTL_MS = 30 * 60_000;
export const CHANGED = "The idea changed after this action. Use History to restore a version.";

const str = (v: unknown): v is string => typeof v === "string" && v.length > 0;
export function readUndo(raw: string | null, now: number): UndoRecord | null {
  let v: Record<string, unknown> | null = null;
  try { v = JSON.parse(raw ?? "null") as Record<string, unknown> | null; } catch { return null; }
  if (!v || typeof v !== "object" || !str(v.id) || typeof v.at !== "number" || now - v.at > UNDO_TTL_MS || v.at > now + 5_000) return null;
  const restore = Array.isArray(v.restore) ? v.restore : null, remove = Array.isArray(v.remove) ? v.remove : null, expected = Array.isArray(v.expected) ? v.expected : null;
  if (!restore || !remove || !expected) return null;
  if (!restore.every((r) => r && str(r.id) && str(r.version)) || !remove.every(str) || !expected.every((e) => e && str(e.id) && typeof e.mtime === "number")) return null;
  return { id: v.id, restore, remove, expected, at: v.at } as UndoRecord;
}

/** Every idea an Undo writes: each is saved where it is open before it runs. */
export const undoIds = (u: UndoRecord): string[] => [...new Set([...u.expected.map((e) => e.id), ...u.restore.map((r) => r.id), ...u.remove])];

/** Why this Undo must not run, for a person; `null` when it may. */
export async function undoRefusal(u: UndoRecord, read: (id: string) => Promise<Seen>): Promise<string | null> {
  for (const e of u.expected) {
    const d = await read(e.id);
    if (!d || d.id !== e.id || d.mtime !== e.mtime) return CHANGED;
  }
  for (const r of u.restore) {
    if (u.expected.some((e) => e.id === r.id)) continue;
    const d = await read(r.id);
    if (d && d.id === r.id) return `“${d.title || "Untitled"}” is back since this action and may have been edited, so Undo would write over it. Use History to restore a version.`;
  }
  return null;
}

/** A Relate or Merge asked from main's drawer for an idea that is out in a
 *  pane window: that window opens the picker (review of #757, finding 9). */
export const ACT_ASK_KEY = "wt.ideas.act";
export type ActAsk = { id: string; act: "relate" | "merge"; n: number };
export function readActAsk(raw: string | null, now: number): ActAsk | null {
  let v: Record<string, unknown> | null = null;
  try { v = JSON.parse(raw ?? "null") as Record<string, unknown> | null; } catch { return null; }
  if (!v || typeof v !== "object" || !str(v.id) || (v.act !== "relate" && v.act !== "merge") || typeof v.n !== "number" || now - v.n > 60_000 || v.n > now + 5_000) return null;
  return { id: v.id, act: v.act, n: v.n };
}

/** Why a Split must not run on the selection it was asked on, or `null`: the
 *  offsets are the editor's, and only mean the file's text while the two are
 *  the same text, in the same idea. */
export function splitStale(sel: { id: string; document: string }, id: string, file: string): string | null {
  return sel.id !== id || sel.document !== file ? "The document changed. Select the text again before splitting." : null;
}
