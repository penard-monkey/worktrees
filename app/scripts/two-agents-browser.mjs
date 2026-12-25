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
    const fresh = async (settings, ctx = {}) => {
      const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 }, ...ctx })).newPage();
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
    const acts = async (page) => (await calls(page, /^(open_place|close_|keep_)/)).map(([c, a]) => `${c}:${a.slug}:${a.provider}`);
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
        check((await acts(page)).join() === "keep_agent:messaging:codex", `${name}: …and then keeps Codex, which was running (${await acts(page)})`);
        check((await at(page, "other-agents").count()) === 0, `${name}: …and the line goes with the other agent`);
      }
      await page.context().close();
    }
    {
      const page = await fresh({ default_provider: "codex", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await row(page, "messaging").click();
      await page.waitForTimeout(700);
      check((await acts(page)).join() === "keep_agent:messaging:codex", `${name}: the default agent is one of them: the person's own pick keeps it, as before (${await acts(page)})`);
      await page.context().close();
    }

    // ── what the click showed is what it closes ──
    const said = (page) => page.locator("body").innerText();
    {
      const page = await fresh({ default_provider: "kimi", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await row(page, "messaging").waitFor();
      await page.evaluate(() => window.__mock.setAgents("billing-refactor", ["claude", "codex"], true));
      await row(page, "messaging").click();
      await at(page, "keep-agent").click();
      await row(page, "billing-refactor").click();
      await page.waitForTimeout(300);
      const label = await at(page, "keep-agent").textContent();
      await at(page, "keep-agent").click();
      await page.waitForTimeout(300);
      check(/Keep only/.test(label) && (await acts(page)).length === 0, `${name}: a question asked in one place is not answered in the next (${label}, ${await acts(page)})`);
      await page.context().close();
      const again = await fresh({ default_provider: "kimi", restore_last: false });
      await again.goto(`${base}/?agentprompt=off&live=billing-refactor:claude+codex`);
      await row(again, "billing-refactor").click();
      // Armed for {Codex}; the set changes and comes back.
      await at(again, "keep-agent").click();
      for (const up of [["claude", "codex", "pi"], ["claude", "codex"]]) { await again.evaluate((u) => window.__mock.setAgents("billing-refactor", u, true), up); await again.waitForTimeout(500); }
      check(/Keep only/.test(await at(again, "keep-agent").textContent()), `${name}: …nor once the agents there changed`);
      await again.context().close();
    }
    for (const [what, up, words] of [["the kept agent has exited", ["claude"], /Codex is not running here any more/], ["another has started", ["claude", "codex", "pi"], /which was not on screen/]]) {
      const page = await fresh({ default_provider: "kimi", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await row(page, "messaging").click();
      await at(page, "show-agent-codex").click();
      await at(page, "keep-agent").click();
      await page.evaluate((u) => window.__mock.setAgents("messaging", u), up);
      await at(page, "keep-agent").click();
      await page.waitForTimeout(600);
      check((await acts(page)).every((c) => c.startsWith("keep_agent")) && words.test(await said(page)), `${name}: Keep only Codex, but ${what}: nothing starts or closes, and it says so (${await acts(page)})`);
      await page.context().close();
    }
    {
      const page = await fresh({ default_provider: "claude", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude`);
      await row(page, "messaging").waitFor();
      await page.evaluate(() => window.__mock.setAgents("messaging", ["codex"]));
      await row(page, "messaging").dblclick();
      await page.waitForTimeout(700);
      const open = (await calls(page, /^open_place$/)).map(([, a]) => JSON.stringify(a.closes));
      check(open.join() === "[]" && /which was not on screen/.test(await said(page)), `${name}: Enter does not close an agent that started since the last look (${open})`);
      await page.context().close();
    }
    {
      // The place stays on screen: neither a poll nor a new default is a pick.
      const page = await fresh({ default_provider: "codex", restore_last: false });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude`);
      await row(page, "messaging").click();
      await page.waitForTimeout(500);
      await page.evaluate(() => window.__mock.setAgents("messaging", ["claude", "codex"], true));
      await at(page, "other-agents").waitFor();
      await page.waitForTimeout(500);
      check((await acts(page)).length === 0, `${name}: a second agent that a poll shows closes nothing (${await acts(page)})`);
      await page.context().close();
      const two = await fresh({ default_provider: "kimi", restore_last: false });
      await two.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await row(two, "messaging").click();
      await two.waitForTimeout(400);
      await two.keyboard.press("Meta+,");
      await two.locator(".settings-cat[data-cat=agents]").click();
      await two.locator('.settings-body .seg button:text-is("Codex")').first().click();
      await two.waitForTimeout(500);
      const set = await two.evaluate(() => window.__calls.filter(([c]) => c === "set_settings").some(([, a]) => /"default_provider":"codex"/.test(JSON.stringify(a))));
      check(set && (await acts(two)).length === 0, `${name}: nor does a new default agent in Settings (${set}, ${await acts(two)})`);
      await two.context().close();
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
      check((await acts(page)).join() === "keep_agent:messaging:codex", `${name}: the person's own click still does`);
      await page.context().close();
    }

    // A link in a page that is open, then the browser's Back and Forward, at a
    // desktop's width and a phone's: each selects a place with two agents.
    for (const [w, h] of [[1280, 800], [390, 844]]) {
      const page = await fresh({ default_provider: "codex", restore_last: false }, { viewport: { width: w, height: h }, screen: { width: w, height: h }, hasTouch: w < 500 });
      const until = (page, fn) => page.waitForFunction(fn, null, { timeout: 4000 }).then(() => true, () => false);
      await page.goto(`${base}/?web&agentprompt=off&live=messaging:claude+codex${LINK}`);
      const slug = () => page.evaluate(() => document.querySelector("li.row.sel")?.dataset.slug ?? null);
      await at(page, "link-said").waitFor();
      await page.evaluate(() => { window.__calls.length = 0; });
      await page.evaluate((h) => { location.hash = h; }, LINK.replace("messaging", "billing-refactor"));
      await until(page, () => document.querySelector("li.row.sel")?.dataset.slug === "billing-refactor");
      const there = await slug();
      await page.goBack();
      const back = await until(page, () => document.querySelector("li.row.sel")?.dataset.slug === "messaging");
      await page.waitForTimeout(500);
      const alone = await at(page, "other-agents").count();
      await page.goForward();
      const forth = await until(page, () => document.querySelector("li.row.sel")?.dataset.slug === "billing-refactor");
      await page.waitForTimeout(500);
      check(there === "billing-refactor" && back && alone === 1 && forth && (await acts(page)).length === 0, `${name}: ${w}px: a second link, Back and Forward close and start nothing (${there}, ${back}, ${alone}, ${forth}, ${await acts(page)})`);
      await page.context().close();
    }

    // ── the chat is one agent's ──
    const open = async (query) => {
      const page = await fresh({ default_provider: "kimi", restore_last: false });
      await page.goto(`${base}/?web&live=messaging:claude+codex&activity=3${query}${LINK}`);
      await page.locator('[data-testid="chat-list"]').waitFor();
      await page.waitForTimeout(900);
      return page;
    };
    {
      const page = await open("&waits=codex");
      const names = await page.evaluate(() => [...document.querySelectorAll("[data-testid^=chat-prompt]")].map((e) => e.dataset.testid));
      check(names.length === 0, `${name}: Codex's prompt is not drawn in Claude's chat (${names})`);
      check(/^Codex is also waiting for you\.$/.test(await line(page)), `${name}: …and the chat says that Codex waits (${await line(page)})`);
      const asked = (await calls(page, /^agent_prompt$/)).map(([, a]) => a.session);
      check(asked.length > 0 && asked.every((s) => s && !/~agent~/.test(s)), `${name}: …having asked for Claude's own (${[...new Set(asked)]})`);
      if (shots) await page.screenshot({ path: `${shots}/two-waits-${name}.png` });
      await page.locator('[data-testid="chat"] textarea').first().fill("half a line");
      await at(page, "show-agent-codex").click();
      await page.waitForTimeout(700);
      const n = await page.locator("[data-testid^=chat-prompt]").count();
      check(n > 0 && /Codex/.test(await shows(page)), `${name}: Show Codex shows its prompt, in its chat (${n}, ${await shows(page)})`);
      if (shots) await page.screenshot({ path: `${shots}/two-codex-${name}.png` });
      await at(page, "chat-choice-1").click();
      await at(page, "chat-send-answer").click();
      await page.waitForTimeout(600);
      const ans = (await calls(page, /^agent_answer/)).map(([c, a]) => `${c}:${a.session}`);
      check(ans.length === 1 && /~agent~codex$/.test(ans[0]), `${name}: …and the answer names Codex (${ans})`);
      await at(page, "show-agent-claude").click();
      await page.waitForTimeout(500);
      check((await page.locator("[data-testid^=chat-prompt]").count()) === 0 && (await page.locator('[data-testid="chat"] textarea').first().inputValue()) === "half a line", `${name}: back on Claude: no prompt, and what was typed is still in the box`);
      await page.context().close();
    }
    // Ticked boxes, their free-text box, a choice with a note, and a click in
    // Claude's own chat while Codex waits.
    for (const [variant, act] of [
      ["multi", async (p) => { await at(p, "chat-box-1").check(); await at(p, "chat-box-4").fill("Capers").catch(() => {}); await at(p, "chat-send-many").click(); }],
      ["permission", async (p) => { await at(p, "chat-choice-1").click(); await at(p, "chat-send-answer").click(); }],
    ]) {
      const page = await open(`&waits=codex&agentprompt=${variant}`);
      check((await page.locator("[data-testid^=chat-prompt]").count()) === 0, `${name}: ${variant}: not in Claude's chat`);
      await at(page, "show-agent-codex").click();
      await act(page);
      await page.waitForTimeout(700);
      const did = await calls(page, /^agent_(prompt|answer)/);
      const after = did.slice(did.findIndex(([, a]) => /~agent~codex$/.test(a.session ?? "")));
      check(did.some(([c]) => /answer/.test(c)) && after.every(([, a]) => /~agent~codex$/.test(a.session ?? "")), `${name}: ${variant}: every read and answer names Codex (${after.map(([c]) => c)})`);
      await page.context().close();
    }
    {
      // A host from before `session` answers for the place's first waiting agent.
      const page = await fresh({ default_provider: "kimi", restore_last: false });
      await page.addInitScript(() => {
        const d = Object.getOwnPropertyDescriptor(window, "__TAURI_INTERNALS__");
        Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, get: d.get, set: (v) => { const was = v.invoke; v.invoke = (c, a, ...r) => was(c, /^agent_(prompt|answer|interrupt)/.test(c) ? { ...a, session: undefined } : a, ...r); d.set(v); } });
      });
      await page.goto(`${base}/?web&live=messaging:claude+codex&activity=3&waits=codex${LINK}`);
      await page.locator('[data-testid="chat-list"]').waitFor();
      await page.waitForTimeout(900);
      check((await page.locator("[data-testid^=chat-prompt]").count()) === 0, `${name}: nor when an older host answers with it`);
      await page.context().close();
    }
    {
      const page = await fresh({ default_provider: "kimi", restore_last: false });
      await page.goto(`${base}/?web&live=messaging:claude+codex&agentprompt=off&activity=1${LINK}`);
      const stop = at(page, "chat-stop");
      await stop.waitFor();
      await stop.click();
      await page.waitForTimeout(400);
      const s = (await calls(page, /^agent_interrupt$/)).map(([, a]) => a.session);
      check(s.length === 1 && !!s[0] && !/~agent~/.test(s[0]), `${name}: Stop names the agent it is under (${s})`);
      await page.context().close();
    }

    {
      // A host from before `keep_agent`: Enter closes neither, and says why.
      const page = await fresh({ default_provider: "codex", restore_last: false });
      await page.addInitScript(() => {
        const d = Object.getOwnPropertyDescriptor(window, "__TAURI_INTERNALS__");
        Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, get: d.get, set: (v) => { const was = v.invoke; v.invoke = (c, ...r) => (c === "keep_agent" ? Promise.reject("unknown command: keep_agent") : was(c, ...r)); d.set(v); } });
      });
      await page.goto(`${base}/?agentprompt=off&live=messaging:claude+codex`);
      await row(page, "messaging").click();
      await page.waitForTimeout(500);
      const quiet = !/support closing/.test(await said(page));
      await row(page, "messaging").dblclick();
      await page.waitForTimeout(700);
      const n = (await said(page)).split("This host doesn't support closing one of two agents yet").length - 1;
      check(quiet && n === 1 && (await at(page, "other-agents").count()) === 1, `${name}: an older host: Enter closes neither agent and says so once (${quiet}, ${n})`);
      await page.context().close();
    }

    // ── the link's line does not move what is read ──
    {
      const page = await open("&agentprompt=off&turns=long");
      const pos = () => page.evaluate(() => { const s = document.querySelector(".chat-scroll"); return { top: s.scrollTop, end: s.scrollHeight - s.clientHeight - s.scrollTop, tall: s.scrollHeight - s.clientHeight }; });
      const a = await pos();
      check(a.tall > 100 && a.end < 2, `${name}: with the link's line above it the chat is at its newest (${JSON.stringify(a)})`);
      await at(page, "link-said-dismiss").click();
      await page.waitForTimeout(300);
      const b = await pos();
      check(b.end < 2, `${name}: …and still is once the line is closed (${JSON.stringify(b)})`);
      await page.context().close();
      const up = await open("&agentprompt=off&turns=long");
      await up.evaluate(() => { document.querySelector(".chat-scroll").scrollTop = 40; });
      await up.waitForTimeout(200);
      await at(up, "link-said-dismiss").click();
      await up.waitForTimeout(300);
      const c = await up.evaluate(() => document.querySelector(".chat-scroll").scrollTop);
      check(Math.abs(c - 40) < 2, `${name}: a reader who scrolled up stays there (${c})`);
      await up.context().close();
    }
  } catch (e) { check(false, `${name}: the drive ended early: ${String(e).slice(0, 500)}`); } finally { await browser.close(); }
}
console.log(failures ? `\ntwo-agents-browser: ${failures} failure(s)` : "\ntwo-agents-browser: all good");
process.exit(failures ? 1 : 0);
