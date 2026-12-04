// Real App + IPC store: congestion belongs in the bottom rail, including
// when a background workspace refresh routes its refusal through fail().
// VITE_MOCK=1 vite --port 1469 --strictPort (in app/)
// PLAYWRIGHT_MODULE=<path>/playwright/index.mjs node app/scripts/engine-busy-browser.mjs
import assert from "node:assert/strict";
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.MOCK_URL ?? "http://localhost:1469";
for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  try {
    for (const width of [720, 1440]) {
      const page = await browser.newPage({ viewport: { width, height: 900 } });
      const errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(base);
      await page.waitForSelector(".app");
      await page.waitForFunction(() => !!window.__mock);
      await page.evaluate(async () => {
        const ipc = await import("/src/ipc.ts");
        ipc.openDoor({
          ...ipc.tauriDoor,
          invoke: (cmd, args) => cmd === "list_workspace" ? Promise.reject("busy") : ipc.tauriDoor.invoke(cmd, args),
        });
        // Emit the real listener's event; the failed refresh calls App.fail.
        window.__mock.diskAddPlace("engine-busy-check");
      });
      const notice = page.getByTestId("engine-busy");
      await notice.waitFor();
      assert.match(await notice.textContent(), /Engine busy · \d+ requests? refused · list workspace/);
      assert.equal(await notice.evaluate((e) => !!e.closest(".usage-strip")), true);
      assert.equal(await page.getByTestId("err-dismiss").count(), 0, "no global busy toast");
      const title = await notice.getByRole("status").getAttribute("title");
      assert.match(title, /Last refused request: list_workspace/);
      assert.match(title, /client had \d+ requests awaiting replies/);
      assert.match(title, /not automatically retried/);
      assert.equal(await notice.getByRole("button").evaluate((e) => {
        const r = e.getBoundingClientRect();
        return r.width > 0 && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight;
      }), true, "dismiss stays in the viewport");
      await page.evaluate(async () => {
        const ipc = await import("/src/ipc.ts");
        ipc.openDoor(ipc.tauriDoor);
        await ipc.invoke("list_workspace");
      });
      assert.equal(await notice.count(), 1, "success does not conceal the earlier refusal");
      if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/${name}-${width}-busy.png` });
      await page.getByRole("button", { name: "Dismiss engine busy notice" }).click();
      await notice.waitFor({ state: "detached" });
      assert.deepEqual(errors, []);
      console.log(`ok ${name} ${width}px: background failure, rail context, no toast, dismiss`);
      await page.close();
    }
  } finally {
    await browser.close();
  }
}
