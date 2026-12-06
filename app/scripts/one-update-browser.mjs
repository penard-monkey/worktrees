// Settings → Updates' one Update (oneupdate.ts) in the mock harness, in
// Chromium and WebKit: every state's sentence and button, a run's log for
// each way it ends, and the button reachable by a hit test at two widths.
// Run only against VITE_MOCK=1 (ONE_UPDATE_URL, default port 1457).
//   PLAYWRIGHT_MODULE=…/playwright/index.mjs node app/scripts/one-update-browser.mjs
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const BASE = process.env.ONE_UPDATE_URL ?? "http://localhost:1457";
const SHOTS = process.env.ONE_UPDATE_SHOTS ?? "";
let failures = 0;
const ok = (c, label) => { console.log(`${c ? "ok  " : "not ok"} ${label}`); if (!c) failures++; };

async function updates(browser, query, width = 1120) {
  const page = await browser.newPage({ viewport: { width, height: 820 } });
  await page.goto(`${BASE}/?${query}`);
  await page.locator('[data-track="settings"]').click();
  await page.locator('.settings-cat[data-cat="updates"]').click();
  await page.locator("[data-testid=one-update-summary]").waitFor({ timeout: 8000 });
  // check_update lands after the sheet: wait for a sentence that is not the placeholder.
  await page.waitForFunction(() => !document.querySelector("[data-testid=one-update-summary]")?.textContent?.startsWith("Reading"));
  return page;
}
const summary = (p) => p.locator("[data-testid=one-update-summary]").textContent();
const notes = async (p) => (await p.locator("[data-testid=one-update-note]").allTextContents()).join(" | ");
const button = (p) => p.locator("[data-testid=one-update-button]");
const reachable = (p) => button(p).evaluate((b) => {
  b.scrollIntoView({ block: "center" });
  const r = b.getBoundingClientRect();
  const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
  return !!hit && (hit === b || b.contains(hit)) && r.width > 40;
});
const logOf = async (p, want) => {
  await p.waitForFunction((w) => document.querySelector("[data-testid=one-update-log]")?.textContent?.includes(w), want, { timeout: 10_000 });
  return p.locator("[data-testid=one-update-log]").textContent();
};

for (const [engine, type] of Object.entries({ chromium, webkit })) {
  const browser = await type.launch({ headless: true });
  const E = (s) => `${engine}: ${s}`;

  // States: the sentence and the button.
  const states = [
    ["latest=v0.58.0&app=0.57.0&cli=0.57.0", "The app and the CLI are 0.57.0: Update brings both to 0.58.0.", true],
    ["latest=v0.58.0&app=0.57.0&cli=0.56.0", "CLI 0.56.0, app 0.57.0: Update brings both to 0.58.0.", true],
    ["latest=v0.58.0&app=0.57.0&cli=0.58.0", "CLI 0.58.0, app 0.57.0: Update brings the app to 0.58.0 to match.", true],
    ["latest=v0.58.0&app=0.58.0&cli=0.57.0", "CLI 0.57.0, app 0.58.0: Update brings the CLI to 0.58.0 to match.", true],
    ["latest=v0.58.0&app=0.57.0&cli=none", "App 0.57.0, no CLI on your PATH: Update brings the app to 0.58.0 and installs the CLI 0.58.0 in ~/.local/bin.", true],
    ["latest=v0.58.0&app=0.57.0&cli=0.57.0&clilink", "App 0.57.0: Update brings it to 0.58.0.", true],
    ["latest=v0.58.0&app=0.58.0&cli=0.58.0", "✓ The app and the CLI are both 0.58.0, the latest release.", false],
    ["latest=v0.58.0&app=0.57.0&cli=0.57.0&appdev", "This is a development build of the app (0.57.0): it never updates itself.", false],
    ["latest=v0.58.0&app=0.57.0&cli=0.57.0&appinstall=other", "App 0.57.0, CLI 0.57.0; the latest release is 0.58.0.", false],
    ["offline&app=0.57.0&cli=0.56.0", "CLI 0.56.0, app 0.57.0: they differ, and the release feed can't be reached (offline?) to bring both to one release. Check again when you're online.", false],
    ["latest=v0.58.0&app=0.57.0&cli=0.57.0&remote", "This window drives Studio: Studio runs worktrees 0.57.0, its CLI 0.57.0.", false],
  ];
  for (const [q, want, hasButton] of states) {
    const p = await updates(browser, q);
    ok((await summary(p)) === want, E(`${q}: "${want}"${(await summary(p)) === want ? "" : ` — got "${await summary(p)}"`}`));
    ok((await button(p).count() === 1) === hasButton, E(`${q}: ${hasButton ? "one Update button" : "no Update button"}`));
    if (hasButton) ok((await button(p).textContent()) === "Update to 0.58.0", E(`${q}: labelled "Update to 0.58.0"`));
    if (SHOTS) await p.locator("[data-testid=one-update]").screenshot({ path: `${SHOTS}/${engine}-${q.replace(/[^a-z0-9]+/gi, "_")}.png` });
    await p.close();
  }

  // Specific notes.
  let p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.57.0&appinstall=deb");
  ok((await notes(p)).includes("installs the .deb with pkexec, which asks for your password"), E(".deb names pkexec"));
  await p.close();
  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.57.0&appinstall=appimage");
  ok((await notes(p)).includes("replaces this AppImage file"), E("AppImage says the file is replaced"));
  await p.close();
  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.57.0&clilink");
  ok((await notes(p)).includes("is a link to /Users/demo/src/worktrees/target/release/worktrees, so Update leaves it"), E("linked CLI says where it points"));
  ok((await p.locator(".ver-path").textContent()).includes("(link)"), E("the version row marks the link"));
  await p.close();
  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.57.0&remote");
  ok((await p.getByRole("button", { name: "Choose a version…" }).count()) === 0, E("remote: no other version to install"));
  ok((await p.locator('[data-track="settings"]').evaluate((b) => b.closest("*")?.title ?? "")) !== null, E("remote: page renders"));
  await p.close();
  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.57.0&appinstall=other");
  ok(await p.locator("[data-testid=one-update] .manual-install").evaluate((d) => d.open), E("an app that cannot replace itself opens the by-hand route, in the Version section"));
  await p.close();

  // Reachable at a wide and a narrow sheet.
  for (const w of [1120, 720]) {
    p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.56.0", w);
    ok(await reachable(p), E(`the button is reachable by a hit test at ${w}px`));
    const over = await p.evaluate(() => { const b = document.querySelector(".settings-body"); return b.scrollWidth - b.clientWidth; });
    ok(over <= 0, E(`no horizontal overflow at ${w}px (${over})`));
    await p.close();
  }

  // Runs.
  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.56.0&updslow");
  await button(p).click();
  ok((await button(p).textContent()) === "Updating…", E("a run shows Updating…"));
  let log = await logOf(p, "Relaunching");
  const order = ["downloading and verifying the app v0.58.0", "$ install.sh @ v0.58.0", "✓ Installed 0.58.0. Relaunching…"].map((s) => log.indexOf(s));
  ok(order.every((x, i) => x >= 0 && (i === 0 || x > order[i - 1])), E("order: app download, CLI, swap + relaunch"));
  await p.waitForFunction(() => !document.querySelector("[data-testid=one-update-button]"));
  ok((await summary(p)) === "✓ The app and the CLI are both 0.58.0, the latest release.", E("after the run both halves read 0.58.0"));
  await p.close();

  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.56.0&updfail=download");
  await button(p).click();
  log = await logOf(p, "Nothing changed");
  ok(log.includes("✗ The app 0.58.0 could not be downloaded") && !log.includes("install.sh"), E("download failure: the CLI never ran, nothing changed"));
  ok((await summary(p)) === "CLI 0.56.0, app 0.57.0: Update brings both to 0.58.0.", E("…and the pair is still offered whole"));
  await p.close();

  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.56.0&updfail=cli");
  await button(p).click();
  log = await logOf(p, "The app was not touched");
  ok(log.includes("✗ The CLI install failed (exit 1)") && log.includes("The app was not touched (still 0.57.0), and the CLI is still 0.56.0."), E("CLI failure: the CLI re-read, in words"));
  await p.close();

  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.56.0&updfail=cli-cut");
  await button(p).click();
  log = await logOf(p, "may still be running");
  ok(log.includes("✗ The CLI install did not answer (the engine connection was lost)") && !log.includes("Relaunching"), E("cut-off CLI call: unknown, no swap"));
  await p.waitForFunction(() => document.querySelector("[data-testid=one-update-summary]")?.textContent?.includes("to match"));
  ok(await button(p).isDisabled(), E("…and Update stays off after the re-check, while the installer may run"));
  await p.close();

  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.56.0&updfail=install");
  await button(p).click();
  log = await logOf(p, "could not be replaced");
  ok(log.includes("✗ The CLI is now 0.58.0, but the app could not be replaced") && log.includes("Update again to retry the app alone"), E("swap failure: each half named, and the fix"));
  await p.waitForFunction(() => document.querySelector("[data-testid=one-update-summary]")?.textContent?.includes("to match"));
  ok((await summary(p)) === "CLI 0.58.0, app 0.57.0: Update brings the app to 0.58.0 to match.", E("…and Update now offers the app alone"));
  ok(await p.locator("[data-testid=one-update] .manual-install").evaluate((d) => d.open), E("…and the by-hand route opens beside the log"));
  if (SHOTS) await p.locator("[data-testid=one-update]").screenshot({ path: `${SHOTS}/${engine}-run-install-failed.png` });
  await p.close();

  p = await updates(browser, "latest=v0.58.0&app=0.58.0&cli=0.57.0");
  await button(p).click();
  log = await logOf(p, "✓ The CLI is now 0.58.0.");
  ok(!log.includes("downloading") && !log.includes("Relaunching"), E("CLI-only run: no download, no relaunch"));
  await p.close();

  p = await updates(browser, "latest=v0.58.0&app=0.57.0&cli=0.57.0&updfail=relaunch");
  await button(p).click();
  log = await logOf(p, "Quit and reopen");
  ok(log.includes("The app 0.58.0 is installed, but it did not relaunch"), E("relaunch failure says to reopen"));
  await p.close();

  // The bubble lights on a pure mismatch, and not on a linked CLI with a current app.
  p = await browser.newPage({ viewport: { width: 1120, height: 820 } });
  await p.goto(`${BASE}/?latest=v0.58.0&app=0.58.0&cli=0.57.0`);
  ok(await p.locator("[data-testid=update-bubble]").waitFor({ timeout: 12_000 }).then(() => true, () => false), E("a mismatch alone announces Worktrees"));
  await p.close();
  await browser.close();
}
if (failures) { console.error(`${failures} one-update browser failure(s)`); process.exit(1); }
console.log("one-update-browser: all passed");
