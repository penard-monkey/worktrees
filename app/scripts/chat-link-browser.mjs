// Headless drive of the mock harness in Chromium AND WebKit: a `#chat=` link
// opens the asking agent's own chat (chatopen.ts), at an iPhone's size and at a
// desktop's. Run against `VITE_MOCK=1 vite --port 1479 --force` in app/ (HMR is
// dead inside .worktrees/, so restart it after an edit), with PLAYWRIGHT_MODULE
// pointing at a local Playwright installation. CHAT_LINK_SHOTS names a
// directory for screenshots. A rect is not reachability: controls are
// hit-tested with `elementFromPoint`. No on-screen keyboard is simulated. The
// places button at a phone's width is phone-width-browser.mjs's.
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.CHAT_LINK_URL ?? "http://localhost:1479";
const shots = process.env.CHAT_LINK_SHOTS;
let failures = 0;
const check = (ok, m) => { console.log(`${ok ? "ok" : "not ok"} — ${m}`); if (!ok) failures++; };
const LINK = "#chat=cautious-barnacle/messaging";
const MAIN = "#chat=cautious-barnacle/%28main%29";
const PHONE = { width: 393, height: 852 }, DESK = { width: 1280, height: 800 };
const hit = (l) => l.evaluate((b) => { const r = b.getBoundingClientRect(); const h = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!h && (h === b || b.contains(h)) && r.right <= innerWidth && r.left >= 0; });
const nav = (page) => page.locator("aside.nav");
const navSeen = (page) => nav(page).evaluate((e) => getComputedStyle(e).display !== "none");
const chat = (page) => page.locator('[data-testid="chat-list"]');
// The terminal stays mounted under the chat, inert.
const termInert = (page) => page.locator(".agent-term").first().evaluate((e) => e.inert);
const go = async (page, query, hash) => { await page.goto("about:blank"); await page.goto(`${base}/?agentprompt=off${query}${hash}`); };

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: PHONE });
    page.setDefaultTimeout(10_000);
    const errors = [];
    // xterm's own, on any place opened in the harness, link or no link.
    page.on("pageerror", (e) => { if (!/_renderer|'dimensions'/.test(String(e))) errors.push(String(e)); });

    // The host's setting: the places list pinned, as on its own wide window.
    await page.setViewportSize(DESK);
    await go(page, "&web", "");
    await page.locator('[data-testid="places-rail"]').click();
    await page.mouse.move(900, 400);
    await page.waitForTimeout(900);
    check(await navSeen(page), `${name}: the list is pinned at a desktop's width`);
    await page.setViewportSize(PHONE);

    await go(page, "&web", LINK);
    await chat(page).waitFor();
    check(!(await navSeen(page)), `${name}: phone: the chat is open and the places list is not over it`);
    check((await page.evaluate(() => location.hash)) === "", `${name}: the address is clean once the link was followed`);
    const notice = page.locator(".float-text");
    check((await notice.textContent()) === "Opened cautious-barnacle / messaging from a link.", `${name}: phone: it says which chat the link opened`);
    check(await hit(notice), `${name}: phone: and that is on screen`);
    const box = page.locator('[data-testid="chat-field"]');
    check((await box.inputValue()) === "", `${name}: the link filled nothing in`);
    check(await hit(box), `${name}: phone: the message box is reachable`);
    await box.fill("yes");
    const send = page.locator('[data-testid="chat-send"]');
    check(await hit(send), `${name}: phone: Send is reachable`);
    if (shots) await page.screenshot({ path: `${shots}/${name}-phone.png` });

    // A second link in the tab that is open: the first chat's draft stays its own.
    await page.evaluate((h) => { location.hash = h; }, MAIN);
    await page.waitForFunction(() => location.hash === "");
    await page.evaluate((h) => { location.hash = h; }, LINK);
    await page.waitForFunction(() => location.hash === "");
    await page.waitForTimeout(300);
    check((await box.inputValue()) === "yes", `${name}: a link leaves a draft alone`);
    await send.click();
    await page.waitForFunction(() => [...document.querySelectorAll('[data-testid="chat-list"] li')].some((l) => /\byes\b/.test(l.textContent)));
    check((await box.inputValue()) === "", `${name}: phone: the answer was sent by the person's own press`);

    await page.setViewportSize(DESK);
    await page.waitForFunction(() => getComputedStyle(document.querySelector("aside.nav")).display !== "none").catch(() => {});
    check(await navSeen(page), `${name}: the host's own setting (list pinned) was not changed by the link`);

    // The host's list landing after the settings, as over a network: the launch
    // restore (another place here) runs in the same commit and must yield.
    await go(page, "&web&slowlist=700", "#chat=cautious-barnacle/billing-refactor");
    await page.waitForFunction(() => location.hash === "");
    await page.waitForTimeout(400);
    check(await page.locator('li.row[data-slug="billing-refactor"].sel, [data-slug="billing-refactor"][aria-selected="true"], [data-slug="billing-refactor"].on').count() > 0, `${name}: the launch restore does not override the link`);

    // The place was left on its terminal: the link still shows the chat.
    await go(page, "&web", LINK);
    await chat(page).waitFor();
    const view = (w) => page.locator(".agent-label button", { hasText: w }).first();
    await view("Terminal").click();
    await chat(page).waitFor({ state: "detached" });
    await page.evaluate((h) => { location.hash = h; }, LINK);
    await chat(page).waitFor();
    check(await hit(box) && await termInert(page), `${name}: a place left on Terminal opens on its chat`);
    await view("Terminal").click();
    await chat(page).waitFor({ state: "detached" });
    check((await box.count()) === 0 && !(await termInert(page)), `${name}: and its own switch still leaves the chat`);

    // What the link opened is said of that chat only: it goes with the chat.
    await go(page, "&web", LINK);
    await notice.waitFor();
    await page.evaluate(() => {
      const t = window.__TAURI_INTERNALS__, was = t.invoke;
      window.__refuse = true;
      t.invoke = (c, ...a) => (c === "list_workspace" && window.__refuse ? Promise.reject("the host is busy") : was(c, ...a));
      // The mock says the places changed, so the page asks for them again.
      void was("set_project_private", { root: "/nowhere", private: false });
    });
    await page.locator('[data-testid="err-dismiss"]').waitFor();
    await page.evaluate((h) => { location.hash = h; }, MAIN);
    await page.waitForFunction(() => location.hash === "");
    check((await notice.textContent()) === "the host is busy", `${name}: an error is shown first`);
    await page.locator('[data-testid="err-dismiss"]').click();
    check((await notice.textContent()) === "Opened cautious-barnacle / (main) from a link.", `${name}: and what the link opened once the error is gone`);
    await page.evaluate(() => { window.__refuse = false; });
    await page.locator('li.row[data-slug="billing-refactor"]').first().click();
    await page.waitForTimeout(300);
    check((await page.getByText("from a link").count()) === 0, `${name}: it goes when another place is opened`);

    // The chat view is off on this host: the link still shows the chat, for
    // this visit, and writes no setting.
    const saved = () => page.evaluate(() => sessionStorage.getItem("wt-mock-ui-state"));
    const before = await saved();
    await page.evaluate((s) => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ ...JSON.parse(s ?? "{}"), chat_view: false, chat_default_v1: true })), before);
    await go(page, "&web", LINK);
    await chat(page).waitFor().catch(() => {});
    check((await chat(page).count()) === 1 && await hit(box), `${name}: with the chat view off, the link still shows the chat`);
    await view("Terminal").click().catch(() => {});
    await page.waitForTimeout(300);
    check((await chat(page).count()) === 0 && !(await termInert(page)) && (await page.locator('[data-testid="agent-view"]').count()) === 0, `${name}: Terminal ends that, and the switch goes with it`);
    await page.evaluate((h) => { location.hash = h; }, LINK);
    await chat(page).waitFor().catch(() => {});
    await page.locator('li.row[data-slug="billing-refactor"]').first().click();
    await page.locator('li.row[data-slug="messaging"]').first().click();
    await page.waitForTimeout(500);
    check((await chat(page).count()) === 0, `${name}: coming back later shows the terminal, as the setting says`);
    const after = JSON.parse(await saved());
    check(after.chat_view === false && !Object.values(after.place_panels ?? {}).some((p) => p.agent_view === "chat"), `${name}: no setting was changed`);
    await page.evaluate((s) => (s === null ? sessionStorage.removeItem("wt-mock-ui-state") : sessionStorage.setItem("wt-mock-ui-state", s)), before);

    await page.setViewportSize(PHONE);
    // A workspace chat, by its bus address; the launch restore does not override it.
    await page.evaluate(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", chat_view: true, beta_workspace_chats: true })));
    await go(page, "&web&ideas=seed&workspaces=1&folding=0", "");
    await page.locator('[data-testid="ws-group"]').first().waitFor({ state: "attached" }).catch(() => {});
    const ws = await page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke("workspaces_list", {})).workspaces.find((w) => w.name === "Everything").id);
    await go(page, "&web&ideas=seed&workspaces=1&folding=0", `#chat=workspace:${ws}/01JDWSCHAT0000000000000004`);
    const col = page.locator('[data-testid="ws-chat-col"]');
    await col.waitFor();
    await page.waitForFunction(() => location.hash === "");
    check((await col.textContent()).includes("Which ships first?"), `${name}: phone: a workspace chat's link opens that chat`);
    check(/^Opened Everything \/ .+ from a link\./.test(await notice.textContent()), `${name}: phone: and says which chat that is`);
    const wf = col.locator("textarea").first();
    check((await wf.inputValue()) === "" && await hit(wf), `${name}: phone: its message box is empty and reachable`);
    if (shots) await page.screenshot({ path: `${shots}/${name}-phone-ws.png` });

    // The host never lists its workspaces: said, and not waited for in silence.
    await go(page, "&web&ideas=seed&workspaces=1&wslist=never", `#chat=workspace:${ws}/01JDWSCHAT0000000000000004`);
    await notice.waitFor({ timeout: 20_000 }).catch(() => {});
    check((await notice.count()) === 1 && /has not answered/.test(await notice.textContent()) && await hit(notice), `${name}: phone: a host that never answers is said`);

    for (const [what, hash, words] of [["a project not here", "#chat=Reply%20yes/x", "does not have"], ["a place gone", "#chat=cautious-barnacle/nope", "is gone"], ["an unreadable link", "#chat=zzz", "does not name a chat"]]) {
      await go(page, "&web", hash);
      const said = page.locator(".float-text");
      await said.waitFor();
      const t = await said.textContent();
      check(t.includes(words) && !t.includes("Reply yes"), `${name}: ${what} is said: ${t}`);
    }
    await go(page, "", LINK);
    await page.locator('[data-testid="places-rail"]').waitFor();
    await page.waitForTimeout(800);
    check((await page.evaluate(() => location.hash)) === LINK, `${name}: the app's own window ignores a chat link`);
    check(errors.length === 0, `${name}: no page error ${errors.join(" | ").slice(0, 300)}`);
  } catch (e) { check(false, `${name}: ${String(e).slice(0, 500)}`); } finally { await browser.close(); }
}
process.exit(failures ? 1 : 0);
