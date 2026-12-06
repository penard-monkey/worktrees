// Standalone ideas: one editor across workspace/idea/Home, unlinked navigation,
// save refusal and Back/Forward. Run against dev:mock on a non-Tauri port.
import assert from "node:assert/strict";
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.IDEAS_MOCK_URL ?? "http://localhost:1477";
const shots = process.env.IDEAS_SCREENSHOTS;
const first = "01JC8Z4K3M9QX2T7VB00000901";
const second = "01JC8Z4K3M9QX2T7VB00000902";
const call = (p, c, a = {}) => p.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [c, a]);
const openAlone = async (p) => {
  await p.getByTestId("ws-idea-menu").first().click();
  await p.getByTestId("ws-idea-open-alone").click();
  await p.getByTestId("idea-view").waitFor();
};
const doc = (p, id) => p.waitForFunction((id) => document.querySelector('[data-testid=main-doc]:not([hidden])')?.dataset.doc === id, id);
async function historySetup(page) {
  await page.addInitScript(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ settings_rev: 5, nav_pinned: true, nav_view: "workspaces", beta_ideas: true, beta_workspace_chats: true, restore_last: false })));
  await page.goto(`${base}/?ideas=seed&workspaces=1&folding=0&memtick=150`);
  await page.getByTestId("ws-name").first().waitFor();
  await page.getByTestId("ws-name").filter({ hasText: "Everything" }).first().click();
  await page.getByTestId("ws-ov-link-idea").click();
  await page.locator(`[data-testid=ws-ov-idea-pick-row][data-doc='${first}']`).click();
}
async function closedIdeaHistoryStaysClosed(page) {
  await historySetup(page);
  await page.locator("[data-workspace-panel=ideas]").click();
  await doc(page, first);
  await openAlone(page);
  await page.getByTestId("idea-history").click();
  await page.getByTestId("ideas-versions").getByRole("button", { name: "Close", exact: true }).click();
  await page.waitForTimeout(700);
  await page.getByTestId("idea-topbar").getByRole("button", { name: "Everything", exact: true }).click();
  await page.locator("[data-workspace-panel=ideas]").click();
  await doc(page, first);
  await page.waitForTimeout(700);
  await page.locator('[data-testid=nav-back]:visible').first().click();
  await page.getByTestId("idea-view").waitFor();
  await doc(page, first);
  await page.waitForTimeout(100);
  assert.equal(await page.getByTestId("ideas-versions").count(), 0, "closed idea History must stay closed after workspace/Back");
  // A new explicit request must still open it after the old one was consumed.
  await page.getByTestId("idea-history").click();
  await page.getByTestId("ideas-versions").waitFor();
  await page.getByTestId("ideas-versions").getByRole("button", { name: "Close", exact: true }).click();
  await page.waitForTimeout(700);
  await page.locator('[data-testid=ws-group] li.row[data-slug]').first().click();
  await page.waitForTimeout(700);
  await page.locator('[data-testid=nav-back]:visible').first().click();
  await page.getByTestId("idea-view").waitFor();
  await page.waitForTimeout(100);
  assert.equal(await page.getByTestId("ideas-versions").count(), 0, "closed idea History must stay closed after place/Back");
}
async function memoryRequestStaysInMemory(page) {
  await historySetup(page);
  const plan = (await call(page, "plan_make", { ideas: [first], draft: "# Plan: History isolation\n\n## Goal\nKeep history requests local.\n" })).id;
  await page.getByTestId("ws-ov-link-plan").click();
  await page.locator(`[data-testid=ws-ov-plan-pick-row][data-doc='${plan}']`).click();
  // Diff sets memAt.n, rather than the document's local History toggle.
  await page.getByTestId("memory-last-diff").click();
  await page.getByTestId("memory-history").waitFor();
  await page.locator("[data-workspace-panel=plan]").click();
  await doc(page, plan);
  // Close any already-open panel without clearing the memory request: this is
  // the Plan's own version panel, not MemoryHistory's close action.
  if (await page.getByTestId("ideas-versions").count()) await page.getByTestId("ideas-versions").getByRole("button", { name: "Close", exact: true }).click();
  await page.locator("[data-workspace-panel=ideas]").click();
  await doc(page, first);
  await openAlone(page);
  await page.getByTestId("idea-topbar").getByRole("button", { name: "Everything", exact: true }).click();
  await page.locator("[data-workspace-panel=plan]").click();
  await doc(page, plan);
  await page.waitForTimeout(100);
  assert.equal(await page.getByTestId("ideas-versions").count(), 0, "memory request must not open Plan History on return");
}
let failures = 0;
for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.setDefaultTimeout(7000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  try {
    await page.addInitScript(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ settings_rev: 5, nav_pinned: true, nav_view: "workspaces", beta_ideas: true, restore_last: false })));
    await page.goto(`${base}/?ideas=seed&workspaces=1&folding=0`);
    await page.getByTestId("ws-name").first().waitFor();
    await page.getByTestId("ws-name").filter({ hasText: "Everything" }).first().click();
    await page.getByTestId("ws-ov-link-idea").click();
    await page.locator(`[data-testid=ws-ov-idea-pick-row][data-doc='${first}']`).click();
    await page.locator("[data-workspace-panel=ideas]").click();
    await doc(page, first);
    assert.equal(await page.getByTestId("idea-view").count(), 0, "linked pick stays in workspace");
    await page.evaluate(() => { window.__ideaSection = document.querySelector('[data-testid=main-doc]'); window.__ideaParent = window.__ideaSection.parentElement; });
    await page.getByTestId("ws-idea-menu").first().click();
    await page.keyboard.press("Escape");
    assert.equal(await page.getByTestId("ws-idea-open-alone").count(), 0, "idea row menu closes on Escape");
    await openAlone(page);
    await doc(page, first);
    assert.ok(await page.evaluate(() => window.__ideaSection === document.querySelector('[data-testid=main-doc]') && window.__ideaParent === window.__ideaSection.parentElement), "document and parent survive the move");
    assert.match(await page.getByTestId("idea-topbar").innerText(), /Everything/);
    assert.equal(await page.locator("[data-workspace-panel]").count(), 0, "no workspace/place rail");
    assert.deepEqual(await page.getByTestId("idea-rail").locator("nav button").allTextContents(), ["Conversations", "Related", "History"]);
    const geometry = await page.getByTestId("idea-topbar").evaluate((e) => {
      const r = e.getBoundingClientRect(); const title = e.querySelector('[data-testid=idea-title]'); const t = title.getBoundingClientRect();
      return { width: r.width, height: r.height, titleWidth: t.width, reachable: title.contains(document.elementFromPoint(t.x + t.width / 2, t.y + t.height / 2)) };
    });
    assert.ok(geometry.width > 800 && geometry.titleWidth > 100 && geometry.height > 20 && geometry.reachable, JSON.stringify(geometry));
    console.log(`ok [${name}] standalone top bar geometry ${JSON.stringify(geometry)}`);
    for (const width of [900, 650]) {
      await page.setViewportSize({ width, height: 700 });
      // App fits its pinned nav on the resize animation frame; measure once
      // that fit and the document's responsive toolbar have landed.
      await page.waitForFunction(() => {
        const el = document.querySelector('[data-testid=idea-view]');
        const d = el?.querySelector('.idea-document');
        return el && d && el.getBoundingClientRect().right <= innerWidth && el.scrollWidth <= el.clientWidth + 1 && d.scrollWidth <= d.clientWidth + 1;
      });
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    if (shots) await page.screenshot({ path: `${shots}/idea-view-${name}.png` });
    await page.getByTestId("idea-history").click();
    await page.getByTestId("ideas-versions").waitFor();
    await page.getByTestId("ideas-versions").getByRole("button", { name: "Close", exact: true }).click();
    await page.waitForTimeout(700);
    await page.getByTestId("idea-rail").getByRole("button", { name: "Related", exact: true }).click();
    await page.getByTestId("idea-rail").getByRole("button", { name: "GPU" }).click();
    await doc(page, second);
    assert.match(await page.getByTestId("idea-topbar").innerText(), /Not linked/);
    await page.waitForTimeout(700);
    await page.getByTestId("nav-back").filter({ visible: true }).first().click();
    await doc(page, first);
    await page.getByTestId("nav-forward").filter({ visible: true }).first().click();
    await doc(page, second);
    await page.getByTestId("idea-title").click();
    await page.getByTestId("ideas-rename-input").fill("GPU renamed in main");
    await page.getByTestId("ideas-rename-input").press("Enter");
    await page.waitForFunction(() => document.querySelector('[data-testid=idea-title]')?.textContent.includes("GPU renamed in main"));
    await page.locator('[data-testid=main-doc] [data-testid=ideas-mode-edit]').click();
    await page.locator('[data-testid=main-doc] .cm-content').click();
    await page.evaluate(() => window.__mock.ideaFailWrites("the disk is full"));
    await page.keyboard.press("ControlOrMeta+End");
    await page.keyboard.type(" KEEP THIS DRAFT");
    await page.getByTestId("idea-rail").getByRole("button", { name: "Related", exact: true }).click();
    await page.getByTestId("idea-rail").getByRole("button", { name: "Jellyfin", exact: false }).click();
    await page.waitForTimeout(200);
    await doc(page, second);
    assert.match(await page.getByTestId("main-doc").innerText(), /Not saved/);
    await page.evaluate(() => window.__mock.ideaFailWrites(null));
    await page.getByTestId("idea-rail").getByRole("button", { name: "Jellyfin", exact: false }).click();
    await doc(page, first);
    assert.ok((await call(page, "idea_read", { id: second })).content.includes("KEEP THIS DRAFT"));
    await page.waitForTimeout(700);
    await page.locator('[data-testid=main-doc] [data-testid=ideas-mode-edit]').click();
    await page.locator('[data-testid=main-doc] .cm-content').click();
    await page.evaluate(() => window.__mock.ideaSlowWrites(600));
    await page.keyboard.press("ControlOrMeta+End");
    await page.keyboard.type(" SLOW HOME");
    await page.getByTestId("idea-rail").getByRole("button", { name: "Related", exact: true }).click();
    await page.getByTestId("idea-rail").getByRole("button", { name: "GPU renamed in main", exact: true }).click();
    await page.locator(".home-item").click();
    await page.waitForTimeout(900);
    await page.evaluate(() => window.__mock.ideaSlowWrites(0));
    assert.ok((await call(page, "idea_read", { id: first })).content.includes("SLOW HOME"), "slow save completed");
    assert.equal(await page.getByTestId("idea-view").count(), 0);
    await page.waitForTimeout(700);
    await page.locator('[data-testid=nav-back]:visible').first().click();
    await doc(page, first);
    assert.ok(await page.evaluate(() => window.__ideaSection === document.querySelector('[data-testid=main-doc]')), "Home retains the editor");
    assert.deepEqual(errors, []);
    console.log(`ok [${name}] linked and unlinked ideas, persistent document, Back/Forward, failed save holds draft`);
  } catch (e) { failures++; console.error(`FAIL [${name}] ${e.stack}`); }
  finally { await page.close(); }
  for (const test of [closedIdeaHistoryStaysClosed, memoryRequestStaysInMemory]) {
    const historyPage = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    historyPage.setDefaultTimeout(7000);
    try { await test(historyPage); console.log(`ok [${name}] ${test.name}`); }
    catch (e) { failures++; console.error(`FAIL [${name}] ${test.name}: ${e.stack}`); }
    finally { await historyPage.close(); }
  }
  await browser.close();
}
process.exitCode = failures ? 1 : 0;
