// Both hosts show an error from a conversation act (the owner's report of
// 2026-12-01, "It looks weird"): a refused New conversation at the live-agent
// cap must
//   1. show IN the conversations panel, beside the button that caused it, so
//      a narrow window (where the panel covers the document column) still
//      shows it;
//   2. be one short line first ("Could not start: 4 agents are already live
//      (limit 4).") with the engine's whole text behind Details, wrapped so a
//      long session name never runs past the panel's edge, and a Dismiss;
//   3. clear when the same act next succeeds, and when the person switches idea.
// The engine's message is unchanged: shaping is the client's. Chromium AND
// WebKit, narrow and wide, against the mock.
//
//   VITE_MOCK=1 vite --port 1468 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/playwright/index.mjs IDEAS_MOCK_URL=http://localhost:1468 \
//     node app/scripts/idea-conv-error-browser.mjs
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.IDEAS_MOCK_URL ?? "http://localhost:1468";
const SHOTS = process.env.IDEAS_SCREENSHOTS;
const JELLY = "01JC8Z4K3M9QX2T7VB00000901", GPU = "01JC8Z4K3M9QX2T7VB00000902";
const SHORT = "Could not start: 4 agents are already live (limit 4).";
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const until = (page, fn, arg, ms = 5000) => page.waitForFunction(fn, arg, { timeout: ms }).then(() => true, () => false);
const reachable = (page, sel) => page.evaluate((sel) => {
  const el = document.querySelector(sel);
  if (!el) return false;
  const r = el.getBoundingClientRect();
  const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
  return !!hit && (hit === el || el.contains(hit));
}, sel);
const ERR = "[data-testid=idea-chat] [data-testid=idea-conv-error]";

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  try {
  for (const host of ["main", "companion"]) for (const width of [720, 1400]) {
    const tag = `[${name} ${host} ${width}px]`;
    const page = await browser.newPage({ viewport: { width, height: 820 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    if (host === "main") {
      await page.addInitScript(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ settings_rev: 5, nav_pinned: false, nav_view: "workspaces", beta_ideas: true, restore_last: false })));
      await page.goto(`${BASE}/?ideas=seed&workspaces=1&folding=0&ideareply=100`);
      await page.getByTestId("ideas-rail").click();
      await page.locator(`[data-scope=unlinked] [data-idea='${JELLY}'] [data-testid=drawer-row-open]`).click();
    } else {
      await page.goto(`${BASE}/companion/index.html?ideas=seed&ideareply=100`);
      await page.click(`[data-idea='${JELLY}'] button.ix-row-main`);
    }
    await page.click("[data-testid=ideas-chat-toggle]");
    await page.waitForSelector("[data-testid=idea-conv-first]");
    await page.evaluate(() => window.__mock.refuseStarts(2));

    // ── refused: the short line, in the panel ──
    await page.click("[data-testid=idea-conv-first]");
    ok(await until(page, (s) => !!document.querySelector(s), ERR), `${tag} a refused start shows its error in the conversations panel`);
    ok(await reachable(page, ERR), `${tag} …where it can be seen (hit-tested)`);
    ok(await page.locator(`${ERR} [data-testid=idea-conv-error-short]`).textContent({ timeout: 2000 }).catch(() => "none") === SHORT, `${tag} …as one short line (${await page.locator(`${ERR} [data-testid=idea-conv-error-short]`).textContent({ timeout: 2000 }).catch(() => "none").catch(() => "none")})`);
    ok(await page.locator("[data-testid=ideas-notice]").count() === 0, `${tag} …and not as the window's wall of text`);
    const geo = await page.evaluate((s) => {
      const e = document.querySelector(s), b = document.querySelector("[data-testid=idea-conv-first]");
      const r = e.getBoundingClientRect(), q = b.getBoundingClientRect();
      return { gap: Math.min(Math.abs(q.top - r.bottom), Math.abs(r.top - q.bottom)), h: r.height };
    }, ERR);
    ok(geo.gap < 48, `${tag} …beside the button that caused it (${Math.round(geo.gap)}px away)`);
    // Details: the engine's whole text, wrapped inside the panel.
    const details = page.locator(`${ERR} [data-testid=idea-conv-error-details]`);
    ok(await details.count() === 1 && !(await details.evaluate((d) => d.open)), `${tag} the full text is behind Details, closed`);
    await page.locator(`${ERR} summary`).click();
    const full = await details.evaluate((d) => d.querySelector("[data-testid=idea-conv-error-full]")?.textContent ?? "");
    ok(full.startsWith("Not started: 4 agents") && full.includes("worktrees~ws~01M8E4D0YXRG8GA7TF6PFESTED") && full.includes("config.toml"), `${tag} …the engine's message unchanged`);
    const fit = await page.evaluate((s) => {
      const e = document.querySelector(s), panel = document.querySelector("[data-testid=idea-chat]");
      const p = panel.getBoundingClientRect();
      const inside = [...e.querySelectorAll("*")].every((x) => { const r = x.getBoundingClientRect(); return r.width === 0 || (r.left >= p.left - 0.5 && r.right <= p.right + 0.5); });
      return { inside, over: e.scrollWidth - e.clientWidth };
    }, ERR);
    ok(fit.inside && fit.over <= 0, `${tag} …wrapped inside the panel (overflow ${fit.over}px)`);
    if (SHOTS) await page.locator("[data-testid=idea-chat]").screenshot({ path: `${SHOTS}/idea-conv-error-${host}-${name}-${width}.png` });
    // Dismiss.
    await page.click(`${ERR} [data-testid=idea-conv-error-dismiss]`);
    ok(await until(page, (s) => !document.querySelector(s), ERR), `${tag} Dismiss takes it away`);

    // ── a later success clears it ──
    await page.click("[data-testid=idea-conv-first]");
    ok(await until(page, (s) => !!document.querySelector(s), ERR), `${tag} refused again`);
    await page.click("[data-testid=idea-conv-first]");
    ok(await until(page, () => !!document.querySelector("[data-testid=idea-chat]")?.dataset.conv), `${tag} the next start succeeds`);
    ok(await until(page, (s) => !document.querySelector(s), ERR), `${tag} …and the old error is gone beside the running conversation`);

    // ── switching idea clears it ──
    await page.evaluate(() => window.__mock.refuseStarts(1));
    await page.click("[data-testid=idea-conv-menu]");
    await page.click("[data-testid=idea-conv-new]");
    ok(await until(page, (s) => !!document.querySelector(s), ERR), `${tag} a refused New conversation from the menu shows too`);
    if (width < 1000) await page.click("[data-testid=ideas-chat-toggle]").catch(() => {});
    if (host === "main") {
      await page.getByTestId("ideas-rail").click();
      await page.locator(`[data-scope=unlinked] [data-idea='${GPU}'] [data-testid=drawer-row-open]`).click();
      await page.getByTestId("ideas-chat-toggle").click();
    } else await page.click(`[data-idea='${GPU}'] button.ix-row-main`);
    if (!(await page.locator("[data-testid=idea-chat]").count())) await page.click("[data-testid=ideas-chat-toggle]");
    ok(await until(page, () => !!document.querySelector("[data-testid=idea-chat]")), `${tag} another idea's panel`);
    ok(await until(page, (s) => !document.querySelector(s), ERR), `${tag} …switching idea cleared the error`);
    ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
    await page.close();
  }
  } finally {
    await browser.close();
  }
}
console.log(failed ? `${failed} failed` : "all ok");
process.exitCode = failed ? 1 : 0;
