# Profiles, guidance and policy: one model

Status: proposal, 2026-12-23. Nothing here is built. Every choice marked
**David's decision** is open; the recommendation is one option among them.

## 1. Why this exists

Three features answer the question "what is an agent I launch told, given and
allowed", and they grew apart:

- **AI profiles** (v0.18, `profile.rs`): a named Claude setup. Rules text,
  model, skills, MCP servers, and a sign-in of its own.
- **Agent guidance** (`guidance.rs`, `rules.rs`): what worktrees itself tells
  every agent. The always-on rule, the `worktrees` skill (which the user can
  edit), the managed block in a repo's `AGENTS.md`, the close-out skill.
- **Agent policy** (`hostpolicy.rs`, `policy_presets.rs`, `guard.rs`,
  `trust.rs`): what agents may do. Permissions per harness, trust and
  allowances, cross-project reach, the limits, and three presets over them.

David's two observations: default guidance might itself be a shipped profile
the user can change, copy or delete; and policy "kind of took over for the
profile idea". This document maps what each one holds today, shows where they
overlap, and offers three ways to make them one model.

## 2. What exists today

### 2.1 What each one holds

| | AI profile | Guidance | Policy |
|---|---|---|---|
| Unit | Many, named, user-made | One, shipped; one user edit of the skill | One set of values per host; three presets |
| Stored | `profiles.json` + a directory per profile (`CLAUDE_CONFIG_DIR`) | `agent-guidance.json`, `guidance/SKILL.md` + its base, the repo's `AGENTS.md` block | `host-policy.json`, user `config.toml` (`[limits]`, `[slots]`, `[trust]`), `agent-guidance.json` (`guard`) |
| Harnesses | Claude only | Claude, Codex, pi, kimi | Each value names its harness; limits cover all |
| Applies per | Project (assignment), else a default, else none; `$WORKTREES_PROFILE` over all | Every managed repo, or off | The host; trust and allowances per repo |
| Who may set it | Console (`save_profile` is `HostConsole`) | Console | Console; trust and allowances `HostConsole` and `USER_ONLY_KEYS` |
| Shipped default | None: no profile means the user's own `~/.claude` | Yes, versioned (`guidance::VERSION`), with a three-way merge for an edited skill | Yes: Balanced is exactly the defaults |
| Surfaces | App only (no CLI, no MCP tool) | App, `worktrees guide`, `worktrees rules` | App, `config.toml`, `worktrees trust`, `worktrees slots` |

### 2.2 What a profile controls, field by field

| Profile field | What it does | Same thing elsewhere |
|---|---|---|
| `rules` | Appended to Claude's system prompt | Guidance's rule and skill are also instructions, delivered by a plugin beside it |
| `model` | Claude's model for the launch | Settings → Agents holds a default provider and model per harness; a launch's `model` argument |
| `skills`, `inherit_global_skills` | Which skills Claude sees | Guidance's `worktrees` skill rides in separately, whatever the profile says |
| `mcp_servers`, `inherit_global_mcp` | Which MCP servers Claude gets | Settings → Claude/Codex/pi/kimi each install the worktrees server |
| `worktrees_mcp`, `worktrees_mcp_mutations` | Whether the lane may read or change places | **Policy in all but name**: it decides what the agent may do |
| `cross_project` (narrow only) | Reach into other projects | **Policy**: host `cross_project` is the same value; the profile can only narrow it |
| Sign-in (the directory) | A separate Claude account | Nothing else has this |

### 2.3 What policy controls

| Policy value | Home | In a preset |
|---|---|---|
| Codex permissions (ask / auto-review / full) | `host-policy.json` | yes |
| Kimi permissions | `host-policy.json` | yes |
| pi project trust (never / ask) | `host-policy.json` | yes |
| (main) branching guard | `agent-guidance.json` | yes |
| Cross-project reach (off / read / full) | user config | yes |
| Plan gate and weekly threshold | user config | yes |
| Live-agent cap, per-provider caps, memory floor | `config.toml` `[limits]` | cap only |
| Heavy-job slots | `config.toml` `[slots]` | no (machine-derived) |
| Codex folder trust, pi and kimi allowed repos | `config.toml` `[trust]`, per repo | no (per repo, additive) |

### 2.4 Where they overlap, and where policy replaced profiles

1. **A profile was the first answer to "a restricted agent".** A read-only
   worktrees MCP server, no global MCP servers, a narrow cross-project reach:
   those are restrictions, and for Claude they still live in the profile.
   Policy later answered the same question for the whole host and for every
   harness, with presets as the one-word form. A user who wants "cautious
   agents" today goes to Policy, not to a profile. That is the takeover.
2. **Presets are profiles of policy.** Cautious, Balanced and Autonomous are
   named, shipped sets of values that the user applies. They cannot be
   copied, renamed or made, and applying one is a one-time write, not a
   binding: nothing records "this host is on Cautious" except that the values
   still match.
3. **Guidance is a shipped profile's instructions half.** It already has what
   a shipped profile would need: a version, a user edit kept beside the base
   it was made from, a "the default changed since you edited" state and a
   merge. Profiles have none of that.
4. **A profile is Claude-only; the other two are not.** A project assigned a
   profile and launched with Codex gets guidance and policy and nothing of the
   profile. The picker does not say so.
5. **Two "defaults" that do not meet.** `default_id` is the profile for
   projects with none assigned. "Default guidance" is what worktrees ships.
   Neither refers to the other.
6. **A profile cannot turn guidance off or change it**, and guidance cannot
   see a profile. With both, Claude gets the profile's rules and the shipped
   rule and skill. `worktrees rules apply` writes the same block into the repo
   whatever profile the project uses.

### 2.5 The lines that must not move

These hold today and every option below keeps them:

- **A cloned repo never supplies argv or trust (ADR 0001).** `harness`,
  `model`, `trust`, `pi_project_trust`, `ai_cmd` are `USER_ONLY_KEYS`: a
  `.worktrees.toml` naming them is a parse error. So a repo may not name,
  carry or select a profile, and a profile's content never comes from a
  repo's files.
- **Trust and allowances are per repo and granted only at the console.**
  `set_codex_allowed`, pi's and kimi's are `HostConsole`. A paired device
  holding every capability is refused; no MCP tool takes a trust or allowance
  argument.
- **An agent never widens itself.** A lane's MCP server inherits its
  launcher's stamp; a profile can narrow `cross_project` and never widen it;
  `provenance.rs` fails on any policy name reaching `mcp.rs`.
- **The host decides, not the last client.** Policy is read by the engine
  from the host's files, never from a window's `ui-state.json`.

A profile that carries policy would be a new way to change policy values. The
rule that keeps it safe: **selecting or editing a profile that carries policy
is a policy write**, so it is `HostConsole`, audited like one, and never
reachable by a repo file, a paired device, a brief or an MCP tool. And the
per-repo grants (folder trust, allowed repos) stay out of profiles
altogether: they are facts about a repository the user vouched for, not about
a way of working, and a profile that listed repos would let "switch profile"
grant trust to repos the user never looked at.

## 3. The questions, answered

### 3.1 Should default guidance be a shipped profile?

Yes in substance, with one limit. Guidance has two tiers that behave
differently:

- **The always-on rule** (`HEAD`, `LANES`, the image rule and the rest of
  `rules_text`). It is a constant on purpose: the MCP server enforces parts of
  it, Codex cuts it at 247 characters, and the tests hold three copies
  together. It should stay shipped and not editable. A user can turn guidance
  off; they should not be able to ship agents half of the rule.
- **The skill** (the how-to). It is already editable, with a base and a merge.

So the shipped profile is: the rule (fixed), the skill (editable, as now), and
the defaults for everything else a profile holds. What "shipped profile" adds
over today is that the user can **copy** it to start their own, and that the
picker has a named thing to show when nothing else is chosen.

**David's decisions:**
- Can the shipped profile be deleted? Recommended: no. It can be edited,
  reset, and replaced as the default; deleting it leaves "no profile" with
  nothing to describe it. Copies can be deleted freely.
- Can the always-on rule be edited in a copy? Recommended: no. A copy may add
  rules after it and replace the skill.

### 3.2 How does a profile apply, and what wins?

Four scopes, the narrowest that names a profile wins:

| Scope | Set by | Today |
|---|---|---|
| Lane | The launch: a `profile` argument on the New place dialog, `worktrees new --profile`, MCP `create_worktree` | Only `$WORKTREES_PROFILE` |
| Project | The project sheet | `assignments[repo]` |
| Workspace | The workspace's settings | Does not exist |
| App (host) | Settings → Profiles → default | `default_id` |

Order: **lane > project > workspace > app > the shipped profile.** A project
in two workspaces that name different profiles takes neither and falls to the
app default, said in words, because picking one silently is a coin toss.

What a narrower scope may do depends on the half:

- **Instructions and equipment** (rules, skill, skills, MCP servers, model): the
  narrowest profile wins whole. No field-by-field merge: "which rules did this
  agent get" must have a one-word answer.
- **Policy** (if a profile carries it, Option C): a narrower scope may only
  **narrow**. The host's policy is the ceiling; a workspace, project or lane
  profile can ask for less (ask instead of auto-review, read instead of full)
  and a request for more is ignored and said. This is the rule
  `cross_project` already follows.

A lane-scope choice made by an agent (MCP `create_worktree {profile}`) is a
choice among profiles the user made, never a definition of one, and it can
never select a profile wider in policy than its launcher's. **David's
decision:** whether agents may choose a profile at all; recommended yes for
instructions-only profiles, and for policy only narrower.

### 3.3 How does the user see which is in effect?

One line, the same words on every surface, naming the profile and why:

> Profile: **Review** (this project) · rules +2 · Codex asks · read-only tools

- The place header's agent cell and the nav's agent row: the profile's name
  when it is not the default.
- `place_status` and `worktrees status`: `profile`, `profile_from`
  (`lane` / `project` / `workspace` / `app` / `shipped`).
- The project sheet and New place dialog: the profile that would apply, and
  from where, before launching.
- A session started under an older version of a profile: the existing
  "restart to apply" badge, extended to every harness.
- Where a narrower profile asked for more policy than the host allows: the
  line says which value was held back.

### 3.4 One model

```
profile
  ├─ instructions   the always-on rule (shipped, fixed) + extra rules + the skill
  ├─ equipment      skills, MCP servers, the worktrees server and its mode
  ├─ agent          provider, model, effort (per harness)
  ├─ policy         permissions per harness, reach, guard, gate, caps   (Option C only)
  └─ identity       a Claude sign-in of its own (optional, Claude only)
```

- **Providers and models** are a profile's `agent` part. Today's Settings →
  Agents defaults become the shipped profile's.
- **Guidance** is the shipped profile's `instructions`.
- **Rules** written into a repo (`AGENTS.md` block, close-out skill) stay what
  they are: text in the repository for agents worktrees did not launch. They
  are not a profile's and do not vary by profile; the block already says the
  skill wins where they differ.
- **Skills** are `equipment`. The skill store stays one store.
- **Identity** is the awkward part. A separate sign-in is why a profile's id
  is immutable and why deleting one leaves a directory and a keychain item
  behind. It is the one thing in a profile that is not a setting. Making it
  optional (a profile shares the user's own Claude setup unless it asks for
  its own) removes "needs sign-in" from every profile that only wanted
  different rules. **David's decision.**

## 4. Options

### Option A. Keep three features, fix the seams

Profiles stay Claude setups, guidance stays guidance, policy stays policy.
Changes: a CLI and MCP read surface for profiles; the picker says a profile
is Claude-only; the effective-profile line (§3.3); guidance's status names
the profile in effect.

- For: smallest; no migration; no new way to change policy.
- Against: the three "defaults" stay unrelated; presets stay uncopyable; the
  question David asked is answered "no".

### Option B. Guidance and profiles become one; policy stays beside them

A profile is instructions + equipment + agent (+ optional identity), for every
harness. The shipped profile is today's guidance and agent defaults. Policy
stays a host setting with its presets. The two policy-like fields a profile
has today (`worktrees_mcp_mutations`, `cross_project`) stay as narrow-only
fields.

- For: answers "default guidance as a shipped profile"; one place for "what
  are my agents told and given"; the security surface does not change, since
  a profile still cannot widen anything.
- Against: "a cautious reviewer" still takes two visits (a profile and
  nothing per-project in Policy); presets and profiles remain two kinds of
  named set.
- Migration: mechanical (§5).

### Option C. Policy is part of a profile, narrow-only below the host

As B, plus a `policy` part. The presets become three shipped profiles'
policy parts (or three shipped policy sets a profile points at). The **host**
profile's policy is the ceiling and is what Settings → Policy edits; a
workspace, project or lane profile may only narrow it.

- For: one named thing answers "how does this agent work and what may it do";
  "Reviewer: read-only tools, Codex asks, no cross-project" is one profile
  applied to a project or a lane; presets become copyable.
- Against: the largest change, and it touches the security model. Selecting
  the host profile becomes a policy write (`HostConsole`, audited). Every
  reader of a policy value has to resolve host-then-narrower for the place it
  is launching, where today it reads one host value. An older build reading
  the same files must still see the host's values in their present homes, so
  the host profile's policy cannot move out of `host-policy.json` and
  `config.toml`; the profile would point at them, not hold them.
- What stays out even here: per-repo trust and allowances, the heavy-job
  slots, the memory floor, remote access, devices. Those are the host's or
  the repo's, not a way of working.

### Recommendation

**B now, C's narrow-only half later, as two steps.** B gives the model David
described for guidance without opening a new way to change policy. Then, if
per-project restriction is wanted, add a narrow-only `policy` part to
non-host profiles: it can only take power away, so it needs no new trust
decision, and it reuses the rule `cross_project` already proves. Do not make
the host's own policy a profile's property: its homes are read by older
builds, by the CLI and by lanes that never boot the engine, and moving them
buys a tidier picture at the price of the one migration here that could
widen an agent by mistake.

**David's decisions:** A, B, C, or B-then-narrow; and whether presets become
copyable.

## 5. Migration, and what an upgrade does to an edited copy

For B (C adds the last row):

| Today | After |
|---|---|
| A user's AI profiles | Kept as they are, ids and directories unchanged, marked as having their own identity. Nothing is signed out. |
| `default_id`, `assignments` | Kept: they are the app and project scopes. |
| No profile assigned | The shipped profile. Launches are unchanged: it holds exactly today's defaults. |
| An edited guidance skill | The shipped profile's skill edit, with its base. Same files; no rewrite needed. |
| Guidance off | The shipped profile with instructions off. |
| Settings → Agents defaults | The shipped profile's agent part; the keys stay in `ui-state.json` for an older build (a retired key breaks a downgrade). |
| Host policy, limits, trust, allowances | Untouched, in their present files. Under C the host profile reads them. |

An upgrade and a user's edits:

- **The shipped profile is never overwritten.** It is shipped text plus the
  user's changes on top, the model the skill uses today: the edit keeps the
  base it was made from; when the shipped text changes, the edit is marked
  "the default changed since you edited" and the user is offered compare,
  merge or reset. Until they choose, their edit is what agents get.
- **A copy is the user's.** It records which shipped version it was copied
  from, so the app can say "the default has moved since you copied this" and
  show the difference. It is never changed by an upgrade.
- **The always-on rule is not part of any copy**, so a new rule in an upgrade
  reaches every profile at once. This is why it stays fixed (§3.1).
- **A profile naming something that no longer exists** (a removed skill, a
  model the harness dropped) launches without it and says so, as a removed
  skill does today.
- **Under C:** a shipped preset whose meaning changes bumps its version and is
  offered, never applied silently (`policy_presets::VERSION` does this now).

**David's decision:** whether deleting a profile should offer to remove its
directory and sign-in. Today it leaves both and says so; a new profile given
the same name then gets the same id and silently inherits the old history and
sign-in.

## 6. What this proposal does not decide

- Names. "Profile" may be the wrong word for something that carries policy.
- Whether a profile can differ per harness in instructions (one rules text
  for Claude, another for Codex).
- Workspace-scope settings in general; this assumes the workspace gains a
  settings home.
- Paired devices: every profile write stays console-only in all three
  options. Whether a device may **select** among existing instructions-only
  profiles for a launch is open.

## Appendix: the shipped rules, checked on 2026-12-23

Each rule worktrees ships, checked against the code it describes. "Fixed"
means the text was plainly stale and was corrected on the branch that carries
this proposal; everything about substance is left for David.

### The always-on rule (`guidance::rules_text`, the MCP server's instructions)

| Rule | Verdict | Why |
|---|---|---|
| `HEAD`: every branch in its own place; `create_worktree` or `worktrees new`; never `git worktree add`; never switch branches in `(main)` | Keep | True; both entry points exist; inside Codex's 247-character cut |
| `HEAVY`: gates through `worktrees run --slot gate`; nudge or launch lanes at most three at a time | Keep; one question | The slot command is right. "Three at a time" is a batch size, not a cap on lanes, but it reads like one, and David has since said about ten lanes may run at once. **David's decision:** reword as "in batches of three" or change the number |
| `LANES`: a lane commits, gates and reports; the place that briefed it pushes, opens the PR and merges | Keep | Matches what `(main)` and lanes do; the brief of this very lane follows it |
| `COMMIT_IDENTITY`: ask the owner before a repository's first commit | Keep | Same words in the skill and the block; a test holds the three together |
| `WAIT`: `notify_when_idle` for a Claude lane; `worktrees wait <slug> --until message --timeout` for Codex, pi, kimi | Keep | The command and both flags exist as written |
| `IDEAS`: read from any place, written only from `(main)` | Keep | `ideas_list`, `idea_read`, `idea_related` exist; the server enforces the write rule |
| `PLANS`: start a plan item with `plan_start_work` or `create_worktree {plan_item}` | Keep | All three tools and the argument exist |
| `IMAGE_RULE`: save under `.worktrees-attachments/agent/`, link by absolute path | Keep | Folder, sweep, types and the 4 MB limit match `attach` and `safepath` |
| The pointer to the skill and `worktrees guide` | Keep | Both exist |

### The managed block (`worktrees rules apply` → `AGENTS.md`)

| Rule | Verdict | Why |
|---|---|---|
| Header and link to the repository | Keep | The link matches the repository's address today |
| Branch work | Keep | `--no-attach` exists; the rule matches `HEAD` |
| Spin up a lane | Keep | `create_worktree {branch, provider, model, brief}` and `--ai … --brief` exist |
| Which tool: `send` "types into a Codex or pi pane" | **Fixed** | Kimi was missing; `send` serves Codex, pi and kimi. A repository that already has the block reads as out of date until `worktrees rules apply` runs again |
| A place with a running agent belongs to that agent | Keep | |
| Planning: "plans are working memory in `.planning/` inside each place (`task_plan.md`, …)" | Keep; one question | With owned planning on, the three files sit in `.planning/<plan>/`, not directly in `.planning/`. Not false for a repo without it. **David's decision:** whether the block should describe the owned layout |
| Finishing | Keep | Matches `LANES`; names the close-out skill |
| Commit identity | Keep | |
| Never touch | Keep | |

### The `worktrees` skill

| Part | Verdict | Why |
|---|---|---|
| "`provider` picks the agent (claude, codex, pi)" | **Fixed** | Kimi was missing; `--ai` takes `claude|codex|pi|kimi` |
| The rest (places, briefs, re-briefing, messaging, `send`, finishing, across projects, images) | Keep | Each command and tool named was found in the CLI's help or the MCP tool list |

### The close-out skill

| Part | Verdict | Why |
|---|---|---|
| Step 7, "Commit → PR → merge" from the place | Keep; one question | The always-on rule says a lane does not push or merge unless the user asked that lane to. Close-out is run by the user, which is that ask, but the skill does not say so. **David's decision:** add one sentence saying a lane run by another agent hands step 7 to the place that briefed it |
| Everything else | Keep | |

### The hooks

| Hook | Verdict | Why |
|---|---|---|
| SessionStart: prints the image rule and the place's root | Keep | Prints through `%s`; a path with a control character is not printed |
| PermissionRequest: records the tool and its input for a tall prompt | Keep | Its command discards output and ends `\|\| true`, so it can never decide a prompt |
| Plan hooks (`worktrees plan hook session\|prompt`) | Keep | Print nothing unless planning is full |
| The lane-notice hook (unread messages named at the next prompt) | Keep | One derivation with `place_status` |
