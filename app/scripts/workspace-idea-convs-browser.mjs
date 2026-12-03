// Browser gate for slice 1 of docs/proposals/ideas-and-workspaces.md: a linked
// idea's conversations show in EVERY workspace that links it (the owner's
// "reference" decision, 2026-12-01), told from the workspace's own chats by a
// light-bulb glyph, with live state, counted where chats are counted, and a
// click opens that exact conversation in the Ideas window. Chromium AND WebKit,
// against the mock.
//
//   VITE_MOCK=1 vite --port 1468 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/node_modules/playwright/index.mjs \
//     IDEAS_MOCK_URL=http://localhost:1468 node app/scripts/workspace-idea-convs-browser.mjs
//
// `?ideaconvs=1` seeds the idea JELLY with an open conversation
// (C001) and an ended one (C002), linked from both seeded workspaces; every
// page of the check (main, and the Ideas window it opens) starts from it.
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.IDEAS_MOCK_URL ?? "http://localhost:1468";
const SHOTS = process.env.IDEAS_SCREENSHOTS;
const JELLY = "01JC8Z4K3M9QX2T7VB00000901";
const C1 = "01JC8Z4K3M9QX2T7VB0000C001", C2 = "01JC8Z4K3M9QX2T7VB0000C002";
const Q = "?ideas=seed&workspaces=1&folding=0&ideaconvs=1&ideareply=50";
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const until = (page, fn, arg, ms = 5000) => page.waitForFunction(fn, arg, { timeout: ms }).then(() => true, () => false);
const call = (page, cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const group = (page, name) => page.locator("[data-testid=ws-group]", { has: page.locator("[data-testid=ws-name]", { hasText: name }) }).first();

async function boot(ctx) {
  const page = await ctx.newPage();
  await page.addInitScript(() => {
    if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({
      places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", restore_last: false, beta_ideas: true, beta_workspace_chats: true,
    }));
  });
  await page.goto(`${BASE}/${Q}`);
  await page.waitForSelector("[data-testid=ws-group]");
  return page;
}

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch();
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 860 } });
  const page = await boot(ctx);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const tag = `[${name}]`;
  const ideaTitle = (await call(page, "ideas_list", {})).ideas.find((i) => i.id === JELLY).title;

  // ── the nav: in both workspaces, after their own chats ──
  for (const ws of ["Everything", "Tools"]) {
    const g = group(page, ws);
    const row = g.locator(`[data-testid=ws-idea-conv-row][data-conv='${C1}']`);
    ok(await until(page, ([w, c]) => [...document.querySelectorAll("[data-testid=ws-group]")].some((g) => g.querySelector("[data-testid=ws-name]")?.textContent?.includes(w) && g.querySelector(`[data-testid=ws-idea-conv-row][data-conv='${c}']`)), [ws, C1]),
      `${tag} ${ws}'s Chats card lists the idea's open conversation`);
    ok(await g.locator(`[data-testid=ws-idea-conv-row][data-conv='${C2}']`).count() === 1, `${tag} …and its ended one`);
    ok(await row.getAttribute("data-state") === "running", `${tag} …with its live state`);
    ok(await row.locator("[data-testid=idea-conv-glyph]").count() === 1 && await row.locator(".wsc-dot").count() === 0, `${tag} …drawn with the bulb, not a chat's dot`);
    ok(/opens in the Ideas window/.test(await row.getAttribute("title") ?? "") && (await row.getAttribute("title") ?? "").includes(`“${ideaTitle}”`), `${tag} …its title names the idea and says where a click goes`);
    const order = await g.evaluate((el) => [...el.querySelectorAll("[data-testid=ws-chat-row], [data-testid=ws-idea-conv-row]")].map((r) => r.dataset.testid));
    const firstIdea = order.indexOf("ws-idea-conv-row");
    ok(firstIdea >= 0 && order.slice(firstIdea).every((t) => t === "ws-idea-conv-row"), `${tag} …after the workspace's own chats (${order.join(",")})`);
    const live = await g.evaluate((el) => ({
      said: Number((el.querySelector("[data-testid=ws-chats-live]")?.textContent ?? "0").split(" ")[0]),
      own: [...el.querySelectorAll("[data-testid=ws-chat-row]")].filter((r) => r.dataset.state !== "ended").length,
      ideas: [...el.querySelectorAll("[data-testid=ws-idea-conv-row]")].filter((r) => r.dataset.state !== "ended").length,
    }));
    ok(live.said === live.own + live.ideas && live.ideas === 1, `${tag} …and "N live" counts it with the chats (${JSON.stringify(live)})`);
  }

  // ── live state follows the Ideas push ──
  await page.evaluate(([i, c]) => window.__mock.ideaConvState(i, c, "waiting"), [JELLY, C1]);
  ok(await until(page, (c) => [...document.querySelectorAll(`[data-testid=ws-idea-conv-row][data-conv='${c}']`)].every((r) => r.dataset.state === "waiting") && document.querySelectorAll(`[data-testid=ws-idea-conv-row][data-conv='${c}']`).length === 2, C1),
    `${tag} waiting on you, in both workspaces at once`);
  const glyphColour = await page.locator(`[data-testid=ws-idea-conv-row][data-conv='${C1}'] [data-testid=idea-conv-glyph]`).first().evaluate((e) => getComputedStyle(e).color);
  const warn = await page.evaluate(() => { const p = document.createElement("span"); p.style.color = "var(--warn)"; document.body.append(p); const c = getComputedStyle(p).color; p.remove(); return c; });
  ok(glyphColour === warn, `${tag} …the bulb takes --warn (${glyphColour} vs ${warn})`);
  await page.evaluate(([i, c]) => window.__mock.ideaConvState(i, c, "idle"), [JELLY, C1]);

  // ── the workspace: header, overview, Chats tab ──
  await page.locator("[data-testid=ws-name]", { hasText: "Everything" }).first().click();
  await page.waitForSelector("[data-testid=ws-overview]");
  const counts = await page.locator(".wsf-counts").first().textContent();
  const ownLive = await page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke("workspaces_list", {})).workspaces[0].id)
    .then((id) => page.evaluate((id) => window.__mock.wsChats(id).filter((c) => c.state !== "ended").length, id));
  ok(new RegExp(`${ownLive + 1} chats? live`).test(counts ?? ""), `${tag} the header's "chats live" counts it (${counts}; ${ownLive} own)`);
  ok(await page.locator(`[data-testid=ws-ov-card-chats] [data-testid=ws-idea-conv-line][data-conv='${C1}']`).count() === 1, `${tag} the overview's Chats card lists it`);
  const all = await page.locator("[data-testid=ws-ov-chats-all]").textContent();
  const ownAll = await page.evaluate(async () => { const id = (await window.__TAURI_INTERNALS__.invoke("workspaces_list", {})).workspaces[0].id; return window.__mock.wsChats(id).length; });
  ok(all === `All ${ownAll + 2}`, `${tag} …and its "All N" counts both of the idea's (${all}; ${ownAll} own)`);
  await page.locator("[data-workspace-panel=chats]").click();
  await page.waitForSelector("[data-testid=ws-idea-convs]");
  ok(await page.locator("[data-testid=ws-idea-convs] .idc-group-name").first().textContent() === ideaTitle, `${tag} the Chats tab groups them under the idea`);
  ok(await page.locator("[data-testid=ws-idea-convs-row]").count() === 2, `${tag} …both of them`);
  const ph = await page.locator("[data-testid=ws-chats-filter]").getAttribute("placeholder");
  ok(ph === `Filter ${ownAll + 2} chats`, `${tag} …and the filter counts them (${ph})`);
  if (SHOTS) {
    await page.locator("[data-testid=ws-chats-tab]").screenshot({ path: `${SHOTS}/idea-conv-chats-tab-${name}.png` });
    await group(page, "Everything").locator("[data-testid=ws-chats]").screenshot({ path: `${SHOTS}/idea-conv-nav-${name}.png` });
  }
  await page.locator("[data-testid=ws-chats-filter]").fill("first pass");
  ok(await until(page, () => document.querySelectorAll("[data-testid=ws-idea-convs-row]").length === 1), `${tag} …and filters them`);
  await page.locator("[data-testid=ws-chats-filter]").fill("");

  // ── a click opens that exact conversation in the Ideas window ──
  const popup = ctx.waitForEvent("page");
  await group(page, "Tools").locator(`[data-testid=ws-idea-conv-row][data-conv='${C2}']`).click();
  const ideas = await popup;
  ideas.on("pageerror", (e) => errors.push(`ideas: ${e.message}`));
  ok(await until(ideas, (c) => document.querySelector("[data-testid=idea-chat]")?.dataset.conv === c, C2, 8000), `${tag} Tools' row opens the ended conversation in the Ideas window`);
  ok(await until(ideas, (i) => !!document.querySelector(`[data-idea='${i}'].on, [data-idea='${i}'][aria-current], [data-idea='${i}'][aria-selected=true]`) || document.title.includes("Jellyfin") || !!document.querySelector("[data-testid=ideas-editor]"), JELLY), `${tag} …on its idea`);
  await group(page, "Everything").locator(`[data-testid=ws-idea-conv-row][data-conv='${C1}']`).click();
  const shows = async (c) => { for (const p of ctx.pages()) if (p !== page && await until(p, (c) => document.querySelector("[data-testid=idea-chat]")?.dataset.conv === c, c, 4000)) return p; return null; };
  const again = await shows(C1);
  ok(!!again, `${tag} Everything's row opens the open one in the Ideas window`);
  ok(ctx.pages().length === 2, `${tag} …one Ideas window, not a second (${ctx.pages().length} pages)`);

  // ── attachments (main's #740) work in a conversation opened from a
  //    workspace, and in a merged idea's they go to the OWNING idea ──
  const INTO = "01JC8Z4K3M9QX2T7VB00000903"; // LF: the mock writes `absorbed` into LF frontmatter only
  // A file is uploaded when the message is sent (chat.ts's uploadAll).
  const attach = async (name) => {
    const before = (await again.evaluate(() => window.__mock.ideaAttaches())).length;
    await again.locator("[data-testid=idea-chat] [data-testid=chat-file-input]").setInputFiles({ name, mimeType: "text/plain", buffer: Buffer.from(`notes for ${name}\n`) });
    await again.waitForSelector("[data-testid=idea-chat] [data-testid=chat-chip][data-state=ready]");
    await again.locator("[data-testid=idea-chat] [data-testid=chat-field]").fill(`read ${name}`);
    await again.locator("[data-testid=idea-chat] [data-testid=chat-field]").press("Enter");
    return until(again, (n) => window.__mock.ideaAttaches().length > n && !document.querySelector("[data-testid=idea-chat] [data-testid=chat-chip]"), before, 8000);
  };
  const chipOk = (n) => again.evaluate((n) => [...document.querySelectorAll("[data-testid=idea-chat] [data-testid=chat-chip]")].find((x) => x.textContent.includes(n))?.dataset.state ?? "sent", n);
  ok(await attach("one.md"), `${tag} a file attaches and sends in the conversation opened from a workspace (chip ${await chipOk("one.md")})`);
  let sent = await again.evaluate(() => window.__mock.ideaAttaches());
  ok(sent.length === 1 && sent[0].id === JELLY && sent[0].conv === C1, `${tag} …to its own idea and conversation (${JSON.stringify(sent)})`);
  await again.evaluate(([from, into]) => window.__TAURI_INTERNALS__.invoke("idea_merge", { from, into }), [JELLY, INTO]);
  await again.click(`[data-idea='${INTO}'] button.ix-row-main`);
  if (!(await again.locator("[data-testid=idea-chat]").count())) await again.click("[data-testid=ideas-chat-toggle]");
  ok(await until(again, () => !!document.querySelector("[data-testid=idea-chat]")), `${tag} the absorbing idea's panel`);
  if (await again.evaluate((c) => document.querySelector("[data-testid=idea-chat]")?.dataset.conv !== c, C1)) {
    await again.click("[data-testid=idea-conv-menu]");
    await again.click(`[data-testid=idea-conv-list] [data-conv='${C1}']`);
  }
  ok(await until(again, (c) => document.querySelector("[data-testid=idea-chat]")?.dataset.conv === c, C1), `${tag} …lists and opens the merged idea's conversation`);
  ok(await attach("two.md"), `${tag} a file attaches and sends there too (chip ${await chipOk("two.md")})`);
  sent = await again.evaluate(() => window.__mock.ideaAttaches());
  ok(sent.length === 2 && sent[1].id === JELLY && sent[1].conv === C1, `${tag} …sent with the OWNING idea's id, not the open one's (${JSON.stringify(sent[1])})`);

  // ── unlink in one workspace leaves the other's ──
  const wsIds = await page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke("workspaces_list", {})).workspaces.map((w) => [w.name, w.id]));
  const tools = wsIds.find(([n]) => n === "Tools")[1];
  await call(page, "workspace_unlink_idea", { id: tools, idea: JELLY });
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  ok(await until(page, (c) => { const gs = [...document.querySelectorAll("[data-testid=ws-group]")]; const has = (n) => !!gs.find((g) => g.querySelector("[data-testid=ws-name]")?.textContent?.includes(n))?.querySelector(`[data-testid=ws-idea-conv-row][data-conv='${c}']`); return !has("Tools") && has("Everything"); }, C1),
    `${tag} unlinked from Tools: gone there, still in Everything`);
  ok((await page.evaluate((i) => window.__mock.ideaConvs(i).length, JELLY)) === 2, `${tag} …and the conversations themselves are untouched`);

  ok(errors.length === 0, `${tag} no page errors ${JSON.stringify(errors)}`);
  await browser.close();
}
console.log(failed ? `${failed} failed` : "all ok");
process.exitCode = failed ? 1 : 0;
