// Headless drive of the mock harness in Chromium AND WebKit: two agents live in
// one place (builds before one agent per place allowed it). What the page asks
// the host is judged, by its own invokes: nothing closes a working agent to
// start one that was not running, only the person's own pick of the place
// closes any, and the chat reads, answers and stops only the agent it shows.
// Run against `VITE_MOCK=1 vite --port 1479 --force` in app/ (HMR is dead
// inside .worktrees/, so restart it after an edit), with PLAYWRIGHT_MODULE
// pointing at a local Playwright installation.
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const base = process.env.TWO_AGENTS_URL ?? "http://localhost:1479";
const shots = process.env.TWO_AGENTS_SHOTS;
let failures = 0;
const check = (ok, m) => { console.log(`${ok ? "ok" : "not ok"} — ${m}`); if (!ok) failures++; };
const LINK = "#chat=cautious-barnacle/messaging";

for (const [name, engine] of Object.entries({ chromium, webkit })) {
  const browser = await engine.launch({ headless: true });
  try {
    const fresh = async (settings) => {
      const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
      page.setDefaultTimeout(8000);
      await page.addInitScript((s) => {
        if (!sessionStorage.getItem("wt-mock-ui-state")) sessionStorage.setItem("wt-mock-ui-state", JSON.stringify(s));
        window.__calls = [];
        let t;
        Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, get: () => t, set: (v) => { const was = v.invoke; v.invoke = (c, a, ...r) => { window.__calls.push([c, a]); return was(c, a, ...r); }; t = v; } });
      }, { settings_rev: 5, nav_pinned: true, chat_view: true, ...settings });
      return page;
    };
    const calls = (page, re) => page.evaluate((re) => window.__calls.filter(([c]) => new RegExp(re).test(c)), re.source);
    const acts = async (page) => (await calls(page, /^(open_place|close_)/)).map(([c, a]) => `${c}:${a.slug}:${a.provider}`);
    const row = (page, slug) => page.locator(`li.row[data-slug="${slug}"]`).first();
    const at = (page, id) => page.locator(`[data-testid="${id}"]`);
    const shows = (page) => page.locator(".agent-label .agent-name").first().textContent();
    const line = async (page) => (await at(page, "other-agents").locator("span").first().textContent({ timeout: 3000 }).catch(() => "(none)"));

    // ── nothing closes a working agent to start a third ──
    for (const [how, act] of [["a click", (r) => r.click()], ["a double click (Enter)", (r) => r.dblclick()]]) {
      const page = await fresh({ default_provider: "kimi", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await act(row(page, "messaging"));
      await page.waitForTimeout(700);
      check((await acts(page)).length === 0, `${name}: the default agent is neither of the two live ones: ${how} closes and starts nothing (${await acts(page)})`);
      check(/^Codex is also running here\.$/.test(await line(page)), `${name}: …and the place says who else runs (${await line(page)})`);
      if (/double/.test(how)) {
        await at(page, "show-agent-codex").click();
        check(/Codex/.test(await shows(page)), `${name}: Show Codex shows Codex (${await shows(page)})`);
        await at(page, "keep-agent").click();
        check((await acts(page)).length === 0 && /Close Claude\?/.test(await at(page, "keep-agent").textContent()), `${name}: Keep only Codex asks first, naming what closes`);
        await at(page, "keep-agent").click();
        await page.waitForTimeout(500);
        check((await acts(page)).join() === "open_place:messaging:codex", `${name}: …and then keeps Codex, which was running (${await acts(page)})`);
        check((await at(page, "other-agents").count()) === 0, `${name}: …and the line goes with the other agent`);
      }
      await page.context().close();
    }
    {
      const page = await fresh({ default_provider: "codex", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await row(page, "messaging").click();
      await page.waitForTimeout(700);
      check((await acts(page)).join() === "open_place:messaging:codex", `${name}: the default agent is one of them: the person's own pick keeps it, as before (${await acts(page)})`);
      await page.context().close();
    }

    // ── an automatic selection closes nothing ──
    {
      const page = await fresh({ default_provider: "codex", restore_last: true });
      // `slowlist`: the launch restore needs the settings before the places.
      // `search-index` is the harness's most recently used place.
      const slug = "search-index";
      await page.goto(`${base}/?agentprompt=off&slowlist=400&live=${slug}:claude+codex`);
      await at(page, "other-agents").waitFor().catch(() => {});
      await page.waitForTimeout(700);
      check((await at(page, "other-agents").count()) === 1 && (await acts(page)).length === 0, `${name}: the launch restore of ${slug} closes nothing (${await acts(page)})`);
      await page.goto(`${base}/?web&agentprompt=off&live=messaging:claude+codex${LINK}`);
      await at(page, "link-said").waitFor();
      await page.reload();
      await page.waitForTimeout(1500);
      check((await acts(page)).length === 0, `${name}: a link and then a reload close nothing (${await acts(page)})`);
      await row(page, "messaging").click();
      await page.waitForTimeout(700);
      check((await acts(page)).join() === "open_place:messaging:codex", `${name}: the person's own click still does`);
      await page.context().close();
    }
  } catch (e) { check(false, `${name}: the drive ended early: ${String(e).slice(0, 500)}`); } finally { await browser.close(); }
}
console.log(failures ? `\ntwo-agents-browser: ${failures} failure(s)` : "\ntwo-agents-browser: all good");
process.exit(failures ? 1 : 0);
