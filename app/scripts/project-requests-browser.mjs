// Browser gate for slice 3 of docs/proposals/ideas-and-workspaces.md: a
// workspace chat's project requests (`request_project`, core `projreq`). The
// person answers in the workspace's Overview: Review… opens the SAME dialog
// they would use themselves, filled in from the request and aimed at this
// workspace, and only its own button does the work; Decline writes no project
// and no membership; a partial request offers the membership alone and never a
// second clone; a stale workspace's request is refused. Chromium AND WebKit,
// against the mock.
//
//   VITE_MOCK=1 vite --port 1468 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/playwright/index.mjs IDEAS_MOCK_URL=http://localhost:1468 \
//     node app/scripts/project-requests-browser.mjs
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.IDEAS_MOCK_URL ?? "http://localhost:1468";
const SHOTS = process.env.IDEAS_SCREENSHOTS;
const Q = "?ideas=seed&workspaces=1&folding=0&clonedelay=200";
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const until = (page, fn, arg, ms = 5000) => page.waitForFunction(fn, arg, { timeout: ms }).then(() => true, () => false);
const call = (page, cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const wsOf = async (page, name) => (await call(page, "workspaces_list", {})).workspaces.find((w) => w.name === name);
const rows = (page) => page.locator("[data-testid=ws-request]");
const row = (page, id) => page.locator(`[data-testid=ws-request][data-req='${id}']`);

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  try {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 860 } });
  const page = await ctx.newPage();
  await page.addInitScript(() => {
    if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({
      places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", restore_last: false, beta_ideas: true, beta_workspace_chats: true,
    }));
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`${BASE}/${Q}`);
  await page.waitForSelector("[data-testid=ws-group]");
  const tag = `[${name}]`;
  const every = await wsOf(page, "Everything");
  const W = every.id;
  const projects0 = (await call(page, "list_workspace", {})).projects.length;
  const ids = await page.evaluate((W) => ({
    clone: window.__mock.projectRequest(W, { kind: "clone", url: "https://github.com/acme/toolbox.git", why: "the plan's Tooling item needs it" }),
    create: window.__mock.projectRequest(W, { kind: "create", name: "tidy-notes", why: "a home for the notes" }),
    add: window.__mock.projectRequest(W, { kind: "add", dir: "/Users/demo/workspace/side-thing", why: "the scripts live there" }),
  }), W);

  // ── each new request is announced in the window (a toast; the window is
  // visible, so no system notification) ──
  ok(await until(page, () => document.querySelectorAll("[data-testid=request-toast]").length === 3), `${tag} three new requests, three toasts`);
  ok((await page.evaluate(() => window.__mock.notifications().filter((n) => n.title === "A project is asked for").length)) === 0, `${tag} …and no system notification while the window is shown`);
  while (await page.locator("[data-testid=request-toast] .prq-toast-x").count()) await page.locator("[data-testid=request-toast] .prq-toast-x").first().click();

  // ── the card ──
  await page.locator("[data-testid=ws-name]", { hasText: "Everything" }).first().click();
  await page.waitForSelector("[data-testid=ws-overview]");
  ok(await until(page, () => document.querySelectorAll("[data-testid=ws-request]").length === 3), `${tag} the Overview lists the three requests`);
  ok(await row(page, ids.clone).locator(".prq-head").textContent() === "Clone toolbox https://github.com/acme/toolbox.git", `${tag} …each in words: what, and from where`);
  ok((await row(page, ids.clone).locator(".prq-why").textContent()).includes("the plan's Tooling item needs it"), `${tag} …with the chat's reason`);
  ok(await page.evaluate(() => { const c = document.querySelector("[data-testid=ws-ov-card-requests]"); return !!c && c.parentElement?.firstElementChild === c; }), `${tag} …first in the side column`);
  ok((await call(page, "list_workspace", {})).projects.length === projects0, `${tag} nothing is done by asking`);
  if (SHOTS) await page.locator("[data-testid=ws-ov-card-requests]").screenshot({ path: `${SHOTS}/project-requests-card-${name}.png` });

  // ── Decline: no project, no membership ──
  const wsBefore = JSON.stringify((await wsOf(page, "Everything")).projects);
  await row(page, ids.create).locator("[data-testid=ws-request-decline]").click();
  ok(await until(page, (id) => !document.querySelector(`[data-testid=ws-request][data-req='${id}']`), ids.create), `${tag} Decline takes the request off the card`);
  ok(JSON.stringify((await wsOf(page, "Everything")).projects) === wsBefore && (await call(page, "list_workspace", {})).projects.length === projects0, `${tag} …and writes no project and no membership`);
  const again = await call(page, "project_request_answer", { id: W, req: ids.create, answer: "decline" }).then(() => "answered", (e) => String(e?.message ?? e));
  ok(/already answered/.test(again), `${tag} …and a second answer is refused (${again})`);

  // ── Review… a clone: the Clone dialog, filled in; Cancel does nothing ──
  await row(page, ids.clone).locator("[data-testid=ws-request-review]").click();
  await page.waitForSelector("[data-testid=clone-dialog]");
  const dlg = page.locator("[data-testid=clone-dialog]");
  ok(await dlg.locator("input").first().inputValue() === "https://github.com/acme/toolbox.git", `${tag} Review… opens Clone from URL with the request's url`);
  ok((await dlg.locator("[data-testid=dialog-request]").textContent()).includes("the plan's Tooling item needs it"), `${tag} …says which chat asked, and why`);
  ok((await dlg.locator("[data-testid=dialog-into]").textContent()).includes("Everything"), `${tag} …and that it goes into this workspace`);
  ok(await dlg.locator("[data-testid=dialog-plan]").count() === 0, `${tag} …and names no plan`);
  await dlg.getByRole("button", { name: "Cancel" }).click();
  ok(await until(page, () => !document.querySelector("[data-testid=clone-dialog]")), `${tag} Cancel closes it`);
  ok(await row(page, ids.clone).getAttribute("data-state") === "pending" && (await page.evaluate(() => window.__mock.projectRequestAnswers())).length === 0, `${tag} …and the request stays, unanswered`);
  await row(page, ids.clone).locator("[data-testid=ws-request-review]").click();
  await page.waitForSelector("[data-testid=clone-dialog]");
  await page.locator("[data-testid=clone-dialog] button.enter-btn").click();
  ok(await until(page, () => !document.querySelector("[data-testid=clone-dialog]"), null, 8000), `${tag} the dialog's own Clone does the work`);
  ok(await until(page, (id) => !document.querySelector(`[data-testid=ws-request][data-req='${id}']`), ids.clone), `${tag} …and the request is answered`);
  const answers = await page.evaluate(() => window.__mock.projectRequestAnswers());
  const made = answers.find((a) => a.id === ids.clone)?.made ?? "";
  ok(/\/toolbox$/.test(made) && (await wsOf(page, "Everything")).projects.some((p) => p.root === made), `${tag} …done, with the project it made, now in Everything (${made})`);

  // ── Review… an add: the Add project dialog ──
  await row(page, ids.add).locator("[data-testid=ws-request-review]").click();
  await page.waitForSelector("[data-testid=add-project-dialog]");
  ok((await page.locator("[data-testid=add-path]").textContent()).includes("/Users/demo/workspace/side-thing"), `${tag} an add opens Add project on the request's folder`);
  ok((await page.locator("[data-testid=add-project-dialog] [data-testid=dialog-request]").textContent()).includes("the scripts live there"), `${tag} …saying who asked`);
  await page.locator("[data-testid=add-go]").click();
  ok(await until(page, (id) => !document.querySelector(`[data-testid=ws-request][data-req='${id}']`), ids.add), `${tag} …and Add answers it`);
  ok((await wsOf(page, "Everything")).projects.some((p) => p.root === "/Users/demo/workspace/side-thing"), `${tag} …the folder is in Everything`);

  // ── partial: made, not yet in the workspace; membership only ──
  const tools = await wsOf(page, "Tools");
  const partialId = await page.evaluate((W) => window.__mock.projectRequest(W, { kind: "clone", url: "https://github.com/acme/thing.git", why: "for the thing" }), tools.id);
  const notIn = (await call(page, "list_workspace", {})).projects.map((p) => p.root).find((r) => !tools.projects.some((p) => p.root === r));
  const p = await call(page, "project_request_answer", { id: tools.id, req: partialId, answer: "done", made: notIn });
  ok(p.state === "partial", `${tag} a clone made but not added is partial (${p.state})`);
  const twice = await call(page, "project_request_answer", { id: tools.id, req: partialId, answer: "done", made: "/Users/demo/workspace/other" }).then(() => "answered", (e) => String(e?.message ?? e));
  ok(/registered|only its membership/.test(twice), `${tag} …a second project is refused (${twice})`);
  await page.locator("[data-testid=ws-name]", { hasText: "Tools" }).first().click();
  ok(await until(page, (id) => !!document.querySelector(`[data-testid=ws-request][data-req='${id}'] [data-testid=ws-request-add]`), partialId), `${tag} …the card offers "Add to Tools"`);
  ok(await row(page, partialId).locator("[data-testid=ws-request-review]").count() === 0, `${tag} …and no Review…: it never clones twice`);
  const clones = await page.evaluate(() => window.__mock.projectRequestAnswers().length);
  await row(page, partialId).locator("[data-testid=ws-request-add]").click();
  ok(await until(page, (id) => !document.querySelector(`[data-testid=ws-request][data-req='${id}']`), partialId), `${tag} Add to Tools finishes it`);
  ok((await wsOf(page, "Tools")).projects.some((x) => x.root === notIn) && await page.locator("[data-testid=clone-dialog]").count() === 0, `${tag} …with the membership alone, no dialog`);
  ok((await page.evaluate(() => window.__mock.projectRequestAnswers())).length === clones + 1, `${tag} …one answer more`);

  // ── one click (workspace-chat-powers.md §11.1): announced, shown in the
  // chat that asked, and Approve makes, registers and links the project ──
  await page.locator("[data-testid=ws-name]", { hasText: "Everything" }).first().click();
  await page.waitForSelector("[data-testid=ws-overview]");
  const sent0 = (await page.evaluate(() => window.__mock.notifications())).length;
  await page.evaluate(() => Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" }));
  const oneId = await page.evaluate((W) => window.__mock.projectRequest(W, { kind: "clone", url: "https://github.com/acme/potluck.git", why: "the player is built there", asker: { kind: "chat", title: "Chat 1" } }), W);
  ok(await until(page, (n) => window.__mock.notifications().length === n + 1, sent0), `${tag} a new request raises the system's notification while the window is hidden`);
  ok((await page.evaluate(() => window.__mock.notifications().at(-1)?.body ?? "")).includes("Chat 1: the player is built there"), `${tag} …saying who asked, and why`);
  await page.evaluate(() => { delete document.visibilityState; });
  ok(await until(page, (id) => !!document.querySelector(`[data-testid=request-toast][data-req='${id}']`), oneId), `${tag} …and a toast waits in the window`);
  const seen = (await page.evaluate(() => window.__mock.notifications())).length;
  await page.locator(`[data-testid=request-toast][data-req='${oneId}'] [data-testid=request-toast-open]`).click();
  ok(await until(page, () => !!document.querySelector("[data-testid=ws-chat-col]")), `${tag} Open goes to the chat that asked`);
  ok(await until(page, (id) => !!document.querySelector(`[data-testid=chat-requests] [data-testid=ws-request][data-req='${id}']`), oneId), `${tag} …where the request shows, above its transcript`);
  ok(await page.locator("[data-testid=request-toast]").count() === 0, `${tag} …and the toast is gone`);
  if (SHOTS) await page.locator("[data-testid=chat-requests]").screenshot({ path: `${SHOTS}/project-requests-chat-${name}.png` });
  await page.locator(`[data-testid=chat-requests] [data-testid=ws-request][data-req='${oneId}'] [data-testid=ws-request-approve]`).click();
  ok(await until(page, (id) => !document.querySelector(`[data-testid=ws-request][data-req='${id}']`), oneId), `${tag} Approve answers it in one click`);
  ok(await page.locator("[data-testid=clone-dialog]").count() === 0, `${tag} …with no dialog`);
  const one = (await page.evaluate(() => window.__mock.projectRequestAnswers())).find((a) => a.id === oneId);
  ok(one?.answer === "approve" && /\/potluck$/.test(one.made) && (await wsOf(page, "Everything")).projects.some((x) => x.root === one.made), `${tag} …the clone is registered and in Everything (${one?.made})`);
  ok((await call(page, "list_workspace", {})).projects.some((x) => x.root === one?.made), `${tag} …and registered`);
  ok((await wsOf(page, "Everything")).projects.find((x) => x.root === one?.made)?.added_by?.title === "Chat 1", `${tag} …recording who asked`);
  await page.locator("[data-testid=ws-name]", { hasText: "Everything" }).first().click();
  ok(await until(page, (root) => document.querySelector(`[data-testid=ws-ov-here][data-root='${root}'] [data-testid=ws-ov-added-by]`)?.textContent === " · added by Chat 1", one?.made), `${tag} …which the Overview says: "added by Chat 1"`);
  ok((await page.evaluate(() => window.__mock.notifications())).length === seen, `${tag} nothing more is announced`);
  const twiceOne = await call(page, "project_request_approve", { id: W, req: oneId }).then(() => "approved", (e) => String(e?.message ?? e));
  ok(/already answered/.test(twiceOne), `${tag} …and a second Approve is refused (${twiceOne})`);

  // ── stale: the workspace is gone ──
  const staleId = await page.evaluate((W) => window.__mock.projectRequest(W, { kind: "create", name: "late", why: "late" }), tools.id);
  await call(page, "workspace_remove", { id: tools.id });
  const stale = await call(page, "project_request_answer", { id: tools.id, req: staleId, answer: "decline" }).then(() => "answered", (e) => String(e?.message ?? e));
  ok(/stale/.test(stale), `${tag} a removed workspace's request is refused as stale (${stale})`);

  ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
  } finally {
    await browser.close();
  }
}
console.log(failed ? `${failed} failed` : "all ok");
process.exitCode = failed ? 1 : 0;
