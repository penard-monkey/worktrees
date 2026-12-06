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
  if (i.remote) {
    const host = `${i.remote} runs worktrees ${app ?? "(unknown)"}${cli ? `, its CLI ${cli}` : ""}`;
    return none(`This window drives ${i.remote}: ${host}.`, [
      `Updates are made where each app runs: open worktrees on ${i.remote} to update it there, and update this computer's app${local ? ` (${local.version})` : ""} from a window that drives this computer. This window updates neither.`,
    ]);
  }
  if (!app) return none("Reading the installed versions…");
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
    notes.push(`The CLI at ${i.cliPath ?? "its path"} is a link to ${i.cliLink}, a clone's make install, so Update leaves it: upgrade it there with git pull and make install.`);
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
      : "replaces worktrees.app";
    notes.push(cliMove
      ? `Update downloads and verifies the app first, then installs the CLI, then ${swap} and relaunches. If the download or the CLI fails, nothing changes.`
      : `Update downloads and verifies the app, then ${swap} and relaunches.`);
  } else {
    notes.push("Only the CLI is installed; the app keeps running.");
  }
  return { tag: i.latest, steps, label: `Update to ${L}`, summary, notes, available: true, manual: false, pinnable };
}

/** How a run ended, as the page reports it. */
export type RunEnd =
  | { kind: "download-failed"; error: string }
  | { kind: "cli-failed"; code: number | null }
  | { kind: "install-failed"; error: string; cliMoved: boolean }
  | { kind: "relaunch-failed"; error: string }
  | { kind: "relaunching" }
  | { kind: "cli-done" };

/** The last line of a run's log: what each half IS now, in words. `app` and
 *  `cli` are the versions before the run. */
export function runLine(end: RunEnd, tag: string, app: string, cli: string | null): string {
  const L = bare(tag);
  const both = `the app is still ${app}${cli ? ` and the CLI still ${cli}` : ", and no CLI was installed"}`;
  switch (end.kind) {
    case "download-failed":
      return `✗ The app ${L} could not be downloaded: ${end.error}. Nothing changed: ${both}.`;
    case "cli-failed":
      return `✗ The CLI install failed${end.code === null ? "" : ` (exit ${end.code})`}; its output is above. Nothing changed: ${both}.`;
    case "install-failed":
      return end.cliMoved
        ? `✗ The CLI is now ${L}, but the app could not be replaced: ${end.error}. The app is still ${app}. Update again to retry the app alone, or install it by hand below.`
        : `✗ The app could not be replaced: ${end.error}. Nothing changed: ${both}.`;
    case "relaunch-failed":
      return `The app ${L} is installed, but it did not relaunch (${end.error}). Quit and reopen worktrees to run it.`;
    case "relaunching":
      return `✓ Installed ${L}. Relaunching…`;
    case "cli-done":
      return `✓ The CLI is now ${L}.`;
  }
}
