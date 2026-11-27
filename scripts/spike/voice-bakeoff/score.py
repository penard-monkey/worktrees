"""Score results/*/<set>.jsonl against the references. Prints markdown.

  python score.py                 summary tables, every engine and set
  python score.py --sets a,b      only those audio sets
  python score.py --lost          every mixed sentence where one language was lost
  python score.py --show mx05     one sentence, every engine side by side
"""

from __future__ import annotations

import argparse
import json
import statistics
from collections import defaultdict
from pathlib import Path

from common import HERE, expand_alternates, load_sentences, normalize, plain, reference_for, score_one

CONTROL = {"es", "en"}
LOST_AT = 0.5  # share of the minority language's words wrong => "lost"


def load(sets_filter):
    sentences = load_sentences()
    audio = HERE / "audio"
    rows = []
    for d in sorted((HERE / "results").iterdir()):
        if not (d / "meta.json").exists():
            continue
        meta = json.loads((d / "meta.json").read_text())
        for f in sorted(d.glob("*.jsonl")):
            if sets_filter and f.stem not in sets_filter:
                continue
            for line in f.read_text().splitlines():
                r = json.loads(line)
                ref = reference_for(audio / f.stem / r["file"], sentences)
                if ref is None:
                    continue
                r.update(engine=d.name, set=f.stem, ref=ref, meta=meta)
                rows.append(r)
    return rows


def judge(r):
    ref, hyp = r["ref"], r["hyp"]
    s = score_one(ref["ref"], hyp)
    l = score_one(ref["ref"], hyp, fold_accents=True)
    out = {"edits": s["edits"], "n": s["n"], "edits_l": l["edits"], "n_l": l["n"]}
    langs = defaultdict(lambda: [0, 0, 0])  # words, wrong, deleted
    for (w, lang), op in zip(l["tw"], l["ops"]):
        langs[lang][0] += 1
        langs[lang][1] += op != "ok"
        langs[lang][2] += op == "del"
    if "es" in langs and "en" in langs:
        minority = min(("es", "en"), key=lambda k: langs[k][0])
        n, wrong, deleted = langs[minority]
        out.update(minority=minority, min_n=n, min_wrong=wrong,
                   lost=wrong / n >= LOST_AT,
                   lost_kind="dropped" if deleted * 2 > wrong else "replaced",
                   # either language, so a translated MAJORITY language counts too
                   any_lost=[k for k in ("es", "en") if langs[k][1] / langs[k][0] >= LOST_AT])
    hn = " " + normalize(hyp, True) + " "
    terms = ref["terms"]
    out["terms_n"] = len(terms)
    out["terms_ok"] = sum(any(f" {normalize(v, True)} " in hn for v in alts) for alts in terms)
    out["terms_missed"] = [alts[0] for alts in terms
                           if not any(f" {normalize(v, True)} " in hn for v in alts)]
    return out


def pct(a, b):
    return f"{100 * a / b:.1f}" if b else "–"


def summary(rows):
    by = defaultdict(list)
    for r in rows:
        r["j"] = judge(r)
        by[(r["engine"], r["set"])].append(r)
    sets = sorted({k[1] for k in by})
    engines = sorted({k[0] for k in by})

    def wer(rs, cats=None, lenient=False):
        rs = [r for r in rs if cats is None or r["cat"] in cats]
        e, n = ("edits_l", "n_l") if lenient else ("edits", "n")
        return pct(sum(r["j"][e] for r in rs), sum(r["j"][n] for r in rs))

    for group in [[s] for s in sets] + ([sets] if len(sets) > 1 else []):
        title = group[0] if len(group) == 1 else "all sets together"
        n_files = len({(r["set"], r["file"]) for r in rows if r["set"] in group})
        print(f"\n### Accuracy: {title} ({n_files} recordings)\n")
        print("| engine | WER | WER, accents folded | es only | en only | mixed | es frame | en frame | multi | "
              "minority words wrong | minority lost | a language lost | terms kept |")
        print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
        for e in engines:
            rs = [r for s in group for r in by.get((e, s), [])]
            if not rs:
                continue
            mixed = [r for r in rs if "minority" in r["j"]]
            lost = [r for r in mixed if r["j"]["lost"]]
            print(f"| {e} | {wer(rs)} | {wer(rs, lenient=True)} | {wer(rs, {'es'})} | {wer(rs, {'en'})} | "
                  f"{wer(rs, {'mix-es', 'mix-en', 'mix-multi', 'mixed'})} | {wer(rs, {'mix-es'})} | "
                  f"{wer(rs, {'mix-en'})} | {wer(rs, {'mix-multi'})} | "
                  f"{pct(sum(r['j']['min_wrong'] for r in mixed), sum(r['j']['min_n'] for r in mixed))} | "
                  f"{len(lost)}/{len(mixed)} | {sum(bool(r['j']['any_lost']) for r in mixed)}/{len(mixed)} | "
                  f"{sum(r['j']['terms_ok'] for r in rs)}/{sum(r['j']['terms_n'] for r in rs)} |")

    print("\n### Speed and size\n")
    print("| engine | end of audio to final text, median s | p90 s | max s | first text, median s | "
          "load s | first transcription s | footprint MB | peak MB | model on disk MB |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for e in engines:
        rs = [r for s in sets for r in by.get((e, s), [])]
        if not rs:
            continue
        m = rs[0]["meta"]
        fin = sorted(r["final_s"] for r in rs)
        first = [r["first_text_s"] for r in rs if r.get("first_text_s") is not None]
        print(f"| {e} | {statistics.median(fin):.2f} | {fin[int(len(fin) * 0.9)]:.2f} | {fin[-1]:.2f} | "
              f"{f'{statistics.median(first):.2f}' if first else '–'} | {m['load_s']:.2f} | "
              f"{m['first_transcription_s']:.2f} | {m.get('footprint_mb') or '–'} | "
              f"{m.get('footprint_peak_mb') or '–'} | {m.get('model_size_mb') or '–'} |")
    return by


def show(rows, sid):
    rs = [r for r in rows if r["id"] == sid or r["id"].split("-")[0] == sid]
    if not rs:
        return
    print(f"\n**{sid}** — reference: {plain(expand_alternates(rs[0]['ref']['ref'])[0])}\n")
    print("| set | engine | wrote |")
    print("|---|---|---|")
    for r in sorted(rs, key=lambda r: (r["set"], r["engine"])):
        print(f"| {r['set']} | {r['engine']} | {r['hyp']} |")


def lost(rows):
    for r in rows:
        r["j"] = judge(r)
    print("| set | sentence | engine | lost | minority | kind | reference | wrote |")
    print("|---|---|---|---|---|---|---|---|")
    for r in sorted(rows, key=lambda r: (r["id"], r["set"], r["engine"])):
        j = r["j"]
        if j.get("any_lost"):
            print(f"| {r['set']} | {r['id']} | {r['engine']} | {'+'.join(j['any_lost'])} | "
                  f"{j['minority']} {j['min_wrong']}/{j['min_n']} | "
                  f"{j['lost_kind']} | {plain(expand_alternates(r['ref']['ref'])[0])} | {r['hyp']} |")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--sets")
    p.add_argument("--engines")
    p.add_argument("--lost", action="store_true")
    p.add_argument("--show")
    p.add_argument("--terms", action="store_true", help="which terms each engine missed, and how often")
    a = p.parse_args()
    rows = load(a.sets.split(",") if a.sets else None)
    if a.engines:
        rows = [r for r in rows if r["engine"] in a.engines.split(",")]
    if a.show:
        for sid in a.show.split(","):
            show(rows, sid)
    elif a.lost:
        lost(rows)
    elif a.terms:
        miss = defaultdict(lambda: defaultdict(int))
        for r in rows:
            for t in judge(r)["terms_missed"]:
                miss[r["engine"]][t] += 1
        for e in sorted(miss):
            print(f"- {e}: " + ", ".join(f"{t} ×{n}" for t, n in sorted(miss[e].items(), key=lambda x: -x[1])))
    else:
        summary(rows)


if __name__ == "__main__":
    main()
