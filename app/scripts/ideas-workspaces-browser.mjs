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
  const page = await browser.newPage();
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
  await check("shows workspaces that already have a plan and assigns to a free one", async () => {
    const [everything, tools] = await list(page);
    assert.ok(everything.plan);
    const plan = await call(page, "plan_make", { ideas: [idea], title: "A different plan" });
    await page.locator(`[data-idea="${plan.id}"] .ix-row-main`).click();
    await page.getByTestId("plan-link-ws").click();
    const picker = page.getByTestId("plan-pick-ws");
    const rows = picker.getByTestId("plan-pick-ws-row");
    assert.deepEqual(await rows.allTextContents(), ["EverythingHas a plan", "Tools"]);
    assert.equal(await rows.nth(0).isDisabled(), true);
    await rows.nth(1).click();
    await page.getByTestId("plan-open-ws").getByText(/Tools/).waitFor();
    assert.equal((await list(page)).find((w) => w.id === tools.id).plan, plan.id);
  });
  assert.deepEqual(errors, []);
  await browser.close();
}
process.exitCode = failures ? 1 : 0;
