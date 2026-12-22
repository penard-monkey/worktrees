#!/usr/bin/env bats
# Plumbing: version/help/dispatch, git guards, ensure_excluded, default_base,
# prefix resolution + sanitization, AI command precedence chain, quote-safety.

load 'helpers/common'

setup() { common_setup; }

# key = value lines into the XDG user config the CLI reads.
write_config() {
  export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
  mkdir -p "$XDG_CONFIG_HOME/riverpup"
  printf '%s\n' "$@" > "$XDG_CONFIG_HOME/riverpup/config"
}

# ── version / help / dispatch ────────────────────────────────────────────────

@test "--version prints the workspace version and exits 0 outside any git repo" {
  # read the expected version from Cargo.toml so releases don't break this test —
  # the binary-matches-manifest property is exactly what release.yml gates on
  ver="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$BATS_TEST_DIRNAME/../Cargo.toml" | head -n1)"
  [ -n "$ver" ]
  run_wt -C "$BATS_TEST_TMPDIR" --version
  [ "$status" -eq 0 ]
  [ "$output" = "riverpup $ver" ]
}

@test "install.sh's SCRIPT_VERSION is the workspace version" {
  # A tagged install.sh installs its own release only by carrying the tag — a
  # piped script cannot see its URL. Bumping Cargo.toml without this line would
  # ship a tag whose "pinned" installer installs the release before it.
  ver="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$BATS_TEST_DIRNAME/../Cargo.toml" | head -n1)"
  pinned="$(sed -n 's/^SCRIPT_VERSION="\(.*\)"$/\1/p' "$BATS_TEST_DIRNAME/../install.sh")"
  [ -n "$ver" ]
  [ "$pinned" = "v$ver" ]
}

@test "help / -h / --help print usage (contains 'riverpup new') and exit 0 outside any git repo" {
  local v
  for v in help -h --help; do
    run_wt -C "$BATS_TEST_TMPDIR" "$v"
    [ "$status" -eq 0 ]
    grep -qF "riverpup new" <<<"$output"
    ! grep -qF '`worktrees`' <<<"$output" || false
  done
}

# install.sh's refusals run before it touches the network or the install dir.
@test "install.sh refuses to be the Worktrees app's update, and changes nothing" {
  local dir="$BATS_TEST_TMPDIR/bin"
  run env WORKTREES_INSTALL_VERSION=v1.0.0 WORKTREES_INSTALL_APP=0 WORKTREES_INSTALL_DIR="$dir" \
    bash "$BATS_TEST_DIRNAME/../install.sh"
  [ "$status" -eq 1 ]
  grep -qF 'Riverpup is a new app, not an update to Worktrees' <<<"$output"
  grep -qF 'riverpup migrate' <<<"$output"
  [ ! -e "$dir" ]
}

@test "install.sh installs no Worktrees release" {
  local dir="$BATS_TEST_TMPDIR/bin"
  run env RIVERPUP_INSTALL_VERSION=v0.62.0 RIVERPUP_INSTALL_APP=0 RIVERPUP_INSTALL_DIR="$dir" \
    bash "$BATS_TEST_DIRNAME/../install.sh"
  [ "$status" -eq 1 ]
  grep -qF 'v0.62.0 is a Worktrees release' <<<"$output"
  [ ! -e "$dir/riverpup" ]
}

@test "install.sh --uninstall removes riverpup and leaves Worktrees' worktrees" {
  local dir="$BATS_TEST_TMPDIR/bin"
  mkdir -p "$dir"
  printf '#!/bin/sh\n' > "$dir/riverpup"
  printf '#!/bin/sh\n' > "$dir/worktrees"
  run env RIVERPUP_INSTALL_DIR="$dir" bash "$BATS_TEST_DIRNAME/../install.sh" --uninstall
  [ "$status" -eq 0 ]
  [ ! -e "$dir/riverpup" ]
  [ -f "$dir/worktrees" ]
}

@test "unknown subcommand prints usage and exits 1" {
  run_wt bogus
  [ "$status" -eq 1 ]
  grep -qF "Unknown command: bogus" <<<"$output"
  grep -qF "riverpup new" <<<"$output"
}

@test "repo-requiring command outside a git repo fails with a clear error" {
  run_wt -C "$BATS_TEST_TMPDIR" ls
  [ "$status" -eq 1 ]
  [[ "$output" == *"Not inside a git repository"* ]]
}

# ── ensure_excluded ──────────────────────────────────────────────────────────

@test "new adds .worktrees/ to .git/info/exclude exactly once" {
  run_wt new feat-a --no-tmux
  [ "$status" -eq 0 ]
  grep -qFx '.worktrees/' "$REPO/.git/info/exclude"
  run_wt new feat-b --no-tmux
  [ "$status" -eq 0 ]
  [ "$(grep -cFx '.worktrees/' "$REPO/.git/info/exclude")" -eq 1 ]
}

@test "new also excludes the per-worktree port file, exactly once" {
  # Not polish: .worktree.env is untracked, so without this wt_dirty is true
  # forever and switch/rm refuse without --force (proposal §8).
  run_wt new feat-a --no-tmux
  [ "$status" -eq 0 ]
  grep -qFx '.worktree.env' "$REPO/.git/info/exclude"
  run_wt new feat-b --no-tmux
  [ "$status" -eq 0 ]
  [ "$(grep -cFx '.worktree.env' "$REPO/.git/info/exclude")" -eq 1 ]
}

@test "new also excludes the UI declared-state sidecar, exactly once" {
  run_wt new feat-a --no-tmux
  [ "$status" -eq 0 ]
  grep -qFx '.worktrees.places.json' "$REPO/.git/info/exclude"
  run_wt new feat-b --no-tmux
  [ "$status" -eq 0 ]
  [ "$(grep -cFx '.worktrees.places.json' "$REPO/.git/info/exclude")" -eq 1 ]
}

# ── default_base ─────────────────────────────────────────────────────────────

@test "default base falls back to master when main does not exist" {
  local r="$BATS_TEST_TMPDIR/mrepo"
  git init -q -b master "$r"
  ( cd "$r" && echo x > f.txt && git add -A && git commit -qm init )
  run_wt -C "$r" new feat-m --no-tmux --no-fetch
  [ "$status" -eq 0 ]
  [[ "$output" == *"off 'master'"* ]]
  [ "$(git -C "$r/.worktrees/feat-m" rev-parse --abbrev-ref HEAD)" = "feat-m" ]
}

# ── prefix resolution ────────────────────────────────────────────────────────

@test ".worktree-prefix file names the tmux session" {
  echo "myproj" > "$REPO/.worktree-prefix"
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists myproj-feat-x
}

@test "WORKTREES_PREFIX env beats the .worktree-prefix file" {
  echo "myproj" > "$REPO/.worktree-prefix"
  export WORKTREES_PREFIX=zzz
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists zzz-feat-x
  [ ! -f "$TMUX_STATE/myproj-feat-x" ]
}

@test "prefix is sanitized: lowercased, '.' and '!' become '-'" {
  echo 'My.Repo!' > "$REPO/.worktree-prefix"
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists my-repo--feat-x
}

@test "user-config prefix is used when no env and no file" {
  write_config 'prefix = confpfx'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists confpfx-feat-x
}

# ── [project] prefix (proposal §5) ───────────────────────────────────────────
# Full order: $WORKTREES_PREFIX > .worktree-prefix > [project] prefix >
# user config > basename(main_root). The legacy file is ahead of the config key
# so that adding one to a repo that has the other renames nothing.

@test "[project] prefix names new tmux sessions" {
  write_project_config '[project]' 'prefix = "teamx"'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists teamx-feat-x
}

@test ".worktree-prefix still wins over [project] prefix" {
  echo "legacy" > "$REPO/.worktree-prefix"
  write_project_config '[project]' 'prefix = "teamx"'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists legacy-feat-x
  [ ! -f "$TMUX_STATE/teamx-feat-x" ]
}

@test "WORKTREES_PREFIX still wins over both project-scoped sources" {
  echo "legacy" > "$REPO/.worktree-prefix"
  write_project_config '[project]' 'prefix = "teamx"'
  export WORKTREES_PREFIX=zzz
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists zzz-feat-x
  [ ! -f "$TMUX_STATE/legacy-feat-x" ]
  [ ! -f "$TMUX_STATE/teamx-feat-x" ]
}

@test "[project] prefix beats the user config, and config.toml is read for it" {
  export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
  mkdir -p "$XDG_CONFIG_HOME/riverpup"
  printf 'prefix = "tomlpfx"\n' > "$XDG_CONFIG_HOME/riverpup/config.toml"
  # config.toml alone: it used to be read through the kv-only path, so `prefix`
  # there silently did nothing.
  run_wt new feat-a --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists tomlpfx-feat-a

  write_project_config '[project]' 'prefix = "teamx"'
  run_wt new feat-b --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists teamx-feat-b
}

@test "a whitespace-only prefix is ABSENT in every tier, not a prefix of dashes" {
  # `[project] prefix = "   "` used to win its rung and sanitize to `---`, so a
  # repo renamed every session to `----<slug>` with three invisible characters.
  # The legacy file tier always read it the other way; now they agree.
  write_project_config '[project]' 'prefix = "   "'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-x
  [ ! -f "$TMUX_STATE/----feat-x" ]

  printf '   \n' > "$REPO/.worktree-prefix"
  run_wt new feat-y --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-y
}

@test "WORKTREES_NO_PROJECT_CONFIG=1 turns off [project] prefix too (§5's audit switch)" {
  # The prefix is resolved on EVERY invocation, so this is the path where the
  # promised off-switch matters most: with it set, the cloned repo's config
  # cannot name a single tmux session.
  write_project_config '[project]' 'prefix = "teamx"'
  export WORKTREES_NO_PROJECT_CONFIG=1
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-x           # basename(main_root), as if the file were absent
  [ ! -f "$TMUX_STATE/teamx-feat-x" ]
}

@test "a hostile [project] prefix is sanitized before it names anything" {
  # The config arrives with a git clone (§4). sanitize_prefix is the whole
  # reason a project may set this key at all.
  write_project_config '[project]' 'prefix = "Ev;il $x/../rm -rf"'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  # Assert the PROPERTY, not a hand-computed name: nothing a cloned repo writes
  # can carry a shell metacharacter, a path separator or whitespace into the
  # session name (or, later, into `docker -p`).
  local sess; sess="$(ls -1 "$TMUX_STATE")"
  [[ "$sess" =~ ^[a-z0-9_-]+$ ]]
  [[ "$sess" == *"-feat-x" ]]
}

# ── a prefix change must not orphan live sessions (§5's ⚠) ───────────────────
# The hazard: merely ADDING a config with a prefix to a repo that has running
# sessions renames every one of them at once. The sessions are found by pane
# cwd, so close/rm/open/ls keep working on the old-named session; new sessions
# get the new name.

@test "prefix change: close still closes a session running under the OLD name" {
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-x

  write_project_config '[project]' 'prefix = "teamx"'

  # -y because the session no longer answers to the canonical name, so closing
  # it is an ADOPTED close and those confirm first (a stray pane is enough to
  # adopt someone's personal session). The point of this test is that the old
  # session is still FOUND, not that it dies unasked.
  run_wt close -y feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed adopted tmux repo-feat-x"* ]]
  [[ "$output" != *"nothing to close"* ]]
  ! tmux_session_exists repo-feat-x
  [ -d "$REPO/.worktrees/feat-x" ]
}

@test "prefix change: rm still kills a session running under the OLD name" {
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]

  write_project_config '[project]' 'prefix = "teamx"'

  run_wt rm -y feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"killed tmux repo-feat-x"* ]]
  grep -q "kill-session -t =repo-feat-x" "$TMUX_LOG"
  ! tmux_session_exists repo-feat-x
  [ ! -e "$REPO/.worktrees/feat-x" ]
}

@test "prefix change: ls still shows the old-named session as live" {
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]

  write_project_config '[project]' 'prefix = "teamx"'

  run_wt ls
  [ "$status" -eq 0 ]
  [[ "$output" == *"●"* ]]
  run_wt ls --json
  [ "$status" -eq 0 ]
  [[ "$output" == *'"name":"repo-feat-x","up":true'* ]]
}

@test "prefix change: open re-attaches the old session instead of starting a second one" {
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]

  write_project_config '[project]' 'prefix = "teamx"'

  run_wt open feat-x --no-attach
  [ "$status" -eq 0 ]
  [[ "$output" == *"tmux session 'repo-feat-x' already in this lane"* ]]
  [ ! -f "$TMUX_STATE/teamx-feat-x" ]
}

@test "prefix change: a NEW worktree gets the new name, and doctor reports the drift" {
  run_wt new feat-old --no-install --no-attach
  [ "$status" -eq 0 ]

  write_project_config '[project]' 'prefix = "teamx"'

  run_wt new feat-new --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists teamx-feat-new

  run_wt doctor
  # a Warn, so still exit 0 — nothing is broken, it is just not obvious
  [ "$status" -eq 0 ]
  [[ "$output" == *"repo-feat-old"* ]]
  [[ "$output" == *"teamx-feat-old"* ]]
  [[ "$output" != *"feat-new"* ]]
}

# ── gap 8: a prefix never starts with `-` ─────────────────────────────────────
# `-` is in sanitize_prefix's allow-list, so a cloned repo's `[project] prefix`
# (or a checkout in `.dotfiles`) could name every session `-<…>`, a flag to any
# tmux call that took the name as a positional. The first character maps to
# `_`, and sessions an older binary named the old way are renamed once.

@test "gap 8: a prefix that starts with - names sessions with _ instead" {
  write_project_config '[project]' 'prefix = "-x"'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  tmux_session_exists _x-feat-x
  [ ! -f "$TMUX_STATE/-x-feat-x" ]
}

@test "gap 8: sessions an older binary named with the leading - are renamed, once" {
  write_project_config '[project]' 'prefix = "-x"'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  # What an older binary left running: the place's session and a provider
  # sidecar under the `-`-led name, beside sessions that are not this repo's:
  # one under another prefix, and one that shares the `-x-` head but names no
  # place here.
  rm -f "$TMUX_STATE"/*
  local wt="$REPO/.worktrees/feat-x"
  "$SHIMS/tmux" new-session -d -s -x-feat-x -c "$wt" >/dev/null
  "$SHIMS/tmux" new-session -d -s '-x-feat-x~agent~codex' -c "$wt" >/dev/null
  "$SHIMS/tmux" new-session -d -s -xy-other -c "$REPO" >/dev/null
  "$SHIMS/tmux" new-session -d -s -x-unrelated -c "$BATS_TEST_TMPDIR" >/dev/null
  : > "$TMUX_LOG"

  run_wt ls --json
  [ "$status" -eq 0 ]
  tmux_session_exists _x-feat-x
  tmux_session_exists '_x-feat-x~agent~codex'
  [ ! -f "$TMUX_STATE/-x-feat-x" ]
  [ ! -f "$TMUX_STATE/-x-feat-x~agent~codex" ]
  tmux_session_exists -xy-other
  tmux_session_exists -x-unrelated
  [ ! -f "$TMUX_STATE/_x-unrelated" ]
  # exact-match targets, and the snapshot already reads the new name
  grep -qxF 'tmux rename-session -t =-x-feat-x _x-feat-x' "$TMUX_LOG"
  grep -qF '"name":"_x-feat-x","up":true' <<<"$output"

  # Nothing left to rename: a second run renames nothing.
  : > "$TMUX_LOG"
  run_wt ls --json
  [ "$status" -eq 0 ]
  ! grep -qF 'rename-session' "$TMUX_LOG"
}

@test "doctor: warns when .worktree-prefix and [project] prefix disagree, naming the winner" {
  echo "legacy" > "$REPO/.worktree-prefix"
  write_project_config '[project]' 'prefix = "teamx"'

  run_wt doctor
  [ "$status" -eq 0 ]
  [[ "$output" == *'says `legacy`'* ]]
  [[ "$output" == *'[project] prefix says `teamx`'* ]]
  [[ "$output" == *'legacy-<slug>'* ]]

  # sources that agree say nothing at all
  echo "teamx" > "$REPO/.worktree-prefix"
  run_wt doctor
  [ "$status" -eq 0 ]
  [[ "$output" != *"[project] prefix says"* ]]
}

@test "doctor: the prefix warning names the REAL winner when \$WORKTREES_PREFIX is set" {
  # The finding used to say "the file wins" without consulting the resolver, so
  # it named a prefix that no session was using — sending the reader after a bug
  # that is not there. $WORKTREES_PREFIX outranks both project sources (§5).
  echo "legacy" > "$REPO/.worktree-prefix"
  write_project_config '[project]' 'prefix = "teamx"'
  export WORKTREES_PREFIX=zzz

  run_wt doctor
  [ "$status" -eq 0 ]
  [[ "$output" == *'WORKTREES_PREFIX'* ]]
  [[ "$output" == *'zzz-<slug>'* ]]
  [[ "$output" != *'legacy-<slug>'* ]]
  # and the session really is named that way, which is the whole point
  run_wt new feat-x --no-install --no-attach
  tmux_session_exists zzz-feat-x
}

@test "doctor: session drift on the MAIN checkout is reported like anywhere else" {
  # Main was invisible to the scan (its targets came from .worktrees/), so
  # `close main` would find and kill an old-named session doctor never mentioned.
  printf 'cwd=%s\ncmd0=bash\n' "$REPO" > "$TMUX_STATE/repo-(main)"
  write_project_config '[project]' 'prefix = "teamx"'

  run_wt doctor
  [ "$status" -eq 0 ]                       # a Warn — nothing is broken
  grep -qF 'live tmux session is `repo-(main)`' <<<"$output"
  grep -qF '`teamx-(main)`' <<<"$output"
  # The remedy renames, never closes: `repo-(main)` is provably main's (named
  # `<X>-(main)`, every pane in the checkout, `repo` no other project's
  # prefix, `teamx-(main)` free), so the command that adopts it is named.
  grep -qF "Rename it, closing nothing, with: worktrees projects add '$REPO'" <<<"$output"
  ! grep -qF "worktrees close" <<<"$output" || false

  # a place-scoped run is a question about that place, so main stays out of it
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  run_wt doctor feat-x
  [ "$status" -eq 0 ]
  ! grep -qF "(main)" <<<"$output" || false

  # …and the whole scan costs ONE `list-panes -a`, not three tmux subprocesses
  # per place: this sweep grew a place for main, and it must not have grown a
  # per-place fetch with it.
  : > "$TMUX_LOG"
  run_wt doctor
  [ "$status" -eq 0 ]
  [ "$(grep -c 'list-panes' "$TMUX_LOG")" -eq 1 ]
  ! grep -q 'list-sessions' "$TMUX_LOG" || false
}

# ── AI command precedence chain ──────────────────────────────────────────────

@test "config ai_cmd is used when env vars are unset" {
  unset WORKTREES_AI_CMD
  write_config 'ai_cmd = fake-ai'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *"-ic"* ]]
  [[ "$p0" == *"fake-ai"* ]]
}

@test "WORKTREES_CLAUDE_CMD is honored as deprecated fallback when WORKTREES_AI_CMD unset" {
  unset WORKTREES_AI_CMD
  export WORKTREES_CLAUDE_CMD=fake-ai
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *"fake-ai"* ]]
  [[ "$p0" != *"claude"* ]]
}

@test "WORKTREES_AI_CMD beats WORKTREES_CLAUDE_CMD" {
  install_fake_cmd other
  export WORKTREES_AI_CMD=fake-ai WORKTREES_CLAUDE_CMD=other
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *"fake-ai"* ]]
  [[ "$p0" != *"other"* ]]
}

@test "--ai flag beats env WORKTREES_AI_CMD" {
  install_fake_cmd other
  # WORKTREES_AI_CMD=fake-ai is set by common_setup
  run_wt new feat-x --no-install --no-attach --ai other
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *"other"* ]]
  [[ "$p0" != *"fake-ai"* ]]
}

@test "config ai_cmd = none gives pane 0 a plain shell (no -ic)" {
  unset WORKTREES_AI_CMD
  write_config 'ai_cmd = none'
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *'exec "${SHELL'* ]]
  [[ "$p0" != *"-ic"* ]]
}

@test "--ai none gives pane 0 a plain shell even with WORKTREES_AI_CMD set" {
  # WORKTREES_AI_CMD=fake-ai is set by common_setup
  run_wt new feat-x --no-install --no-attach --ai none
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *'exec "${SHELL'* ]]
  [[ "$p0" != *"-ic"* ]]
  [[ "$p0" != *"fake-ai"* ]]
}

@test "ai_resume_arg config key changes what -r appends" {
  write_config 'ai_resume_arg = --continue'
  # WORKTREES_AI_RESUME_ARG unset by common_setup; ai cmd stays fake-ai (env)
  run_wt new feat-x --no-install --no-attach -r
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  [[ "$p0" == *"fake-ai --continue"* ]]
}

@test "AI command containing a single quote is escaped safely into pane 0" {
  export WORKTREES_AI_CMD="fake-ai --note it's"
  run_wt new feat-x --no-install --no-attach
  [ "$status" -eq 0 ]
  local p0; p0="$(tmux_pane0_cmd repo-feat-x)"
  # sq() turns it's into it'\''s inside the single-quoted -ic string
  local esc="it'\\''s"
  [[ "$p0" == *"$esc"* ]]
}

@test "symlinked repo path: worktrees stay registered (pwd -P regression)" {
  # macOS $TMPDIR traverses /var → /private/var, so $REPO_LOGICAL reaches the
  # repo THROUGH a symlink. Before the pwd -P fix, wt_registered() compared the
  # logical WT_ROOT against git's physical paths: ls showed every worktree as
  # stale, switch refused, rm plain-deleted instead of `git worktree remove`.
  [ "$REPO_LOGICAL" != "$REPO" ] || skip "tmpdir not behind a symlink on this OS"
  run_wt -C "$REPO_LOGICAL" new feat/sym --no-tmux
  [ "$status" -eq 0 ]
  run_wt -C "$REPO_LOGICAL" ls
  [ "$status" -eq 0 ]
  [[ "$output" != *"stale"* ]]
  [[ "$output" == *"feat/sym"* ]]
  run_wt -C "$REPO_LOGICAL" switch feat-sym feat/sym2
  [ "$status" -eq 0 ]
  run_wt -C "$REPO_LOGICAL" rm -y feat-sym
  [ "$status" -eq 0 ]
  [[ "$output" == *"removed worktree feat-sym"* ]]   # git-removed, NOT plain-deleted
}

@test "agent-setup status reads the default branch and reports a CLAUDE.md-only root" {
  cd "$REPO"   # the fixture — never the checkout the suite runs from
  echo "# rules" > "$REPO/CLAUDE.md"
  git -C "$REPO" add CLAUDE.md && git -C "$REPO" commit -qm rules && git -C "$REPO" push -q origin main
  run "$WT_BIN" agent-setup status --json
  [ "$status" -eq 0 ]
  [[ "$output" == *'"kind": "claude-only"'* ]]
  [[ "$output" == *'"fixable": true'* ]]
  [[ "$output" == *'"pending": null'* ]]
}

@test "agent-setup fix --push commits on its own branch, pushes, and leaves main alone" {
  # `fix` PUSHES to origin. From any cwd but the fixture it would push the REAL
  # repo's branch to its real remote (it did, once). Refuse unless we are in
  # the fixture and its origin is the fixture's bare repo.
  cd "$REPO"
  [ "$(git remote get-url origin)" = "$ORIGIN" ] || { echo "not the fixture origin"; return 1; }
  echo "# rules" > "$REPO/CLAUDE.md"
  git -C "$REPO" add CLAUDE.md && git -C "$REPO" commit -qm rules && git -C "$REPO" push -q origin main
  install_fake_cmd gh
  export WORKTREES_GH_BIN="$SHIMS/gh"
  local before; before=$(git -C "$REPO" rev-parse main)
  run "$WT_BIN" agent-setup fix --push
  [ "$status" -eq 0 ]
  [ "$(git -C "$REPO" rev-parse main)" = "$before" ]
  [ "$(git -C "$REPO" show agent-instructions:AGENTS.md)" = "# rules" ]
  git -C "$REPO" show agent-instructions:CLAUDE.md | grep -qx '@AGENTS.md'
  git -C "$ORIGIN" rev-parse --verify -q agent-instructions
  run "$WT_BIN" agent-setup fix
  [ "$status" -ne 0 ]
  [[ "$output" == *"already exists"* ]]
}

@test "agent-setup fix without --push commits locally and pushes nothing" {
  cd "$REPO"
  [ "$(git remote get-url origin)" = "$ORIGIN" ] || { echo "not the fixture origin"; return 1; }
  echo "# rules" > "$REPO/CLAUDE.md"
  git -C "$REPO" add CLAUDE.md && git -C "$REPO" commit -qm rules && git -C "$REPO" push -q origin main
  run "$WT_BIN" agent-setup fix
  [ "$status" -eq 0 ]
  [[ "$output" == *"Nothing was pushed"* ]]
  [ "$(git -C "$REPO" show agent-instructions:AGENTS.md)" = "# rules" ]
  run git -C "$ORIGIN" rev-parse --verify -q agent-instructions
  [ "$status" -ne 0 ]
}

@test "rules apply writes the block, the close-out skill and its settings on a local branch" {
  cd "$REPO"
  [ "$(git remote get-url origin)" = "$ORIGIN" ] || { echo "not the fixture origin"; return 1; }
  printf '# ours\nbe kind\n' > "$REPO/AGENTS.md"
  git -C "$REPO" add AGENTS.md && git -C "$REPO" commit -qm rules && git -C "$REPO" push -q origin main
  run "$WT_BIN" rules status --json
  [ "$status" -eq 0 ]
  [[ "$output" == *'"applicable": true'* ]]
  local before; before=$(git -C "$REPO" rev-parse main)
  run "$WT_BIN" rules apply
  [ "$status" -eq 0 ]
  [ "$(git -C "$REPO" rev-parse main)" = "$before" ]
  [ -z "$(git -C "$REPO" status --porcelain)" ]
  git -C "$REPO" show agent-instructions:AGENTS.md > "$BATS_TEST_TMPDIR/agents.md"
  head -1 "$BATS_TEST_TMPDIR/agents.md" | grep -qx '# ours'
  grep -q '^<!-- worktrees:rules v[0-9]* sha=' "$BATS_TEST_TMPDIR/agents.md"
  grep -qx '<!-- worktrees:rules end -->' "$BATS_TEST_TMPDIR/agents.md"
  git -C "$REPO" show agent-instructions:.claude/skills/close-out/SKILL.md > "$BATS_TEST_TMPDIR/skill.md"
  head -2 "$BATS_TEST_TMPDIR/skill.md" | grep -qx 'name: close-out'
  git -C "$REPO" show agent-instructions:.claude/close-out.md > /dev/null
  run git -C "$ORIGIN" rev-parse --verify -q agent-instructions
  [ "$status" -ne 0 ]
  run "$WT_BIN" guide --close-out
  [ "$status" -eq 0 ]
  [[ "$output" == *"# Close-out ritual"* ]]
}

@test "rules apply opens a review place; land merges with no origin and ends its own session LAST" {
  cd "$REPO"
  git -C "$REPO" remote remove origin
  printf '# ours\n' > "$REPO/AGENTS.md"
  git -C "$REPO" add AGENTS.md && git -C "$REPO" commit -qm rules
  run "$WT_BIN" rules apply
  [ "$status" -eq 0 ]
  [[ "$output" == *"there is no origin remote"* ]]
  [[ "$output" == *"Review lane ready at 'agent-instructions'"* ]]
  [ -f "$REPO/.worktrees/agent-instructions/.planning/brief.md" ]
  grep -q 'No `origin` remote' "$REPO/.worktrees/agent-instructions/.planning/brief.md"
  ls "$TMUX_STATE" | grep -q . && { echo "the CLI must not start an agent"; return 1; }
  run "$WT_BIN" open agent-instructions --no-attach
  [ "$status" -eq 0 ]
  local own; own=$(ls "$TMUX_STATE" | grep -v '^\.' | head -1)
  local place="$REPO/.worktrees/agent-instructions"
  [ -n "$own" ]
  : > "$TMUX_STATE/$own~term"   # a dock shell of the same place
  # Every git call lands in the same log as tmux's, so the order is visible.
  printf '#!/bin/sh\necho "git $*" >> "$TMUX_LOG"\nexec %s "$@"\n' "$(command -v git)" > "$SHIMS/git"
  chmod +x "$SHIMS/git"
  local tip; tip=$(git -C "$REPO" rev-parse agent-instructions)
  : > "$TMUX_LOG"
  # From INSIDE the place, as its agent runs it: the cwd is deleted under us
  # by `git worktree remove`, before the kills.
  cd "$place"
  TMUX=/fake TMUX_PANE=%0 FAKE_TMUX_OWN="$own" run "$WT_BIN" rules land
  cd "$REPO"
  [ "$status" -eq 0 ]
  [ "$(git -C "$REPO" rev-parse main)" = "$tip" ]
  [ ! -d "$REPO/.worktrees/agent-instructions" ]
  [[ "${lines[${#lines[@]}-1]}" == *"The review lane is removed. This session ends now." ]]
  local kills; kills=$(grep -n 'kill-session' "$TMUX_LOG" | cut -d: -f1 | tr '\n' ' ')
  local last_git; last_git=$(grep -n '^git ' "$TMUX_LOG" | tail -1 | cut -d: -f1)
  [ -n "$kills" ]
  for k in $kills; do [ "$k" -gt "$last_git" ] || { cat "$TMUX_LOG"; return 1; }; done
  tail -1 "$TMUX_LOG" | grep -q "kill-session -t =$own\$" || { cat "$TMUX_LOG"; return 1; }
}

@test "rules apply --json keeps stdout one JSON object, the lane inside it" {
  cd "$REPO"
  printf '# ours\n' > "$REPO/AGENTS.md"
  git -C "$REPO" add AGENTS.md && git -C "$REPO" commit -qm rules && git -C "$REPO" push -q origin main
  "$WT_BIN" rules apply --json > "$BATS_TEST_TMPDIR/out.json" 2>/dev/null
  python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["lane"]["slug"]=="agent-instructions" and d["lane"]["rc"]==0, d' "$BATS_TEST_TMPDIR/out.json"
  [ -d "$REPO/.worktrees/agent-instructions" ]
}

@test "rules abandon needs --yes, then deletes the branch and its place" {
  cd "$REPO"
  printf '# ours\n' > "$REPO/AGENTS.md"
  git -C "$REPO" add AGENTS.md && git -C "$REPO" commit -qm rules && git -C "$REPO" push -q origin main
  run "$WT_BIN" rules apply
  [ "$status" -eq 0 ]
  [[ "$output" == *"rules land\` pushes it and opens a PR"* ]]
  run "$WT_BIN" rules abandon
  [ "$status" -ne 0 ]
  git -C "$REPO" rev-parse --verify -q agent-instructions
  run "$WT_BIN" rules abandon --yes
  [ "$status" -eq 0 ]
  run git -C "$REPO" rev-parse --verify -q agent-instructions
  [ "$status" -ne 0 ]
  [ ! -d "$REPO/.worktrees/agent-instructions" ]
}
