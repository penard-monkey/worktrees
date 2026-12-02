#!/usr/bin/env bash
# Regenerate the README desktop-app media (docs/media/desktop-*.{gif,png}).
#
# Starts the browser mock harness (VITE_MOCK=1), drives it with Node Playwright
# (record-readme.cjs: the chat view with its fixture conversation, the terminal
# view, the Home overview, and one chat flow as video), encodes the webm to a
# gif with ffmpeg, and copies the results into docs/media. Deterministic: same
# fixtures every run (`?turns=readme&agentprompt=readme` in the mock).
#
# Deps: node_modules installed (pnpm i), ffmpeg, and Playwright's chromium
# (`npx playwright install chromium`). The `playwright` package itself is
# installed on first run into a cache dir (PW_DIR), never into the repo.
#
# Usage:  app/scripts/record-readme.sh        # PORT=1425 by default
set -euo pipefail

APP_DIR="$(cd "$(dirname "$0")/.." && pwd)"      # app/
ROOT_DIR="$(cd "$APP_DIR/.." && pwd)"            # repo root
MEDIA_DIR="$ROOT_DIR/docs/media"
PORT="${PORT:-1425}"
PW_VERSION="${PW_VERSION:-1.65.2}"
PW_DIR="${PW_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/worktrees/readme-media-pw-$PW_VERSION}"
OUT="$(mktemp -d)"
trap 'kill "$(cat "$OUT/vite.pid" 2>/dev/null)" 2>/dev/null || true; rm -rf "$OUT"' EXIT

command -v ffmpeg >/dev/null || { echo "ffmpeg is required" >&2; exit 1; }
if [ ! -d "$PW_DIR/node_modules/playwright" ]; then
  echo "→ installing playwright@$PW_VERSION into $PW_DIR"
  mkdir -p "$PW_DIR"
  ( cd "$PW_DIR" && npm init -y >/dev/null && npm i --silent "playwright@$PW_VERSION" )
fi

echo "→ starting mock harness on :$PORT"
( cd "$APP_DIR" && VITE_MOCK=1 ./node_modules/.bin/vite --port "$PORT" --strictPort --force \
    >"$OUT/vite.log" 2>&1 & echo $! >"$OUT/vite.pid" )
for _ in $(seq 1 60); do
  curl -sf "http://localhost:$PORT/" >/dev/null 2>&1 && break
  sleep 0.25
done

echo "→ recording flow + stills"
NODE_PATH="$PW_DIR/node_modules" node "$APP_DIR/scripts/record-readme.cjs" --port "$PORT" --out "$OUT"

echo "→ encoding gif"
WEBM="$(find "$OUT" -name '*.webm' | head -1)"
TRIM="$(cat "$OUT/trim.txt")"
ffmpeg -v error -y -ss "$TRIM" -i "$WEBM" \
  -vf "fps=8,scale=920:-1:flags=lanczos,palettegen=stats_mode=diff:max_colors=40" "$OUT/palette.png"
ffmpeg -v error -y -ss "$TRIM" -i "$WEBM" -i "$OUT/palette.png" \
  -lavfi "fps=8,scale=920:-1:flags=lanczos[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" \
  "$OUT/desktop-flow.gif"

mkdir -p "$MEDIA_DIR"
cp "$OUT/desktop-flow.gif"   "$MEDIA_DIR/desktop-flow.gif"
cp "$OUT/shot_home.png"      "$MEDIA_DIR/desktop-overview.png"
cp "$OUT/shot_chat.png"      "$MEDIA_DIR/desktop-chat.png"
cp "$OUT/shot_terminal.png"  "$MEDIA_DIR/desktop-terminal.png"
rm -f "$MEDIA_DIR/desktop-session.png"
echo "✓ wrote $MEDIA_DIR/desktop-{flow.gif,overview.png,chat.png,terminal.png}"
