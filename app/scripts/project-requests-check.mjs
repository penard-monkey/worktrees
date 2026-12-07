// The rule that decides which project requests are NEWS (ProjectRequests.tsx
// `freshRequests`, workspace-chat-powers.md §11.1): the first push a window
// hears is a baseline, so a request asked before the window opened (or an
// older build's pending one) is shown and never announced; later pushes
// announce only ids not seen before, once. Loads the real source.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
const src = readFileSync(fileURLToPath(new URL("../src/ProjectRequests.tsx", import.meta.url)), "utf8");
const m = src.match(/export function freshRequests[\s\S]*?\n}\n/);
let failed = 0;
const ok = (c, msg) => { if (!c) failed++; console.log((c ? "ok   " : "not ok ") + msg); };
ok(!!m, "freshRequests is in ProjectRequests.tsx");
const js = m[0]
  .replace(/^export /, "")
  .replace(/\(seen: [^,]+, rows: [^)]+\): \{[^}]+\}/, "(seen, rows)")
  .replace(/: ProjReq\[\]/g, "");
const freshRequests = new Function(`${js}; return freshRequests;`)();
const r = (id) => ({ id });
const a = freshRequests(null, [r("A"), r("B")]);
ok(a.fresh.length === 0 && a.seen.has("A") && a.seen.has("B"), "the first push is a baseline: nothing announced");
const b = freshRequests(a.seen, [r("A"), r("B"), r("C")]);
ok(b.fresh.map((x) => x.id).join() === "C", "a later push announces only the new id");
const c = freshRequests(b.seen, [r("C")]);
ok(c.fresh.length === 0, "a request seen once is never announced again");
const d = freshRequests(c.seen, [r("A")]);
ok(d.fresh.length === 0, "…even after it left a push and came back");
ok(/usePendingRequests\(wsChatsOn \|\| ideasOn, /.test(readFileSync(fileURLToPath(new URL("../src/App.tsx", import.meta.url)), "utf8")), "App hears the push when either beta is on");
ok(/notifyMode\.current !== "off" && document\.visibilityState === "hidden"\) notify\(/.test(readFileSync(fileURLToPath(new URL("../src/App.tsx", import.meta.url)), "utf8")), "the system notification follows the notify setting, and only while hidden");
console.log(failed ? `${failed} failed` : "all ok");
process.exitCode = failed ? 1 : 0;
