"""Fallback audio with macOS's built-in voices (no account, no network).

  python tts_say.py            audio/say-paulina (es_MX voice), audio/say-samantha (en_US voice)

Each voice reads every sentence, so the mixed ones are spoken with one
language's accent throughout. Useful to try the harness; a weaker test than
ElevenLabs' multilingual voices or a real recording.
"""
import subprocess
import sys

from common import HERE, expand_alternates, load_sentences, plain

VOICES = {"say-paulina": "Paulina", "say-samantha": "Samantha"}
for folder, voice in VOICES.items():
    out = HERE / "audio" / folder
    out.mkdir(parents=True, exist_ok=True)
    for sid, s in load_sentences().items():
        text = plain(expand_alternates(s["ref"])[0])
        dst = out / f"{sid}.aiff"
        if not dst.exists():
            subprocess.run(["say", "-v", voice, "-o", str(dst), text], check=True)
    print(folder, len(list(out.glob("*.aiff"))), file=sys.stderr)
