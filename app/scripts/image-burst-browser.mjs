// A burst of large chat images over the REAL socket client, in WebKit (the
// app's engine) AND Chromium, against a scratch `worktrees serve`
// (fix/chat-image-unreadable-frame).
//
//   node app/scripts/image-burst-browser.mjs            # from the repo root
//   WT_SERVE_BIN=<a riverpup binary>                    # default target/release/riverpup
//   PLAYWRIGHT_MODULE=<…/node_modules/playwright/index.mjs>
//   IMAGE_BURST_N=8                                     # images asked for at once
//   --engine=webkit|chromium                            # one engine only
//
// The report (2026-12-11, v0.60.0): an agent's reply linked six 2400×1600
// PNGs of 2.2–2.9 MB and the chat showed some of them; the rest read "worktrees
// serve sent an unreadable frame: SyntaxError: JSON Parse error: Unterminated
// string", and the app reconnected. Measured here: each image is one
// `read_place_image` reply of 3–4 MB of JSON, serve's 8 MiB outbox took a
// reply only while less than that was queued, and the fourth CLOSED the
// connection, its writer cut off mid-frame. Chromium reports the close.
// WebKit hands the cut frame to `onmessage` as a whole message (a 227,461-char
// prefix of a reply, measured), and `ipcws.ts` cannot parse it. And while one
// such reply was queued, the stream share (counted on the whole queue) ended
// every terminal that printed.
//
// So, per engine, through `app/src/ipcws.ts` as the app runs it (transpiled,
// unchanged) and a dock shell printing every 5 ms:
//   1. every image arrives, whole (its base64 is the file's);
//   2. the transport reports no failure, and the connection answers after;
//   3. the shell's channel is still open and still printing.
//
// Not in CI (no browser there). It starts its own serve: its own config dir,
// XDG dirs and tmux socket directory (TMUX unset), its own repository of
// generated noise PNGs, and removes all of it on the way out. It never talks
// to the app or serve you have open.
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import crypto from "node:crypto";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../..");
const pw = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const engines = pw.chromium ? pw : pw.default;
const ts = createRequire(path.join(root, "app/package.json"))("typescript");
const bin = process.env.WT_SERVE_BIN ?? path.join(root, "target/release/riverpup");
const N = Number(process.env.IMAGE_BURST_N ?? 8);
const only = process.argv.find((a) => a.startsWith("--engine="))?.slice(9);

let failures = 0;
const check = (ok, message) => {
  if (!ok) failures++;
  console.log(`${ok ? "ok" : "not ok"} — ${message}`);
};

// ── a scratch world ─────────────────────────────────────────────────────────
// Short: a tmux socket path over 104 bytes fails on macOS.
const tmp = fs.realpathSync(fs.mkdtempSync(path.join(os.platform() === "darwin" ? "/tmp" : os.tmpdir(), "wt-ib-")));
const cfg = path.join(tmp, "serve-config");
const repo = path.join(tmp, "repo");
for (const d of [cfg, path.join(tmp, "config"), path.join(tmp, "data"), path.join(tmp, "tmux"), path.join(repo, ".worktrees-attachments/agent")]) fs.mkdirSync(d, { recursive: true });
execFileSync("git", ["init", "-q", repo]);

/** A real 8-bit RGB PNG, `w`×`h`, whose first `noise` pixels of each row are
 *  random: incompressible where an agent's render is, flat elsewhere. */
function png(w, h, noise) {
  const crc = (b) => (zlib.crc32 ? zlib.crc32(b) : crc32(b)) >>> 0;
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type), data]);
    const c = Buffer.alloc(4);
    c.writeUInt32BE(crc(td));
    return Buffer.concat([len, td, c]);
  };
  const flat = Buffer.alloc((w - noise) * 3, 0x55);
  const rows = [];
  for (let y = 0; y < h; y++) rows.push(Buffer.from([0]), crypto.randomBytes(noise * 3), flat);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "binary"), chunk("IHDR", ihdr), chunk("IDAT", zlib.deflateSync(Buffer.concat(rows), { level: 1 })), chunk("IEND", Buffer.alloc(0))]);
}
function crc32(b) {
  let c = ~0;
  for (const x of b) {
    c ^= x;
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return ~c;
}
const images = [];
for (let i = 0; i < N; i++) {
  const name = `.worktrees-attachments/agent/render-${i}.png`;
  const bytes = png(2400, i % 2 ? 1350 : 1600, 480 + 30 * i);
  fs.writeFileSync(path.join(repo, name), bytes);
  images.push({ name, size: bytes.length, b64: bytes.toString("base64") });
}
console.log(`# ${N} PNGs, ${images.map((x) => (x.size / 1e6).toFixed(2)).join(", ")} MB`);

// ── the page: the real ipcws.ts ─────────────────────────────────────────────
const client = ts.transpileModule(fs.readFileSync(path.join(root, "app/src/ipcws.ts"), "utf8"), {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
}).outputText;
const page = http.createServer((req, res) => {
  if (req.url === "/ipcws.js") res.writeHead(200, { "content-type": "text/javascript" }).end(client);
  else res.writeHead(200, { "content-type": "text/html" }).end("<!doctype html><meta charset=utf-8><title>image burst</title>");
});
await new Promise((r) => page.listen(0, "127.0.0.1", r));
const origin = `http://localhost:${page.address().port}`;

// ── the serve ───────────────────────────────────────────────────────────────
const version = execFileSync(bin, ["--version"], { encoding: "utf8" }).trim().split(/\s+/).pop();
const env = { ...process.env, XDG_CONFIG_HOME: path.join(tmp, "config"), XDG_DATA_HOME: path.join(tmp, "data"), TMUX_TMPDIR: path.join(tmp, "tmux"), RIVERPUP_PREFIX: "wt-ib", SHELL: "/bin/sh" };
delete env.TMUX;
delete env.RIVERPUP_VIEWER_JS;
delete env.WORKTREES_VIEWER_JS;
const serve = spawn(bin, ["serve", "--config-dir", cfg, "--port", "0", "--allow-origin", origin], { env, stdio: "ignore", detached: true });
let sj = null;
for (let i = 0; i < 300 && !sj; i++) {
  try {
    const j = JSON.parse(fs.readFileSync(path.join(cfg, "serve.json"), "utf8"));
    if (j.pid === serve.pid) sj = j;
  } catch {
    /* not yet */
  }
  if (!sj) await new Promise((r) => setTimeout(r, 100));
}

async function drive(engine) {
  const browser = await engines[engine].launch();
  try {
    const tab = await browser.newPage();
    await tab.goto(`${origin}/`);
    return await tab.evaluate(
      async ({ port, token, version, repo, names }) => {
        const ws = await import("/ipcws.js");
        const errors = [];
        const door = ws.connectSocket({
          port, token, version, crypto: window.crypto, WebSocket,
          setTimeout: (f, ms) => setTimeout(f, ms), clearTimeout: (h) => clearTimeout(h), atob: (s) => atob(s),
          onError: (m) => errors.push(m), origin: location.origin,
        });
        await door.ready;
        await door.invoke("add_project", { dir: repo });
        let shell = 0;
        const ch = door.channel((b) => { shell += b.byteLength; });
        const sh = { repo, slug: "(main)", index: 0 };
        await door.invoke("shell_open", { ...sh, cols: 80, rows: 24, onBytes: ch });
        await door.invoke("shell_write", { ...sh, data: Array.from(new TextEncoder().encode("while :; do echo tick; sleep 0.005; done\r")) });
        await new Promise((r) => setTimeout(r, 1000));
        const t0 = performance.now();
        const got = await Promise.allSettled(names.map((path) => door.invoke("read_place_image", { repo, slug: "(main)", path })));
        const ms = Math.round(performance.now() - t0);
        const shellAt = shell;
        await new Promise((r) => setTimeout(r, 1000));
        let after;
        try {
          await door.invoke("get_settings", {}); // null on a fresh config: an answer all the same
          after = "ok";
        } catch (e) {
          after = String(e);
        }
        const open = door.openChannels();
        try {
          await door.invoke("close_shell_session", { ...sh, keepCwd: false });
        } catch {
          /* the connection may be gone: that is what is being reported */
        }
        return {
          ms, after, errors, open, printing: shell > shellAt,
          got: got.map((r) => (r.status === "fulfilled" ? { b64: r.value.b64 } : { err: String(r.reason).slice(0, 160) })),
        };
      },
      { port: sj.port, token: sj.token, version, repo, names: images.map((x) => x.name) },
    );
  } finally {
    await browser.close();
  }
}

try {
  check(sj !== null, `a scratch serve started (${bin}, v${version})`);
  if (sj) {
    for (const engine of ["webkit", "chromium"].filter((e) => !only || e === only)) {
      const r = await drive(engine);
      const whole = r.got.filter((g, i) => g.b64 === images[i].b64).length;
      check(whole === N, `${engine}: ${whole} of ${N} images arrived whole in ${r.ms} ms${whole === N ? "" : ` — ${[...new Set(r.got.filter((g) => g.err).map((g) => g.err))].join(" | ")}`}`);
      check(r.errors.length === 0, `${engine}: no transport failure${r.errors.length ? ` — ${r.errors[0]}` : ""}`);
      check(r.after === "ok", `${engine}: the connection answers after the burst (${r.after.slice(0, 120)})`);
      check(r.open === 1 && r.printing, `${engine}: the dock shell's channel is still open and printing (open ${r.open}, printing ${r.printing})`);
    }
  }
} finally {
  try {
    process.kill(serve.pid, "SIGTERM");
  } catch {
    /* gone */
  }
  for (let i = 0; i < 50; i++) {
    try {
      process.kill(serve.pid, 0);
      await new Promise((r) => setTimeout(r, 100));
    } catch {
      break;
    }
  }
  page.close();
  fs.rmSync(tmp, { recursive: true, force: true });
}
console.log(failures ? `\n${failures} failed` : "\nall passed");
process.exit(failures ? 1 : 0);
