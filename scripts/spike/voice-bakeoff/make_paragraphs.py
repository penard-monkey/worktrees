"""Join single-sentence recordings into paragraphs that change language
between sentences, to test a switch across a sentence boundary and across
Whisper's 30-second window.

  python make_paragraphs.py eleven-horacio eleven-will

Writes audio/para-<voice>/pN.wav with the tagged reference beside it (pN.txt),
which is all run.py and score.py need.
"""

from __future__ import annotations

import subprocess
import sys

from common import HERE, load_sentences

GAP_S = 0.5  # silence between sentences
PARAGRAPHS = {
    "p1": ["es01", "en01", "es02", "en02"],          # alternating, starts in Spanish
    "p2": ["en03", "es03", "en04", "es04"],          # alternating, starts in English
    "p3": ["es05", "es06", "es01", "en05", "en06"],  # long Spanish start, English end
    "p4": ["en01", "en02", "en03", "es05", "es06"],  # long English start, Spanish end
    "p5": ["mx01", "en04", "me01", "es03", "mm01"],  # mixed sentences among pure ones
    "p6": ["es02", "en02", "mx03", "me02", "es04", "en05", "mm02", "es06", "en01"],  # long
}


def main():
    sentences = load_sentences()
    for voice in sys.argv[1:]:
        src = HERE / "audio" / voice
        out = HERE / "audio" / f"para-{voice.removeprefix('eleven-')}"
        out.mkdir(parents=True, exist_ok=True)
        for name, ids in PARAGRAPHS.items():
            files = [next(src.glob(f"{i}.*")) for i in ids]
            cmd = ["ffmpeg", "-loglevel", "error", "-y"]
            for f in files:
                cmd += ["-i", str(f)]
            parts = "".join(
                f"[{n}:a]aresample=16000,aformat=channel_layouts=mono,apad=pad_dur={GAP_S}[a{n}];"
                for n in range(len(files)))
            joined = "".join(f"[a{n}]" for n in range(len(files)))
            cmd += ["-filter_complex", f"{parts}{joined}concat=n={len(files)}:v=0:a=1", str(out / f"{name}.wav")]
            subprocess.run(cmd, check=True)
            (out / f"{name}.txt").write_text(" ".join(sentences[i]["ref"] for i in ids) + "\n")
            print(out.name, name)


if __name__ == "__main__":
    main()
