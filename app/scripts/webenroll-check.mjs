// Guards what Settings → Web access draws for an enrollment it issued
// (webenroll.ts): the link and its QR stay up while `web_status` reports the
// enrollment `issued`, which it does from its first poll on. Reading any
// reported enrollment as "a browser opened it" hid the QR two seconds after it
// appeared, before anyone could scan it (2026-12-21).
//
//   node app/scripts/webenroll-check.mjs [webenroll.ts]   # non-zero on failure
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const file = process.argv[2] ?? fileURLToPath(new URL("../src/webenroll.ts", import.meta.url));
const js = (await transformWithEsbuild(fs.readFileSync(file, "utf8"), "webenroll.ts", { loader: "ts", format: "esm" })).code;
const { enrollView } = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
let bad = 0;
const want = (label, got, exp) => {
  if (got === exp) console.log(`ok   ${label}: ${got}`);
  else { console.error(`FAIL ${label}: ${got}, want ${exp}`); bad++; }
};
want("nothing issued", enrollView(null, null), "none");
want("issued, not polled yet", enrollView("e1", null), "qr");
want("issued, the poll reports it issued", enrollView("e1", { id: "e1", stage: "issued" }), "qr");
want("a browser opened the link", enrollView("e1", { id: "e1", stage: "claimed" }), "claimed");
want("its passkey waits for Allow", enrollView("e1", { id: "e1", stage: "pending" }), "ask");
for (const s of ["allowed", "denied", "expired"]) want(`decided: ${s}`, enrollView("e1", { id: "e1", stage: s }), "none");
want("another console replaced it", enrollView("e1", { id: "e2", stage: "pending" }), "qr");
process.exit(bad ? 1 : 0);
