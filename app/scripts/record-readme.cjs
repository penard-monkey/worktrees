#!/usr/bin/env node
/* Record the README media from the mock harness (see record-readme.sh).
 *
 * Drives the REAL App.tsx under VITE_MOCK=1 in headless Chromium:
 *   - desktop-chat.png      a place's chat: reply, tool calls, a question
 *   - desktop-terminal.png  the same place's terminal view
 *   - desktop-overview.png  the Home panel
 *   - flow.webm             answer the question, send a line, see the reply,
 *                           flip to the terminal (encoded to a gif by the .sh)
 * The chat content is the mock's `?turns=readme&agentprompt=readme&calm=1` fixture.
 *
 * Needs `playwright` (resolved from NODE_PATH, set by the .sh) and its
 * chromium. Usage: node record-readme.cjs --port 1425 --out <dir>
 */
const { chromium } = require("playwright");

const arg = (n, d) => { const i = process.argv.indexOf("--" + n); return i > 0 ? process.argv[i + 1] : d; };
const PORT = arg("port", "1425");
const OUT = arg("out");
if (!OUT) { console.error("--out <dir> is required"); process.exit(2); }
const URL = `http://localhost:${PORT}/?turns=readme&agentprompt=readme&calm=1`;
const PLACE = "feat-redesign";
const W = 1280, H = 800;
const CHAT_H = 1040; // the chat still is taller, so a reply and its question fit together
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Injected at document_start: a visible pointer for the video.
const CURSOR_JS = `(() => {
  function install() {
    if (document.getElementById('__fake_cursor__')) return;
    const c = document.createElement('div');
    c.id = '__fake_cursor__';
    c.style.cssText = 'position:fixed;left:0;top:0;width:22px;height:22px;pointer-events:none;z-index:2147483647;margin:-2px 0 0 -2px;will-change:transform;filter:drop-shadow(0 1px 2px rgba(0,0,0,.5))';
    c.innerHTML = '<svg width="22" height="22" viewBox="0 0 24 24" fill="none"><path d="M5 3l14 8-6 1.5L10 19 5 3z" fill="#fff" stroke="#111" stroke-width="1.2" stroke-linejoin="round"/></svg>';
    document.body.appendChild(c);
    c.style.transform = 'translate(' + innerWidth / 2 + 'px,' + innerHeight / 2 + 'px)';
  }
  const move = (x, y) => { const c = document.getElementById('__fake_cursor__'); if (c) c.style.transform = 'translate(' + x + 'px,' + y + 'px)'; };
  if (document.readyState !== 'loading') install(); else document.addEventListener('DOMContentLoaded', install, { once: true });
  addEventListener('mousemove', (e) => move(e.clientX, e.clientY), true);
})();`;

async function open(ctx, { cursor }) {
  const page = await ctx.newPage();
  page.on("pageerror", (e) => { if (!/dimensions/.test(e.message)) console.log("page error:", e.message); });
  await page.goto(URL, { waitUntil: "networkidle" });
  await page.waitForSelector('[data-testid="places-rail"]');
  await sleep(800);
  // The mock seeds an unsent draft in this place's terminal; a chat with a
  // draft in the pane refuses sends, which is not what the shots are about.
  await page.evaluate(() => window.__mock.setDrafts([]));
  await page.locator('[data-testid="places-rail"]').click(); // pin the nav
  await sleep(600);
  return page;
}

async function openPlace(page) {
  await page.locator(".row", { hasText: PLACE }).first().dblclick(); // click selects; double opens
  await page.evaluate(() => window.getSelection().removeAllRanges()); // a double-click selects the row text
  await page.waitForSelector('[data-testid="chat-prompt-unreadable"], [data-testid="chat-answer"], .chat-card', { timeout: 8000 });
  await sleep(1200);
}

async function stills(browser) {
  const ctx = await browser.newContext({ viewport: { width: W, height: CHAT_H }, deviceScaleFactor: 2 });
  const page = await open(ctx, {});
  // Overview: the Home panel.
  await page.getByText("Home", { exact: true }).first().click();
  await sleep(1200);
  await page.screenshot({ path: `${OUT}/shot_home.png` });
  // Chat.
  await openPlace(page);
  await page.evaluate(() => window.getSelection().removeAllRanges());
  await page.screenshot({ path: `${OUT}/shot_chat.png` });
  // Terminal.
  await page.locator('[data-testid="agent-view-terminal"]').click();
  await page.waitForSelector(".term-host");
  await sleep(1500);
  await page.screenshot({ path: `${OUT}/shot_terminal.png` });
  await ctx.close();
}

async function flow(browser) {
  const ctx = await browser.newContext({
    viewport: { width: W, height: H }, deviceScaleFactor: 1,
    recordVideo: { dir: OUT, size: { width: W, height: H } },
  });
  await ctx.addInitScript(CURSOR_JS);
  const t0 = Date.now();
  const page = await open(ctx, {});
  const moveTo = async (loc, steps = 24, pause = 0) => {
    const b = await loc.boundingBox();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps });
    if (pause) await sleep(pause);
  };
  await openPlace(page);
  // The video starts at page creation: tell the .sh how much to trim, so frame 0 is the chat with its question up.
  require("fs").writeFileSync(`${OUT}/trim.txt`, String(((Date.now() - t0) / 1000 + 0.2).toFixed(2)));
  await sleep(1800); // beat 1: the conversation and the question

  // beat 2: answer the question from the chat
  const choice = page.locator(".chat-choice-label", { hasText: "Keep them" }).first();
  await moveTo(choice, 28, 400);
  await choice.click();
  await sleep(600);
  const send = page.locator('[data-testid="chat-send-answer"]');
  await moveTo(send, 14, 400);
  await send.click();
  await sleep(1800); // the prompt goes; the answer is a bubble

  // beat 3: send a line; the agent replies
  const composer = page.locator('[data-testid="chat-composer"] textarea, [data-testid="chat-composer"] [contenteditable]').first();
  await moveTo(composer, 20, 300);
  await composer.click();
  await page.keyboard.type("Go ahead, and add a probe file so I can see the change land.", { delay: 45 });
  await sleep(500);
  await page.keyboard.press("Enter");
  await sleep(5200); // the mock agent replies ~3s after a send (tool calls + markdown)

  // beat 4: the terminal is one click away
  const term = page.locator('[data-testid="agent-view-terminal"]');
  await moveTo(term, 30, 400);
  await term.click();
  await page.waitForSelector(".term-host");
  await sleep(2200);
  await ctx.close(); // flush the video
}

(async () => {
  const browser = await chromium.launch({ args: ["--force-color-profile=srgb"] });
  await stills(browser);
  await flow(browser);
  await browser.close();
  console.log(`recorded stills + webm into ${OUT}`);
})().catch((e) => { console.error(e); process.exit(1); });
