#!/bin/bash
# Runs INSIDE a test VM (ssh … bash -s -- <tag>), never on the host.
# Installs a PUBLISHED release the way a user does: quit the app, then
# `curl …/<tag>/install.sh | WORKTREES_INSTALL_APP=1 bash`, which fetches that
# tag's CLI and app from GitHub, checksum-verified. Then starts the app again.
# macOS (osascript quit, /Applications/Riverpup.app, or worktrees.app from a
# release before it) and Linux (the AppImage in ~/Applications, started inside
# the GNOME session by ~/launch-app.sh).
# Beta switches are NOT set here: the run turns them on through the UI.
# Prints one JSON line the driver reads.
set -u
tag="${1:?tag}"
export PATH="$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
os=$(uname -s)

# The config dir under either identifier: a release before Riverpup's uses
# the old one, and Riverpup moves it to the new one and links the old path.
if [ "$os" = Darwin ]; then
  base="$HOME/Library/Application Support"
  osascript -e 'tell application id "net.casadelvalle.riverpup" to quit' >/dev/null 2>&1
  osascript -e 'tell application id "net.casadelvalle.worktrees" to quit' >/dev/null 2>&1
  for _ in $(seq 1 10); do pgrep -f '[.]app/Contents/MacOS/app' >/dev/null || break; sleep 1; done
  for _ in $(seq 1 10); do pgrep -f '(riverpup|worktrees) serve' >/dev/null || break; sleep 1; done
  pkill -f '[.]app/Contents/MacOS/(riverpup|worktrees) serve' 2>/dev/null; sleep 1
else
  base="$HOME/.config"
  pkill -x riverpup-app 2>/dev/null; pkill -x worktrees-app 2>/dev/null
  for _ in $(seq 1 10); do pgrep -x riverpup-app >/dev/null || pgrep -x worktrees-app >/dev/null || break; sleep 1; done
  pkill -f '(riverpup|worktrees) serve' 2>/dev/null; sleep 1
fi

log="$HOME/vmlab-install-$tag.log"
curl -fsSL "https://raw.githubusercontent.com/penard-monkey/worktrees/$tag/install.sh" \
  | RIVERPUP_INSTALL_APP=1 WORKTREES_INSTALL_APP=1 bash >"$log" 2>&1
rc=$?
# A Riverpup release (1.0 and later) installs `riverpup`; a Worktrees one,
# `worktrees`.
cli=riverpup
case "$tag" in v0.*) cli=worktrees ;; esac

if [ "$os" = Darwin ]; then
  bundle=/Applications/Riverpup.app
  [ -d "$bundle" ] || bundle=/Applications/worktrees.app
  open -a "$bundle"
  app_v=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$bundle/Contents/Info.plist" 2>/dev/null)
else
  "$HOME/launch-app.sh" >/dev/null 2>&1
  # The AppImage carries the CLI beside the GUI: its version is the bundle's.
  app_v=$(grep -o 'installed: .*AppImage.*' "$log" | head -1)
fi
for _ in $(seq 1 40); do
  { [ -s "$base/net.casadelvalle.riverpup/serve.json" ] || [ -s "$base/net.casadelvalle.worktrees/serve.json" ]; } \
    && "$cli" serve call shares_all >/dev/null 2>&1 && break
  sleep 1
done
v=$("$cli" --version 2>/dev/null | awk '{print $2}')
up=false; "$cli" serve call shares_all >/dev/null 2>&1 && up=true
sv=$(grep -o 'startup v[0-9.]*' "$HOME/.cache/$cli/serve.log" 2>/dev/null | tail -1)
printf '{"install_rc":%s,"cli":"%s","app_bundle":"%s","serve_up":%s,"serve_log":"%s"}\n' \
  "$rc" "$v" "$app_v" "$up" "$sv"
