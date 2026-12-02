// Images written as raw HTML in a markdown document.
//
// `<picture>`, `<img>`, and the `<p align="center">` / `<div>` / `<a href>`
// that READMEs wrap them in. This is IMAGE support, not HTML support: a
// fragment is drawn only when every element in it is one of those and it holds
// at least one image; anything else is refused (`null`) and the caller shows
// the literal text, as it always did.
//
// WHY THE DOCK MAY DO THIS. The dock renders in the app's own `tauri://`
// webview, which is why `markdown.tsx` showed all raw HTML as text
// (`2026-08-03-files-viewer` D2). That rule is about INJECTING a document's
// HTML. Nothing here does: the fragment is parsed by `DOMParser` into an INERT
// document (no browsing context: nothing in it runs, loads or fetches) and
// React elements are CONSTRUCTED from what the allow-list names. No
// `innerHTML`, no `dangerouslySetInnerHTML`, and no attribute is copied from
// the document: the only values that reach an element are a validated number
// for `width`/`height`, a class chosen here for `align`, and a link target that
// went through `safeHref`. An image is the host's `renderImage` — the SAME call
// `![alt](src)` makes, so a path resolves, a remote URL is a note and `data:`
// is refused by one rule.
//
// ONE MODULE for the dock and the browser docs viewer (`app/viewer/rawhtml.tsx`
// imports the helpers below). `app/src` never imports from `app/viewer`.
//
// ── WHAT marked.lexer ACTUALLY PRODUCES (marked 18.0.7, measured) ───────────
// The handling below follows these, not CommonMark's rules.
//   <picture> on its own lines, no blank line     1 html token (block), whole
//   <picture> with a blank line inside            html "<picture>\n<source…>",
//                                                 space "\n\n",
//                                                 html "<img…>\n</picture>\n"
//   `Hello <img src width=20> world`              paragraph [text, html (inline)
//                                                 "<img…>", text]
//   <p align="center"><img height="50"></p>       1 html token (block), whole
//   <div align="center">\n <img>\n</div>          1 html token (block), whole
//   <div …> blank <img> blank </div>              html "<div …>", space,
//                                                 html "<img…>", space,
//                                                 html "</div>"
//   `See <a href><img></a> ok`                    paragraph [text, html "<a …>",
//                                                 html "<img>", html "</a>", text]
//   <a href><img></a> alone on a line             a PARAGRAPH (not an html
//                                                 block): [html "<a …>",
//                                                 html "<img>", html "</a>"]
//   a badge row  <a><img></a> <a><img></a>        one paragraph: the three-token
//                                                 run, text " ", the three again
//   <div align="center"> then a paragraph         html "<div …>", space,
//                                                 paragraph (unbalanced: stays text)
// So three shapes arrive split: an inline/paragraph `<a>` (three tokens), a
// block wrapper with a blank line inside, and the unbalanced opener. `joinRuns`
// (markdown.tsx) re-joins ONLY a run that opens `a`/`picture`/`p`/`div` and
// reaches its own closing tag through html and blank tokens alone; anything
// that meets another token type first is left exactly as marked split it.
import { createElement, useEffect, useState, type ReactNode } from "react";

export type Appearance = "light" | "dark";
export type ImgSize = { width?: number; height?: number };

/** The page's own light/dark: the computed `color-scheme` of `<html>`, which
 *  every theme in `tokens.css` sets (`:root` is dark, the light themes switch
 *  it). The same read for the app and for the viewer page, which loads the same
 *  tokens and sets no theme of its own, so it is dark. NOT the OS: a user on a
 *  light theme in a dark macOS gets the light picture. */
export function pageAppearance(root: HTMLElement = document.documentElement): Appearance {
  try {
    const parts = getComputedStyle(root).colorScheme.split(/\s+/);
    return parts.includes("light") && !parts.includes("dark") ? "light" : "dark";
  } catch {
    return "dark";
  }
}

/** `pageAppearance`, kept current: `[data-theme]` is written by the app's
 *  `applySettings` for every path that changes the theme (Settings, a system
 *  light/dark flip, a profile), so one observer on `<html>` sees all of them. */
export function useAppearance(): Appearance {
  const [a, setA] = useState<Appearance>(() => pageAppearance());
  useEffect(() => {
    const root = document.documentElement;
    const sync = () => setA(pageAppearance(root));
    sync();
    const mo = new MutationObserver(sync);
    mo.observe(root, { attributes: true, attributeFilter: ["data-theme"] });
    return () => mo.disconnect();
  }, []);
  return a;
}

/** `(prefers-color-scheme: dark)` → "dark". Exactly that query and nothing
 *  else: a `min-width`, a list, an `and` clause or a `not` is `null`, and the
 *  caller falls back to the `<img>`. */
export function colorSchemeOf(media: string | null): Appearance | null {
  const m = /^\s*\(\s*prefers-color-scheme\s*:\s*(light|dark)\s*\)\s*$/i.exec(media ?? "");
  return m ? (m[1].toLowerCase() as Appearance) : null;
}

/** The first URL of a `srcset`. A candidate is `url [descriptor]`, split on
 *  commas; a URL holding a comma is not supported (and fails safe: it is a
 *  wrong path, which renders as a note). */
export function firstSrcsetUrl(srcset: string | null): string | null {
  const first = (srcset ?? "").split(",")[0]?.trim().split(/\s+/)[0] ?? "";
  return first || null;
}

/** `width="160"` → 160. Digits only: `100%`, `10em` and `calc()` are ignored. */
export function imgSize(el: Element): ImgSize {
  const size: ImgSize = {};
  for (const k of ["width", "height"] as const) {
    const v = el.getAttribute(k);
    if (v !== null && /^\d{1,5}$/.test(v.trim())) {
      const n = Number(v.trim());
      if (n > 0) size[k] = n;
    }
  }
  return size;
}

/** An inert document for a fragment, or null when the parser itself throws. */
export function parseFragment(raw: string): Document | null {
  try {
    return new DOMParser().parseFromString(raw, "text/html");
  } catch {
    return null;
  }
}

/** The source a `<picture>` shows: the first `<source>` whose `media` is
 *  exactly a `prefers-color-scheme` query for this appearance, taking its
 *  `srcset`'s first URL; else the `<img>`'s own `src`. `null` when there is no
 *  `<img>` (a picture without one draws nothing) or the choice is empty. */
export function pictureChoice(picture: Element, appearance: Appearance): { img: Element; src: string } | null {
  let img: Element | null = null;
  let chosen: string | null = null;
  for (const c of Array.from(picture.children)) {
    const tag = c.localName.toLowerCase();
    if (tag === "img") { img ??= c; continue; }
    if (tag !== "source") continue;
    if (chosen === null && colorSchemeOf(c.getAttribute("media")) === appearance) {
      chosen = firstSrcsetUrl(c.getAttribute("srcset"));
    }
  }
  if (!img) return null;
  return { img, src: chosen ?? img.getAttribute("src") ?? "" };
}

export type ImageHtmlHooks = {
  appearance: Appearance;
  /** The host's `renderImage`: the one image policy. */
  image: (src: string, alt: string, title: string | null, size: ImgSize) => ReactNode;
  /** A link around images; `kids` are the images. `href` has passed `safeHref`. */
  link: (href: string, kids: ReactNode, key: string) => ReactNode;
  /** A link whose scheme is refused: shown, never linked. */
  blocked: (href: string, kids: ReactNode, key: string) => ReactNode;
  safeHref: (href: string) => string | undefined;
};

const MAX_DEPTH = 6;
const MAX_NODES = 200;
const ALIGN = new Set(["center", "left", "right"]);

/** A fragment made only of images and their wrappers, as elements; `null` when
 *  it holds anything else (the caller shows the text) or no image at all. */
export function renderImageHtml(raw: string, hooks: ImageHtmlHooks): ReactNode | null {
  const doc = parseFragment(raw);
  if (!doc) return null;
  let images = 0;
  let budget = MAX_NODES;
  const REFUSED = Symbol("refused");

  const walk = (node: Node, key: string, depth: number): ReactNode | typeof REFUSED | null => {
    if (budget-- <= 0 || depth > MAX_DEPTH) return REFUSED;
    if (node.nodeType === Node.TEXT_NODE) return (node.nodeValue ?? "").trim() === "" ? null : REFUSED;
    if (node.nodeType === Node.COMMENT_NODE) return null;
    if (node.nodeType !== Node.ELEMENT_NODE) return REFUSED;
    const el = node as Element;
    if (el.namespaceURI !== "http://www.w3.org/1999/xhtml") return REFUSED;
    const tag = el.localName.toLowerCase();

    if (tag === "img") {
      images++;
      return <span key={key} className="md-rawimg-img">{hooks.image(el.getAttribute("src") ?? "", el.getAttribute("alt") ?? "", el.getAttribute("title"), imgSize(el))}</span>;
    }
    if (tag === "picture") {
      const pick = pictureChoice(el, hooks.appearance);
      if (!pick) return REFUSED;
      for (const c of Array.from(el.childNodes)) {
        const ok = c.nodeType === Node.COMMENT_NODE ||
          (c.nodeType === Node.TEXT_NODE && (c.nodeValue ?? "").trim() === "") ||
          (c.nodeType === Node.ELEMENT_NODE && ["img", "source"].includes((c as Element).localName.toLowerCase()));
        if (!ok) return REFUSED;
      }
      images++;
      return <span key={key} className="md-rawimg-img">{hooks.image(pick.src, pick.img.getAttribute("alt") ?? "", pick.img.getAttribute("title"), imgSize(pick.img))}</span>;
    }
    if (tag === "a" || tag === "p" || tag === "div") {
      const kids: ReactNode[] = [];
      for (const [i, c] of Array.from(el.childNodes).entries()) {
        const r = walk(c, `${key}-${i}`, depth + 1);
        if (r === REFUSED) return REFUSED;
        if (r !== null) kids.push(r);
      }
      if (kids.length === 0) return REFUSED; // an unbalanced opener, or a wrapper holding nothing we draw
      if (tag === "a") {
        const rawHref = el.getAttribute("href") ?? "";
        const href = hooks.safeHref(rawHref);
        return href ? hooks.link(href, kids, key) : hooks.blocked(rawHref, kids, key);
      }
      const align = (el.getAttribute("align") ?? "").trim().toLowerCase();
      return createElement("span", { key, className: "md-rawimg-wrap" + (ALIGN.has(align) ? ` md-rawimg-${align}` : "") }, kids);
    }
    return REFUSED;
  };

  const out: ReactNode[] = [];
  for (const [i, n] of Array.from(doc.body.childNodes).entries()) {
    const r = walk(n, `i${i}`, 0);
    if (r === REFUSED) return null;
    if (r !== null) out.push(r);
  }
  return images > 0 ? out : null;
}
