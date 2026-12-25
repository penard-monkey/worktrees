// A build that is not an installed release never acts as the real app
// (src-tauri/src/devguard.rs, 2026-12-03: a stale debug build on the default
// tmux server had every lane's real session closed in it). The rule itself is
// unit-tested in Rust; this holds the pieces around it that no Rust test sees:
//
//   1. run() decides BEFORE the Builder, and a refusal returns before the app
//      it would build (and its `engine_connect`) exists.
//   2. sandbox.sh gives the sandbox its own tmux server: TMUX unset and a
//      private TMUX_TMPDIR before the app is exec'd, and every tmux call it
//      makes itself names the sandbox's socket, never the server a bare
//      `tmux` reaches.
//   3. Every window's entry point mounts the DEV marker, and the real
//      devmarker.ts draws it (evaluated under a DOM stub), names the tmux
//      server, and draws nothing for a release.
//
//   node app/scripts/devguard-check.mjs   exits non-zero on failure
import fs from "node:fs";
import { transformWithEsbuild } from "vite";

const read = (rel) => fs.readFileSync(new URL(`../${rel}`, import.meta.url), "utf8");
let failed = 0;
const ok = (m) => console.log(`ok   ${m}`);
const fail = (m) => { failed++; console.log(`not ok ${m}`); };
const check = (cond, m) => (cond ? ok(m) : fail(m));

// ── 1. the decision comes first ──────────────────────────────────────────────
{
  const lib = read("src-tauri/src/lib.rs");
  const run = lib.slice(lib.indexOf("pub fn run()"));
  const decide = run.indexOf("devguard::decide(");
  const builder = run.indexOf("winmenu::install(tauri::Builder");
  check(decide > 0 && builder > decide, "run() asks devguard::decide before it builds the app");
  const refuse = run.slice(run.indexOf("devguard::Verdict::Refuse"), builder);
  check(/refuse\(context, text\);\s*return;/.test(refuse), "a refusal shows its dialog and returns before the app is built");
  check(/dev_build/.test(lib.slice(lib.indexOf("generate_handler!"))), "the shim registers dev_build");
  // Nothing but these may run before the decision: anything else could be a
  // tmux or engine call made before a build is known to be allowed one.
  const before = run.slice(run.indexOf("{") + 1, decide)
    .split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("//"));
  const allowed = [
    // One macOS set-up of this process (`tzset`), which must be over before
    // there is a second thread. It reaches no tmux and no engine.
    /^worktrees_core::proc::before_fork\(\);$/,
    /^let context = tauri::generate_context!\(\);$/,
    /^let _ = IDENT\.set\(context\.config\(\)\.identifier\.clone\(\)\);$/,
    /^worktrees_api::host::boot\(std::sync::Arc::new\(AppLog\)\);$/,
    /^let facts = devguard::Facts::current\(ident\(\)\);$/,
    /^match$/,
  ];
  const extra = before.filter((l) => !allowed.some((re) => re.test(l)));
  check(before.length >= 4 && extra.length === 0, `run() does nothing before the decision but read its config, boot the log and gather the facts${extra.length ? ` (also: ${extra.join(" | ")})` : ""}`);
  check(before[0] === "worktrees_core::proc::before_fork();", "run() does its set-up for a fork first, while it is the only thread");
  // ...and host::boot itself reaches no tmux and no engine.
  const host = fs.readFileSync(new URL("../../crates/worktrees-api/src/host.rs", import.meta.url), "utf8");
  const boot = host.slice(host.indexOf("pub fn boot("), host.indexOf("\n}\n", host.indexOf("pub fn boot(")));
  const reach = boot.split("\n").filter((l) => !/^\s*\/\//.test(l) && /tmux|engine|serve|spawn|Command|start\(/.test(l));
  check(boot.length > 0 && reach.length === 0, `host::boot reaches no tmux and no engine${reach.length ? ` (${reach.map((l) => l.trim()).join(" | ")})` : ""}`);
}

// ── 2. the sandbox's own tmux server ─────────────────────────────────────────
{
  const sh = read("scripts/sandbox.sh");
  const code = sh.split("\n").filter((l) => !/^\s*#/.test(l));
  const exec = code.findIndex((l) => /exec \.\/node_modules\/\.bin\/tauri dev/.test(l));
  const unset = code.findIndex((l) => /^\s*unset TMUX\s*$/.test(l));
  const tmpdir = code.findIndex((l) => /^\s*export TMUX_TMPDIR="\$TMUX_DIR"/.test(l));
  check(exec > 0 && unset >= 0 && unset < exec && tmpdir >= 0 && tmpdir < exec, "sandbox.sh unsets TMUX and exports its own TMUX_TMPDIR before it execs the app");
  // A tmux the script RUNS (not one it prints for the user to run).
  const runsTmux = (l) => /(^|[\s$(|;&])tmux\s/.test(l) && !/^\s*echo\b/.test(l) && !/^\s*(export|unset)\b/.test(l);
  const runs = code.filter(runsTmux);
  const bare = runs.filter((l) => !/env -u TMUX tmux -S "\$SOCK"/.test(l));
  check(bare.length === 0, `every tmux sandbox.sh runs names the sandbox's socket${bare.length ? ` (bare: ${bare.map((l) => l.trim()).join(" | ")})` : ""}`);
  // Outside --clean, nothing that can reach tmux (a tmux, the branch's
  // worktrees, the app) runs before the environment is the sandbox's own.
  const cleanEnd = code.findIndex((l, i) => i > code.findIndex((x) => /if \[ "\$MODE" = clean \]/.test(x)) && /^fi\s*$/.test(l));
  const reaches = code.findIndex((l, i) => i > cleanEnd && (runsTmux(l) || (/"\$BIN"|tauri dev/.test(l) && !/^\s*export\b/.test(l))));
  check(cleanEnd > 0 && reaches > 0 && unset < reaches && tmpdir < reaches && unset > cleanEnd,
    `outside --clean, TMUX is unset and TMUX_TMPDIR set before the first thing that can reach tmux (${(code[reaches] ?? "?").trim()})`);
  // `make dev-app` is the sandbox; a bare `tauri dev` there is the real app.
  const mk = fs.readFileSync(new URL("../../Makefile", import.meta.url), "utf8");
  const recipe = (/^dev-app:\n((?:\t.*\n|\s*\n)*)/m.exec(mk)?.[1] ?? "").split("\n").filter((l) => !/^\s*@?#/.test(l));
  check(recipe.some((l) => /app\/scripts\/sandbox\.sh --app/.test(l)) && !recipe.some((l) => /tauri dev/.test(l)), "make dev-app runs the app through sandbox.sh --app, never a bare tauri dev");
  const dir = /^TMUX_DIR="([^"]+)"/m.exec(sh)?.[1];
  // The longest a socket can be: /private + dir with a 12-char slug + /tmux-<uid>/default.
  const sock = dir && `/private${dir.replace("$(id -u)", "4294967295").replace("$SLUG", "x".repeat(12))}/tmux-4294967295/default`;
  check(sock && sock.length <= 104, `the sandbox's socket path fits macOS's 104 bytes (${sock?.length ?? "?"}: ${sock})`);
  // A branch whose slug comes out empty: --clean must remove ITS sandbox, not
  // the folder holding every branch's. Run the real script in a scratch repo
  // with a scratch HOME and a tmux on PATH that only records its arguments.
  const { execFileSync } = await import("node:child_process");
  const os = await import("node:os");
  const path = await import("node:path");
  const t = fs.mkdtempSync(path.join(os.tmpdir(), "wt-devguard-slug-"));
  try {
    fs.mkdirSync(path.join(t, "repo/app/scripts"), { recursive: true });
    fs.copyFileSync(new URL("./sandbox.sh", import.meta.url), path.join(t, "repo/app/scripts/sandbox.sh"));
    const git = (...a) => execFileSync("git", ["-C", path.join(t, "repo"), ...a], { stdio: "ignore" });
    git("init", "-q");
    git("-c", "user.email=s@s", "-c", "user.name=s", "commit", "-q", "--allow-empty", "-m", "x");
    git("checkout", "-q", "-b", "+++");
    const other = path.join(t, "home/.cache/worktrees/sandbox/other-branch");
    fs.mkdirSync(other, { recursive: true });
    fs.mkdirSync(path.join(t, "bin"));
    fs.writeFileSync(path.join(t, "bin/tmux"), `#!/bin/sh\necho "$@" >> "${t}/tmux.log"\nexit 1\n`, { mode: 0o755 });
    let out = "";
    try {
      out = execFileSync("bash", [path.join(t, "repo/app/scripts/sandbox.sh"), "--clean"], {
        env: { HOME: path.join(t, "home"), PATH: `${path.join(t, "bin")}:/usr/bin:/bin` },
        encoding: "utf8", stdio: ["ignore", "pipe", "pipe"],
      });
    } catch (e) { out = `${e.stdout ?? ""}${e.stderr ?? ""}`; }
    const tlog = fs.existsSync(path.join(t, "tmux.log")) ? fs.readFileSync(path.join(t, "tmux.log"), "utf8") : "";
    check(fs.existsSync(other) && /\/wt-sbx-\d+\/branch\/tmux-\d+\/default/.test(tlog),
      `an empty slug cleans only its own sandbox, on its own socket (other branch's sandbox ${fs.existsSync(other) ? "kept" : "DELETED"}; tmux: ${tlog.trim() || "never ran"})`);
  } finally {
    fs.rmSync(t, { recursive: true, force: true });
  }
}

// ── 3. the marker ────────────────────────────────────────────────────────────
{
  for (const entry of ["src/main.tsx", "src/pane/main.tsx", "companion/main.tsx"]) {
    check(/mountDevMarker\(/.test(read(entry)), `${entry} mounts the DEV marker`);
  }
  const { code } = await transformWithEsbuild(read("src/devmarker.ts"), "devmarker.ts", { loader: "ts", format: "esm" });
  const mod = await import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
  // A DOM just big enough for the module.
  const mkdoc = () => {
    const byId = new Map();
    const el = (tag) => {
      const e = {
        tag, children: [], attrs: {}, style: {}, textContent: "", title: "", id: "",
        setAttribute(k, v) { this.attrs[k] = v; },
        append(...c) { this.children.push(...c); for (const x of c) if (x.id) byId.set(x.id, x); },
        addEventListener() {},
      };
      return e;
    };
    const body = el("body");
    return { body, createElement: el, getElementById: (id) => byId.get(id) ?? null };
  };
  const text = (e) => e.textContent + e.children.map(text).join("");
  const sbx = { version: "9.9.9", ident: "net.casadelvalle.worktrees.sbx", tmux: "/tmp/wt-sbx-501/x/tmux-501/default", allow_real: false };
  {
    const doc = mkdoc();
    await mod.mountDevMarker(async () => sbx, doc);
    const all = doc.body.children.map(text).join("");
    check(doc.body.children.length === 1 && all.includes("DEV v9.9.9") && all.includes(sbx.ident) && all.includes(sbx.tmux), `a dev build's marker names its version, identifier and tmux server ("${all}")`);
    check(/pointer-events:none/.test(doc.body.children[0].attrs.style ?? "") && /position:fixed/.test(doc.body.children[0].attrs.style ?? ""), "the marker is a fixed overlay that moves no layout");
    await mod.mountDevMarker(async () => sbx, doc);
    check(doc.body.children.length === 1, "mounting twice draws one marker");
  }
  {
    const doc = mkdoc();
    await mod.mountDevMarker(async () => ({ ...sbx, allow_real: true }), doc);
    check(doc.body.children.map(text).join("").includes("AS THE REAL APP"), "the override says it runs as the real app");
  }
  {
    const doc = mkdoc();
    await mod.mountDevMarker(async () => null, doc);
    check(doc.body.children.length === 0, "a release (null) draws nothing");
    await mod.mountDevMarker(async () => { throw new Error("unknown command"); }, doc);
    check(doc.body.children.length === 0, "a shim without dev_build draws nothing, and does not throw");
  }
}

if (failed) {
  console.log(`\n${failed} failed`);
  process.exit(1);
}
