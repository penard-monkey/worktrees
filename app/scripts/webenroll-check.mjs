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
const { enrollView, otherPort, parsePort, portTaken, statusEvery } = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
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

// The HTTPS port in "Turn on…". Without it a host whose 8443 another program
// holds could turn web access on only from the CLI. The refusals are
// serve's own (`tailscale.rs` / `web/mod.rs`): read from the source, so a
// reworded one fails here instead of quietly losing the "Use …" button.
for (const [t, n] of [["443", 443], [" 8443 ", 8443], ["65535", 65535], ["0", null], ["65536", null], ["", null], ["84e2", null], ["-1", null], ["8443.5", null]])
  want(`port typed as ${JSON.stringify(t)}`, parsePort(t), n);
want("offered for a taken 443", otherPort([443]), 8443);
want("offered for a taken 8443", otherPort([8443]), 8444);
want("offered when both are taken", otherPort([8443, 8444]), 8445);
want("whichever was refused last", otherPort([8444, 8443]), 8445);
want("never Funnel's 10000", otherPort(Array.from({ length: 10000 - 8443 }, (_, i) => 8443 + i)), 10001);
want("no refusal", portTaken(null), null);
want("443 maps to another program", portTaken("Tailscale Serve already maps HTTPS port 443 to http://127.0.0.1:9"), 443);
want("443 used otherwise", portTaken("Tailscale Serve already uses HTTPS port 443 for something else"), 443);
want("443 is on the internet", portTaken("HTTPS port 443 is public (Tailscale Funnel); web access takes a port only the tailnet reaches"), 443);
want("something listens on 8443", portTaken("HTTPS port 8443 is already in use by another program on this computer or by Tailscale itself: wait a moment and try again, or choose another port"), 8443);
want("another refusal", portTaken("Tailscale is not connected here (state NeedsLogin)"), null);
const web = fileURLToPath(new URL("../../crates/worktrees-cli/src/serve/web/", import.meta.url));
const rs = fs.readdirSync(web).filter((f) => f.endsWith(".rs")).map((f) => fs.readFileSync(web + f, "utf8")).join("\n");
want("serve still says it that way", /Tailscale Serve already maps HTTPS port \{/.test(rs) && /Tailscale Serve already uses HTTPS port \{/.test(rs) && /"HTTPS port \{https_port\} is public \(/.test(rs) && /"HTTPS port \{https_port\} is already in use by another program on this computer or by Tailscale itself/.test(rs), true);
const panel = fs.readFileSync(fileURLToPath(new URL("../src/WebAccessPanel.tsx", import.meta.url)), "utf8");
want("the panel sends the port", /act\("web_enable", \{ login, https_port: port \}/.test(panel), true);

// Each `web_status` runs the `tailscale` command on the host, so an open
// section asks every two seconds only while an enrollment is open.
want("off", statusEvery(false, { on: false, serving: false }), 30000);
want("serving, nothing changing", statusEvery(false, { on: true, serving: true }), 30000);
want("on, not serving yet", statusEvery(false, { on: true, serving: false }), 10000);
want("an enrollment is open", statusEvery(true, { on: true, serving: true }), 2000);
want("the panel's one interval is that", (panel.match(/setInterval\(\(\) => void read\(\), [^)]*\)/g) ?? []).join(), "setInterval(() => void read(), every)");
process.exit(bad ? 1 : 0);
