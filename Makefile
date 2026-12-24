# riverpup — build/install/lint/test/release
# The shipped CLI is the Rust binary (crates/worktrees-cli). `bin/riverpup` is a
# shim that runs the built binary from a clone; `make install` symlinks the binary
# itself onto your PATH. (The legacy bash engine was retired once the Rust binary
# reached full parity — see MIGRATION.md.)

UNAME_S := $(shell uname -s)
BINDIR ?= $(HOME)/.local/bin
# Where install-app puts the desktop app: /Applications on macOS; on Linux
# ~/Applications, where AppImage integrators look, and never on PATH.
ifeq ($(UNAME_S),Darwin)
APPDIR ?= /Applications
else
APPDIR ?= $(HOME)/Applications
endif
# cargo's output dir, honouring CARGO_TARGET_DIR as cargo and tauri both do.
TARGET_DIR := $(or $(CARGO_TARGET_DIR),$(CURDIR)/target)
BATS   := ./test/lib/bats-core/bin/bats
RELEASE_BIN := $(CURDIR)/target/release/riverpup

.PHONY: build build-debug install install-copy install-app dev-app uninstall lint \
        test test-real-tmux test-mcp test-frontend check release migrate-check update-check

build:
	cargo build --release -p worktrees-cli

build-debug:
	cargo build -p worktrees-cli

# The CLI is `riverpup`; `worktrees`, its name before Riverpup, is kept beside
# it (install.sh does the same).
install: build
	mkdir -p $(BINDIR)
	ln -sfn $(RELEASE_BIN) $(BINDIR)/riverpup
	ln -sfn $(RELEASE_BIN) $(BINDIR)/worktrees
	@echo "installed: $(BINDIR)/riverpup and $(BINDIR)/worktrees -> $(RELEASE_BIN)"
	@case ":$$PATH:" in *:"$(BINDIR)":*) ;; *) echo "WARNING: $(BINDIR) is not on your PATH";; esac

install-copy: build
	mkdir -p $(BINDIR)
	install -m 0755 $(RELEASE_BIN) $(BINDIR)/riverpup
	ln -f $(BINDIR)/riverpup $(BINDIR)/worktrees
	@echo "installed (copy): $(BINDIR)/riverpup, and $(BINDIR)/worktrees linked to it"

# Development loop for the desktop app: builds the app crate and serves the
# frontend on 1420 with hot reload. NOT an install — see install-app for that.
# It runs in the SANDBOX (app/scripts/sandbox.sh --app): its own identifier,
# config and tmux server, on a scratch repo of its own (add your projects inside
# the app), and it builds the branch's release CLI first. A build that is not an
# installed release refuses to start as the real app
# (src-tauri/src/devguard.rs), so a plain `tauri dev` here would build for
# minutes and then stop at the refusal: the 2026-12-03 incident was a dev build
# on the default tmux server closing every real session.
#
# How tauri is started, and why, lives in sandbox.sh now: its own
# node_modules/.bin/tauri from app/, with `beforeDevCommand` overridden to
# `corepack pnpm dev`, because tauri.conf.json's is a bare `pnpm`, which
# `nvm use` can take off PATH (nvm installs pnpm per node version, and the
# version .nvmrc pins ships only `corepack node npm npx`). install-app below
# has the same two problems in its own recipe; its comment says why.
dev-app:
	@command -v node >/dev/null || { echo "node not found on PATH — run: nvm use"; exit 1; }
	@want=$$(cat $(CURDIR)/.nvmrc); have=$$(node -v | tr -d v); \
	  [ "$$(printf '%s\n%s\n' "$$want" "$$have" | sort -V | head -1)" = "$$want" ] || \
	  { echo "node $$have is older than .nvmrc ($$want) — run: nvm use"; exit 1; }
	app/scripts/sandbox.sh --app

# install-app: `cd app && corepack pnpm`, never `pnpm --dir app`. Two separate
# reasons, and fixing only one leaves the target broken for somebody.
#
# CD, not --dir: a bare `pnpm` is a COREPACK SHIM, and corepack picks the
# version from the cwd's package.json BEFORE pnpm ever reads the flag. There is
# no package.json at the repo root, so it takes its own default, then pnpm sees
# app/package.json's `packageManager: pnpm@11.5.2` and refuses with
# ERR_PNPM_BAD_PM_VERSION. The flag names the project; only the CWD reaches
# corepack.
#
# COREPACK, not pnpm: `pnpm` is not guaranteed to exist at all. nvm installs it
# per NODE VERSION, and the version .nvmrc pins ships `corepack node npm npx`
# and nothing else — so `nvm use` (which this target tells you to run) can
# REMOVE pnpm from PATH and leave `/bin/sh: pnpm: command not found`. corepack
# is bundled with node, so it is always there, and it is what AGENTS.md already
# tells you to use. Verify this one in `env -i` with only the pinned node's bin
# on PATH: a login shell that has ever used another node version keeps that
# version's bin further down $PATH and finds pnpm anyway, which hides it.
#
# And tauri runs its OWN `beforeDevCommand`/`beforeBuildCommand` from
# tauri.conf.json, both of which say a bare `pnpm` — so fixing only the
# recipe gets you one line further and then the same "command not found" from
# inside tauri. They are overridden per target (here, and in sandbox.sh for
# dev-app) rather than in tauri.conf.json, because release.yml builds through
# that file and CI, where pnpm IS on PATH, is correct as written.
#
# CI is immune to all of it: it installs the pinned pnpm directly
# (`package_json_file: app/package.json`), which is why these stayed broken
# locally while every CI run was green.
#
# Build the Tauri desktop app + install it: macOS → /Applications/Riverpup.app
# (ad-hoc signed as a complete bundle, but not quarantined); Linux → the AppImage
# at ~/Applications/Riverpup.AppImage (install.sh --with-app also writes a
# desktop entry; this does not). App updates = git pull + this. On macOS it
# also removes $(APPDIR)/worktrees.app, the name before Riverpup, when that
# bundle carries either of the app's identifiers.
# APPDIR=<dir> installs somewhere else — a scratch dir, to inspect a build
# without replacing the app you are sitting in.
install-app:
	@[ "$(UNAME_S)" = Darwin ] || [ "$(UNAME_S)" = Linux ] || { echo "install-app builds the macOS or Linux app, not one for $(UNAME_S)"; exit 1; }
	@[ -n "$(APPDIR)" ] || { echo "APPDIR is empty"; exit 1; }
	@# Two different version errors can kill this AFTER you have waited for
	@# cargo, so both are checked up front. The node one is below; the pnpm one
	@# is structural and is why the recipe cd's into app/ (see above).
	@command -v node >/dev/null || { echo "node not found on PATH — run: nvm use"; exit 1; }
	@want=$$(cat $(CURDIR)/.nvmrc); have=$$(node -v | tr -d v); \
	  [ "$$(printf '%s\n%s\n' "$$want" "$$have" | sort -V | head -1)" = "$$want" ] || \
	  { echo "node $$have is older than .nvmrc ($$want) — run: nvm use"; exit 1; }
	@# Two overrides, because this target only ever installs one bundle while
	@# tauri.conf.json is written for RELEASES. Both failures land AFTER the whole
	@# cargo release build has succeeded, and make stops on them, so the install
	@# simply never happens — the build log reads like a success with an error
	@# stapled to the end.
	@#   --bundles app|appimage : conf asks for `targets: "all"`; the dmg, the
	@#                     .deb (which needs root to install) and the .rpm are
	@#                     release artifacts or nothing, and pure waste here.
	@#   createUpdaterArtifacts false : conf has an updater pubkey, so tauri signs
	@#                     the updater artifact and ABORTS without
	@#                     TAURI_SIGNING_PRIVATE_KEY (the real blocker — it is a
	@#                     repo secret, see Release in AGENTS.md). A local install
	@#                     is never served by the updater, so there is nothing to sign.
	@# Do NOT "fix" either by narrowing tauri.conf.json: release.yml builds with
	@# neither flag and needs both behaviours.
	@#
	@# The bundle carries the CLI as a private sidecar (Contents/MacOS/riverpup;
	@# usr/lib/Riverpup/riverpup in the AppImage), mapped in by tauri.conf.json's
	@# `files` keys, which make the bundler FAIL if nothing is staged — so stage
	@# comes first. app/scripts/sidecar.sh says why it is done this way, and
	@# `check` is the same assertion release.yml makes.
	app/scripts/sidecar.sh stage
ifeq ($(UNAME_S),Darwin)
	cd app && corepack pnpm tauri build --bundles app \
	  --config '{"bundle":{"createUpdaterArtifacts":false},"build":{"beforeBuildCommand":"corepack pnpm build"}}'
	app/scripts/sidecar.sh check "$(TARGET_DIR)/release/bundle/macos/Riverpup.app" \
	  "$$(rustc -vV | sed -n 's/^host: //p')" "$$(sed -n 's/^version = "\(.*\)"$$/\1/p' Cargo.toml)"
	rm -rf "$(APPDIR)/Riverpup.app"
	ditto "$(TARGET_DIR)/release/bundle/macos/Riverpup.app" "$(APPDIR)/Riverpup.app"
	@echo "installed: $(APPDIR)/Riverpup.app ($$(plutil -extract CFBundleShortVersionString raw "$(APPDIR)/Riverpup.app/Contents/Info.plist"))"
	@old="$(APPDIR)/worktrees.app"; \
	  case "$$(plutil -extract CFBundleIdentifier raw "$$old/Contents/Info.plist" 2>/dev/null)" in \
	    net.casadelvalle.worktrees|com.riverpup.desktop) rm -rf "$$old" && echo "removed: $$old (Riverpup.app replaces it)" ;; \
	  esac
else
	cd app && corepack pnpm tauri build --bundles appimage \
	  --config '{"bundle":{"createUpdaterArtifacts":false},"build":{"beforeBuildCommand":"corepack pnpm build"}}'
	@# tauri names it <productName>_<version>_<arch>.AppImage; an older version's
	@# can still be lying beside it, so this version's, and exactly one.
	ver="$$(sed -n 's/^version = "\(.*\)"$$/\1/p' Cargo.toml)"; \
	  set -- "$(TARGET_DIR)/release/bundle/appimage/Riverpup_$${ver}_"*.AppImage; \
	  if [ $$# -ne 1 ] || [ ! -f "$$1" ]; then echo "expected one AppImage for $$ver, found: $$*"; exit 1; fi; \
	  app/scripts/sidecar.sh check "$$1" "$$(rustc -vV | sed -n 's/^host: //p')" "$$ver" && \
	  mkdir -p "$(APPDIR)" && \
	  cp "$$1" "$(APPDIR)/.Riverpup.AppImage.new" && chmod 0755 "$(APPDIR)/.Riverpup.AppImage.new" && \
	  mv -f "$(APPDIR)/.Riverpup.AppImage.new" "$(APPDIR)/Riverpup.AppImage" && \
	  echo "installed: $(APPDIR)/Riverpup.AppImage ($$ver)"
endif

uninstall:
	rm -f $(BINDIR)/riverpup $(BINDIR)/worktrees
	@echo "removed: $(BINDIR)/riverpup and $(BINDIR)/worktrees"

lint:
	shellcheck -x bin/riverpup install.sh scripts/riverpup-migrate-check.sh scripts/riverpup-update-check.sh app/scripts/sidecar.sh app/scripts/legacy-assets.sh app/scripts/staging.sh scripts/vmlab/vm-install.sh scripts/vmlab/vm-install-release.sh scripts/vmlab/lin-session.sh scripts/vmlab/lin-launch-app.sh test/helpers/*.bash
	bash -n bin/riverpup && bash -n install.sh && bash -n app/scripts/sidecar.sh && bash -n app/scripts/legacy-assets.sh && bash -n app/scripts/staging.sh
	@# bash-4-ism gate on the shim, the installer, the sidecar script, which
	@# `make install-app` runs, and staging.sh, which launchd runs with
	@# /bin/bash (all must run on stock bash 3.2)
	@if sed 's/[[:space:]]*#.*//' bin/riverpup install.sh app/scripts/sidecar.sh app/scripts/staging.sh | grep -nE 'mapfile|readarray|declare -A|\$$\{[A-Za-z_]+(,,|\^\^)'; then \
	  echo "bash-4-ism found (see above)"; exit 1; else echo "bash-3.2 gate: clean"; fi

# The gate = the Rust binary (bin/riverpup shim is common.bash's WT_BIN).
test: build-debug
	$(BATS) --filter-tags '!real-tmux' test/

test-real-tmux: build-debug
	$(BATS) --filter-tags real-tmux test/

# The MCP resource surface end to end: a SECOND thread writing to the same
# newline-delimited stdout as the request loop, and the silence owed before
# `notifications/initialized`. Neither is reachable from bats or from the unit
# tests — this drives the real binary over a pipe. Needs the release build,
# because that is the binary it drives.
test-mcp: build
	python3 scripts/mcp-resources-check.py

# The `app/scripts/*-check.mjs` family: each one slices REAL frontend source and
# evaluates it under stubs, guarding a rule that `tsc` and the unit tests cannot
# see (a CSS declaration, a branch order, a mirror of a core decision). There
# are a dozen of them and until now not one ran anywhere but by hand, so a
# regression they were written to catch would have been found by a person.
# Pure and fast — no browser, no harness, no network.
# `riverpup migrate` against a real Worktrees install: a Worktrees build makes
# the install in a throwaway HOME, Riverpup copies it, and the check proves
# Riverpup works on the copy while every Worktrees file is unchanged and
# Worktrees still runs (scripts/riverpup-migrate-check.sh says what and how).
# OLD_BIN names that build; by default the `worktrees` on PATH, if it is one.
migrate-check: build
	bash scripts/riverpup-migrate-check.sh

# A Worktrees user updates, from the app or with install.sh, and everything
# they had still works (scripts/riverpup-update-check.sh says what and how).
# NEW_BIN (and NEW_APP) must be a build whose version says 1.0.0 or later.
update-check:
	bash scripts/riverpup-update-check.sh

test-frontend:
	@for f in app/scripts/*-check.mjs; do \
	  printf '%-34s ' "$$(basename $$f)"; \
	  node "$$f" >/dev/null 2>&1 && echo ok || { echo FAIL; node "$$f"; exit 1; }; \
	done

check: lint test test-mcp test-frontend

# make release VERSION=x.y.z — bump the workspace version in Cargo.toml AND
# install.sh's SCRIPT_VERSION first.
release:
	@test -n "$(VERSION)" || { echo "usage: make release VERSION=x.y.z"; exit 1; }
	@grep -q '^version = "$(VERSION)"$$' Cargo.toml || { \
	  echo "workspace version in Cargo.toml != $(VERSION) — bump it first"; exit 1; }
	@grep -q '^SCRIPT_VERSION="v$(VERSION)"$$' install.sh || { \
	  echo "install.sh SCRIPT_VERSION != v$(VERSION) — bump it with Cargo.toml"; exit 1; }
	@git diff --quiet || { echo "working tree dirty"; exit 1; }
	git tag -a "v$(VERSION)" -m "riverpup v$(VERSION)"
	@echo "tagged v$(VERSION) — push with: git push origin main v$(VERSION)"
