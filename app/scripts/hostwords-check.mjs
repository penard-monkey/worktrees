#!/usr/bin/env node
// The host keeps Worktrees' words in its refusals, because an installed phone
// reads them; this window rewords them (app/src/hostwords.ts). Held here:
//   1. every phrase it rewords is still one the host sends (a phrase gone from
//      the Rust source leaves a dead row, and its new words unworded);
//   2. what it answers, on real refusals, with quoted text left alone;
//   3. ipc.ts and ImagePicture ask it, and the two refusals chat.ts matches
//      reach chat.ts as they were sent.
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { transformWithEsbuild } from "vite";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const read = (p) => readFileSync(here(p), "utf8");
let failed = 0;
const check = (ok, what) => { console.log(`${ok ? "ok" : "not ok"} - ${what}`); if (!ok) failed++; };

const src = read("../src/hostwords.ts");
check(!/^\s*import\s/m.test(src), "hostwords.ts imports nothing");
const js = (await transformWithEsbuild(src, "hostwords.ts", { loader: "ts", format: "esm" })).code;
const { HOST_WORDS, hostWords, hostAnswer } = await import(`data:text/javascript,${encodeURIComponent(js)}`);

const rust = (dir) => readdirSync(dir, { withFileTypes: true, recursive: true })
  .filter((e) => e.isFile() && e.name.endsWith(".rs"))
  .map((e) => readFileSync(path.join(e.parentPath ?? e.path, e.name), "utf8").split("\n#[cfg(test)]\nmod tests")[0]);
const host = ["core", "api", "cli"].flatMap((c) => rust(here(`../../crates/worktrees-${c}/src`)))
  .join("\n").split("\n").filter((l) => !/^\s*\/\//.test(l)).join("\n");
const dead = HOST_WORDS.filter((w) => !host.includes(w.host.trim()));
check(HOST_WORDS.length > 20 && dead.length === 0, `each of the ${HOST_WORDS.length} phrases is one the host sends${dead.length ? `: not ${dead.map((d) => JSON.stringify(d.host)).join(", ")}` : ""}`);
check(host.includes("in place {}'s tree, not (main)'s"), "…and so is the one about another lane's tree");

for (const [said, want] of [
  ["outside this place: /etc/x.png", "outside this lane: /etc/x.png"],
  ["outside this place: no such place: x.png", "outside this lane: no such place: x.png"],
  ["in place my's tree, not (main)'s: a.png (the chat of (main) shows only (main)'s own files)", "in lane my's tree, not (main)'s: a.png (the chat of (main) shows only (main)'s own files)"],
  ["no such place: a-place", "no such lane: a-place"],
  ["the claude in w-(main) has a session file worktrees can't read (x): restart", "the claude in w-(main) has a session file Riverpup can't read (x): restart"],
  ["pi was not started. The place is ready; to launch anyway: riverpup open x --force", "pi was not started. The lane is ready; to launch anyway: riverpup open x --force"],
  ["not found: this place/no such place.png", "not found: this place/no such place.png"],
  ["no agent is running in this place", "no agent is running in this place"],
  ["no agent this place launched is running in s", "no agent this place launched is running in s"],
  ["busy", "busy"],
]) check(hostWords(said) === want, `${JSON.stringify(said)} → ${JSON.stringify(hostWords(said))}`);
const good = { ok: true, output: "x. The place is ready" };
check(hostAnswer(good) === good && hostAnswer(null) === null && hostAnswer("outside this place: ") === "outside this place: ", "an answer that did not fail is handed on as it is");
check(hostAnswer({ ok: false, code: 5, output: "x. The place is ready" }).output === "x. The lane is ready", "a failed command's output is reworded");

const ipc = read("../src/ipc.ts");
check(/return hostAnswer\(await door\.invoke<T>\(cmd, args\)\);/.test(ipc) && /throw typeof e === "string" \? hostWords\(e\) : e;/.test(ipc), "ipc.ts rewords every rejected string and failed output, and hands an object on unchanged");
check(/hostWords\(/.test(read("../src/ImagePicture.tsx")), "ImagePicture words what a guest's socket says");
const chat = read("../src/chat.ts");
check(chat.includes('noAgent: "no agent is running in this place"') && chat.includes('noLanePrefix: "no agent this place launched is running in "'), "chat.ts matches the host's own words");

if (failed) { console.error(`${failed} failed`); process.exit(1); }
