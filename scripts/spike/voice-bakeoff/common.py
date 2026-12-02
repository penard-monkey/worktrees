"""Shared pieces of the voice bake-off: references, normalization, alignment.

Standard library only, so the scorer runs anywhere.
"""

from __future__ import annotations

import itertools
import re
import unicodedata
from pathlib import Path

HERE = Path(__file__).resolve().parent
AUDIO_EXT = {".wav", ".mp3", ".m4a", ".flac", ".ogg", ".aac", ".caf", ".aiff"}

# Spellings counted as the same word(s). Applied to reference and hypothesis
# alike, after lowercasing and punctuation removal. Kept short on purpose:
# every row hides a difference, so each one is a spelling a reader would not
# call an error.
EQUIV = [
    (r"\bwork trees\b", "worktrees"),
    (r"\bwork tree\b", "worktree"),
    (r"\bokay\b", "ok"),
    (r"\bread me\b", "readme"),
    (r"\bcheck box\b", "checkbox"),
    (r"\btime out\b", "timeout"),
    (r"\bchange log\b", "changelog"),
    (r"\bwork flow\b", "workflow"),
    (r"\bre base\b", "rebase"),
]


def normalize(text: str, fold_accents: bool = False) -> str:
    """Lowercase, drop punctuation, collapse spaces, apply EQUIV.

    strict (default): accents are kept, so `esta` for `está` is an error.
    lenient (fold_accents): accents and the ñ tilde are removed first.
    """
    t = unicodedata.normalize("NFC", text).lower()
    t = t.replace("’", "'")
    t = re.sub(r"(?<=\w)'(?=\w)", "", t)  # don't -> dont, let's -> lets
    t = re.sub(r"[^\w]|_", " ", t)
    t = re.sub(r"\s+", " ", t).strip()
    for pat, rep in EQUIV:
        t = re.sub(pat, rep, t)
    if fold_accents:
        t = "".join(
            c for c in unicodedata.normalize("NFD", t) if not unicodedata.combining(c)
        )
    return t


def expand_alternates(ref: str) -> list[str]:
    """`a {b|c} d` -> [`a b d`, `a c d`]. The first is what is spoken."""
    parts = re.split(r"(\{[^{}]*\})", ref)
    options = [p[1:-1].split("|") if p.startswith("{") else [p] for p in parts]
    return ["".join(c) for c in itertools.product(*options)]


def tagged_words(variant: str, fold_accents: bool = False) -> list[tuple[str, str]]:
    """Reference text with [es]/[en] switches -> [(word, lang)].

    Text before the first tag has lang "?".
    """
    out: list[tuple[str, str]] = []
    lang = "?"
    for piece in re.split(r"(\[(?:es|en)\])", variant):
        if re.fullmatch(r"\[(es|en)\]", piece):
            lang = piece[1:-1]
        else:
            out += [(w, lang) for w in normalize(piece, fold_accents).split()]
    return out


def plain(variant: str) -> str:
    """Reference with the language tags removed (what is spoken / shown)."""
    return re.sub(r"\s+", " ", re.sub(r"\[(?:es|en)\]", "", variant)).strip()


def align(ref: list[str], hyp: list[str]) -> tuple[list[str], int]:
    """Word Levenshtein. Returns (one op per ref word: ok|sub|del, insertions)."""
    n, m = len(ref), len(hyp)
    d = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(1, n + 1):
        d[i][0] = i
    for j in range(1, m + 1):
        d[0][j] = j
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            d[i][j] = min(
                d[i - 1][j - 1] + (ref[i - 1] != hyp[j - 1]),
                d[i - 1][j] + 1,
                d[i][j - 1] + 1,
            )
    ops: list[str] = []
    ins = 0
    i, j = n, m
    while i > 0 or j > 0:
        if i > 0 and j > 0 and d[i][j] == d[i - 1][j - 1] + (ref[i - 1] != hyp[j - 1]):
            ops.append("ok" if ref[i - 1] == hyp[j - 1] else "sub")
            i, j = i - 1, j - 1
        elif i > 0 and d[i][j] == d[i - 1][j] + 1:
            ops.append("del")
            i -= 1
        else:
            ins += 1
            j -= 1
    return ops[::-1], ins


def score_one(ref: str, hyp: str, fold_accents: bool = False) -> dict:
    """Best-scoring alternate of `ref` against `hyp`."""
    hw = normalize(hyp, fold_accents).split()
    best = None
    for variant in expand_alternates(ref):
        tw = tagged_words(variant, fold_accents)
        ops, ins = align([w for w, _ in tw], hw)
        edits = sum(o != "ok" for o in ops) + ins
        if best is None or edits < best["edits"]:
            best = {"edits": edits, "n": len(tw), "ops": ops, "ins": ins, "tw": tw}
    return best


def load_sentences() -> dict[str, dict]:
    out = {}
    for line in (HERE / "sentences.tsv").read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        sid, cat, ref, terms = (line.split("\t") + [""])[:4]
        out[sid] = {
            "id": sid,
            "cat": cat,
            "ref": ref,
            "terms": [t.split("|") for t in terms.split(";") if t.strip()],
        }
    return out


def reference_for(audio: Path, sentences: dict[str, dict]) -> dict | None:
    """A recording's reference: `<name>.txt` beside it, else sentences.tsv by
    file name (`mx01.wav`, or `mx01-take2.wav`)."""
    txt = audio.with_suffix(".txt")
    sid = audio.stem.split("-")[0]
    base = sentences.get(sid)
    if txt.exists():
        ref = txt.read_text().strip()
        cat = base["cat"] if base else ("mixed" if "[es]" in ref and "[en]" in ref else "own")
        return {"id": audio.stem, "cat": cat, "ref": ref, "terms": base["terms"] if base else []}
    if base:
        return dict(base, id=audio.stem)
    return None


def audio_sets(audio_dir: Path) -> dict[str, list[Path]]:
    """Each sub-folder of the audio dir is one set (a voice, or a person)."""
    sets = {}
    for d in sorted(p for p in audio_dir.iterdir() if p.is_dir() and not p.name.startswith(".")):
        files = sorted(f for f in d.iterdir() if f.suffix.lower() in AUDIO_EXT)
        if files:
            sets[d.name] = files
    return sets
