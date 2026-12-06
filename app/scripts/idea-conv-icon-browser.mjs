// The idea conversation's glyph beside the lane dot and the workspace chat's
// bubble (feat/nav-chat-icon, 645f19d7, NOT on this branch: its CSS and path are
// restated below only to draw the comparison), one row per state, in the real
// nav, Chromium AND WebKit, against the mock. Checks that the bulb takes the
// dot's colour per state, keeps the row's height and label edge, and that a
// press on it is the row's; with IDEAS_SCREENSHOTS=<dir> it saves the grid in
// tokyo-night, tokyo-day and catppuccin-latte, at 2x and at the 80% zoom step.
//
//   VITE_MOCK=1 vite --port 1468 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=<…>/playwright/index.mjs IDEAS_MOCK_URL=http://localhost:1468 \
//     IDEAS_SCREENSHOTS=.worktrees-attachments/agent node app/scripts/idea-conv-icon-browser.mjs
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.IDEAS_MOCK_URL ?? "http://localhost:1468";
const SHOTS = process.env.IDEAS_SCREENSHOTS;
const THEMES = ["tokyo-night", "tokyo-day", "catppuccin-latte"];
let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };
const setTheme = (page, t) => page.evaluate((t) => { if (t === "tokyo-night") delete document.documentElement.dataset.theme; else document.documentElement.dataset.theme = t; }, t);

// The bubble lane's drawing, for the comparison only (WorkspaceChat.{tsx,css} there).
const BUBBLE = "M6 1C8.9 1 11.25 2.9 11.25 5.25S8.9 9.5 6 9.5c-.75 0-1.45-.12-2.1-.34L1.25 10.9l.72-2.62C1.2 7.5.75 6.42.75 5.25.75 2.9 3.1 1 6 1Z";
const BUBBLE_CSS = `
.wsc-bubble { flex: none; position: relative; display: inline-block; width: 8px; height: 8px; color: transparent; }
.wsc-bubble svg { position: absolute; left: -2px; top: -2px; width: 12px; height: 12px; overflow: visible; pointer-events: none; }
.wsc-bubble-body { fill: currentColor; stroke: currentColor; stroke-width: 0.5; stroke-linejoin: round; }
.wsc-bubble.waiting { color: var(--warn); } .wsc-bubble.busy { color: var(--ok); } .wsc-bubble.running { color: var(--ok); }
.wsc-bubble.running .wsc-bubble-body { fill: none; stroke-width: 1.6; } .wsc-bubble.ended { visibility: hidden; }`;

// [state, lane dot class, words]
const STATES = [["waiting", "waiting", "waiting on you"], ["busy", "busy", "working"], ["running", "", "open, idle"], ["ended", "", "ended / closed"]];

async function boot(browser, scale = 1) {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 860 }, deviceScaleFactor: scale });
  const page = await ctx.newPage();
  await page.addInitScript(() => {
    sessionStorage.setItem("wt-mock-ui-state", JSON.stringify({ places_side: "left", dock_side: "right", settings_rev: 5, nav_pinned: true, nav_view: "workspaces", restore_last: false, beta_ideas: true, beta_workspace_chats: true }));
  });
  await page.goto(`${BASE}/?ideas=seed&workspaces=1&folding=0&ideaconvs=1`);
  await page.waitForSelector("[data-testid=ws-idea-conv-row]");
  await page.waitForSelector("li.row[data-slug]");
  await page.addStyleTag({ content: BUBBLE_CSS });
  return page;
}

async function grid(page, file) {
  const box = await page.evaluate(([STATES, BUBBLE]) => {
    const tplChat = document.querySelector("button[data-testid=ws-chat-row]:not(.on)");
    const tplIdea = document.querySelector("button[data-testid=ws-idea-conv-row]");
    const tplLane = document.querySelector("li.row[data-slug]:not(.sel)");
    const card = document.createElement("div"); card.id = "idc-grid"; card.className = "wsc-nav";
    card.style.cssText = "position: fixed; z-index: 9999; left: 0; top: 0; background: var(--bg-tree, var(--bg-panel)); border: 1px solid var(--line); padding: 4px 0;";
    card.style.width = getComputedStyle(document.querySelector("[data-testid=ws-chats]")).width;
    const ul = document.createElement("ul"); ul.className = tplLane.parentElement.className; ul.style.cssText = "list-style: none; margin: 0; padding: 0;";
    for (const [st, lane, words] of STATES) {
      const l = tplLane.cloneNode(true); l.classList.remove("sel");
      const d = l.querySelector(":scope > .status-dot"); d.className = "status-dot" + (lane ? " " + lane : ""); d.removeAttribute("style");
      const n = l.querySelector(".row-name"); if (n) n.textContent = `lane · ${words}`;
      ul.append(l);
      const c = tplChat.cloneNode(true); c.classList.remove("on"); if (st === "ended") c.classList.add("closed");
      const dot = c.querySelector(".wsc-dot");
      const b = document.createElement("span"); b.className = `wsc-bubble ${st}`;
      b.innerHTML = `<svg viewBox="0 0 12 12" width="12" height="12"><path class="wsc-bubble-body" d="${BUBBLE}"/></svg>`;
      dot.replaceWith(b);
      c.querySelector(".wsc-title").textContent = `chat · ${words}`;
      c.querySelector(".wsc-unread")?.remove();
      const age = c.querySelector(".wsc-age"); if (age) age.textContent = "";
      const li = document.createElement("li"); li.append(c); ul.append(li);
      const i = tplIdea.cloneNode(true); i.classList.toggle("closed", st === "ended");
      i.querySelector(".idc-glyph").className = `idc-glyph ${st}`;
      i.querySelector(".idc-idea").textContent = "idea"; i.querySelector(".idc-conv").textContent = `· ${words}`;
      i.querySelector(".wsc-age").textContent = "";
      const li2 = document.createElement("li"); li2.style.marginBottom = "6px"; li2.append(i); ul.append(li2);
    }
    card.append(ul); document.body.append(card);
    const r = card.getBoundingClientRect();
    return { x: r.left, y: r.top, width: r.width, height: r.height };
  }, [STATES, BUBBLE]);
  await page.screenshot({ path: file, clip: box });
  await page.evaluate(() => document.getElementById("idc-grid")?.remove());
}

for (const [name, type] of [["chromium", chromium], ["webkit", webkit]]) {
  const browser = await type.launch();
  try {
    const page = await boot(browser);
    const tag = `[${name}]`;
    // Colour per state against the chat dot's, and the row's geometry.
    const c = await page.evaluate((STATES) => {
      const row = document.querySelector("button[data-testid=ws-idea-conv-row]");
      const out = {};
      for (const [st] of STATES) {
        const g = row.querySelector(".idc-glyph"); g.className = `idc-glyph ${st}`;
        const d = document.createElement("span"); d.className = `wsc-dot ${st}`; document.body.append(d);
        const ds = getComputedStyle(d), gs = getComputedStyle(g), glass = getComputedStyle(g.querySelector(".idc-glass"));
        out[st] = { color: gs.color, dotBg: ds.backgroundColor, dotBorder: ds.borderColor, fill: glass.fill };
        d.remove();
      }
      const chat = document.querySelector("button[data-testid=ws-chat-row]");
      const box = (r) => ({ h: r.getBoundingClientRect().height, left: r.querySelector(".wsc-title").getBoundingClientRect().left - r.getBoundingClientRect().left });
      const gl = row.querySelector(".idc-glyph").getBoundingClientRect();
      const hit = document.elementFromPoint(gl.left + gl.width / 2, gl.top + gl.height / 2);
      return { states: out, idea: box(row), chat: box(chat), hitRow: !!hit && row.contains(hit) };
    }, STATES);
    for (const [st] of STATES) {
      const x = c.states[st];
      if (st === "ended") { ok(x.fill === "none", `${tag} ended: a dim outline, still a bulb (fill ${x.fill}, ${x.color})`); continue; }
      const hue = st === "running" ? x.dotBorder : x.dotBg;
      ok(x.color === hue, `${tag} ${st}: the bulb's colour is the chat dot's (${x.color} vs ${hue})`);
      ok(st === "running" ? x.fill === "none" : x.fill !== "none", `${tag} ${st}: ${st === "running" ? "an outline, as the dot is a ring" : "filled, as the dot is"}`);
    }
    ok(c.idea.h === c.chat.h && Math.abs(c.idea.left - c.chat.left) < 0.01, `${tag} the row is a chat row's: height ${c.idea.h} (${c.chat.h}), label at ${c.idea.left} (${c.chat.left})`);
    ok(c.hitRow, `${tag} a press on the bulb is the row's`);
    await page.close();
    if (SHOTS) {
      for (const [scale, zoom, label] of [[2, 1, "2x"], [1, 0.8, "zoom80"]]) {
        const p = await boot(browser, scale);
        if (zoom !== 1) await p.evaluate((z) => { document.documentElement.style.zoom = String(z); }, zoom);
        for (const theme of THEMES) { await setTheme(p, theme); await p.waitForTimeout(100); await grid(p, `${SHOTS}/idea-conv-icon-${name}-${label}-${theme}.png`); }
        await p.close();
      }
    }
  } finally { await browser.close(); }
}
console.log(failed ? `\n${failed} failed` : "\nall ok");
process.exitCode = failed ? 1 : 0;
