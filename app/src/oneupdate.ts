// Settings → Updates' ONE Update (the owner's ask of 2026-12-06): the CLI and
// the app are one product, so the page offers a single "Update to x.y.z" that
// brings both halves to the SAME release tag, and says in words what each half
// is and what the button will do with it. This module is the whole decision
// (which halves move, the button, every sentence); `pages/updates.tsx` only
// renders it and runs the steps, and `oneupdate-check.mjs` evaluates THIS
// source for every case. Import-free on purpose: the check loads it as a
// `data:` module.
//
// The rules:
//   - A half moves only UP, to `latest`. A half newer than the latest release
//     (a clone's build, a release the feed has not caught up with) is left
//     alone and named.
//   - A mismatch is reason enough: a half already at `latest` stays, and the
//     other is brought to it.
//   - No CLI on PATH counts as a half to install (install.sh's default dir).
//   - A CLI that is a LINK (`make install` from a clone) is the clone's:
//     install.sh refuses to replace it, so Update leaves it and moves the app.
//   - A build that is not an installed release (devguard.rs) never updates
//     itself, and an app the updater cannot replace (Linux, neither AppImage
//     nor .deb) blocks the whole Update when it must move, rather than leave
//     the CLI newer than the app.
//   - A window driving a paired host updates NEITHER the host (its CLI
//     installer is a console row, and the host's versions are not this
//     machine's) nor this machine's app (the numbers it would act on are the
//     host's). It says where each is updated.
//
// The ORDER (`RUN_ORDER`) is: download and verify the app bundle at the tag,
// changing nothing on disk; then the CLI's installer; then swap the app in and
// relaunch. A failed download or a failed CLI install leaves both halves as
// they were. Only the swap, the last and local step, can fail with the CLI
// already moved, and then the page says so and Update offers the app alone.

export type AppInstall = "macos" | "appimage" | "deb" | "other";
/** The shim's `app_build`: this app's own version and how it was installed. */
export type AppBuild = { version: string; install: AppInstall; dev: boolean };
export type Half = "cli" | "app";

export type OneUpdateIn = {
  /** `check_update.app_version`: the version of the engine the window drives. */
  appVersion: string | null;
  cliVersion: string | null;
  cliPath: string | null;
  /** Where the CLI links to, when it is a link (`check_update.cli_link`). */
  cliLink: string | null;
  /** Release tag, "vX.Y.Z"; null when the feed could not be reached. */
  latest: string | null;
  /** null: not known yet. "absent": no shim, so not the desktop app at all. */
  build: AppBuild | null | "absent";
  /** The paired host this window drives, or null for this machine's engine. */
  remote: string | null;
};

export type OneUpdate = {
  /** The tag Update installs, or null when there is no button. */
  tag: string | null;
  /** The halves Update moves. Empty: no button. */
  steps: Half[];
  label: string | null;
  /** The one sentence about both halves. */
  summary: string;
  /** Why a half is left, and how Update goes about it. */
  notes: string[];
  /** Lights the "update available" tag, the badge and the bubble. */
  available: boolean;
  /** The by-hand route is the way forward: open it. */
  manual: boolean;
  /** This window may install a release over this app at all ("Install another
   *  version"): not a window driving a paired host, not a page outside the
   *  desktop app, not a dev build, not an app the updater cannot replace. */
  pinnable: boolean;
};

/** The order a run takes, by step. See the header. */
export const RUN_ORDER = ["app-download", "cli", "app-install", "relaunch"] as const;
export type RunStep = (typeof RUN_ORDER)[number];

const bare = (v: string) => v.replace(/^v/, "");

/** Compare dotted versions; an unparseable side sorts as equal. */
export function cmpVersion(a: string, b: string): number {
  const p = (t: string) => bare(t).split(/[.-]/).slice(0, 3).map(Number);
  const [x, y] = [p(a), p(b)];
  if (x.length < 3 || y.length < 3 || [...x, ...y].some(Number.isNaN)) return 0;
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

const none = (summary: string, notes: string[] = [], manual = false, pinnable = false): OneUpdate =>
  ({ tag: null, steps: [], label: null, summary, notes, available: false, manual, pinnable });

export function oneUpdate(i: OneUpdateIn): OneUpdate {
  const local = i.build && i.build !== "absent" ? i.build : null;
  const app = i.appVersion ?? local?.version ?? null;
  const cli = i.cliVersion;
  // A paired host with no name is still a paired host: `!== null`, never truthiness.
  if (i.remote !== null) {
    const name = i.remote || "the paired host";
    const host = `${name} runs Riverpup ${app ?? "(unknown)"}${cli ? `, its CLI ${cli}` : ""}`;
    return none(`This window drives ${name}: ${host}.`, [
      `Updates are made where each app runs: open Riverpup on ${name} to update it there, and update this computer's app${local ? ` (${local.version})` : ""} from a window that drives this computer. This window updates neither.`,
    ]);
  }
  if (!app || i.build === null) return none("Reading the installed versions…");
  // Known only once the shim answered; a Linux app neither AppImage nor .deb
  // cannot replace itself at any version.
  const pinnable = !!local && !local.dev && local.install !== "other";
  if (i.build === "absent") {
    return none(`App ${app}, ${cli ? `CLI ${cli}` : "no CLI on your PATH"}.`, ["This page is not running in the desktop app, so it cannot update it."]);
  }
  if (local?.dev) {
    return none(`This is a development build of the app (${local.version}): it never updates itself.`, [
      "Rebuild it from its clone (make install-app), or install a release by hand below.",
    ], true);
  }
  if (!i.latest) {
    const sum = !cli
      ? `App ${app}, no CLI on your PATH, and the release feed can't be reached (offline?), so nothing can be installed now.`
      : cmpVersion(cli, app) !== 0 && i.cliLink
        ? `CLI ${cli} (a link to ${i.cliLink}), app ${app}. The release feed can't be reached (offline?), so there is no release to compare with.`
      : cmpVersion(cli, app) !== 0
        ? `CLI ${cli}, app ${app}: they differ, and the release feed can't be reached (offline?) to bring both to one release. Check again when you're online.`
        : `App and CLI ${app}. The release feed can't be reached (offline?), so there is no release to compare with.`;
    return none(sum, [], false, pinnable);
  }
  const L = bare(i.latest);
  const linked = !!(cli && i.cliLink);
  const appMove = cmpVersion(L, app) > 0;
  const appAhead = cmpVersion(app, L) > 0;
  const cliMove = !linked && (!cli || cmpVersion(L, cli) > 0);
  const cliAhead = !!cli && !linked && cmpVersion(cli, L) > 0;

  const notes: string[] = [];
  if (linked) {
    notes.push(`The CLI at ${i.cliPath ?? "its path"} is a link to ${i.cliLink}, so Update leaves it: upgrade it where it points (a clone's make install: git pull, then make install).`);
  }
  if (cliAhead) notes.push(`CLI ${cli} is newer than the latest release, ${L}, so Update leaves it as is.`);
  if (appAhead) notes.push(`The app ${app} is newer than the latest release, ${L}, so Update leaves it as is.`);

  if (appMove && local && local.install === "other") {
    return none(`App ${app}, ${cli ? `CLI ${cli}` : "no CLI on your PATH"}; the latest release is ${L}.`, [
      ...notes,
      `This app was not installed from an AppImage or a .deb, so it cannot replace itself, and Update will not move the CLI past it: install ${L} by hand below.`,
    ], true);
  }

  const steps: Half[] = [];
  if (cliMove) steps.push("cli");
  if (appMove) steps.push("app");
  const where = " in ~/.local/bin";

  let summary: string;
  if (!steps.length) {
    summary = cli && !linked && cmpVersion(cli, app) === 0 && !appAhead
      ? `✓ The app and the CLI are both ${app}, the latest release.`
      : !appAhead && !cliAhead
        ? `✓ The app is ${app}, the latest release.`
        : `App ${app}, CLI ${cli}: nothing to update to; the latest release is ${L}.`;
    return none(summary, notes, false, pinnable);
  }
  if (cliMove && appMove) {
    summary = !cli
      ? `App ${app}, no CLI on your PATH: Update brings the app to ${L} and installs the CLI ${L}${where}.`
      : cmpVersion(cli, app) === 0
        ? `The app and the CLI are ${app}: Update brings both to ${L}.`
        : `CLI ${cli}, app ${app}: Update brings both to ${L}.`;
  } else if (appMove) {
    summary = cli && !linked && !cliAhead
      ? `CLI ${cli}, app ${app}: Update brings the app to ${L} to match.`
      : `App ${app}: Update brings it to ${L}.`;
  } else {
    summary = !cli
      ? `App ${app}, no CLI on your PATH: Update installs the CLI ${L}${where}.`
      : appAhead
        ? `CLI ${cli}: Update brings it to ${L}.`
        : `CLI ${cli}, app ${app}: Update brings the CLI to ${L} to match.`;
  }

  if (appMove) {
    const swap = local?.install === "appimage" ? "replaces this AppImage file"
      : local?.install === "deb" ? "installs the .deb with pkexec, which asks for your password,"
      : "replaces the app bundle";
    notes.push(cliMove
      ? `Update downloads and verifies the app first, then installs the CLI, then ${swap} and relaunches. If the download fails, nothing changes; if the CLI fails, the app is not touched.`
      : `Update downloads and verifies the app, then ${swap} and relaunches.`);
  } else {
    notes.push("Only the CLI is installed; the app keeps running.");
  }
  return { tag: i.latest, steps, label: `Update to ${L}`, summary, notes, available: true, manual: false, pinnable };
}

/** The releases this app can put in its own place. A .deb of Riverpup's cannot
 *  take one from before 1.0: that package is called `worktrees`, the two
 *  conflict, and the updater's `dpkg -i` refuses it. README, Going back. */
export function installable<R extends { tag: string }>(releases: R[], install: string | null): R[] {
  return install === "deb" ? releases.filter((r) => !r.tag.startsWith("v0.")) : releases;
}

/** How a run ended, as the page reports it. */
export type RunEnd =
  | { kind: "download-failed"; error: string }
  /** The CLI step failed. `now` is the CLI's version RE-READ after it
   *  (`null`: none on PATH; `undefined`: it could not be read), never assumed;
   *  `running` means the call was cut off and the installer may still run. */
  | { kind: "cli-failed"; code: number | null; error?: string; now?: string | null; running?: boolean }
  | { kind: "install-failed"; error: string; cliMoved: boolean }
  | { kind: "relaunch-failed"; error: string }
  | { kind: "relaunching" }
  | { kind: "cli-done" };

/** The installer's own time limit, in seconds: `run_installer`'s fetch and run
 *  deadlines in crates/worktrees-api/src/status.rs (150 + 600; the check holds
 *  the two numbers to that file). A cut-off CLI call keeps Update off this
 *  long, because the installer may still be replacing the CLI. */
export const INSTALLER_LIMIT_S = 150 + 600;

/** Words in every error `update_cli` itself returns (status.rs; the check holds
 *  each of its error strings to one of these). Each is returned before the
 *  installer runs or after it has ended (its deadline kills it), so such an
 *  error means no installer is left running. Any OTHER rejection is the
 *  connection's, and then it may be. */
export const CLI_ERRORS = [
  "suspicious tag",
  "is not a published release",
  "could not re-verify the release list",
  "installer download failed",
  "could not stage the installer",
  "installer run failed",
];

/** The last line of a run's log: what each half IS now, in words. `app` and
 *  `cli` are the versions before the run. */
export function runLine(end: RunEnd, tag: string, app: string, cli: string | null): string {
  const L = bare(tag);
  const both = `the app is still ${app}${cli ? ` and the CLI still ${cli}` : ", and no CLI was installed"}`;
  switch (end.kind) {
    case "download-failed":
      return `✗ The app ${L} could not be downloaded: ${end.error}. Nothing changed: ${both}.`;
    case "cli-failed": {
      if (end.running) {
        const mins = Math.ceil(INSTALLER_LIMIT_S / 60);
        return `✗ The CLI install did not answer (${end.error}), and its installer may still be running, so the CLI's version is unknown until it ends. The app was not touched (still ${app}). Update stays off for ${mins} minutes, the installer's limit; then check for updates.`;
      }
      const head = end.error
        ? `✗ The CLI install failed: ${end.error}.`
        : `✗ The CLI install failed${end.code === null ? "" : ` (exit ${end.code})`}; its output is above.`;
      const now = end.now;
      const cliNow =
        now === undefined ? "the CLI's version could not be read"
        : now === null ? (cli ? "no CLI is found on your PATH now" : "no CLI is installed")
        : bare(now) === cli ? `the CLI is still ${cli}`
        : bare(now) === L ? `the CLI now reports ${L}: Update again to bring the app to it`
        : `the CLI now reports ${bare(now)}`;
      return `${head} The app was not touched (still ${app}), and ${cliNow}.`;
    }
    case "install-failed":
      return end.cliMoved
        ? `✗ The CLI is now ${L}, but the app could not be replaced: ${end.error}. The app is still ${app}. Update again to retry the app alone, or install it by hand below.`
        : `✗ The app could not be replaced: ${end.error}. Nothing changed: ${both}.`;
    case "relaunch-failed":
      return `The app ${L} is installed, but it did not relaunch (${end.error}). Quit and reopen Riverpup to run it.`;
    case "relaunching":
      return `✓ Installed ${L}. Relaunching…`;
    case "cli-done":
      return `✓ The CLI is now ${L}.`;
  }
}

/** What a run does, handed in by the page (`useUpdateRuns`) so this module
 *  stays import-free and the check can drive the REAL run with fakes. */
export type RunDeps = {
  /** `install_app_version {step: "download"}`: download and verify. */
  download(): Promise<unknown>;
  /** `update_cli {tag}`. */
  cli(): Promise<{ ok: boolean; code: number; output: string }>;
  /** The CLI's version now (`check_update.cli_version`); rejects if unread. */
  readCli(): Promise<string | null>;
  /** `install_app_version {step: "install"}`: swap the verified bundle in. */
  install(): Promise<unknown>;
  relaunch(): Promise<unknown>;
  say(line: string): void;
  /** An error worth a serve.log line. */
  logError(msg: string): void;
};
export type RunResult = { failed: boolean; holdMs: number };

/** The ONE run, for Update and "Install another version" alike, step by step
 *  in `RUN_ORDER`. Returns whether it failed and how long Update must stay off
 *  (a cut-off CLI call: the installer may still be running). */
export async function runUpdate(tag: string, halves: Half[], app: string, cli: string | null, d: RunDeps): Promise<RunResult> {
  const failed = (line: string, holdMs = 0): RunResult => { d.say(line); return { failed: true, holdMs }; };
  const wants = (s: RunStep) => halves.includes(s === "cli" ? "cli" : "app");
  for (const step of RUN_ORDER) {
    if (!wants(step)) continue;
    switch (step) {
      case "app-download":
        d.say(`downloading and verifying the app ${tag}…`);
        try {
          await d.download();
        } catch (e) {
          d.logError(`update ${tag}: app download failed: ${String(e)}`);
          return failed(runLine({ kind: "download-failed", error: String(e) }, tag, app, cli));
        }
        break;
      case "cli": {
        d.say(`$ install.sh @ ${tag}`);
        let end: RunEnd | null = null;
        try {
          const r = await d.cli();
          d.say(r.output);
          if (!r.ok) end = { kind: "cli-failed", code: r.code };
        } catch (e) {
          const error = String(e);
          d.say(`✗ ${error}`);
          end = { kind: "cli-failed", code: null, error, running: !CLI_ERRORS.some((w) => error.includes(w)) };
        }
        if (end?.kind === "cli-failed") {
          if (end.running) {
            d.logError(`update ${tag}: the CLI install was cut off: ${end.error}`);
            return failed(runLine(end, tag, app, cli), INSTALLER_LIMIT_S * 1000);
          }
          let now: string | null | undefined;
          try { now = await d.readCli(); } catch { now = undefined; }
          return failed(runLine({ ...end, now }, tag, app, cli));
        }
        if (!halves.includes("app")) {
          d.say(runLine({ kind: "cli-done" }, tag, app, cli));
          return { failed: false, holdMs: 0 };
        }
        break;
      }
      case "app-install":
        try {
          await d.install();
        } catch (e) {
          d.logError(`update ${tag}: app install failed: ${String(e)}`);
          return failed(runLine({ kind: "install-failed", error: String(e), cliMoved: halves.includes("cli") }, tag, app, cli));
        }
        break;
      case "relaunch":
        d.say(runLine({ kind: "relaunching" }, tag, app, cli));
        try {
          await d.relaunch();
        } catch (e) {
          d.say(runLine({ kind: "relaunch-failed", error: String(e) }, tag, app, cli));
        }
        break;
    }
  }
  return { failed: false, holdMs: 0 };
}
