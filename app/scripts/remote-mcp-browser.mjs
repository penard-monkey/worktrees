// Optional browser gate for Settings → Remote → Remote MCP
// (RemoteMcpPanel.tsx), in Chromium AND WebKit, against the mock.
//
//   VITE_MOCK=1 vite --port 1467 --strictPort --force           (in app/)
//   PLAYWRIGHT_MODULE=/tmp/pw/node_modules/playwright/index.mjs \
//     MCP_MOCK_URL=http://localhost:1467 node app/scripts/remote-mcp-browser.mjs
//
// What it holds: it is off until turned on; the internet is never the
// preselected choice; a new client starts without the right to drive agents,
// answer for the owner or remove; the choice is shown while the door is open;
// removing asks first. Every button is hit-tested, not just drawn.
import fs from "node:fs";
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.MCP_MOCK_URL ?? "http://localhost:1467";
const shots = process.env.WT_SHOTS;

let failed = 0;
const ok = (c, m) => { if (!c) failed++; console.log((c ? "ok   " : "FAIL ") + m); };

for (const [name, engine] of [["chromium", chromium], ["webkit", webkit]]) {
  const browser = await engine.launch();
  const page = await browser.newPage({ viewport: { width: 1100, height: 760 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  const at = (id) => page.locator(`[data-testid=${id}]`);
  const open = async (q) => {
    await page.goto(`${BASE}/${q}`);
    await page.click("[data-track=settings]");
    await page.click("[data-testid=settings-mode] [data-mode=expert]");
    await page.click(".settings-cat[data-cat=remote]");
    await at("remote-mcp").waitFor();
    await at("remote-mcp").scrollIntoViewIfNeeded();
  };
  const shot = async (n) => { if (shots) { fs.mkdirSync(shots, { recursive: true }); await page.screenshot({ path: `${shots}/${name}-${n}.png` }); } };
  // Playwright's click hit-tests: a covered button times out.
  const press = (where, text) => where.getByRole("button", { name: text }).click({ timeout: 3000 });

  await open("");
  const mcp = at("remote-mcp");
  ok((await mcp.innerText()).includes("Off. No Claude app can reach"), `${name}: off to begin with`);
  ok(!(await at("mcp-clients").count()), `${name}: no clients section while off with none`);
  await press(mcp, "Turn on…");
  ok(await mcp.getByRole("radio").first().isChecked() && !(await mcp.getByRole("radio").nth(1).isChecked()), `${name}: the tailnet is preselected, not the internet`);
  await mcp.getByRole("radio").nth(1).check();
  await shot("reach");
  await press(mcp, "Put it on the internet");
  await at("mcp-url").waitFor();
  ok((await mcp.innerText()).includes("on the internet"), `${name}: public is said in words`);

  await press(at("mcp-clients"), "Connect a Claude app…");
  const form = at("mcp-connect");
  const boxes = form.locator(".ra-caps input");
  ok(JSON.stringify(await boxes.evaluateAll((b) => b.map((x) => x.checked))) === "[true,false,false,false]", `${name}: a new client may see and organize, nothing more`);
  ok(await form.getByRole("button", { name: "Let it in" }).isDisabled(), `${name}: it needs a name`);
  await form.locator(".ra-name-input").fill("Claude on my phone");
  await boxes.nth(1).check();
  await form.getByRole("radio").nth(1).check();
  ok(await form.getByRole("button", { name: "Let it in" }).isDisabled(), `${name}: an empty project list lets nobody in`);
  await form.locator(".ra-projects input").first().check();
  await shot("connect");
  await press(form, "Let it in");
  await at("mcp-door").waitFor();
  const door = await at("mcp-door").innerText();
  ok(door.includes("close to giving it a shell") && door.includes("In the one project you chose") && !door.includes("Remove worktrees"), `${name}: the open door shows the choice`);
  await shot("door");
  const client = page.locator("[data-client]");
  await client.waitFor({ timeout: 8000 });
  ok((await client.innerText()).includes("client:mcp/claude-on-my-phone"), `${name}: the client has its own address`);

  await press(client, "Change what it can do…");
  ok(await boxes.nth(1).isChecked() && (await form.locator(".ra-projects input:checked").count()) === 1, `${name}: a change starts from what it has`);
  await press(form, "Cancel");
  await press(client, "Remove");
  ok(await client.count() === 1, `${name}: removing asks first`);
  await shot("remove");
  await press(page.getByRole("dialog", { name: /^Remove Claude/ }), "Remove");
  await client.waitFor({ state: "detached", timeout: 4000 });
  ok(true, `${name}: …and then removes`);
  await press(mcp, "Turn off");
  await press(page.getByRole("dialog", { name: "Turn off remote MCP?" }), "Turn off");
  await page.waitForTimeout(200);
  ok((await mcp.innerText()).includes("Off."), `${name}: off again`);
  ok(errors.length === 0, `${name}: no page errors ${errors.join(" | ")}`);
  await browser.close();
}
console.log(failed ? `\n${failed} failure(s)` : "\nall good");
process.exit(failed ? 1 : 0);
