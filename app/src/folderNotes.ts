// What the corner says when two folders held Riverpup's data (dirmove.rs
// `notes`, through `settings_info`): read once the engine is up, and dismissed
// for good, per wording, in this window's own storage. Settings → Data &
// privacy goes on saying it while the other folder is there.
import { useSyncExternalStore } from "react";
import { invoke, windowOnHost } from "./ipc";

const KEY = "riverpup.folder-notes-seen";
const NONE: string[] = [];
let notes: string[] = NONE;
const subs = new Set<() => void>();
const set = (next: string[]) => { notes = next; subs.forEach((f) => f()); };

/** Which of `now` the person has not dismissed. */
export function unseen(now: string[], seen: string | null): string[] {
  let known: unknown;
  try { known = JSON.parse(seen ?? "[]"); } catch { known = []; }
  return now.filter((n) => !(Array.isArray(known) && known.includes(n)));
}

export async function readFolderNotes(): Promise<void> {
  if (!windowOnHost()) return; // the paired host's folders are its own window's to say
  try {
    const i = await invoke<{ notes?: string[] }>("settings_info");
    set(unseen(i.notes ?? NONE, localStorage.getItem(KEY)));
  } catch (e) {
    invoke("log_event", { level: "warn", msg: `folder notes: ${String(e)}` }).catch(() => {});
  }
}

export function dismissFolderNotes(): void {
  try { localStorage.setItem(KEY, JSON.stringify(notes)); } catch { /* private storage: it comes back */ }
  set(NONE);
}

export function useFolderNotes(): string[] {
  return useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => notes);
}
