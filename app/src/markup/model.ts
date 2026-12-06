// The markup editor's document and its drawing (docs/proposals/chat-image-markup.md
// §3.3). PURE: no DOM and no React, so `markup-check.mjs` runs this real file.
//
// A document is a list of vector ops over ONE bitmap, in the bitmap's own pixel
// space. The same `draw` paints the live overlay (at a preview scale) and the
// export (at the export scale), so what the owner sees is what is sent.
// History is whole op lists (vectors, never bitmaps), so undo costs nothing.

export type Pt = { x: number; y: number; /** pen pressure 0..1, when a pen gave one */ p?: number };
export type Tool = "pen" | "arrow" | "rect" | "ellipse" | "text" | "pin";
export type Op =
  | { k: "pen"; color: string; w: number; pts: Pt[] }
  | { k: "arrow" | "rect" | "ellipse"; color: string; w: number; a: Pt; b: Pt }
  | { k: "text"; color: string; size: number; at: Pt; s: string }
  /** `n` is derived from creation order (`pinNumbers`), never stored: undoing a
   *  pin renumbers the rest. */
  | { k: "pin"; color: string; r: number; at: Pt; note: string };

/** The swatches. The first is the default. */
export const COLORS = ["#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#0a84ff", "#111111"] as const;
export const COLOR_NAMES = ["Red", "Orange", "Yellow", "Green", "Blue", "Black"] as const;

// ── the limits (proposal §6) ────────────────────────────────────────────────
/** The most pixels the editor loads: a canvas costs ~4 bytes a pixel and iOS
 *  Safari allows ~16.7 MP. The host's own cap is 40 MP (`MAX_IMAGE_PIXELS`). */
export const MAX_PIXELS = 16_000_000;
/** The longest edge an export may have. */
export const MAX_EXPORT_EDGE = 4096;
/** The long edge an SVG (no pixels of its own) is rasterised at. */
export const SVG_EDGE = 2048;
/** The longest edge of the live overlay canvas: marks are re-drawn at export scale. */
export const PREVIEW_EDGE = 2048;
/** `attach::MAX_BYTES`: an export over it is shrunk, never sent. */
export const UPLOAD_MAX = 8 * 1024 * 1024;
/** How an over-size export shrinks, and how many times it may. */
export const SHRINK_STEP = 0.75;
export const SHRINK_TRIES = 4;
/** The shortest drag a shape or arrow counts as. */
export const MIN_DRAG = 4;

export type Size = { w: number; h: number };

/** The bitmap size the editor works at: the image's own, shrunk to `MAX_PIXELS`;
 *  an SVG (whose natural size is whatever its attributes imply) is put at
 *  `SVG_EDGE` on its long side. Null when there is nothing to draw on. */
export function workSize(natural: Size, svg: boolean): Size | null {
  const { w, h } = natural;
  if (!(w > 0 && h > 0) || !Number.isFinite(w) || !Number.isFinite(h)) return null;
  let k = svg ? SVG_EDGE / Math.max(w, h) : 1;
  if (w * h * k * k > MAX_PIXELS) k = Math.sqrt(MAX_PIXELS / (w * h));
  // Rounded DOWN: rounding to nearest can put the product a pixel row over the cap.
  return { w: Math.max(1, Math.floor(w * k)), h: Math.max(1, Math.floor(h * k)) };
}

/** The export's size: `work` shrunk so its long edge is at most `MAX_EXPORT_EDGE`,
 *  then by `shrink` (1, or a `SHRINK_STEP` power after an over-size try). */
export function exportSize(work: Size, shrink = 1): Size {
  const k = Math.min(1, MAX_EXPORT_EDGE / Math.max(work.w, work.h)) * shrink;
  return { w: Math.max(1, Math.round(work.w * k)), h: Math.max(1, Math.round(work.h * k)) };
}

/** The overlay canvas's size, and the scale from work pixels to it. */
export function previewSize(work: Size): { size: Size; scale: number } {
  const scale = Math.min(1, PREVIEW_EDGE / Math.max(work.w, work.h));
  return { size: { w: Math.max(1, Math.round(work.w * scale)), h: Math.max(1, Math.round(work.h * scale)) }, scale };
}

/** Stroke width for the image: a fraction of its long edge, so a mark stays
 *  legible after a model scales the picture down. */
export const strokeWidth = (work: Size) => Math.max(3, Math.round(Math.max(work.w, work.h) * 0.004));
export const textSize = (work: Size) => Math.max(14, Math.round(Math.max(work.w, work.h) * 0.022));
export const pinRadius = (work: Size) => Math.max(10, Math.round(Math.max(work.w, work.h) * 0.014));

// ── history ─────────────────────────────────────────────────────────────────
export type Doc = { now: readonly Op[]; past: readonly (readonly Op[])[]; future: readonly (readonly Op[])[] };
export const emptyDoc = (): Doc => ({ now: [], past: [], future: [] });
const to = (d: Doc, now: readonly Op[]): Doc => ({ now, past: [...d.past, d.now], future: [] });

export const addOp = (d: Doc, op: Op): Doc => to(d, [...d.now, op]);
export const clearDoc = (d: Doc): Doc => (d.now.length ? to(d, []) : d);
/** A pin's note, typed right after it was placed: part of the pin, so it is
 *  not a history step of its own (one undo takes the pin and its note). */
export const setPinNote = (d: Doc, index: number, note: string): Doc => {
  const op = d.now[index];
  if (!op || op.k !== "pin" || op.note === note) return d;
  return { ...d, now: d.now.map((o, i) => (i === index ? { ...op, note } : o)) };
};
export const canUndo = (d: Doc) => d.past.length > 0;
export const canRedo = (d: Doc) => d.future.length > 0;
export function undo(d: Doc): Doc {
  if (!d.past.length) return d;
  return { now: d.past[d.past.length - 1], past: d.past.slice(0, -1), future: [d.now, ...d.future] };
}
export function redo(d: Doc): Doc {
  if (!d.future.length) return d;
  return { now: d.future[0], past: [...d.past, d.now], future: d.future.slice(1) };
}
/** Anything drawn: a closed editor with no marks closes without asking. */
export const isDirty = (d: Doc) => d.now.length > 0;

/** The number each pin shows: its place among the pins, from 1. */
export function pinNumbers(ops: readonly Op[]): Map<number, number> {
  const m = new Map<number, number>();
  let n = 0;
  ops.forEach((o, i) => { if (o.k === "pin") m.set(i, ++n); });
  return m;
}
export const pinsOf = (ops: readonly Op[]) => ops.flatMap((o, i) => (o.k === "pin" ? [{ i, note: o.note }] : []));

// ── drawing ─────────────────────────────────────────────────────────────────
/** The 2D-context methods `draw` uses: a real context, or a recorder in a check. */
export type Ctx = Pick<CanvasRenderingContext2D,
  "save" | "restore" | "scale" | "beginPath" | "moveTo" | "lineTo" | "quadraticCurveTo" | "stroke" | "fill" | "arc" | "ellipse" | "rect" | "closePath" | "fillText" | "strokeText"> & {
  strokeStyle: unknown; fillStyle: unknown; lineWidth: number; lineCap: unknown; lineJoin: unknown; font: string; textBaseline: unknown; textAlign: unknown;
};

export const arrowHead = (a: Pt, b: Pt, w: number): [Pt, Pt] => {
  const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
  const head = Math.min(len * 0.6, Math.max(w * 5, 18));
  const ang = Math.atan2(b.y - a.y, b.x - a.x);
  const spread = Math.PI / 7;
  return [
    { x: b.x - head * Math.cos(ang - spread), y: b.y - head * Math.sin(ang - spread) },
    { x: b.x - head * Math.cos(ang + spread), y: b.y - head * Math.sin(ang + spread) },
  ];
};

/** Pen strokes smoothed through the midpoints of consecutive samples. */
function penPath(c: Ctx, pts: readonly Pt[]) {
  c.beginPath();
  c.moveTo(pts[0].x, pts[0].y);
  if (pts.length === 1) { c.lineTo(pts[0].x + 0.01, pts[0].y); return; }
  for (let i = 1; i < pts.length - 1; i++) c.quadraticCurveTo(pts[i].x, pts[i].y, (pts[i].x + pts[i + 1].x) / 2, (pts[i].y + pts[i + 1].y) / 2);
  const last = pts[pts.length - 1];
  c.lineTo(last.x, last.y);
}

/** Dark text on a light swatch, white on the rest. */
export const onColor = (color: string) => (color === "#ffcc00" || color === "#34c759" ? "#000000" : "#ffffff");

export function draw(c: Ctx, ops: readonly Op[], scale = 1): void {
  c.save();
  c.scale(scale, scale);
  c.lineCap = "round";
  c.lineJoin = "round";
  const nums = pinNumbers(ops);
  ops.forEach((o, i) => {
    switch (o.k) {
      case "pen": {
        if (!o.pts.length) break;
        c.strokeStyle = o.color; c.lineWidth = o.w;
        const pressed = o.pts.some((p) => p.p !== undefined);
        if (!pressed || o.pts.length < 3) { penPath(c, o.pts); c.stroke(); break; }
        // A pen with pressure: each stretch at its own width.
        for (let j = 1; j < o.pts.length; j++) {
          const a = o.pts[j - 1], b = o.pts[j];
          c.lineWidth = o.w * (0.4 + 1.2 * (((a.p ?? 0.5) + (b.p ?? 0.5)) / 2));
          c.beginPath(); c.moveTo(a.x, a.y); c.lineTo(b.x, b.y); c.stroke();
        }
        break;
      }
      case "rect": {
        c.strokeStyle = o.color; c.lineWidth = o.w;
        c.beginPath(); c.rect(Math.min(o.a.x, o.b.x), Math.min(o.a.y, o.b.y), Math.abs(o.b.x - o.a.x), Math.abs(o.b.y - o.a.y)); c.stroke();
        break;
      }
      case "ellipse": {
        c.strokeStyle = o.color; c.lineWidth = o.w;
        c.beginPath();
        c.ellipse((o.a.x + o.b.x) / 2, (o.a.y + o.b.y) / 2, Math.max(0.5, Math.abs(o.b.x - o.a.x) / 2), Math.max(0.5, Math.abs(o.b.y - o.a.y) / 2), 0, 0, Math.PI * 2);
        c.stroke();
        break;
      }
      case "arrow": {
        c.strokeStyle = o.color; c.lineWidth = o.w;
        const [h1, h2] = arrowHead(o.a, o.b, o.w);
        c.beginPath(); c.moveTo(o.a.x, o.a.y); c.lineTo(o.b.x, o.b.y); c.stroke();
        c.beginPath(); c.moveTo(h1.x, h1.y); c.lineTo(o.b.x, o.b.y); c.lineTo(h2.x, h2.y); c.stroke();
        break;
      }
      case "text": {
        c.font = `bold ${o.size}px -apple-system, "Helvetica Neue", Arial, sans-serif`;
        c.textBaseline = "top"; c.textAlign = "left";
        o.s.split("\n").forEach((line, j) => {
          const y = o.at.y + j * o.size * 1.2;
          c.lineWidth = Math.max(3, o.size / 5); c.strokeStyle = "#ffffff"; c.strokeText(line, o.at.x, y);
          c.fillStyle = o.color; c.fillText(line, o.at.x, y);
        });
        break;
      }
      case "pin": {
        c.beginPath(); c.arc(o.at.x, o.at.y, o.r, 0, Math.PI * 2);
        c.fillStyle = o.color; c.fill();
        c.lineWidth = Math.max(2, o.r / 5); c.strokeStyle = "#ffffff"; c.stroke();
        c.fillStyle = onColor(o.color);
        c.font = `bold ${Math.round(o.r * 1.25)}px -apple-system, "Helvetica Neue", Arial, sans-serif`;
        c.textBaseline = "middle"; c.textAlign = "center";
        c.fillText(String(nums.get(i)), o.at.x, o.at.y + o.r * 0.06);
        break;
      }
    }
  });
  c.restore();
}

// ── the message (proposal §4.1) ─────────────────────────────────────────────
/** What the marked image's message says, before `attachLine` adds the
 *  `[attached: …]` suffix. `source` is how the image is named (a path inside the
 *  place, or just a file name); `lineBreaks` is whether the harness takes them.
 *  The notes are the owner's own words with whitespace collapsed; the rest of
 *  the composer's rule (`attachProblem`) is the caller's to apply to the result. */
export function markupText(source: string, comment: string, pins: readonly { i: number; note: string }[], numbers: ReadonlyMap<number, number>, lineBreaks: boolean): string {
  const one = (s: string) => s.replace(/\s+/gu, " ").trim();
  const lead = one(comment);
  const rows = pins.map((p) => `${numbers.get(p.i) ?? "?"}: ${one(p.note) || "(see the numbered spot)"}`);
  const head = rows.length ? `Markup of ${source}:` : `Markup of ${source}.`;
  if (lineBreaks) return [lead, head, ...rows].filter(Boolean).join("\n");
  return [lead, head, rows.join("; ")].filter(Boolean).join(" ");
}

/** How the source is named in the message: its path relative to the place when
 *  it is inside it, else just the file name (a picture from elsewhere on the host). */
export function sourceName(path: string, root: string): string {
  const base = root.replace(/\/+$/, "");
  const p = path.trim();
  if (p.startsWith("/")) return p.startsWith(base + "/") ? p.slice(base.length + 1) : (p.split("/").pop() ?? p);
  return p.replace(/^(\.\/)+/, "");
}
