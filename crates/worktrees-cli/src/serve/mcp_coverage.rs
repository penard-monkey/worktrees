//! Every command of the dispatch table against the MCP servers' tools
//! (`docs/proposals/remote-mcp.md` §2): a row is a tool, planned as one, or
//! left out with the reason. A new row in no list fails the test, so "the app
//! can do it and MCP cannot" is a decision someone wrote down.
//!
//! Test-only: nothing here grants anything. What a server offers is its own
//! `tools()`; this file only has to agree with it.

use super::dispatch::TABLE;

/// How one group of rows is answered over MCP.
enum How {
    /// The named tool, in at least one of the servers, does it. Reading an
    /// agent, files, changes and pull requests is the MCP endpoint's alone
    /// (`mcphttp`), which nothing starts yet.
    Tool(&'static str),
    /// Meant to be this tool (new, or an argument of one there is), not built.
    /// The second half says what it waits for.
    Planned(&'static str, &'static str),
    /// Not a tool, on purpose.
    Out(&'static str),
}
use How::*;

const COVERAGE: &[(How, &[&str])] = &[
    // ── projects and places ──────────────────────────────────────────────────
    (Tool("list_places"), &["list_places"]),
    (Tool("list_projects"), &["list_workspace"]),
    (Tool("add_project"), &["add_project"]),
    (Tool("create_worktree"), &["new_place", "new_place_briefed"]),
    (Tool("open_place"), &["open_place", "open_place_briefed"]),
    (Tool("close_session"), &["close_place", "keep_agent", "workspace_chat_close", "idea_conversation_close"]),
    (Tool("remove_worktree"), &["remove_place"]),
    (Tool("adopt_place"), &["set_place_under"]),
    (Tool("set_note"), &["set_note"]),
    (Tool("set_pin"), &["set_pin"]),
    (Tool("set_lifecycle"), &["set_lifecycle"]),
    (Tool("set_title"), &["set_title"]),
    (Tool("place_status"), &["project_sessions", "place_reference", "place_plan"]),
    (Tool("doctor"), &["doctor", "place_health", "relink", "provision"]),
    (Tool("rules_status"), &["agent_setup_status"]),
    (Tool("apply_rules"), &["rules_apply", "agent_setup_fix"]),
    (Tool("show_doc"), &["open_docs_viewer"]),
    (Tool("overview"), &["digest"]),
    (Planned("clone_project", "the owner's decision: it needs `admin`, which no client's grant holds"), &["clone_project"]),
    (Tool("switch_branch"), &["switch_place", "list_branches"]),
    (Tool("list_prs"), &["project_prs"]),
    (Tool("list_files"), &["list_dir", "list_docs"]),
    (Tool("read_file"), &["read_file"]),
    (Tool("place_changes"), &["changed_files", "file_diff"]),
    // ── agents ───────────────────────────────────────────────────────────────
    (Tool("read_agent"), &["agent_turns", "agent_turn_text", "idea_turns", "idea_turn_text"]),
    (Tool("agent_prompt"), &["agent_prompt", "workspace_prompt", "idea_prompt"]),
    (Tool("answer_agent"), &["agent_answer", "agent_answer_text", "agent_answer_many", "workspace_answer", "workspace_answer_text", "workspace_answer_many", "idea_answer", "idea_answer_text", "idea_answer_many"]),
    (Tool("message_agent"), &["agent_send", "workspace_send", "idea_send"]),
    (Tool("stop_agent"), &["agent_interrupt", "workspace_interrupt", "idea_interrupt"]),
    (Tool("switch_model"), &["agent_model_switch"]),
    (Tool("list_models"), &["agent_models"]),
    // ── ideas ────────────────────────────────────────────────────────────────
    (Tool("ideas_list"), &["ideas_list"]),
    (Tool("idea_read"), &["idea_read"]),
    (Tool("idea_related"), &["idea_related"]),
    (Tool("idea_create"), &["idea_create"]),
    (Tool("idea_write"), &["idea_write"]),
    (Tool("idea_rename"), &["idea_rename"]),
    (Tool("idea_remove"), &["idea_remove"]),
    (Tool("idea_relate"), &["idea_relate"]),
    (Tool("idea_history"), &["idea_versions"]),
    (Tool("idea_restore"), &["idea_restore"]),
    // ── plans and workspaces ─────────────────────────────────────────────────
    (Tool("list_workspaces"), &["workspaces_list"]),
    (Tool("workspace"), &["workspace_overview", "workspace_chats", "workspace_idea_conversations", "idea_conversations", "idea_workspaces"]),
    (Tool("create_workspace"), &["workspace_create"]),
    (Tool("rename_workspace"), &["workspace_rename"]),
    (Tool("workspace_add_project"), &["workspace_set_projects", "plan_add_project"]),
    (Tool("workspace_link_idea"), &["workspace_link_idea"]),
    (Tool("workspace_create"), &["workspace_from_plan"]),
    (Tool("plan_read"), &["plan_read"]),
    (Tool("plan_make"), &["plan_make"]),
    (Tool("plan_write"), &["plan_add_ideas", "plan_remove_idea", "plan_set_project"]),
    (Tool("plan_start_work"), &["plan_start"]),
    (Tool("plan_link_work"), &["plan_link_place"]),
    (Tool("read_chat"), &["workspace_turns", "workspace_turn_text"]),
    (Tool("request_project"), &["project_requests"]),
    (Tool("remember"), &["workspace_memory_write"]),
    (Tool("workspace_remove"), &["workspace_remove"]),
    (Tool("workspace_unlink_idea"), &["workspace_unlink_idea"]),
    (Tool("read_memory"), &["workspace_memory", "workspace_memory_file", "workspace_memory_log"]),
    (Tool("start_chat"), &["workspace_chat_start", "workspace_chat_resume", "idea_conversation_start", "idea_conversation_resume"]),
    (Out("what one memory change did, line by line: read_memory gives the changes and the text, and a client compares"), &["workspace_memory_diff"]),
    // ── left out: who approves ───────────────────────────────────────────────
    (Out("the person's answer to an agent's own request: a tool would let the asker approve itself"), &["project_request_answer", "project_request_approve"]),
    (
        Out("slash commands and `!` shell lines: a person's alone (AGENTS.md), and `!` is a shell on the host"),
        &["agent_command", "agent_commands"],
    ),
    // ── left out: a shell, a terminal, raw files ─────────────────────────────
    (
        Out("a terminal: bytes and keys, not a tool call; and a shell is everything the host's user can do"),
        &[
            "term_open", "term_write", "term_wheel", "term_resize", "term_close", "shell_open", "shell_write", "shell_resize", "shell_detach",
            "list_shell_sessions", "close_shell_session", "idea_term_open", "workspace_term_open", "term_history_info", "term_history_clear",
            "get_term_history_opts", "set_term_history_opts",
        ],
    ),
    (Out("writing a file is a place's agent's work: brief one"), &["write_file", "init_write", "init_suggest", "disk_delete"]),
    (Out("attaches a file from the app's own picker; a client that has a file sends its text"), &["agent_attach", "idea_attach", "workspace_attach"]),
    (
        Out("draws the app's chat and file views: tool input and output, pictures, link resolution"),
        &[
            "agent_tool_call", "agent_call_image", "idea_tool_call", "workspace_tool_call", "read_file_base64", "read_place_image", "workspace_memory_image",
            "file_readable", "privacy_denial", "resolve_term_paths", "resolve_doc_paths", "list_drafts", "drop_reference",
        ],
    ),
    // ── left out: the app's own state ────────────────────────────────────────
    (
        Out("how the window looks or what the person has seen: another client must not mark things read or move them"),
        &[
            "get_settings", "set_settings", "settings_info", "reorder_projects", "workspace_reorder", "workspace_set_color", "touch_place", "mark_seen", "note_visit",
            "ui_usage", "ui_events_append", "ui_events_clear", "log_event", "log_info", "log_tail", "get_changelog", "list_releases", "new_profile_id",
            "copy_text", "open_editor", "detect_editors", "open_terminal", "set_zoom", "install_app_version",
        ],
    ),
    (Out("types the app's own fixed line at an agent; report, or a brief, says it"), &["plan_prompt", "plan_ask_main"]),
    (Out("a step of the app's own dialog; the tool it leads to does the whole act"), &["probe_dir", "clone_cancel", "commit_identities"]),
    (Out("makes a repository on the host; add_project and clone_project cover the need"), &["create_project", "init_repo", "create_initial_commit"]),
    (Out("the poll and create_worktree fetch when they need it"), &["fetch_origin"]),
    (Out("takes a project off the host's list with everything that hangs on it; rare, and the person's"), &["remove_project"]),
    (Out("closing or folding a chat is enough; these delete or rewrite its record"), &[
        "workspace_chat_remove", "workspace_chat_tidy", "workspace_chat_fold", "workspace_chat_rename", "idea_conversation_remove", "idea_conversation_rename",
    ]),
    (Out("rewrites several of the person's documents at once; the app shows what it will do first"), &["idea_merge", "idea_combine", "idea_split", "idea_adopt", "workspace_set_plan"]),
    (Out("the memory's own upkeep; remember and forget are its tools"), &["workspace_memory_make", "workspace_memory_put", "workspace_memory_revert"]),
    (Out("opens or removes the rules' review lane for a person at the app; an agent with apply_rules is the reviewer"), &["rules_review", "rules_lane_remove"]),
    (Out("host upkeep, shown in Settings"), &["disk_usage", "disk_place_tree", "diagnostics", "tmux_check", "remote_url", "project_config_read", "ai_status_report"]),
    // ── left out: host administration (§5.5: never a tool, whatever the scope) ─
    (
        Out("host policy: it decides what agents may do, so no agent's tool may set it"),
        &[
            "set_project_private", "cross_project_status", "set_cross_project", "quota_settings", "set_quota_settings", "slots_settings", "set_slot_capacity",
            "limits_settings", "set_limits", "policy_preset_status", "apply_policy_preset", "get_codex_permissions", "set_codex_permissions",
            "get_kimi_permissions", "set_kimi_permissions", "set_pi_allowed", "set_kimi_allowed", "set_codex_allowed", "set_pi_trust", "pi_hosts",
            "pi_host_edit", "pi_status", "kimi_status", "kimi_version", "codex_status", "get_fetch_interval", "set_fetch_interval", "get_keep_awake", "set_keep_awake",
            "planning_status", "planning_suggested", "set_planning_default", "set_project_planning", "agent_guidance_status", "agent_guidance_diff",
            "set_agent_guidance", "set_agent_guidance_skill", "agent_guidance_merge",
        ],
    ),
    (
        Out("installs, updates or restarts programs on the host"),
        &[
            "check_update", "update_cli", "update_harness", "harness_sessions", "restart_harness_sessions", "mcp_status", "mcp_install", "mcp_uninstall",
            "codex_mcp_status", "codex_mcp_install", "codex_mcp_uninstall", "codex_mcp_migration_plan", "codex_mcp_migrate", "pi_mcp_status", "pi_mcp_install",
            "pi_mcp_uninstall", "kimi_mcp_status", "kimi_mcp_set",
        ],
    ),
    (
        Out("profiles and skills: what an agent is launched with"),
        &[
            "get_ai_config", "profiles_info", "save_profile", "delete_profile", "set_default_profile", "set_project_profile", "skills_list", "skill_inspect",
            "skill_preview_git", "skill_install_local", "skill_install_git", "skill_remove", "agent_user_skills", "agent_link_skills",
        ],
    ),
    (Out("the providers' usage meters, drawn by the app"), &["claude_usage", "codex_usage", "kimi_usage", "claude_status"]),
    (
        Out("copies trees between the person's machines"),
        &[
            "sync_status", "sync_hub_list", "sync_hubs", "sync_hub_choose", "sync_hub_forget", "sync_preview", "sync_apply", "sync_batch_preview", "sync_batch_apply",
        ],
    ),
    // ── left out: who may connect ────────────────────────────────────────────
    (
        Out("who may reach this host, and how: the person's at the console, never a client's"),
        &[
            "pair_begin", "pair_decide", "pair_cancel", "pair_status", "devices_list", "device_narrow", "device_set_scope", "device_disable", "device_enable",
            "device_set_expiry", "device_set_stepup", "device_rename", "devices_revoke_all_others", "device_revoke", "stepup_challenge", "stepup_prove",
            "identity_rotate", "push_allow_security", "push_key_import", "push_key_remove", "push_status", "push_dry_run", "push_register", "push_unregister",
            "push_prefs", "push_test", "remote_enable", "remote_disable", "remote_status", "remote_candidates", "remote_advertise", "web_status", "web_enable",
            "web_disable", "web_enroll", "web_enroll_decide", "web_enroll_cancel", "web_passkey_remove", "web_sign_out_all",
            "remote_mcp_status", "remote_mcp_enable", "remote_mcp_disable", "remote_mcp_connect", "remote_mcp_connect_cancel", "remote_mcp_client_remove", "remote_mcp_clients_remove_all",
            "remote_mcp_removal_decide", "remote_mcp_removal_unkeep", "remote_mcp_codes", "remote_mcp_client_seen",
        ],
    ),
    (
        Out("sharing with other people: the person decides who, one at a time"),
        &[
            "share_create", "share_again", "share_allow", "share_remove_guest", "share_stop", "guest_places_hide", "share_used", "share_check",
            "share_requests_list", "share_request_dismiss", "shares_all", "guests_list", "guest_remove", "owner_set_name", "shares_list", "share_join",
            "guest_places", "share_request", "thread_read", "thread_post", "shared_turns", "shared_tool_call", "shared_image", "shared_call_image",
        ],
    ),
];

/// Every tool a server offers: a project's, a workspace chat's and an idea
/// conversation's, with their write tools, and the MCP endpoint's.
fn offered() -> Vec<String> {
    crate::mcp::every_tool().into_iter().chain(super::mcphttp::tools::every()).map(|t| t["name"].as_str().unwrap_or_default().to_string()).collect()
}

/// What the lists and the table disagree about, a line each.
fn drift(rows: &[&str], coverage: &[(How, &[&str])], offered: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let listed: Vec<&str> = coverage.iter().flat_map(|(_, r)| r.iter().copied()).collect();
    for r in rows {
        match listed.iter().filter(|l| *l == r).count() {
            0 => out.push(format!("{r}: a new row. Say in mcp_coverage.rs which MCP tool does it, which will, or why none does")),
            1 => {}
            n => out.push(format!("{r}: listed {n} times")),
        }
    }
    out.extend(listed.iter().filter(|l| !rows.contains(l)).map(|l| format!("{l}: listed, and no row of the table")));
    for (how, _) in coverage {
        let has = |t: &str| offered.iter().any(|o| o == t);
        match how {
            Tool(t) if !has(t) => out.push(format!("{t}: called a tool, and no server offers it")),
            Planned(t, _) if has(t) => out.push(format!("{t}: planned, and a server offers it now: move it to Tool")),
            Planned(_, why) | Out(why) if why.trim().is_empty() => out.push("a group with no reason".into()),
            _ => {}
        }
    }
    out
}

#[test]
fn every_command_is_a_tool_or_says_why_not() {
    let rows: Vec<&str> = TABLE.iter().map(|r| r.name).collect();
    let d = drift(&rows, COVERAGE, &offered());
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// The rule itself, so a green run means it looked.
#[test]
fn the_check_names_each_kind_of_drift() {
    let has = ["a_tool".to_string()];
    let cov: &[(How, &[&str])] = &[(Tool("a_tool"), &["one"]), (Tool("gone"), &["two", "stale"]), (Planned("a_tool", "x"), &["one"]), (Out(" "), &[])];
    let d = drift(&["one", "two", "new_row"], cov, &has).join("\n");
    for says in ["new_row: a new row", "one: listed 2 times", "stale: listed, and no row", "gone: called a tool", "a_tool: planned, and a server offers it", "a group with no reason"] {
        assert!(d.contains(says), "{says}\n{d}");
    }
}

/// What a client pays for the list before it asks anything: every definition
/// is in its context for the whole conversation. Raise a bound only for a
/// tool that is worth it, and measure (`docs/proposals/remote-mcp.md` §2.3).
#[test]
fn the_tool_list_stays_within_its_budget() {
    let endpoint = ("endpoint", super::mcphttp::tools::every(), 24_000);
    for (server, tools, max) in crate::mcp::tool_lists().into_iter().chain([endpoint]) {
        let sizes: Vec<(usize, &str)> = tools.iter().map(|t| (t.to_string().len(), t["name"].as_str().unwrap_or_default())).collect();
        let total: usize = sizes.iter().map(|(n, _)| n).sum();
        println!("{server}: {} tools, {total} bytes; {sizes:?}", tools.len());
        assert!(total <= max, "{server}: {total} bytes of tool definitions, over {max}");
        assert!(sizes.iter().all(|(n, _)| *n <= 3500), "{server}: a definition over 3500 bytes: {sizes:?}");
    }
}
