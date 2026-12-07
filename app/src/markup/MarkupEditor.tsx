// The image markup editor (docs/proposals/chat-image-markup.md): a modal over
// the chat that draws on an image the agent showed and hands a flattened PNG
// back. Plain canvas, no library. The model and the drawing are `model.ts`
// (pure); this file is the pointer handling and the chrome.
//
// The image is an <img> under a transparent <canvas> that holds only the
// marks, at a preview size; the export redraws the same ops at full size.
// Escape is `useEscape`'s (a pin's note field closes first, then the marks'
// discard is confirmed), never a keydown listener of its own (AGENTS.md).
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent as RPointerEvent } from "react";
import * as Icons from "../icons";
import { useEscape } from "../useEscape";
import {
  COLORS, COLOR_NAMES, MIN_DRAG, addOp, canRedo, canUndo, clearDoc, draw, emptyDoc, isDirty, markupText, pinNumbers, pinRadius, pinsOf, previewSize, redo, setPinNote, strokeWidth, textSize, undo, workSize,
  type Doc, type Op, type Pt, type Size, type Tool,
} from "./model";
import { markupName, renderPng } from "./exportpng";
import "./MarkupEditor.css";

/** What the editor opens on: the picture the chat holds (its `data:` URI, built
 *  from the host's base64, never a URL) and how the message names it. */
export type MarkupSource = { dataUri: string; mime: string; label: string; source: string };
export type MarkupResult = { blob: Blob; name: string; text: string };

type Loaded = { status: "loading" } | { status: "err"; msg: string } | { status: "ready"; img: HTMLImageElement; work: Size };

const TOOLS: { tool: Tool; label: string; key: string; icon: (p: { size?: number }) => React.ReactNode }[] = [
  { tool: "pen", label: "Pen", key: "p", icon: (p) => <Icons.Pencil {...p} /> },
  { tool: "arrow", label: "Arrow", key: "a", icon: (p) => <Icons.ArrowUpRight {...p} /> },
  { tool: "rect", label: "Rectangle", key: "r", icon: (p) => <Icons.Square {...p} /> },
  { tool: "ellipse", label: "Ellipse", key: "o", icon: (p) => <Icons.Circle {...p} /> },
  { tool: "text", label: "Text label", key: "t", icon: (p) => <Icons.TypeIcon {...p} /> },
  { tool: "pin", label: "Numbered pin", key: "n", icon: (p) => <Icons.MapPin {...p} /> },
];

/** The text a label or a pin's note is being typed into: an <input> over the picture. */
type Field = { kind: "text" | "pin"; at: Pt; index: number };

export function MarkupEditor(props: {
  src: MarkupSource;
  /** Whether the harness takes line breaks in a message (`sendRulesFor`). */
  lineBreaks: boolean;
  /** The composer's rule for the message this would be (`attachProblem`), in words. */
  problem: (text: string) => string | null;
  /** Why Add to message is off, or null. */
  addOff: string | null;
  /** Send now: null when it is not offered (the message box holds something),
   *  else why it is off (a prompt is waiting) or null. */
  send: { off: string | null } | null;
  onAdd: (r: MarkupResult) => void;
  onSend: (r: MarkupResult) => void;
  onClose: () => void;
}) {
  const { src } = props;
  const [loaded, setLoaded] = useState<Loaded>({ status: "loading" });
  const [doc, setDoc] = useState<Doc>(emptyDoc);
  const [tool, setTool] = useState<Tool>("pen");
  const [color, setColor] = useState<string>(COLORS[0]);
  const [comment, setComment] = useState("");
  const [words, setWords] = useState<string | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [field, setField] = useState<Field | null>(null);
  const fieldText = useRef("");
  // The field being typed in, mirrored in a ref: a blur from a field that a click has
  // already replaced must not close the new one.
  const fieldRef = useRef<Field | null>(null);
  // With no field the keyboard goes back to the dialog, or its shortcuts (P, A, T, ⌘Z…) are dead.
  const openField = (f: Field | null) => { fieldRef.current = f; fieldText.current = ""; setField(f); if (!f) root.current?.focus({ preventScroll: true }); };
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const live = useRef<Op | null>(null);
  const drag = useRef<{ id: number; a: Pt } | null>(null);
  const penDown = useRef(false);
  const [fit, setFit] = useState<{ w: number; h: number } | null>(null);

  // Decode the picture and pick the working size (`workSize`: ≤ 16 MP; an SVG at 2048).
  useEffect(() => {
    let alive = true;
    const img = new Image();
    img.src = src.dataUri;
    img.decode().then(() => {
      if (!alive) return;
      const work = workSize({ w: img.naturalWidth, h: img.naturalHeight }, src.mime === "image/svg+xml");
      setLoaded(work ? { status: "ready", img, work } : { status: "err", msg: "This image has no size to draw on." });
    }).catch(() => { if (alive) setLoaded({ status: "err", msg: "This image could not be decoded." }); });
    return () => { alive = false; };
  }, [src.dataUri, src.mime]);

  // Focus the dialog, and give the focus back to what had it.
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    root.current?.focus({ preventScroll: true });
    return () => { if (before && document.contains(before)) before.focus({ preventScroll: true }); };
  }, []);

  const work = loaded.status === "ready" ? loaded.work : null;
  const preview = work ? previewSize(work) : null;

  // The picture as big as the stage allows (up to 3× for a small one).
  useLayoutEffect(() => {
    const el = stage.current;
    if (!el || !work) return;
    const measure = () => {
      const k = Math.min(3, Math.min(el.clientWidth / work.w, el.clientHeight / work.h));
      if (k > 0) setFit({ w: Math.floor(work.w * k), h: Math.floor(work.h * k) });
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [work]);

  const redraw = useCallback(() => {
    const c = canvas.current;
    const ctx = c?.getContext("2d");
    if (!c || !ctx || !preview) return;
    ctx.clearRect(0, 0, c.width, c.height);
    draw(ctx, live.current ? [...doc.now, live.current] : doc.now, preview.scale);
  }, [doc, preview]);
  useEffect(redraw, [redraw, loaded]);

  const toImg = (e: RPointerEvent): Pt => {
    const r = canvas.current!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * work!.w, y: ((e.clientY - r.top) / r.height) * work!.h, ...(e.pointerType === "pen" ? { p: e.pressure } : {}) };
  };
  const commit = (op: Op) => { live.current = null; setDoc((d) => addOp(d, op)); setConfirm(false); setWords(null); };

  /** The document with the open field's text in it: a label, or the pin's note. */
  const withField = (d: Doc, f: Field | null, value: string): Doc => {
    const v = value.trim();
    if (!f || !work || !v) return d;
    return f.kind === "text" ? addOp(d, { k: "text", color, size: textSize(work), at: f.at, s: v }) : setPinNote(d, f.index, v);
  };
  /** Finish the open field: its text becomes a label, or the pin's note. */
  const closeField = (keep: boolean) => {
    const f = fieldRef.current, value = fieldText.current;
    openField(null);
    if (keep && f) { setDoc((d) => withField(d, f, value)); setConfirm(false); }
  };

  const onDown = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (!work || busy) return;
    if (e.pointerType === "mouse" && e.button !== 0) return;
    // Palm rejection: a hand resting beside a pen is not a mark. A touch while a
    // pen is down is ignored, and a pen that lands while a touch stroke is live
    // takes over: that stroke was the palm's and is dropped.
    if (e.pointerType === "touch" && penDown.current) return;
    if (e.pointerType === "pen") { penDown.current = true; if (drag.current) { drag.current = null; live.current = null; } }
    else if (drag.current) return;
    // A pointer that is gone (or a synthetic one) cannot be captured; the stroke still draws.
    try { e.currentTarget.setPointerCapture(e.pointerId); } catch { /* no active pointer to capture */ }
    e.preventDefault();
    const a = toImg(e);
    if (tool === "text" || tool === "pin") {
      // A click places a label or a pin and opens its field. A pin is a mark at
      // once (its number shows); its note follows in the field.
      const base = withField(doc, fieldRef.current, fieldText.current).now.length;
      closeField(true);
      if (tool === "pin") commit({ k: "pin", color, r: pinRadius(work), at: a, note: "" });
      openField({ kind: tool, at: a, index: base });
      return;
    }
    drag.current = { id: e.pointerId, a };
    const w = strokeWidth(work);
    live.current = tool === "pen" ? { k: "pen", color, w, pts: [a] } : { k: tool as "arrow" | "rect" | "ellipse", color, w, a, b: a };
    redraw();
  };
  const onMove = (e: RPointerEvent<HTMLCanvasElement>) => {
    const d = drag.current, op = live.current;
    if (!d || !op || e.pointerId !== d.id) return;
    if (op.k === "pen") {
      const more = e.nativeEvent.getCoalescedEvents?.() ?? [];
      for (const ev of more.length ? more : [e.nativeEvent]) op.pts.push(toImg({ clientX: ev.clientX, clientY: ev.clientY, pointerType: e.pointerType, pressure: ev.pressure } as RPointerEvent));
    } else if (op.k === "arrow" || op.k === "rect" || op.k === "ellipse") op.b = toImg(e);
    redraw();
  };
  const onUp = (e: RPointerEvent<HTMLCanvasElement>) => {
    const d = drag.current, op = live.current;
    if (e.pointerType === "pen") penDown.current = false;
    if (!d || e.pointerId !== d.id) return;
    drag.current = null;
    if (!op || !work) return;
    if (op.k === "pen") { if (op.pts.length) commit(op); else { live.current = null; redraw(); } return; }
    if (op.k === "arrow" || op.k === "rect" || op.k === "ellipse") {
      const r = canvas.current!.getBoundingClientRect();
      const moved = Math.hypot(op.b.x - op.a.x, op.b.y - op.a.y) * (r.width / work.w);
      if (moved >= MIN_DRAG) commit(op); else { live.current = null; redraw(); }
    }
  };
  const onCancel = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (e.pointerType === "pen") penDown.current = false;
    if (drag.current?.id !== e.pointerId) return;
    drag.current = null; live.current = null; redraw();
  };

  const text = markupText(src.source, comment, pinsOf(doc.now), pinNumbers(doc.now), props.lineBreaks);
  const problem = props.problem(text);

  const run = async (how: "add" | "send") => {
    if (!work || loaded.status !== "ready" || busy) return;
    // A label or note still being typed counts: pressing Send must not lose it.
    const final = withField(doc, fieldRef.current, fieldText.current);
    const finalText = markupText(src.source, comment, pinsOf(final.now), pinNumbers(final.now), props.lineBreaks);
    const off = how === "send" ? props.send?.off : props.addOff;
    const why = off ?? props.problem(finalText);
    if (why) { setWords(why); return; }
    closeField(true);
    setBusy(true); setWords(null);
    try {
      const blob = await renderPng(loaded.img, work, final.now);
      (how === "send" ? props.onSend : props.onAdd)({ blob, name: markupName(src.source), text: finalText });
    } catch (e) {
      setBusy(false);
      setWords(String(e instanceof Error ? e.message : e));
    }
  };
  // Enter and the primary button: Send now when it is offered and on, else Add.
  const primary: "send" | "add" = props.send && !props.send.off ? "send" : "add";

  useEscape(() => {
    if (busy) return;
    if (fieldRef.current) { openField(null); return; }
    if (isDirty(doc) && !confirm) { setConfirm(true); return; }
    props.onClose();
  });

  const onKey = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    const typing = (e.target as HTMLElement).closest("input, textarea");
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
      if (typing) return;
      e.preventDefault();
      setDoc((d) => (e.shiftKey ? redo(d) : undo(d)));
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); void run(primary); return; }
    if (typing || e.metaKey || e.ctrlKey || e.altKey) return;
    const t = TOOLS.find((x) => x.key === e.key.toLowerCase());
    if (t) { setTool(t.tool); return; }
    const n = Number(e.key);
    if (n >= 1 && n <= COLORS.length) setColor(COLORS[n - 1]);
  };

  const status = confirm ? "Discard your marks? Press Esc again." : words ?? problem;
  return (
    <div className="markup-scrim" role="dialog" aria-modal="true" aria-label={`Mark up ${src.label}`} data-testid="markup" ref={root} tabIndex={-1} onKeyDown={onKey}>
      <div className="markup-box">
        <div className="markup-bar" role="toolbar" aria-label="Markup tools">
          {TOOLS.map((t) => (
            <button key={t.tool} type="button" className="markup-tool" aria-pressed={tool === t.tool} aria-label={t.label} title={`${t.label} (${t.key.toUpperCase()})`}
              data-testid={`markup-tool-${t.tool}`} onClick={() => setTool(t.tool)}>{t.icon({ size: 16 })}</button>
          ))}
          <span className="markup-sep" aria-hidden="true" />
          <div className="markup-swatches" role="radiogroup" aria-label="Colour">
            {COLORS.map((c, i) => (
              <button key={c} type="button" role="radio" aria-checked={color === c} aria-label={COLOR_NAMES[i]} title={`${COLOR_NAMES[i]} (${i + 1})`}
                className="markup-swatch" style={{ background: c }} data-testid={`markup-color-${i}`} onClick={() => setColor(c)} />
            ))}
          </div>
          <span className="markup-sep" aria-hidden="true" />
          <button type="button" className="markup-tool" aria-label="Undo" title="Undo (⌘Z)" disabled={!canUndo(doc)} data-testid="markup-undo" onClick={() => setDoc(undo)}><Icons.Undo2 size={16} /></button>
          <button type="button" className="markup-tool" aria-label="Redo" title="Redo (⇧⌘Z)" disabled={!canRedo(doc)} data-testid="markup-redo" onClick={() => setDoc(redo)}><Icons.Redo2 size={16} /></button>
          <button type="button" className="markup-tool" aria-label="Clear all marks" title="Clear all marks (undo brings them back)" disabled={!isDirty(doc)} data-testid="markup-clear" onClick={() => setDoc(clearDoc)}><Icons.Trash2 size={16} /></button>
        </div>
        <div className="markup-stage" ref={stage}>
          {loaded.status === "loading" && <p className="markup-note">loading image…</p>}
          {loaded.status === "err" && <p className="markup-note err-note" data-testid="markup-err">{loaded.msg}</p>}
          {loaded.status === "ready" && preview && (
            <div className="markup-wrap" style={fit ? { width: fit.w, height: fit.h } : { visibility: "hidden" }} data-testid="markup-wrap">
              <img src={src.dataUri} alt={src.label} draggable={false} />
              <canvas ref={canvas} className="markup-canvas" width={preview.size.w} height={preview.size.h} data-testid="markup-canvas"
                onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onCancel} />
              {field && fit && (
                <input autoFocus className={"markup-field " + field.kind} data-testid="markup-field" type="text" autoComplete="off" spellCheck={false}
                  aria-label={field.kind === "text" ? "Label text" : `Note for pin ${pinNumbers(doc.now).get(field.index) ?? ""}`}
                  placeholder={field.kind === "text" ? "Label" : "Note"}
                  style={{ left: `${(field.at.x / work!.w) * 100}%`, top: `${(field.at.y / work!.h) * 100}%`,
                    ...(field.kind === "text" ? { fontSize: Math.max(12, textSize(work!) * (fit.w / work!.w)), color } : { marginLeft: (pinRadius(work!) + 6) * (fit.w / work!.w) }) }}
                  onChange={(e) => { fieldText.current = e.currentTarget.value; }}
                  onKeyDown={(e) => { if (e.key === "Enter" && !e.metaKey && !e.ctrlKey && !e.nativeEvent.isComposing) { e.preventDefault(); e.stopPropagation(); closeField(true); } }}
                  onBlur={() => { if (fieldRef.current === field) closeField(true); }} />
              )}
            </div>
          )}
        </div>
        <div className="markup-foot">
          <label className="markup-comment">
            <span className="sr-only">Comment (optional)</span>
            <input type="text" value={comment} placeholder="Comment (optional)" autoComplete="off" spellCheck={false} data-testid="markup-comment"
              onChange={(e) => { setComment(e.currentTarget.value); setWords(null); }} />
          </label>
          <button type="button" className="ctrl" onClick={() => (isDirty(doc) && !confirm ? setConfirm(true) : props.onClose())} disabled={busy} data-testid="markup-cancel">Cancel</button>
          {props.send && (
            <button type="button" className={"ctrl" + (primary === "send" ? " markup-go" : "")} onClick={() => void run("send")} disabled={busy || loaded.status !== "ready"} data-testid="markup-send"
              aria-disabled={props.send.off ? true : undefined} title={props.send.off ?? "Send the marked image to the agent now"}>Send now</button>
          )}
          <button type="button" className={"ctrl" + (primary === "add" ? " markup-go" : "")} onClick={() => void run("add")} disabled={busy || loaded.status !== "ready"} data-testid="markup-add"
            title={props.addOff ?? "Attach the marked image to your message"}>{busy ? "Preparing…" : "Add to message"}</button>
        </div>
        <p className={"markup-status" + (status && !confirm ? " warn" : "")} role="status" aria-live="polite" data-testid="markup-status">{status ?? " "}</p>
      </div>
    </div>
  );
}
