// Headless drive of the isolated mock harness (port 1471 by default), in
// Chromium AND WebKit: the image markup editor (docs/proposals/chat-image-markup.md).
// Run against `VITE_MOCK=1 vite --port 1471 --force` in app/ (inside `.worktrees`
// vite's HMR is dead: restart after every edit and content-check what it serves),
// with PLAYWRIGHT_MODULE pointing at a local Playwright installation.
//
// `?turns=images` gives the place a reply with `wide-preview.svg` (640×320).
//   1. an image's enlarged view offers Mark up, and it opens the editor;
//   2. the tools draw (pen, arrow, rectangle, ellipse, by mouse; a synthetic pen
//      with pressure), undo, redo and clear move the marks, a palm touch beside a pen
//      is dropped, Esc asks before discarding marks and the second one closes;
//   3. Add to message puts a PNG chip and "Markup of …" in the message box; Send
//      uploads it: the bytes are a PNG with no sRGB or eXIf chunk, at the SVG's
//      2048 px, carrying the red marks; the line names the file;
//   4. a draft already typed keeps its place: the notes follow it.
// Screenshots land in WT_SHOTS.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const pw = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const { chromium, webkit } = pw.chromium ? pw : pw.default;

const base = process.env.MARKUP_URL ?? "http://localhost:1471";
const shots = process.env.WT_SHOTS ?? path.join(os.homedir(), ".cache/worktrees/worktrees/docs-chat-image-markup-research/shots");
fs.mkdirSync(shots, { recursive: true });
const only = process.argv.find((a) => a.startsWith("--engine="))?.slice(9);
let failures = 0;
// The chat opens an xterm whose Viewport logs "dimensions" while its terminal is hidden:
// it happens with nothing attached (chat-attachments §7), so it is not this feature's.
const pageError = (e) => { if (/dimensions/.test(String(e))) return; failures++; console.log(`not ok — page error: ${e}`); };
const check = (ok, message) => { if (!ok) failures++; console.log(`${ok ? "ok" : "not ok"} — ${message}`); };

async function open(page, query = "turns=images&activity=3&agentprompt=off", slug = "messaging") {
  await page.goto(`${base}/?${query}`);
  await page.locator('[data-testid="places-rail"]').click();
  await page.locator(`li.row[data-slug="${slug}"]`).first().click();
  await page.locator('[data-testid="chat-list"] > li').first().waitFor();
  await page.waitForFunction(() => document.querySelectorAll('[data-testid="chat-img"] img').length >= 1, null, { timeout: 8000 });
}
/** Open the editor on the reply's wide SVG, through its enlarged view. */
async function openEditor(page) {
  const wide = page.locator('[data-testid="chat-agent"] [data-testid="chat-img"] button').first();
  await wide.click();
  await page.locator('[data-testid="img-lightbox"]').waitFor();
  const has = await page.locator('[data-testid="img-markup"]').count();
  if (has) await page.locator('[data-testid="img-markup"]').click();
  await page.locator('[data-testid="markup"]').waitFor({ timeout: 5000 });
  await page.waitForFunction(() => { const w = document.querySelector('[data-testid="markup-wrap"]'); return w && w.style.visibility !== "hidden" && w.getBoundingClientRect().width > 50; });
  return has;
}
const box = (page) => page.locator('[data-testid="markup-canvas"]').boundingBox();
/** Marked pixels on the overlay canvas, and the share that is red. */
const marks = (page) => page.evaluate(() => {
  const c = document.querySelector('[data-testid="markup-canvas"]');
  const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
  let n = 0, red = 0;
  for (let i = 3; i < d.length; i += 4) if (d[i] > 0) { n++; if (d[i - 3] > 200 && d[i - 2] < 120) red++; }
  return { n, red, w: c.width, h: c.height };
});
async function stroke(page, pts) {
  await page.mouse.move(pts[0][0], pts[0][1]);
  await page.mouse.down();
  for (const [x, y] of pts.slice(1)) await page.mouse.move(x, y, { steps: 4 });
  await page.mouse.up();
}
const at = (b, fx, fy) => [b.x + b.width * fx, b.y + b.height * fy];

async function drive(browserType, name) {
  const browser = await browserType.launch();
  console.log(`# ${name}`);
  try {
    // ── 1–2: the button, the tools, undo, Esc ───────────────────────────────
    {
      const page = await (await browser.newContext({ viewport: { width: 1200, height: 900 } })).newPage();
      page.on("pageerror", pageError);
      await open(page);
      check(await openEditor(page) === 1, "the enlarged view offers Mark up and it opens the editor");
      check(await page.locator('[role="dialog"][aria-modal="true"][data-testid="markup"]').count() === 1, "the editor is a modal dialog");
      const b = await box(page);
      const m0 = await marks(page);
      check(m0.n === 0 && m0.w === 2048 && m0.h === 1024, `the SVG is worked at 2048×1024 with nothing drawn (${m0.w}×${m0.h})`);
      // every tool button is reachable, by hit test (a rect is not reachability)
      const reach = await page.evaluate(() => ["pen", "arrow", "rect", "ellipse"].map((t) => { const e = document.querySelector(`[data-testid="markup-tool-${t}"]`); const r = e.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) === e || e.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); }));
      check(reach.every(Boolean), "every tool button is hit-testable (elementFromPoint)");
      await stroke(page, [at(b, 0.1, 0.2), at(b, 0.2, 0.3), at(b, 0.3, 0.2), at(b, 0.4, 0.35)]);
      const m1 = await marks(page);
      check(m1.n > 200 && m1.red / m1.n > 0.9, `the pen draws red marks (${m1.n} px)`);
      await page.locator('[data-testid="markup-tool-arrow"]').click();
      await stroke(page, [at(b, 0.5, 0.2), at(b, 0.8, 0.2)]);
      await page.locator('[data-testid="markup-tool-rect"]').click();
      await stroke(page, [at(b, 0.1, 0.6), at(b, 0.4, 0.9)]);
      await page.locator('[data-testid="markup-tool-ellipse"]').click();
      await stroke(page, [at(b, 0.55, 0.55), at(b, 0.9, 0.9)]);
      const m2 = await marks(page);
      check(m2.n > m1.n * 1.5, `an arrow, a rectangle and an ellipse add to it (${m1.n} → ${m2.n})`);
      await page.keyboard.press("p");
      await page.locator('[data-testid="markup-color-4"]').click();
      await stroke(page, [at(b, 0.05, 0.95), at(b, 0.15, 0.97)]);
      const blue = await page.evaluate(() => { const c = document.querySelector('[data-testid="markup-canvas"]'); const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 0 && d[i - 1] > 200 && d[i - 3] < 60) n++; return n; });
      check(blue > 50, `a colour choice draws in that colour (${blue} blue px)`);
      // a click with no drag is no shape
      await page.locator('[data-testid="markup-tool-rect"]').click();
      const before = (await marks(page)).n;
      await page.mouse.click(...at(b, 0.7, 0.5));
      check((await marks(page)).n === before, "a click without a drag draws no shape");
      // pen with pressure, and a touch beside it ignored (palm rejection)
      await page.locator('[data-testid="markup-tool-pen"]').click();
      const pre = (await marks(page)).n;
      const [px, py] = at(b, 0.7, 0.75);
      await page.evaluate(([x, y]) => {
        const c = document.querySelector('[data-testid="markup-canvas"]');
        const fire = (type, o) => c.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, isPrimary: true, ...o }));
        // a palm lands first and starts a stroke; then the pen lands and takes over
        fire("pointerdown", { pointerId: 8, pointerType: "touch", pressure: 1, clientX: x + 100, clientY: y + 40 });
        fire("pointermove", { pointerId: 8, pointerType: "touch", pressure: 1, clientX: x + 140, clientY: y + 60 });
        fire("pointerdown", { pointerId: 7, pointerType: "pen", pressure: 0.9, clientX: x, clientY: y });
        fire("pointermove", { pointerId: 8, pointerType: "touch", pressure: 1, clientX: x + 160, clientY: y + 90 });
        for (let i = 1; i <= 12; i++) fire("pointermove", { pointerId: 7, pointerType: "pen", pressure: 0.2 + i * 0.06, clientX: x + i * 8, clientY: y + Math.sin(i / 2) * 14 });
        fire("pointerup", { pointerId: 7, pointerType: "pen", pressure: 0, clientX: x + 100, clientY: y });
        fire("pointerup", { pointerId: 8, pointerType: "touch", clientX: x + 160, clientY: y + 90 });
      }, [px, py]);
      const post = (await marks(page)).n;
      check(post > pre + 100, `a pen stroke with pressure draws (${pre} → ${post})`);
      // the touch that arrived while the pen was down drew nothing of its own:
      const touchOnly = await page.evaluate(([x, y]) => {
        const c = document.querySelector('[data-testid="markup-canvas"]');
        const r = c.getBoundingClientRect();
        const d = c.getContext("2d").getImageData(Math.round(((x + 140 - r.left) / r.width) * c.width) - 3, Math.round(((y + 60 - r.top) / r.height) * c.height) - 3, 7, 7).data;
        let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 0) n++; return n;
      }, [px, py]);
      check(touchOnly === 0, "a palm stroke started before the pen is dropped, and touch moves while the pen is down are ignored (palm rejection)");
      // undo / redo / clear
      const full = (await marks(page)).n;
      await page.keyboard.press("Meta+z");
      const u1 = (await marks(page)).n;
      await page.keyboard.press("Control+z");
      const u2 = (await marks(page)).n;
      check(u1 < full && u2 < u1, `⌘Z and Ctrl+Z each take a mark (${full} → ${u1} → ${u2})`);
      await page.keyboard.press("Meta+Shift+z");
      check((await marks(page)).n === u1, "⇧⌘Z puts one back");
      await page.locator('[data-testid="markup-clear"]').click();
      check((await marks(page)).n === 0 && await page.locator('[data-testid="markup-clear"]').isDisabled(), "Clear empties the marks");
      await page.locator('[data-testid="markup-undo"]').click();
      check((await marks(page)).n === u1, "Undo after Clear brings them all back");
      await page.screenshot({ path: path.join(shots, `${name}-editor.png`) });
      // Esc asks, then closes
      await page.keyboard.press("Escape");
      check(await page.locator('[data-testid="markup"]').count() === 1 && /Discard your marks/.test(await page.locator('[data-testid="markup-status"]').textContent()), "Esc with marks asks before discarding");
      await page.keyboard.press("Escape");
      await page.locator('[data-testid="markup"]').waitFor({ state: "detached" });
      check(true, "a second Esc closes it");
      check(await page.locator('[data-testid="chat-stop"], [data-testid="chat-stopped"]').count() === 0, "Esc never reached the chat (no stop was sent)");
      // reopened empty: Esc closes at once
      await openEditor(page);
      await page.keyboard.press("Escape");
      await page.locator('[data-testid="markup"]').waitFor({ state: "detached" });
      check(true, "with no marks, Esc closes at once");
    }
    // ── 3: Add to message, then Send ────────────────────────────────────────
    {
      const page = await (await browser.newContext({ viewport: { width: 1200, height: 900 } })).newPage();
      page.on("pageerror", pageError);
      await open(page);
      await openEditor(page);
      const b = await box(page);
      await stroke(page, [at(b, 0.2, 0.3), at(b, 0.4, 0.5), at(b, 0.5, 0.3)]);
      await page.locator('[data-testid="markup-comment"]').fill("Too dark here");
      await page.locator('[data-testid="markup-add"]').click();
      await page.locator('[data-testid="markup"]').waitFor({ state: "detached" });
      const field = page.locator("textarea.chat-field");
      const draft = await field.inputValue();
      check(draft === "Too dark here\nMarkup of .worktrees-attachments/wide-preview.svg.", `the message box holds the comment and the notes line (${JSON.stringify(draft)})`);
      const chips = await page.locator('[data-testid="chat-chip"]').allTextContents();
      check(chips.some((t) => /wide-preview-markup\.png/.test(t)), `a chip names the marked PNG (${JSON.stringify(chips)})`);
      check(await page.evaluate(() => document.activeElement?.classList.contains("chat-field")), "the keyboard is back in the message box");
      await page.screenshot({ path: path.join(shots, `${name}-composer.png`) });
      await field.press("Enter");
      await page.waitForFunction(() => window.__mock?.attachUploads?.length === 1, null, { timeout: 8000 });
      const up = await page.evaluate(async () => {
        const u = window.__mock.attachUploads[0];
        const bin = Uint8Array.from(atob(u.b64), (c) => c.charCodeAt(0));
        const dv = new DataView(bin.buffer);
        const types = [];
        for (let p = 8; p + 12 <= bin.length;) { types.push(String.fromCharCode(...bin.slice(p + 4, p + 8))); p += 12 + dv.getUint32(p); }
        const bmp = await createImageBitmap(new Blob([bin], { type: "image/png" }));
        const c = document.createElement("canvas"); c.width = bmp.width; c.height = bmp.height;
        const x = c.getContext("2d"); x.drawImage(bmp, 0, 0);
        const d = x.getImageData(0, 0, c.width, c.height).data;
        let red = 0; for (let i = 0; i < d.length; i += 4) if (d[i] > 220 && d[i + 1] < 90 && d[i + 2] < 90) red++;
        return { path: u.path, name: u.name, sig: [...bin.slice(0, 4)].join(), types: [...new Set(types)].join(), w: bmp.width, h: bmp.height, red, bytes: bin.length };
      });
      console.log("  upload:", JSON.stringify(up));
      check(up.sig === "137,80,78,71" && up.types === "IHDR,IDAT,IEND", `the upload is a PNG with only IHDR, IDAT and IEND (${up.types})`);
      check(up.w === 2048 && up.h === 1024, `at the SVG's 2048×1024 (${up.w}×${up.h})`);
      check(up.red > 500, `and it carries the red marks (${up.red} red px)`);
      check(up.name === "wide-preview-markup.png" && /^\.worktrees-attachments\/\d{8}-[0-9a-f]{16}\.png$/.test(up.path), `named for the chip, stored under the host's name (${up.path})`);
      await page.waitForFunction(() => [...document.querySelectorAll('[data-testid="chat-user"]')].some((u) => /Markup of/.test(u.textContent)), null, { timeout: 8000 });
      const sent = await page.evaluate(() => [...document.querySelectorAll('[data-testid="chat-user"]')].at(-1).textContent);
      check(/Too dark here/.test(sent) && /Markup of \.worktrees-attachments\/wide-preview\.svg\./.test(sent) && /20\d{6}-[0-9a-f]{16}\.png/.test(sent), `the sent message shows the words and the file (${JSON.stringify(sent.slice(0, 120))})`);
      await page.screenshot({ path: path.join(shots, `${name}-sent.png`) });
    }
    // ── 4: a typed draft keeps its place ────────────────────────────────────
    {
      const page = await (await browser.newContext({ viewport: { width: 1200, height: 900 } })).newPage();
      await open(page);
      await page.locator("textarea.chat-field").fill("This is the header");
      await openEditor(page);
      const b = await box(page);
      await stroke(page, [at(b, 0.2, 0.3), at(b, 0.4, 0.5)]);
      await page.locator('[data-testid="markup-add"]').click();
      await page.locator('[data-testid="markup"]').waitFor({ state: "detached" });
      const draft = await page.locator("textarea.chat-field").inputValue();
      check(draft === "This is the header\nMarkup of .worktrees-attachments/wide-preview.svg.", `the notes follow a draft already typed (${JSON.stringify(draft)})`);
    }
    // ── a source that cannot be drawn on ────────────────────────────────────
  } finally {
    await browser.close();
  }
}

if (!only || only === "chromium") await drive(chromium, "chromium");
if (!only || only === "webkit") await drive(webkit, "webkit");
console.log(failures ? `\n${failures} FAILED` : "\nall ok");
process.exit(failures ? 1 : 0);
