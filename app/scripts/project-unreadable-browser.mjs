// A project whose list entry failed (#846): "repo gone" only when the folder is
// not there; otherwise "can't open", with the reason under it. By hand:
//   cd app && VITE_MOCK=1 ./node_modules/.bin/vite --port 1457 --strictPort
//   PLAYWRIGHT_MODULE=<playwright/index.mjs> node app/scripts/project-unreadable-browser.mjs
import fs from "node:fs";
import { fileURLToPath } from "node:url";
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.UNREADABLE_MOCK_URL ?? "http://localhost:1457";
const SHOTS = fileURLToPath(new URL("../../.worktrees-attachments/agent/", import.meta.url));
fs.mkdirSync(SHOTS, { recursive: true });
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
for (const [name, engine] of [["chromium", chromium], ["webkit", webkit]]) {
  const b = await engine.launch();
  for (const [q, label, words] of [["", "repo gone", null], ["?unreadable=macos", "can't open", "macOS is blocking your Documents folder"], ["?unreadable=git", "can't open", "Not inside a git repository."]]) {
    const p = await b.newPage({ viewport: { width: 1280, height: 1000 } });
    await p.addInitScript(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ places_side: "left", dock_side: "left", settings_rev: 4, nav_pinned: true, nav_view: "all", restore_last: false })));
    await p.goto(`${BASE}/${q}`);
    const node = p.locator(".project[data-project-root$='/deleted-thing']");
    await node.locator(".pgone").waitFor();
    ok((await node.locator(".pgone").textContent()) === label, `${name} ${q || "missing"}: says ${label}`);
    const why = node.locator("[data-testid=project-unreadable]");
    if (!words) ok((await why.count()) === 0, `${name}: a missing folder offers no reason to open`);
    else {
      await why.locator("summary").first().click();
      const box = await why.boundingBox(), nav = await node.boundingBox();
      ok((await why.textContent()).includes(words), `${name} ${q}: gives the reason`);
      ok(box.x + box.width <= nav.x + nav.width + 1 && (await why.evaluate((e) => [...e.querySelectorAll("*")].every((x) => x.scrollWidth <= x.clientWidth + 1 || getComputedStyle(x).display === "inline"))), `${name} ${q}: fits the list`);
      await why.scrollIntoViewIfNeeded();
      await p.screenshot({ path: `${SHOTS}project-unreadable-${name}-${q.slice(12)}.png`, clip: { x: 0, y: 0, width: 520, height: 1000 } });
    }
    await p.close();
  }
  await b.close();
}
if (failed) process.exit(1);
