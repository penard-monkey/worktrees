//! `worktrees` CLI — thin front-end over worktrees-core.
//!
//! Increment 1: `--version`/help + the read path (`ls`, `ls --json`), gated by
//! the bats suite via the bash shim. Write ops (new/switch/…) land Increment 2.
//! See MIGRATION.md.

use worktrees_core::ops;
use worktrees_core::render::error_line;
use worktrees_core::{CliUi, Project};

mod mcp;
mod remote;
mod serve;
mod stale;
mod workspaces;

const USAGE: &str = "\
riverpup — a den is a git worktree with its own tmux session. A worker runs one brief in a den.
`worktrees` is the same program under its old name, and still works.

  riverpup new <branch> [base]          create a den (one AI pane)
                                        (--spare: + a shell pane, which runs the detected install)
                                        (--brief <text> | --brief-file <file>|-: the agent's brief, in .planning/brief.md)
  riverpup co   <branch>                checkout a REMOTE branch (fetch if needed)
  riverpup switch [<worktree>] <branch> [base]    move a den to another branch
  riverpup open <name> [--ai claude|codex|pi|kimi]   open or switch the active agent
                                        (--model <m>: pi takes backend/id, kimi an alias; --force: launch despite an advisory refusal)
                                        (--spare: + a shell pane beside the agent)
                                        (--brief[-file] <file>|-: re-brief — rewrite .planning/brief.md and start the
                                        agent on it, even where it has run; refused while its session runs)
  riverpup close <name> [name...]       end the tmux session (worktree stays; also: main)
                                        (-y to kill an adopted session; --session <s> binds that answer)
                                        (names what the den left running; --kill-leftovers stops exactly those)
  riverpup ls [--json]                  list worktrees + state (--json = machine-readable)
  riverpup rm <name> [name...]          tear one (or more) down (its nests move up one level)
                                        (names what was left running; --kill-leftovers stops exactly those)
  riverpup place under <name> <target|--top|--reset>   draw a den under another den, at the
                                        top level, or back under its starter (display only; not from a worker)
  riverpup relink [<name>|--all]        re-apply .worktrees.toml's files (--force to overwrite)
  riverpup provision [<name>|--all]     allocate a port slot + write .worktree.env (--reallocate)
  riverpup doctor [<name>]              report file drift, declared and un- (--json --strict --config-only);
                                        with a name, also what runs from it outside its session
  riverpup doctor --pi                  which pi, on which node; each pi model and why it can't run (--json)
  riverpup doctor --kimi                which kimi; trust, MCP, its models, the last brief opener (--json)
  riverpup doctor --codex               Codex folder trust: each allowed repo, and whether a launch here is trusted (--json)
  riverpup trust pi|kimi|codex [<repo>] [--revoke]   let a repo's own pi resources load / start kimi and Codex workers trusted
  riverpup status <name>                health verdict for one den (--json)
  riverpup wait <name> [--until idle|message] [--timeout <secs>]   block until its agent stops working
                                        (idle, the default) or an unread message from it reaches this den;
                                        no --timeout waits until then. Exit 0 met, 75 timeout, 2 refused
  riverpup du [<name>] [--json]         disk used by each den: what only it holds, what it shares
  riverpup show <file>[:line] [--line N]   ask the riverpup app to open a file (at a line)
  riverpup guide [--status] [--json]    what agents are told about dens (--rules: the one-line rule;
                                        --default: the shipped skill, ignoring your edit;
                                        --close-out: the close-out skill `rules apply` writes)
  riverpup plan [resolve] [--json]      how this den's plan resolves (owned planning; --json stamps the version)
  riverpup plan default [unset|full|off]   your default for owned planning, every project
  riverpup plan level [inherit|off|full|show <path> [--scope place|main]]   this project's planning
  riverpup plan hook session|prompt     Claude's plan hook (prints nothing unless planning is full)
  riverpup agent-setup [status|fix|link-skills]   CLAUDE.md/AGENTS.md + skills for every agent (--json;
                                        fix commits locally and opens a review den, --push
                                        pushes and opens the PR)
  riverpup rules [status|diff|apply]    the riverpup way of working, written into this repo: a managed
                                        AGENTS.md block + the close-out skill (apply: --push, --force;
                                        --review starts the review worker)
  riverpup rules review|land|abandon    the agent-instructions branch: open its review den, apply it
                                        (merge, or push + PR), or delete it (abandon needs --yes)
  riverpup init                         suggest a .worktrees.toml for this repo (--print, -y)
  riverpup init --diff                  print the [[file]] entries the config is MISSING
  riverpup skills [list|show|add|rm]    manage AI-profile skills (user-global, no repo needed)
  riverpup projects [ls|add|rm|rename|private]   the registered projects (user-global, no repo needed)
  riverpup workspaces [ls [--json]|create|rename|add|rm-project]   named workspaces and their projects
                                        (create <name>; rename <old> <new>; add/rm-project <workspace> <project>)
  riverpup digest [--json] [--since <epoch>] [--limit <n>]   where you left off: the dens that want you,
                                        every project, ranked (reads only; no repo needed)
  riverpup clone <url> [--into <dir>] [--name <folder>]   clone a repo and register it (no repo needed)
  riverpup sync push|pull [name]        courier-sync this project to/from an SSD hub (rsync)
  riverpup sync status                  hub + project sync state (--json; no repo needed)
  riverpup sync hubs [--choose NAME]    list hub volumes (kind, chosen); choose the hub
  riverpup run --slot <name> -- <cmd>   run a heavy job (gate, build, full tests) in one of N
                                        machine-wide slots; waits while all are held (--slots N --timeout S);
                                        the job is a process group: signals reach all of it
  riverpup slots [--json]               each slot's capacity and where it comes from, who holds
                                        and who waits (no repo needed)
  riverpup slots set <name> <N>         set [slots] <name> in your config.toml (name may be default)
  riverpup slots unset <name>           remove it: the slot falls back to default, else the machine's
  riverpup serve [--config-dir D] [--port N] [--allow-origin O]   the engine behind a loopback
                                        WebSocket, one per machine; writes <config-dir>/serve.json
                                        (--owner app: the desktop app started it and stops it on quit)
  riverpup remote pair|hosts|call|forget   this machine as a paired device of another host's serve
                                        (pair <link>; call <host> <cmd> [json-args]; no repo needed)
  riverpup mcp [--mutations]            MCP server over stdio (for an AI session; not interactive)
                                        (--cross-project off|read|full: narrow the user's cross_project, never widen)
  riverpup mcp --status [--json] [--ai codex|pi|kimi]   check Claude, Codex, pi or kimi MCP setup (no repo needed)
  riverpup mcp --migrate --ai codex [--json] [--apply <name>…] copy Claude user servers
  riverpup mcp --install [--read-only] [--ai codex|pi|kimi] connect tools to Claude, Codex, pi or kimi (--uninstall removes)
  riverpup -V | --version               print version   (also: help / -h)
  riverpup                              (no args) -> ls";

fn main() {
    std::process::exit(run());
}

/// `worktrees digest`: serve's `digest` row, answered in this process
/// (`worktrees_api::digest::answer`). Plain output is one line per row; the
/// pull-request reason needs serve's cache, which this process does not have.
fn cmd_digest(args: &[String]) -> i32 {
    let (mut json, mut since, mut limit) = (false, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (a.as_str(), None),
        };
        let mut value = |name: &str| -> Result<i64, String> {
            let v = inline.clone().or_else(|| it.next().cloned()).ok_or_else(|| format!("{name} needs a number"))?;
            v.parse::<i64>().ok().filter(|n| *n >= 0).ok_or_else(|| format!("{name} needs a number, not {v:?}"))
        };
        let got = match flag {
            "--json" if inline.is_none() => {
                json = true;
                Ok(())
            }
            "--since" => value("--since").map(|n| since = Some(n)),
            "--limit" => value("--limit").map(|n| limit = Some(n.min(i64::from(u32::MAX)) as u32)),
            _ => Err(format!("unknown argument {a:?} (digest takes --json, --since <epoch>, --limit <n>)")),
        };
        if let Err(e) = got {
            eprintln!("{}", error_line(&e));
            return 2;
        }
    }
    match worktrees_api::digest::answer(worktrees_core::sysclock::now_epoch(), since, limit, None) {
        Ok(a) if json => {
            println!("{}", serde_json::to_string(&a).unwrap_or_default());
            0
        }
        Ok(a) => {
            for r in &a.rows {
                println!("{}:{}  {}", r.project, r.slug, r.line);
            }
            let left = a.left_out;
            if left.private + left.unreadable > 0 {
                eprintln!("left out: {} private, {} unreadable", left.private, left.unreadable);
            }
            0
        }
        Err(e) => {
            eprintln!("{}", error_line(&e));
            1
        }
    }
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // The user's config and cache folders take their Riverpup names, with a
    // link left at the old ones, before anything reads them
    // (`worktrees_core::userdirs`). Not for help or version: those are probes
    // an older app and the build scripts run under the user's own HOME.
    // A move is said once, to a person at a terminal; a server or a script
    // reading stderr gets nothing new (serve logs the lines instead).
    if !matches!(args.first().map(String::as_str), Some("-h" | "--help" | "help" | "-V" | "--version")) {
        let moved = worktrees_core::userdirs::adopt_legacy();
        if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
            for m in moved.iter().filter(|m| m.moved) {
                eprintln!("riverpup: {}", m.line);
            }
        }
    }

    // help/version work anywhere — handled BEFORE the git guard (like bash).
    match args.first().map(String::as_str) {
        Some("-h") | Some("--help") | Some("help") => {
            println!("{USAGE}");
            return 0;
        }
        Some("-V") | Some("--version") => {
            println!("riverpup {}", stale::version());
            return 0;
        }
        // The skill store is USER-GLOBAL, so managing it must not require
        // standing in a git repo — handled here, ahead of the guards below.
        Some("skills") => {
            let mut ui = CliUi;
            return worktrees_core::skillstore::cmd_skills(&mut ui, args.get(1..).unwrap_or(&[]));
        }
        // Every registered project, like `projects`: no repository needed.
        Some("digest") => return cmd_digest(args.get(1..).unwrap_or(&[])),
        // The project registry is user-global too (`~/.config/riverpup`).
        Some("projects") => {
            let mut ui = CliUi;
            return worktrees_core::registry::cmd_projects(&mut ui, args.get(1..).unwrap_or(&[]));
        }
        Some("workspaces") => {
            let mut ui = CliUi;
            return workspaces::cmd_workspaces(&mut ui, args.get(1..).unwrap_or(&[]));
        }
        // Ahead of the guards for the same reason: the repository does not
        // exist on this machine until the clone has made it.
        Some("clone") => {
            let mut ui = CliUi;
            return worktrees_core::clone::cmd_clone(&mut ui, args.get(1..).unwrap_or(&[]));
        }
        // Agent guidance: `guide` prints what agents are told and is about this
        // machine, not the cwd; `guard` is Claude's PreToolUse hook, which must
        // answer (allow) even where there is no repository at all.
        Some("guide") => return worktrees_core::guidance::cmd_guide(args.get(1..).unwrap_or(&[])),
        Some("guard") => return worktrees_core::guidance::cmd_guard(args.get(1..).unwrap_or(&[])),
        // Claude's PermissionRequest and SessionEnd hooks from the prompt
        // plugin (`pending`): from anywhere, silent, and always 0.
        Some("agent-hook") => return worktrees_core::pending::cmd_agent_hook(args.get(1..).unwrap_or(&[])),
        // Owned planning. Ahead of the guards for `guard`'s reason: `plan hook`
        // is Claude's SessionStart/UserPromptSubmit hook and must answer (with
        // nothing) from anywhere; the other verbs find their repo themselves.
        // Machine-wide, not about the cwd's repo: a gate may run anywhere, and
        // the slots span every project (`slots.rs`).
        Some("run") => return worktrees_core::slots::cmd_run(args.get(1..).unwrap_or(&[])),
        // Internal: `run`'s guard, which ends the job if `run` dies (slots.rs).
        Some("run-guard") => return worktrees_core::slots::cmd_run_guard(args.get(1..).unwrap_or(&[])),
        // Started by a kimi lane's own pane (`ops::deferred_opener`); needs no repo.
        Some("kimi-opener") => return worktrees_core::kimi::cmd_opener(args.get(1..).unwrap_or(&[])),
        // A Codex lane's pane runs its private app-server and `--remote`
        // terminal through this (`codexlane`); needs no repo.
        Some("codex-lane") => return worktrees_core::codexlane::cmd_lane(args.get(1..).unwrap_or(&[])),
        Some("slots") => return worktrees_core::slots::cmd_slots(args.get(1..).unwrap_or(&[])),
        Some("plan") => return worktrees_core::plancmd::cmd_plan(args.get(1..).unwrap_or(&[])),
        // Also ahead of the guards: a `pull` that ADOPTS a project, and a
        // hub-level `status`, both run on a machine that does not have the repo
        // yet — there is no git worktree to stand in.
        Some("sync") => {
            let mut ui = CliUi;
            return worktrees_core::sync::cmd_sync(&mut ui, args.get(1..).unwrap_or(&[]));
        }
        // ALL of `mcp` runs ahead of the git guard, and both halves need it for
        // the same reason: neither is a question about the repository you are
        // standing in.
        //
        // The setup verbs are about THIS MACHINE's claude — asking whether the
        // server is wired up from a directory that is not a checkout is the
        // normal case, and the guard would answer "not a git repository", which
        // reads as a verdict on the MCP setup rather than on the cwd.
        //
        // The SERVER needs it because it is installed at user scope: claude
        // launches it for every session, including the ones started outside a
        // repo, and the guard's exit 1 is what those sessions displayed as
        // "✘ Failed to connect: CONNECTION_CLOSED". It now serves with no tools
        // (see `Server::project`), which it cannot do if it never starts.
        //
        // The repo, when there is one, is still resolved — `cmd_mcp` pins its
        // own project from CLAUDE_PROJECT_DIR/cwd, and the setup verbs take it
        // so the local/project scopes can be consulted.
        // The engine process. Ahead of the guard because it is about the
        // MACHINE, not the cwd: it serves every registered project, and the
        // desktop app will start it from wherever it happens to be.
        Some("serve") => return serve::cmd_serve(args.get(1..).unwrap_or(&[])),
        // This machine as another host's paired device; needs no repository.
        Some("remote") => return remote::cmd_remote(args.get(1..).unwrap_or(&[])),
        Some("mcp") => {
            let rest = args.get(1..).unwrap_or(&[]);
            return match mcp::setup_verb(rest) {
                Some(verb) => {
                    let repo = std::env::current_dir()
                        .ok()
                        .and_then(|d| Project::discover(&d).ok())
                        .map(|p| p.main_root);
                    mcp::cmd_mcp_setup(verb, repo.as_deref(), rest)
                }
                // Not routed through `ui`: this speaks JSON-RPC on stdout, and
                // anything else written there corrupts the transport.
                None => mcp::cmd_mcp(rest),
            };
        }
        _ => {}
    }

    // git guards run for every other command (incl. no-args -> ls).
    let cwd = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{}", error_line(&e.to_string()));
            return 1;
        }
    };
    let project = match Project::discover(&cwd) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{}", error_line(&e.msg));
            return e.code;
        }
    };

    let sub = args.first().map(String::as_str).unwrap_or("ls");
    let rest = args.get(1..).unwrap_or(&[]);

    // ONE choke point for the hub-copy guard, ahead of the dispatch that would
    // otherwise carry it into eight cmd_* functions. A tree that arrived on a
    // sync hub is another machine's mirror: its `.git` registers worktrees at
    // paths that exist only there, so a prune here can unregister the wrong
    // repo's worktrees. The read-only commands are deliberately absent from the
    // list — `ls`, `doctor` and `sync status` are how you find out what this
    // tree is, and `doctor` is where the finding is reported.
    const MUTATING: &[&str] = &[
        "new", "create", "co", "checkout", "switch", "sw", "branch", "open", "reopen", "attach",
        "a", "close", "rm", "remove", "delete", "relink", "provision", "init", "place", "den",
    ];
    if MUTATING.contains(&sub) {
        if let Some(msg) =
            worktrees_core::sync::hub_copy_refusal(std::path::Path::new(&project.main_root))
        {
            eprintln!("{}", error_line(&msg));
            return 1;
        }
    }

    let mut ui = CliUi;
    match sub {
        "ls" | "list" => {
            let json = rest.iter().any(|a| a == "--json")
                || worktrees_core::envname::var("RIVERPUP_JSON").ok().as_deref() == Some("1");
            if json {
                print!("{}", project.ls_json());
            } else {
                print!("{}", project.ls_human());
            }
            0
        }
        "new" | "create" | "co" | "checkout" => ops::cmd_new(&project, &mut ui, rest),
        "switch" | "sw" | "branch" => ops::cmd_switch(&project, &mut ui, rest),
        "open" | "reopen" | "attach" | "a" => ops::cmd_open(&project, &mut ui, rest),
        "close" => ops::cmd_close(&project, &mut ui, rest),
        "rm" | "remove" | "delete" => ops::cmd_rm(&project, &mut ui, rest),
        // `den` is the terminology proposal's word, accepted and not yet in
        // the help (proposals/riverpup-internal-rename.md §3.6).
        "place" | "den" => ops::cmd_place(&project, &mut ui, rest),
        "relink" => ops::cmd_relink(&project, &mut ui, rest),
        "provision" => ops::cmd_provision(&project, &mut ui, rest),
        "doctor" => ops::cmd_doctor(&project, &mut ui, rest),
        // Read-only, so deliberately absent from MUTATING above — a health
        // verdict is part of finding out what a tree is, like `ls` and `doctor`.
        "status" => ops::cmd_status(&project, &mut ui, rest),
        // Read-only: it reads activity and the message log, marks nothing
        // read, and works on a hub copy like `status`.
        "wait" => worktrees_core::waitfor::cmd_wait(&project, rest),
        // Read-only: it walks the places and writes nothing.
        "du" => worktrees_core::diskusage::cmd_du(&project, &mut ui, rest),
        // Read-only in the same sense as `status`: it writes a request into
        // `~/.cache/riverpup/inbox` and touches nothing in the repo, so it is
        // deliberately absent from MUTATING.
        "show" => worktrees_core::inbox::cmd_show(&project, &mut ui, rest),
        "init" => ops::cmd_init(&project, &mut ui, rest),
        // Not in MUTATING: `status` is read-only and must work on a hub copy.
        // `fix` commits (and with --push pushes), and `agentfiles::prepare`
        // refuses a hub copy itself — the app calls it in-process, past this
        // dispatch.
        "agent-setup" => worktrees_core::agentfiles::cmd_agent_setup(&project, &mut ui, rest),
        // Same shape as `agent-setup`: `apply` goes through the same guard.
        "rules" => worktrees_core::rules::cmd_rules(&project, &mut ui, rest),
        // Not in MUTATING: it writes the USER's config.toml, never the repo —
        // and it is the user's act by construction (the MCP server has no path
        // to it).
        "trust" => worktrees_core::trust::cmd_trust(&project, &mut ui, rest),
        other => {
            eprintln!("{}", error_line(&format!("Unknown command: {other}")));
            println!();
            println!("{USAGE}");
            1
        }
    }
}
