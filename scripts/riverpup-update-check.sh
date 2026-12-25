#!/usr/bin/env bash
# A check's label may name a ~ path, and `eval` checks are quoted on purpose.
# shellcheck disable=SC2088,SC2016
# riverpup-update-check.sh: a Worktrees user presses Update, or runs the
# installer again, and everything they had still works, in Riverpup.
#
# The requirement (the owner, 2026-12-24): "When they run a worktrees update
# it should just switch and work." Each scenario starts from a REAL Worktrees
# release (OLD_TAG), put in a throwaway HOME by that release's own install.sh,
# with a project, a profile with its login, a workspace with a chat, settings,
# Claude and Codex MCP entries, a paired device and a live tmux lane. It also
# has what 0.63.0 added: web access on, a passkey, Remote MCP on and a Claude
# app approved there, written as 0.63.0 writes them (an engine before 0.63.0
# does not look at those files, so only a later one is asked). Then:
#
#   app     Settings → Updates → Update, in the old app's own order
#           (oneupdate.ts `RUN_ORDER`): fetch <tag>/latest.json and the bundle;
#           `update_cli`, run by the old app's REAL engine (which fetches the
#           tag's install.sh, runs it with WORKTREES_INSTALL_VERSION, _APP=0
#           and _DIR, and believes only `worktrees --version`); swap the
#           bundle in place, as tauri-plugin-updater does; relaunch.
#   cli     the installer again, without the app
#   both    the installer again, --with-app
#   fault-download, fault-installer, fault-swap, fault-move, fault-serve
#           the same Update with one step broken: what is left still works
#
# and `app` ends by going back to OLD_TAG from the new app (Install another
# version, the same order), `both` by OLD_TAG's own installer.
#
# RELEASE_GATE=1 is publish.yml's: the same run, but a check that had to be
# skipped is a failure. Without it (a packaging pull request's run) the run
# passes and its last lines name what was not checked.
#
# What stands in for the real thing: `curl` is a shim that answers from a
# local mirror and logs every address; `claude`, `codex` and `tailscale` are
# fakes, and this machine's own Tailscale cannot be run at all; the
# swap is a Python copy of updater.rs `install_inner`; and "relaunch" starts
# the new bundle's engine, not its window. NOT covered here: the updater's
# signature check (only that both apps carry one public key), its admin
# prompt, and the window. Those need a VM.
#
# Isolation: on macOS everything runs under sandbox-exec, which refuses any
# write outside the temp dirs (so not your HOME, nor /Applications) and any
# connection to ports 80 and 443. Remote access binds this machine's LAN
# address while a scenario runs; with none, the device checks are skipped.
#
#   NEW_BIN   a `riverpup` of version 1.0.0 or later (install.sh takes no v0.*)
#   NEW_APP   its Riverpup.app; without it, a skeleton bundle around NEW_BIN
#   NEW_REL   instead of NEW_BIN: a folder like OLD_REL (with its latest.json
#             too) of a release already out, to show that the checks can pass:
#             v0.55.0 to v0.62.0 is an update known to work
#   OLD_TAG   the release to start from (v0.62.0)
#   OLD_REL   a folder with that release's assets and its install.sh; by
#             default downloaded once to ~/.cache/riverpup-dev/update-check/<tag>
#   OLD_REF   the commit OLD_REL was built from, when OLD_TAG is not tagged yet
#   ONLY      the scenarios to run (default: all). KEEP=1 keeps the temp dir.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REPO_SLUG="penard-monkey/worktrees"
OLD_TAG="${OLD_TAG:-v0.62.0}"
ALL="app cli both fault-download fault-installer fault-swap fault-move fault-serve"
ONLY="${ONLY:-$ALL}"
die() { echo "riverpup-update-check: $*" >&2; exit 2; }
for t in git tmux python3 curl tar; do command -v "$t" >/dev/null || die "$t is not on PATH"; done
case "$OLD_TAG" in v0.*) ;; *) die "OLD_TAG must be a Worktrees release, v0.*" ;; esac
[ "$(uname)" = Darwin ] || die "macOS only for now: the Linux app is an AppImage, and its swap is not modelled"
case "$(uname -m)" in arm64) TRIPLE=aarch64-apple-darwin ;; *) TRIPLE=x86_64-apple-darwin ;; esac

# ── outside the sandbox: inputs and the temp dir ────────────────────────────
if [ -z "${RPUPD_T:-}" ]; then
  NEW_REL="${NEW_REL:-}"
  if [ -n "$NEW_REL" ]; then
    NEW_BIN="$(mktemp -d)/worktrees"
    install -m 0755 "$NEW_REL/worktrees-$TRIPLE" "$NEW_BIN" || die "no CLI in $NEW_REL"
  fi
  NEW_BIN="${NEW_BIN:-$ROOT/target/release/riverpup}"
  [ -x "$NEW_BIN" ] || die "no new build at $NEW_BIN"
  NEW_VER="$("$NEW_BIN" --version 2>/dev/null | sed -nE 's/^(riverpup|worktrees) //p')"
  case "${NEW_REL:+release}$NEW_VER" in
    release?*) ;;
    "") die "NEW_BIN ($NEW_BIN) is not a riverpup build" ;;
    0.*) die "NEW_BIN is $NEW_VER. Build it from a scratch copy whose version says 1.0.0: a release's own number is part of what an update checks" ;;
  esac
  OLD_REL="${OLD_REL:-$HOME/.cache/riverpup-dev/update-check/$OLD_TAG}"
  mkdir -p "$OLD_REL" || die "cannot make $OLD_REL"
  for f in "worktrees-$TRIPLE" "worktrees-app-$TRIPLE.app.tar.gz" checksums.txt; do
    [ -s "$OLD_REL/$f" ] || curl -fsSL -o "$OLD_REL/$f" "https://github.com/$REPO_SLUG/releases/download/$OLD_TAG/$f" || die "could not fetch $f of $OLD_TAG"
  done
  [ -s "$OLD_REL/install.sh" ] || curl -fsSL -o "$OLD_REL/install.sh" "https://raw.githubusercontent.com/$REPO_SLUG/$OLD_TAG/install.sh" || die "could not fetch $OLD_TAG's install.sh"
  T="$(mktemp -d /private/tmp/rpupd.XXXXXX)" || die "mktemp failed"   # the resolved name: the engine lists a project by it
  case "$T" in /private/tmp/rpupd.*) ;; *) die "unexpected temp dir $T" ;; esac
  export RPUPD_T="$T" NEW_REL NEW_BIN NEW_VER OLD_REL OLD_TAG ONLY NEW_APP="${NEW_APP:-}"
  # sh-thd: macOS's own bash (3.2) writes each here-document to a file in /tmp,
  # whatever TMPDIR says, once the folder itself looks writable to it. Nothing
  # else can be made there.
  PROFILE="(version 1)(allow default)
    (deny file-write*)
    (allow file-write* (literal \"/private/tmp\") (regex #\"^/private/tmp/sh-thd-[0-9]+\$\"))
    (allow file-write* (subpath \"$T\") (subpath \"/private/var/folders\") (subpath \"/dev\"))
    (deny network-outbound (remote tcp \"*:443\") (remote tcp \"*:80\"))
    (allow process-exec (literal \"/bin/ps\") (with no-sandbox))
    (deny process-exec (literal \"/Applications/Tailscale.app/Contents/MacOS/Tailscale\") (literal \"/usr/local/bin/tailscale\")
      (literal \"/opt/homebrew/bin/tailscale\") (subpath \"/opt/homebrew/Cellar/tailscale\"))"
  sandbox-exec -p "$PROFILE" /usr/bin/env bash "$ROOT/scripts/riverpup-update-check.sh"
  rc=$?
  if [ -n "${KEEP:-}" ]; then echo "kept: $T"; else rm -rf -- "${T:?}"; fi
  exit "$rc"
fi

# ── inside it ───────────────────────────────────────────────────────────────
T="$RPUPD_T"
case "$T" in /private/tmp/rpupd.*) ;; *) die "RPUPD_T is this script's own" ;; esac
if touch /Applications/.rpupd-probe 2>/dev/null; then rm -f /Applications/.rpupd-probe; die "the sandbox does not hold: /Applications is writable"; fi
OLD_VER="${OLD_TAG#v}"
NEW_TAG="v$NEW_VER"
PIDS=""
TMUXES=""
cleanup() {
  local p s
  for p in $PIDS; do kill -TERM "$p" 2>/dev/null; done
  for s in $TMUXES; do [ -S "$s" ] && tmux -S "$s" kill-server 2>/dev/null; done
  for p in $PIDS; do wait "$p" 2>/dev/null; done
}
trap cleanup EXIT
REAL_PATH="$(dirname "$(command -v git)"):$(dirname "$(command -v tmux)"):$(dirname "$(command -v python3)"):/usr/bin:/bin:/usr/sbin:/sbin"
for v in $(compgen -e); do
  case "$v" in
    WORKTREES_*|RIVERPUP_*|XDG_*|CLAUDE_*|CODEX_HOME|PI_CODING_AGENT_DIR|TMUX|TMUX_PANE) unset "$v" ;;
  esac
done
export DISABLE_AUTOUPDATER=1 GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0
export http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 all_proxy=http://127.0.0.1:9

PASS=0
FAIL=0
SKIPPED=0
SC=""
ok() { PASS=$((PASS + 1)); printf 'ok    [%s] %s\n' "$SC" "$1"; }
bad() {
  FAIL=$((FAIL + 1)); printf 'FAIL  [%s] %s\n' "$SC" "$1"
}
check() { local what="$1"; shift; if "$@"; then ok "$what"; else bad "$what"; fi; }
# A release is not let out on a check nobody ran.
skip() { if [ -n "${RELEASE_GATE:-}" ]; then bad "$1 (not checked)"; else SKIPPED=$((SKIPPED + 1)); printf 'skip  [%s] %s\n' "$SC" "$1"; fi; }
has() { grep -qF -- "$1" "$2" 2>/dev/null; }
wait_for() {
  local n="$1" i=0; shift
  while [ "$i" -lt "$n" ]; do
    if "$@"; then return 0; fi
    sleep 0.2; i=$((i + 1))
  done
  return 1
}
says() { [ "$("$1" --version 2>/dev/null | sed 's/.* //')" = "$2" ]; }   # says <cli> <version>
json() { python3 -I -c 'import json,sys
try: v=json.load(open(sys.argv[1]))
except Exception: sys.exit(1)
sys.exit(not eval(sys.argv[2], {"v": v, "json": json}))' "$1" "$2"; }

# ── the mirror: what GitHub would serve ─────────────────────────────────────
M="$T/mirror"
mkdir -p "$M/$OLD_TAG" "$M/$NEW_TAG" "$T/fake"
cp "$OLD_REL/install.sh" "$OLD_REL/worktrees-$TRIPLE" "$OLD_REL/worktrees-app-$TRIPLE.app.tar.gz" "$OLD_REL/checksums.txt" "$M/$OLD_TAG/"
cat > "$M/$OLD_TAG/latest.json" <<JSON
{"version": "${OLD_TAG#v}", "platforms": {"darwin-${TRIPLE%%-*}": {"url": "https://github.com/$REPO_SLUG/releases/download/$OLD_TAG/worktrees-app-$TRIPLE.app.tar.gz", "signature": "not checked here"}}}
JSON
CONF="$ROOT/app/src-tauri/tauri.conf.json"
PRODUCT="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["productName"])' "$CONF")"
NEW_IDENT="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["identifier"])' "$CONF")"
if [ -n "$NEW_REL" ]; then
MANIFEST=latest.json
cp "$NEW_REL"/* "$M/$NEW_TAG/"
else
sed "s/^SCRIPT_VERSION=.*/SCRIPT_VERSION=\"$NEW_TAG\"/" "$ROOT/install.sh" > "$M/$NEW_TAG/install.sh"
cp "$NEW_BIN" "$M/$NEW_TAG/riverpup-$TRIPLE"
mkdir -p "$T/bundle"
if [ -n "$NEW_APP" ]; then
  ditto "$NEW_APP" "$T/bundle/$PRODUCT.app"
else
  mkdir -p "$T/bundle/$PRODUCT.app/Contents/MacOS"
  printf '#!/bin/sh\nexit 0\n' > "$T/bundle/$PRODUCT.app/Contents/MacOS/app"
  cp "$NEW_BIN" "$T/bundle/$PRODUCT.app/Contents/MacOS/riverpup"
  chmod +x "$T/bundle/$PRODUCT.app/Contents/MacOS/"*
  plutil -create xml1 "$T/bundle/$PRODUCT.app/Contents/Info.plist"
  for kv in "CFBundleExecutable app" "CFBundleIdentifier $NEW_IDENT" "CFBundleName $PRODUCT" "CFBundleShortVersionString $NEW_VER"; do
    plutil -insert "${kv%% *}" -string "${kv#* }" "$T/bundle/$PRODUCT.app/Contents/Info.plist"
  done
fi
tar -czf "$M/$NEW_TAG/riverpup-app-$TRIPLE.app.tar.gz" -C "$T/bundle" "$PRODUCT.app"
# What release.yml does, by its own lines: the names decide whether the old
# app and an old installer can update at all.
WF="$ROOT/.github/workflows/release.yml"
if grep -q 'legacy-assets\.sh dist' "$WF"; then
  TMPDIR="$T" "$ROOT/app/scripts/legacy-assets.sh" "$M/$NEW_TAG" > "$T/legacy.out" || die "legacy-assets.sh failed"
  rm -f "$M/$NEW_TAG/"*.sha256
fi
( cd "$M/$NEW_TAG" && shasum -a 256 [rw]*-"$TRIPLE"* > checksums.txt )
MANIFEST=latest.json
cat > "$M/$NEW_TAG/$MANIFEST" <<JSON
{"version": "$NEW_VER", "platforms": {"darwin-${TRIPLE%%-*}": {"url": "https://github.com/$REPO_SLUG/releases/download/$NEW_TAG/riverpup-app-$TRIPLE.app.tar.gz", "signature": "not checked here"}}}
JSON
fi

# curl: the two GitHub hosts, from the mirror. A pattern in $T/curl.fail
# makes a matching address a 404. Anything else is refused and logged.
cat > "$T/fake/curl.py" <<'PY'
import json, os, shutil, sys
top, slug = os.environ["RPUPD_T"], "penard-monkey/worktrees"
latest = "v" + os.environ["NEW_VER"]
argv, url, out, fmt, head = sys.argv[1:], None, None, None, False
i = 0
while i < len(argv):
    a = argv[i]
    if a in ("-o", "-w", "--max-time", "--connect-timeout", "-H", "-A", "-X", "-d", "--retry"):
        if a == "-o": out = argv[i + 1]
        if a == "-w": fmt = argv[i + 1]
        i += 2; continue
    if a.startswith("-"):
        head = head or (not a.startswith("--") and "I" in a)
    else:
        url = a
    i += 1
def log(what):
    with open(top + "/curl.log", "a") as f: f.write("%s %s\n" % (what, url))
def fail():
    log("404"); sys.stderr.write("curl: (22) The requested URL returned error: 404\n"); sys.exit(22)
fails = open(top + "/curl.fail").read().split() if os.path.exists(top + "/curl.fail") else []
if any(p in (url or "") for p in fails): fail()
web, raw = "https://github.com/%s/" % slug, "https://raw.githubusercontent.com/%s/" % slug
src, eff = None, url
if url == web + "releases/latest": eff = web + "releases/tag/" + latest
elif url.startswith(web + "releases/tag/"):
    if not os.path.isdir(top + "/mirror/" + url.rsplit("/", 1)[1]): fail()
elif url.startswith(web + "releases/download/"): src = top + "/mirror/" + url[len(web + "releases/download/"):]
elif url.startswith(raw): src = top + "/mirror/" + url[len(raw):].replace("main/", latest + "/", 1)
elif url.startswith("https://api.github.com/repos/%s/releases" % slug):
    rows = [{"tag_name": t, "draft": False, "prerelease": False, "published_at": "2026-12-14T00:00:00Z",
             "assets": [{"name": n} for n in os.listdir(top + "/mirror/" + t)]} for t in sorted(os.listdir(top + "/mirror"), reverse=True)]
    src = top + "/api.json"
    json.dump(rows, open(src, "w"))
else:
    log("REFUSED"); sys.stderr.write("curl: (6) not in the mirror\n"); sys.exit(6)
if src and not os.path.isfile(src): fail()
log("200")
if src and not head:
    if out: shutil.copyfile(src, out)
    else:
        with open(src, "rb") as f: shutil.copyfileobj(f, sys.stdout.buffer)
        sys.stdout.flush()
if fmt: sys.stdout.write(fmt.replace("%{url_effective}", eff))
PY
printf '#!/bin/sh\nexec python3 -I "%s" "$@"\n' "$T/fake/curl.py" > "$T/fake/curl"
# The login shell worktrees probes for the CLI: this PATH, never /etc's.
cat > "$T/fake/sh" <<'SH'
#!/bin/sh
case "${1:-}" in -lc|-ic|-lic) shift; exec /bin/sh -c "$@" ;; esac
exec /bin/sh "$@"
SH
# claude: edits ~/.claude.json for `mcp`, and otherwise is an agent that runs
# until killed, after writing down how it was launched.
cat > "$T/fake/claude.py" <<'PY'
import json, os, sys
argv, home = sys.argv[1:], os.environ["HOME"]
if argv[:1] == ["--version"]:
    print("2.1.350 (Claude Code)"); sys.exit(0)
if "--help" in argv:   # a workspace chat looks for this flag first
    print("  --session-id <uuid>  Use a specific session ID"); sys.exit(0)
if argv[:1] == ["mcp"]:
    f = home + "/.claude.json"
    v = json.load(open(f)) if os.path.exists(f) else {}
    servers = v.setdefault("mcpServers", {})
    words = [a for a in argv if a not in ("-s", "user")]
    if words[1] == "add":
        cmd = argv[argv.index("--") + 1:]
        servers[words[2]] = {"type": "stdio", "command": cmd[0], "args": cmd[1:], "env": {}}
    elif words[1] == "remove":
        if servers.pop(words[2], None) is None: sys.exit(1)
    else: sys.exit(2)
    json.dump(v, open(f, "w"), indent=2); sys.exit(0)
with open(home + "/claude.launches", "a") as f:
    f.write(json.dumps({"argv": argv, "cwd": os.getcwd(), "dir": os.environ.get("CLAUDE_CONFIG_DIR")}) + "\n")
os.execvp("sleep", ["sleep", "100000"])
PY
printf '#!/bin/sh\nexec python3 -I "%s" "$@"\n' "$T/fake/claude.py" > "$T/fake/claude"
cat > "$T/fake/codex.py" <<'PY'
import os, sys
argv, f = sys.argv[1:], os.environ["HOME"] + "/.codex/config.toml"
if argv[:1] == ["--version"]:
    print("codex-cli 0.177.3"); sys.exit(0)
if argv[:2] != ["mcp", "add"]: sys.exit(2)
cmd = argv[argv.index("--") + 1:]
env = [argv[i + 1].split("=", 1) for i, a in enumerate(argv) if a == "--env"]
q = lambda s: '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'
os.makedirs(os.path.dirname(f), exist_ok=True)
with open(f, "a") as o:
    o.write("\n[mcp_servers.%s]\ncommand = %s\nargs = [%s]\n" % (argv[2], q(cmd[0]), ", ".join(map(q, cmd[1:]))))
    if env: o.write("\n[mcp_servers.%s.env]\n" % argv[2] + "".join("%s = %s\n" % (k, q(v)) for k, v in env))
PY
printf '#!/bin/sh\nexec python3 -I "%s" "$@"\n' "$T/fake/codex.py" > "$T/fake/codex"
# tailscale: one tailnet, and its `serve` mappings in ~/tailscale.json.
cat > "$T/fake/tailscale.py" <<'PY'
import fcntl, json, os, sys
argv, f = sys.argv[1:], os.environ["HOME"] + "/tailscale.json"
# The engine maps the web page and Remote MCP at the same moment: one at a time.
lock = open(f + ".lock", "w"); fcntl.flock(lock, fcntl.LOCK_EX)
maps = json.load(open(f)) if os.path.exists(f) else {}
name, me = "host.tail0.ts.net", "owner@example.invalid"
if argv[:1] == ["status"]:
    print(json.dumps({"BackendState": "Running", "CertDomains": [name],
        "Self": {"DNSName": name + ".", "TailscaleIPs": ["100.64.0.1"], "UserID": 1}, "User": {"1": {"LoginName": me}},
        "Peer": {"p": {"UserID": 1, "HostName": "laptop"}}}))
elif argv[:1] == ["whois"]:
    print(json.dumps({"UserProfile": {"LoginName": me}, "Node": {"Name": "laptop.tail0.ts.net."}}))
elif argv[:2] == ["serve", "status"]:
    print(json.dumps({"TCP": {p: {"HTTPS": True} for p in maps}, "Web": {name + ":" + p: {"Handlers": {"/": {"Proxy": t}}} for p, t in maps.items()}}))
elif argv[:1] in (["serve"], ["funnel"]):
    port = [a for a in argv if a.startswith("--https=")][0][8:]
    if argv[-1] == "off": maps.pop(port, None)
    else: maps[port] = argv[-1]
    json.dump(maps, open(f, "w"))
else: sys.exit(2)
PY
printf '#!/bin/sh\nexec python3 -I "%s" "$@"\n' "$T/fake/tailscale.py" > "$T/fake/tailscale"
# The web page's and a Claude app's side. `plant <app folder>`: what 0.63.0
# holds once both are set up. `passkey`: sign in as a browser does, through
# whatever Tailscale maps. `claude-app`: refresh its key, and call the server.
cat > "$T/fake/remote.py" <<'PY'
import base64, hashlib, http.client, json, os, socket, subprocess, sys, time, urllib.parse
O, name = os.environ["O"], "host.tail0.ts.net"
pem, held, count = O + "/passkey.pem", O + "/claude-app.token", O + "/passkey.count"
b64 = lambda b: base64.urlsafe_b64encode(b).rstrip(b"=").decode()
sha = lambda b: hashlib.sha256(b).digest()
cred, client = b"a passkey of the update check", "wtreg_" + "ab" * 16
def free():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close(); return p
def put(path, v):
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as f: json.dump(v, f, indent=2)
def post(https, path, body, kind, **more):
    to = json.load(open(os.environ["HOME"] + "/tailscale.json"))[str(https)]
    c = http.client.HTTPConnection(to.split("//")[1], timeout=10)
    c.request("POST", path, body, {"Host": name if https == 443 else "%s:%d" % (name, https), "Content-Type": kind, **more})
    r = c.getresponse(); t = r.read()
    if r.status != 200: sys.exit("%s: %d %s" % (path, r.status, t[:200]))
    return json.loads(t)
def plant(d):
    subprocess.run(["openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", pem], check=True)
    pub = subprocess.run(["openssl", "ec", "-in", pem, "-pubout", "-outform", "DER"], check=True, capture_output=True).stdout[-64:]
    cose = b"\xa5\x01\x02\x03\x26\x20\x01\x21\x58\x20" + pub[:32] + b"\x22\x58\x20" + pub[32:]
    web, mcp, now, token = free(), free(), int(time.time()), "a refresh token of the update check"
    put(d + "/serve-web.json", {"version": 1, "on": True, "port": web, "https_port": 8443, "login": "owner@example.invalid"})
    put(d + "/web-passkeys.json", {"version": 1, "passkeys": [{"id": "pk1", "credential": b64(cred), "public_key": b64(cose), "alg": -7,
        "sign_count": 1, "rp_id": name, "name": "laptop", "created_at": now}]})
    put(d + "/serve-mcp.json", {"version": 1, "on": True, "reach": "tailnet", "port": mcp, "https_port": 443})
    put(d + "/mcp-clients.json", {"version": 1, "clients": [{"id": "mcp-0123456789abcdef", "name": "Claude", "address": "client:mcp/claude",
        "grant": {"capabilities": ["read", "write"], "projects": "*"}, "removes": False, "passkey": "pk1", "client_id": client,
        "created_at": now, "approved_at": now, "last_used": now, "refresh": sha(token.encode()).hex()}]})
    put(os.environ["HOME"] + "/tailscale.json", {"8443": "http://127.0.0.1:%d" % web, "443": "http://127.0.0.1:%d" % mcp})
    open(held, "w").write(token); open(count, "w").write("1")
def passkey():
    origin = "https://%s:8443" % name
    ask = lambda op, v: post(8443, "/__worktrees/web/" + op, json.dumps(v), "application/json", Origin=origin, **{"X-Forwarded-For": "100.64.0.9"})
    q = ask("signin_begin", {})
    if q["rp_id"] != name or b64(cred) not in q["allow"]: sys.exit("the passkey is not offered: %s" % q)
    n = int(open(count).read()) + 1; open(count, "w").write(str(n))
    cd = json.dumps({"type": "webauthn.get", "challenge": q["challenge"], "origin": origin, "crossOrigin": False}).encode()
    ad = sha(name.encode()) + b"\x05" + n.to_bytes(4, "big")
    sig = subprocess.run(["openssl", "dgst", "-sha256", "-sign", pem], input=ad + sha(cd), check=True, capture_output=True).stdout
    a = ask("signin_finish", {"challenge_id": q["challenge_id"], "credential": b64(cred), "client_data_json": b64(cd), "authenticator_data": b64(ad), "signature": b64(sig)})
    if a.get("ok") is not True: sys.exit(str(a))
def claude_app():
    t = post(443, "/oauth/token", urllib.parse.urlencode({"grant_type": "refresh_token", "refresh_token": open(held).read(), "client_id": client}), "application/x-www-form-urlencoded")
    open(held, "w").write(t["refresh_token"])
    a = post(443, "/mcp", json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), "application/json", Authorization="Bearer " + t["access_token"])
    if not a["result"]["tools"]: sys.exit(str(a))
{"plant": lambda: plant(sys.argv[2]), "passkey": passkey, "claude-app": claude_app}[sys.argv[1]]()
PY
chmod +x "$T/fake/"*

# tauri-plugin-updater 2.10.1, updater.rs `install_inner` (macOS): unpack
# beside, without the archive's top folder; move the running bundle away;
# move the new one to the SAME path, whatever it is called.
cat > "$T/fake/swap.py" <<'PY'
import os, shutil, sys, tarfile, tempfile
tgz, app = sys.argv[1:]
new = tempfile.mkdtemp(prefix="tauri_updated_app", dir=os.environ["RPUPD_T"])
with tarfile.open(tgz) as t:
    for m in t.getmembers():
        rel = m.name.split("/", 1)[1] if "/" in m.name.strip("/") else ""
        if not rel: continue
        m.name = rel
        t.extract(m, new, filter="fully_trusted") if sys.version_info >= (3, 12) else t.extract(m, new)
old = tempfile.mkdtemp(prefix="tauri_current_app", dir=os.environ["RPUPD_T"])
os.rename(app, old + "/current_app")   # EACCES here is the admin prompt, refused
os.rename(new, app)
shutil.rmtree(old)
PY
# An MCP entry as a harness starts it: the reply's version and tool count.
cat > "$T/fake/mcp-probe.py" <<'PY'
import json, os, re, subprocess, sys
kind, home, cwd = sys.argv[1], os.environ["HOME"], sys.argv[2]
env = dict(os.environ)
if kind == "claude":
    e = json.load(open(home + "/.claude.json"))["mcpServers"]["worktrees"]
    cmd = [e["command"]] + e["args"]
else:
    t = open(home + "/.codex/config.toml").read().split("[mcp_servers.worktrees]", 1)[1]
    cmd = [json.loads(re.search(r"^command = (.*)$", t, re.M).group(1))] + json.loads(re.search(r"^args = (.*)$", t, re.M).group(1))
    env.update(re.findall(r'^([A-Z_]+) = "(.*)"$', t.split("[mcp_servers.worktrees.env]", 1)[1], re.M) if "worktrees.env]" in t else [])
rows = [{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"}, {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}]
p = subprocess.Popen(cmd, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
for r in rows: p.stdin.write(json.dumps(r) + "\n")
p.stdin.flush()
got = {}
for line in p.stdout:
    m = json.loads(line)
    if "id" in m: got[m["id"]] = m
    if 2 in got: break
p.kill()
print(got[1]["result"]["serverInfo"]["version"], len(got[2]["result"]["tools"]))
PY
# Every path under HOME that a running agent holds (its argv, and the files
# of the plugin folders its argv names) and that is no longer there.
cat > "$T/fake/dangling.py" <<'PY'
import json, os, re, sys
home, launch = os.environ["HOME"], json.loads(sys.argv[1])
text = " ".join(launch["argv"] + [launch.get("dir") or ""])
pat = re.compile(re.escape(home) + r"/[^\s\"'\\;|&)<>:,]+")
seen, gone = set(pat.findall(text)), []
if not seen: sys.exit("the launch names no path: nothing was checked")
for p in list(seen):
    for d, _, files in os.walk(p):
        for n in files:
            f = os.path.join(d, n)
            if os.path.getsize(f) < 1 << 20: seen.update(pat.findall(open(f, errors="replace").read()))
gone = sorted(p for p in seen if not os.path.exists(p))
if gone: print("\n".join(gone))
sys.exit(bool(gone))
PY

LAN="$(python3 -I - <<'PY' 2>/dev/null
import ipaddress, socket
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.connect(("192.0.2.1", 9))
ip = ipaddress.ip_address(s.getsockname()[0])
if ip.is_private and not ip.is_loopback: print(ip)
PY
)"

start_serve() {  # start_serve <bin> <log> [args…]; sets SERVE_PID
  local bin="$1" log="$2"; shift 2
  "$bin" serve "$@" > "$log" 2>&1 &
  SERVE_PID=$!
  PIDS="$PIDS $SERVE_PID"
}
alive() { kill -0 "$1" 2>/dev/null; }
stop_serve() { [ -n "$1" ] || return 0; kill -TERM "$1" 2>/dev/null; wait "$1" 2>/dev/null; }
answers() { "$1" serve call list_workspace > "$O/up" 2>&1 && has '"projects"' "$O/up"; }   # through serve.json, wherever <cli> looks for it
phone() { "$O/old-cli" remote call "$HOSTID" list_workspace --config-dir "$O/phone" --timeout 5 > "$O/phone.out" 2>&1 && has "$REPO" "$O/phone.out"; }
sidecar() { local f; for f in riverpup worktrees; do [ -x "$1/Contents/MacOS/$f" ] && { echo "$1/Contents/MacOS/$f"; return; }; done; }

# ── a Worktrees user's machine ──────────────────────────────────────────────
make_old() {  # make_old <scenario>
  SC="$1"
  echo; echo "# $SC: from Worktrees $OLD_VER"
  O="$T/$1"
  export HOME="$O/h" TMUX_TMPDIR="$O/t" TMPDIR="$O/tmp" SHELL="$T/fake/sh"
  mkdir -p "$HOME/.claude" "$HOME/Applications" "$TMUX_TMPDIR" "$TMPDIR" "$O/phone"
  export PATH="$T/fake:$HOME/.local/bin:$REAL_PATH"
  TMUXES="$TMUXES $TMUX_TMPDIR/tmux-$(id -u)/default"
  rm -f "$T/curl.fail"
  cd "$O" || die "cannot enter $O"
  git config --global user.email check@example.invalid
  git config --global user.name check
  git config --global init.defaultBranch main
  WT="$HOME/.local/bin/worktrees"; RP="$HOME/.local/bin/riverpup"
  if [ -n "$NEW_REL" ]; then RP="$WT"; fi
  APP="$HOME/Applications/worktrees.app"
  OLD_APP="$HOME/Library/Application Support/net.casadelvalle.worktrees"
  REPO="$O/repo"
  WORKTREES_INSTALL_VERSION="$OLD_TAG" WORKTREES_INSTALL_APP=1 bash "$M/$OLD_TAG/install.sh" > "$O/old-install.out" 2>&1
  # The paired phone, and the only CLI that can ask an old engine once the
  # CLI on PATH is newer: serve answers a CLI of its own version alone.
  cp "$WT" "$O/old-cli" 2>/dev/null
  if ! says "$WT" "$OLD_VER" || [ ! -d "$APP" ]; then bad "the old install"; tail -5 "$O/old-install.out"; return 1; fi
  git init -q "$REPO" && git -C "$REPO" commit -q --allow-empty -m init
  worktrees projects add "$REPO" > "$O/add.out" 2>&1
  worktrees mcp --install > "$O/mcp1.out" 2>&1
  worktrees mcp --install --ai codex > "$O/mcp2.out" 2>&1
  mkdir -p "$OLD_APP"
  if [ "$(command -v tailscale)" != "$T/fake/tailscale" ]; then die "a real tailscale would be asked"; fi
  O="$O" python3 -I "$T/fake/remote.py" plant "$OLD_APP" || { bad "0.63.0's files are planted"; return 1; }
  start_serve "$(sidecar "$APP")" "$O/old-serve.out" --config-dir "$OLD_APP" --owner app
  OLD_SERVE=$SERVE_PID
  wait_for 100 answers worktrees || { bad "the old app's engine starts"; cat "$O/old-serve.out"; return 1; }
  call() { worktrees serve call "$@" 2>&1; }
  call set_settings '{"settings":{"theme":"nord","rehearsal_mark":"kept"}}' > "$O/set.out"
  call save_profile '{"profile":{"id":"work","name":"Work"}}' > "$O/prof1.out"
  call set_project_profile "{\"repo\":\"$REPO\",\"id\":\"work\"}" > "$O/prof2.out"
  ( cd "$REPO" && worktrees new feat-live --ai claude --no-attach --brief "stay" ) > "$O/new.out" 2>&1
  wait_for 50 [ -s "$HOME/claude.launches" ]
  LAUNCH="$(head -1 "$HOME/claude.launches" 2>/dev/null)"
  PROFILE_DIR="$(python3 -I -c 'import json,sys; print(json.loads(sys.argv[1])["dir"] or "")' "$LAUNCH" 2>/dev/null)"
  if [ -n "$PROFILE_DIR" ]; then echo '{"login":"kept"}' > "$PROFILE_DIR/.credentials.json"; fi
  PANE="$(tmux list-panes -a -F '#{session_name} #{pane_pid}' 2>/dev/null | grep feat-live)"
  call workspace_create '{"name":"Team"}' > "$O/ws.out"
  WS="$(call list_workspace | python3 -I -c 'import re,sys; m=re.search(r"\b[0-7][0-9A-HJKMNP-TV-Z]{25}\b", sys.stdin.read()+open(sys.argv[1]).read()); print(m.group(0) if m else "")' "$O/ws.out")"
  call workspace_set_projects "{\"id\":\"$WS\",\"roots\":[\"$REPO\"]}" > "$O/ws2.out"
  call workspace_chat_start "{\"id\":\"$WS\"}" > "$O/chat.out"
  CHAT="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["chat"]["id"])' "$O/chat.out" 2>/dev/null)"
  HOSTID=""
  if [ -n "$LAN" ]; then
    worktrees serve remote on "$LAN" --advertise off > "$O/remote-on.out" 2>&1
    printf 'y\n' | worktrees serve pair --all-projects --preset observe > "$O/pair-host.out" 2>&1 &
    PIDS="$PIDS $!"
    if wait_for 100 has "worktrees-pair:v1" "$O/pair-host.out"; then
      "$O/old-cli" remote pair "$(grep -oE "worktrees-pair:v1[^ ']*" "$O/pair-host.out" | head -1)" --name phone --config-dir "$O/phone" > "$O/pair-dev.out" 2>&1 &
      PIDS="$PIDS $!"
      wait_for 150 has "Paired with" "$O/pair-dev.out"
    fi
    HOSTID="$("$O/old-cli" remote hosts --json --config-dir "$O/phone" 2>/dev/null | python3 -I -c 'import json,sys; h=json.load(sys.stdin)["hosts"]; print(h[0]["id"] if h else "")' 2>/dev/null)"
  fi
  # The install the checks below rest on: anything missing here would make
  # its check pass or fail for the wrong reason.
  local miss=""
  [ -n "$PROFILE_DIR" ] || miss="$miss profile"
  [ -n "$PANE" ] || miss="$miss lane"
  [ -n "$CHAT" ] || miss="$miss chat"
  [ -z "$LAN" ] || phone || miss="$miss device"
  grep -q '"worktrees"' "$HOME/.claude.json" || miss="$miss claude-mcp"
  grep -q 'mcp_servers.worktrees' "$HOME/.codex/config.toml" || miss="$miss codex-mcp"
  if [ -n "$miss" ]; then bad "the old install has everything (missing:$miss)"; return 1; fi
  ok "the old install: project, profile, live lane, chat, MCP entries, device"
}

# ── the ways to update ──────────────────────────────────────────────────────
app_download() {  # app_download [<tag>]: latest.json as install_app_version asks for it, then the bundle
  local tag="${1:-$NEW_TAG}"
  curl -fsSL -o "$O/manifest" "https://github.com/$REPO_SLUG/releases/download/$tag/latest.json" 2>/dev/null \
    && json "$O/manifest" 'v["version"] == "'"${tag#v}"'"' \
    && curl -fsSL -o "$O/app.tgz" "$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["platforms"][sys.argv[2]]["url"])' "$O/manifest" "darwin-${TRIPLE%%-*}")" 2>/dev/null
}
engine_update() { worktrees serve call update_cli "{\"tag\":\"$NEW_TAG\"}" > "$O/update_cli.out" 2>&1; json "$O/update_cli.out" 'v["ok"] is True'; }
app_swap() { python3 -I "$T/fake/swap.py" "$O/app.tgz" "$APP" > "$O/swap.out" 2>&1; }
rerun() { curl -fsSL "https://raw.githubusercontent.com/$REPO_SLUG/main/install.sh" | bash -s -- "$@" > "$O/rerun.out" 2>&1; }

# ── what must hold afterwards ───────────────────────────────────────────────
apps() { find "$HOME/Applications" -maxdepth 1 -name '*.app' | sort; }
one_app() { [ "$(apps | wc -l | tr -d ' ')" = 1 ]; }
app_is() { [ "$(plutil -extract CFBundleShortVersionString raw "$(apps | head -1)/Contents/Info.plist" 2>/dev/null)" = "$1" ]; }
same_agent() { [ "$(tmux list-panes -a -F '#{session_name} #{pane_pid}' 2>/dev/null | grep feat-live)" = "$PANE" ] && alive "${PANE##* }"; }
mcp_is() { [ "$(python3 -I "$T/fake/mcp-probe.py" "$1" "$REPO" 2>"$O/mcp-$1.err" | sed 's/ .*//')" = "$2" ]; }
lists() { "$1" projects ls --json 2>/dev/null | grep -qF "\"$REPO\""; }
profile_launch() {  # a new lane still launches Claude on the profile's own folder
  ( cd "$REPO" && "$1" new "$2" --ai claude --no-attach --force ) > "$O/new-$2.out" 2>&1
  wait_for 25 has "/$2\"" "$HOME/claude.launches" \
    && [ "$(python3 -I -c 'import json,sys; print([l["dir"] for l in map(json.loads, open(sys.argv[1])) if l["cwd"].endswith("/"+sys.argv[2])][-1])' "$HOME/claude.launches" "$2")" = "$PROFILE_DIR" ]
}
everything() {  # everything <cli> <its version> <what>
  local cli="$1" ver="$2" w="$3"
  check "$w: worktrees <cmd> still runs, at $ver" says "$WT" "$ver"
  check "$w: the project is listed" lists "$cli"
  check "$w: the profile's folder and login are where they were" has kept "$PROFILE_DIR/.credentials.json"
  check "$w: a new lane launches Claude on that folder" profile_launch "$cli" "feat-$(echo "$w" | tr -c 'a-z0-9\n' '-')"
  check "$w: Claude's MCP entry still starts, under its old name" mcp_is claude "$ver"
  check "$w: Codex's MCP entry still starts, under its old name" mcp_is codex "$ver"
  check "$w: the live lane's agent is untouched" same_agent
  check "$w: and no path it holds is gone" python3 -I "$T/fake/dangling.py" "$LAUNCH"
}
# An engine answers a CLI of its own version alone, so <cli>'s is the engine's.
has_web() { python3 -I -c 'import sys; sys.exit([int(x) for x in sys.argv[1].split(".")[:2]] < [0, 63])' "$("$1" --version | sed 's/.* //')"; }
status_says() { "$1" serve call "$2" 2>&1 | tr -d ' \n' > "$O/$2.out"; has "$3" "$O/$2.out"; }
remote_side() { O="$O" python3 -I "$T/fake/remote.py" "$1" >> "$O/remote-$1.out" 2>&1; }
engine_has_all() {  # engine_has_all <cli that finds it> <what>: with an engine running
  local cli="$1" w="$2"
  "$cli" serve call get_settings > "$O/settings.out" 2>&1
  check "$w: the settings are kept" has kept "$O/settings.out"
  "$cli" serve call workspace_chats "{\"id\":\"$WS\"}" > "$O/chats.out" 2>&1
  check "$w: the workspace chat is listed" has "$CHAT" "$O/chats.out"
  if has_web "$cli"; then
    check "$w: web access is on, at the same address" wait_for 50 status_says "$cli" web_status '"url":"https://host.tail0.ts.net:8443/"'
    check "$w: the passkey signs in" remote_side passkey
    check "$w: Remote MCP is on, at the same address" wait_for 50 status_says "$cli" remote_mcp_status '"url":"https://host.tail0.ts.net/mcp"'
    check "$w: the approved Claude app still gets in" remote_side claude-app
  fi
  if [ -n "$HOSTID" ]; then check "$w: the paired device reaches it" wait_for 25 phone; else skip "$w: the paired device: no private LAN address"; fi
}
relaunch() {  # the new bundle's engine, as the app starts it; sets NEW_SERVE
  NEW_SERVE=""
  app_is "$NEW_VER" || return   # no new app: the old one's engine must not answer for it
  start_serve "$(sidecar "$(apps | head -1)")" "$O/$1.out" --owner app
  NEW_SERVE=$SERVE_PID
}
go_back() {  # go_back app|hand: Settings → Updates → Install another version, or OLD_TAG's own installer
  if [ "$1" = app ]; then
    "$RP" serve call list_releases > "$O/releases.out" 2>&1
    check "going back: the new app lists $OLD_TAG" json "$O/releases.out" '"'"$OLD_TAG"'" in [r["tag"] for r in v]'
    check "going back: 1. the old app is downloaded" app_download "$OLD_TAG"
    "$RP" serve call update_cli "{\"tag\":\"$OLD_TAG\"}" > "$O/back.out" 2>&1
    check "going back: 2. update_cli succeeds, by the new engine's own word" json "$O/back.out" 'v["ok"] is True'
    check "going back: 3. the bundle is swapped" app_swap
    check "going back: 4. the app is $OLD_VER" app_is "$OLD_VER"
    stop_serve "$NEW_SERVE"
  else
    stop_serve "$NEW_SERVE"
    WORKTREES_INSTALL_VERSION="$OLD_TAG" WORKTREES_INSTALL_APP=1 bash "$M/$OLD_TAG/install.sh" > "$O/back.out" 2>&1
    check "going back: $OLD_TAG's installer runs" [ $? -eq 0 ]
  fi
  everything "$WT" "$OLD_VER" "back"
  start_serve "$APP/Contents/MacOS/worktrees" "$O/back-serve.out" --owner app
  check "back: the old app's engine starts" wait_for 60 answers worktrees
  engine_has_all worktrees "back"
  check "back: one app" one_app
  stop_serve "$SERVE_PID"
}

s_app() {
  make_old app || return
  worktrees serve call check_update > "$O/check.out" 2>&1
  check "the old app offers $NEW_TAG" json "$O/check.out" 'v["latest"] == "'"$NEW_TAG"'"'
  check "1. the app is downloaded" app_download
  check "2. update_cli succeeds, by the old engine's own word" engine_update
  check "3. the bundle is swapped" app_swap
  stop_serve "$OLD_SERVE"
  check "4. the path the old app relaunches holds the new app" eval 'app_is "$NEW_VER" && [ -x "$APP/Contents/MacOS/app" ]'
  check "one app is left, and it is $NEW_VER" eval 'one_app && app_is "$NEW_VER"'
  relaunch new-serve
  check "the new app's engine starts" wait_for 60 answers "$RP"
  everything "$RP" "$NEW_VER" "after"
  engine_has_all "$RP" "after"
  go_back app
}
s_cli() {
  make_old cli || return
  check "the installer runs again" rerun
  check "and riverpup is there too" says "$RP" "$NEW_VER"
  everything "$RP" "$NEW_VER" "after"
  check "the old app still runs" alive "$OLD_SERVE"
  engine_has_all "$O/old-cli" "the old app"
  stop_serve "$OLD_SERVE"
  start_serve "$APP/Contents/MacOS/worktrees" "$O/old-serve-2.out" --config-dir "$OLD_APP" --owner app
  check "and starts again on the same data" wait_for 60 answers "$O/old-cli"
  engine_has_all "$O/old-cli" "the old app, reopened"
  # Both on one machine, taking turns on one settings file. A window of
  # Riverpup's open all the while still holds the file as it was.
  "$O/old-cli" serve call set_settings '{"settings":{"theme":"nord","rehearsal_mark":"kept","by":"worktrees"}}' > "$O/turn-1.out" 2>&1
  stop_serve "$SERVE_PID"
  start_serve "$RP" "$O/turn-serve.out"
  check "then Riverpup's engine starts on the same data" wait_for 60 answers "$RP"
  "$RP" serve call set_settings '{"settings":{"theme":"latte"},"was":{"theme":"nord","rehearsal_mark":"kept"}}' > "$O/turn-2.out" 2>&1
  check "a save made before the old app's own is refused" has settings-changed "$O/turn-2.out"
  "$RP" serve call get_settings > "$O/turn-3.out" 2>&1
  check "and the old app's is whole" json "$O/turn-3.out" 'v == {"theme":"nord","rehearsal_mark":"kept","by":"worktrees"}'
  "$RP" serve call set_settings '{"settings":{"theme":"latte","rehearsal_mark":"kept","by":"riverpup"},"was":{"theme":"nord","rehearsal_mark":"kept","by":"worktrees"}}' > "$O/turn-4.out" 2>&1
  stop_serve "$SERVE_PID"
  start_serve "$APP/Contents/MacOS/worktrees" "$O/old-serve-3.out" --config-dir "$OLD_APP" --owner app
  wait_for 60 answers "$O/old-cli"
  "$O/old-cli" serve call get_settings > "$O/turn-5.out" 2>&1
  check "one made over it is kept, and the old app reads it" json "$O/turn-5.out" 'v == {"theme":"latte","rehearsal_mark":"kept","by":"riverpup"}'
  stop_serve "$SERVE_PID"
  check "running it a second time is fine" rerun
}
s_both() {
  make_old both || return
  stop_serve "$OLD_SERVE"
  check "the installer runs again, --with-app" rerun --with-app
  check "one app is left, and it is $NEW_VER" eval 'one_app && app_is "$NEW_VER"'
  check "at the path the Dock and Login Items open" [ "$(apps)" = "$APP" ]
  relaunch new-serve
  check "the new app's engine starts" wait_for 60 answers "$RP"
  everything "$RP" "$NEW_VER" "after"
  engine_has_all "$RP" "after"
  go_back hand
}
s_fault_download() {
  make_old fault-download || return
  echo "-app-$TRIPLE" > "$T/curl.fail"
  check "the app download fails" eval '! app_download'
  everything "$WT" "$OLD_VER" "nothing changed"
  engine_has_all worktrees "nothing changed"
  stop_serve "$OLD_SERVE"
}
s_fault_installer() {
  make_old fault-installer || return
  cp "$M/$NEW_TAG/checksums.txt" "$O/sums"
  sed 's/^......../00000000/' "$O/sums" > "$M/$NEW_TAG/checksums.txt"
  check "update_cli fails" eval '! engine_update'
  # The one failure this scenario broke, not some other refusal.
  check "because the checksum does not match" has "checksum verification FAILED" "$O/update_cli.out"
  cp "$O/sums" "$M/$NEW_TAG/checksums.txt"
  everything "$WT" "$OLD_VER" "nothing changed"
  engine_has_all worktrees "nothing changed"
  stop_serve "$OLD_SERVE"
}
s_fault_swap() {
  make_old fault-swap || return
  check "the app is downloaded" app_download
  check "update_cli succeeds" engine_update
  chmod 0555 "$HOME/Applications"
  check "the swap fails" eval '! app_swap'
  chmod 0755 "$HOME/Applications"
  check "the old app is whole" eval 'one_app && app_is "$OLD_VER"'
  everything "$RP" "$NEW_VER" "new CLI, old app"
  engine_has_all "$O/old-cli" "new CLI, old app"
  stop_serve "$OLD_SERVE"
}
s_fault_move() {
  make_old fault-move || return
  check "update_cli succeeds" engine_update
  stop_serve "$OLD_SERVE"
  # No folder in these can be renamed or made; files in them still can.
  chmod 0555 "$HOME/.config" "$HOME/.cache" "$HOME/Library/Application Support" "$HOME/.local/share"
  start_serve "$RP" "$O/new-serve.out"
  NEW_SERVE=$SERVE_PID
  check "Riverpup's engine starts on the folders where they are" wait_for 60 answers "$RP"
  everything "$RP" "$NEW_VER" "unmoved"
  engine_has_all "$RP" "unmoved"
  stop_serve "$NEW_SERVE"
  chmod 0755 "$HOME/.config" "$HOME/.cache" "$HOME/Library/Application Support" "$HOME/.local/share"
}
s_fault_serve() {
  make_old fault-serve || return
  check "update_cli succeeds" engine_update
  # The old engine is still up: Riverpup's CLI works beside it, a second
  # engine does not run, and once the old one ends the new one takes over.
  everything "$RP" "$NEW_VER" "beside the old engine"
  start_serve "$RP" "$O/second.out"
  sleep 3
  check "two engines never run at once" eval '! { alive "$OLD_SERVE" && alive "$SERVE_PID"; }'
  stop_serve "$SERVE_PID"
  stop_serve "$OLD_SERVE"
  start_serve "$RP" "$O/new-serve.out"
  NEW_SERVE=$SERVE_PID
  check "the new engine starts once it is gone" wait_for 60 answers "$RP"
  engine_has_all "$RP" "after"
  stop_serve "$NEW_SERVE"
}

echo "from Worktrees $OLD_VER to Riverpup $NEW_VER   app: ${NEW_APP:-a skeleton bundle}   manifest: $MANIFEST"
for s in $ONLY; do
  case " $ALL " in *" $s "*) ;; *) die "no scenario '$s' (one of: $ALL)" ;; esac
  "s_$(echo "$s" | tr - _)"
done
echo
SC=all
check "both apps verify updates with one public key" [ "$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["plugins"]["updater"]["pubkey"])' "$CONF")" = "$(git -C "$ROOT" show "${OLD_REF:-$OLD_TAG}:app/src-tauri/tauri.conf.json" 2>/dev/null | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["plugins"]["updater"]["pubkey"])' 2>/dev/null)" ]
echo "addresses asked for that the mirror does not have:"
grep -v '^200' "$T/curl.log" | sort | uniq -c
echo
echo "passed $PASS, failed $FAIL${SKIPPED:+, not checked $SKIPPED}"
if [ -z "$LAN" ]; then
  # Said as a warning on GitHub, where a log nobody opens says nothing.
  echo "${GITHUB_ACTIONS:+::warning::}NOT CHECKED: a device paired with the old install reaching the new one. This machine has no private LAN address to pair on; it runs on one that has (make update-check)."
fi
[ "$PASS" -gt 0 ] && [ "$FAIL" -eq 0 ]
