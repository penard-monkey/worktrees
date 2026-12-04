// Source-slicing checks follow App's extracted workbench modules. Read the real
// files once, preserving component bodies; export modifiers are irrelevant to
// the nested harnesses that evaluate those bodies inside a test function.
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
export function appSource(file = new URL("../src/App.tsx", import.meta.url)) {
  const entry = file instanceof URL ? fileURLToPath(file) : resolve(file);
  const seen = new Set();
  function read(path) {
    if (seen.has(path)) return "";
    seen.add(path);
    const source = readFileSync(path, "utf8");
    const modules = [...source.matchAll(/from "(\.\/?[^"\n]*workbench\/[^"\n]+|\.\/[^"\n]+)"/g)]
      .map((m) => resolve(dirname(path), m[1]))
      .filter((p) => p.includes("/workbench/"));
    const extra = modules.map((p) => {
      for (const ext of [".tsx", ".ts"]) {
        try { return read(p + ext); } catch (e) { if (e.code !== "ENOENT") throw e; }
      }
      throw new Error(`Missing workbench source: ${p}`);
    });
    return [source.replace(/\bexport (?=(?:function|const|type)\b)/g, ""), ...extra].join("\n");
  }
  return read(entry);
}
