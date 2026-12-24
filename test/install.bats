#!/usr/bin/env bats
# install.sh over what a machine already has: a Worktrees CLI, the Worktrees
# app's own update, a `worktrees` that is not ours. The release is a folder
# served by a fake curl, and `uname` says Linux, so --with-app installs into
# this test's HOME and never into /Applications.

load 'helpers/common'

setup() {
  common_setup
  unset XDG_DATA_HOME XDG_CONFIG_HOME
  DIR="$HOME/.local/bin"; mkdir -p "$DIR"
  export PATH="$SHIMS:$DIR:$PATH"
  export REL="$BATS_TEST_TMPDIR/release"; mkdir -p "$REL"
  T=aarch64-unknown-linux-gnu
  cli riverpup 1.0.0 > "$REL/riverpup-$T"
  # An AppImage that unpacks one icon, as install.sh asks it to.
  cat > "$REL/riverpup-app-$T.AppImage" <<'SH'
#!/bin/sh
d="squashfs-root/$(dirname "$2")"; mkdir -p "$d" && echo new-icon > "$d/riverpup-app.png"
SH
  "$BATS_TEST_DIRNAME/../app/scripts/legacy-assets.sh" "$REL" >/dev/null
  cat "$REL"/*.sha256 > "$REL/checksums.txt"
  ( cd "$REL" && for f in riverpup-*; do shasum -a 256 "$f"; done ) >> "$REL/checksums.txt"
  shim uname 'case "$1" in -s) echo Linux ;; -m) echo aarch64 ;; esac'
  shim pgrep 'exit 1'
  shim curl '
out="" url=""
while [ $# -gt 0 ]; do
  case "$1" in -o) out="$2"; shift ;; -w) shift ;; -*) ;; *) url="$1" ;; esac
  shift
done
case "$url" in
  */releases/tag/*) exit 0 ;;
  */releases/download/v1.0.0/*) [ -f "$REL/${url##*/}" ] && cp "$REL/${url##*/}" "$out" ;;
  *) exit 22 ;;
esac'
}

cli() { printf '#!/bin/sh\necho "%s %s"\n' "$1" "$2"; }            # cli <name> <version>
shim() { printf '#!/bin/sh\n%s\n' "$2" > "$SHIMS/$1"; chmod +x "$SHIMS/$1"; }
put() { cli "$2" "$3" > "$DIR/$1"; chmod +x "$DIR/$1"; }           # put <file> <name> <version>
install_sh() { run env "$@" bash "$BATS_TEST_DIRNAME/../install.sh"; }
rerun() { install_sh RIVERPUP_INSTALL_VERSION=v1.0.0 RIVERPUP_INSTALL_APP=0; }
# What 0.62.0's update_cli sets, and nothing else.
app_update() { install_sh WORKTREES_INSTALL_VERSION=v1.0.0 WORKTREES_INSTALL_APP=0 WORKTREES_INSTALL_DIR="$DIR"; }
linked() { [ ! -L "$DIR/worktrees" ] && [ "$DIR/worktrees" -ef "$DIR/riverpup" ] && [ "$("$DIR/worktrees" --version)" = "riverpup 1.0.0" ]; }
old_appimage() {
  mkdir -p "$HOME/Applications" "$HOME/.local/share/applications"
  echo old > "$HOME/Applications/worktrees.AppImage"
  ENTRY="$HOME/.local/share/applications/worktrees.desktop"
  # 0.62.0's own entry, line for line.
  cat > "$ENTRY" <<EOF2
[Desktop Entry]
Type=Application
Name=worktrees
Comment=A durable place for every work stream (desktop app)
Exec="$HOME/Applications/worktrees.AppImage"
Icon=worktrees
Terminal=false
Categories=Development;
StartupWMClass=worktrees-app
EOF2
}

@test "install.sh as the Worktrees app's update: worktrees answers with the new version" {
  put worktrees worktrees 0.62.0
  app_update
  [ "$status" -eq 0 ]
  [ -f "$DIR/riverpup" ]; [ ! -L "$DIR/riverpup" ]
  linked
  grep -qF "upgraded from: worktrees 0.62.0" <<<"$output"
}

@test "install.sh again over a Worktrees install, twice" {
  put worktrees worktrees 0.62.0
  rerun; [ "$status" -eq 0 ]; linked
  rerun; [ "$status" -eq 0 ]; linked
}

@test "install.sh on a machine with neither installs riverpup and the old name" {
  rerun
  [ "$status" -eq 0 ]
  linked
}

@test "install.sh leaves a worktrees that is not ours, and says so" {
  printf '#!/bin/sh\necho something else\n' > "$DIR/worktrees"; chmod +x "$DIR/worktrees"
  rerun
  [ "$status" -eq 0 ]
  [ -x "$DIR/riverpup" ]
  grep -qF "something else" "$DIR/worktrees"
  grep -qF "is not a CLI this installer put there" <<<"$output"
}

@test "install.sh leaves a clone's make install link, unless forced" {
  put clone worktrees 0.62.0
  ln -s "$DIR/clone" "$DIR/worktrees"
  rerun
  [ "$status" -eq 0 ]
  [ "$(readlink "$DIR/worktrees")" = "$DIR/clone" ]
  install_sh RIVERPUP_INSTALL_VERSION=v1.0.0 RIVERPUP_INSTALL_APP=0 RIVERPUP_INSTALL_FORCE=1
  [ "$status" -eq 0 ]
  linked
  [ "$("$DIR/clone" --version)" = "worktrees 0.62.0" ]
}

@test "install.sh as the app's update changes nothing when worktrees is not ours" {
  printf '#!/bin/sh\necho something else\n' > "$DIR/worktrees"; chmod +x "$DIR/worktrees"
  app_update
  [ "$status" -eq 1 ]
  [ ! -e "$DIR/riverpup" ]
  grep -qF "nothing was installed" <<<"$output"
}

@test "install.sh with a bad checksum leaves the old CLI" {
  put worktrees worktrees 0.62.0
  sed 's/^......../00000000/' "$REL/checksums.txt" > "$REL/x" && mv "$REL/x" "$REL/checksums.txt"
  app_update
  [ "$status" -eq 1 ]
  [ ! -e "$DIR/riverpup" ]
  [ "$("$DIR/worktrees" --version)" = "worktrees 0.62.0" ]
}

@test "install.sh --uninstall removes our link with riverpup" {
  rerun
  run bash "$BATS_TEST_DIRNAME/../install.sh" --uninstall
  [ "$status" -eq 0 ]
  [ ! -e "$DIR/riverpup" ]
  [ ! -e "$DIR/worktrees" ]
}

@test "after an update, 0.62.0's own install.sh can put 0.62.0 back" {
  put worktrees worktrees 0.62.0
  app_update; linked
  # The release it asks for, with a CLI that is not Riverpup's.
  cli worktrees 0.62.0 > "$REL/worktrees-$T"
  ( cd "$REL" && shasum -a 256 "worktrees-$T" > checksums.txt )
  run env WORKTREES_INSTALL_VERSION=v1.0.0 WORKTREES_INSTALL_APP=0 bash "$BATS_TEST_DIRNAME/fixtures/install-0.62.0.sh"
  [ "$status" -eq 0 ]
  [ "$("$DIR/worktrees" --version)" = "worktrees 0.62.0" ]
  [ "$("$DIR/riverpup" --version)" = "riverpup 1.0.0" ]
}

@test "install.sh as the app's update makes the AppImage's entry match the new window" {
  put worktrees worktrees 0.62.0
  old_appimage
  app_update
  [ "$status" -eq 0 ]
  grep -qxF "Name=Riverpup" "$ENTRY"
  grep -qxF "StartupWMClass=riverpup-app" "$ENTRY"
  grep -qxF "Exec=\"$HOME/Applications/worktrees.AppImage\"" "$ENTRY"
  [ "$(cat "$HOME/Applications/worktrees.AppImage")" = old ]
  # Not an entry of ours, and not a plain re-run, which updates no app.
  old_appimage
  sed 's|^Exec=.*|Exec=/opt/other|' "$ENTRY" > "$ENTRY.x" && mv "$ENTRY.x" "$ENTRY"
  app_update
  grep -qxF "StartupWMClass=worktrees-app" "$ENTRY"
  old_appimage
  rerun
  grep -qxF "StartupWMClass=worktrees-app" "$ENTRY"
}

@test "install.sh --with-app leaves one AppImage and one desktop entry" {
  put worktrees worktrees 0.62.0
  old_appimage
  install_sh RIVERPUP_INSTALL_VERSION=v1.0.0 RIVERPUP_INSTALL_APP=1
  [ "$status" -eq 0 ]
  [ "$(ls "$HOME/Applications")" = Riverpup.AppImage ]
  [ "$(ls "$HOME/.local/share/applications")" = riverpup.desktop ]
  grep -qxF "StartupWMClass=riverpup-app" "$HOME/.local/share/applications/riverpup.desktop"
}

@test "install.sh --with-app leaves a worktrees.AppImage its entry does not name" {
  old_appimage
  sed 's|^Exec=.*|Exec=/opt/other|' "$ENTRY" > "$ENTRY.x" && mv "$ENTRY.x" "$ENTRY"
  install_sh RIVERPUP_INSTALL_VERSION=v1.0.0 RIVERPUP_INSTALL_APP=1
  [ "$status" -eq 0 ]
  [ -f "$HOME/Applications/worktrees.AppImage" ]
  [ -f "$ENTRY" ]
}

@test "0.62.0's own install.sh still installs a Riverpup release" {
  local sh="$BATS_TEST_DIRNAME/fixtures/install-0.62.0.sh"
  run env WORKTREES_INSTALL_VERSION=v1.0.0 WORKTREES_INSTALL_APP=1 bash "$sh"
  [ "$status" -eq 0 ]
  [ "$("$DIR/worktrees" --version)" = "riverpup 1.0.0" ]
  cmp "$HOME/Applications/worktrees.AppImage" "$REL/riverpup-app-$T.AppImage"
}

# The function alone: the macOS branch writes to /Applications.
mac_name() { eval "$(sed -n '/^mac_app_name()/,/^}/p' "$BATS_TEST_DIRNAME/../install.sh")"; mac_app_name "$A"; }
bundle() { mkdir -p "$A/$1.app/Contents"; echo "$2" > "$A/$1.app/Contents/Info.plist"; }

@test "install.sh --with-app on macOS updates our worktrees.app under its own name" {
  A="$BATS_TEST_TMPDIR/apps"; mkdir -p "$A"
  shim plutil 'cat "$4"'
  [ "$(mac_name)" = Riverpup ]
  bundle worktrees net.casadelvalle.worktrees
  [ "$(mac_name)" = worktrees ]
  bundle worktrees com.riverpup.desktop
  [ "$(mac_name)" = worktrees ]
  bundle worktrees org.example.other
  [ "$(mac_name)" = Riverpup ]
}

@test "install.sh --with-app on macOS keeps Riverpup.app when both names are there" {
  A="$BATS_TEST_TMPDIR/apps"; shim plutil 'cat "$4"'
  bundle worktrees net.casadelvalle.worktrees; bundle Riverpup com.riverpup.desktop
  [ "$(mac_name)" = Riverpup ]
}

@test "install.sh --with-app on macOS does not write through a linked worktrees.app" {
  A="$BATS_TEST_TMPDIR/apps"; shim plutil 'cat "$4"'
  bundle other net.casadelvalle.worktrees; ln -s other.app "$A/worktrees.app"
  [ "$(mac_name)" = Riverpup ]
}

# ── a release from before 1.0 ────────────────────────────────────────────────
# GitHub between the merge and the v1.0.0 tag: the latest release is 0.63.1,
# and every tag serves its own install.sh.
before_1_0() {
  shim curl '
out="" url="" fmt=""
while [ $# -gt 0 ]; do
  case "$1" in -o) out="$2"; shift ;; -w) fmt="$2"; shift ;; -*) ;; *) url="$1" ;; esac
  shift
done
case "$url" in
  */releases/latest) printf "%s" "https://github.com/x/releases/tag/v0.63.1" ;;
  */releases/tag/v1.0.0) exit 22 ;;
  */releases/tag/*) exit 0 ;;
  */v0.63.1/install.sh|*/v0.62.0/install.sh) [ -f "$REL/old-install.sh" ] && cp "$REL/old-install.sh" "$out" ;;
  *) exit 22 ;;
esac'
  cat > "$REL/old-install.sh" <<'SH'
echo "old installer: $WORKTREES_INSTALL_VERSION app=$WORKTREES_INSTALL_APP dir=$WORKTREES_INSTALL_DIR"
printf '#!/bin/sh\necho "worktrees %s"\n' "${WORKTREES_INSTALL_VERSION#v}" > "$WORKTREES_INSTALL_DIR/worktrees"
chmod +x "$WORKTREES_INSTALL_DIR/worktrees"
SH
}

@test "while the latest release is still a Worktrees one, the README's line installs that" {
  before_1_0
  run env RIVERPUP_INSTALL_APP=0 bash "$BATS_TEST_DIRNAME/../install.sh"
  [ "$status" -eq 0 ]
  grep -qF "old installer: v0.63.1 app=0 dir=$DIR" <<<"$output"
  [ "$("$DIR/worktrees" --version)" = "worktrees 0.63.1" ]
  [ ! -e "$DIR/riverpup" ]
}

@test "a pinned Worktrees release is installed by its own installer" {
  before_1_0
  install_sh RIVERPUP_INSTALL_VERSION=v0.62.0 RIVERPUP_INSTALL_APP=0
  [ "$status" -eq 0 ]
  [ "$("$DIR/worktrees" --version)" = "worktrees 0.62.0" ]
}

@test "with that installer out of reach, or one that hands back, nothing is installed" {
  before_1_0
  rm "$REL/old-install.sh"
  install_sh RIVERPUP_INSTALL_VERSION=v0.62.0 RIVERPUP_INSTALL_APP=0
  [ "$status" -eq 1 ]
  grep -qF 'could not be fetched. Nothing was installed' <<<"$output"
  cp "$BATS_TEST_DIRNAME/../install.sh" "$REL/old-install.sh"
  install_sh RIVERPUP_INSTALL_VERSION=v0.62.0 RIVERPUP_INSTALL_APP=0
  [ "$status" -eq 1 ]
  grep -qF 'handed it back' <<<"$output"
  [ ! -e "$DIR/worktrees" ]
}
