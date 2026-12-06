// ⌘F in a document's Edit mode. Find.tsx's `useFileFind` walks the RENDERED
// text, which in the editor is only the lines CodeMirror draws on screen, so
// Edit searches the editor's whole text instead (`EditorHandle.find`) and
// shows a match by selecting it (`reveal`). The bar is Find.tsx's, unchanged.
import { useCallback, useEffect, useRef, useState } from "react";
import type { FileFind } from "../Find";
import type { EditorHandle } from "./editortypes";

/** As Find.tsx's file side: more than this is "N+". */
const MAX_HITS = 1000;

export function useEditorFind(handle: React.RefObject<EditorHandle | null>, open: boolean, docKey: string | null): FileFind {
  const [query, setQuery] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [count, setCount] = useState(0);
  const [capped, setCapped] = useState(false);
  const [index, setIndex] = useState(0);
  const at = useRef(0);

  /** Search again (the text may have changed since) and show hit `i`. */
  const show = useCallback((i: (n: number) => number) => {
    const h = handle.current;
    if (!open || !query || !h) { setCount(0); setCapped(false); setIndex(0); return; }
    const found = h.find(query, caseSensitive, MAX_HITS);
    setCount(found.hits.length);
    setCapped(found.capped);
    if (found.hits.length === 0) { setIndex(0); return; }
    const n = ((i(found.hits.length) % found.hits.length) + found.hits.length) % found.hits.length;
    at.current = n;
    setIndex(n + 1);
    h.reveal(found.hits[n].from, found.hits[n].to);
  }, [handle, open, query, caseSensitive]);

  // A new query, case or document: from the first match.
  useEffect(() => { show(() => 0); }, [show, docKey]);

  return {
    query, setQuery, caseSensitive, setCaseSensitive, index, count, capped,
    next: () => show(() => at.current + 1),
    prev: () => show(() => at.current - 1),
  };
}
