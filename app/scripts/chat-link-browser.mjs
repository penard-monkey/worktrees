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
/** The keys in which two saved settings differ. */
const changed = (a, b) => { const [x, y] = [JSON.parse(a), JSON.parse(b)]; return [...new Set([...Object.keys(x), ...Object.keys(y)])].filter((k) => JSON.stringify(x[k]) !== JSON.stringify(y[k])).map((k) => `${k}: ${JSON.stringify(x[k])} -> ${JSON.stringify(y[k])}`); };
const go = async (page, query, hash) => { await page.goto("about:blank"); await page.goto(`${base}/?agentprompt=off${query}${hash}`); };

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: PHONE });
    page.setDefaultTimeout(10_000);
    // Every command the page invokes, from its first.
    await page.addInitScript(() => {
      window.__calls = [];
      let t;
      Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, get: () => t, set: (v) => { const was = v.invoke; v.invoke = (c, ...a) => { window.__calls.push(c); return was(c, ...a); }; t = v; } });
    });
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
    const notice = page.locator('.float-text, [data-testid="link-said"] span');
    // It covers no control: each one it meets would be pressed in its middle.
    const covered = () => page.evaluate(() => {
      const note = [...document.querySelectorAll(".link-note, .float-stack .err-float")].find((e) => /from a link/.test(e.textContent));
      const f = note?.getBoundingClientRect();
      return !f ? ["no note"] : [...document.querySelectorAll("button, a, input, textarea")].filter((e) => !note.contains(e) && !e.closest("[inert]") && e.checkVisibility())
        .filter((e) => { const b = e.getBoundingClientRect(); return b.width > 0 && b.left < f.right && b.right > f.left && b.top < f.bottom && b.bottom > f.top && note.contains(document.elementFromPoint((Math.max(b.left, f.left) + Math.min(b.right, f.right)) / 2, (Math.max(b.top, f.top) + Math.min(b.bottom, f.bottom)) / 2)); })
        .map((e) => e.dataset.testid || e.textContent.trim() || e.className);
    });
    check((await covered()).length === 0, `${name}: phone: and it covers no control (${await covered()})`);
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
    check((await page.locator(".err-float .float-text").textContent()) === "the host is busy", `${name}: an error is shown`);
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
    const start = await page.evaluate((s) => { const v = JSON.stringify({ ...JSON.parse(s ?? "{}"), chat_view: false, chat_default_v1: true }); sessionStorage.setItem("wt-mock-ui-state", v); return v; }, before);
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
    const moved = changed(start, await saved());
    check(moved.length === 0, `${name}: no setting was changed ${moved.join(" ")}`);
    await page.evaluate((s) => (s === null ? sessionStorage.removeItem("wt-mock-ui-state") : sessionStorage.setItem("wt-mock-ui-state", s)), before);

    // Two agents live in one place (older builds allowed it): the link starts,
    // closes and sends nothing, whichever agent is the default, and says that it
    // cannot tell which one asked. What is judged is what the page invoked.
    const only = (over) => page.evaluate(([s, o]) => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ ...JSON.parse(s ?? "{}"), ...o })), [before, over]);
    const acts = () => page.evaluate(() => window.__calls.filter((c) => /^(open_place|close_|keep_|remove_|touch_place|new_|create_|agent_(send|answer|command|interrupt|attach|model))/.test(c)));
    for (const [what, def] of [["the default agent is one of the two", "codex"], ["the default agent is neither", "kimi"]]) {
      await only({ default_provider: def });
      await go(page, "&web&live=messaging:claude+codex", LINK);
      await notice.waitFor();
      await page.waitForTimeout(500);
      const did = await acts();
      check(did.length === 0, `${name}: two agents live, ${what}: the link starts, closes and sends nothing (${did})`);
      const said = await notice.textContent();
      check(/^Opened cautious-barnacle \/ messaging from a link\. .*Claude and Codex/.test(said) && said.includes("This is Claude's chat"), `${name}: and says it cannot tell which one asked: ${said}`);
      check((await chat(page).count()) === 1 && /Claude/.test(await page.locator(".agent-label .agent-name").first().textContent()), `${name}: beside the chat of the one it names`);
      await page.setViewportSize({ width: 320, height: 568 });
      await page.waitForTimeout(200);
      check((await covered()).length === 0, `${name}: and covers no control on the narrowest phone (${await covered()})`);
      await page.setViewportSize(DESK);
    }
    await only({ default_provider: "codex" });
    await go(page, "&web&live=messaging:claude+codex", LINK);
    await notice.waitFor();
    await page.locator('li.row[data-slug="messaging"]').first().click();
    await page.waitForTimeout(500);
    check((await acts()).join() === "keep_agent", `${name}: the person's own click on it still leaves the default agent (${await acts()})`);
    await only({});

    // A tab in the background: the time it was not seen is not the host's delay.
    await page.clock.install();
    // After the clock, which puts its own timers in the page.
    await page.addInitScript(() => {
      // Once, when asked: a second link in the task that ends the first's wait.
      if (location.protocol !== "about:" && sessionStorage.getItem("chat-link-at-late")) {
        const later = window.setTimeout;
        window.setTimeout = (fn, ms, ...a) => later(ms !== 15_000 ? fn : () => {
          fn();
          if (!sessionStorage.getItem("chat-link-at-late")) return;
          sessionStorage.removeItem("chat-link-at-late");
          window.__second = true;
          location.hash = "#chat=cautious-barnacle/%28main%29";
          dispatchEvent(new HashChangeEvent("hashchange"));
        }, ms, ...a);
      }
    });
    const seen = (v) => page.evaluate((v) => { Object.defineProperty(document, "visibilityState", { value: v, configurable: true }); document.dispatchEvent(new Event("visibilitychange")); }, v);
    const late = async () => (await notice.count()) > 0 && /has not answered/.test(await notice.textContent());
    const tick = async (ms) => { await page.clock.runFor(ms); await page.evaluate(() => 0); };
    await go(page, "&web&slowlist=3600000", LINK);
    await page.locator('[data-testid="places-rail"]').waitFor();
    await tick(2000);
    await seen("hidden");
    await tick(60_000);
    check(!(await late()), `${name}: a hidden tab does not count as waiting`);
    await seen("visible");
    await tick(10_000);
    check(!(await late()), `${name}: nor right after it is seen again`);
    await tick(6000);
    check(await late(), `${name}: but 15 seconds of being seen do`);

    // A second link that lands just as the first one's wait ends, before the
    // page has drawn that: it has its own 15 seconds.
    await page.evaluate(() => sessionStorage.setItem("chat-link-at-late", "1"));
    await go(page, "&web&slowlist=3600000", LINK);
    await page.locator('[data-testid="places-rail"]').waitFor();
    await tick(16_000);
    const two = await page.evaluate(() => [window.__second === true, location.hash, document.querySelector(".float-text")?.textContent ?? ""]);
    check(two[0] && two[1] === MAIN && !two[2], `${name}: a second link does not end with the first one's wait ${two}`);
    await tick(16_000);
    check(await late(), `${name}: and has its own`);
    await page.clock.resume();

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
    check((await covered()).length === 0, `${name}: phone: a workspace chat's note covers no control (${await covered()})`);
    check(/^Opened Everything \/ .+ from a link\./.test(await notice.textContent()), `${name}: phone: and says which chat that is`);
    const wf = col.locator("textarea").first();
    check((await wf.inputValue()) === "" && await hit(wf), `${name}: phone: its message box is empty and reachable`);
    if (shots) await page.screenshot({ path: `${shots}/${name}-phone-ws.png` });

    // Its text cannot be saved, so the document stays and the chat is not opened:
    // that is said, and never later that it was.
    await page.setViewportSize(DESK);
    await page.evaluate(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", chat_view: true, chat_default_v1: true, beta_workspace_chats: true, beta_ideas: true })));
    await go(page, "&web&ideas=seed&workspaces=1&folding=0", `#chat=workspace:${ws}/01JDWSCHAT0000000000000005`);
    await col.waitFor();
    await page.evaluate(async (id) => {
      await window.__TAURI_INTERNALS__.invoke("workspace_link_idea", { id, idea: "01JC8Z4K3M9QX2T7VB00000901" });
      dispatchEvent(new Event("focus"));
    }, ws);
    const ideas = page.locator("[data-workspace-panel=ideas]");
    if (await ideas.getAttribute("aria-pressed") !== "true") await ideas.click();
    await page.locator(".wsf-ideas .wsf-idea-open").first().click();
    await page.click("[data-testid=main-doc] [data-testid=ideas-mode-edit]");
    await page.locator("[data-testid=main-doc] .cm-content").click();
    await page.evaluate(() => {
      const t = window.__TAURI_INTERNALS__, was = t.invoke;
      t.invoke = (c, ...a) => (window.__full !== false && /^idea.*(write|save)/.test(c) ? Promise.reject("the disk is full") : was(c, ...a));
    });
    await page.keyboard.type("MINE ");
    await page.evaluate((h) => { location.hash = h; }, LINK);
    await page.getByText("Opened cautious-barnacle / messaging from a link.").waitFor();
    await page.evaluate((h) => { location.hash = h; }, `#chat=workspace:${ws}/01JDWSCHAT0000000000000004`);
    await page.waitForFunction(() => location.hash === "");
    await page.waitForTimeout(800);
    const why = (await notice.count()) ? await notice.textContent() : "";
    check(/could not be saved/.test(why) && /was not opened/.test(why), `${name}: a chat that could not be opened is said, with why: ${why}`);
    check(!(await col.textContent().catch(() => "")).includes("Which ships first?"), `${name}: and it is not on screen`);
    await page.evaluate(() => { window.__full = false; });
    await page.locator('.float-dismiss').first().click().catch(() => {});
    await page.locator("[data-testid=ws-chat-row]", { hasText: "Release order" }).first().click();
    await page.waitForTimeout(800);
    check((await col.textContent()).includes("Which ships first?") && (await page.getByText("from a link").count()) === 0, `${name}: and "Opened" is not said later, when the person opens it`);
    await page.setViewportSize(PHONE);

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
