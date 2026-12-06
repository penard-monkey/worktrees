// Headless drive of the mock harness for a markdown table in a chat reply
// (fix/chat-table-wrap), in Chromium AND WebKit, at 900px and 1440px. Run the
// harness on its own port (`VITE_MOCK=1 vite --port 1473`) and set
// PLAYWRIGHT_MODULE:
//
//   CHAT_TABLE_URL=http://localhost:1473 PLAYWRIGHT_MODULE=… node app/scripts/chat-table-browser.mjs
//
// `?turns=table`: the report's reply (2026-12-06). A 3-column table whose Name
// column holds one short word a row ("Hecaton", "Ringleader") beside two
// columns of prose. `.chat-bubble`'s `overflow-wrap: anywhere` reached the
// cells and dropped every column's min-content width to one character, so
// table-layout: auto gave the prose all the width and drew "Na / me",
// "He / ca / to / n". The rule now: no word in a table cell breaks mid-word
// (each word is ONE line box, read with a Range), a table too wide for its
// bubble scrolls inside `.md-tablewrap` instead, and the prose around it
// still wraps its long URL and code span (the bubble never scrolls sideways).
const pw = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const { chromium, webkit } = pw.default ?? pw;
const base = process.env.CHAT_TABLE_URL ?? "http://localhost:1473";
const engines = (process.env.ENGINES ?? "chromium,webkit").split(",");
const widths = [900, 1440];

let failed = 0;
function check(ok, message) {
  if (!ok) { failed++; console.log(`not ok — ${message}`); return; }
  console.log(`ok — ${message}`);
}

/** Runs in the page: every measurement the assertions need. */
function measure() {
  const bubble = [...document.querySelectorAll('[data-testid="chat"] .chat-bubble-agent')]
    .find((b) => b.querySelector(".md-table"));
  if (!bubble) return null;
  const wraps = [...bubble.querySelectorAll(".md-tablewrap")];
  // Words split across line boxes: a word is one Range; two client rects on
  // different lines means it broke mid-word. A hyphen is a break the text
  // offers ("in-memory"), so it splits words here.
  const broken = (el) => {
    const out = [];
    const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      for (const m of n.data.matchAll(/[^\s-]+/g)) {
        const r = document.createRange();
        r.setStart(n, m.index); r.setEnd(n, m.index + m[0].length);
        const tops = new Set([...r.getClientRects()].filter((x) => x.width > 0).map((x) => Math.round(x.top)));
        if (tops.size > 1) out.push(m[0]);
      }
    }
    return out;
  };
  // Lines a cell's TEXT takes: distinct line-box tops of its contents (a
  // cell's own height is its row's, set by the tallest cell beside it).
  const lines = (el) => {
    const r = document.createRange();
    r.selectNodeContents(el);
    return new Set([...r.getClientRects()].filter((x) => x.width > 0).map((x) => Math.round(x.top))).size;
  };
  const t1 = wraps[0];
  const firstCol = [...t1.querySelectorAll("tr")].map((tr) => tr.children[0]);
  return {
    bubbleClient: bubble.clientWidth,
    bubbleScroll: bubble.scrollWidth,
    t1: {
      wrapClient: t1.clientWidth, wrapScroll: t1.scrollWidth,
      firstColWidth: Math.round(firstCol[0].getBoundingClientRect().width),
      firstColLines: firstCol.map((c) => `${c.textContent}:${lines(c)}`),
      broken: broken(t1),
    },
    t2: { wrapClient: wraps[1].clientWidth, wrapScroll: wraps[1].scrollWidth, broken: broken(wraps[1]) },
    prose: [...bubble.querySelectorAll(".md-p")].map((p) => ({ client: p.clientWidth, scroll: p.scrollWidth })),
  };
}

for (const name of engines) {
  const engine = name === "webkit" ? webkit : chromium;
  const browser = await engine.launch({ headless: true });
  try {
    for (const width of widths) {
      const page = await browser.newPage({ viewport: { width, height: 900 } });
      page.setDefaultTimeout(12_000);
      await page.goto(`${base}/?turns=table`);
      // EXTRA_CSS: a candidate rule, to measure it before editing the sheet.
      if (process.env.EXTRA_CSS) await page.addStyleTag({ content: process.env.EXTRA_CSS });
      await page.locator('[data-testid="places-rail"]').click();
      await page.locator('li.row[data-slug="messaging"]').click();
      await page.locator('[data-testid="chat"] .md-table').first().waitFor();
      const m = await page.evaluate(measure);
      const at = `${name} @${width}`;
      console.log(`# ${at}: ${JSON.stringify(m)}`);
      check(m !== null, `${at}: the reply draws its tables`);
      if (!m) { await page.close(); continue; }
      check(m.t1.broken.length === 0, `${at}: no word in the shortlist table breaks mid-word (broken: ${m.t1.broken.join(", ") || "none"})`);
      check(m.t1.firstColLines.every((s) => s.endsWith(":1")), `${at}: every Name cell is one line (${m.t1.firstColLines.join(" ")})`);
      check(m.t1.wrapScroll <= m.t1.wrapClient, `${at}: the shortlist table fits its bubble (${m.t1.wrapScroll} ≤ ${m.t1.wrapClient})`);
      check(m.t2.broken.length === 0, `${at}: the long token in the second table is not chopped`);
      check(m.t2.wrapScroll > m.t2.wrapClient, `${at}: the too-wide table scrolls inside its own box (${m.t2.wrapScroll} > ${m.t2.wrapClient})`);
      check(m.bubbleScroll <= m.bubbleClient, `${at}: the bubble never scrolls sideways (${m.bubbleScroll} ≤ ${m.bubbleClient})`);
      check(m.prose.every((p) => p.scroll <= p.client), `${at}: prose wraps its long URL and code span`);
      await page.close();
    }
  } finally {
    await browser.close();
  }
}
if (failed) { console.log(`${failed} failed`); process.exit(1); }
