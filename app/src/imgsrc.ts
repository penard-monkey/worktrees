// What the CHAT does with `![alt](src)` (feat/chat-images). Pure, so
// `chatimage-check.mjs` runs this file's real source.
//
// The rule is the host's (`safepath::place_image`), repeated here ONLY to say
// the refusal without a round trip and to keep a remote URL from ever reaching
// an `<img>`; the host is the authority and judges every path again.
//   - `http(s)`, protocol-relative, `data:` and every other scheme: a note,
//     never fetched (the Files pane's rule, now the chat's).
//   - relative: resolved by the host against the reply's own cwd when that is
//     inside the place, else the PLACE's root (`place_image_from`), so it goes
//     through as written, with the cwd beside it when there is one to use;
//   - absolute: only under the place's root, and sent as written;
//   - in `(main)`, whose root holds every other place's tree, nothing under
//     `<root>/.worktrees/` (compared case-insensitively: APFS is, and the host
//     decides by file identity);
//   - `..`, a path outside the root, or a file that is no image: a note that
//     names the path. Never a broken image and never a silent drop.

/** Extensions the chat shows: the host's `safepath::IMAGE_TYPES`. */
export const IMAGE_EXTS = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

export type ImageSrc =
  | { kind: "show"; path: string; cwd?: string }
  | { kind: "note"; text: string };

const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

/** `src` as an agent wrote it, for the place at `root` (its absolute path), or
 *  null in a guest's view, which is never told it: an absolute path is then the
 *  host's alone to judge (`shared_image`). `isMain` is the project's `(main)`, where `.worktrees/` is not the place's:
 *  a caller that wants the HOST's words for such a path (a reply's image: the
 *  host says whose tree it is) passes false. `cwd` is the reply's working
 *  directory (`turns::Step::Text.cwd`); it is handed on only for a relative path
 *  and only when it lies strictly inside the root. The host judges it again. */
export function chatImageSrc(src: string, alt: string, root: string | null, isMain = false, cwd?: string | null): ImageSrc {
  const what = alt ? `${alt} (${src})` : src;
  const raw = src.trim();
  if (/^https?:/i.test(raw) || raw.startsWith("//")) return { kind: "note", text: `[remote image not loaded: ${what}]` };
  if (SCHEME.test(raw) && !/^[a-z]:[\\/]/i.test(raw)) return { kind: "note", text: `[image not shown, ${raw.slice(0, raw.indexOf(":"))}: sources are never loaded: ${what}]` };
  let path = raw;
  try { path = decodeURIComponent(raw); } catch { /* an unescaped % is part of the name */ }
  if (path.includes("\0") || path.includes("\\")) return { kind: "note", text: `[image not shown: not a path in this place: ${what}]` };
  const base = root?.replace(/\/+$/, "");
  const parts = base !== undefined && path.startsWith("/")
    ? (path === base || path.startsWith(base + "/") ? path.slice(base.length + 1).split("/") : null)
    : path.split("/");
  if (!parts || parts.some((p) => p === "..") ) return { kind: "note", text: `[image not shown: outside this place: ${path}]` };
  if (isMain && parts.find((p) => p !== "" && p !== ".")?.toLowerCase() === ".worktrees") return { kind: "note", text: `[image not shown: outside this place: ${path}]` };
  const ext = /\.([^./]+)$/.exec(path)?.[1]?.toLowerCase();
  if (!ext || !IMAGE_EXTS.includes(ext)) return { kind: "note", text: `[${alt || path}]` };
  const c = cwd?.trim().replace(/\/+$/, "");
  const useCwd = base !== undefined && !path.startsWith("/") && !!c && c.startsWith(base + "/") && !c.split("/").includes("..");
  return useCwd ? { kind: "show", path, cwd: c } : { kind: "show", path };
}

/** A Read call that opened an image: the path in its summary, or null. The
 *  summary of a Read is its `file_path` (`turns::summary_of`). */
export function readImagePath(name: string, summary: string | undefined, failed: boolean | undefined): string | null {
  if (name !== "Read" || !summary || failed) return null;
  const ext = /\.([^./\s]+)$/.exec(summary)?.[1]?.toLowerCase();
  return ext && IMAGE_EXTS.includes(ext) ? summary : null;
}
