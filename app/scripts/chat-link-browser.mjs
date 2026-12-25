// Headless drive of the mock harness in Chromium AND WebKit: a `#chat=` link
// opens the asking agent's own chat (chatopen.ts), at an iPhone's size and at a
// desktop's. Run against `VITE_MOCK=1 vite --port 1479 --force` in app/ (HMR is
// dead inside .worktrees/, so restart it after an edit), with PLAYWRIGHT_MODULE
// pointing at a local Playwright installation. CHAT_LINK_SHOTS names a
// directory for screenshots. A rect is not reachability: controls are
// hit-tested with `elementFromPoint`. No on-screen keyboard is simulated. The
// phone LAYOUT (a finger, phone.ts) is driven too: its own last place, an open
// panel and the browser's Back, each against a link. The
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

    // The phone LAYOUT (phone.ts): a finger, not only a phone's width.
    const ctx = await browser.newContext({ viewport: PHONE, screen: PHONE, hasTouch: true, isMobile: true });
    const ph = await ctx.newPage();
    ph.setDefaultTimeout(6_000);
    ph.on("pageerror", (e) => { if (!/_renderer|'dimensions'/.test(String(e))) errors.push(String(e)); });
    const Q = "&web&slowlist=600&ideas=seed&workspaces=1&folding=0";
    const at = async () => (await ph.locator(".phone-name").count()) ? ph.innerText(".phone-name") : null;
    const tap = async (k) => { await ph.tap(`[data-testid=phone-tab-${k}]`); await ph.waitForTimeout(400); };
    const follow = async (h) => { await ph.evaluate((x) => { location.hash = x; }, h); await ph.waitForFunction(() => location.hash === ""); await ph.waitForTimeout(600); };
    const inFront = async (sel) => (await ph.locator(sel).count()) > 0 && hit(ph.locator(sel).first());
    const onChat = async (slug) => (await at()) === slug && await inFront('[data-testid="chat-field"]') && (await ph.locator(".dock:visible").count()) === 0 && !(await navSeen(ph));
    const shot = async (n) => { if (shots) await ph.screenshot({ path: `${shots}/${name}-layout-${n}.png` }); };
    const say = async (n, m) => check(n, `${name}: phone layout: ${m}${n ? "" : ` (at ${await at()}, dock ${await ph.locator(".dock:visible").count()})`}`);
    await go(ph, Q, "");
    await ph.evaluate(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ settings_rev: 5, restore_last: true, nav_pinned: true, nav_view: "projects", chat_view: true, beta_workspace_chats: true })));
    await go(ph, Q, "");
    await ph.waitForTimeout(1500);
    await tap("places");
    await ph.tap('li.row[data-slug="billing-refactor"] .row-name');
    await ph.waitForTimeout(600);
    await go(ph, Q, "");
    await ph.waitForTimeout(2000);
    await say((await at()) === "billing-refactor", "with no link, it comes back to its own last place");
    await go(ph, Q, LINK);
    await chat(ph).waitFor().catch(() => {});
    await ph.waitForTimeout(1200);
    await say(await onChat("messaging"), "a first load lands on the link's chat, not on the last place");
    await shot("first");
    await ph.reload();
    await ph.waitForTimeout(2000);
    await say(await onChat("messaging"), "and a reload stays there");
    await ph.tap("[data-testid=phone-back]");
    await ph.waitForTimeout(400);
    await say(await navSeen(ph), "the header's Back opens the places list");
    await ph.tap('li.row[data-slug="billing-refactor"] .row-name');
    await ph.waitForTimeout(600);
    for (const k of ["files", "terminal", "places", "more"]) {
      await tap(k);
      await follow(LINK);
      await say(await onChat("messaging") && (await ph.locator(".ctxmenu").count()) === 0, `with ${k} open, a link shows its chat, and nothing is left over it`);
      if (k === "files") await shot("over-files");
      await ph.goBack();
      await ph.waitForTimeout(900);
      await say((await at()) === "billing-refactor", `and the browser's Back returns to the place before it`);
      const up = await ph.locator(".dock:visible").count();
      await say(up === (k === "files" || k === "terminal" ? 1 : 0), `with the panel that was open there (${k})`);
      if (up) await tap("page");
      if ((await at()) !== "billing-refactor") await follow("#chat=cautious-barnacle/billing-refactor");
    }
    await follow(LINK);
    await ph.tap("[data-testid=agent-view-terminal]");
    await ph.waitForTimeout(500);
    const left = await chat(ph).count();
    await follow(LINK);
    await say(left === 0 && await onChat("messaging"), "a place left on Terminal opens on its chat");
    await ph.tap("[data-testid=agent-view-terminal]");
    await ph.waitForTimeout(500);
    await say((await chat(ph).count()) === 0, "and its own switch still leaves the chat");
    await tap("files");
    await follow(`#chat=workspace:${ws}/01JDWSCHAT0000000000000004`);
    await say(await inFront('[data-testid="ws-chat-col"] textarea'), "with a panel open, a workspace chat's link shows that chat");
    await shot("ws");
    await go(ph, Q, `#chat=workspace:${ws}/01JDWSCHAT0000000000000004`);
    await ph.waitForTimeout(2500);
    await say(await inFront('[data-testid="ws-chat-col"] textarea'), "and so does a first load");
    await shot("ws-first");

    // Two links, two Backs, two Forwards; then the same after a reload.
    const back = async () => { await ph.goBack(); await ph.waitForTimeout(900); return at(); };
    const fwd = async () => { await ph.goForward(); await ph.waitForTimeout(900); return at(); };
    const fresh = async () => {
      await go(ph, Q, "#chat=cautious-barnacle/billing-refactor");
      await ph.waitForTimeout(2000);
      await follow(LINK);
      await follow(MAIN);
    };
    for (const reload of [false, true]) {
      const when = reload ? "after a reload, " : "";
      await fresh();
      const main = await at();
      if (reload) { await ph.reload(); await ph.waitForTimeout(2500); }
      const went = [await back(), await back(), await fwd(), await fwd()];
      await say(JSON.stringify(went) === JSON.stringify(["messaging", "billing-refactor", "messaging", main]), `${when}two links, then Back, Back, Forward, Forward: ${went.join(", ")}`);
    }

    // An edit not saved yet, in the Files panel.
    await go(ph, Q, "#chat=cautious-barnacle/billing-refactor");
    await ph.waitForTimeout(2000);
    await tap("files");
    await ph.locator(".dock-tree").getByText("README.md", { exact: true }).first().tap();
    await ph.waitForTimeout(500);
    const src = ph.locator(".dock").getByRole("button", { name: "Source" });
    if (await src.count()) await src.first().tap();
    const ed = ph.locator(".srcedit");
    await ed.fill("not saved yet");
    const kept = async () => (await ed.count()) === 1 && (await ed.inputValue()) === "not saved yet";
    await tap("page"); await tap("files");
    await say(await kept(), "an unsaved edit outlives leaving the Files panel for the agent");
    await follow(LINK);
    await back();
    await say(await kept(), "and a link and the Back after it");

    // A workspace, no chat of it open.
    await ph.evaluate(() => { const s = JSON.parse(sessionStorage.getItem("wt-mock-ui-state")); sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ ...s, nav_view: "workspaces" })); });
    await go(ph, Q, "");
    await ph.waitForTimeout(2000);
    await tap("places");
    await ph.locator('[data-testid="ws-group"]', { hasText: "Everything" }).first().locator('[data-testid="ws-name"]').tap();
    await ph.waitForTimeout(900);
    if (await ph.locator(".dock:visible").count()) await tap("page");
    const wsAt = () => ph.locator(".phone-tab", { hasText: "Workspace" }).count();
    const wsBefore = await wsAt();
    await follow(LINK);
    await say(wsBefore === 1 && await onChat("messaging"), "a link from a workspace shows the place's chat");
    await back();
    await say((await wsAt()) === 1 && (await ph.locator(".dock:visible").count()) === 0, "and Back shows the workspace, with no panel over it");
    await shot("ws-back");
    await ctx.close();

    // Back at a desktop's width is the same Back.
    const desk = await browser.newPage({ viewport: DESK });
    desk.setDefaultTimeout(6_000);
    await go(desk, "&web", "#chat=cautious-barnacle/billing-refactor");
    await chat(desk).waitFor();
    const on = (slug) => desk.waitForFunction((x) => document.querySelector(".identity")?.textContent.includes(x), slug).then(() => true, () => false);
    await on("billing-refactor");
    await desk.waitForTimeout(700);
    await desk.evaluate((h) => { location.hash = h; }, LINK);
    const there = await on("messaging");
    await desk.waitForTimeout(700);
    await desk.goBack();
    check(there && await on("billing-refactor"), `${name}: desktop: Back after a link returns to the place before it`);
    await desk.goForward();
    check(await on("messaging"), `${name}: desktop: and Forward to the link's`);
    await desk.close();
    check(errors.length === 0, `${name}: no page error ${errors.join(" | ").slice(0, 300)}`);
  } catch (e) { check(false, `${name}: ${String(e).slice(0, 500)}`); } finally { await browser.close(); }
}
process.exit(failures ? 1 : 0);
