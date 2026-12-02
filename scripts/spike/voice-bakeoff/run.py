"""Run one engine over every audio set and record what it wrote and how long
it took. One engine per process, so load time and memory are that engine's.

  python run.py NAME --engine mlx-whisper --model mlx-community/whisper-large-v3-turbo [--prompt] [--language es]
  python run.py NAME --engine whispercpp --model /path/ggml-large-v3-turbo.bin --server /path/whisper-server [--prompt]
  python run.py NAME --engine voxtral --model mlx-community/Voxtral-Mini-4B-Realtime-2602-fp16 [--delay-ms 480]
  python run.py NAME --engine scribe            (cloud; needs ELEVENLABS_API_KEY)

Writes results/NAME/<set>.jsonl and results/NAME/meta.json.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
import uuid
import wave
from pathlib import Path

import numpy as np

from common import HERE, audio_sets, load_sentences, reference_for

T0 = time.perf_counter()

# The "project vocabulary" prompt for the Whisper variants. Mixed on purpose:
# Whisper's prompt is previous-text context, so a prompt that itself switches
# language is the documented way to tell it switching is expected.
PROMPT = (
    "Dictado para un agente de código, mezclando español and English en la misma frase. "
    "Vocabulario: worktree, branch, pull request, merge, rebase, commit, diff, brief, "
    "Claude, Codex, Kimi, cargo test, make lint, serve, dispatch.rs, timeout, settings."
)


def wav16(src: Path, cache: Path) -> Path:
    """16 kHz mono 16-bit wav, made once. Decoding is not part of any timing."""
    dst = cache / src.parent.name / (src.stem + ".wav")
    if not dst.exists() or dst.stat().st_mtime < src.stat().st_mtime:
        dst.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-i", str(src),
             "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", str(dst)],
            check=True,
        )
    return dst


def read_wav(path: Path) -> np.ndarray:
    with wave.open(str(path), "rb") as w:
        assert w.getframerate() == 16000 and w.getnchannels() == 1 and w.getsampwidth() == 2
        pcm = np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16)
    return pcm.astype(np.float32) / 32768.0


def split_at_pauses(wav: Path, tmp: Path, min_pause_s: float, min_piece_s: float = 1.5) -> list[Path]:
    """Cut a recording in the middle of every pause of min_pause_s or longer.
    A piece shorter than min_piece_s stays with the one before it."""
    x = read_wav(wav)
    hop = 480  # 30 ms
    rms = np.array([np.sqrt(np.mean(x[i:i + hop] ** 2)) for i in range(0, len(x) - hop, hop)])
    quiet = rms < 0.03 * np.percentile(rms, 95)
    cuts, start = [], None
    for i, q in enumerate(list(quiet) + [False]):
        if q and start is None:
            start = i
        elif not q and start is not None:
            if start > 0 and i < len(quiet) and (i - start) * hop / 16000 >= min_pause_s:
                cuts.append((start + i) // 2 * hop)
            start = None
    bounds = [0]
    for c in cuts:
        if (c - bounds[-1]) / 16000 >= min_piece_s:
            bounds.append(c)
    if len(bounds) > 1 and (len(x) - bounds[-1]) / 16000 < min_piece_s:
        bounds.pop()
    bounds.append(len(x))
    tmp.mkdir(parents=True, exist_ok=True)
    pieces = []
    for n, (a, b) in enumerate(zip(bounds, bounds[1:])):
        dst = tmp / f"{wav.stem}.{n}.wav"
        with wave.open(str(dst), "wb") as w:
            w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
            w.writeframes((x[a:b] * 32767).astype(np.int16).tobytes())
        pieces.append(dst)
    return pieces


def footprint(pid: int) -> dict:
    """macOS physical footprint (includes GPU memory on Apple Silicon), MB."""
    try:
        out = subprocess.run(["footprint", "-p", str(pid)], capture_output=True, text=True).stdout
    except FileNotFoundError:
        return {}

    def mb(label):
        m = re.search(rf"{label}:\s+([\d.]+)\s+(KB|MB|GB)", out)
        if not m:
            return None
        return round(float(m.group(1)) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[m.group(2)], 1)

    return {"footprint_mb": mb("phys_footprint"), "footprint_peak_mb": mb("phys_footprint_peak")}


def dir_size_mb(path: Path) -> float:
    path = Path(path)
    if path.is_file():
        return round(path.stat().st_size / 1e6, 1)
    seen, total = set(), 0
    for f in path.rglob("*"):
        if f.is_file():
            r = f.resolve()
            if r not in seen:
                seen.add(r)
                total += r.stat().st_size
    return round(total / 1e6, 1)


# ---------------------------------------------------------------- engines


class MlxWhisper:
    def __init__(self, a):
        import mlx.core as mx
        import mlx_whisper
        from huggingface_hub import snapshot_download
        from mlx_whisper.transcribe import ModelHolder

        self.mx, self.mw, self.a = mx, mlx_whisper, a
        self.path = snapshot_download(a.model, local_files_only=True)
        ModelHolder.get_model(a.model, mx.float16)
        self.pid = os.getpid()
        self.size_mb = dir_size_mb(Path(self.path))

    def transcribe(self, wav: Path) -> dict:
        audio = read_wav(wav)
        t = time.perf_counter()
        kw = {"path_or_hf_repo": self.a.model, "condition_on_previous_text": False, "verbose": None}
        if self.a.prompt:
            kw["initial_prompt"] = PROMPT
        if self.a.language:
            kw["language"] = self.a.language
        r = self.mw.transcribe(audio, **kw)
        return {"hyp": r["text"].strip(), "final_s": time.perf_counter() - t, "language": r.get("language")}

    def close(self):
        pass


class WhisperCpp:
    def __init__(self, a):
        self.a = a
        self.port = a.port
        self.proc = subprocess.Popen(
            [a.server, "-m", a.model, "-l", a.language or "auto", "--host", "127.0.0.1",
             "--port", str(self.port)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        self.pid = self.proc.pid
        self.size_mb = dir_size_mb(Path(a.model))
        deadline = time.time() + 120
        while True:
            if self.proc.poll() is not None:
                raise RuntimeError("whisper-server exited")
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{self.port}/", timeout=1)
                break
            except Exception:
                if time.time() > deadline:
                    self.proc.kill()
                    raise
                time.sleep(0.05)

    def transcribe(self, wav: Path) -> dict:
        fields = {"response_format": "verbose_json", "temperature": "0.0",
                  "language": self.a.language or "auto"}
        if self.a.prompt:
            fields["prompt"] = PROMPT
        b = uuid.uuid4().hex
        body = b""
        for k, v in fields.items():
            body += f'--{b}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
        body += (f'--{b}\r\nContent-Disposition: form-data; name="file"; filename="a.wav"\r\n'
                 "Content-Type: audio/wav\r\n\r\n").encode() + wav.read_bytes() + f"\r\n--{b}--\r\n".encode()
        req = urllib.request.Request(
            f"http://127.0.0.1:{self.port}/inference", data=body,
            headers={"Content-Type": f"multipart/form-data; boundary={b}"},
        )
        t = time.perf_counter()
        r = json.loads(urllib.request.urlopen(req, timeout=300).read())
        dt = time.perf_counter() - t
        text = re.sub(r"\s+", " ", r.get("text", "")).strip()
        return {"hyp": text, "final_s": dt, "language": r.get("detected_language") or r.get("language")}

    def close(self):
        self.proc.terminate()
        try:
            self.proc.wait(5)
        except subprocess.TimeoutExpired:
            self.proc.kill()


class Voxtral:
    """Fed in real time: 80 ms of audio every 80 ms of wall clock, as a
    microphone would. `first_text_s` counts from the start of the audio,
    `final_s` from the moment the last sample was handed over."""

    CHUNK = 1280  # 80 ms at 16 kHz, the model's frame

    def __init__(self, a):
        from huggingface_hub import snapshot_download
        from mlx_audio.stt.utils import load_model

        self.a = a
        self.path = snapshot_download(a.model, local_files_only=True)
        self.model = load_model(a.model)
        self.pid = os.getpid()
        self.size_mb = dir_size_mb(Path(self.path))

    def transcribe(self, wav: Path) -> dict:
        audio = read_wav(wav)
        sess = self.model.create_streaming_session(transcription_delay_ms=self.a.delay_ms)
        parts: list[str] = []
        first = None
        max_lag = 0.0
        start = time.perf_counter()
        fed = 0
        end_t = None
        while not sess.done:
            now = time.perf_counter() - start
            if fed < len(audio):
                due = min(len(audio), int(now * 16000) // self.CHUNK * self.CHUNK + self.CHUNK)
                if not self.a.realtime:
                    due = len(audio)
                if due > fed:
                    # how far behind the microphone the loop is when it gets here
                    max_lag = max(max_lag, now - fed / 16000 - self.CHUNK / 16000)
                    sess.feed(audio[fed:due])
                    fed = due
                if fed >= len(audio):
                    sess.close()
                    end_t = time.perf_counter()
            deltas = sess.step(max_decode_tokens=4)
            if deltas:
                text = "".join(deltas)
                if first is None and text.strip():
                    first = time.perf_counter() - start
                parts.append(text)
            elif fed < len(audio):
                # nothing to do until the next 80 ms of audio exists
                nxt = start + (fed + self.CHUNK) / 16000
                time.sleep(max(0.0, min(0.005, nxt - time.perf_counter())))
        done = time.perf_counter()
        return {
            "hyp": re.sub(r"\s+", " ", "".join(parts)).strip(),
            "final_s": done - end_t,
            "first_text_s": first,
            "max_lag_s": round(max(0.0, max_lag), 3),
            "language": None,
        }

    def close(self):
        pass


class Scribe:
    """ElevenLabs' cloud model, as a reference point. Timing includes upload."""

    def __init__(self, a):
        self.key = os.environ["ELEVENLABS_API_KEY"]
        self.a = a
        self.pid = None
        self.size_mb = None

    def transcribe(self, wav: Path) -> dict:
        b = uuid.uuid4().hex
        body = (f'--{b}\r\nContent-Disposition: form-data; name="model_id"\r\n\r\n{self.a.model}\r\n'
                f'--{b}\r\nContent-Disposition: form-data; name="file"; filename="a.wav"\r\n'
                "Content-Type: audio/wav\r\n\r\n").encode() + wav.read_bytes() + f"\r\n--{b}--\r\n".encode()
        req = urllib.request.Request(
            "https://api.elevenlabs.io/v1/speech-to-text", data=body,
            headers={"xi-api-key": self.key, "Content-Type": f"multipart/form-data; boundary={b}"},
        )
        t = time.perf_counter()
        r = json.loads(urllib.request.urlopen(req, timeout=120).read())
        return {"hyp": r.get("text", "").strip(), "final_s": time.perf_counter() - t,
                "language": r.get("language_code")}

    def close(self):
        pass


ENGINES = {"mlx-whisper": MlxWhisper, "whispercpp": WhisperCpp, "voxtral": Voxtral, "scribe": Scribe}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name")
    p.add_argument("--engine", required=True, choices=ENGINES)
    p.add_argument("--model", default="scribe_v2")
    p.add_argument("--prompt", action="store_true")
    p.add_argument("--language", default=None, help="force a language (labelled variant); default auto")
    p.add_argument("--server", help="whisper.cpp's whisper-server binary")
    p.add_argument("--port", type=int, default=8791)
    p.add_argument("--delay-ms", type=int, default=480)
    p.add_argument("--no-realtime", dest="realtime", action="store_false",
                   help="voxtral: hand over the whole file at once")
    p.add_argument("--audio-dir", default=str(HERE / "audio"))
    p.add_argument("--sets", default=None, help="comma separated; default every set")
    p.add_argument("--split-pauses", type=float, default=None, metavar="SECONDS",
                   help="cut each recording at pauses this long and transcribe the pieces one by one, "
                        "so the language is detected per piece (final_s is then the LAST piece's time)")
    p.add_argument("--passes", type=int, default=1, help="timing passes per file (text from the first)")
    a = p.parse_args()

    audio_dir = Path(a.audio_dir)
    sets = audio_sets(audio_dir)
    if a.sets:
        sets = {k: v for k, v in sets.items() if k in a.sets.split(",")}
    sentences = load_sentences()
    cache = audio_dir / ".wav16"
    jobs = []
    for name, files in sets.items():
        for f in files:
            ref = reference_for(f, sentences)
            if ref is None:
                print(f"skip {f}: no {f.stem}.txt and no sentence named {f.stem}", file=sys.stderr)
                continue
            jobs.append((name, f, wav16(f, cache), ref))
    if not jobs:
        sys.exit(f"no audio with references under {audio_dir}")

    t_load = time.perf_counter()
    eng = ENGINES[a.engine](a)
    load_s = time.perf_counter() - t_load
    if a.split_pauses:
        whole = eng.transcribe

        def in_pieces(wav):
            rs = [whole(piece) for piece in split_at_pauses(wav, cache / "pieces", a.split_pauses)]
            return {"hyp": " ".join(r["hyp"] for r in rs), "final_s": rs[-1]["final_s"],
                    "pieces": len(rs), "languages": [r.get("language") for r in rs]}

        eng.transcribe = in_pieces
    # First transcription is the cold one: weights page in, kernels compile.
    t = time.perf_counter()
    first = eng.transcribe(jobs[0][2])
    first_s = time.perf_counter() - t
    ready_s = time.perf_counter() - T0

    out_dir = HERE / "results" / a.name
    out_dir.mkdir(parents=True, exist_ok=True)
    for f in out_dir.glob("*.jsonl"):
        if f.stem in sets:
            f.unlink()
    for set_name, src, wav, ref in jobs:
        dur = len(read_wav(wav)) / 16000
        runs = [eng.transcribe(wav) for _ in range(a.passes)]
        row = dict(runs[0], id=ref["id"], cat=ref["cat"], file=src.name, audio_s=round(dur, 3),
                   final_s_all=[round(r["final_s"], 4) for r in runs])
        row["final_s"] = round(sorted(r["final_s"] for r in runs)[len(runs) // 2], 4)
        with open(out_dir / f"{set_name}.jsonl", "a") as fh:
            fh.write(json.dumps(row, ensure_ascii=False) + "\n")
        print(f"{set_name}/{ref['id']} {row['final_s']:.2f}s  {row['hyp']}", flush=True)

    meta = {
        "name": a.name, "engine": a.engine, "model": Path(a.model).name if a.engine == "whispercpp" else a.model,
        "prompt": a.prompt, "split_pauses_s": a.split_pauses,
        "language": a.language or "auto", "delay_ms": a.delay_ms if a.engine == "voxtral" else None,
        "realtime_feed": a.realtime if a.engine == "voxtral" else None,
        "load_s": round(load_s, 3), "first_transcription_s": round(first_s, 3),
        "process_start_to_first_text_s": round(ready_s, 3),
        "model_size_mb": eng.size_mb, "first_hyp": first["hyp"],
    }
    if eng.pid:
        meta.update(footprint(eng.pid))
    if a.engine in ("mlx-whisper", "voxtral"):
        import mlx.core as mx
        meta["mlx_peak_mb"] = round(mx.get_peak_memory() / 1e6, 1)
        meta["mlx_active_mb"] = round(mx.get_active_memory() / 1e6, 1)
    eng.close()
    (out_dir / "meta.json").write_text(json.dumps(meta, indent=2, ensure_ascii=False) + "\n")
    print(json.dumps(meta, ensure_ascii=False))


if __name__ == "__main__":
    main()
