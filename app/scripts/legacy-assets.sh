#!/usr/bin/env bash
# The assets a Riverpup release ALSO carries under Worktrees' names, made from
# Riverpup's own. An install.sh from before 1.0 (saved in a repo, or pinned with
# WORKTREES_INSTALL_VERSION) asks a release for worktrees-<triple> and
# worktrees-app-<triple>.{app.tar.gz,AppImage}, and for their lines in
# checksums.txt. release.yml runs this in the jobs that build the originals.
#
#   app/scripts/legacy-assets.sh <dir>
#       For each riverpup-<triple> and riverpup-app-<triple>.{app.tar.gz,AppImage}
#       in <dir>, write the old name and its .sha256 beside it.
#
# The CLI and the AppImage are the same bytes. The Mac tarball is NOT: an old
# install.sh removes the installed worktrees.app and then copies `worktrees.app`
# out of the archive, so an archive holding Riverpup.app would leave its user
# with no app at all. The bundle is the same; only its folder's name changes,
# which its signature does not cover.
#
# The .deb has no old name: no install.sh ever fetched one, and the updater goes
# by the manifest's URLs. Nor do the .sigs, for the same reason.
set -euo pipefail

die() { echo "legacy-assets: $*" >&2; exit 1; }
[ $# -eq 1 ] && [ -d "$1" ] || die "usage: legacy-assets.sh <dir>"
cd "$1"

sha() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi; }

made=0
for src in riverpup-*; do
  case "$src" in
    *.sha256|*.sig|*.deb|*.json) continue ;;
    riverpup-app-*.app.tar.gz|riverpup-app-*.AppImage|riverpup-*-apple-darwin|riverpup-*-linux-gnu) ;;
    *) die "do not know what $src is" ;;
  esac
  old="worktrees-${src#riverpup-}"
  case "$src" in
    *.app.tar.gz)
      work="$(mktemp -d "${TMPDIR:-/tmp}/legacy-assets.XXXXXX")"
      tar -xzf "$src" -C "$work"
      [ -d "$work/Riverpup.app" ] || die "$src holds no Riverpup.app"
      mv "$work/Riverpup.app" "$work/worktrees.app"
      # COPYFILE_DISABLE: a Mac's tar would add ._ files, which break the seal.
      COPYFILE_DISABLE=1 tar -czf "$old" -C "$work" worktrees.app
      rm -rf -- "${work:?}"
      ;;
    *) cp "$src" "$old" ;;
  esac
  sha "$old" > "$old.sha256"
  echo "$old (from $src)"
  made=$((made + 1))
done
[ "$made" -gt 0 ] || die "no riverpup-* asset in $1"
