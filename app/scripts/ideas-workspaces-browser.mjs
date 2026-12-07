// Run against pnpm dev:mock --port 1468 --strictPort. Set PLAYWRIGHT_MODULE
// to an external playwright/index.mjs when Playwright is installed elsewhere.
import assert from "node:assert/strict";

const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.IDEAS_MOCK_URL ?? "http://localhost:1468";
const screenshots = process.env.IDEAS_SCREENSHOTS;
const idea = "01JC8Z4K3M9QX2T7VB00000901";
const call = (page, cmd, args = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const list = async (page) => (await call(page, "workspaces_list")).workspaces;
async function openPicker(page) {
  await page.locator(`[data-idea="${idea}"] .ix-row-main`).click({ button: "right" });
  await page.getByTestId("ideas-menu-link-ws").click();
  const picker = page.getByTestId("plan-pick-ws");
  await picker.waitFor();
  return picker;
}

let failures = 0;
for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  try {
  const page = await (await browser.newContext()).newPage();
  page.setDefaultTimeout(2500);
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const check = async (label, run) => {
    try {
      await page.goto(`${base}/companion/index.html?ideas=seed&workspaces=1&proposed=1`);
      await page.locator(`[data-idea="${idea}"]`).waitFor();
      await run();
      console.log(`ok [${name}] ${label}`);
    } catch (error) {
      failures++;
      console.error(`FAIL [${name}] ${label}\n${error.message}`);
    }
  };
  await check("shows linked workspaces and links the idea to an existing empty workspace", async () => {
    const [everything, tools] = await list(page);
    for (const { id } of [everything, tools]) await call(page, "workspace_link_idea", { id, idea });
    const empty = (await call(page, "workspace_create", { name: "Empty" })).workspaces.find((w) => w.name === "Empty");
    const picker = await openPicker(page);
    const rows = picker.getByTestId("plan-pick-ws-row");
    assert.deepEqual(await rows.allTextContents(), ["EverythingLinked", "ToolsLinked", "Empty"]);
    assert.equal(await rows.nth(0).isDisabled(), true);
    assert.equal(await rows.nth(1).isDisabled(), true);
    const title = await rows.nth(0).getByText("Everything", { exact: true }).boundingBox();
    const status = await rows.nth(0).getByText("Linked", { exact: true }).boundingBox();
    assert.ok(status.x > title.x + title.width, "the status has its own space");
    if (screenshots) await picker.screenshot({ path: `${screenshots}/idea-workspace-picker-${name}.png` });
    await rows.nth(2).click();
    await page.getByTestId("ideas-notice").getByText(/Linked.*Empty/).waitFor();
    const linked = (await list(page)).find((w) => w.id === empty.id);
    assert.deepEqual(linked.projects, []);
    assert.deepEqual(linked.ideas, [idea]);
  });
  await check("creates and links in one submission, with a recoverable link failure", async () => {
    let picker = await openPicker(page);
    await picker.getByRole("button", { name: "New workspace…" }).click();
    await picker.getByRole("textbox", { name: "Workspace name" }).fill("  Jellyfin Lab  ");
    if (screenshots) await picker.screenshot({ path: `${screenshots}/idea-workspace-create-${name}.png` });
    await picker.getByRole("textbox").press("Enter");
    await page.getByTestId("ideas-notice").getByText(/Linked.*Jellyfin Lab/).waitFor();
    let rows = (await list(page)).filter((w) => w.name === "Jellyfin Lab");
    assert.equal(rows.length, 1);
    assert.deepEqual(rows[0].projects, []);
    assert.deepEqual(rows[0].ideas, [idea]);

    await page.evaluate(() => window.__mock.wsFailLink("fixture link failure"));
    picker = await openPicker(page);
    await picker.getByRole("button", { name: "New workspace…" }).click();
    await picker.getByRole("textbox").fill("Retry me");
    await picker.getByRole("button", { name: "Create and link" }).click();
    await page.getByTestId("ideas-notice").getByText(/Retry me.*fixture link failure/).waitFor();
    await page.evaluate(() => window.__mock.wsFailLink(null));
    picker = await openPicker(page);
    await picker.getByRole("button", { name: "Retry me" }).click();
    await page.getByTestId("ideas-notice").getByText(/Linked.*Retry me/).waitFor();
    rows = (await list(page)).filter((w) => w.name === "Retry me");
    assert.equal(rows.length, 1);
    assert.deepEqual(rows[0].ideas, [idea]);
  });
  await check("a plan document is an ordinary document: no workspace strip, no link, no Make a plan", async () => {
    const plan = await call(page, "plan_make", { ideas: [idea], title: "A different plan" });
    await page.locator(`[data-idea="${plan.id}"] .ix-row-main`).click();
    await page.getByTestId("ideas-plan-tag").first().waitFor();
    await page.waitForFunction((id) => document.querySelector(".ix-row.on")?.dataset.idea === id, plan.id);
    assert.equal(await page.getByTestId("plans-strip").count(), 0, "no workspace strip on a plan");
    assert.equal(await page.getByTestId("plan-panel").count() + await page.getByText("Make a plan", { exact: false }).count(), 0, "no plan panel, no Make a plan");
    await page.locator(`[data-idea="${plan.id}"] .ix-row-main`).click({ button: "right" });
    assert.equal(await page.getByTestId("ideas-menu-link-ws").count(), 0, "its row menu has no Link to workspace");
    await page.keyboard.press("Escape");
    if (screenshots) await page.screenshot({ path: `${screenshots}/companion-plan-doc-${name}.png` });
  });
  // Chromium only: Playwright's WebKit mouse never brings the chooser up in
  // this window, between two plain ideas either (measured 2026-12-06), so it
  // cannot say anything about a plan.
  if (name === "chromium") await check("a plan and an idea dragged onto each other ask Relate / Merge, as two ideas do", async () => {
    const plan = await call(page, "plan_make", { ideas: [idea], title: "Dragged plan" });
    const other = "01JC8Z4K3M9QX2T7VB00000902";
    await page.locator(`[data-idea="${plan.id}"]`).waitFor();
    const drag = async (from, onto) => {
      const a = await page.locator(`[data-idea="${from}"] .ix-row-main`).boundingBox();
      const b = await page.locator(`[data-idea="${onto}"] .ix-row-main`).boundingBox();
      await page.mouse.move(a.x + 20, a.y + a.height / 2);
      await page.mouse.down();
      await page.mouse.move(b.x + 20, b.y + b.height / 2, { steps: 12 });
      await page.mouse.up();
    };
    for (const [from, onto, what] of [[plan.id, other, "a plan onto an idea"], [other, plan.id, "an idea onto a plan"]]) {
      await drag(from, onto);
      const chooser = page.getByTestId("ideas-chooser");
      await chooser.waitFor().catch(() => { throw new Error(`${what}: no chooser`); });
      assert.equal(await chooser.getByTestId("ideas-choose-relate").count() + await chooser.getByTestId("ideas-choose-merge").count(), 2, `${what}: Relate and Merge`);
      await page.keyboard.press("Escape");
      await chooser.waitFor({ state: "detached" });
    }
  });
  await check("shows the idea's workspaces as chips: open in the main window, unlink", async () => {
    const [everything, tools] = await list(page);
    // Everything holds the idea; Tools holds nothing.
    await call(page, "workspace_link_idea", { id: everything.id, idea });
    await page.locator(`[data-idea="${idea}"] .ix-row-main`).click();
    const chips = page.getByTestId("idea-ws-chip");
    await chips.first().waitFor();
    assert.deepEqual(await chips.allTextContents(), ["Everything×"]);
    assert.equal(await page.getByTestId("idea-ws-chip").getAttribute("data-ws"), everything.id);
    // Beside "Link to workspace…", on the same strip.
    const strip = page.getByTestId("plans-strip");
    assert.equal(await strip.getByTestId("idea-ws-chip").count(), 1);
    assert.equal(await strip.getByTestId("plans-link-ws").count(), 1);
    if (screenshots) await strip.screenshot({ path: `${screenshots}/idea-workspace-chips-${name}.png` });
    await page.getByTestId("idea-ws-open").click();
    const shown = await page.evaluate(() => JSON.parse(localStorage.getItem("wt.workspace.show") ?? "null"));
    assert.equal(shown?.id, everything.id, "the chip asks the main window to show it");
    await page.getByTestId("idea-ws-unlink").click();
    await page.getByTestId("ideas-notice").getByText(/Unlinked.*Everything/).waitFor();
    await chips.first().waitFor({ state: "detached" });
    assert.deepEqual((await list(page)).find((w) => w.id === everything.id).ideas, []);
    assert.equal(tools.ideas.length, 0);
  });
  await check("each window hears the other link and unlink, without a reload", async () => {
    // The mock keeps each page's state on its own: the other page's mock is
    // put in step quietly (a bare invoke), and only the signal can redraw it.
    const main = await page.context().newPage();
    await main.addInitScript(() => {
      if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", restore_last: false, beta_ideas: true }));
    });
    await main.goto(`${base}/?ideas=seed&workspaces=1&folding=0`);
    await main.locator("[data-testid=ws-name]", { hasText: "Everything" }).first().click();
    await main.getByTestId("ws-overview").waitFor();
    const ws = (await list(main)).find((w) => w.name === "Everything").id;
    // Main → Ideas: linked in the main window's Overview.
    await page.locator(`[data-idea="${idea}"] .ix-row-main`).click();
    await page.getByTestId("plans-strip").waitFor();
    assert.equal(await page.getByTestId("idea-ws-chip").count(), 0);
    await call(page, "workspace_link_idea", { id: ws, idea });
    await main.getByTestId("ws-ov-link-idea").click();
    await main.locator(`[data-testid=ws-ov-idea-pick-row][data-doc='${idea}']`).click();
    await page.getByTestId("idea-ws-chip").first().waitFor();
    // …and unlinked there.
    await call(page, "workspace_unlink_idea", { id: ws, idea });
    await main.locator(`[data-testid=ws-ov-idea][data-idea='${idea}'] [data-testid=ws-ov-idea-unlink]`).click();
    await page.getByTestId("idea-ws-chip").first().waitFor({ state: "detached" });
    // Ideas → main: linked from the chip strip's picker, unlinked by the chip.
    await call(main, "workspace_link_idea", { id: ws, idea });
    const picker = await openPicker(page);
    await picker.getByTestId("plan-pick-ws-row").filter({ hasText: "Everything" }).click();
    await main.locator(`[data-testid=ws-ov-idea][data-idea='${idea}']`).waitFor();
    await call(main, "workspace_unlink_idea", { id: ws, idea });
    await page.getByTestId("idea-ws-unlink").click();
    await main.locator(`[data-testid=ws-ov-idea][data-idea='${idea}']`).waitFor({ state: "detached" });
    await main.close();
  });
  assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}
process.exitCode = failures ? 1 : 0;
