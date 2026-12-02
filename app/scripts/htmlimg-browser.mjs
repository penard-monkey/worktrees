// Headless drive of the isolated mock harness, in Chromium AND WebKit (the
// app's engine): images written as raw HTML in the Files tab
// (feat/md-html-images). Run against `VITE_MOCK=1 vite --port 1463 --force` in
// app/ (inside `.worktrees` vite's HMR is dead: restart after every edit and
// content-check what it serves), with PLAYWRIGHT_MODULE pointing at a local
// Playwright installation:
//
//   HTMLIMG_URL=http://localhost:1463 PLAYWRIGHT_MODULE=…/playwright/index.mjs \
//     node app/scripts/htmlimg-browser.mjs [--engine=chromium|webkit]
//
// The mock's `docs/html-images.md` (mock/install.ts MOCK_HTML_IMAGES) holds a
// light/dark `<picture>`, a centred `<p align="center"><img height="50">`, a
// 2000-wide image, a badge row and hostile tags; the light, dark and wide
// pictures are flat colours, so the PIXEL says which file was asked for.
//   1. light theme: the picture shows the light image; dark theme: the dark one,
//      and it switches when the theme does, with no reload; a hit-test at the
//      picture's centre lands on it (it is reachable, not just laid out);
//   2. the centred image is centred and 50px tall; a width=2000 image is held to
//      the column; the badge row is two links around two images;
//   3. what the host refuses is said, in words: the data: URL, the remote one;
//      <script> is text and no script element exists;
//   4. nothing the document wrote reaches an attribute: no style, no on*, no
//      class beyond ours, no srcset.
// The theme is switched by writing `[data-theme]` on <html>, which is what
// `applySettings` writes; the Settings sheet's own path is not driven here.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const pw = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const { chromium, webkit } = pw.chromium ? pw : pw.default;

const base = process.env.HTMLIMG_URL ?? "http://localhost:1463";
const shots = process.env.WT_SHOTS ?? path.join(os.homedir(), ".cache/worktrees/worktrees/feat-md-html-images");
fs.mkdirSync(shots, { recursive: true });
const only = process.argv.find((a) => a.startsWith("--engine="))?.slice(9);
let failures = 0;
const check = (ok, message) => { if (!ok) failures++; console.log(`${ok ? "ok" : "not ok"} — ${message}`); };

const LIGHT = [250, 230, 120], DARK = [20, 40, 90];
/** The first pixel of the image at `selector`'s nth match, as [r, g, b]. */
const pixel = (page, nth) => page.evaluate(async (n) => {
  const img = document.querySelectorAll(".md-rawimg-img img")[n];
  if (!img) return null;
  if (!img.complete) await new Promise((r) => { img.onload = r; setTimeout(r, 3000); });
  const c = document.createElement("canvas");
  c.width = img.naturalWidth; c.height = img.naturalHeight;
  const g = c.getContext("2d");
  g.drawImage(img, 0, 0);
  return [...g.getImageData(0, 0, 1, 1).data].slice(0, 3);
}, nth);
const near = (a, b) => a && a.every((v, i) => Math.abs(v - b[i]) <= 6);

async function drive(browserType, name) {
  const browser = await browserType.launch();
  console.log(`# ${name}`);
  try {
    const page = await (await browser.newContext({ viewport: { width: 1400, height: 900 } })).newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(String(e)));
    await page.goto(`${base}/`);
    await page.locator('[data-testid="places-rail"]').click();
    await page.locator('li.row[data-slug="messaging"]').first().click();
    await page.locator('[data-track="dock.files"]').first().click();
    await page.locator(".tree-row.dir", { hasText: "docs" }).first().click();
    await page.locator(".tree-row", { hasText: "html-images.md" }).first().click();
    await page.waitForSelector(".md-rawimg-img img", { timeout: 8000 });
    // The app applies its own theme at boot and would overwrite one set earlier.
    await page.evaluate(() => { document.documentElement.dataset.theme = "tokyo-day"; });
    await page.waitForTimeout(600);

    // ── 1: the picture, by the app's theme ─────────────────────────────────
    check(near(await pixel(page, 0), LIGHT), "light theme: the <picture> shows the light image");
    await page.evaluate(() => { document.documentElement.dataset.theme = "tokyo-night"; });
    await page.waitForFunction(() => document.querySelector(".md-rawimg-img img") !== null);
    await page.waitForTimeout(500);
    check(near(await pixel(page, 0), DARK), "dark theme: the same picture switches to the dark image, no reload");
    await page.evaluate(() => { document.documentElement.dataset.theme = "catppuccin-latte"; });
    await page.waitForTimeout(500);
    check(near(await pixel(page, 0), LIGHT), "another light theme (catppuccin-latte): light again");
    await page.evaluate(() => { document.documentElement.dataset.theme = "tokyo-day"; });
    await page.waitForTimeout(400);
    const hit = await page.evaluate(() => {
      const img = document.querySelector(".md-rawimg-img img");
      img.scrollIntoView({ block: "center" });
      const r = img.getBoundingClientRect();
      const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return { w: Math.round(r.width), h: Math.round(r.height), hit: at === img || img.contains(at) };
    });
    check(hit.hit, `hit-test at the picture's centre lands on it (${hit.w}×${hit.h})`);

    // ── 2: size, centring, the column, the badges ──────────────────────────
    const geo = await page.evaluate(() => {
      const imgs = [...document.querySelectorAll(".md-rawimg-img img")];
      const doc = document.querySelector(".dock .md");
      const colW = doc.getBoundingClientRect().width;
      const centred = document.querySelector(".md-rawimg-center .md-rawimg-img img");
      const cr = centred.getBoundingClientRect();
      const wr = centred.closest(".md-rawimg-center").getBoundingClientRect();
      const wide = imgs.find((i) => i.naturalWidth === 1600);
      const wrr = wide.getBoundingClientRect();
      return {
        n: imgs.length, colW: Math.round(colW),
        centredH: Math.round(cr.height), off: Math.round((cr.left + cr.width / 2) - (wr.left + wr.width / 2)),
        wideW: Math.round(wrr.width), wideRight: Math.round(wrr.right), colRight: Math.round(doc.getBoundingClientRect().right),
        links: [...document.querySelectorAll(".dock .md a.md-link")].map((a) => ({ href: a.getAttribute("href"), imgs: a.querySelectorAll("img").length })),
      };
    });
    check(geo.centredH === 50, `<p align=center><img height=50> is 50px tall (${geo.centredH})`);
    check(Math.abs(geo.off) <= 2, `…and centred in its row (off by ${geo.off}px)`);
    check(geo.wideRight <= geo.colRight, `a width=2000 image is held to the column (${geo.wideW}px in a ${geo.colW}px column)`);
    check(geo.links.length === 2 && geo.links.every((l) => l.imgs === 1), `the badge row is two links around one image each: ${JSON.stringify(geo.links.map((l) => l.href))}`);
    check(geo.links[0]?.href === "https://example.com/ci", "…with the document's hrefs");

    // ── 3: what is refused is said ─────────────────────────────────────────
    const text = await page.evaluate(() => document.querySelector(".dock .md").textContent);
    check(/image not loaded: data: sources are never loaded/.test(text), "a data: image is refused in words");
    check(/remote image: remote/.test(text), "a remote image is the existing note, not an <img>");
    check(/<script>alert\(1\)<\/script>/.test(text), "<script> is shown as text");
    check(await page.evaluate(() => document.querySelectorAll(".dock .md script, .dock .md iframe, .dock .md svg").length === 0), "…and no script, iframe or svg element exists in the document");
    check(await page.evaluate(() => [...document.querySelectorAll(".dock .md img")].every((i) => i.src.startsWith("data:image/png"))), "every <img> in the document is a local image's bytes (data: PNG), none a URL");

    // ── 4: no attribute the document wrote ─────────────────────────────────
    const bad = await page.evaluate(() => {
      const ok = /^(class|href|title|alt|src|width|height|id|data-testid|aria-label|type|role|tabindex)$/;
      const out = [];
      for (const e of document.querySelectorAll(".md-rawimg-wrap, .md-rawimg-wrap *, .md-rawimg-img, .md-rawimg-img *, .dock .md a.md-link")) {
        for (const a of e.attributes) if (!ok.test(a.name)) out.push(`${e.localName}[${a.name}]`);
        if (e.hasAttribute("style")) out.push(`${e.localName}[style]`);
      }
      return out;
    });
    check(bad.length === 0, `no style/on*/srcset attribute on anything drawn from raw HTML ${bad.length ? JSON.stringify(bad) : ""}`);
    await page.screenshot({ path: `${shots}/html-images-${name}-light.png` });
    await page.evaluate(() => { document.documentElement.dataset.theme = "tokyo-night"; });
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${shots}/html-images-${name}-dark.png` });
    // The mock's terminal (xterm) throws "…dimensions" in headless engines on
    // load, with or without this feature; anything else is ours.
    const ours = errors.filter((e) => !/dimensions/.test(e));
    check(ours.length === 0, `no page errors ${ours.length ? JSON.stringify(ours) : ""}`);
  } finally {
    await browser.close();
  }
}

if (!only || only === "chromium") await drive(chromium, "chromium");
if (!only || only === "webkit") await drive(webkit, "webkit");
console.log(failures ? `\n${failures} FAILED` : "\nall ok");
process.exit(failures ? 1 : 0);
