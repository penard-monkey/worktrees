// The rules the acts between ideas share across windows (app/src/ideas/actrules.ts;
// review of #757, findings 4, 5 and 9): when an Undo may run, what its record
// is, where a drawer's ask goes, when a Split is stale. Driven, not matched.
//   node app/scripts/ideas-acts-check.mjs        (from the repo root)
import { readFileSync } from "node:fs";
import { transformWithEsbuild } from "vite";
const src = readFileSync(new URL("../src/ideas/actrules.ts", import.meta.url), "utf8");
const js = (await transformWithEsbuild(src, "actrules.ts", { loader: "ts" })).code;
const R = await import(`data:text/javascript;base64,${Buffer.from(js).toString("base64")}`);
let failed = 0;
const eq = (m, got, want) => { if (JSON.stringify(got) !== JSON.stringify(want)) { failed++; console.log(`not ok — ${m}\n     got: ${JSON.stringify(got)}\n    want: ${JSON.stringify(want)}`); } else console.log(`ok   ${m}`); };
const A = "01JC8Z4K3M9QX2T7VB00000901", B = "01JC8Z4K3M9QX2T7VB00000902", N = "01JC8Z4K3M9QX2T7VB00000909";
const now = 5_000_000;

// A merge of A into B: Undo is offered on B, restores both, and expects B as the merge left it.
const merge = { id: B, restore: [{ id: A, version: "v-a" }, { id: B, version: "v-b" }], remove: [], expected: [{ id: B, mtime: 200 }], at: now };
// A combine of A and B into N: N goes, both come back.
const combine = { id: N, restore: [{ id: A, version: "v-a" }, { id: B, version: "v-b" }], remove: [N], expected: [{ id: N, mtime: 300 }, { id: N, mtime: 300 }], at: now };
/** idea_read as the engine answers it: a merged-away id lands on its survivor. */
const disk = (ideas) => async (id) => ideas[id] ?? null;

eq("a merge's Undo runs while all is as the merge left it (A merged into B)",
  await R.undoRefusal(merge, disk({ A: null, [A]: { id: B, mtime: 200, title: "B" }, [B]: { id: B, mtime: 200, title: "B" } })), null);
eq("…and refuses after a later edit of B",
  await R.undoRefusal(merge, disk({ [A]: { id: B, mtime: 250, title: "B" }, [B]: { id: B, mtime: 250, title: "B" } })), R.CHANGED);
eq("…and refuses when A was restored by hand since (it is live again, and may be edited)",
  await R.undoRefusal(merge, disk({ [A]: { id: A, mtime: 900, title: "Jellyfin" }, [B]: { id: B, mtime: 200, title: "B" } })),
  "“Jellyfin” is back since this action and may have been edited, so Undo would write over it. Use History to restore a version.");
eq("…a source that is simply gone (removed, not merged) is not in its way",
  await R.undoRefusal(merge, disk({ [B]: { id: B, mtime: 200, title: "B" } })), null);
eq("a combine's Undo runs while the combined idea is as it was made",
  await R.undoRefusal(combine, disk({ [N]: { id: N, mtime: 300, title: "Together" } })), null);
eq("…refuses once the combined idea is gone or edited",
  [await R.undoRefusal(combine, disk({})), await R.undoRefusal(combine, disk({ [N]: { id: N, mtime: 301, title: "Together" } }))], [R.CHANGED, R.CHANGED]);
eq("…and when a source came back meanwhile",
  (await R.undoRefusal(combine, disk({ [N]: { id: N, mtime: 300, title: "Together" }, [B]: { id: B, mtime: 1, title: "B" } })))?.startsWith("“B” is back"), true);
eq("every idea an Undo writes is saved where it is open first", R.undoIds(combine), [N, A, B]);

const raw = (o) => JSON.stringify(o);
eq("the record is read back as written, in any window", R.readUndo(raw(merge), now + 1000), merge);
eq("…not past its time, nor from the future, nor malformed",
  [R.readUndo(raw(merge), now + R.UNDO_TTL_MS + 1), R.readUndo(raw({ ...merge, at: now + 60_000 }), now), R.readUndo("{", now), R.readUndo(raw({ ...merge, restore: [{ id: A }] }), now), R.readUndo(null, now)],
  [null, null, null, null, null]);

eq("a drawer ask for a popped-out idea is read by its window",
  R.readActAsk(raw({ id: A, act: "merge", n: now }), now + 10), { id: A, act: "merge", n: now });
eq("…but not an unknown act, a stale or a malformed one",
  [R.readActAsk(raw({ id: A, act: "remove", n: now }), now), R.readActAsk(raw({ id: A, act: "relate", n: now }), now + 60_001), R.readActAsk("[", now)], [null, null, null]);

eq("a Split runs on the text it was selected in", R.splitStale({ id: A, document: "# A\n\nx 🥔\r\n" }, A, "# A\n\nx 🥔\r\n"), null);
eq("…and not once the file moved, or in another idea",
  [R.splitStale({ id: A, document: "# A\n" }, A, "# A\nmore\n"), R.splitStale({ id: B, document: "# A\n" }, A, "# A\n")],
  ["The document changed. Select the text again before splitting.", "The document changed. Select the text again before splitting."]);

console.log(failed ? `\nideas-acts-check: ${failed} failure(s)` : "\nideas-acts-check: all ok");
process.exit(failed ? 1 : 0);
