#!/bin/sh
# Run every engine over the audio sets, one after another (never in parallel:
# they share the GPU and the timings would mean nothing).
#
#   ./run_all.sh                 every set under audio/
#   ./run_all.sh david           only audio/david
#   ONLY=turbo,voxtral-4bit ./run_all.sh
#
# BAKEOFF_HOME holds the venv, whisper.cpp and the logs (see README.md).
set -u
cd "$(dirname "$0")"
B=${BAKEOFF_HOME:-$HOME/.cache/worktrees/worktrees/research-voice-model-bakeoff}
PY=$B/venv/bin/python
WC=$B/whisper.cpp
SETS=${1:+--sets $1}
mkdir -p "$B/logs"

run() {
  name=$1; shift
  case ",${ONLY:-$name}," in *",$name,"*) ;; *) return ;; esac
  printf '%s ... ' "$name"
  if "$PY" run.py "$name" $SETS "$@" > "$B/logs/$name.log" 2>&1; then echo ok
  else echo "FAILED (see $B/logs/$name.log)"; fi
}

T=mlx-community/whisper-large-v3-turbo
L=mlx-community/whisper-large-v3-mlx
V=mlx-community/Voxtral-Mini-4B-Realtime-2602
run turbo              --engine mlx-whisper --model $T
run turbo-prompt       --engine mlx-whisper --model $T --prompt
run large-v3           --engine mlx-whisper --model $L
run large-v3-prompt    --engine mlx-whisper --model $L --prompt
# labelled variants: language forced instead of detected
run turbo-force-es         --engine mlx-whisper --model $T --language es
run turbo-force-en         --engine mlx-whisper --model $T --language en
run turbo-prompt-force-es  --engine mlx-whisper --model $T --language es --prompt
run cpp-turbo          --engine whispercpp --server $WC/build/bin/whisper-server --model $WC/models/ggml-large-v3-turbo.bin
run cpp-turbo-prompt   --engine whispercpp --server $WC/build/bin/whisper-server --model $WC/models/ggml-large-v3-turbo.bin --prompt
# the recommended setup: prompted, cut at pauses and transcribed piece by piece
run cpp-turbo-prompt-split0.35 --engine whispercpp --server $WC/build/bin/whisper-server --model $WC/models/ggml-large-v3-turbo.bin --prompt --split-pauses 0.35
run cpp-turbo-q5       --engine whispercpp --server $WC/build/bin/whisper-server --model $WC/models/ggml-large-v3-turbo-q5_0.bin
run cpp-turbo-q5-prompt --engine whispercpp --server $WC/build/bin/whisper-server --model $WC/models/ggml-large-v3-turbo-q5_0.bin --prompt
run voxtral-4bit       --engine voxtral --model $V-4bit
run voxtral-4bit-2400  --engine voxtral --model $V-4bit --delay-ms 2400
run voxtral-fp16       --engine voxtral --model $V-fp16
[ -n "${ELEVENLABS_API_KEY:-}" ] && run scribe --engine scribe --model "${SCRIBE_MODEL:-scribe_v2}"
"$PY" score.py ${1:+--sets $1}
