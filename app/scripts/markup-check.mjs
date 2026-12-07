// markup-check — the image markup editor (docs/proposals/chat-image-markup.md).
//
// Runs the REAL pure sources (`markup/model.ts`, `markup/png.ts`, transpiled and
// imported: no React, no DOM) and reads the rest as source:
//   - the limits: 16 MP in, 4096 px out, SVGs at 2048, an over-size export
//     shrinks by 0.75 at most four times; the upload cap is `attach.rs`'s and
//     the load cap is no more than `safepath.rs`'s;
//   - the document: undo, redo, clear (undoable), a new mark drops the redo
//     list, pins are numbered by their place and renumber after an undo;
//   - the drawing: an arrow is a line and a two-stroke head, a pin is a filled
//     circle with its number, scaling is one `scale` call;
//   - the message: where the harness takes line breaks each note is its own
//     line, else one line joined with "; "; a pin with no note still counts;
//   - the PNG strip: `sRGB` and `eXIf` go, the pixels and the chunk bytes (so
//     their CRCs) survive, and a torn or foreign stream is refused;
//   - the boundary: markup/ imports no package but react, `app/package.json`
//     gained no dependency (no library, `perfect-freehand` included), nothing
//     under markup/ adds a keydown listener (Escape is `useEscape`'s), the
//     editor draws text with canvas calls and never innerHTML.
// MARKUP_ROOT points the check at another app/ (to show it red).
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const here = (p) => path.join(path.dirname(fileURLToPath(import.meta.url)), p);
const ROOT = process.env.MARKUP_ROOT ?? here("..");
let failed = 0;
const fail = (m) => { failed++; console.log(`FAIL ${m}`); };
const ok = (m) => console.log(`ok   ${m}`);
const check = (cond, m) => (cond ? ok(m) : fail(m));
const read = (p) => fs.readFileSync(path.join(ROOT, p), "utf8");
const load = async (p) => {
  const js = ts.transpileModule(read(p), { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } }).outputText;
  return import(`data:text/javascript,${encodeURIComponent(js)}`);
};
const M = await load("src/markup/model.ts");
const P = await load("src/markup/png.ts");

// ── limits ──────────────────────────────────────────────────────────────────
check(M.MAX_PIXELS === 16_000_000 && M.MAX_EXPORT_EDGE === 4096 && M.SVG_EDGE === 2048, "16 MP in, 4096 px out, SVG at 2048");
const w1 = M.workSize({ w: 1280, h: 860 }, false);
check(w1.w === 1280 && w1.h === 860, "an ordinary image is worked at its own size");
const w2 = M.workSize({ w: 6000, h: 4000 }, false);
check(w2.w * w2.h <= M.MAX_PIXELS && Math.abs(w2.w / w2.h - 1.5) < 0.01, `24 MP is shrunk to at most 16 MP, same shape (${w2.w}×${w2.h})`);
const w3 = M.workSize({ w: 39_999, h: 1000 }, false);
check(w3.w * w3.h <= M.MAX_PIXELS, "a 40 MP-class panorama is shrunk too");
const w4 = M.workSize({ w: 225, h: 150 }, true);
check(Math.max(w4.w, w4.h) === 2048, "an SVG is rasterised at a 2048 long edge, whatever natural size it implies");
check(M.workSize({ w: 0, h: 10 }, false) === null && M.workSize({ w: NaN, h: 10 }, false) === null, "nothing to draw on: refused");
const e1 = M.exportSize({ w: 16000, h: 1000 }, 1);
check(e1.w === 4096 && e1.h === 256, "an export's long edge is at most 4096");
const e2 = M.exportSize({ w: 1000, h: 800 }, 0.75);
check(e2.w === 750 && e2.h === 600, "a shrunk try scales the export by 0.75");
check(M.SHRINK_STEP === 0.75 && M.SHRINK_TRIES === 4, "an over-size export shrinks by 0.75 at most 4 times");
const pv = M.previewSize({ w: 4000, h: 2000 });
check(pv.size.w === 2048 && Math.abs(pv.scale - 0.512) < 1e-9, "the overlay canvas is at most 2048, with its scale");
check(M.strokeWidth({ w: 1000, h: 500 }) === 4 && M.strokeWidth({ w: 100, h: 50 }) === 3, "stroke width is a fraction of the long edge, never under 3");
const attachRs = read("../crates/worktrees-core/src/attach.rs");
const safepathRs = read("../crates/worktrees-core/src/safepath.rs");
const maxBytes = /pub const MAX_BYTES: usize = (\d+) << 20;/.exec(attachRs);
check(maxBytes && M.UPLOAD_MAX === Number(maxBytes[1]) * 1024 * 1024, "the upload cap is attach.rs's MAX_BYTES");
const hostPx = /pub const MAX_IMAGE_PIXELS: u64 = ([\d_]+);/.exec(safepathRs);
check(hostPx && M.MAX_PIXELS <= Number(hostPx[1].replace(/_/g, "")), "the load cap is no more than the host's MAX_IMAGE_PIXELS");
check(/export const ATTACH_MAX = 8 \* 1024 \* 1024;/.test(read("src/chat.ts")), "chat.ts's ATTACH_MAX is still the 8 MiB the editor shrinks to");

// ── history ─────────────────────────────────────────────────────────────────
const pen = (n) => ({ k: "pen", color: "#ff3b30", w: 4, pts: [{ x: n, y: n }] });
const pin = (note = "") => ({ k: "pin", color: "#ff3b30", r: 12, at: { x: 5, y: 5 }, note });
let d = M.emptyDoc();
check(!M.canUndo(d) && !M.canRedo(d) && !M.isDirty(d), "an empty document has nothing to undo or redo");
d = M.addOp(M.addOp(d, pen(1)), pen(2));
check(d.now.length === 2 && M.isDirty(d), "two marks");
d = M.undo(d);
check(d.now.length === 1 && M.canRedo(d), "undo takes the last mark and keeps it to redo");
d = M.redo(d);
check(d.now.length === 2 && !M.canRedo(d), "redo puts it back");
d = M.undo(d); d = M.addOp(d, pen(3));
check(d.now.length === 2 && !M.canRedo(d), "a new mark after an undo drops the redo list");
d = M.clearDoc(d);
check(d.now.length === 0 && M.canUndo(d), "clear empties the marks");
d = M.undo(d);
check(d.now.length === 2, "clear is one undo, not a loss");
check(M.clearDoc(M.emptyDoc()).past.length === 0, "clearing nothing adds no history");
let e = M.addOp(M.addOp(M.addOp(M.emptyDoc(), pin("a")), pen(1)), pin("b"));
const n1 = M.pinNumbers(e.now);
check(n1.get(0) === 1 && n1.get(2) === 2 && !n1.has(1), "pins are numbered among pins, not among marks");
e = M.undo(M.undo(e)); e = M.addOp(e, pin("c"));
check([...M.pinNumbers(e.now).values()].join() === "1,2", "after an undo the next pin takes the freed number");
const noted = M.setPinNote(M.addOp(M.emptyDoc(), pin("")), 0, "too dark");
check(noted.now[0].note === "too dark" && noted.past.length === 1, "a pin's note is part of the pin: one undo step for both");
check(M.setPinNote(noted, 0, "too dark") === noted && M.setPinNote(noted, 5, "x") === noted, "an unchanged note or a missing pin changes nothing");

// ── drawing ─────────────────────────────────────────────────────────────────
const rec = () => {
  const calls = [];
  const c = new Proxy({ lineWidth: 1, strokeStyle: "", fillStyle: "", font: "" }, {
    get: (t, k) => (k in t ? t[k] : (...a) => { calls.push([String(k), ...a]); }),
    set: (t, k, v) => { t[k] = v; return true; },
  });
  return { c, calls };
};
{
  const { c, calls } = rec();
  M.draw(c, [{ k: "arrow", color: "#0a84ff", w: 6, a: { x: 0, y: 0 }, b: { x: 100, y: 0 } }], 0.5);
  check(calls[0][0] === "save" && calls[1].join() === "scale,0.5,0.5" && calls.at(-1)[0] === "restore", "draw is one save, one scale, one restore");
  check(calls.filter((x) => x[0] === "stroke").length === 2, "an arrow is its shaft and its head, two strokes");
  const [h1, h2] = M.arrowHead({ x: 0, y: 0 }, { x: 100, y: 0 }, 6);
  check(h1.x < 100 && h2.x < 100 && Math.abs(h1.y + h2.y) < 1e-9 && h1.y !== h2.y, "the head's two wings sit behind the tip, either side of the shaft");
}
{
  const { c, calls } = rec();
  M.draw(c, [pin("x"), pen(1), pin("y")], 1);
  const texts = calls.filter((x) => x[0] === "fillText").map((x) => x[1]);
  check(texts.join() === "1,2", "a pin draws its number");
  check(calls.some((x) => x[0] === "arc") && calls.some((x) => x[0] === "fill"), "a pin is a filled circle");
}
{
  const { c, calls } = rec();
  M.draw(c, [{ k: "text", color: "#ff3b30", size: 20, at: { x: 1, y: 1 }, s: "a\nb" }], 1);
  check(calls.filter((x) => x[0] === "fillText").map((x) => x[1]).join() === "a,b" && calls.filter((x) => x[0] === "strokeText").length === 2, "text is canvas text, a line at a time, with a halo");
}
{
  const { c, calls } = rec();
  M.draw(c, [{ k: "pen", color: "#000", w: 4, pts: [{ x: 0, y: 0, p: 0.1 }, { x: 5, y: 5, p: 0.9 }, { x: 9, y: 9, p: 0.9 }] }], 1);
  check(calls.filter((x) => x[0] === "stroke").length === 2, "a pen with pressure is drawn a stretch at a time");
}

// ── the message ─────────────────────────────────────────────────────────────
const pins = [{ i: 0, note: "too dark" }, { i: 2, note: "" }];
const nums = new Map([[0, 1], [2, 2]]);
const multi = M.markupText(".worktrees-attachments/agent/render.png", "", pins, nums, true);
check(multi === "Markup of .worktrees-attachments/agent/render.png:\n1: too dark\n2: (see the numbered spot)", "with line breaks, each pin's note is its own line");
const one = M.markupText(".worktrees-attachments/agent/render.png", "", pins, nums, false);
check(one === "Markup of .worktrees-attachments/agent/render.png: 1: too dark; 2: (see the numbered spot)" && !/[\r\n]/.test(one), "without them, one line joined with '; '");
check(M.markupText("a.png", "  Looks   off\n", [], new Map(), false) === "Looks off Markup of a.png.", "a comment leads, whitespace collapsed; no pins ends the head with a full stop");
check(M.markupText("a.png", "Looks off", [{ i: 0, note: "x\ny" }], new Map([[0, 1]]), true) === "Looks off\nMarkup of a.png:\n1: x y", "a note's own line break never makes a second line");
check(!M.markupText("a.png", "", [], new Map(), true).startsWith("/") && /^Markup/.test(M.markupText("a.png", "", [], new Map(), true)), "the message never starts with a character the composer refuses");
check(M.sourceName("/w/p/.worktrees-attachments/agent/x.png", "/w/p/") === ".worktrees-attachments/agent/x.png", "a source inside the place is named relative to it");
check(M.sourceName("/tmp/outside-shot.png", "/w/p") === "outside-shot.png", "a source from elsewhere on the host is named by its file name only");
check(M.sourceName("./shots/a.png", "/w/p") === "shots/a.png", "a relative path loses its ./");

// ── the PNG strip ───────────────────────────────────────────────────────────
const chunk = (type, data) => {
  const t = Buffer.from(type, "latin1");
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(zlib.crc32(Buffer.concat([t, data])) >>> 0);
  return Buffer.concat([len, t, data, crc]);
};
const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(1, 0); ihdr.writeUInt32BE(1, 4); ihdr[8] = 8; ihdr[9] = 2;
const idat = zlib.deflateSync(Buffer.from([0, 255, 0, 0]));
const SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const webkit = Buffer.concat([SIG, chunk("IHDR", ihdr), chunk("sRGB", Buffer.from([0])), chunk("eXIf", Buffer.from("MM\0*\0\0\0\b")), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]);
const chromium = Buffer.concat([SIG, chunk("IHDR", ihdr), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]);
check(P.chunkTypes(new Uint8Array(webkit)).join() === "IHDR,sRGB,eXIf,IDAT,IEND", "the fixture is WebKit's shape: sRGB and eXIf beside the pixels");
const cleaned = P.stripPngMetadata(new Uint8Array(webkit));
check(P.chunkTypes(cleaned).join() === "IHDR,IDAT,IEND", "sRGB and eXIf are removed");
check(Buffer.compare(Buffer.from(cleaned), chromium) === 0, "what is left is byte-for-byte the pixels' own chunks (their CRCs stand)");
check(Buffer.compare(Buffer.from(P.stripPngMetadata(new Uint8Array(chromium))), chromium) === 0, "a PNG with no extras is unchanged");
const withText = Buffer.concat([SIG, chunk("IHDR", ihdr), chunk("tEXt", Buffer.from("Comment\0hi")), chunk("iCCP", Buffer.from("x")), chunk("tRNS", Buffer.from([1])), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]);
check(P.chunkTypes(P.stripPngMetadata(new Uint8Array(withText))).join() === "IHDR,tRNS,IDAT,IEND", "text and profile chunks go, transparency stays");
const throws = (f) => { try { f(); return false; } catch { return true; } };
check(throws(() => P.stripPngMetadata(new Uint8Array(webkit.subarray(0, webkit.length - 5)))), "a torn stream is refused");
check(throws(() => P.stripPngMetadata(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]))), "a non-PNG is refused");
check(throws(() => P.stripPngMetadata(new Uint8Array(Buffer.concat([SIG, chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))])))), "a stream whose first chunk is not IHDR is refused");
check(throws(() => P.stripPngMetadata(new Uint8Array(Buffer.concat([SIG, chunk("IHDR", ihdr), chunk("IDAT", idat)])))), "a stream with no IEND is refused");

// ── the boundary ────────────────────────────────────────────────────────────
const files = fs.readdirSync(path.join(ROOT, "src/markup")).filter((f) => /\.(tsx?|css)$/.test(f));
const srcs = Object.fromEntries(files.map((f) => [f, read(`src/markup/${f}`)]));
const imports = Object.entries(srcs).flatMap(([f, s]) => [...s.matchAll(/^import[^\n]*?from "([^"]+)"/gm)].map((m) => [f, m[1]]));
const stray = imports.filter(([, spec]) => !spec.startsWith(".") && spec !== "react");
check(stray.length === 0, `markup/ imports no package but react (${stray.map((x) => x.join(" → ")).join(", ") || "none"})`);
const pkg = JSON.parse(read("package.json"));
const deps = Object.keys({ ...pkg.dependencies, ...pkg.devDependencies });
check(!deps.some((n) => /fabric|konva|markerjs|annotorious|excalidraw|tldraw|perfect-freehand|roughjs/.test(n)), "no drawing library is a dependency of the app");
check(Object.entries(srcs).every(([f, s]) => !/addEventListener\(\s*["']keydown/.test(s)), "no keydown listener of its own: Escape is useEscape's");
check(/useEscape\(/.test(srcs["MarkupEditor.tsx"]), "the editor takes Escape through useEscape");
check(Object.entries(srcs).every(([f, s]) => !/innerHTML|dangerouslySetInnerHTML/.test(s)), "nothing is drawn as HTML from the owner's words");
check(/touch-action:\s*none/.test(srcs["MarkupEditor.css"]), "the stage declares touch-action: none");
check(/onPointerDown/.test(srcs["MarkupEditor.tsx"]) && !/onMouse|onTouch/.test(srcs["MarkupEditor.tsx"]), "one pointer-events path for mouse, touch and pen");
check(/penDown/.test(srcs["MarkupEditor.tsx"]) && /pointerType === "touch" && penDown/.test(srcs["MarkupEditor.tsx"]), "palm rejection: touch is ignored while a pen is down");
check(/guest|readOnly/i.test(read("src/ChatPane.tsx").match(/const markupOn[^\n]*/)?.[0] ?? ""), "the chat offers markup on a place's own chat only (not a guest's, not a desk chat's)");
check(/place=\{!props\.target\.ws && !props\.target\.idea \?/.test(read("src/ChatPane.tsx")), "sent-file thumbnails are a place chat's only (a workspace or idea chat's files are not the place's)");
check(/canMark = !!markup && \(!viaCall \|\| markup\.canMarkCall\)/.test(read("src/ImagePicture.tsx")), "a device is not offered Mark up on a picture read through agent_call_image");
check(!/MarkupContext/.test(read("src/GuestImage.tsx")) && !/MarkupContext/.test(read("src/FilesPane.tsx")), "a guest's image and the Files pane never provide the editor");

console.log(failed ? `\nmarkup-check: ${failed} FAILED` : "\nmarkup-check: all ok");
process.exit(failed ? 1 : 0);
