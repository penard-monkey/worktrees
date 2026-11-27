"""Speak the test sentences with ElevenLabs text-to-speech.

  python tts_elevenlabs.py --list                       voices on the account (name, id, labels)
  python tts_elevenlabs.py --voice valentina=<voice id> --voice adam=<voice id>

Writes audio/eleven-<name>/<sentence id>.mp3. Files that exist are kept, so a
second run only fills gaps. The key is read from ELEVENLABS_API_KEY and is
never printed. Only the sentence text is sent.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request

from common import HERE, expand_alternates, load_sentences, plain

API = "https://api.elevenlabs.io"


def call(path, key, body=None):
    req = urllib.request.Request(
        API + path,
        data=json.dumps(body).encode() if body is not None else None,
        headers={"xi-api-key": key, "Content-Type": "application/json"},
    )
    try:
        return urllib.request.urlopen(req, timeout=120).read()
    except urllib.error.HTTPError as e:
        sys.exit(f"ElevenLabs answered {e.code}: {e.read().decode(errors='replace')[:400]}")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--list", action="store_true")
    p.add_argument("--voice", action="append", default=[], metavar="NAME=VOICE_ID")
    p.add_argument("--model", default="eleven_multilingual_v2")
    a = p.parse_args()
    key = os.environ.get("ELEVENLABS_API_KEY") or os.environ.get("XI_API_KEY")
    if not key:
        sys.exit("set ELEVENLABS_API_KEY")

    if a.list:
        for v in json.loads(call("/v1/voices", key))["voices"]:
            labels = v.get("labels") or {}
            langs = ",".join(sorted({l.get("language", "") for l in v.get("verified_languages") or []}))
            print(f"{v['voice_id']}  {v['name']:<40.40} {v.get('category', ''):<12} "
                  f"{labels.get('language', '')} {labels.get('accent', '')} {labels.get('gender', '')} [{langs}]")
        return

    if not a.voice:
        sys.exit("name at least one --voice NAME=VOICE_ID (see --list)")
    for spec in a.voice:
        name, voice_id = spec.split("=", 1)
        out = HERE / "audio" / f"eleven-{name}"
        out.mkdir(parents=True, exist_ok=True)
        for sid, s in load_sentences().items():
            dst = out / f"{sid}.mp3"
            if dst.exists():
                continue
            text = plain(expand_alternates(s["ref"])[0])
            audio = call(f"/v1/text-to-speech/{voice_id}?output_format=mp3_44100_128", key,
                         {"text": text, "model_id": a.model})
            dst.write_bytes(audio)
            print(f"{out.name}/{dst.name}", flush=True)


if __name__ == "__main__":
    main()
