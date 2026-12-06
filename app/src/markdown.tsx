// Markdown → React nodes.
//
// `marked` is used for its LEXER ONLY (`marked.lexer`) — it hands back a token
// tree and every DOM node below is one we construct. Nothing here touches
// `dangerouslySetInnerHTML`, so a hostile README cannot inject markup or script
// and no sanitizer is needed. That is the whole reason for taking the token
// stream instead of `marked.parse()`'s HTML string.
//
// Raw HTML in the source is rendered as literal text (visible, inert) rather
// than dropped — EXCEPT images. A host that passes `htmlImages` also gets
// `<img>`, `<picture>` and their `<p>`/`<div align>`/`<a>` wrappers drawn as the
// images they are (`htmlimg.tsx`: an inert parse, elements constructed from an
// allow-list, every image through `renderImage`). Anything else in raw HTML,
// and any fragment that holds more than images, is still the literal text.
import { marked, type Token, type Tokens } from "marked";
import { Fragment, memo, useEffect, useMemo, type ReactNode } from "react";
import { CodeBlock } from "./CodeView";
import { renderImageHtml, type Appearance, type ImgSize } from "./htmlimg";
import { codeSpanHit, textHits, type DocPathHit, type PathLinks } from "./mdpaths";
import type { PathHit } from "./termlinks";

export type MarkdownProps = {
  src: string;
  /** Relative image sources land here — the viewer loads them off disk. */
  renderImage?: (src: string, alt: string, title: string | null, size?: ImgSize) => ReactNode;
  /**
   * Draw raw-HTML images (`<img>`, `<picture>`, and the `<p>`/`<div>`/`<a>`
   * that wrap only them) through `renderImage`, choosing a `<picture>`'s
   * `prefers-color-scheme` source by this appearance — the APP's theme, which
   * the host passes and re-passes when it changes. Needs `renderImage`. Absent:
   * all raw HTML is literal text. `renderHtml`, when given, decides first.
   */
  htmlImages?: Appearance;
  /** Link activation. `href` is verbatim from the doc (may be relative). */
  onLink?: (href: string) => void;
  /** Why a link goes nowhere (it names no file there is): it is drawn dim, with
   *  this as its tooltip. `null`: an ordinary link. */
  linkNote?: (href: string) => string | null;
  /**
   * Raw HTML in the source. DEFAULT is to render it as literal, visible, inert
   * text (`2026-08-03-files-viewer` D2). That rule protects the dock, which
   * renders inside the app's own `tauri://` webview, where a document's HTML
   * would be a code-execution path INTO the app — so the dock never hands raw
   * HTML to a renderer, and its one exception, IMAGES (`htmlImages`), builds
   * elements from an inert parse and copies no attribute from the document.
   *
   * The browser viewer is a different place and takes a wider policy: a separate loopback origin behind a per-launch token,
   * under `default-src 'none'; script-src 'self'` with no `'unsafe-inline'`,
   * where a `<script>` or an `onerror=` in a document is already inert. There,
   * a `<p align="center"><img src="logo.svg"></p>` — the way half the READMEs
   * in the world centre a logo — showing as a code block is just a viewer that
   * cannot read its own documents. The viewer supplies a sanitiser here
   * (`app/viewer/rawhtml.tsx`), exactly as it supplies `renderImage`.
   *
   * `where` says which position the token was in, because the inert fallback
   * differs: a `<span>` inline, a `<pre>` in block position.
   */
  renderHtml?: (raw: string, where: "inline" | "block") => ReactNode;
  /**
   * Container class, default `"md"`. The dock renders one document per
   * `Markdown`; the browser viewer renders one TOP-LEVEL BLOCK per `Markdown`
   * so it can replace only the blocks whose source changed. It therefore needs
   * its blocks NOT to be `.md` — that rule carries the padding, the reading
   * measure, the `--md-s*` scale and `> *:first-child { margin-top: 0 }`, all
   * of which are properties of the document and would be applied once per
   * block. The viewer puts `.md` on the document wrapper instead (the custom
   * properties inherit) and passes its own class here.
   */
  className?: string;
  /**
   * File paths in the prose become links (see `mdpaths.ts`). Absent — the
   * browser viewer, Claude's read, a run report — and nothing is mined.
   */
  pathLinks?: PathLinks;
};

/** The renderer's own state: `found` collects every path candidate it drew,
 *  which IS the extraction — see mdpaths.ts on why there is no second walk. */
type Ctx = MarkdownProps & {
  found?: Set<string>;
  /** Heading text → id, for THIS render of the document (`createSlugger`). */
  slug: (text: string) => string;
};

// marked's lexer leaves character references encoded in `text` tokens (it
// escapes at render time, which we skip). Decode them so prose reads right: the
// named ones documents use, and any numeric one. An unknown name is left alone.
const ENT: Record<string, string> = {
  "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#39;": "'", "&apos;": "'", "&nbsp;": " ",
  "&copy;": "©", "&hellip;": "…", "&mdash;": "—", "&ndash;": "–", "&reg;": "®", "&trade;": "™",
  "&laquo;": "«", "&raquo;": "»", "&middot;": "·", "&deg;": "°", "&plusmn;": "±", "&times;": "×",
};
const decode = (s: string) =>
  s.replace(/&(?:#(\d{1,7})|#[xX]([0-9a-fA-F]{1,6})|[a-z]+);/g, (m, dec?: string, hex?: string) => {
    if (dec) return codePoint(Number(dec));
    if (hex) return codePoint(parseInt(hex, 16));
    return ENT[m] ?? m;
  });

/** A numeric reference's character. One that names none (NUL, a surrogate,
 *  past U+10FFFF) is U+FFFD, as CommonMark has it: `fromCodePoint` THROWS on
 *  the last, and a throw here takes the pane with it. */
const codePoint = (n: number) =>
  n === 0 || n > 0x10ffff || (n >= 0xd800 && n <= 0xdfff) ? "\ufffd" : String.fromCodePoint(n);

/**
 * What may appear in a rendered `href`. The click handler alone is NOT a
 * boundary: a middle-click fires `auxclick` with no `click`, so
 * `preventDefault()` never runs and the WebView follows the attribute. Anything
 * that is not http(s), a relative path, or an in-document anchor therefore gets
 * NO href at all — it renders as inert text carrying its own label.
 */
export function safeHref(href: string): string | undefined {
  const h = href.trim();
  if (!h) return undefined;
  if (h.startsWith("#")) return h;
  // A scheme-looking prefix is only allowed if it is http(s).
  if (/^[a-z][a-z0-9+.-]*:/i.test(h)) return /^https?:/i.test(h) ? h : undefined;
  // Protocol-relative ("//host/x") is a URL, not a repo path.
  if (h.startsWith("//")) return undefined;
  return h; // relative path — resolved against the doc's dir by the caller
}

/**
 * A `mailto:` target. `safeHref` refuses it and must keep refusing it, but an
 * address is not a hazard worth a warning: marked's GFM autolinker makes a link
 * of every bare email, so drawing it as a struck-through "blocked link" marked
 * up ordinary prose. Such a link renders as plain text (no href, no strike),
 * the address as its title; every OTHER refused scheme keeps `.md-link-blocked`.
 */
export function isMailto(href: string): boolean {
  return /^mailto:/i.test(href.trim());
}

/** GitHub-style heading slug, so `[x](#some-heading)` has something to hit. */
function slugify(text: string): string {
  return text.toLowerCase().trim()
    .replace(/[^\w\s-]/g, "")
    .replace(/\s+/g, "-")
    .replace(/-+/g, "-");
}

/**
 * Slugify with GitHub-style de-duplication: the second "Overview" heading in
 * one document gets `overview-1`, the third `overview-2`, and never an id a
 * heading already took ("Overview 1"). The counter belongs to one RENDER of one
 * document: kept any longer, a re-render would number the same headings on.
 */
function createSlugger(): (text: string) => string {
  const seen = new Map<string, number>();
  return (text: string) => {
    const base = slugify(text);
    let n = seen.get(base) ?? 0;
    let id = base;
    while (seen.has(id)) id = `${base}-${++n}`;
    seen.set(base, n);
    seen.set(id, seen.get(id) ?? 0);
    return id;
  };
}

// Recursion guard. `**`×4000 in an 8 KB file lexes fine and then blows the
// stack in the renderer — and the boundary above App would then replace the
// whole window with its crash screen. Past this depth we stop descending and print the raw
// text, which is ugly but bounded.
const MAX_DEPTH = 40;

// ── raw-HTML images ───────────────────────────────────────────────────────
/** A run of tokens marked split that is really ONE fragment: see `joinRuns`. */
type Joined = Tokens.HTML & { parts?: Token[] };
const OPENER = /^\s*<(a|picture|p|div)\b[^>]*>/i;
const MAX_RUN = 12;
const closes = (raw: string, name: string) => new RegExp(`</${name}\\s*>`, "i").test(raw);

/**
 * marked splits an `<a href><img></a>` into three html tokens, and a
 * `<picture>`/`<div>` with a blank line inside into html, space, html
 * (`htmlimg.tsx` lists what was measured). With `htmlImages` on, an opener of
 * `a`/`picture`/`p`/`div` that has no closing tag of its own is joined with the
 * tokens up to the one that closes it — but only through html and blank tokens.
 * A run that meets anything else first (the unbalanced `<div align="center">`
 * above a paragraph) is left exactly as marked split it. The joined token keeps
 * its `parts`, so a refusal falls back to each piece's own literal text.
 */
function joinRuns(tokens: Token[], ctx: Ctx): Token[] {
  if (!ctx.htmlImages || !ctx.renderImage) return tokens;
  const out: Token[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    const m = t.type === "html" ? OPENER.exec((t as Tokens.HTML).raw) : null;
    if (m && !closes((t as Tokens.HTML).raw, m[1])) {
      let end = -1;
      for (let j = i + 1; j < tokens.length && j <= i + MAX_RUN; j++) {
        const u = tokens[j];
        const raw = (u as Tokens.Generic).raw ?? "";
        if (u.type === "space" || (u.type === "text" && raw.trim() === "")) continue;
        if (u.type !== "html") break;
        if (closes(raw, m[1])) { end = j; break; }
      }
      if (end > i) {
        const parts = tokens.slice(i, end + 1);
        const joined: Joined = { ...(t as Tokens.HTML), raw: parts.map((p) => (p as Tokens.Generic).raw ?? "").join(""), parts };
        out.push(joined);
        i = end;
        continue;
      }
    }
    out.push(t);
  }
  return out;
}

/** A raw-HTML fragment as the host wants it, or null for the literal text.
 *  `renderHtml` (the viewer's wider policy) decides first; then, with
 *  `htmlImages`, the image-only reading. */
function rawHtml(raw: string, where: "inline" | "block", ctx: Ctx, k: string): ReactNode | null {
  const own = ctx.renderHtml?.(raw, where);
  if (own != null) return own;
  const image = ctx.renderImage;
  if (!ctx.htmlImages || !image) return null;
  return renderImageHtml(raw, {
    appearance: ctx.htmlImages,
    // The ONE image policy: the call `![alt](src)` makes.
    image: (src, alt, title, size) => image(src, alt, title, size) ?? <em>{alt}</em>,
    safeHref,
    link: (href, kids, key) => {
      const gone = ctx.linkNote?.(href) ?? null;
      return (
        <a key={`${k}-${key}`} className={gone ? "md-link gone" : "md-link"} href={href} title={gone ?? href}
           onClick={(e) => { e.preventDefault(); ctx.onLink?.(href); }}
           onAuxClick={(e) => e.preventDefault()}>
          {kids}
        </a>
      );
    },
    blocked: (href, kids, key) => isMailto(href) ? (
      <span key={`${k}-${key}`} title={href.trim().replace(/^mailto:/i, "")}>{kids}</span>
    ) : (
      <span key={`${k}-${key}`} className="md-link-blocked" title={`blocked link: ${href}`}>{kids}</span>
    ),
  });
}

// ── inline ────────────────────────────────────────────────────────────────
function inline(tokens: Token[] | undefined, ctx: Ctx, keyBase = "i", depth = 0): ReactNode {
  if (!tokens) return null;
  if (depth > MAX_DEPTH) return tokens.map((t) => (t as Tokens.Generic).raw ?? "").join("");
  return joinRuns(tokens, ctx).map((t, i) => {
    const k = `${keyBase}-${i}`;
    switch (t.type) {
      case "text": {
        const tt = t as Tokens.Text;
        return tt.tokens ? <span key={k}>{inline(tt.tokens, ctx, k, depth + 1)}</span> : pathText(decode(tt.text), ctx, k);
      }
      case "escape":
        return decode((t as Tokens.Escape).text);
      case "strong":
        return <strong key={k}>{inline((t as Tokens.Strong).tokens, ctx, k, depth + 1)}</strong>;
      case "em":
        return <em key={k}>{inline((t as Tokens.Em).tokens, ctx, k, depth + 1)}</em>;
      case "del":
        return <del key={k}>{inline((t as Tokens.Del).tokens, ctx, k, depth + 1)}</del>;
      case "codespan": {
        // Verbatim: marked 18 does not escape a code span, and a reference in
        // one is the text someone wrote to show a reference.
        const text = (t as Tokens.Codespan).text;
        const code = <code key={k} className="md-code-inline">{text}</code>;
        const h = ctx.pathLinks ? codeSpanHit(text) : null;
        if (!h) return code;
        ctx.found?.add(h.path);
        const hits = ctx.pathLinks!.answers.get(h.path);
        return hits?.length ? pathLink(hits, h, code, ctx.pathLinks!, k) : code;
      }
      case "br":
        return <br key={k} />;
      case "checkbox":
        return null; // drawn from the list item's `task`/`checked`, not inline
      case "link": {
        const lt = t as Tokens.Link;
        const href = safeHref(lt.href);
        if (!href) {
          // Refused scheme (file:, data:, vbscript:, a custom app scheme…).
          // Shown, never linked — and the URL is visible so the reader can
          // judge it themselves. A mailto: is only text (see `isMailto`).
          if (isMailto(lt.href)) {
            return (
              <span key={k} title={lt.href.trim().replace(/^mailto:/i, "")}>
                {inline(lt.tokens, ctx, k, depth + 1)}
              </span>
            );
          }
          return (
            <span key={k} className="md-link-blocked" title={`blocked link: ${lt.href}`}>
              {inline(lt.tokens, ctx, k, depth + 1)}
            </span>
          );
        }
        // An authored link's text is not mined: it already goes somewhere.
        const inner: Ctx = { ...ctx, pathLinks: undefined };
        const gone = ctx.linkNote?.(href) ?? null;
        return (
          <a
            key={k}
            className={gone ? "md-link gone" : "md-link"}
            href={href}
            title={gone ?? lt.title ?? lt.href}
            onClick={(e) => { e.preventDefault(); ctx.onLink?.(href); }}
            onAuxClick={(e) => e.preventDefault()}
          >
            {inline(lt.tokens, inner, k, depth + 1)}
          </a>
        );
      }
      case "image": {
        const it = t as Tokens.Image;
        return <span key={k}>{ctx.renderImage?.(it.href, it.text, it.title ?? null) ?? <em>{it.text}</em>}</span>;
      }
      case "html": {
        // literal, inert — see the file header — unless a host supplies its own
        // policy. `?? literal` means a sanitiser that refuses a fragment gets
        // the honest fallback rather than dropping the document's content.
        const raw = (t as Tokens.HTML).raw;
        const own = rawHtml(raw, "inline", ctx, k);
        if (own != null) return <span key={k}>{own}</span>;
        const parts = (t as Joined).parts;
        if (parts) return <span key={k}>{parts.map((p, j) => <span key={j} className="md-rawhtml">{(p as Tokens.Generic).raw}</span>)}</span>;
        return <span key={k} className="md-rawhtml">{raw}</span>;
      }
      default:
        return <span key={k}>{decode((t as Tokens.Generic).raw ?? "")}</span>;
    }
  });
}

// ── path links ────────────────────────────────────────────────────────────
/** A run of prose with every ANSWERED path in it as a link. Nothing answered
 *  (no host, pending, names nothing) returns the string untouched — the same
 *  node as before this existed, so an answer arriving changes styling only. */
function pathText(text: string, ctx: Ctx, k: string): ReactNode {
  const pl = ctx.pathLinks;
  if (!pl) return text;
  const out: ReactNode[] = [];
  let at = 0;
  textHits(text).forEach((h, j) => {
    ctx.found?.add(h.path);
    const hits = pl.answers.get(h.path);
    if (!hits?.length) return;
    out.push(text.slice(at, h.start), pathLink(hits, h, text.slice(h.start, h.end), pl, `${k}-p${j}`));
    at = h.end;
  });
  if (!out.length) return text;
  out.push(text.slice(at));
  return <Fragment key={k}>{out}</Fragment>;
}

/** A detected path. Plain click opens it — this is prose, not a terminal, so
 *  no ⌘ — and a name several files share asks which (the host's menu). No
 *  `href`: nothing for a middle-click or a drag to follow. */
function pathLink(hits: DocPathHit[], h: PathHit, label: ReactNode, pl: PathLinks, key: string): ReactNode {
  const at = { line: h.line, col: h.col };
  const title = hits.length === 1
    ? hits[0].rel + (h.line ? `:${h.line}` : "")
    : `${hits.length} files are named ${h.path} — click to choose`;
  return (
    <span
      key={key}
      role="link"
      tabIndex={0}
      className="md-link md-path"
      title={title}
      onClick={(e) => { e.preventDefault(); pl.open(hits, at, { x: e.clientX, y: e.clientY }); }}
      onKeyDown={(e) => {
        if (e.key !== "Enter") return;
        e.preventDefault();
        const r = e.currentTarget.getBoundingClientRect();
        pl.open(hits, at, { x: r.left, y: r.bottom });
      }}
    >
      {label}
    </span>
  );
}

// ── blocks ────────────────────────────────────────────────────────────────
function block(tokens: Token[], ctx: Ctx, keyBase = "b", depth = 0): ReactNode[] {
  const out: ReactNode[] = [];
  if (depth > MAX_DEPTH) return [<pre key="deep" className="md-rawhtml-block">{tokens.map((t) => (t as Tokens.Generic).raw ?? "").join("")}</pre>];
  joinRuns(tokens, ctx).forEach((t, i) => {
    const k = `${keyBase}-${i}`;
    switch (t.type) {
      case "space":
      case "checkbox":
        break; // checkbox: the list item draws its own <input>
      case "heading": {
        const ht = t as Tokens.Heading;
        const d = Math.min(6, Math.max(1, ht.depth));
        const H = (["h1", "h2", "h3", "h4", "h5", "h6"] as const)[d - 1];
        // id + scroll target so in-document links ([x](#heading)) work
        out.push(<H key={k} id={ctx.slug(ht.text)} className={`md-h md-h${d}`}>{inline(ht.tokens, ctx, k)}</H>);
        break;
      }
      case "paragraph":
        out.push(<p key={k} className="md-p">{inline((t as Tokens.Paragraph).tokens, ctx, k)}</p>);
        break;
      case "text": {
        const tt = t as Tokens.Text;
        out.push(<p key={k} className="md-p">{tt.tokens ? inline(tt.tokens, ctx, k) : pathText(decode(tt.text), ctx, k)}</p>);
        break;
      }
      case "code": {
        const ct = t as Tokens.Code;
        out.push(
          <div key={k} className="md-fence">
            {ct.lang ? <div className="md-fence-lang">{ct.lang.split(/\s+/)[0].slice(0, 24)}</div> : null}
            <div className="md-fence-body"><CodeBlock src={ct.text} lang={fenceLang(ct.lang)} gutter={false} /></div>
          </div>,
        );
        break;
      }
      case "blockquote":
        out.push(
          <blockquote key={k} className="md-quote">
            {block((t as Tokens.Blockquote).tokens, ctx, k, depth + 1)}
          </blockquote>,
        );
        break;
      case "list": {
        const lt = t as Tokens.List;
        const items = lt.items.map((it, j) => {
          const flat = lt.loose ? null : itemInline(it.tokens);
          return (
          <li key={`${k}-${j}`} className={it.task ? "md-task" : undefined}>
            {it.task && (
              <input className="md-check" type="checkbox" checked={!!it.checked} readOnly tabIndex={-1} />
            )}
            {/* A TIGHT list item is inline content — wrapping it in <p> would
                push the text onto its own line under the checkbox. Only a
                loose list (blank lines between items) gets paragraphs. */}
            {flat ? inline(flat, ctx, `${k}-${j}`, depth + 1) : block(it.tokens, ctx, `${k}-${j}`, depth + 1)}
          </li>
          );
        });
        out.push(
          lt.ordered
            ? <ol key={k} className="md-list" start={typeof lt.start === "number" ? lt.start : undefined}>{items}</ol>
            : <ul key={k} className="md-list">{items}</ul>,
        );
        break;
      }
      case "table": {
        const tt = t as Tokens.Table;
        out.push(
          <div key={k} className="md-tablewrap">
            <table className="md-table">
              <thead>
                <tr>{tt.header.map((c, j) => (
                  <th key={j} style={c.align ? { textAlign: c.align } : undefined}>{inline(c.tokens, ctx, `${k}-h${j}`)}</th>
                ))}</tr>
              </thead>
              <tbody>
                {tt.rows.map((row, r) => (
                  <tr key={r}>{row.map((c, j) => (
                    <td key={j} style={c.align ? { textAlign: c.align } : undefined}>{inline(c.tokens, ctx, `${k}-${r}-${j}`)}</td>
                  ))}</tr>
                ))}
              </tbody>
            </table>
          </div>,
        );
        break;
      }
      case "hr":
        out.push(<hr key={k} className="md-hr" />);
        break;
      case "html": {
        const raw = (t as Tokens.HTML).raw;
        const own = rawHtml(raw, "block", ctx, k);
        const parts = (t as Joined).parts;
        if (own != null) out.push(<div key={k}>{own}</div>);
        else if (parts) parts.forEach((p, j) => {
          const r = (p as Tokens.Generic).raw ?? "";
          if (p.type === "html" && r.trim()) out.push(<pre key={`${k}-${j}`} className="md-rawhtml-block">{r.replace(/\n+$/, "")}</pre>);
        });
        else out.push(<pre key={k} className="md-rawhtml-block">{raw.replace(/\n+$/, "")}</pre>);
        break;
      }
      case "def":
        break; // link reference definition — consumed by the lexer, nothing to draw
      default: {
        const g = t as Tokens.Generic;
        if (g.tokens) out.push(<div key={k}>{block(g.tokens, ctx, k, depth + 1)}</div>);
        else if (g.raw?.trim()) out.push(<p key={k} className="md-p">{decode(g.raw)}</p>);
      }
    }
  });
  return out;
}

// Token types that must go through the BLOCK renderer — an item containing one
// of these is not a one-liner, whatever the list's looseness says.
const BLOCK_TYPES = new Set(["list", "code", "blockquote", "table", "heading", "hr", "html", "space", "paragraph"]);

/** A tight list item's tokens are one `text` block wrapping the real inline
 *  tokens — unwrap it so the item renders on one line instead of pushing its
 *  text under the bullet. An item carrying a NESTED list (or a fence, or a
 *  quote) is left alone: inline() would flatten it into literal text. */
function itemInline(tokens: Token[]): Token[] | null {
  // A task item leads with a `checkbox` token; the <input> is drawn from the
  // item's own task/checked flags, so drop it before looking for the text.
  const rest = tokens.filter((t) => t.type !== "checkbox");
  if (rest.length !== 1 || rest[0].type !== "text") return null;
  const t = rest[0] as Tokens.Text;
  if (!t.tokens || t.tokens.some((x) => BLOCK_TYPES.has(x.type))) return null;
  return t.tokens;
}

// Fence info string → a grammar id our highlighter knows. Aliases that differ
// from the extension table live here (```js, ```console, ```jsonc …).
const FENCE_ALIAS: Record<string, string> = {
  js: "ts", javascript: "ts", jsx: "ts", typescript: "ts", tsx: "ts", ts: "ts",
  rs: "rust", rust: "rust",
  py: "python", python: "python",
  golang: "go", go: "go",
  rb: "ruby", ruby: "ruby",
  c: "clike", cpp: "clike", "c++": "clike", java: "clike", kotlin: "clike", swift: "clike", cs: "clike", php: "clike",
  json: "json", jsonc: "json", json5: "json",
  yaml: "yaml", yml: "yaml",
  toml: "toml",
  sh: "shell", bash: "shell", zsh: "shell", shell: "shell", console: "shell", terminal: "shell", fish: "shell",
  css: "css", scss: "scss", less: "scss", sass: "scss",
  ini: "ini", cfg: "ini", conf: "ini", properties: "ini",
  html: "xml", xml: "xml", svg: "xml",
  sql: "sql",
  diff: "diff", patch: "diff",
};
const fenceLang = (info: string | undefined) => (info ? FENCE_ALIAS[info.split(/\s+/)[0].toLowerCase()] ?? "" : "");

/**
 * Both halves are memoized on purpose: re-lexing a 1 MB doc costs ~85ms and
 * rebuilding its element tree ~165ms, and the pane re-renders on every
 * mousemove of a divider drag. Without these a drag over a big document is a
 * visible freeze.
 */
export const Markdown = memo(function Markdown(props: MarkdownProps) {
  // `gfm` gives tables/strikethrough/task lists; `breaks` stays off so hard
  // wraps in a source file don't become <br> soup.
  //
  // The lexer itself recurses per nesting level and can blow the stack on
  // pathological input well inside the 1 MB read cap — 4000 `*` then a letter
  // then 4000 `*` (8 KB) is enough, as is a 2000-deep blockquote. That is a
  // RangeError from inside marked, which our own depth guard cannot prevent,
  // so it is caught here and the document degrades to plain text rather than
  // taking the pane (or, in a host with no boundary of its own, the window)
  // with it.
  const parsed = useMemo(() => {
    try {
      return { tokens: marked.lexer(props.src, { gfm: true, breaks: false }), failed: false };
    } catch {
      return { tokens: [] as Token[], failed: true };
    }
  }, [props.src]);
  const rendered = useMemo(() => {
    if (parsed.failed) return null;
    const found = new Set<string>();
    return { nodes: block(parsed.tokens, { ...props, found, slug: createSlugger() }), found: [...found] };
  }, [parsed, props]);
  // After the render that drew them, so the host asks about exactly what is
  // on screen. Re-runs when the answers re-render the body; the host skips
  // what it has already asked, so that costs a set lookup per candidate.
  const want = props.pathLinks?.want;
  const found = rendered?.found;
  useEffect(() => { if (want && found?.length) want(found); }, [want, found]);
  const body = rendered?.nodes ?? null;
  if (parsed.failed) {
    return (
      <div className={props.className ?? "md"}>
        <div className="tree-note">too deeply nested to render as markdown — showing the source</div>
        <pre className="md-rawhtml-block">{props.src}</pre>
      </div>
    );
  }
  return <div className={props.className ?? "md"}>{body}</div>;
});
