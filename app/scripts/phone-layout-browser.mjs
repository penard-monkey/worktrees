// Optional browser gate for the phone LAYOUT (src/phone.ts,
// docs/proposals/web-edition-layouts.md) in WebKit, against the mock.
//
//   VITE_MOCK=1 vite --port 1486 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=/tmp/pw/node_modules/playwright/index.mjs \
//     PHONE_MOCK_URL=http://localhost:1486 node app/scripts/phone-layout-browser.mjs
//
// What it holds:
//   - on a phone, upright or sideways, the page has its full width: no rails,
//     no usage strip, a bar whose five buttons a finger can hit;
//   - a lane's name is readable, and its ⋯, a row's ⋯, a project's ⋯ and a long
//     press all open the right-click menu, as a sheet inside the screen;
//   - Files, Terminal, Docs and Plan open over the page, and the bar goes back;
//   - what a phone opens is not written to the stored `dock_open`, `dock_tab`
//     or `nav_pinned`, which the Mac app draws from;
//   - the terminal does not take the keyboard by itself, has the keys the iOS
//     keyboard lacks, a sticky Ctrl, and a drag on it is a wheel;
//   - in what a keyboard leaves, the header and what you type are on screen;
//   - an iPad and a narrow desktop window get none of it.
//
// `elementFromPoint` rather than a rect wherever "reachable" is the claim.
// The keyboard itself is not here: Playwright has none (iOS Simulator only).
const { webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.PHONE_MOCK_URL ?? "http://localhost:1486";
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const step = async (m, f) => { try { const r = await f(); ok(r === true, r === true ? m : `${m} ${JSON.stringify(r)}`); } catch (e) { ok(false, `${m}: ${e.message.split("\n")[0]}`); } };
const browser = await webkit.launch();
const open = async (w, h, touch, query = "turns=tools&agentprompt=off", extra = {}) => {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, screen: { width: w, height: h }, hasTouch: touch, isMobile: touch, deviceScaleFactor: 2 });
  const page = await ctx.newPage();
  page.setDefaultTimeout(5000);
  await page.addInitScript((x) => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ settings_rev: 5, restore_last: false, nav_pinned: true, nav_view: "projects", dock_open: false, dock_tab: "plan", ...x })), extra);
  await page.addInitScript(FINGER);
  await page.goto(`${BASE}/?${query}`);
  await page.waitForSelector(".nav", { state: "attached" });
  await page.waitForTimeout(900);
  return page;
};
const shot = async (page, n) => { if (process.env.SHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: `${process.env.SHOTS}/${n}.png` }); } };
const stored = (page) => page.evaluate(() => { const s = JSON.parse(sessionStorage.getItem("wt-mock-ui-state")); return { open: s.dock_open, tab: s.dock_tab, pinned: s.nav_pinned, places: Object.values(s.place_panels ?? {}).map((p) => [p.dock_open, p.dock_tab]) }; });
/** The controls matching `sel` a finger cannot hit: under 44px (`min`), or covered at their centre. */
const missed = (page, sel, min = 44) => page.locator(sel).evaluateAll((all, min) => all.filter((e) => e.offsetParent).filter((e) => {
  const r = e.getBoundingClientRect(), at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
  return r.height < min || r.width < min || !(e === at || e.contains(at));
}).map((e) => `${e.dataset.testid ?? e.className} ${Math.round(e.getBoundingClientRect().width)}x${Math.round(e.getBoundingClientRect().height)}`), min);
const tab = async (page, key) => { await page.tap(`[data-testid=phone-tab-${key}]`); await page.waitForTimeout(500); };
const lane = async (page, slug = "messaging") => { await tab(page, "places"); await page.tap(`li.row[data-slug="${slug}"] .row-name`); await page.waitForTimeout(900); };
// Past the `pop` keyframe, which draws it scaled for its first frames.
const sheet = async (page) => { await page.waitForTimeout(350); return page.locator(".ctxmenu").evaluate((e) => { const r = e.getBoundingClientRect(); return r.left <= 0 && r.right >= innerWidth && Math.abs(r.bottom - innerHeight) < 1 && r.top > 0; }); };
// Desktop WebKit has no `Touch` constructor: an Event carrying what the handlers read.
const FINGER = () => { window.finger = (el, type, x, y) => {
  const t = { identifier: 1, target: el, clientX: x, clientY: y }, ev = new Event(type, { bubbles: true, cancelable: true });
  Object.assign(ev, { touches: type === "touchend" ? [] : [t], changedTouches: [t] });
  el.dispatchEvent(ev);
  return ev.defaultPrevented;
}; };
const shut = async (page) => { await page.touchscreen.tap(200, 20); await page.waitForTimeout(300); };

{
  const page = await open(390, 664, true);
  await step("the page has its full width: no rails, no usage strip", async () => {
    const r = await page.evaluate(() => [document.querySelector(".space").getBoundingClientRect().width, document.querySelectorAll(".rail, .usage-strip").length]);
    return r[0] === 390 && r[1] === 0 || r;
  });
  await step("the bar's five buttons can be hit", async () => { const m = await missed(page, ".phone-tab"); return await page.locator(".phone-tab").count() === 5 && !m.length || m; });
  await tab(page, "places");
  await shot(page, "phone-places");
  await step("Places covers the page, and its ⋯ and + can be hit", async () => {
    const w = await page.locator(".nav").evaluate((e) => e.getBoundingClientRect().width);
    const m = await page.evaluate(() => { const b = document.querySelector(".nav-scroll").getBoundingClientRect(); return [...document.querySelectorAll(".row-more, .pmore, .pnew")].filter((e) => { const r = e.getBoundingClientRect(); return r.top > b.top + 40 && r.bottom < b.bottom; }).filter((e) => { const r = e.getBoundingClientRect(), at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return r.height < 44 || r.width < 44 || !e.contains(at); }).map((e) => e.dataset.testid ?? e.className); });
    return w === 390 && !m.length || [w, m];
  });
  await step("a row's ⋯ opens its menu as a sheet", async () => {
    await page.tap('[data-testid="row-more|messaging"]');
    const r = await sheet(page) && await page.locator("[data-testid=ctx-remove]").count() === 1;
    await shot(page, "phone-sheet");
    await shut(page);
    return r;
  });
  await step("a project's ⋯ opens its menu", async () => { await page.locator(".pmore").first().tap(); const r = await sheet(page); await shut(page); return r; });
  await step("a long press opens the menu, and the lift opens nothing", async () => {
    await page.locator('li.row[data-slug="messaging"] .row-name').evaluate(async (e) => {
      const r = e.getBoundingClientRect();
      finger(e, "touchstart", r.x + 5, r.y + 5);
      await new Promise((f) => setTimeout(f, 700));
      window.__up = finger(e, "touchend", r.x + 5, r.y + 5);
    });
    const r = await sheet(page) && await page.evaluate(() => window.__up);
    await shut(page);
    return r;
  });
  await tab(page, "places");
  await lane(page);
  await shot(page, "phone-lane");
  await step("a lane's name is whole, its ⋯ opens its menu", async () => {
    const n = await page.locator(".phone-name").evaluate((e) => [e.innerText, e.scrollWidth <= e.clientWidth]);
    const m = await missed(page, ".phone-ic");
    await page.tap("[data-testid=phone-actions]");
    const s = await sheet(page);
    return n[0] === "messaging" && n[1] && !m.length && s || [n, m, s];
  });
  await step("Rename… there edits the name in the header", async () => {
    await page.tap("[data-testid=ctx-rename]");
    await page.waitForTimeout(300);
    const r = await page.locator(".phone-top .title-input").isVisible();
    await page.keyboard.press("Escape");
    return r;
  });
  const before = await stored(page);
  const typing = () => page.evaluate(() => String(document.activeElement?.className ?? "").includes("xterm"));
  for (const [key, sel] of [["files", ".dock-tree"], ["terminal", ".dock .term-host"]]) await step(`${key} opens over the page`, async () => {
    await tab(page, key);
    await shot(page, `phone-${key}`);
    const r = await page.locator(sel).first().evaluate((e) => { const r = e.getBoundingClientRect(); return [r.width > 370, e.contains(document.elementFromPoint(r.x + r.width / 2, r.y + 20))]; });
    return r.every(Boolean) && !(await typing()) || [r, "or it took the keyboard"];
  });
  await step("Docs and Plan open from More", async () => {
    for (const key of ["docs", "plan"]) {
      await tab(page, "more");
      if (key === "docs") await shot(page, "phone-more");
      await page.tap(`[data-testid=phone-more-${key}]`);
      await page.waitForTimeout(400);
      if ((await page.innerText(".dock-title")).toLowerCase() !== key) return key;
    }
    return true;
  });
  await step("Agent goes back to the lane", async () => { await tab(page, "page"); return await page.locator(".dock").count() === 0 && await page.locator("[data-testid=chat]").isVisible(); });
  await step("none of it was stored for the Mac app", async () => { await page.waitForTimeout(500); const a = await stored(page); return JSON.stringify(a) === JSON.stringify(before) && a.open === false && a.tab === "plan" && a.pinned === true || [before, a]; });
  await step("in what a keyboard leaves, the header and the message box are both on screen", async () => {
    await page.setViewportSize({ width: 390, height: 384 });
    await page.waitForTimeout(400);
    const r = await page.evaluate(() => [document.querySelector(".phone-top").getBoundingClientRect().top >= 0, document.querySelector("[data-testid=chat-field]").getBoundingClientRect().bottom <= innerHeight, !document.querySelector(".phone-bar")]);
    await shot(page, "phone-short");
    await page.setViewportSize({ width: 390, height: 664 });
    return r.every(Boolean) || r;
  });
  await page.tap("[data-testid=agent-view-terminal]");
  await page.waitForTimeout(900);
  await shot(page, "phone-term");
  await step("the terminal leaves the keyboard alone, and shows its keys", async () => {
    const m = await missed(page, ".agent-term .term-key", 36);
    const f = await page.evaluate(() => document.activeElement?.className ?? "");
    return !String(f).includes("xterm") && await page.locator(".agent-term .term-key").count() === 9 && !m.length || [f, m];
  });
  await step("a drag on the terminal is a wheel", async () => page.locator(".agent-term .xterm-screen").evaluate(async (e) => {
    let up = 0;
    e.addEventListener("wheel", (w) => { up += w.deltaY; });
    const r = e.getBoundingClientRect();
    const at = (type, y) => finger(e, type, r.x + 50, y);
    at("touchstart", r.y + 50); at("touchmove", r.y + 90); at("touchmove", r.y + 130);
    return at("touchend", r.y + 130) && up === -80;
  }));
  await page.context().close();
}
{
  // The Mac's own choices: every lane's chat turned to its terminal, and a last-used lane.
  const probe = await open(390, 664, true);
  const root = await probe.evaluate(() => document.querySelector("[data-project-root]").dataset.projectRoot);
  await probe.context().close();
  const page = await open(390, 664, true, "turns=tools&agentprompt=off&slowlist=600", { restore_last: true, place_panels: { [`${root}|messaging`]: { dock_open: false, agent_view: "terminal" } } });
  // `slowlist`: the restore runs as the list lands after the settings, as it does off the mock.
  await page.waitForTimeout(1200);
  const name = async () => (await page.locator(".phone-name").count()) ? page.innerText(".phone-name") : null;
  await step("a phone's first visit opens on Home, not the Mac's last lane", async () => (await name()) === null || await name());
  await lane(page);
  await step("a lane opens on Chat, though the Mac left it on Terminal", async () => page.locator("[data-testid=chat]").isVisible());
  await step("Terminal there is not stored for the Mac", async () => {
    await page.tap("[data-testid=agent-view-chat]");
    await page.tap("[data-testid=agent-view-terminal]");
    await page.waitForTimeout(500);
    const chat = await page.locator("[data-testid=chat]").count();
    await page.tap("[data-testid=agent-view-chat]");
    await page.waitForTimeout(500);
    const v = await page.evaluate((k) => JSON.parse(sessionStorage.getItem("wt-mock-ui-state")).place_panels[k].agent_view, `${root}|messaging`);
    return chat === 0 && v === "terminal" || [chat, v];
  });
  await step("a reload comes back to the lane this phone was on", async () => { await page.reload(); await page.waitForTimeout(2500); const n = await name(); return n === "messaging" || n; });
  await page.context().close();
}
{
  // The Mac's own last lane, whatever the host was last used for.
  const page = await open(1280, 800, false, "turns=tools&agentprompt=off&slowlist=600", { restore_last: true });
  await page.waitForTimeout(1200);
  const name = () => page.evaluate(() => document.querySelector(".identity .name, .identity")?.textContent ?? null);
  const hosts = await name();
  const other = hosts?.includes("messaging") ? "billing-refactor" : "messaging";
  await step("a desktop window with no lane of its own opens on the host's last used", async () => !!hosts || hosts);
  await page.click(`li.row[data-slug="${other}"] .row-name`);
  await page.waitForTimeout(600);
  await step("…and after that on the lane IT was on, not the host's", async () => { await page.reload(); await page.waitForTimeout(2500); const n = await name(); return !!n?.includes(other) || [n, other]; });
  await step("…and when that lane is gone, on the host's again", async () => {
    await page.evaluate(() => { const k = "wt.lane", v = JSON.parse(localStorage.getItem(k)); localStorage.setItem(k, JSON.stringify({ ...v, slug: "long-gone" })); });
    await page.reload(); await page.waitForTimeout(2500);
    const n = await name(); return (!!n && n === hosts) || [n, hosts];
  });
  await page.context().close();
}
{
  // An iPad window narrowed to a phone's width: the terminal is the one it had.
  const page = await open(820, 1180, true, "turns=tools&agentprompt=off", { chat_view: false });
  await page.evaluate(() => {
    window.typed = [];
    const t = window.__TAURI_INTERNALS__, was = t.invoke;
    t.invoke = (c, a, o) => { if (/write/.test(c) && a?.data) window.typed.push(...a.data); return was(c, a, o); };
  });
  await page.click('li.row[data-slug="messaging"] .row-name');
  await page.locator(".term-host .xterm-helper-textarea").first().waitFor({ state: "attached" });
  await page.waitForTimeout(600);
  await page.evaluate(() => { window.pane = document.querySelector(".term-host .xterm"); });
  await page.setViewportSize({ width: 500, height: 1180 });
  await page.waitForTimeout(600);
  await step("a window that becomes a phone's keeps its terminal, and Ctrl works in it", async () => {
    const same = await page.evaluate(() => window.pane === document.querySelector(".term-host .xterm"));
    await page.tap("[data-testid=agent-view-terminal]"); // the phone opens it on Chat
    await page.waitForTimeout(300);
    await page.tap(".term-key[aria-label=Control]");
    await page.locator(".term-host .xterm-helper-textarea").first().focus();
    await page.keyboard.type("c");
    await page.waitForTimeout(200);
    const t = await page.evaluate(() => window.typed);
    return (same && t.at(-1) === 3) || [same, t];
  });
  await page.context().close();
}
{
  // (main) is no lane.
  const page = await open(1280, 800, false, "turns=tools&agentprompt=off", {});
  await page.locator('li.row[data-slug="(main)"] .row-name').first().click();
  await page.waitForTimeout(400);
  await step("(main) is not kept as the last lane", async () => { const v = await page.evaluate(() => localStorage.getItem("wt.lane")); return v === null || v; });
  await page.context().close();
}
{
  const page = await open(844, 390, true);
  await lane(page);
  await shot(page, "phoneland-lane");
  await step("sideways it is the phone's layout too, with room to read", async () => {
    const r = await page.evaluate(() => [document.querySelectorAll(".phone-tab").length, document.querySelectorAll(".rail").length, Math.round(document.querySelector(".chat-scroll")?.getBoundingClientRect().height ?? 0)]);
    return r[0] === 5 && r[1] === 0 && r[2] >= 150 || r;
  });
  await page.context().close();
}
for (const [name, w, h, touch] of [["an iPad", 820, 1180, true], ["an iPad sideways", 1180, 820, true], ["a narrow desktop window", 450, 700, false], ["a desktop window", 1280, 800, false]]) {
  const page = await open(w, h, touch);
  await step(`${name} keeps its rails and has no phone bar`, async () => { const r = await page.evaluate(() => [document.querySelectorAll(".rail").length, document.querySelectorAll(".phone-bar, .row-more, .pmore, .term-keys").length, "phone" in document.documentElement.dataset]); return r[0] === 2 && r[1] === 0 && !r[2] || r; });
  await page.context().close();
}
await browser.close();

// The two pure rules, from the real source.
const { transformWithEsbuild } = await import("vite");
const fs = await import("node:fs");
const src = fs.readFileSync(new URL("../src/PhoneTerm.tsx", import.meta.url), "utf8").replace(/^import .*$/gm, "");
const { ctrlOf, arrow } = await import("data:text/javascript;base64," + Buffer.from((await transformWithEsbuild(src, "p.tsx", { jsx: "transform" })).code).toString("base64"));
ok(ctrlOf("c") === "\x03" && ctrlOf("C") === "\x03" && ctrlOf("[") === "\x1b" && ctrlOf(" ") === "\x00" && ctrlOf("1") === null && ctrlOf("é") === null, "Ctrl makes control characters of letters, and nothing of the rest");
ok(arrow("A", false) === "\x1b[A" && arrow("A", true) === "\x1bOA", "arrows follow the program's cursor-key mode");
console.log(failed ? `\nphone-layout-browser: ${failed} failure(s)` : "\nphone-layout-browser: all good");
process.exit(failed ? 1 : 0);
