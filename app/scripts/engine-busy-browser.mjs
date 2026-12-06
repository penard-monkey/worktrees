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
      // Words in --txt-hi, hue only in the dot: text must hold 4.5:1 against
      // the strip's COMPOSITED background in every theme.
      const contrast = await notice.evaluate((el) => {
        const parse = (c) => {
          let m = c.match(/^color\(srgb ([\d.e-]+) ([\d.e-]+) ([\d.e-]+)(?: \/ ([\d.e-]+))?\)$/);
          if (m) return [+m[1] * 255, +m[2] * 255, +m[3] * 255, m[4] === undefined ? 1 : +m[4]];
          m = c.match(/^rgba?\(([\d.]+), ([\d.]+), ([\d.]+)(?:, ([\d.]+))?\)$/);
          if (m) return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]];
          throw new Error(`unparsed colour ${c}`);
        };
        const over = (top, under) => top.slice(0, 3).map((v, i) => v * top[3] + under[i] * (1 - top[3])).concat(1);
        const bgOf = (node) => {
          const stack = [];
          for (let n = node; n; n = n.parentElement) stack.push(parse(getComputedStyle(n).backgroundColor));
          return stack.reverse().reduce((acc, c) => over(c, acc), [255, 255, 255, 1]);
        };
        const lum = (c) => { const [r, g, b] = c.slice(0, 3).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
        const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
        const out = {};
        const was = document.documentElement.dataset.theme;
        for (const t of ["tokyo-night", "tokyo-day", "catppuccin-mocha", "catppuccin-latte", "nord", "gruvbox-dark"]) {
          if (t === "tokyo-night") delete document.documentElement.dataset.theme; else document.documentElement.dataset.theme = t;
          const text = el.querySelector('[role="status"]');
          const bg = bgOf(text);
          out[t] = {
            text: +ratio(over(parse(getComputedStyle(text).color), bg), bg).toFixed(2),
            dot: +ratio(over(parse(getComputedStyle(el.querySelector(".engine-busy-dot")).backgroundColor), bg), bg).toFixed(2),
          };
        }
        if (was === undefined) delete document.documentElement.dataset.theme; else document.documentElement.dataset.theme = was;
        return out;
      });
      for (const [t, r] of Object.entries(contrast)) assert.ok(r.text >= 4.5, `${t}: notice text ${r.text}:1`);
      if (width === 1440) console.log(`contrast ${name}: ${JSON.stringify(contrast)}`);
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
