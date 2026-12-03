// Sent attachment suffixes are shared by the desktop and guest chat views.
// Guests use the default lane prefix. Desktop chat supplies its own prefix.
const ATTACHED = /^(.*) \[attached: ([^\[\]\r\n]+)\]$/su;
const BASENAME = /^\d{8}-[0-9a-f]{16}\.[a-z]{2,4}$/u;

export function splitAttached(line: string, prefix = ".worktrees-attachments/"): { text: string; paths: string[] } {
  const m = ATTACHED.exec(line);
  if (m) {
    const paths = m[2].split(", ");
    if (paths.every((p) => p.startsWith(prefix) && BASENAME.test(p.slice(prefix.length)))) {
      return { text: m[1], paths };
    }
  }
  return { text: line, paths: [] };
}

export const attachedKind = (path: string): "image" | "pdf" | "text" =>
  /\.(png|jpg|gif|webp)$/.test(path) ? "image" : path.endsWith(".pdf") ? "pdf" : "text";
