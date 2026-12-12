// Browser gate for fix/new-project-commit-identity (the owner's rule of
// 2026-12-11): every path that makes a new repository's first commit asks who
// it is by — the New project dialog, the git-init offer for a plain folder,
// "Create initial commit" for an unborn repo, and Approve on a chat's request
// for a NEW project (a plan's `new:` row reaches creation that way) — and
// offers the identities the other projects use plus the global one, with none
// preselected. Nothing is made without one. Chromium AND WebKit, against the
// mock (whose identities are made up: `Demo Person`, `global@example.com`).
//
//   VITE_MOCK=1 vite --port 1471 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/playwright/index.mjs IDENT_MOCK_URL=http://localhost:1471 \
//     node app/scripts/commit-identity-browser.mjs
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.IDENT_MOCK_URL ?? "http://localhost:1471";
const SHOTS = process.env.IDENT_SCREENSHOTS;
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const until = (page, fn, arg, ms = 5000) => page.waitForFunction(fn, arg, { timeout: ms }).then(() => true, () => false);
const call = (page, cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const refusal = (page, cmd, args) => call(page, cmd, args).then(() => "done", (e) => String(e?.message ?? e));
const own = async (page, repo) => (await call(page, "commit_identities", { repo })).local ?? {};
/** A screenshot after the dialogs' opening animation (`pop`) has ended. */
const shot = async (page, sel, path) => {
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== "running"), null, { timeout: 3000 }).catch(() => {});
  await page.locator(sel).screenshot({ path });
};
const UI = { places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, restore_last: false };

/** The fields as a person meets them: asked, none picked, nothing typed. */
async function fresh(page, scope, tag, what) {
  const f = page.locator(`${scope} [data-testid=commit-identity]`);
  ok(await until(page, (s) => !!document.querySelector(`${s} [data-testid=ci-choice]`), scope), `${tag} ${what} asks who its commits are by`);
  const opts = await f.locator("[data-testid=ci-choice] option").allTextContents();
  ok(opts.some((o) => o.startsWith("Demo Person <demo@example.com>")) && opts.some((o) => o.includes("global git config")),
    `${tag} …offering the projects' identities and the global one (${opts.length - 1} choices)`);
  ok(await f.locator("[data-testid=ci-choice]").inputValue() === ""
    && await f.locator("[data-testid=ci-name]").inputValue() === ""
    && await f.locator("[data-testid=ci-email]").inputValue() === "", `${tag} …with none preselected`);
  return f;
}

async function boot(engine, q, ui) {
  const browser = await engine.launch();
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 } })).newPage();
  await page.addInitScript((ui) => {
    if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(ui));
  }, ui);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`${BASE}/${q}`);
  await page.waitForSelector("[data-testid=add-menu-rail]");
  return { browser, page, errors };
}

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const tag = `[${name}]`;

  // ── New project ──
  {
    const { browser, page, errors } = await boot(engine, "?folding=0", UI);
    try {
      await page.locator("[data-testid=add-menu-rail]").click();
      await page.locator("[data-testid=add-new]").click();
      await page.waitForSelector("[data-testid=new-project-dialog]");
      const dlg = "[data-testid=new-project-dialog]";
      const f = await fresh(page, dlg, tag, "New project");
      await page.locator("[data-testid=np-name]").fill("ident-proj");
      const go = page.locator("[data-testid=np-create]");
      ok(await go.isDisabled(), `${tag} …and Create waits for one`);
      if (SHOTS) await shot(page, dlg, `${SHOTS}/new-project-${name}.png`);
      await f.locator("[data-testid=ci-choice]").selectOption({ index: 1 });
      ok(await f.locator("[data-testid=ci-name]").inputValue() === "Demo Person" && await f.locator("[data-testid=ci-email]").inputValue() === "demo@example.com",
        `${tag} picking one fills the name and the email`);
      ok(await go.isEnabled(), `${tag} …and Create is offered`);
      await f.locator("[data-testid=ci-email]").fill("");
      ok(await go.isDisabled(), `${tag} an empty email takes Create away again`);
      ok(await f.locator("[data-testid=ci-choice]").inputValue() === "", `${tag} …and the pick shows none once the fields differ`);
      await f.locator("[data-testid=ci-email]").fill("nobody");
      ok(await f.locator("[data-testid=ci-problem]").count() === 1 && await go.isDisabled(), `${tag} an address with no @ is said, and refused`);
      await f.locator("[data-testid=ci-name]").fill("T Tester");
      await f.locator("[data-testid=ci-email]").fill("t@t");
      ok(await go.isEnabled(), `${tag} a typed identity is enough`);
      const loc = await page.locator("[data-testid=np-location]").inputValue();
      await go.click();
      ok(await until(page, () => !document.querySelector("[data-testid=new-project-dialog]")), `${tag} Create makes it`);
      const made = `${loc.replace(/\/+$/, "")}/ident-proj`;
      const mine = await own(page, made);
      ok(mine.name === "T Tester" && mine.email === "t@t", `${tag} …by the identity typed, as its own (${JSON.stringify(mine)})`);
      const opts = await call(page, "commit_identities", {});
      ok(opts.choices.some((c) => c.email === "t@t" && c.projects.includes("ident-proj")), `${tag} …which the next project is offered`);
      const r = await refusal(page, "create_project", { location: loc, name: "no-ident" });
      ok(/Say who this project's commits are by/.test(r) && /Nothing was made/.test(r), `${tag} the row itself refuses a project with no identity (${r.slice(0, 60)}…)`);
      ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
    } finally { await browser.close(); }
  }

  // ── a plain folder: the git-init offer ──
  {
    const { browser, page, errors } = await boot(engine, "?folding=0&empty", UI);
    try {
      await page.locator("[data-testid=add-menu-rail]").click();
      await page.locator("[data-testid=add-existing]").click();
      ok(await until(page, () => !!document.querySelector("[data-testid=init-go]")), `${tag} a plain folder is offered git init`);
      const f = await fresh(page, ".nav-newform", tag, "git init");
      const go = page.locator("[data-testid=init-go]");
      ok(await go.isDisabled(), `${tag} …and "git init + first commit" waits for one`);
      if (SHOTS) await shot(page, ".nav-newform", `${SHOTS}/git-init-${name}.png`);
      await f.locator("[data-testid=ci-choice]").selectOption({ index: 1 });
      await go.click();
      ok(await until(page, () => !document.querySelector("[data-testid=init-go]")), `${tag} …and runs once one is picked`);
      const dir = (await call(page, "list_workspace", {})).projects.map((p) => p.root).find((r) => /\/empty-\d+$/.test(r));
      const mine = dir ? await own(page, dir) : {};
      ok(mine.email === "demo@example.com", `${tag} …by the identity picked (${dir} ${JSON.stringify(mine)})`);
      const r = await refusal(page, "init_repo", { dir: "/Users/demo/workspace/empty-99" });
      ok(/Say who this project's commits are by/.test(r), `${tag} the row refuses a folder with no identity`);
      ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
    } finally { await browser.close(); }
  }

  // ── an unborn repo: "Create initial commit", asked only without its own ──
  for (const ownIdent of [false, true]) {
    const { browser, page, errors } = await boot(engine, `?folding=0&unborn${ownIdent ? "&unbornident" : ""}`, UI);
    try {
      await page.locator("[data-testid=add-menu-rail]").click();
      await page.locator("[data-testid=add-existing]").click();
      await page.locator("[data-testid=add-go]").click();
      const root = "/Users/demo/workspace/unborn-1";
      ok(await until(page, (r) => !!document.querySelector(`[data-project-root="${r}"] .pnew`), root), `${tag} the unborn repo is added`);
      await page.locator(`[data-project-root="${root}"] .pnew`).click();
      ok(await until(page, () => !!document.querySelector("[data-testid=nw-unborn]")), `${tag} its new-worktree form offers the first commit`);
      const go = page.locator("[data-testid=nw-commit]");
      if (ownIdent) {
        ok(await until(page, () => !!document.querySelector("[data-testid=nw-own-ident]")), `${tag} a repo with its own email is not asked`);
        ok(await page.locator("[data-testid=nw-unborn] ~ [data-testid=commit-identity], [data-testid=commit-identity]").count() === 0 && await go.isEnabled(),
          `${tag} …no fields, and the commit is offered`);
        await go.click();
        ok(await until(page, () => !document.querySelector("[data-testid=nw-unborn]")), `${tag} …and made, by its own identity`);
      } else {
        const f = await fresh(page, ".sync-modal", tag, "Create initial commit");
        ok(await go.isDisabled(), `${tag} …and the commit waits for one`);
        if (SHOTS) await shot(page, ".sync-modal", `${SHOTS}/initial-commit-${name}.png`);
        await f.locator("[data-testid=ci-name]").fill("T Tester");
        await f.locator("[data-testid=ci-email]").fill("t@t");
        await go.click();
        ok(await until(page, () => !document.querySelector("[data-testid=nw-unborn]")), `${tag} …and is made once one is typed`);
        const mine = await own(page, root);
        ok(mine.email === "t@t", `${tag} …by it, as the repo's own (${JSON.stringify(mine)})`);
      }
      ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
    } finally { await browser.close(); }
  }

  // ── a chat's request for a NEW project: Approve asks first ──
  {
    const { browser, page, errors } = await boot(engine, "?ideas=seed&workspaces=1&folding=0",
      { ...UI, nav_view: "workspaces", beta_ideas: true, beta_workspace_chats: true });
    try {
      const W = (await call(page, "workspaces_list", {})).workspaces.find((w) => w.name === "Everything").id;
      const id = await page.evaluate((W) => window.__mock.projectRequest(W, { kind: "create", name: "visual-thing", why: "the plan's new: row" }), W);
      ok(await until(page, () => document.querySelectorAll("[data-testid=request-toast]").length === 1), `${tag} the request is announced`);
      while (await page.locator("[data-testid=request-toast] .prq-toast-x").count()) await page.locator("[data-testid=request-toast] .prq-toast-x").first().click();
      await page.locator("[data-testid=ws-name]", { hasText: "Everything" }).first().click();
      const row = page.locator(`[data-testid=ws-request][data-req='${id}']`);
      ok(await until(page, (id) => !!document.querySelector(`[data-testid=ws-request][data-req='${id}']`), id), `${tag} …and listed in the Overview`);
      ok((await row.locator(".prq-note").textContent()).includes("asks who its commits are by"), `${tag} …saying Approve will ask`);
      await row.locator("[data-testid=ws-request-approve]").click();
      ok(await until(page, () => !!document.querySelector("[data-testid=identity-dialog]")), `${tag} Approve asks who its commits are by`);
      const f = await fresh(page, "[data-testid=identity-dialog]", tag, "Approve");
      const go = page.locator("[data-testid=identity-go]");
      ok(await go.isDisabled(), `${tag} …and does nothing without one`);
      ok((await page.evaluate(() => window.__mock.projectRequestAnswers())).length === 0, `${tag} …nothing is answered by asking`);
      if (SHOTS) await shot(page, "[data-testid=identity-dialog]", `${SHOTS}/approve-${name}.png`);
      await page.locator("[data-testid=identity-dialog]").getByRole("button", { name: "Cancel" }).click();
      ok(await until(page, () => !document.querySelector("[data-testid=identity-dialog]")), `${tag} Cancel closes it`);
      ok(await row.getAttribute("data-state") === "pending", `${tag} …and the request waits`);
      const direct = await refusal(page, "project_request_approve", { id: W, req: id });
      ok(/Say who this project's commits are by/.test(direct), `${tag} the row refuses an Approve with no identity`);
      ok(await row.getAttribute("data-state") === "pending", `${tag} …and leaves it pending`);
      await row.locator("[data-testid=ws-request-approve]").click();
      await page.waitForSelector("[data-testid=identity-dialog]");
      await f.locator("[data-testid=ci-choice]").selectOption({ label: (await f.locator("[data-testid=ci-choice] option").allTextContents()).find((o) => o.includes("global git config")) });
      await go.click();
      ok(await until(page, (id) => !document.querySelector(`[data-testid=ws-request][data-req='${id}']`), id), `${tag} picking one approves it`);
      ok(await page.locator("[data-testid=identity-dialog]").count() === 0, `${tag} …and closes the dialog`);
      const made = (await page.evaluate(() => window.__mock.projectRequestAnswers())).find((a) => a.id === id)?.made ?? "";
      const mine = made ? await own(page, made) : {};
      ok(/\/visual-thing$/.test(made) && mine.email === "global@example.com", `${tag} …made by the identity picked, written as its own (${made} ${JSON.stringify(mine)})`);
      ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
    } finally { await browser.close(); }
  }
}
console.log(failed ? `${failed} failed` : "all ok");
process.exitCode = failed ? 1 : 0;
