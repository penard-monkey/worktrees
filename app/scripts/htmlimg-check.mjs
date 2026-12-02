// htmlimg-check — images written as raw HTML in markdown (feat/md-html-images).
//
// Runs the REAL source (vite's SSR loader): `markdown.tsx`'s `Markdown`, the
// shared `htmlimg.tsx`, and the browser viewer's `rawhtml.tsx`. The ipc door is
// the one stub, a virtual module, as in chatimage-check.mjs.
//
// ONE honest limit. Node has no DOMParser and this repo takes no new
// dependency, so the fragments are parsed by a SMALL STAND-IN below: tags,
// attributes, text, comments, void elements, an `<svg>` namespace, no implied
// end tags. It is enough for the fixtures here, and it is NOT the browser's
// parser. What it proves is the allow-list and the routing; what the real
// parser does with the same fixtures is `htmlimg-browser.mjs`'s job (Chromium
// and WebKit, against the mock). Do not extend the stand-in to "match" a
// browser quirk: add the case to the browser run.
//
// What it holds, per the brief:
//   - `<img>`, `<picture>` (light/dark by the APP's appearance), wrappers with
//     `align`, `<a>` around images (badges) all draw, and every image is ONE
//     `renderImage` call with the same arguments `![alt](src)` makes;
//   - hostile input draws nothing it should not: `onerror`, `javascript:`,
//     `data:`, `style`, `srcset` without `src`, `<script>`, `<iframe>`, `<svg>`,
//     an unbalanced `<div align="center">`: either an image through
//     `renderImage` (the host refuses it in words) or the literal text, and NO
//     rendered element carries an attribute outside the allow-list;
//   - only a fragment of images and their wrappers is drawn; `<p>hi <img></p>`
//     stays text;
//   - what marked splits (`<a><img></a>` into three tokens, a `<picture>` with
//     a blank line inside) is re-joined, and an unbalanced opener is not;
//   - without `htmlImages` nothing changes: raw HTML is literal text, as before;
//   - the viewer's `sanitizeHtml` draws a `<picture>` by its page's appearance
//     through its own `renderImage`.
//
// HTMLIMG_ROOT points the check at another app/ (to show it red).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const here = (p) => path.join(path.dirname(fileURLToPath(import.meta.url)), p);
const ROOT = process.env.HTMLIMG_ROOT ?? here("..");
let failed = 0;
const fail = (m) => { failed++; console.log(`FAIL ${m}`); };
const ok = (m) => console.log(`ok   ${m}`);
const check = (cond, m) => (cond ? ok(m) : fail(m));
const eq = (a, b, m) => (JSON.stringify(a) === JSON.stringify(b) ? ok(m) : fail(`${m}\n     got      ${JSON.stringify(a)}\n     expected ${JSON.stringify(b)}`));

// ── the stand-in parser ────────────────────────────────────────────────────
const HTML_NS = "http://www.w3.org/1999/xhtml", SVG_NS = "http://www.w3.org/2000/svg";
const VOIDS = new Set(["img", "source", "br", "hr", "input", "meta", "link"]);
function el(name, ns, attrs) {
  const e = { nodeType: 1, localName: name, namespaceURI: ns, attributes: attrs, childNodes: [] };
  e.getAttribute = (k) => attrs.find((a) => a.name === k)?.value ?? null;
  Object.defineProperty(e, "children", { get: () => e.childNodes.filter((c) => c.nodeType === 1) });
  return e;
}
function parseHtml(raw) {
  const body = { childNodes: [] };
  const stack = [body];
  const top = () => stack[stack.length - 1];
  const re = /<!--[\s\S]*?-->|<\/([a-zA-Z][\w-]*)\s*>|<([a-zA-Z][\w-]*)((?:\s+[^\s=>/]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?)*)\s*(\/?)>|[^<]+|</g;
  let m;
  while ((m = re.exec(raw))) {
    const [all, close, open, attrsRaw, selfClose] = m;
    if (all.startsWith("<!--")) { top().childNodes.push({ nodeType: 8 }); continue; }
    if (close) {
      for (let i = stack.length - 1; i > 0; i--) if (stack[i].localName === close.toLowerCase()) { stack.length = i; break; }
      continue;
    }
    if (open) {
      const name = open.toLowerCase();
      const attrs = [...attrsRaw.matchAll(/([^\s=>/]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g)]
        .map((a) => ({ name: a[1].toLowerCase(), value: a[2] ?? a[3] ?? a[4] ?? "" }));
      const parentNs = top().namespaceURI;
      const ns = name === "svg" ? SVG_NS : parentNs === SVG_NS ? SVG_NS : HTML_NS;
      const e = el(name, ns, attrs);
      top().childNodes.push(e);
      if (!VOIDS.has(name) && !selfClose) stack.push(e);
      continue;
    }
    top().childNodes.push({ nodeType: 3, nodeValue: all });
  }
  return { body };
}
globalThis.Node = { ELEMENT_NODE: 1, TEXT_NODE: 3, COMMENT_NODE: 8 };
globalThis.DOMParser = class { parseFromString(raw) { return parseHtml(raw); } };
let appearanceNow = "light";
globalThis.document = { documentElement: {} };
globalThis.getComputedStyle = () => ({ colorScheme: appearanceNow });

const stubIpc = {
  name: "stub-ipc",
  enforce: "pre",
  resolveId(id) { return /(^|\/)ipc$/.test(id) ? "\0ipc-stub" : null; },
  load(id) {
    return id === "\0ipc-stub" ? "export const invoke = () => Promise.reject(new Error('no engine')); export const windowOnHost = () => true;" : null;
  },
};
const server = await createServer({
  root: ROOT, configFile: false, logLevel: "silent", appType: "custom", plugins: [stubIpc],
  server: { middlewareMode: true, hmr: false, watch: null },
  optimizeDeps: { noDiscovery: true, include: [] },
});
const load = (p) => server.ssrLoadModule(p);
try {
  const { Markdown } = await load("/src/markdown.tsx");
  const H = await load("/src/htmlimg.tsx");
  const { createElement } = await import(path.join(ROOT, "node_modules/react/index.js"));
  const { renderToStaticMarkup } = await import(path.join(ROOT, "node_modules/react-dom/server.node.js"));

  // renderImage stand-in: records the call, draws a span (never an <img>) so a
  // stray <img> in the output can only be one the renderer made itself.
  const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
  const run = (src, props = {}) => {
    const calls = [];
    const renderImage = (s, a, t, size) => {
      calls.push({ src: s, alt: a, title: t, size });
      return createElement("span", { className: "stub-img", "data-src": s, "data-alt": a, "data-w": size?.width, "data-h": size?.height });
    };
    const links = [];
    const html = renderToStaticMarkup(createElement(Markdown, { src, renderImage, onLink: (h) => links.push(h), htmlImages: "light", ...props }));
    return { html, calls, links };
  };
  const srcs = (r) => r.calls.map((c) => c.src);

  // ── helpers ───────────────────────────────────────────────────────────────
  eq(["dark", "light", null, null, null, null],
    ["(prefers-color-scheme: dark)", " ( Prefers-Color-Scheme :LIGHT ) ", "(min-width: 600px)", "(prefers-color-scheme: dark) and (min-width: 1px)", "not (prefers-color-scheme: dark)", null].map(H.colorSchemeOf),
    "colorSchemeOf takes exactly a prefers-color-scheme query");
  eq(["a.png", "a.png", null, "x"],
    [H.firstSrcsetUrl("a.png 1x, b.png 2x"), H.firstSrcsetUrl("  a.png  "), H.firstSrcsetUrl(""), H.firstSrcsetUrl("x y.png")],
    "firstSrcsetUrl takes the first candidate's URL");
  const sizeOf = (w, h) => H.imgSize({ getAttribute: (k) => (k === "width" ? w : h) });
  eq({ width: 160, height: 50 }, sizeOf("160", "50"), "imgSize keeps plain numbers");
  eq({}, sizeOf("100%", "10em"), "imgSize ignores percentages and units");
  eq({}, sizeOf("-5", "0"), "imgSize ignores negatives and zero");
  eq({}, sizeOf("1e3", "99999999"), "imgSize ignores exponents and absurd sizes");
  eq({}, sizeOf("calc(1px)", null), "imgSize ignores calc() and a missing value");

  // ── the picture, by appearance ────────────────────────────────────────────
  const PIC = `<picture>\n  <source media="(prefers-color-scheme: dark)" srcset="docs/home-dark.png">\n  <img alt="Home" src="docs/home-light.png" width="300">\n</picture>\n`;
  eq(["docs/home-light.png"], srcs(run(PIC, { htmlImages: "light" })), "a light theme draws the <img>'s own source");
  eq(["docs/home-dark.png"], srcs(run(PIC, { htmlImages: "dark" })), "a dark theme draws the prefers-color-scheme: dark source");
  eq({ src: "docs/home-dark.png", alt: "Home", title: null, size: { width: 300 } }, run(PIC, { htmlImages: "dark" }).calls[0],
    "the call is renderImage(src, alt, title, size) — the picture's <img> supplies alt and size");
  const PIC_L = `<picture><source media="(prefers-color-scheme: light)" srcset="l.png 1x, l2.png 2x"><img alt="" src="d.png"></picture>`;
  eq(["l.png"], srcs(run(PIC_L, { htmlImages: "light" })), "a light source is chosen in light, its FIRST srcset URL taken");
  eq(["d.png"], srcs(run(PIC_L, { htmlImages: "dark" })), "…and ignored in dark");
  eq(["x.png"], srcs(run(`<picture><source media="(min-width: 600px)" srcset="wide.png"><img src="x.png"></picture>`)), "a source with another media query is never taken");
  eq(["x.png"], srcs(run(`<picture><source srcset="https://evil.example/a.png"><img src="x.png"></picture>`)), "a source with no media is never taken (a remote srcset included)");
  eq(["r.png"], srcs(run(`<picture><source media="(prefers-color-scheme: dark)" srcset="d.png"><source media="(prefers-color-scheme: dark)" srcset="d2.png"><img src="r.png"></picture>`, { htmlImages: "light" })), "no source for this appearance: the <img>");
  eq(["d.png"], srcs(run(`<picture><source media="(prefers-color-scheme: dark)" srcset="d.png"><source media="(prefers-color-scheme: dark)" srcset="d2.png"><img src="r.png"></picture>`, { htmlImages: "dark" })), "the first matching source wins");
  const POOL = run(`<picture><source media="(prefers-color-scheme: dark)" srcset="https://evil.example/d.png"><img src="r.png"></picture>`, { htmlImages: "dark" });
  eq(["https://evil.example/d.png"], srcs(POOL), "a remote source URL reaches renderImage, whose rule makes it a note (never fetched here)");
  check(!/<img/.test(POOL.html), "…and Markdown itself emits no <img>");
  const nopic = run(`<picture><source media="(prefers-color-scheme: dark)" srcset="d.png"></picture>`);
  eq([], srcs(nopic), "a <picture> with no <img> draws nothing");
  check(/md-rawhtml/.test(nopic.html) && /&lt;picture&gt;/.test(nopic.html), "…and is the literal text");

  // ── what marked produces ──────────────────────────────────────────────────
  const split = run(`<picture>\n  <source media="(prefers-color-scheme: dark)" srcset="d.png">\n\n  <img alt="a" src="l.png">\n</picture>\n`, { htmlImages: "dark" });
  eq(["d.png"], srcs(split), "a <picture> with a blank line inside (three tokens) is re-joined");
  check(!/md-rawhtml/.test(split.html), "…and none of its tags is shown as text");
  const inl = run(`Hello <img alt="x" src="a.png" width="20"> world\n`);
  eq([{ src: "a.png", alt: "x", title: null, size: { width: 20 } }], inl.calls, "a one-line <img> inside a paragraph is one call");
  check(/Hello/.test(inl.html) && /world/.test(inl.html) && !/md-rawhtml/.test(inl.html), "…the words around it stay, the tag is not shown");
  const ctr = run(`<p align="center"><img alt="c" src="a.png" height="50"></p>\n`);
  eq([{ src: "a.png", alt: "c", title: null, size: { height: 50 } }], ctr.calls, "<p align=center><img height=50> is one call with height 50");
  check(/md-rawimg-center/.test(ctr.html), "…and the wrapper is centred (a class chosen here, not the document's attribute)");
  check(/md-rawimg-wrap"/.test(run(`<div align="weird"><img src="a.png"></div>`).html), "an align that is not center/left/right is ignored");
  const dv = run(`<div align="center">\n\n<img alt="d" src="a.png">\n\n</div>\n`);
  eq(["a.png"], srcs(dv), "a <div> with blank lines around its image (three tokens) is re-joined");
  check(/md-rawimg-center/.test(dv.html), "…and keeps its centring");
  const ai = run(`See <a href="docs/x.md"><img alt="b" src="a.png"></a> ok\n`);
  eq(["a.png"], srcs(ai), "an inline <a><img></a> (three tokens) draws its image");
  check(/<a [^>]*href="docs\/x.md"/.test(ai.html) && /class="md-link"/.test(ai.html), "…inside a link with the doc's href");
  const ab = run(`<a href="https://example.com/ci"><img alt="b" src="a.png"></a>\n`);
  check(/<a [^>]*href="https:\/\/example.com\/ci"/.test(ab.html) && srcs(ab).length === 1, "an <a><img></a> alone on a line is a link around an image");
  const badges = run(`<a href="https://e.com/1"><img alt="one" src="a.png"></a> <a href="https://e.com/2"><img alt="two" src="b.png"></a>\n`);
  eq(["a.png", "b.png"], srcs(badges), "a badge row draws both images");
  eq(2, (badges.html.match(/<a /g) ?? []).length, "…each in its own link");
  const bl = run(`<a href="javascript:alert(1)"><img alt="x" src="a.png"></a>\n`);
  check(!/<a /.test(bl.html) && /md-link-blocked/.test(bl.html), "a javascript: link around an image is shown blocked, never an <a>");
  check(!/javascript/.test(bl.html.replace(/title="[^"]*"/, "")), "…and its scheme is in no href");
  const ml = run(`<a href="mailto:x@y.z"><img alt="x" src="a.png"></a>\n`);
  check(!/<a |href=|md-link-blocked/.test(ml.html) && /title="x@y\.z"/.test(ml.html), "a mailto: link around an image is plain: no <a>, no strike, the address as its title");
  const fl = run(`<a href="file:///etc/passwd"><img alt="x" src="a.png"></a>\n`);
  check(/md-link-blocked/.test(fl.html), "a file: link around an image keeps .md-link-blocked");

  // ── the same image policy as ![alt](src) ──────────────────────────────────
  const same = run(`![the alt](docs/a.png "T")\n\n<img alt="the alt" src="docs/a.png" title="T">\n`);
  const head = ({ src, alt, title }) => ({ src, alt, title });
  eq(head(same.calls[0]), head(same.calls[1]), "<img> makes the renderImage call ![alt](src \"T\") makes: src, alt, title");

  // ── hostile ───────────────────────────────────────────────────────────────
  const ALLOWED = new Set(["class", "href", "title", "id", "data-src", "data-alt", "data-w", "data-h"]);
  // Attributes parsed with their quoted values removed, so a stub that echoes a
  // hostile `src` into `data-src` is not mistaken for an attribute of its own.
  const stray = (html) => [...html.matchAll(/<([a-z][a-z0-9]*)\b((?:[^>"]|"[^"]*")*)>/g)].flatMap(([, tag, a]) =>
    [...a.replace(/="[^"]*"/g, "").matchAll(/\s([^\s=]+)/g)].map((x) => x[1]).filter((n) => !ALLOWED.has(n)).map((n) => `${tag}[${n}]`));
  const bare = (html) => html.replace(/="[^"]*"/g, '=""');
  const ONLY = new Set(["span", "div", "p", "a", "em", "pre", "strong", "code", "h1", "h2", "ul", "li", "br", "hr", "del"]);
  const tagsOf = (html) => [...html.matchAll(/<([a-z][a-z0-9]*)\b/g)].map((m) => m[1]).filter((t) => !ONLY.has(t));
  const HOSTILE = [
    ["onerror", `<img src=x onerror="alert(1)" alt="e">`],
    ["javascript: src", `<img src="javascript:alert(1)" alt="j">`],
    ["data: svg src", `<img src="data:image/svg+xml,<svg onload=alert(1)>" alt="d">`],
    ["style on an image", `<img src="a.png" style="position:fixed;inset:0" alt="s">`],
    ["class and id on an image", `<img src="a.png" class="chrome" id="x" alt="c">`],
    ["srcset without src", `<img srcset="a.png 1x, b.png 2x" alt="n">`],
    ["remote srcset source", `<picture><source srcset="https://e.com/a.png"><img src="a.png"></picture>`],
    ["media (min-width)", `<picture><source media="(min-width: 600px)" srcset="w.png"><img src="a.png"></picture>`],
    ["on* on a wrapper", `<p align="center" onclick="alert(1)" style="x"><img src="a.png"></p>`],
    ["on* on a link", `<a href="x.md" onclick="alert(1)" target="_blank" ping="http://e.com"><img src="a.png"></a>`],
    ["percent width", `<img src="a.png" width="100%" height="calc(1px)">`],
    ["huge width", `<img src="a.png" width="99999999">`],
  ];
  for (const [name, src] of HOSTILE) {
    const r = run(src + "\n");
    eq([], stray(r.html), `hostile (${name}): no rendered attribute outside the allow-list`);
    eq([], tagsOf(r.html), `hostile (${name}): no element outside the renderer's own vocabulary`);
    check(!/<img/.test(r.html), `hostile (${name}): Markdown draws no <img> of its own`);
    check(!/onerror|onclick|javascript:|style=/.test(bare(r.html)), `hostile (${name}): nothing hostile survives in the output`);
  }
  eq(["x"], srcs(run(HOSTILE[0][1])), "onerror: the image still goes through renderImage (once)");
  eq(["javascript:alert(1)"], srcs(run(HOSTILE[1][1])), "javascript: src is handed to renderImage, whose rule refuses it in words");
  eq([""], srcs(run(HOSTILE[5][1])), "srcset without src: renderImage gets an EMPTY src (the host says so)");
  eq({}, run(HOSTILE[10][1]).calls[0].size, "percent / calc() sizes are dropped");
  eq({}, run(HOSTILE[11][1]).calls[0].size, "an absurd width is dropped");

  const LITERAL = [
    ["<script>", `<script>alert(1)</script>\n`, "script"],
    ["<iframe>", `<iframe src="https://e.com"></iframe>\n`, "iframe"],
    ["<svg>", `<svg viewBox="0 0 1 1"><rect/></svg>\n`, "svg"],
    ["text with an image", `<p>hello <img src="a.png"></p>\n`, "hello"],
    ["a table", `<table><tr><td><img src="a.png"></td></tr></table>\n`, "table"],
    ["<details>", `<details><summary>x</summary><img src="a.png"></details>\n`, "details"],
  ];
  for (const [name, src, word] of LITERAL) {
    const r = run(src);
    eq([], r.calls, `${name}: draws no image`);
    check(r.html.includes(`&lt;${word}`) || r.html.includes(word), `${name}: its text is shown`);
    eq([], tagsOf(r.html), `${name}: and no element of its own`);
    eq(run(src, { htmlImages: undefined }).html, r.html, `${name}: identical to the output with htmlImages off`);
  }
  // Inline, marked hands the tags and the image over as SEPARATE tokens, so the
  // image draws (it is just an image) and the wrapper tags stay text.
  for (const [name, src, word] of [["an <svg>", `<svg><img src="a.png"></svg>\n`, "svg"], ["a <button>", `<button><img src="a.png"></button>\n`, "button"]]) {
    const r = run(src);
    eq(["a.png"], srcs(r), `${name} around an image: the image draws`);
    check(r.html.includes(`&lt;${word}`) && r.html.includes(`&lt;/${word}`), `${name} around an image: its tags stay literal text`);
    eq([], tagsOf(r.html), `${name} around an image: no element of its own`);
  }
  const unb = run(`<div align="center">\n\nSome words.\n`);
  eq([], unb.calls, "an unbalanced <div align=center> draws nothing");
  check(/&lt;div align=&quot;center&quot;&gt;/.test(unb.html) && /Some words\./.test(unb.html), "…is shown as its literal text and the paragraph after it is untouched");
  eq(run(`<div align="center">\n\nSome words.\n`, { htmlImages: undefined }).html, unb.html, "…exactly as with htmlImages off");
  const unb2 = run(`<div align="center">\n\n<img alt="u" src="a.png">\n\ntext\n`);
  check(srcs(unb2).length === 1 && /&lt;div align/.test(unb2.html), "an unbalanced opener beside an image: the image draws, the opener stays text");
  const plain = run(`See <a href="x.md">the doc</a> now\n`);
  eq(run(`See <a href="x.md">the doc</a> now\n`, { htmlImages: undefined }).html, plain.html, "a text link in raw HTML (three tokens) is unchanged: the literal fragments");

  // ── off by default; the viewer's policy wins ──────────────────────────────
  const off = run(PIC, { htmlImages: undefined });
  eq([], off.calls, "without htmlImages a <picture> is literal text and draws nothing");
  check(/md-rawhtml-block/.test(off.html), "…as before");
  const own = run(PIC, { renderHtml: () => createElement("b", null, "VIEWER") });
  check(/VIEWER/.test(own.html) && own.calls.length === 0, "a host's own renderHtml decides first (the browser viewer's policy)");

  // ── the viewer: <picture> through the same module ─────────────────────────
  const { sanitizeHtml } = await load("/viewer/rawhtml.tsx");
  const vctx = { base: new URL("http://127.0.0.1:1/t/p/x/"), dir: "docs" };
  const vhtml = (raw, scheme) => {
    appearanceNow = scheme;
    const r = sanitizeHtml(raw, vctx);
    return r ? renderToStaticMarkup(createElement("div", null, r.node)) : null;
  };
  const vp = vhtml(PIC, "dark");
  check(vp !== null && /asset\/docs\/home-dark\.png/.test(vp) || /home-dark\.png/.test(vp ?? ""), "viewer: <picture> in a dark page draws the dark source");
  check(/home-light\.png/.test(vhtml(PIC, "light") ?? ""), "viewer: …and the <img> in a light page");
  check(!/srcset|<source|<picture|media=/.test(vp ?? ""), "viewer: no srcset/source/picture attribute or element is emitted");
  check(vhtml(`<picture><source srcset="a.png"></picture>`, "dark") === null, "viewer: a <picture> without an <img> is refused (literal text)");
  check(/remote image not loaded/.test(vhtml(`<picture><source media="(prefers-color-scheme: dark)" srcset="https://e.com/d.png"><img src="a.png"></picture>`, "dark") ?? ""), "viewer: a remote source is the same note as a remote <img>");

  // ── FilesPane wiring (source facts the browser run then proves) ───────────
  const fp = fs.readFileSync(path.join(ROOT, "src/FilesPane.tsx"), "utf8");
  check(/<Markdown [^>]*renderImage=\{renderImage\}[^>]*htmlImages=\{appearance\}/.test(fp), "FilesPane's Markdown passes htmlImages={appearance}");
  check(/const appearance = useAppearance\(\)/.test(fp), "…and the appearance is the live one (useAppearance)");
  const ri = /const renderImage = useCallback\(([\s\S]*?)\n  \}, \[resolve\]\)/.exec(fp)?.[1] ?? "";
  check(ri.indexOf("never loaded") > -1 && ri.indexOf("never loaded") < ri.indexOf("resolve(src)"), "FilesPane's renderImage refuses data:/other schemes in words BEFORE resolving a path");
  check(/size=\{size\}/.test(ri), "…and hands the size to ImageView");
} finally {
  await server.close();
}
console.log(failed ? `\n${failed} FAILED` : "\nall ok");
process.exit(failed ? 1 : 0);
