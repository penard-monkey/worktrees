// Ideas drawer: real pointer/key paths, geometry and backend effects in both
// browser engines. Run from repo root against a forced dev:mock server.
import assert from "node:assert/strict";
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.IDEAS_MOCK_URL ?? "http://localhost:1478";
const shots = process.env.IDEAS_SCREENSHOTS;
const A = "01JC8Z4K3M9QX2T7VB00000901";
const call = (p, cmd, args = {}) => p.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const drawer = (p) => p.getByTestId("ideas-drawer");
const row = (p, id, scope = "unlinked") => drawer(p).locator(`[data-scope=${scope}] [data-testid=drawer-idea][data-idea='${id}']`);
async function boot(page, extra = {}, query = "") {
  page.setDefaultTimeout(3500);
  await page.addInitScript((st) => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(st)), {
    settings_rev: 5, nav_pinned: true, nav_view: "workspaces", beta_ideas: true, restore_last: false, ...extra,
  });
  await page.goto(`${base}/?ideas=seed&workspaces=1&folding=0${query}`);
  await page.locator(".nav .row, .nav [data-testid=ws-name]").first().waitFor();
}
async function open(page) { await page.getByTestId("ideas-rail").click(); await drawer(page).waitFor(); }
async function geometry(page, name) {
  await boot(page);
  await page.locator('li.row[data-slug="billing-refactor"]').first().click();
  await page.waitForTimeout(350);
  const before = await page.locator(".space").boundingBox();
  await open(page);
  const nav = await page.locator(".nav").boundingBox(), box = await drawer(page).boundingBox();
  assert.ok(Math.abs(box.x - nav.x) < 1 && Math.abs(box.width - nav.width) < 1 && Math.abs(box.y - nav.y) < 1 && Math.abs(box.height - nav.height) < 1, JSON.stringify({ box, nav }));
  assert.deepEqual(await page.locator(".space").boundingBox(), before, "drawer does not move main/dock");
  assert.ok(await drawer(page).getByTestId("drawer-search").evaluate((el) => { const r = el.getBoundingClientRect(); return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); }));
  if (shots) await page.screenshot({ path: `${shots}/ideas-drawer-${name}.png` });
  await page.keyboard.press("Escape");
  assert.equal(await drawer(page).count(), 0);
  await page.keyboard.press("Meta+Shift+i");
  await drawer(page).waitFor();
  await page.keyboard.press("Meta+Shift+i");
  assert.equal(await drawer(page).count(), 0, "chord toggles drawer");
  await page.keyboard.press("Meta+b");
  await page.waitForTimeout(250);
  const hiddenBefore = await page.locator(".space").boundingBox();
  await open(page);
  assert.deepEqual(await page.locator(".space").boundingBox(), hiddenBefore, "hidden-nav drawer reserves no column");
  assert.ok((await drawer(page).boundingBox()).width >= 200);
  await page.locator(".space").click({ position: { x: 600, y: 100 } });
  assert.equal(await drawer(page).count(), 0, "outside click closes");
  console.log(`ok [${name}] drawer geometry ${JSON.stringify(box)}, Escape, chord, hidden nav`);
}
async function listing(page) {
  await boot(page);
  await open(page);
  await row(page, A).waitFor();
  assert.ok(await drawer(page).getByTestId("drawer-all").isVisible(), "All ideas always present");
  await drawer(page).getByTestId("drawer-search").fill("GPU");
  assert.equal(await row(page, A).count(), 0);
  assert.ok(await drawer(page).getByTestId("drawer-idea").count() > 0);
  await drawer(page).getByTestId("drawer-search").fill("");
  await row(page, A).getByTestId("drawer-row-menu").click();
  await page.getByTestId("drawer-menu-link").click();
  await page.getByTestId("drawer-link-workspace").filter({ hasText: "Everything" }).click();
  await page.waitForFunction((id) => !document.querySelector(`[data-testid=ideas-drawer] [data-scope=unlinked] [data-idea='${id}']`), A);
  await drawer(page).getByTestId("drawer-all").click();
  await row(page, A, "all").waitFor();
  assert.match(await row(page, A, "all").innerText(), /Everything/);
  await row(page, A, "all").getByTestId("drawer-row-open").click({ modifiers: ["Alt"] });
  await inWorkspace(page, "Everything", A);
  assert.ok(await drawer(page).isVisible(), "Alt-pick keeps drawer open");
  await row(page, A, "all").getByTestId("drawer-row-open").click();
  assert.equal(await drawer(page).count(), 0);
}
async function newAdoptAndMenu(page) {
  await boot(page);
  await open(page);
  await drawer(page).getByTestId("drawer-new").click();
  await page.getByTestId("idea-view").waitFor();
  await page.locator('[data-testid=main-doc] .cm-content').waitFor();
  await page.waitForFunction(() => document.activeElement?.classList.contains("cm-content"));
  await page.keyboard.type("New drawer title");
  await page.waitForFunction(() => document.querySelector('[data-testid=idea-title]')?.textContent.includes("New drawer title"));
  await drawer(page).getByTestId("drawer-all").click();
  const handmade = drawer(page).locator('[data-scope=all] [data-testid=drawer-idea][data-problem=no-id]').first();
  await handmade.getByRole("button", { name: "Adopt", exact: true }).click();
  await page.waitForFunction(() => document.querySelector('[data-testid=idea-title]')?.textContent !== "New drawer title");
  const id = await page.getByTestId("main-doc").getAttribute("data-doc");
  await row(page, id).getByTestId("drawer-row-menu").click();
  await page.keyboard.press("Escape");
  assert.ok(await drawer(page).isVisible(), "Escape closes menu before drawer");
  await row(page, id).getByTestId("drawer-row-menu").click();
  await page.getByTestId("drawer-menu-rename").click();
  await page.getByTestId("drawer-name-input").fill("Adopted and renamed");
  await page.getByTestId("drawer-name-input").press("Enter");
  await page.waitForFunction((id) => document.querySelector(`[data-scope=unlinked] [data-idea='${id}']`)?.textContent.includes("Adopted and renamed"), id);
  await row(page, id).getByTestId("drawer-row-menu").click();
  await page.getByTestId("drawer-menu-remove").click();
  await page.getByTestId("drawer-confirm-remove").click();
  await page.waitForFunction((id) => !document.querySelector(`[data-scope=unlinked] [data-idea='${id}']`), id);
  assert.ok((await call(page, "idea_versions", { id })).length > 0, "removed text has History");
}
async function dragLink(page) {
  await boot(page);
  await open(page);
  const start = await row(page, A).getByTestId("drawer-row-open").boundingBox();
  const target = await page.getByTestId("ws-name").filter({ hasText: "Everything" }).first().boundingBox();
  await page.mouse.move(start.x + 50, start.y + start.height / 2);
  await page.mouse.down();
  await page.mouse.move(start.x + 58, start.y + start.height / 2, { steps: 3 });
  await page.waitForFunction(() => document.body.classList.contains("dragging"));
  assert.equal(await drawer(page).evaluate((el) => getComputedStyle(el).pointerEvents), "none", "armed drag exposes workspace header below");
  await page.mouse.move(target.x + target.width / 2, target.y + target.height / 2, { steps: 5 });
  await page.waitForTimeout(100);
  await page.mouse.up();
  await page.waitForFunction((id) => !document.querySelector(`[data-testid=ideas-drawer] [data-scope=unlinked] [data-idea='${id}']`), A);
  assert.ok((await call(page, "workspaces_list")).workspaces.find((w) => w.name === "Everything").ideas.includes(A));
}
async function combineSelected(page) {
  await boot(page);
  await open(page);
  const ids = [A, "01JC8Z4K3M9QX2T7VB00000902"];
  for (const id of ids) await row(page, id).getByTestId("drawer-row-open").click({ modifiers: ["Meta"] });
  await drawer(page).getByRole("button", { name: "Combine…", exact: true }).click();
  await page.getByTestId("drawer-name-input").fill("Combined from drawer");
  await drawer(page).getByRole("button", { name: "Combine", exact: true }).click();
  await page.waitForFunction(() => document.querySelector('[data-testid=idea-title]')?.textContent === "Combined from drawer", null, { timeout: 3500 });
  const list = await call(page, "ideas_list");
  assert.ok(!list.ideas.some((i) => ids.includes(i.id)));
  for (const id of ids) assert.ok((await call(page, "idea_versions", { id })).length > 0);
}
async function menuNewIdea(page) {
  await boot(page);
  await page.evaluate(() => window.__mock.menuItem("new-idea"));
  await drawer(page).waitFor();
  await page.locator('[data-testid=main-doc] .cm-content').waitFor();
  await page.waitForFunction(() => document.activeElement?.classList.contains("cm-content"));
  await page.keyboard.type("From File menu");
  await page.waitForFunction(() => document.querySelector('[data-testid=idea-title]')?.textContent === "From File menu", null, { timeout: 3500 });
}
async function mirroredAndProjects(page) {
  await boot(page, { places_side: "right", dock_side: "left", nav_width: 220, nav_view: "projects" });
  const before = await page.locator(".space").boundingBox();
  await open(page);
  const box = await drawer(page).boundingBox(), nav = await page.locator(".nav").boundingBox();
  assert.ok(Math.abs(box.x - nav.x) < 1 && box.width === nav.width && box.width === 220);
  assert.deepEqual(await page.locator(".space").boundingBox(), before);
  await row(page, A).getByTestId("drawer-row-open").click();
  await page.getByTestId("idea-view").waitFor();
  assert.ok(await drawer(page).isVisible(), "an unlinked idea keeps the list open");
}
/** The workspace view of `name`, on its Ideas tab, with `doc` open there. */
async function inWorkspace(page, name, doc) {
  await page.waitForFunction(([n, d]) => document.querySelector("[data-testid=ws-frame-name]")?.textContent === n
    && document.querySelector("[data-testid=main-doc]:not([hidden])")?.getAttribute("data-doc") === d
    && !!document.querySelector(`[data-testid=ws-idea-row][data-idea='${d}']`), [name, doc]);
  assert.equal(await page.getByTestId("idea-view").count(), 0, "not the free-standing idea view");
}
// Rule 1: linked to a workspace, it opens there; linked to several, in the
// one shown last, which the row marks.
async function linkedOpensInWorkspace(page) {
  await boot(page, {}, "&ideaconvs=1");
  await open(page);
  await drawer(page).getByTestId("drawer-all").click();
  assert.equal(await drawer(page).getByTestId("drawer-opens-in").filter({ hasText: "Everything" }).count() > 0, true, "no workspace used yet: the first in order");
  await row(page, A, "all").getByTestId("drawer-row-open").click();
  await inWorkspace(page, "Everything", A);
  assert.equal(await drawer(page).count(), 0, "going to a workspace closes the list");
  await page.getByTestId("ws-name").filter({ hasText: "Tools" }).first().click();
  await page.waitForFunction(() => document.querySelector("[data-testid=ws-frame-name]")?.textContent === "Tools");
  await open(page);
  await drawer(page).getByTestId("drawer-all").click();
  assert.match(await row(page, A, "all").getByTestId("drawer-opens-in").innerText(), /Tools/, "the row says which one it opens in");
  await row(page, A, "all").getByTestId("drawer-row-open").click();
  await inWorkspace(page, "Tools", A);
}
// Rule 2: linked to nothing, it opens on its own and the list stays open.
async function unlinkedKeepsList(page) {
  await boot(page);
  await open(page);
  const B = "01JC8Z4K3M9QX2T7VB00000902";
  await row(page, A).getByTestId("drawer-row-open").click();
  await page.waitForFunction((d) => document.querySelector("[data-testid=main-doc]")?.getAttribute("data-doc") === d, A);
  await page.getByTestId("idea-view").waitFor();
  assert.ok(await drawer(page).isVisible(), "the list stays open");
  await row(page, B).getByTestId("drawer-row-open").click();
  await page.waitForFunction((d) => document.querySelector("[data-testid=main-doc]")?.getAttribute("data-doc") === d, B);
  assert.ok(await drawer(page).isVisible(), "and stays for the next one");
  await drawer(page).getByRole("button", { name: "Close Ideas" }).click();
  assert.equal(await drawer(page).count(), 0);
}
// Rule 3: a workspace's plan opens in that workspace, as a plan (no Link).
async function planOpensInWorkspace(page) {
  const P = "01JC8Z4K3M9QX2T7VB00000904";
  await boot(page, {}, "&proposed=1");
  await open(page);
  await drawer(page).getByTestId("drawer-all").click();
  await row(page, P, "all").getByTestId("drawer-row-open").click();
  await inWorkspace(page, "Everything", P);
  await page.getByTestId("ws-idea-plan").waitFor();
  assert.equal(await page.getByTestId("ws-idea-link").count(), 0, "a plan is not offered as an idea to link");
}
async function betaOff(page) {
  await boot(page, { beta_ideas: false });
  assert.equal(await page.getByTestId("ideas-rail").count(), 0);
  await page.keyboard.press("Meta+Shift+i");
  assert.equal(await drawer(page).count(), 0);
}
let failures = 0;
for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  for (const test of [geometry, listing, newAdoptAndMenu, dragLink, combineSelected, menuNewIdea, mirroredAndProjects, linkedOpensInWorkspace, unlinkedKeepsList, planOpensInWorkspace, betaOff]) {
    if (process.env.DRAWER_CASES && !process.env.DRAWER_CASES.split(",").includes(test.name)) continue;
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    try { await test(page, name); console.log(`ok [${name}] ${test.name}`); }
    catch (e) { failures++; console.error(`FAIL [${name}] ${test.name}: ${e.stack}`); }
    finally { await page.close(); }
  }
  await browser.close();
}
process.exitCode = failures ? 1 : 0;
