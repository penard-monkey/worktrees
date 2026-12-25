// Optional browser gate for the app at a phone's size (390x844, touch) in
// WebKit, against the mock: what a first try of web access on a phone needs.
//
//   VITE_MOCK=1 vite --port 1486 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=/tmp/pw/node_modules/playwright/index.mjs \
//     PHONE_MOCK_URL=http://localhost:1486 node app/scripts/phone-width-browser.mjs
//
// What it holds:
//   - pinned Places takes no column (the chat was 82px wide beside it); the
//     bar's Places shows and hides it, a tap in it does not make it go, and
//     opening a lane does; the stored `nav_pinned` is not rewritten;
//   - Home's buttons are all on screen;
//   - an idea opened from the drawer is not left under it;
//   - a message is typed and sent, and a permission prompt answered, by taps;
//   - no text field on screen is under 16px (Safari zooms to it);
//   - Settings' Advanced and Expert are reachable by a finger, and turning web
//     access on past a taken or public HTTPS port needs no CLI;
//   - no Settings page has a control past its edge, a profile's Delete included;
//   - a desktop-size window keeps its pinned column.
const { webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.PHONE_MOCK_URL ?? "http://localhost:1486";
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const step = async (m, f) => { try { ok(await f(), m); } catch (e) { ok(false, `${m}: ${e.message.split("\n")[0]}`); } };
const browser = await webkit.launch();
const open = async (query, phone = true) => {
  const ctx = await browser.newContext(phone ? { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, deviceScaleFactor: 2 } : { viewport: { width: 1280, height: 800 } });
  const page = await ctx.newPage();
  page.setDefaultTimeout(5000);
  await page.addInitScript(() => sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ settings_rev: 5, restore_last: false, nav_pinned: true, nav_view: "projects", beta_ideas: true })));
  await page.goto(`${BASE}/?${query}`);
  await page.waitForSelector(phone ? "[data-testid=phone-bar]" : "[data-testid=places-rail]");
  await page.waitForTimeout(800);
  return page;
};
const shot = async (page, n) => { if (process.env.SHOTS) { await page.waitForTimeout(300); await page.screenshot({ path: `${process.env.SHOTS}/${n}.png` }); } };
const width = (page, sel) => page.locator(sel).first().evaluate((e) => e.getBoundingClientRect().width);
const navUp = (page) => page.locator(".nav").evaluate((e) => getComputedStyle(e).display !== "none");
const small = (page) => page.evaluate(() => [...document.querySelectorAll("input, textarea, select, [contenteditable=true]")]
  .filter((e) => e.offsetParent && !["checkbox", "radio", "range"].includes(e.type) && parseFloat(getComputedStyle(e).fontSize) < 16)
  .map((e) => `${e.tagName}.${e.className}`));
const more = async (page, key) => { await page.tap("[data-testid=phone-tab-more]"); await page.tap(`[data-testid=phone-more-${key}]`); };
const LANE = 'li.row[data-slug="messaging"]';
const toLane = async (page) => {
  await page.tap("[data-testid=phone-tab-places]");
  await page.tap(LANE);
  await page.waitForTimeout(900);
  if (!await page.locator("[data-testid=chat]").count()) await page.locator("button", { hasText: /^Chat$/ }).first().tap();
  await page.waitForSelector("[data-testid=chat]");
};

{
  const page = await open("turns=tools&agentprompt=off");
  ok(!await navUp(page) && await width(page, ".space") > 300, `pinned Places leaves the page its width (${await width(page, ".space")}px)`);
  const home = await page.locator(".home-scroll").evaluate((b) => {
    const edge = b.getBoundingClientRect().left + b.clientWidth;
    const all = [...b.querySelectorAll("button")].filter((e) => e.offsetParent);
    return { n: all.length, cut: all.filter((e) => e.getBoundingClientRect().right > edge + 1).map((e) => e.innerText), wide: b.scrollWidth - b.clientWidth };
  });
  ok(home.n >= 3 && home.cut.length === 0 && home.wide <= 0, `Home has no button past its edge and does not scroll sideways ${JSON.stringify(home)}`);
  await shot(page, "home");
  await page.tap("[data-testid=phone-tab-places]");
  await page.waitForTimeout(700);
  ok(await navUp(page), "a tap on Places in the bar shows it, and it stays");
  await shot(page, "places");
  await page.tap("[data-testid=phone-tab-places]");
  await page.waitForTimeout(300);
  ok(!await navUp(page), "a second tap hides it");
  await step("a lane opens and Places goes", async () => { await toLane(page); return !await navUp(page) && await width(page, "[data-testid=chat]") > 300; });
  await shot(page, "chat");
  ok((await small(page)).length === 0, `no field on screen is under 16px ${JSON.stringify(await small(page))}`);
  await step("a message is typed and sent", async () => {
    await page.tap("[data-testid=chat] textarea");
    await page.keyboard.type("hello from the phone");
    await page.tap("[data-testid=chat-send]");
    await page.waitForTimeout(900);
    return (await page.innerText("[data-testid=chat]")).includes("hello from the phone") && await page.inputValue("[data-testid=chat] textarea") === "";
  });
  await shot(page, "sent");
  ok(await page.evaluate(() => JSON.parse(sessionStorage.getItem("wt-mock-ui-state")).nav_pinned) === true, "nav_pinned, the host's own setting, is unchanged");
  await page.setViewportSize({ width: 390, height: 440 });
  await page.waitForTimeout(300);
  ok(await page.locator("[data-testid=chat] textarea").evaluate((e) => e.getBoundingClientRect().bottom <= innerHeight), "at the height a keyboard leaves, the message box is on screen");
  await shot(page, "short");
  await page.context().close();
}
for (const wait of [0, 800]) {
  const ctx = await browser.newContext({ viewport: { width: 500, height: 800 } });
  const page = await ctx.newPage();
  await page.goto(`${BASE}/?agentprompt=off`);
  await page.waitForSelector("[data-track=places], .rail", { state: "attached" });
  await page.waitForTimeout(900);
  const places = page.getByRole("button", { name: /(Show|Hide) Places/ }).first();
  await step(`a mouse in a narrow window: a click on Places ${wait} ms after reaching it shows the list, a second hides it`, async () => {
    if (await navUp(page)) return false;
    await places.hover(); await page.waitForTimeout(wait);
    await places.click(); await page.waitForTimeout(500);
    const up = await navUp(page);
    await places.click(); await page.waitForTimeout(500);
    return up && !await navUp(page);
  });
  await ctx.close();
}
{
  const page = await open("agentprompt=permission");
  await step("a permission prompt is answered by taps", async () => {
    await toLane(page);
    await page.waitForSelector("[data-testid=chat-prompt]");
    await shot(page, "prompt");
    await page.locator("[data-testid=chat-prompt] button", { hasText: /Yes/ }).first().tap();
    const send = page.locator("[data-testid=chat-send-answer]");
    if (await send.count()) await send.tap();
    await page.waitForTimeout(1200);
    return await page.locator("[data-testid=chat-prompt]").count() === 0;
  });
  await page.context().close();
}
{
  const page = await open("ideas=seed");
  await step("an idea opens, the Ideas drawer goes, and it can be typed in", async () => {
    await more(page, "ideas-list");
    await page.tap("[data-testid=drawer-idea]");
    await page.waitForSelector(".cm-content");
    await page.waitForTimeout(500);
    if (await page.locator("[data-testid=ideas-drawer]").count()) return false;
    await page.tap(".cm-content");
    await page.keyboard.type("typed here ");
    return (await page.innerText(".cm-content")).includes("typed here");
  });
  await shot(page, "idea");
  await page.context().close();
}
for (const phone of [true, false]) {
  const at = phone ? "phone" : "desktop";
  const page = await open("web=taken", phone);
  const hit = (s) => { const l = typeof s === "string" ? page.locator(s) : s; return phone ? l.first().tap() : l.first().click(); };
  await step(`${at}: Settings → Advanced → Remote`, async () => {
    if (phone) await more(page, "settings"); else await hit("[data-track=settings]");
    await hit("[data-mode=advanced]");
    await shot(page, `${at}-settings`);
    await hit(".settings-cat[data-cat=remote]");
    return page.locator("[data-testid=web-access]").first().isVisible();
  });
  const web = (hasText) => hit(page.locator("[data-testid=web-access] button", { hasText }));
  await step(`${at}: 8443 taken, or 443 public, is refused with a port to use`, async () => {
    await web("Turn on…");
    if (await page.inputValue("[data-testid=web-port]") !== "8443") return false;
    await web(/^Turn on$/);
    await page.waitForSelector("[data-testid=web-access] >> text=already maps HTTPS port 8443");
    await page.locator("[data-testid=web-access] .ra-err").scrollIntoViewIfNeeded();
    await shot(page, `${at}-taken`);
    if (!await page.locator("[data-testid=web-access] button", { hasText: "Use 8444" }).count()) return false;
    await page.fill("[data-testid=web-port]", "443");
    await web(/^Turn on$/);
    await page.waitForSelector("[data-testid=web-access] >> text=HTTPS port 443 is public");
    // Not 8443 again, which was refused a moment ago.
    return await page.locator("[data-testid=web-access] button", { hasText: /^Use / }).innerText() === "Use 8444";
  });
  await step(`${at}: 8444 taken too offers 8445, which turns it on there`, async () => {
    await page.fill("[data-testid=web-port]", "8443");
    await web(/^Turn on$/);
    await web("Use 8444");
    await web(/^Turn on$/);
    await page.waitForSelector("[data-testid=web-access] >> text=HTTPS port 8444 is already in use");
    await web("Use 8445");
    await web(/^Turn on$/);
    await page.waitForSelector("[data-testid=web-access] >> text=:8445/");
    await shot(page, `${at}-on`);
    return true;
  });
  if (phone) ok((await small(page)).length === 0, `phone: no Settings field under 16px ${JSON.stringify(await small(page))}`);
  await page.context().close();
}
{
  const page = await open("");
  const past = () => page.locator(".settings-body").evaluate((b) => [...b.querySelectorAll("button, input, select")]
    .filter((e) => e.offsetParent && e.getBoundingClientRect().right > b.getBoundingClientRect().right + 1).map((e) => e.innerText || e.className));
  await more(page, "settings");
  await page.tap("[data-mode=advanced]");
  const cats = await page.locator(".settings-cats .settings-cat[data-cat]").evaluateAll((e) => e.map((x) => x.dataset.cat));
  const cut = [];
  for (const cat of cats) {
    await page.tap(`.settings-cats .settings-cat[data-cat=${cat}]`);
    await page.waitForTimeout(300);
    for (const b of await past()) cut.push(`${cat}: ${b}`);
  }
  ok(cats.length > 10 && cut.length === 0, `phone: no button or field past a Settings page's edge ${JSON.stringify(cut)}`);
  await step("phone: a new profile's name and its own Delete are on screen", async () => {
    await page.tap(".settings-cats .settings-cat[data-cat=profiles]");
    await page.locator(".settings-body button", { hasText: /^New profile$/ }).last().tap();
    await page.waitForTimeout(500);
    await shot(page, "phone-profiles");
    const row = page.locator(".profile-row").last();
    return (await past()).length === 0 && await row.locator(".settings-cat").evaluate((e) => e.scrollWidth <= e.clientWidth + 1);
  });
  await page.context().close();
}
{
  const page = await open("turns=tools", false);
  ok(await navUp(page) && await page.locator(".nav.overlay").count() === 0, "desktop: pinned Places keeps its column");
  await page.context().close();
}
await browser.close();
console.log(failed ? `\nphone-width-browser: ${failed} failure(s)` : "\nphone-width-browser: all good");
process.exit(failed ? 1 : 0);
