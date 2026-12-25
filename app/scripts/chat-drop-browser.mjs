// Headless drive of the mock harness in Chromium AND WebKit (the app's engine):
// dropping a place from the nav onto the chat puts its reference in the draft,
// at the cursor, and sends nothing, a row left pressed does not stop the
// composer's own selection, and Escape in the drag cancels only the drag.
// Real pointer input (Playwright's mouse goes
// through hit-testing, a synthetic drag does not: AGENTS.md).
//
//   VITE_MOCK=1 vite --port 1457 --force      # in app/, the mock harness
//   PLAYWRIGHT_MODULE=<…/playwright/index.mjs> node app/scripts/chat-drop-browser.mjs
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.CHAT_DROP_URL ?? "http://localhost:1457";
const only = process.env.CHAT_DROP_ENGINE;
let failures = 0;
const check = (ok, m, said = "") => { console.log(`${ok ? "ok" : "not ok"} — ${m}${ok || !said ? "" : `: ${said}`}`); if (!ok) failures++; };

const errors = [];
const FIELD = '[data-testid="chat-field"]';
const CARGO = 'li.row[data-slug="messaging"]';

async function open(browser, query = "") {
  // A fresh context each time: the rail's state persists across a reload.
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage();
  page.setDefaultTimeout(12_000);
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(`${base}/?agentprompt=off${query}`);
  await page.locator('[data-testid="places-rail"]').click();
  await page.locator(CARGO).click();
  await page.locator(FIELD).waitFor();
  await page.waitForTimeout(250);
  return page;
}

/** Press on a nav row, travel to `to` ({x, y}), and return what is under the
 *  pointer and what the page shows mid-drag; `drop` false presses Escape first, with the button still held. */
async function drag(page, slug, to, drop = true, keep = FIELD) {
  // Into view first: a row cut by the nav's scroller has its centre on
  // whatever is below it (the usage strip, at 1280×900 in Chromium), and the
  // press there starts no drag at all.
  const row = page.locator(`li.row[data-slug="${slug}"]`).first();
  await row.scrollIntoViewIfNeeded();
  const box = await row.boundingBox();
  const hit = await page.evaluate(({ x, y, slug }) => !!document.elementFromPoint(x, y)?.closest(`li.row[data-slug="${slug}"]`), { x: box.x + box.width / 2, y: box.y + box.height / 2, slug });
  if (!hit) throw new Error(`the row ${slug} is not what its centre hits: the drag would start nowhere`);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 12, box.y + box.height / 2 + 12, { steps: 3 });
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await page.waitForTimeout(80);
  const seen = await page.evaluate(({ x, y }) => {
    const el = document.elementFromPoint(x, y);
    const chat = el?.closest(".chat");
    return {
      inChat: !!chat,
      place: document.body.classList.contains("dragging-place"),
      lit: document.body.classList.contains("drop-mention"),
      outline: chat ? getComputedStyle(chat).outlineStyle : "",
      why: document.querySelector(".drag-why")?.textContent ?? "",
    };
  }, to);
  if (!drop) {
    // A click on a nav row moves focus here and does NOT in WKWebView (AGENTS.md),
    // so the app's composer keeps it through a drag. Put it back, or this passes.
    await page.locator(keep).focus().catch(() => {});
    await page.keyboard.press("Escape");
    await page.waitForTimeout(80);
    seen.afterEscape = await page.evaluate(() => ({
      place: document.body.classList.contains("dragging-place"),
      lit: document.body.classList.contains("drop-mention"),
    }));
  }
  await page.mouse.up();
  await page.waitForTimeout(150);
  return seen;
}
const centre = async (page, sel) => {
  const b = await page.locator(sel).first().boundingBox();
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
};
const value = (page) => page.locator(FIELD).inputValue();
const focused = (page) => page.evaluate((s) => document.activeElement === document.querySelector(s), FIELD);
const pasted = (page) => page.evaluate(() => window.__mock.drops().length);

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  if (only && only !== name) continue;
  const browser = await engine.launch({ headless: true });
  try {
    errors.length = 0;
    // Over the transcript, into an empty draft.
    let page = await open(browser);
    const scroll = await centre(page, ".chat-scroll");
    let seen = await drag(page, "billing-refactor", scroll);
    check(seen.inChat, `${name}: the transcript is what the pointer hits (elementFromPoint)`);
    check(seen.place && seen.lit, `${name}: the drop highlight is on over the transcript`, JSON.stringify(seen));
    check(seen.outline === "solid", `${name}: the chat draws the accent outline`, seen.outline);
    check(/message/i.test(seen.why), `${name}: the chip says it lands in the message`, seen.why);
    let v = await value(page);
    check(/^Look at @worktrees:place:\/\/billing-refactor $/.test(v), `${name}: an empty draft takes the lead-in, so it can be sent`, JSON.stringify(v));
    check(await focused(page), `${name}: focus lands in the composer`);
    check(await pasted(page) === 0, `${name}: nothing was pasted into the pane`);
    const line = await page.locator('[data-testid="chat-line"]').getAttribute("class");
    check(!/alert/.test(line ?? ""), `${name}: the draft it leaves has no refusal to show`, line);

    // Over the composer, at the cursor, spaces as needed.
    page = await open(browser);
    await page.locator(FIELD).fill("abc def");
    await page.locator(FIELD).evaluate((e) => e.setSelectionRange(3, 3));
    await drag(page, "billing-refactor", await centre(page, FIELD));
    v = await value(page);
    check(v === "abc @worktrees:place://billing-refactor def", `${name}: over the composer it goes in at the cursor, with no lead-in`, JSON.stringify(v));
    const caret = await page.locator(FIELD).evaluate((e) => [e.selectionStart, e.selectionEnd]);
    check(caret[0] === caret[1] && v.slice(0, caret[0]).endsWith("billing-refactor"), `${name}: the caret ends after the reference`, JSON.stringify(caret));

    // A press on a row whose release has not come (a menu took it, or it landed
    // outside the window) does not stop the composer from selecting.
    page = await open(browser);
    await page.locator(FIELD).fill("abc def");
    {
      const at = await centre(page, 'li.row[data-slug="billing-refactor"]');
      await page.mouse.move(at.x, at.y);
      await page.mouse.down();
      await page.locator(FIELD).focus();
      await page.locator(FIELD).evaluate((e) => e.setSelectionRange(7, 7));
      await page.keyboard.press("ControlOrMeta+a");
      const range = await page.locator(FIELD).evaluate((e) => [e.selectionStart, e.selectionEnd]);
      check(range.join() === "0,7", `${name}: with a row still pressed, select all works in the composer`, JSON.stringify(range));
      await page.mouse.up();
    }

    // A selection is replaced, and the cursor at the very start still needs the lead-in.
    page = await open(browser);
    await page.locator(FIELD).fill("hello there");
    await page.locator(FIELD).evaluate((e) => e.setSelectionRange(0, 0));
    await drag(page, "billing-refactor", scroll);
    v = await value(page);
    check(v === "Look at @worktrees:place://billing-refactor hello there", `${name}: a drop at the start of a draft keeps it sendable`, JSON.stringify(v));

    // Another project: refused in words while reach is off, draft untouched.
    page = await open(browser);
    await page.locator(FIELD).fill("keep me");
    const other = "feat-redesign";
    {
      seen = await drag(page, other, scroll);
      check(!seen.lit, `${name}: another project with reach off does not light up`, JSON.stringify(seen));
      check(await value(page) === "keep me", `${name}: a refused drop leaves the draft alone`, await value(page));
      check(/reach is off/.test(seen.why), `${name}: the chip says why`, seen.why);
      // … and with reach on it is the plain-text address.
      page = await open(browser, "&reach=read");
      seen = await drag(page, other, scroll);
      v = await value(page);
      check(/^place [^ ]+:[^ ]+ $/.test(v), `${name}: another project with reach on is an address, no lead-in`, JSON.stringify(v));
    }

    // Escape cancels the drag and nothing else, with the composer focused (where
    // every drop leaves it) and Claude busy, when it would otherwise stop the turn.
    page = await open(browser, "&activity=1");
    await page.locator('[data-testid="chat-stop"]').waitFor();
    await page.locator(FIELD).fill("keep me");
    await page.locator(FIELD).focus();
    seen = await drag(page, "billing-refactor", scroll, false);
    check(seen.lit, `${name}: the drag was live over the chat`, JSON.stringify(seen));
    check(!seen.afterEscape.place && !seen.afterEscape.lit, `${name}: Escape ends the drag`, JSON.stringify(seen.afterEscape));
    check(await page.evaluate(() => window.__mock.interrupts().length) === 0, `${name}: Escape in a drag does not stop the turn`);
    check(await value(page) === "keep me", `${name}: the release after Escape drops nothing`, await value(page));
    check(await page.locator('[data-testid="chat-stop"]').count() === 1, `${name}: the turn is still running`);
    await page.locator(FIELD).focus();
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
    check(await page.evaluate(() => window.__mock.interrupts().length) === 1, `${name}: with no drag, Escape still stops the turn`);

    // The terminal's twin: Escape is the drag's, and a key the pty never sees.
    page = await open(browser);
    await page.locator('[data-testid="agent-view-terminal"]').click();
    await page.waitForTimeout(150);
    const held = await page.evaluate(() => window.__mock.termInput?.().length ?? null);
    seen = await drag(page, "billing-refactor", await centre(page, ".xterm-helper-textarea"), false, ".xterm-helper-textarea");
    check(seen.lit && !seen.afterEscape.place, `${name}: over the terminal Escape ends the drag`, JSON.stringify(seen));
    check(await pasted(page) === 0, `${name}: and the release pastes nothing`);
    if (held !== null) check(await page.evaluate(() => window.__mock.termInput().length) === held, `${name}: and the pty never got the key`);

    // The terminal's own drop still pastes.
    page = await open(browser);
    await page.locator('[data-testid="agent-view-terminal"]').click();
    await page.waitForTimeout(150);
    await drag(page, "billing-refactor", await centre(page, ".term-wrap"));
    check(await pasted(page) === 1, `${name}: over the terminal the drop still pastes into the pane`);

    // xterm's Viewport races its renderer at mount, in the mock, with no drag at all.
    const own = errors.filter((e) => !/dimensions/.test(e));
    check(own.length === 0, `${name}: no page errors`, own.join("; "));
  } finally {
    await browser.close();
  }
}
if (failures) { console.error(`${failures} failed`); process.exit(1); }
