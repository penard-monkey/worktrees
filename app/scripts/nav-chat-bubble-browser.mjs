// Browser gate for the nav's chat glyph (feat/nav-chat-icon): a workspace
// chat's row in the nav draws a speech BUBBLE (`ChatBubble`) where a lane's
// row draws its round `.status-dot`, carrying the chat dot's own state.
// Chromium AND WebKit, against the mock:
//
//   VITE_MOCK=1 vite --port 1531 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/node_modules/playwright/index.mjs \
//     NAVCHAT_MOCK_URL=http://localhost:1531 node app/scripts/nav-chat-bubble-browser.mjs
//
// What it holds, at sidebar widths 300 and 220, quiet chrome on and off:
// - every chat row in the nav draws the bubble and no round dot (`.wsc-dot`,
//   `.status-dot`); every lane row draws its round dot and no bubble;
// - the bubble's colour, per state, is the chat dot's (`.wsc-dot.<state>`):
//   filled where the dot is filled, an outline where the dot is a ring, the
//   folding halo 3px out, nothing for a closed chat;
// - the row's height and the label's left edge are what the dot gave them
//   (the dot put back in the same row, measured, then the bubble again);
// - the bubble's contrast against the row in every theme (printed, and the
//   same as the dot's, since the colour is the same);
// - IDEAS_SCREENSHOTS / NAVCHAT_SHOTS=<dir>: a grid of every state, a lane
//   dot beside each chat bubble, in three themes.
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.NAVCHAT_MOCK_URL ?? "http://localhost:1531";
const SHOTS = process.env.NAVCHAT_SHOTS;
const THEMES = ["tokyo-night", "tokyo-day", "catppuccin-mocha", "catppuccin-latte", "nord", "gruvbox-dark", "hecaton", "hecaton-light", "riverpup-dark", "riverpup-light"];
const GRID_THEMES = ["tokyo-night", "tokyo-day", "catppuccin-latte"];
const STATES = ["waiting", "fold-failed", "busy", "folding", "checking", "running", "ended"];
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const setTheme = (page, t) => page.evaluate((t) => { if (t === "tokyo-night") delete document.documentElement.dataset.theme; else document.documentElement.dataset.theme = t; }, t);

async function boot(browser, width, quiet, scale = 1) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: scale });
  page.setDefaultTimeout(8000);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.addInitScript((s) => {
    if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(s));
  }, { places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", nav_width: width, quiet_chrome: quiet, beta_workspace_chats: true, beta_ideas: true });
  await page.goto(`${BASE}/?ideas=seed&workspaces=1`);
  await page.waitForSelector("[data-testid=ws-chat-row]");
  await page.waitForSelector("li.row[data-slug]");
  return page;
}

/** What the rows draw, read from the DOM. */
const shapes = (page) => page.evaluate(() => {
  const chats = [...document.querySelectorAll("[data-testid=ws-chats] [data-testid=ws-chat-row], [data-testid=ws-chat-starting]")];
  const lanes = [...document.querySelectorAll("li.row[data-slug]")];
  return {
    chats: chats.length, lanes: lanes.length,
    chatDot: chats.filter((r) => r.querySelector(".wsc-dot, .status-dot")).length,
    chatNoBubble: chats.filter((r) => !r.querySelector(".wsc-bubble svg .wsc-bubble-body")).length,
    laneBubble: lanes.filter((r) => r.querySelector(".wsc-bubble")).length,
    laneNoDot: lanes.filter((r) => !r.querySelector(":scope > .status-dot")).length,
    states: [...new Set(chats.map((r) => r.dataset.state))].sort(),
  };
});

/** For each state: the bubble's colour, fill, stroke and halo, beside the chat
 *  dot's own colours for the same state (a probe dot of that class). */
const colours = (page) => page.evaluate((STATES) => {
  const host = document.querySelector("[data-testid=ws-chats]");
  const out = {};
  for (const s of STATES) {
    const tpl = host.querySelector("[data-testid=ws-chat-bubble]");
    const b = tpl.cloneNode(true);
    b.className = `wsc-bubble ${s}`;
    if (s === "folding" && !b.querySelector(".wsc-bubble-halo")) {
      const h = b.querySelector(".wsc-bubble-body").cloneNode(); h.setAttribute("class", "wsc-bubble-halo"); b.querySelector("svg").prepend(h);
    }
    if (s !== "folding") b.querySelector(".wsc-bubble-halo")?.remove();
    const d = document.createElement("span"); d.className = `wsc-dot ${s}`;
    host.append(b, d);
    const body = getComputedStyle(b.querySelector(".wsc-bubble-body")), dot = getComputedStyle(d), halo = b.querySelector(".wsc-bubble-halo");
    out[s] = {
      color: getComputedStyle(b).color, visible: getComputedStyle(b).visibility, fill: body.fill, stroke: body.stroke, strokeWidth: body.strokeWidth,
      halo: halo ? { stroke: getComputedStyle(halo).stroke, width: getComputedStyle(halo).strokeWidth } : null,
      dotBg: dot.backgroundColor, dotBorder: dot.borderTopColor, dotShadow: dot.boxShadow,
    };
    b.remove(); d.remove();
  }
  return out;
}, STATES);

const parseIn = `(c) => { let x = /^rgba?\\(([^)]+)\\)/.exec(c); if (x) { const p = x[1].split(/[ ,/]+/).filter(Boolean).map(Number); return [p[0], p[1], p[2], p[3] ?? 1]; } x = /^color\\(srgb ([^)]+)\\)/.exec(c); if (x) { const p = x[1].split(/[ /]+/).filter(Boolean).map(Number); return [p[0] * 255, p[1] * 255, p[2] * 255, p[3] ?? 1]; } return [0, 0, 0, 0]; }`;
const same = (a, b) => a.replace(/\s/g, "") === b.replace(/\s/g, "");

/** The geometry the bubble gives a row, then the dot's in the same row. */
const geometry = (page) => page.evaluate(() => {
  const row = document.querySelector("[data-testid=ws-chats] button[data-testid=ws-chat-row]");
  const m = () => { const r = row.getBoundingClientRect(), t = row.querySelector(".wsc-title").getBoundingClientRect(), g = row.querySelector(".wsc-bubble, .wsc-dot").getBoundingClientRect(); return { h: r.height, left: t.left - r.left, cy: g.top + g.height / 2 - r.top }; };
  const bubble = m();
  const b = row.querySelector(".wsc-bubble"), dot = document.createElement("span");
  dot.className = "wsc-dot " + row.dataset.state;
  b.replaceWith(dot);
  const withDot = m();
  dot.replaceWith(b);
  const g = b.getBoundingClientRect();
  const hit = document.elementFromPoint(g.left + g.width / 2, g.top + g.height / 2);
  return { bubble, withDot, hitRow: !!hit && row.contains(hit) };
});

const contrast = (page) => page.evaluate(([STATES, parseSrc]) => {
  const parse = eval(parseSrc);
  const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const bgOf = (el) => { const st = []; for (let e = el; e; e = e.parentElement) { const c = parse(getComputedStyle(e).backgroundColor); if (c[3] > 0) st.push(c); if (c[3] >= 1) break; } let acc = [255, 255, 255, 1]; for (const c of st.reverse()) acc = over(c, acc); return acc; };
  const lum = (c) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
  const ratio = (fg, bg) => { const [a, b] = [lum(over(fg, bg)), lum(bg)].sort((p, q) => q - p); return (a + 0.05) / (b + 0.05); };
  const row = document.querySelector("[data-testid=ws-chats] button[data-testid=ws-chat-row]:not(.on)") ?? document.querySelector("[data-testid=ws-chats] button[data-testid=ws-chat-row]");
  const bg = bgOf(row);
  const out = {};
  for (const s of STATES.filter((s) => s !== "ended")) {
    const b = document.createElement("span"); b.className = `wsc-bubble ${s}`; row.querySelector(".wsc-row-in").append(b);
    out[s] = ratio(parse(getComputedStyle(b).color), bg);
    b.remove();
  }
  return out;
}, [STATES, parseIn]);

/** Every state side by side, in the real nav: a cloned lane row with the lane
 *  dot's class for the matching state, then a cloned chat row with the bubble. */
const PAIRS = [
  ["waiting", "waiting", "waiting on you"],
  ["busy", "busy", "working"],
  ["running", "", "open, idle"],
  ["folding", "done t1", "folding · halo"],
  ["checking", "done", "checking"],
  ["fold-failed", null, "fold failed"],
  ["ended", "", "closed"],
  ["starting", "pending", "starting"],
];
async function grid(page, file) {
  const box = await page.evaluate((PAIRS) => {
    const chats = document.querySelector("[data-testid=ws-chats]");
    const tplChat = chats.querySelector("button[data-testid=ws-chat-row]:not(.on)");
    const tplLane = document.querySelector("li.row[data-slug]:not(.sel)");
    const card = document.createElement("div"); card.id = "navchat-grid"; card.className = "wsc-nav";
    card.style.cssText = "position: fixed; z-index: 9999; left: 0; top: 0; background: var(--bg-tree, var(--bg-panel)); border: 1px solid var(--line); padding: 4px 0;";
    card.style.width = getComputedStyle(document.querySelector("[data-testid=ws-chats]")).width;
    const ul = document.createElement("ul"); ul.className = tplLane.parentElement.className; ul.style.cssText = "list-style: none; margin: 0; padding: 0;";
    for (const [chat, lane, words] of PAIRS) {
      if (lane !== null) {
        const l = tplLane.cloneNode(true); l.classList.remove("sel");
        const d = l.querySelector(":scope > .status-dot"); d.className = "status-dot" + (lane ? " " + lane : ""); d.removeAttribute("style");
        const n = l.querySelector(".row-name"); if (n) n.textContent = `lane · ${words}`;
        ul.append(l);
      } else {
        const l = document.createElement("li"); l.style.cssText = "display: block; white-space: nowrap; color: var(--txt-mute); font-size: var(--fs-meta); padding: 6px 0 4px 34px"; l.textContent = "lane · (no such state)"; ul.append(l);
      }
      const c = tplChat.cloneNode(true); c.classList.remove("on"); if (chat === "ended") c.classList.add("closed");
      const b = c.querySelector(".wsc-bubble"); b.className = `wsc-bubble ${chat === "starting" ? "folding" : chat}`;
      b.querySelector(".wsc-bubble-halo")?.remove();
      if (chat === "folding" || chat === "starting") { const h = b.querySelector(".wsc-bubble-body").cloneNode(); h.setAttribute("class", "wsc-bubble-halo"); b.querySelector("svg").prepend(h); }
      c.querySelector(".wsc-title").textContent = `chat · ${words}`;
      c.querySelector(".wsc-unread")?.remove();
      const age = c.querySelector(".wsc-age"); if (age) age.textContent = "";
      const li = document.createElement("li"); li.style.marginBottom = "6px"; li.append(c); ul.append(li);
    }
    card.append(ul);
    document.body.append(card);
    const r = card.getBoundingClientRect();
    return { x: r.left, y: r.top, width: r.width, height: r.height };
  }, PAIRS);
  await page.screenshot({ path: file, clip: box });
  await page.evaluate(() => document.getElementById("navchat-grid")?.remove());
}

for (const [name, type] of [["chromium", chromium], ["webkit", webkit]]) {
  const browser = await type.launch();
  try {
    for (const width of [300, 220]) {
      for (const quiet of [true, false]) {
        const tag = `[${name} ${width}px ${quiet ? "quiet" : "show all"}]`;
        const page = await boot(browser, width, quiet);
        const s = await shapes(page);
        ok(s.chats > 0 && s.lanes > 0, `${tag} the nav has chat rows (${s.chats}) and lane rows (${s.lanes}); chat states ${s.states.join(", ")}`);
        ok(s.chatDot === 0 && s.chatNoBubble === 0, `${tag} every chat row draws the bubble, none a round dot (dot ${s.chatDot}, no bubble ${s.chatNoBubble})`);
        ok(s.laneBubble === 0 && s.laneNoDot === 0, `${tag} every lane row draws its round dot, none a bubble (bubble ${s.laneBubble}, no dot ${s.laneNoDot})`);
        if (width === 300 && quiet && s.chatNoBubble === 0) {
          const c = await colours(page);
          for (const st of STATES) {
            const x = c[st];
            if (st === "ended") { ok(x.visible === "hidden", `${tag} ended: nothing drawn, as the dot draws nothing`); continue; }
            const filled = st !== "running";
            const hue = filled ? x.dotBg : x.dotBorder;
            ok(same(x.color, hue), `${tag} ${st}: the bubble's colour is the dot's (${x.color} vs ${hue})`);
            ok(filled ? x.fill !== "none" : x.fill === "none", `${tag} ${st}: ${filled ? "filled, as the dot is" : "an outline, as the dot is a ring"} (fill ${x.fill}, stroke ${x.strokeWidth})`);
            ok(st === "folding" ? !!x.halo && x.halo.width === "6px" && x.dotShadow !== "none" : !x.halo, `${tag} ${st}: ${st === "folding" ? "the halo, 3px out, as the dot's" : "no halo"}`);
          }
          const g = await geometry(page);
          ok(g.bubble.h === g.withDot.h && Math.abs(g.bubble.left - g.withDot.left) < 0.01 && Math.abs(g.bubble.cy - g.withDot.cy) < 0.6,
            `${tag} the row does not move: height ${g.bubble.h} (dot ${g.withDot.h}), label left ${g.bubble.left} (dot ${g.withDot.left}), glyph centre ${g.bubble.cy.toFixed(2)} (dot ${g.withDot.cy.toFixed(2)})`);
          ok(g.hitRow, `${tag} a press on the bubble is the row's`);
          for (const theme of THEMES) {
            await setTheme(page, theme);
            const r = await contrast(page);
            console.log(`     ${tag} ${theme}: ` + Object.entries(r).map(([k, v]) => `${k} ${v.toFixed(2)}`).join(" · "));
          }
          await setTheme(page, "tokyo-night");
        }
        if (SHOTS && s.chatNoBubble === 0) {
          for (const theme of GRID_THEMES) {
            await setTheme(page, theme);
            await page.waitForTimeout(100);
            await grid(page, `${SHOTS}/nav-chat-icon-${name}-${width}-${quiet ? "quiet" : "all"}-${theme}.png`);
          }
          await setTheme(page, "tokyo-night");
          if (quiet) await page.locator("aside.nav, div.nav, .nav:not(nav)").first().screenshot({ path: `${SHOTS}/nav-chat-icon-${name}-${width}-nav.png` }).catch((e) => console.log("     (no nav shot: " + e.message.split("\n")[0] + ")"));
        }
        await page.close();
      }
    }
    if (SHOTS) {
      // Retina, as the owner's Mac draws it, and the smallest zoom step (0.8,
      // settings.ts ZOOM_STEPS) on a 1x display, where the bubble is 9.6px.
      for (const [scale, zoom, label] of [[2, 1, "2x"], [1, 0.8, "zoom80"]]) {
        const page = await boot(browser, 300, true, scale);
        if (zoom !== 1) await page.evaluate((z) => { document.documentElement.style.zoom = String(z); }, zoom);
        for (const theme of GRID_THEMES) { await setTheme(page, theme); await page.waitForTimeout(100); await grid(page, `${SHOTS}/nav-chat-icon-${name}-300-${label}-${theme}.png`); }
        await page.close();
      }
    }
  } finally { await browser.close(); }
}
console.log(failed ? `\n${failed} failed` : "\nall ok");
process.exit(failed ? 1 : 0);
