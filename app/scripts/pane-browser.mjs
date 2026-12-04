// Browser gate for pane windows, slice A (docs/proposals/ideas-in-main-window.md
// §4.3, §4.5, §4.6; src-tauri/src/pane.rs, app/src/pane/), in Chromium AND
// WebKit against the mock. A pane window is a TAB here (the mock's `pane_open`),
// and the shim's map and events are the main tab's mock, which a pane tab tells
// about Dock and its own close over a BroadcastChannel.
//
//   VITE_MOCK=1 vite --port 1477 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/node_modules/playwright/index.mjs \
//     PANE_MOCK_URL=http://localhost:1477 node app/scripts/pane-browser.mjs
//
// What it holds:
//   - Pop out is in a place's menu with the Ideas beta on, and nowhere with it
//     off or on a remote-door window (§6, D11).
//   - Popping out the place main shows leaves main a card, with no agent
//     terminal or chat mounted for it (§4.6), and the row a ⇱.
//   - A nav click on it asks `pane_focus` and leaves main's selection alone.
//   - The pane window draws the place's top bar, centre and right rail, no
//     nav and no left rail, with Main window and Dock to main, and no
//     Back or Forward until it has a history of its own.
//   - Dock to main: main selects it, the card and the mark go, the tab closes.
//     An act whose dialog is main's (Remove worktree…) docks and opens there.
//   - Close forgets: the next click opens it in main.
//   - The pane never writes ui-state.json.
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.PANE_MOCK_URL ?? "http://localhost:1477";
const SHOTS = process.env.PANE_SCREENSHOTS;
const A = "messaging", B = "billing-refactor";
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const until = (page, fn, arg, ms = 6000) => page.waitForFunction(fn, arg, { timeout: ms }).then(() => true, () => false);
const row = (page, slug) => page.locator(`.row[data-slug='${slug}']`).first();
const selSlug = (page) => page.evaluate(() => document.querySelector(".row.sel")?.getAttribute("data-slug") ?? null);
const calls = (page) => page.evaluate(() => window.__mock.paneCalls());

async function boot(ctx, { beta = true, query = "" } = {}) {
  const page = await ctx.newPage();
  await page.addInitScript((s) => {
    if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(s));
  }, { places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "projects", beta_ideas: beta, chat_view: false, chat_default_v1: true, quiet_chrome: false });
  await page.goto(`${BASE}/${query}`);
  await page.waitForSelector(`.row[data-slug='${A}']`);
  return page;
}

async function menuHas(page, slug) {
  await row(page, slug).click({ button: "right" });
  const has = await until(page, () => !!document.querySelector(".ctxmenu"), null, 3000) && !!(await page.$("[data-testid=ctx-pop-out]"));
  await page.keyboard.press("Escape");
  return has;
}

async function run(browserType, tag) {
  const browser = await browserType.launch();
  try {
    // ── the gate: beta off, and a remote door ──
    {
      const ctx = await browser.newContext();
      const off = await boot(ctx, { beta: false });
      ok(!(await menuHas(off, A)), `${tag} beta off: no Pop out in a place's menu`);
      await ctx.close();
      const ctx2 = await browser.newContext();
      const remote = await boot(ctx2, { query: "?remote" });
      ok(!(await menuHas(remote, A)), `${tag} a remote-door window: no Pop out (D11)`);
      await ctx2.close();
    }

    const ctx = await browser.newContext();
    const page = await boot(ctx);
    await row(page, A).click();
    ok(await until(page, () => !!document.querySelector(".agent-term")), `${tag} before: main attaches ${A}'s agent terminal`);

    // ── Pop out ──
    await row(page, A).click({ button: "right" });
    const popup = ctx.waitForEvent("page");
    await page.click("[data-testid=ctx-pop-out]");
    const pane = await popup;
    await pane.waitForLoadState();
    const key = (await calls(page)).find((c) => c.cmd === "pane_open")?.key ?? "";
    ok(/^place:\/.+\/messaging$/.test(key), `${tag} Pop out asks pane_open for the place's key (${key})`);
    ok(await until(page, () => !!document.querySelector("[data-testid=popped-card]")), `${tag} main shows the card for its popped selection`);
    ok(await page.evaluate(() => document.querySelectorAll(".agent-term, .chat-pane").length) === 0, `${tag} …and mounts no terminal or chat for it (§4.6)`);
    ok(await until(page, (s) => !!document.querySelector(`.row[data-slug='${s}'] [data-testid=row-popped]`), A), `${tag} the nav row draws ⇱`);

    // ── the pane window ──
    ok(await until(pane, () => !!document.querySelector("[data-testid=pane-window] .place-topbar"), null, 8000), `${tag} the pane window draws the place's top bar`);
    ok(await pane.evaluate((s) => document.querySelector(".place-topbar .slug")?.textContent?.includes(s) ?? false, A), `${tag} …for ${A}`);
    ok(await pane.evaluate(() => !!document.querySelector(".rail-right") && !document.querySelector("nav.rail:not(.rail-right)") && !document.querySelector(".nav")), `${tag} …with the right rail, and no nav or left rail`);
    ok(await until(pane, () => !!document.querySelector(".agent-term")), `${tag} …and the agent's terminal in its centre`);
    ok(await pane.evaluate(() => !!document.querySelector("[data-testid=pane-main]") && !!document.querySelector("[data-testid=pane-dock]")), `${tag} …and Main window and Dock to main`);
    ok(await pane.evaluate(() => !document.querySelector("[data-testid=nav-back], [data-testid=nav-forward]")), `${tag} …and no Back or Forward: it has no history of its own (§4.5)`);
    // The rail works in the window: Files opens the dock.
    const stored = () => pane.evaluate(() => sessionStorage.getItem("wt-mock-ui-state"));
    const seeded = await stored();
    await pane.click(".rail-right [data-dock-tab=files]");
    ok(await until(pane, () => !!document.querySelector("aside.dock:not([hidden])")), `${tag} the rail opens the dock in the pane window`);
    await pane.waitForTimeout(400); // past main's 250 ms save debounce, had the pane one
    ok(await stored() === seeded, `${tag} …and the pane writes nothing to ui-state.json`);
    if (SHOTS) {
      await pane.setViewportSize({ width: 1280, height: 800 });
      await pane.screenshot({ path: `${SHOTS}/pane-${tag}.png` });
      await page.screenshot({ path: `${SHOTS}/main-card-${tag}.png` });
    }

    // ── a nav click on it focuses its window ──
    await row(page, B).click();
    await until(page, (s) => document.querySelector(".row.sel")?.getAttribute("data-slug") === s, B);
    await row(page, A).click();
    await page.waitForTimeout(300);
    ok((await calls(page)).some((c) => c.cmd === "pane_focus" && c.key === key), `${tag} a nav click on it asks pane_focus`);
    ok(await selSlug(page) === B, `${tag} …and main's selection stays where it was`);

    // ── Dock to main ──
    const closed = pane.waitForEvent("close").then(() => true, () => false);
    await pane.click("[data-testid=pane-dock]");
    ok(await closed, `${tag} Dock to main closes the pane window`);
    ok(await until(page, (s) => document.querySelector(".row.sel")?.getAttribute("data-slug") === s, A), `${tag} …and main selects it`);
    ok(await until(page, () => !document.querySelector("[data-testid=popped-card]") && !document.querySelector("[data-testid=row-popped]")), `${tag} …the card and the mark go`);
    ok(await until(page, () => !!document.querySelector(".agent-term")), `${tag} …and main attaches it again`);

    // ── an act whose dialog is main's ──
    await row(page, A).click({ button: "right" });
    const popup2 = ctx.waitForEvent("page");
    await page.click("[data-testid=ctx-pop-out]");
    const pane2 = await popup2;
    await until(pane2, () => !!document.querySelector(".place-topbar"), null, 8000);
    await pane2.click(".place-topbar .controls [title='more actions']");
    const closed2 = pane2.waitForEvent("close").then(() => true, () => false);
    await pane2.click("[data-testid=topbar-remove]");
    ok(await closed2 && await until(page, () => !!document.querySelector("[data-testid=remove-dialog]")), `${tag} Remove worktree… in the pane docks it and opens main's dialog`);
    await page.keyboard.press("Escape");

    // ── close forgets ──
    await row(page, B).click();
    await row(page, A).click({ button: "right" });
    const popup3 = ctx.waitForEvent("page");
    await page.click("[data-testid=ctx-pop-out]");
    const pane3 = await popup3;
    await until(pane3, () => !!document.querySelector(".place-topbar"), null, 8000);
    ok(await until(page, () => !!document.querySelector("[data-testid=row-popped]")), `${tag} popped out again`);
    await pane3.close({ runBeforeUnload: true });
    ok(await until(page, () => !document.querySelector("[data-testid=row-popped]")), `${tag} closing the window forgets that it was out`);
    const before = (await calls(page)).filter((c) => c.cmd === "pane_focus").length;
    await row(page, A).click();
    ok(await until(page, (s) => document.querySelector(".row.sel")?.getAttribute("data-slug") === s, A), `${tag} …so the next click opens it in main`);
    ok((await calls(page)).filter((c) => c.cmd === "pane_focus").length === before, `${tag} …without asking for its window`);

    // ── "Bring it back" from main's card ──
    await row(page, A).click({ button: "right" });
    const popup4 = ctx.waitForEvent("page");
    await page.click("[data-testid=ctx-pop-out]");
    const pane4 = await popup4;
    await until(pane4, () => !!document.querySelector(".place-topbar"), null, 8000);
    ok(await until(page, () => !!document.querySelector("[data-testid=popped-card]")), `${tag} main's card again`);
    const closed4 = pane4.waitForEvent("close").then(() => true, () => false);
    await page.click("[data-testid=popped-back]");
    ok(await closed4 && await until(page, () => !document.querySelector("[data-testid=popped-card]") && !!document.querySelector(".agent-term")), `${tag} Bring it back closes the window and main attaches it`);

    // ── review of c86fca45 ──
    const popOut = async (slug) => {
      await row(page, slug).click({ button: "right" });
      const next = ctx.waitForEvent("page");
      await page.click("[data-testid=ctx-pop-out]");
      const p = await next;
      await until(p, () => !!document.querySelector("[data-testid=pane-window]"), null, 8000);
      return p;
    };
    const focusCalls = async () => (await calls(page)).filter((c) => c.cmd === "pane_focus").length;

    // 1. A history walk lands on the row and shows the card; it never throws
    //    focus into the pane window. Only a click or Enter does that.
    await row(page, A).click();
    await page.waitForTimeout(800); // past navHistory's COALESCE_MS (600): two entries
    await row(page, B).click();
    await until(page, (s) => document.querySelector(".row.sel")?.getAttribute("data-slug") === s, B);
    await page.waitForTimeout(800);
    const walked = await popOut(A);
    const f0 = await focusCalls();
    await page.click("[data-testid=nav-back]");
    ok(await until(page, (s) => document.querySelector(".row.sel")?.getAttribute("data-slug") === s, A), `${tag} Back walks onto the popped place's row`);
    ok(await until(page, () => !!document.querySelector("[data-testid=popped-card]")) && await focusCalls() === f0, `${tag} …shows main's card, and does not focus its window`);

    // 5. Main while its selection is out: no top bar, no dock tabs, and ⌘T /
    //    ⌘J open no dock or shell of it.
    ok(await page.evaluate(() => !document.querySelector(".place-topbar") && document.querySelectorAll(".rail-right [data-dock-tab]").length === 0), `${tag} main draws no top bar and no dock tabs for a popped selection`);
    await page.locator("[data-testid=popped-card]").click({ position: { x: 4, y: 4 } });
    const mainStored = () => page.evaluate(() => sessionStorage.getItem("wt-mock-ui-state"));
    const beforeKeys = await mainStored();
    await page.keyboard.press("Meta+t");
    await page.keyboard.press("Meta+j");
    await page.waitForTimeout(500); // past the 250 ms save debounce
    ok(await page.evaluate(() => !document.querySelector("aside.dock:not([hidden])") && !document.querySelector(".agent-term, .xterm")), `${tag} …and ⌘T / ⌘J open no dock or shell of it`);
    ok(await mainStored() === beforeKeys, `${tag} …nor change the popped place's dock behind the window's back`);

    // 4. A pane window may not pop out, focus or read the map; it may close
    //    only itself.
    const refused = await walked.evaluate(async (k) => {
      const t = window.__TAURI_INTERNALS__;
      const no = (p) => p.then(() => false, () => true);
      return [await no(t.invoke("pane_open", { key: k })), await no(t.invoke("pane_focus", { key: k })), await no(t.invoke("pane_windows", {})), await no(t.invoke("pane_close", { key: "place:/elsewhere/x" }))];
    }, key);
    ok(refused.every(Boolean), `${tag} a pane window may not open, focus, read the map or close another (${refused})`);

    // 3. Its place goes away: the window says so, attaches nothing, and Close
    //    closes it; main's map drops it.
    const repo = key.slice("place:".length, key.lastIndexOf("/"));
    await walked.evaluate(([r, s]) => window.__mock.diskRemovePlace(s, r), [repo, A]);
    ok(await until(walked, () => !!document.querySelector("[data-testid=pane-gone]") && !document.querySelector(".agent-term")), `${tag} a removed place: the window says it is gone and attaches nothing`);
    const goneClosed = walked.waitForEvent("close").then(() => true, () => false);
    await walked.click("[data-testid=pane-gone-close]");
    ok(await goneClosed && await until(page, () => !document.querySelector("[data-testid=row-popped]") && !document.querySelector("[data-testid=popped-card]")), `${tag} …Close closes it, and main forgets it was out`);
    const proj = await popOut(A);
    await proj.evaluate(async (r) => { await window.__TAURI_INTERNALS__.invoke("remove_project", { root: r }); window.__mock.diskRemovePlace("-", r); }, repo);
    ok(await until(proj, () => /project was removed/.test(document.querySelector("[data-testid=pane-gone]")?.textContent ?? "")), `${tag} an unregistered project: the window says so too`);
    await proj.close();

    await ctx.close();
  } finally {
    await browser.close();
  }
}

await run(chromium, "chromium");
await run(webkit, "webkit");
if (failed) { console.log(`pane-browser: ${failed} failure(s)`); process.exit(1); }
console.log("pane-browser: ok");
