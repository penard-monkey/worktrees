#!/usr/bin/env bash
# worktrees installer — usage:
#   curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/main/install.sh | bash
# Recommended (reproducible) team form — pin the tag:
#   curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/vX.Y.Z/install.sh | bash
# A tagged copy installs ITS OWN release (SCRIPT_VERSION below) for every tag
# after v0.29.0. v0.29.0 and older predate that and install latest unless you
# also set WORKTREES_INSTALL_VERSION on the `bash` side of the pipe.
#
# Installs the LATEST RELEASE (not main) to ~/.local/bin/riverpup, with
# ~/.local/bin/worktrees, its name before Riverpup, linked to it. The CLI is a
# compiled binary: this fetches the prebuilt binary for your platform, or (if
# none matches, or you set RIVERPUP_INSTALL_FROM_SOURCE=1) builds it from source
# with cargo. A release before Riverpup's installs as `worktrees`, as it always did.
#   RIVERPUP_INSTALL_VERSION=v0.1.0      pin a specific release
#   RIVERPUP_INSTALL_DIR=~/bin           alternate target dir
#   RIVERPUP_INSTALL_FROM_SOURCE=1       force a cargo build from source
#   RIVERPUP_INSTALL_APP=1|0             also install the desktop app / never ask
#   RIVERPUP_INSTALL_FORCE=1             replace a clone's `make install` links
#   install.sh --with-app                same as RIVERPUP_INSTALL_APP=1
#   install.sh --uninstall               remove the installed binary (only that)
# Each RIVERPUP_INSTALL_* is also read as WORKTREES_INSTALL_*, its name before
# Riverpup, which an older app passes when it runs this script.
#
# Requirements: curl, git >= 2.23 and tmux. tmux is NOT optional — a place is a
# tmux session, so the installer stops if it is missing: on macOS it offers to
# run `brew install tmux` (when a terminal is attached to ask on); on Linux it
# prints your distribution's install command and exits without running anything.
#
# Desktop app: with a terminal attached the installer OFFERS to install it,
# checksum-verified. macOS: Riverpup.app to /Applications (then the quarantine
# attr is stripped — the bundle is unsigned; you explicitly chose to install it).
# Linux: the AppImage to ~/Applications/Riverpup.AppImage plus a desktop entry
# in ~/.local/share/applications. Either replaces the app as it was named before
# Riverpup (worktrees.app, worktrees.AppImage and its entry) when it is ours. Neither puts anything on PATH: the CLI the app
# carries inside it is private, and the CLI you run is the one installed above.
# Both use the system's tmux and git.
#
# Checksums: a downloaded binary is verified against the release's checksums.txt.
# This protects against truncation/corruption — it does NOT prove authorship (the
# checksums come from the same repo). curl|bash of this installer is
# trust-on-first-use; pin the tag form above once you trust it.
set -euo pipefail

REPO="penard-monkey/worktrees"
BIN_NAME="riverpup"
# The CLI's name before Riverpup: kept beside it as a link through 1.x, and
# what a release before Riverpup's installs.
LEGACY_BIN_NAME="worktrees"
# The release this copy of the script belongs to. A script piped into bash
# cannot see the URL it came from, so a tagged copy knows its tag only by
# carrying it. Kept equal to the workspace version in Cargo.toml — test/misc.bats,
# `make release` and release.yml all refuse a mismatch — so main's copy names the
# newest release too, except between a version bump and its tag, when that
# release does not exist yet and resolution falls through to latest.
SCRIPT_VERSION="v0.62.0"

sha256_check() {   # reads "<hash>  <name>" on stdin, verifies <name> in cwd
  if command -v sha256sum >/dev/null 2>&1; then sha256sum -c -
  else shasum -a 256 -c -; fi
}

detect_triple() {  # Rust target triple for this host, or "" if unknown
  case "$(uname -s)/$(uname -m)" in
    Darwin/arm64)               echo aarch64-apple-darwin ;;
    Darwin/x86_64)              echo x86_64-apple-darwin ;;
    Linux/x86_64)               echo x86_64-unknown-linux-gnu ;;
    Linux/aarch64|Linux/arm64)  echo aarch64-unknown-linux-gnu ;;
    *)                          echo "" ;;
  esac
}

# Called ONLY when tmux is absent. tmux is a hard requirement (a place IS a tmux
# session: 'open' needs it, 'new' degrades), so this never returns unless tmux is
# on PATH afterwards — every other branch exits 1.
require_tmux() {
  local ans="" mgr=""
  if [ "$(uname -s)" = Darwin ]; then
    if ! command -v brew >/dev/null 2>&1; then
      echo "ERROR: tmux is required and Homebrew is missing." >&2
      echo "       Install Homebrew first: https://brew.sh — then 'brew install tmux' and re-run this installer." >&2
      exit 1
    fi
    # curl|bash: stdin is the script itself — ask on the controlling terminal.
    # ([ -r /dev/tty ] passes even with NO controlling tty; actually open it.)
    if ! { : < /dev/tty && : > /dev/tty; } 2>/dev/null; then
      echo "ERROR: tmux is required (and there is no terminal to ask on)." >&2
      echo "       Run 'brew install tmux', then re-run this installer." >&2
      exit 1
    fi
    printf '\ntmux is required. Install it via Homebrew now? [Y/n] ' > /dev/tty
    IFS= read -r ans < /dev/tty || ans=""
    case "$ans" in
      n|N|no|NO|No)
        echo "ERROR: tmux is required." >&2
        echo "       Run 'brew install tmux', then re-run this installer." >&2
        exit 1
        ;;
    esac
    brew install tmux || { echo "ERROR: 'brew install tmux' failed — install tmux, then re-run this installer." >&2; exit 1; }
    if ! command -v tmux >/dev/null 2>&1; then
      echo "ERROR: tmux is still not on PATH after 'brew install tmux'." >&2
      echo "       Make sure brew's bin dir is on your PATH (eval \"\$(brew shellenv)\"), then re-run this installer." >&2
      exit 1
    fi
    return 0
  fi

  # Linux: never run a package manager on the user's behalf — name the command.
  if command -v apt-get >/dev/null 2>&1; then mgr="sudo apt-get install tmux"
  elif command -v dnf >/dev/null 2>&1; then mgr="sudo dnf install tmux"
  elif command -v pacman >/dev/null 2>&1; then mgr="sudo pacman -S tmux"
  elif command -v zypper >/dev/null 2>&1; then mgr="sudo zypper install tmux"
  else mgr="install tmux with your distribution's package manager"
  fi
  echo "ERROR: tmux is required. Install it: $mgr" >&2
  echo "       Then re-run this installer." >&2
  exit 1
}

# Where the Linux desktop app goes: ~/Applications, the directory AppImage
# integrators (AppImageLauncher) use — and, deliberately, not ~/.local/bin, so
# the app can never sit on PATH beside the CLI.
linux_app_dir() { echo "$HOME/Applications"; }

# Download the desktop-app asset for this host and verify its checksum, and set
# APP_ASSET to the name it had. A release before Riverpup's names it
# worktrees-app-<triple>.<ext>, which is tried second, so a pinned older version
# still installs. Returns 1 (after saying so) when the release has neither;
# exits on a mismatch.
APP_ASSET=""
fetch_app_asset() {  # $1 version  $2 release download url  $3 tmp dir  $4 triple  $5 ext
  local version="$1" dl="$2" tmp="$3" asset
  APP_ASSET=""
  for asset in "riverpup-app-$4.$5" "worktrees-app-$4.$5"; do
    echo "fetching $asset ..."
    if curl -fsSL -o "$tmp/$asset" "$dl/$asset" 2>/dev/null; then APP_ASSET="$asset"; break; fi
  done
  if [ -z "$APP_ASSET" ]; then
    echo "NOTE: release $version has no desktop-app bundle (riverpup-app-$4.$5) — app install skipped." >&2
    echo "      From a clone: make install-app" >&2
    return 1
  fi
  asset="$APP_ASSET"
  if [ -f "$tmp/checksums.txt" ] || curl -fsSL -o "$tmp/checksums.txt" "$dl/checksums.txt" 2>/dev/null; then
    ( cd "$tmp" && grep "  $asset\$" checksums.txt | sha256_check ) \
      || { echo "ERROR: app checksum verification FAILED" >&2; exit 1; }
    echo "app checksum ok (integrity only — not authorship; see header note)"
  else
    echo "WARNING: no checksums.txt on release $version — skipping app verification" >&2
  fi
}

install_app() {  # $1 version  $2 release download url  $3 tmp dir
  case "$(uname -s)" in
    Darwin) install_app_macos "$@" ;;
    Linux)  install_app_linux "$@" ;;
  esac
}

install_app_linux() {  # $1 version  $2 release download url  $3 tmp dir
  local version="$1" dl="$2" tmp="$3"
  local triple; triple="$(detect_triple)"
  fetch_app_asset "$version" "$dl" "$tmp" "$triple" AppImage || return 0
  local asset="$APP_ASSET"
  # A release before Riverpup's is installed under its own names.
  local name=Riverpup id=riverpup gui=riverpup-app
  case "$asset" in worktrees-app-*) name=worktrees id=worktrees gui=worktrees-app ;; esac
  local appdir; appdir="$(linux_app_dir)"
  local app="$appdir/$name.AppImage"
  mkdir -p "$appdir"
  chmod 0755 "$tmp/$asset"
  # Beside the target, then renamed over it: a running copy keeps its own inode.
  mv -f "$tmp/$asset" "$appdir/.$name.AppImage.new"
  mv -f "$appdir/.$name.AppImage.new" "$app"
  echo "installed: $app"

  # The icon comes out of the AppImage itself. `--appimage-extract` runs the
  # AppImage's runtime (no FUSE needed for it) — the program just installed.
  # Best effort: without it the entry still launches, with a generic icon.
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" icon=""
  if ( cd "$tmp" && "$app" --appimage-extract 'usr/share/icons/hicolor/128x128/apps/*.png' ) >/dev/null 2>&1; then
    icon="$(find "$tmp/squashfs-root/usr/share/icons/hicolor/128x128/apps" -name '*.png' 2>/dev/null | head -n 1)"
  fi
  if [ -n "$icon" ]; then
    mkdir -p "$data/icons/hicolor/128x128/apps"
    cp "$icon" "$data/icons/hicolor/128x128/apps/$id.png"
  fi
  mkdir -p "$data/applications"
  # StartupWMClass is the GUI binary's name (tauri.linux.conf.json's
  # mainBinaryName), which is what the window reports — so the dock groups it.
  cat > "$data/applications/$id.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$name
Comment=$name desktop app
Exec="$app"
Icon=$id
Terminal=false
Categories=Development;
StartupWMClass=$gui
EOF
  echo "desktop entry: $data/applications/$id.desktop"
  # The app as it was named before Riverpup, when this installer put it there:
  # its entry runs exactly that AppImage. Left beside Riverpup it would be a
  # second launcher for an older build.
  if [ "$name" = Riverpup ]; then
    local old="${appdir:?}/worktrees.AppImage" entry="${data:?}/applications/worktrees.desktop"
    if [ -f "$entry" ] && grep -qxF "Exec=\"$old\"" "$entry"; then
      rm -f -- "$old" "$entry" "${data:?}/icons/hicolor/128x128/apps/worktrees.png"
      echo "removed: $old and its desktop entry (Riverpup replaces it)"
    fi
  fi
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data/applications" >/dev/null 2>&1 || true
  fi
  # -x on the process NAME: the GUI is riverpup-app (worktrees-app before) in
  # an AppImage and a .deb alike, and the CLI it carries is not.
  if pgrep -x riverpup-app >/dev/null 2>&1 || pgrep -x worktrees-app >/dev/null 2>&1; then
    echo "NOTE: the desktop app is currently running — quit + reopen to pick up the new version."
  fi
}

install_app_macos() {  # $1 version  $2 release download url  $3 tmp dir
  local version="$1" dl="$2" tmp="$3"
  local triple; triple="$(detect_triple)"
  fetch_app_asset "$version" "$dl" "$tmp" "$triple" app.tar.gz || return 0
  local asset="$APP_ASSET"
  # Riverpup.app, or worktrees.app from a release before Riverpup's.
  local name=Riverpup
  case "$asset" in worktrees-app-*) name=worktrees ;; esac
  local appdir="/Applications"
  [ -w "$appdir" ] || appdir="$HOME/Applications"
  mkdir -p "$appdir"
  tar -xzf "$tmp/$asset" -C "$tmp"
  [ -d "$tmp/$name.app" ] || { echo "ERROR: $asset holds no $name.app" >&2; exit 1; }
  # Downloaded bundles carry the quarantine attr and the app is unsigned, so
  # Gatekeeper would refuse it. The user explicitly opted into installing our
  # unsigned build; integrity was just checksum-verified — strip the attr.
  xattr -cr "$tmp/$name.app" 2>/dev/null || true
  rm -rf -- "${appdir:?}/${name:?}.app"
  ditto "$tmp/$name.app" "$appdir/$name.app"
  echo "installed: $appdir/$name.app  (open -a $name)"
  # The app as it was named before Riverpup, when it is ours (either
  # identifier: an in-app update keeps the folder's name). Left beside
  # Riverpup.app it would be a second launcher for an older build.
  local oldid=""
  if [ "$name" = Riverpup ] && [ -d "${appdir:?}/worktrees.app" ]; then
    oldid="$(plutil -extract CFBundleIdentifier raw "$appdir/worktrees.app/Contents/Info.plist" 2>/dev/null || true)"
    case "$oldid" in
      net.casadelvalle.worktrees|net.casadelvalle.riverpup)
        rm -rf -- "${appdir:?}/worktrees.app"
        echo "removed: $appdir/worktrees.app (Riverpup.app replaces it)" ;;
    esac
  fi
  # The GUI binary by name: the bundle also carries the CLI beside it
  # (Contents/MacOS/worktrees), and a running `worktrees serve` from there is
  # not the app.
  if pgrep -f "worktrees.app/Contents/MacOS/app" >/dev/null 2>&1 \
     || pgrep -f "$name.app/Contents/MacOS/app" >/dev/null 2>&1; then
    echo "NOTE: the desktop app is currently running — quit + reopen $name.app to pick up the new version."
  fi
}

# One of our own links between the CLI's two names: `worktrees -> riverpup`,
# or `riverpup -> worktrees` after a release before Riverpup's was installed.
# Any other link is a clone's `make install`.
is_name_link() {  # $1 path
  [ -L "$1" ] || return 1
  case "$(readlink "$1")" in "$BIN_NAME"|"$LEGACY_BIN_NAME") return 0 ;; esac
  return 1
}

main() {
  local dir="${RIVERPUP_INSTALL_DIR:-${WORKTREES_INSTALL_DIR:-$HOME/.local/bin}}"
  local target="$dir/$BIN_NAME" legacy="$dir/$LEGACY_BIN_NAME"
  local force="${RIVERPUP_INSTALL_FORCE:-${WORKTREES_INSTALL_FORCE:-}}"

  # "" = ask when a terminal is attached · 1 = install · 0 = never
  local with_app="${RIVERPUP_INSTALL_APP:-${WORKTREES_INSTALL_APP:-}}"
  if [ "${1:-}" = "--with-app" ]; then with_app=1; fi

  if [ "${1:-}" = "--uninstall" ]; then
    local any="" f
    for f in "$target" "$legacy"; do
      if [ -e "$f" ] || [ -L "$f" ]; then
        rm -f -- "$f"; echo "removed $f"; any=1
      fi
    done
    if [ -n "$any" ]; then
      echo "(the .worktrees data in your repos is untouched)"
    else
      echo "nothing installed at $target or $legacy"
    fi
    local n id d
    for n in Riverpup worktrees; do
      id="$(printf '%s' "$n" | tr '[:upper:]' '[:lower:]')"
      for d in /Applications "$HOME/Applications"; do
        if [ -d "$d/$n.app" ]; then
          echo "desktop app left in place — remove with: rm -rf \"$d/$n.app\""
        fi
      done
      if [ -f "$(linux_app_dir)/$n.AppImage" ]; then
        echo "desktop app left in place — remove with: rm -f $(linux_app_dir)/$n.AppImage" \
          "${XDG_DATA_HOME:-$HOME/.local/share}/applications/$id.desktop"
      fi
    done
    return 0
  fi

  # ── preflight ──────────────────────────────────────────────────────────────
  command -v curl >/dev/null 2>&1 || { echo "ERROR: curl is required" >&2; exit 1; }
  if [ "$(uname -s)" = Darwin ] && ! xcode-select -p >/dev/null 2>&1; then
    echo "ERROR: Xcode Command Line Tools missing (git lives there). Run: xcode-select --install" >&2; exit 1
  fi
  command -v git >/dev/null 2>&1 || { echo "ERROR: git is required (>= 2.23). macOS: xcode-select --install · debian: apt install git" >&2; exit 1; }
  git_ver="$(git --version | sed 's/[^0-9.]*\([0-9][0-9.]*\).*/\1/')"
  git_major="${git_ver%%.*}"; rest="${git_ver#*.}"; git_minor="${rest%%.*}"
  if [ "$git_major" -lt 2 ] || { [ "$git_major" -eq 2 ] && [ "$git_minor" -lt 23 ]; }; then
    echo "ERROR: git >= 2.23 required (found $git_ver — 'git switch' is missing)" >&2; exit 1
  fi
  if command -v tmux >/dev/null 2>&1; then
    tmux_ver="$(tmux -V 2>/dev/null | sed 's/[^0-9.]*\([0-9][0-9.]*\).*/\1/')"
    case "$tmux_ver" in
      0.*|1.[0-8]|1.[0-8].*) echo "WARNING: tmux $tmux_ver is older than 1.9 — sessions may fail; upgrade tmux" >&2 ;;
    esac
  else
    require_tmux
  fi

  # Existing clone-managed symlink? Don't fight `make install`. Our own link
  # between the two names is not one.
  local f
  for f in "$target" "$legacy"; do
    if [ -L "$f" ] && ! is_name_link "$f" && [ "$force" != "1" ]; then
      echo "ERROR: $f is a symlink (managed by a git clone — upgrade with 'git pull' + 'make install' there)." >&2
      echo "       Set RIVERPUP_INSTALL_FORCE=1 to overwrite with a copy." >&2
      exit 1
    fi
  done

  # ── resolve version ────────────────────────────────────────────────────────
  # RIVERPUP_INSTALL_VERSION, else this script's own release, else latest.
  local version="${RIVERPUP_INSTALL_VERSION:-${WORKTREES_INSTALL_VERSION:-}}"
  if [ -z "$version" ] \
     && curl -fsSLI -o /dev/null "https://github.com/$REPO/releases/tag/$SCRIPT_VERSION" 2>/dev/null; then
    version="$SCRIPT_VERSION"
  fi
  if [ -z "$version" ]; then
    # releases/latest redirects to .../tag/vX.Y.Z — no API, no rate limit, no jq.
    version="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" | sed 's|.*/tag/||')"
    case "$version" in
      v[0-9]*) : ;;
      *) echo "ERROR: could not resolve latest release (got '$version'). Is the repo public with a release?" >&2; exit 1 ;;
    esac
  fi

  # TMP_DIR is a global on purpose: the EXIT trap fires after main() returns,
  # when a `local` would already be out of scope (set -u would abort cleanup).
  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "${TMP_DIR:-}"' EXIT
  local tmp="$TMP_DIR"
  local old=""
  if [ -x "$target" ]; then old="$("$target" --version 2>/dev/null || true)"
  elif [ -x "$legacy" ]; then old="$("$legacy" --version 2>/dev/null || true)"; fi
  mkdir -p "$dir"

  local triple; triple="$(detect_triple)"
  local dl="https://github.com/$REPO/releases/download/$version"
  local installed_via=""
  # The name the installed binary takes: riverpup, or worktrees for a release
  # before Riverpup's (its asset, or its source tree, says which).
  local name="$BIN_NAME" asset=""

  # ── prefer a prebuilt binary; fall back to building from source ─────────────
  if [ "${RIVERPUP_INSTALL_FROM_SOURCE:-${WORKTREES_INSTALL_FROM_SOURCE:-}}" != "1" ] && [ -n "$triple" ]; then
    for asset in "$BIN_NAME-$triple" "$LEGACY_BIN_NAME-$triple"; do
      if curl -fsSL -o "$tmp/$asset" "$dl/$asset" 2>/dev/null; then break; fi
      asset=""
    done
  fi
  if [ -n "$asset" ]; then
    case "$asset" in "$LEGACY_BIN_NAME"-*) name="$LEGACY_BIN_NAME" ;; esac
    if curl -fsSL -o "$tmp/checksums.txt" "$dl/checksums.txt" 2>/dev/null; then
      ( cd "$tmp" && grep "  $asset\$" checksums.txt | sha256_check ) \
        || { echo "ERROR: checksum verification FAILED" >&2; exit 1; }
      echo "checksum ok (integrity only — not authorship; see header note)"
    else
      echo "WARNING: no checksums.txt on release $version — skipping verification" >&2
    fi
    chmod +x "$tmp/$asset"
    mv -f "$tmp/$asset" "$dir/$name"
    installed_via="prebuilt $triple"
  else
    # from source
    command -v cargo >/dev/null 2>&1 || {
      echo "ERROR: no prebuilt binary for $(uname -s)/$(uname -m) at $version, and cargo not found to build from source." >&2
      echo "       Install Rust (https://rustup.rs) and re-run, or: git clone https://github.com/$REPO && cd worktrees && make install" >&2
      exit 1
    }
    echo "building $version from source with cargo ..."
    git clone --depth 1 --branch "$version" "https://github.com/$REPO" "$tmp/src" >/dev/null 2>&1 \
      || { echo "ERROR: git clone of $version failed" >&2; exit 1; }
    ( cd "$tmp/src" && cargo build --release -p worktrees-cli ) \
      || { echo "ERROR: cargo build failed" >&2; exit 1; }
    [ -f "$tmp/src/target/release/$BIN_NAME" ] || name="$LEGACY_BIN_NAME"
    chmod +x "$tmp/src/target/release/$name"
    mv -f "$tmp/src/target/release/$name" "$dir/$name"
    installed_via="source build"
  fi

  # The other name, linked to the binary: `worktrees` beside riverpup, and
  # after a release before Riverpup's, a `riverpup` that was already here, so
  # whatever names it (an MCP registration, a hook) runs the one installed.
  if [ "$name" = "$BIN_NAME" ]; then
    ln -sfn "$BIN_NAME" "$legacy"
  elif [ -e "$target" ] || [ -L "$target" ]; then
    ln -sfn "$LEGACY_BIN_NAME" "$target"
  fi
  target="$dir/$name"

  echo "installed: $target ($("$target" --version)) [$installed_via]"
  [ "$name" = "$BIN_NAME" ] && echo "linked:    $legacy -> $BIN_NAME (the CLI's name before Riverpup)"
  [ -n "$old" ] && echo "upgraded from: $old"

  # ── PATH + shadowing checks ────────────────────────────────────────────────
  case ":$PATH:" in
    *:"$dir":*) : ;;
    *)
      rc=".bashrc"; case "${SHELL:-}" in */zsh) rc=".zshrc" ;; esac
      echo ""
      echo "NOTE: $dir is not on your PATH. Add it (then restart your shell):"
      echo "  echo 'export PATH=\"$dir:\$PATH\"' >> ~/$rc"
      ;;
  esac
  # An earlier PATH hit (e.g. an old ~/bin/worktrees symlink to a repo script) silently wins.
  local first n
  for n in "$BIN_NAME" "$LEGACY_BIN_NAME"; do
    [ -e "$dir/$n" ] || continue
    first="$(command -v "$n" 2>/dev/null || true)"
    if [ -n "$first" ] && [ "$first" != "$dir/$n" ]; then
      echo "WARNING: '$n' currently resolves to $first (earlier on PATH than $dir/$n)." >&2
      echo "         Remove/rename it or reorder PATH, or you'll keep running the old one." >&2
    fi
  done

  # ── desktop app (macOS, Linux) ─────────────────────────────────────────────
  local os; os="$(uname -s)"
  if [ "$os" = Darwin ] || [ "$os" = Linux ]; then
    local what="Riverpup.app -> /Applications"
    [ "$os" = Linux ] && what="Riverpup.AppImage -> $(linux_app_dir)"
    if [ -z "$with_app" ]; then
      # curl|bash: stdin is the script itself — ask on the controlling terminal.
      # ([ -r /dev/tty ] passes even with NO controlling tty; actually open it.)
      if { : < /dev/tty && : > /dev/tty; } 2>/dev/null; then
        printf '\nAlso install the desktop app (%s)? [y/N] ' "$what" > /dev/tty
        ans=""; IFS= read -r ans < /dev/tty || ans=""
        case "$ans" in y|Y|yes|YES) with_app=1 ;; *) with_app=0 ;; esac
      else
        echo ""
        echo "NOTE: desktop app not installed — rerun with RIVERPUP_INSTALL_APP=1 (or --with-app) to add it ($what)."
      fi
    fi
    if [ "$with_app" = 1 ]; then
      install_app "$version" "$dl" "$tmp"
    fi
  fi
}

main "$@"
