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
    // ⌘F in the pane: the surface last touched, as main's rule (findTarget).
    await pane.click(".agent-term");
    await pane.keyboard.press("ControlOrMeta+f");
    ok(await until(pane, () => !!document.querySelector(".main .findbar .find-q")), `${tag} ⌘F in the pane opens the find bar on the lane's terminal`);
    ok(await pane.evaluate(() => document.activeElement?.classList.contains("find-q") ?? false), `${tag} …with its field focused`);
    await pane.keyboard.press("Escape");
    ok(await until(pane, () => !document.querySelector(".findbar")), `${tag} …and Escape closes it`);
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

    // ── slice C: a workspace chat pops out ──
    {
      const wsBoot = async (c, beta) => {
        const p = await c.newPage();
        await p.addInitScript((st) => { if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(st)); },
          { places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", beta_ideas: beta, beta_workspace_chats: true, chat_view: false, chat_default_v1: true, quiet_chrome: false });
        await p.goto(`${BASE}/?workspaces=1`);
        await p.waitForSelector("[data-testid=ws-chat-row]");
        return p;
      };
      const chatRow = (p) => p.locator("[data-testid=ws-chat-row]", { hasText: "Release order" }).first();
      const offCtx = await browser.newContext();
      const off = await wsBoot(offCtx, false);
      await chatRow(off).click({ button: "right" });
      await until(off, () => !!document.querySelector(".ctxmenu"), null, 3000);
      ok(!(await off.$("[data-testid=ws-chat-row-pop-out]")), `${tag} beta off: no Pop out in a chat's menu`);
      await offCtx.close();

      const cctx = await browser.newContext();
      const main = await wsBoot(cctx, true);
      await chatRow(main).click();
      ok(await until(main, () => /Which ships first\?/.test(document.querySelector("[data-testid=ws-mid]")?.textContent ?? "")), `${tag} before: main shows the chat in its middle`);
      await chatRow(main).click({ button: "right" });
      await main.waitForSelector("[data-testid=ws-chat-row-pop-out]");
      const [pane] = await Promise.all([cctx.waitForEvent("page"), main.click("[data-testid=ws-chat-row-pop-out]")]);
      const opened = (await calls(main)).filter((c) => c.cmd === "pane_open" || c.cmd === "pane_title");
      const chatKey = opened.find((c) => c.cmd === "pane_open")?.key ?? "";
      ok(/^wschat:[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(chatKey), `${tag} Pop out opens a window for the chat (${chatKey})`);
      ok(opened.some((c) => c.cmd === "pane_title" && c.key === "Release order · Everything"), `${tag} …titled with the chat and its workspace`);
      ok(await until(pane, () => document.querySelector("[data-testid=ws-frame-name]")?.textContent === "Everything"
        && /Which ships first\?/.test(document.querySelector("[data-testid=ws-mid]")?.textContent ?? "")), `${tag} the window draws the workspace's bar and that chat's turns`);
      ok(await pane.evaluate(() => !document.querySelector(".nav, .rail-left")), `${tag} …with no nav and no left rail`);
      ok(await until(main, () => !!document.querySelector("[data-testid=ws-mid] [data-testid=popped-card]") && !/Which ships first/.test(document.querySelector("[data-testid=ws-mid]")?.textContent ?? "")
        && !!document.querySelector("[data-testid=ws-chat-row-popped]")), `${tag} main: a card in the chat's place, and the row marked ⇱`);
      const focusBefore = (await calls(main)).filter((c) => c.cmd === "pane_focus").length;
      await main.locator("[data-testid=ws-chat-row]", { hasText: "First look" }).first().click();
      await until(main, () => /What is in this workspace\?/.test(document.querySelector("[data-testid=ws-mid]")?.textContent ?? ""));
      await chatRow(main).click();
      await main.waitForTimeout(300);
      ok((await calls(main)).filter((c) => c.cmd === "pane_focus" && c.key === chatKey).length === focusBefore + 1
        && await main.evaluate(() => /What is in this workspace/.test(document.querySelector("[data-testid=ws-mid]")?.textContent ?? "")),
        `${tag} a click on the popped chat's row focuses its window and leaves main as it was`);

      // The right rail: the workspace's Terminal.
      await pane.click("[data-testid=pane-chat-terminal]");
      ok(await until(pane, () => !!document.querySelector("[data-testid=ws-dock][data-panel=terminal]")), `${tag} the window's rail opens the workspace's Terminal`);

      // Links out go to main (§4.11): a workspace's memory, never beside the chat.
      const wsId = chatKey.slice("wschat:".length).split("/")[0];
      const linkRefused = await pane.evaluate(async (k) => window.__TAURI_INTERNALS__.invoke("pane_show_in_main", { key: k, memory: "MEMORY.md" }).then(() => false, () => true), chatKey);
      ok(linkRefused, `${tag} a note rides only a workspace key`);
      await pane.evaluate(async (w) => window.__TAURI_INTERNALS__.invoke("pane_show_in_main", { key: `ws:${w}`, memory: "MEMORY.md" }), wsId);
      ok(await until(main, () => !!document.querySelector("[data-testid=memory-files]") && !document.querySelector("[data-testid=ws-mid]")), `${tag} a memory link from the window opens the memory in main, with no chat in the middle`);

      // Dock to main: the window closes, main shows the chat.
      const docked = pane.waitForEvent("close").then(() => true, () => false);
      await pane.click("[data-testid=pane-dock]");
      ok(await docked && await until(main, () => /Which ships first\?/.test(document.querySelector("[data-testid=ws-mid]")?.textContent ?? "")
        && !document.querySelector("[data-testid=ws-chat-row-popped]")), `${tag} Dock to main: the window closes and main shows the chat`);

      // Its workspace goes away while it is out: the window says so.
      await chatRow(main).click({ button: "right" });
      await main.waitForSelector("[data-testid=ws-chat-row-pop-out]");
      const [again] = await Promise.all([cctx.waitForEvent("page"), main.click("[data-testid=ws-chat-row-pop-out]")]);
      await until(again, () => !!document.querySelector("[data-testid=pane-chat]"));
      if (SHOTS) await again.screenshot({ path: `${SHOTS}/pane-chat-${tag}.png` });
      if (SHOTS) await main.screenshot({ path: `${SHOTS}/main-chat-card-${tag}.png` });
      await again.evaluate(async (w) => { await window.__TAURI_INTERNALS__.invoke("workspace_remove", { id: w }); window.dispatchEvent(new Event("focus")); }, wsId);
      ok(await until(again, () => /workspace was removed/.test(document.querySelector("[data-testid=pane-gone]")?.textContent ?? "") && !document.querySelector("[data-testid=pane-chat]")),
        `${tag} a removed workspace: the window says it is gone`);
      await cctx.close();
    }

    // ── slice D: an idea pops out ──
    {
      const ictx = await browser.newContext();
      const m = await ictx.newPage();
      await m.addInitScript((st) => { if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(st)); },
        { places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", beta_ideas: true, restore_last: false, quiet_chrome: false });
      await m.goto(`${BASE}/?ideas=seed&workspaces=1&folding=0`);
      await m.locator(".nav .row, .nav [data-testid=ws-name]").first().waitFor();
      const drawerOpen = async () => { if (!(await m.$("[data-testid=ideas-drawer]"))) await m.getByTestId("ideas-rail").click(); await m.getByTestId("ideas-drawer").waitFor(); };
      await drawerOpen();
      const first = m.locator("[data-testid=drawer-idea]").first();
      const ideaId = await first.getAttribute("data-idea");
      const ideaRow = () => m.locator(`[data-testid=drawer-idea][data-idea='${ideaId}']`).first();
      const ideaTitle = (await first.locator(".idraw-title").innerText()).trim();
      await ideaRow().locator("[data-testid=drawer-row-open]").click();
      ok(await until(m, () => !!document.querySelector("[data-testid=idea-view] [data-testid=main-doc]")), `${tag} before: main shows the idea and its document`);
      await drawerOpen();
      await ideaRow().click({ button: "right" });
      await m.waitForSelector("[data-testid=drawer-menu-pop-out]");
      const [ip] = await Promise.all([ictx.waitForEvent("page"), m.click("[data-testid=drawer-menu-pop-out]")]);
      const ideaKey = `idea:${ideaId}`;
      const pc = await calls(m);
      ok(pc.some((c) => c.cmd === "pane_open" && c.key === ideaKey) && pc.some((c) => c.cmd === "pane_title" && c.key === `${ideaTitle} · Idea`), `${tag} the drawer's Pop out opens a window for the idea, titled "<title> · Idea"`);
      ok(await until(m, () => !document.querySelector("[data-testid=ideas-drawer]")), `${tag} …and the drawer closes, as a pick does`);
      ok(await until(ip, () => !!document.querySelector("[data-testid=idea-view] [data-testid=main-doc] .cm-content")), `${tag} the window draws the idea and its document`);
      ok(await until(m, () => !!document.querySelector("[data-testid=popped-card]") && !document.querySelector("[data-testid=main-doc]")), `${tag} main: a card, and NO editor of the idea (one owner of the file)`);
      await drawerOpen();
      ok(await until(m, () => !!document.querySelector("[data-testid=drawer-idea-popped]")), `${tag} …its drawer row marked ⇱`);
      const focus0 = (await calls(m)).filter((c) => c.cmd === "pane_focus" && c.key === ideaKey).length;
      await ideaRow().locator("[data-testid=drawer-row-open]").click();
      await m.waitForTimeout(300);
      ok((await calls(m)).filter((c) => c.cmd === "pane_focus" && c.key === ideaKey).length === focus0 + 1 && !(await m.$("[data-testid=main-doc]")),
        `${tag} opening it again focuses its window and mounts no second editor`);

      // A rename while it is out: the window's title follows.
      await ip.evaluate(async (id) => {
        const t = window.__TAURI_INTERNALS__;
        const d = await t.invoke("idea_read", { id });
        await t.invoke("idea_rename", { id, title: "Renamed while out", expectedMtime: d.mtime_ms });
      }, ideaId);
      ok(await until(ip, () => window.__mock.paneCalls().some((c) => c.cmd === "pane_retitle" && c.key === "Renamed while out · Idea"), null, 8000), `${tag} a rename while it is out retitles its window`);

      ok(await until(ip, () => !!document.querySelector("[data-testid=plans-strip]")), `${tag} the idea pane keeps the shared workspace strip`);
      await ip.getByTestId("doc-menu-open").click();
      await ip.getByTestId("ideas-relate").click();
      ok(await until(ip, () => !!document.querySelector("[data-testid=ideas-pick]")), `${tag} the pane's document menu opens the shared relation picker`);
      await ip.keyboard.press("Escape");

      // A conversation opens beside the document in the window (#755), not in the Ideas window.
      await ip.getByTestId("idea-conversation-new").click();
      ok(await until(ip, () => !!document.querySelector("[data-testid=chat-field]") && !!document.querySelector("[data-testid=main-doc]")), `${tag} + Conversation opens beside the document in the window`);

      // ⌘F on the document: Edit searches the editor's own text (CodeMirror
      // draws only the lines on screen), Read the rendered page.
      await ip.click("[data-testid=main-doc] [data-testid=ideas-mode-edit]").catch(() => {});
      await ip.locator("[data-testid=main-doc] .cm-content").click();
      await ip.keyboard.press("ControlOrMeta+f");
      ok(await until(ip, () => !!document.querySelector("[data-testid=main-doc] .findbar .find-q")), `${tag} ⌘F on a popped idea opens a find bar on its document`);
      await ip.keyboard.type("box");
      ok(await until(ip, () => /^1\/\d+$/.test(document.querySelector("[data-testid=main-doc] .find-n")?.textContent?.trim() ?? "")), `${tag} …Edit: it counts the matches in the text`);
      ok(await until(ip, () => (window.getSelection?.()?.toString() ?? "").toLowerCase() === "box" || !!document.querySelector(".cm-selectionBackground")), `${tag} …and selects the first one in the editor`);
      ok(await ip.evaluate(() => document.activeElement?.classList.contains("find-q") ?? false), `${tag} …leaving the keyboard in the field`);
      await ip.keyboard.press("Escape");
      ok(await until(ip, () => !document.querySelector("[data-testid=main-doc] .findbar")), `${tag} …Escape closes it`);
      await ip.click("[data-testid=main-doc] [data-testid=ideas-mode-read]");
      await ip.locator("[data-testid=ideas-read]").click();
      await ip.keyboard.press("ControlOrMeta+f");
      await ip.locator("[data-testid=main-doc] .find-q").fill("box");
      ok(await until(ip, () => /^1\/\d+$/.test(document.querySelector("[data-testid=main-doc] .find-n")?.textContent?.trim() ?? "")), `${tag} …Read: it counts the matches on the page`);
      await ip.keyboard.press("Escape");
      await ip.click("[data-testid=main-doc] [data-testid=ideas-mode-edit]");

      // pane_hold: text that can be saved nowhere keeps the window open.
      await ip.click("[data-testid=main-doc] [data-testid=ideas-mode-edit]").catch(() => {});
      await ip.locator("[data-testid=main-doc] .cm-content").click();
      await ip.evaluate(() => {
        // As workspace-rescue-browser.mjs: the disk refuses the idea's writes.
        const t = window.__TAURI_INTERNALS__, real = t.invoke.bind(t);
        t.invoke = async (c, a) => { if (window.__fail && c === "idea_write") throw "the disk is full"; return real(c, a); };
        window.__fail = true;
      });
      await ip.keyboard.press("ControlOrMeta+End");
      await ip.keyboard.type(" STRANDED");
      ok(await until(ip, () => !!document.querySelector("[data-testid=ideas-error]")), `${tag} a save that cannot land leaves the text stuck`);
      const holding = await until(ip, () => window.__mock.paneCalls().some((c) => c.cmd === "pane_hold" && c.key.length > 0));
      ok(holding, `${tag} …and the window holds its close`);
      if (!holding) throw new Error(`${tag}: no hold, so the rest would close the window under the test`);
      await m.waitForTimeout(200);
      const backRefused = await m.evaluate((k) => window.__TAURI_INTERNALS__.invoke("pane_close", { key: k }).then(() => false, () => true), ideaKey);
      const dockRefused = await ip.evaluate(() => window.__TAURI_INTERNALS__.invoke("pane_dock", { act: null }).then(() => false, () => true));
      await ip.click("[data-testid=pane-dock]");
      await ip.waitForTimeout(400);
      ok(backRefused && dockRefused && !ip.isClosed(), `${tag} while held: Bring it back and Dock are refused, and the window stays`);
      await ip.evaluate(() => { window.__fail = false; });
      await ip.click("[data-testid=ideas-error] button");
      ok(await until(ip, () => window.__mock.paneCalls().filter((c) => c.cmd === "pane_hold").at(-1)?.key === "", null, 8000), `${tag} saved again: the hold is let go`);
      // Each mock tab keeps its own files, so the saved text is read where it
      // was written: the window's own disk.
      const onDisk = await ip.evaluate((id) => window.__TAURI_INTERNALS__.invoke("idea_read", { id }).then((d) => d.content), ideaId);
      ok(/STRANDED/.test(onDisk), `${tag} …and the text reached the disk`);
      const docked = ip.waitForEvent("close").then(() => true, () => false);
      await ip.click("[data-testid=pane-dock]");
      ok(await docked && await until(m, () => !!document.querySelector("[data-testid=idea-view] [data-testid=main-doc] .cm-content") && !document.querySelector("[data-testid=popped-card]")),
        `${tag} Dock to main: the window closes and main opens the idea in place of the card`);
      await ictx.close();
    }
  } finally {
    await browser.close();
  }
}

await run(chromium, "chromium");
await run(webkit, "webkit");
if (failed) { console.log(`pane-browser: ${failed} failure(s)`); process.exit(1); }
console.log("pane-browser: ok");
