"""The output guard for prompted Whisper, tried on results already recorded.

  python guard.py                       every prompted engine, every set
  python guard.py --sets eleven-will    only those sets
  python guard.py --show                print every rejection and every strip

The rule (`check`): strip the prompt's echoed opener; reject text that loops,
is too long for its audio, is mostly the prompt's own words, or is a stock
subtitle credit. A rejected recording is transcribed again without the prompt:
here that is the unprompted run of the same engine on the same audio. If that
is rejected too, nothing is inserted.

It runs nothing new, so every count is a replay of results/.
"""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter
from pathlib import Path

from common import HERE, load_sentences, normalize, reference_for, score_one
from run import PROMPT

MAX_WORDS_PER_S = 5.5   # the fastest reference here is 3.9 words a second
LOOP_NGRAM, LOOP_TIMES = 4, 3
PROMPT_SHARE = 0.6      # share of the text's 3-word runs that are the prompt's
ECHO = re.compile(r"^\s*(vocabulario|vocabulary)\s*[:.,]\s*", re.I)
STOCK = re.compile(r"subt[ií]tulos|amara\.org|gracias por ver|thanks for watching|suscr[ií]bete", re.I)
PAIRS = {"turbo-prompt": "turbo", "cpp-turbo-prompt": "cpp-turbo", "cpp-turbo-q5-prompt": "cpp-turbo-q5",
         "large-v3-prompt": "large-v3", "cpp-turbo-prompt-split0.35": "cpp-turbo"}


def grams(words, n):
    return [tuple(words[i:i + n]) for i in range(len(words) - n + 1)]


PROMPT_GRAMS = set(grams(normalize(PROMPT, True).split(), 3))


def check(text: str, audio_s: float) -> tuple[str, str | None, bool]:
    """(text to insert, why it was rejected or None, whether an echo was stripped)"""
    stripped = ECHO.sub("", text)
    echo = stripped != text
    if echo and stripped:
        stripped = stripped[0].upper() + stripped[1:]
    words = normalize(stripped, True).split()
    if not words:
        return "", "empty", echo
    if STOCK.search(stripped):
        return "", "stock phrase", echo
    if Counter(grams(words, LOOP_NGRAM)).most_common(1)[0:1] and \
            Counter(grams(words, LOOP_NGRAM)).most_common(1)[0][1] >= LOOP_TIMES:
        return "", "loop", echo
    if len(words) / max(audio_s, 0.5) > MAX_WORDS_PER_S:
        return "", "too long for the audio", echo
    g = grams(words, 3)
    if g and sum(x in PROMPT_GRAMS for x in g) / len(g) >= PROMPT_SHARE:
        return "", "the prompt's words", echo
    return stripped, None, echo


def rows(engine, sets):
    out = {}
    for f in sorted((HERE / "results" / engine).glob("*.jsonl")):
        if sets and f.stem not in sets:
            continue
        for line in f.read_text().splitlines():
            r = json.loads(line)
            out[(f.stem, r["file"])] = r
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--sets")
    p.add_argument("--show", action="store_true")
    a = p.parse_args()
    sets = a.sets.split(",") if a.sets else None
    sentences = load_sentences()
    print("| engine | recordings | echo stripped | rejected | of those, really wrong | retry accepted | "
          "nothing inserted | WER before | WER after |")
    print("|---|---|---|---|---|---|---|---|---|")
    shown = []
    for eng, plain_eng in PAIRS.items():
        with_p, without = rows(eng, sets), rows(plain_eng, sets)
        n = echoes = rejected = wrong = retried = nothing = 0
        e0 = e1 = words = 0
        for key, r in with_p.items():
            ref = reference_for(HERE / "audio" / key[0] / key[1], sentences)
            if ref is None:
                continue
            n += 1
            before = score_one(ref["ref"], r["hyp"])
            text, why, echo = check(r["hyp"], r["audio_s"])
            echoes += echo
            if echo:
                shown.append((eng, key, "echo stripped", r["hyp"], text))
            if why:
                rejected += 1
                wrong += before["edits"] / before["n"] >= 0.5
                second = without.get(key)
                text, why2, _ = check(second["hyp"], second["audio_s"]) if second else ("", "no run", False)
                retried += why2 is None
                nothing += why2 is not None
                shown.append((eng, key, f"rejected: {why}", r["hyp"], text or f"(nothing: {why2})"))
            after = score_one(ref["ref"], text)
            e0 += before["edits"]
            e1 += after["edits"]
            words += before["n"]
        if n:
            print(f"| {eng} | {n} | {echoes} | {rejected} | {wrong} | {retried} | {nothing} | "
                  f"{100 * e0 / words:.1f} | {100 * e1 / words:.1f} |")
    if a.show:
        print("\n| engine | recording | what | wrote | inserted instead |")
        print("|---|---|---|---|---|")
        for eng, key, what, hyp, text in shown:
            print(f"| {eng} | {key[0]}/{key[1]} | {what} | {hyp[:160]} | {text[:160]} |")


if __name__ == "__main__":
    main()
