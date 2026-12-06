// Deterministic check of Settings → Updates' ONE Update (`oneupdate.ts`): for
// every state the page can be in, which halves the button moves, its label,
// and the words about both halves — plus the last line of a run for every
// way one can end. It evaluates the REAL module source, as
// harnessrestart-check.mjs does, so it tests the edit and not a paraphrase.
//
// Why it matters: the words are the whole safety story of a run that can stop
// between its halves. A case that offered the CLI past an app that cannot
// follow, or a remote window that offered to update anything, passes every
// other suite.
//
//   node app/scripts/oneupdate-check.mjs [path/to/oneupdate.ts]   exits non-zero on failure
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const SRC = process.argv[2] || fileURLToPath(new URL("../src/oneupdate.ts", import.meta.url));
const raw = fs.readFileSync(SRC, "utf8");
if (/^\s*import\s(?!type\b)/m.test(raw)) throw new Error(`${SRC}: must stay import-free (see header)`);
const js = (await transformWithEsbuild(raw, "oneupdate.ts", { loader: "ts", format: "esm" })).code;
const M = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

let failed = 0;
const ok = (cond, msg) => { if (!cond) { failed++; console.error("not ok", msg); } else console.log("ok  ", msg); };
const eq = (got, want, msg) => ok(JSON.stringify(got) === JSON.stringify(want), `${msg}${JSON.stringify(got) === JSON.stringify(want) ? "" : ` — got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`}`);

const mac = { version: "0.57.0", install: "macos", dev: false };
const base = { appVersion: "0.57.0", cliVersion: "0.57.0", cliPath: "/Users/d/.local/bin/worktrees", cliLink: null, latest: "v0.58.0", build: mac, remote: null };
const plan = (over) => M.oneUpdate({ ...base, ...over, build: over.build ?? { ...mac, version: over.appVersion ?? mac.version } });

// ── both behind, the same ──────────────────────────────────────────────────
let p = plan({});
eq(p.steps, ["cli", "app"], "both behind: both move");
eq(p.label, "Update to 0.58.0", "one button, named by the release");
eq(p.tag, "v0.58.0", "both at the SAME tag");
eq(p.summary, "The app and the CLI are 0.57.0: Update brings both to 0.58.0.", "both behind: the sentence");
ok(p.notes.some((n) => n.startsWith("Update downloads and verifies the app first, then installs the CLI, then replaces worktrees.app")), "the order is said");
ok(p.available && p.pinnable, "an update is available, and another version may be installed");

// ── mismatch ───────────────────────────────────────────────────────────────
p = plan({ cliVersion: "0.56.0" });
eq(p.summary, "CLI 0.56.0, app 0.57.0: Update brings both to 0.58.0.", "the brief's own example");
p = plan({ appVersion: "0.58.0", cliVersion: "0.56.0" });
eq(p.steps, ["cli"], "app current, CLI behind: only the CLI moves");
eq(p.summary, "CLI 0.56.0, app 0.58.0: Update brings the CLI to 0.58.0 to match.", "CLI-only sentence");
ok(p.notes.includes("Only the CLI is installed; the app keeps running."), "a CLI-only run does not relaunch");
p = plan({ cliVersion: "0.58.0" });
eq(p.steps, ["app"], "CLI newer than the app (and current): only the app moves");
eq(p.summary, "CLI 0.58.0, app 0.57.0: Update brings the app to 0.58.0 to match.", "app-only sentence");

// ── a half newer than the latest release ───────────────────────────────────
p = plan({ cliVersion: "0.59.0" });
eq(p.steps, ["app"], "a CLI past the latest release is never moved DOWN");
ok(p.notes.includes("CLI 0.59.0 is newer than the latest release, 0.58.0, so Update leaves it as is."), "…and it is named");
eq(p.summary, "App 0.57.0: Update brings it to 0.58.0.", "app-only sentence beside a CLI ahead");
p = plan({ appVersion: "0.59.0", cliVersion: "0.59.0" });
eq(p.steps, [], "both past the latest release: nothing moves");
ok(!p.available, "…and nothing is offered");

// ── up to date ─────────────────────────────────────────────────────────────
p = plan({ appVersion: "0.58.0", cliVersion: "0.58.0" });
eq([p.steps, p.label, p.available], [[], null, false], "both current: no button");
eq(p.summary, "✓ The app and the CLI are both 0.58.0, the latest release.", "up to date");

// ── no CLI on PATH ─────────────────────────────────────────────────────────
p = plan({ cliVersion: null, cliPath: null });
eq(p.steps, ["cli", "app"], "no CLI: Update installs it with the app");
eq(p.summary, "App 0.57.0, no CLI on your PATH: Update brings the app to 0.58.0 and installs the CLI 0.58.0 in ~/.local/bin.", "no CLI, app behind");
p = plan({ appVersion: "0.58.0", cliVersion: null, cliPath: null });
eq(p.steps, ["cli"], "no CLI, app current: installs the CLI alone");
eq(p.summary, "App 0.58.0, no CLI on your PATH: Update installs the CLI 0.58.0 in ~/.local/bin.", "no CLI, app current");

// ── a CLI installed by `make install` (a link into a clone) ────────────────
p = plan({ cliVersion: "0.57.0", cliLink: "/src/worktrees/target/release/worktrees" });
eq(p.steps, ["app"], "a linked CLI is the clone's: only the app moves");
eq(p.summary, "App 0.57.0: Update brings it to 0.58.0.", "linked: the sentence names the app alone");
ok(p.notes[0] === "The CLI at /Users/d/.local/bin/worktrees is a link to /src/worktrees/target/release/worktrees, a clone's make install, so Update leaves it: upgrade it there with git pull and make install.", "linked: says where and how");
p = plan({ appVersion: "0.58.0", cliVersion: "0.60.0", cliLink: "/src/wt" });
eq(p.steps, [], "linked CLI, current app: nothing to do");
eq(p.summary, "✓ The app is 0.58.0, the latest release.", "…and it says the app is current");
ok(!p.notes.some((n) => n.includes("newer than the latest")), "a linked CLI is the clone's, not 'ahead'");

// ── dev build ──────────────────────────────────────────────────────────────
p = plan({ build: { ...mac, dev: true } });
eq([p.steps, p.available, p.pinnable, p.manual], [[], false, false, true], "a dev build never updates itself, nor installs another version; the by-hand route is offered");
eq(p.summary, "This is a development build of the app (0.57.0): it never updates itself.", "dev: the sentence");

// ── Linux installs ─────────────────────────────────────────────────────────
p = plan({ build: { ...mac, install: "deb" } });
ok(p.notes.some((n) => n.includes("installs the .deb with pkexec, which asks for your password, and relaunches")), ".deb: pkexec is named");
p = plan({ build: { ...mac, install: "appimage" } });
ok(p.notes.some((n) => n.includes("replaces this AppImage file and relaunches")), "AppImage: the file is replaced");
p = plan({ build: { ...mac, install: "other" } });
eq([p.steps, p.manual, p.pinnable], [[], true, false], "an app the updater cannot replace blocks Update — the CLI never runs past it");
ok(p.notes.at(-1).includes("cannot replace itself, and Update will not move the CLI past it: install 0.58.0 by hand below."), "…and says how instead");
p = plan({ appVersion: "0.58.0", cliVersion: "0.57.0", build: { ...mac, version: "0.58.0", install: "other" } });
eq(p.steps, ["cli"], "…but a current such app still lets the CLI catch up");

// ── offline ────────────────────────────────────────────────────────────────
p = plan({ latest: null, cliVersion: "0.56.0" });
eq([p.steps, p.available], [[], false], "offline: no button");
eq(p.summary, "CLI 0.56.0, app 0.57.0: they differ, and the release feed can't be reached (offline?) to bring both to one release. Check again when you're online.", "offline mismatch");
p = plan({ latest: null });
eq(p.summary, "App and CLI 0.57.0. The release feed can't be reached (offline?), so there is no release to compare with.", "offline, same");

// ── a window driving a paired host ─────────────────────────────────────────
p = M.oneUpdate({ ...base, appVersion: "0.56.0", cliVersion: "0.56.0", remote: "Studio", build: mac });
eq([p.steps, p.label, p.available, p.pinnable], [[], null, false, false], "remote: updates neither the host nor this machine's app");
eq(p.summary, "This window drives Studio: Studio runs worktrees 0.56.0, its CLI 0.56.0.", "remote: the host's versions, as the host's");
ok(p.notes[0].includes("open worktrees on Studio to update it there, and update this computer's app (0.57.0) from a window that drives this computer. This window updates neither."), "remote: where each is updated");

// ── not the desktop app; not known yet ─────────────────────────────────────
p = M.oneUpdate({ ...base, build: "absent" });
eq([p.steps, p.pinnable], [[], false], "a page outside the desktop app offers nothing");
p = M.oneUpdate({ ...base, build: null });
ok(!p.pinnable, "until the shim answers, no other version may be installed");

// ── how a run ends ─────────────────────────────────────────────────────────
eq(M.RUN_ORDER, ["app-download", "cli", "app-install", "relaunch"], "the order: download, CLI, swap, relaunch");
const R = (end, cli = "0.56.0") => M.runLine(end, "v0.58.0", "0.57.0", cli);
eq(R({ kind: "download-failed", error: "timed out" }), "✗ The app 0.58.0 could not be downloaded: timed out. Nothing changed: the app is still 0.57.0 and the CLI still 0.56.0.", "download failed: nothing changed");
eq(R({ kind: "cli-failed", code: 1 }), "✗ The CLI install failed (exit 1); its output is above. Nothing changed: the app is still 0.57.0 and the CLI still 0.56.0.", "CLI failed: nothing changed");
eq(R({ kind: "cli-failed", code: null }, null), "✗ The CLI install failed; its output is above. Nothing changed: the app is still 0.57.0, and no CLI was installed.", "CLI failed with no CLI before");
eq(R({ kind: "install-failed", error: "Permission denied", cliMoved: true }), "✗ The CLI is now 0.58.0, but the app could not be replaced: Permission denied. The app is still 0.57.0. Update again to retry the app alone, or install it by hand below.", "swap failed after the CLI: each half named, and the fix");
eq(R({ kind: "install-failed", error: "cancelled", cliMoved: false }), "✗ The app could not be replaced: cancelled. Nothing changed: the app is still 0.57.0 and the CLI still 0.56.0.", "swap failed alone");
eq(R({ kind: "relaunch-failed", error: "x" }), "The app 0.58.0 is installed, but it did not relaunch (x). Quit and reopen worktrees to run it.", "relaunch failed");
eq(R({ kind: "cli-done" }), "✓ The CLI is now 0.58.0.", "CLI-only done");
// After a split, Update offers the app alone, at the same tag.
p = plan({ cliVersion: "0.58.0" });
eq([p.steps, p.tag], [["app"], "v0.58.0"], "the retry after a split is the app alone");

if (failed) { console.error(`\n${failed} failed`); process.exit(1); }
console.log("\nall ok");
