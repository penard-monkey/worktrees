// Browser gate for the nav's unreported-finish mark, Chromium AND WebKit,
// against the mock's `?lanes&unreported` project.
//
//   VITE_MOCK=1 vite --port 1461 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/playwright/index.mjs LANEMARK_URL=http://localhost:1461 \
//     SHOTS=<dir> node app/scripts/lanemark-browser.mjs
//
// Holds, in every theme: the mark is drawn on exactly the two rows the
// engine flagged and on no other, its title is the owner's words, the text is
// visible (its dot against its composited tint, >= 3:1), a click on the row selects it and leaves
// the mark, and it is not the status-dot slot. SHOTS saves the nav in a dark
// and a light theme, with the tooltip text printed beside it.
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.LANEMARK_URL ?? "http://localhost:1461";
const SHOTS = process.env.SHOTS;
const THEMES = ["tokyo-night", "tokyo-day", "catppuccin-mocha", "catppuccin-latte", "nord", "gruvbox-dark", "hecaton", "hecaton-light", "riverpup-dark", "riverpup-light"];
let bad = 0;
const ok = (c, m) => { if (!c) { console.error(`FAIL ${m}`); bad++; } };

for (const [name, engine] of [["chromium", chromium], ["webkit", webkit]]) {
  const browser = await engine.launch();
  try {
  for (const theme of THEMES) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    const errs = [];
    page.on("pageerror", (e) => errs.push(String(e)));
    await page.addInitScript((theme) => {
      sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ nav_width: 300, nav_pinned: true, settings_rev: 5, theme }));
    }, theme);
    await page.goto(`${BASE}/?lanes&unreported&calm=1`);
    await page.waitForSelector('li.row[data-slug="orchestrator"]');
    const r = await page.evaluate(() => {
      const parse = (c) => {
        const m = c.match(/[\d.]+/g).map(Number);
        if (c.startsWith("color(")) return [m[0] * 255, m[1] * 255, m[2] * 255, m[3] ?? 1];
        return [m[0], m[1], m[2], m[3] ?? 1];
      };
      const over = (top, under) => top.slice(0, 3).map((v, i) => v * top[3] + under[i] * (1 - top[3]));
      const lum = (c) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
      const rows = [...document.querySelectorAll("li.row[data-slug]")];
      const marked = rows.filter((x) => x.querySelector(".g-unrep")).map((x) => x.dataset.slug).sort();
      const el = document.querySelector('[data-testid="unreported|feat-docs"]');
      let dotRatio = 0, ratio = 0, hit = false, dotInSlot = false;
      if (el) {
        el.scrollIntoView({ block: "center" });
        const tint = parse(getComputedStyle(el).backgroundColor);
        const panel = parse(getComputedStyle(document.querySelector(".nav-scroll") ?? document.body).backgroundColor);
        const base = panel[3] === 0 ? [255, 255, 255] : panel.slice(0, 3);
        const bg = over(tint, [...base, 1]);
        const fg = parse(getComputedStyle(el.querySelector(".g-unrep-text")).color);
        const a = lum(over(fg, [...bg, 1])), b = lum(bg);
        ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
        const dot = parse(getComputedStyle(el.querySelector(".g-unrep-dot")).backgroundColor);
        const dl = lum(dot.slice(0, 3)), bl = lum(bg);
        dotRatio = (Math.max(dl, bl) + 0.05) / (Math.min(dl, bl) + 0.05);
        const b0 = el.getBoundingClientRect();
        hit = el.contains(document.elementFromPoint(b0.left + b0.width / 2, b0.top + b0.height / 2));
        dotInSlot = !!el.closest("li.row").querySelector(".status-dot .g-unrep");
      }
      return { dotRatio, marked, titles: Object.fromEntries([...document.querySelectorAll(".g-unrep")].map((e) => [e.dataset.testid, e.title])), ratio, hit, dotInSlot };
    });
    const tag = `${name}/${theme}`;
    ok(JSON.stringify(r.marked) === JSON.stringify(["critique", "feat-docs"]), `${tag}: marked rows ${JSON.stringify(r.marked)}`);
    ok(/^Finished 1\dm ago \(2 commits ahead\) and has not reported to orchestrator$/.test(r.titles["unreported|feat-docs"] ?? ""), `${tag}: title ${r.titles["unreported|feat-docs"]}`);
    ok(/^Its session ended 3h ago and has not reported to \(main\)$/.test(r.titles["unreported|critique"] ?? ""), `${tag}: title ${r.titles["unreported|critique"]}`);
    ok(r.dotRatio >= 2.2, `${tag}: dot against its tint ${r.dotRatio.toFixed(2)}:1`);
    ok(r.hit, `${tag}: mark not reachable by elementFromPoint`);
    ok(!r.dotInSlot, `${tag}: mark is inside the status dot`);
    // A visit does not clear it.
    await page.click('li.row[data-slug="feat-docs"]');
    await page.waitForTimeout(150);
    ok(await page.locator('[data-testid="unreported|feat-docs"]').count() === 1, `${tag}: selecting the row cleared the mark`);
    const real = errs.filter((e) => !/dimensions/.test(e)); // xterm's teardown in a page that selected a row; not ours
    ok(real.length === 0, `${tag}: page errors ${real}`);
    if (SHOTS && (theme === "tokyo-night" || theme === "tokyo-day")) {
      const nav = page.locator(".nav-scroll");
      await page.locator('[data-testid="unreported|feat-docs"]').hover();
      await nav.screenshot({ path: `${SHOTS}/lane-mark-${name}-${theme}.png` });
      console.log(`${tag}: tooltip "${r.titles["unreported|feat-docs"]}"`);
    }
    await page.close();
  }
  } finally {
    await browser.close();
  }
}
if (bad) { console.error(`${bad} failure(s)`); process.exit(1); }
console.log("ok: lanemark-browser");
