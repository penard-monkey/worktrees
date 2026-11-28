//! User-global named-workspace commands, over the same API functions serve uses.

use std::path::Path;

use worktrees_core::ui::Ui;
use worktrees_core::{registry, workspaces as store};
use worktrees_api::workspaces as api;

pub fn cmd_workspaces(ui: &mut dyn Ui, args: &[String]) -> i32 {
    cmd_workspaces_at(ui, &store::path(), &registry::path(), args)
}

pub fn workspace_at(path: &Path, key: &str) -> Result<store::Workspace, String> {
    let file = store::read_at(path)?;
    if let Some(w) = file.workspaces.iter().find(|w| w.id == key) {
        return Ok(w.clone());
    }
    let folded = key.to_lowercase();
    let hits: Vec<&store::Workspace> = file.workspaces.iter().filter(|w| w.name.to_lowercase() == folded).collect();
    match hits.as_slice() {
        [] => Err(format!("no workspace '{key}'")),
        [w] => Ok((*w).clone()),
        many => Err(format!("'{key}' is ambiguous: {} workspaces carry that name", many.len())),
    }
}

fn project_root(registry_path: &Path, key: &str) -> Result<(String, String), String> {
    let resolved = registry::resolve_key(key);
    registry::read_lenient_at(registry_path)
        .find(&resolved)
        .map(|e| (e.root.clone(), e.name.clone()))
        .ok_or_else(|| format!("no registered project: {key}"))
}

fn positional<'a>(sub: &str, opts: &'a [String], trailing: &'a [String], json: &mut bool) -> Result<Vec<&'a String>, String> {
    *json = sub == "--json" || opts.iter().any(|a| a == "--json");
    let allowed = |a: &&String| !a.starts_with('-');
    for a in opts.iter().filter(|a| a.starts_with('-')) {
        if !(sub == "ls" || sub == "list" || sub == "--json") || a != "--json" {
            return Err(format!("unknown option for workspaces {sub}: {a}"));
        }
    }
    Ok(opts.iter().filter(allowed).chain(trailing.iter()).collect())
}

fn usage(ui: &mut dyn Ui, sub: &str) -> i32 {
    let text = match sub {
        "create" => "usage: worktrees workspaces create <name>",
        "rename" => "usage: worktrees workspaces rename <old> <new>",
        "add" => "usage: worktrees workspaces add <workspace> <project>",
        "rm-project" => "usage: worktrees workspaces rm-project <workspace> <project>",
        _ => "usage: worktrees workspaces [ls [--json]|create <name>|rename <old> <new>|add <workspace> <project>|rm-project <workspace> <project>]",
    };
    ui.error(text);
    2
}

pub fn cmd_workspaces_at(ui: &mut dyn Ui, workspaces_path: &Path, registry_path: &Path, args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("ls");
    let rest = args.get(1..).unwrap_or(&[]);
    let (opts, trailing) = worktrees_core::argv::split_options(rest);
    let mut json = false;
    let pos = match positional(sub, opts, trailing, &mut json) {
        Ok(p) => p,
        Err(e) => {
            ui.error(&e);
            return 2;
        }
    };
    let fail = |ui: &mut dyn Ui, e: String| {
        ui.error(&e);
        1
    };
    match sub {
        "ls" | "list" | "--json" => {
            if !pos.is_empty() {
                return usage(ui, sub);
            }
            match api::list_in(workspaces_path, registry_path) {
                Ok(list) => {
                    if json {
                        ui.plain(&serde_json::to_string_pretty(&list).unwrap_or_default());
                    } else if list.workspaces.is_empty() {
                        ui.info("No workspaces. Create one with: worktrees workspaces create <name>");
                    } else {
                        for w in list.workspaces {
                            ui.plain(&format!("{}  {}", w.name, w.id));
                            for p in w.projects {
                                let name = p.name.unwrap_or_else(|| "not registered".into());
                                ui.plain(&format!("  {name}  {}", p.root));
                            }
                        }
                    }
                    0
                }
                Err(e) => fail(ui, e),
            }
        }
        "create" => {
            let [name] = pos.as_slice() else { return usage(ui, sub) };
            match api::create_in(workspaces_path, registry_path, name) {
                Ok(list) => {
                    if let Some(w) = list.workspaces.last() {
                        ui.info(&format!("created workspace '{}': {}", w.name, w.id));
                    }
                    0
                }
                Err(e) => fail(ui, e),
            }
        }
        "rename" => {
            let [old, new] = pos.as_slice() else { return usage(ui, sub) };
            let w = match workspace_at(workspaces_path, old) {
                Ok(w) => w,
                Err(e) => return fail(ui, e),
            };
            match api::rename_in(workspaces_path, registry_path, &w.id, new) {
                Ok(_) => {
                    ui.info(&format!("renamed workspace '{}' to '{new}'", w.name));
                    0
                }
                Err(e) => fail(ui, e),
            }
        }
        "add" => {
            let [workspace, project] = pos.as_slice() else { return usage(ui, sub) };
            let w = match workspace_at(workspaces_path, workspace) {
                Ok(w) => w,
                Err(e) => return fail(ui, e),
            };
            let (root, name) = match project_root(registry_path, project) {
                Ok(p) => p,
                Err(e) => return fail(ui, e),
            };
            let mut roots: Vec<String> = w.projects.iter().map(|p| p.root.clone()).collect();
            let already = roots.contains(&root);
            if !already {
                roots.push(root);
            }
            match api::set_projects_in(workspaces_path, registry_path, &w.id, &roots) {
                Ok(_) => {
                    ui.info(&format!("{} '{name}' {} workspace '{}'", if already { "kept" } else { "added" }, if already { "in" } else { "to" }, w.name));
                    0
                }
                Err(e) => fail(ui, e),
            }
        }
        "rm-project" => {
            let [workspace, project] = pos.as_slice() else { return usage(ui, sub) };
            let w = match workspace_at(workspaces_path, workspace) {
                Ok(w) => w,
                Err(e) => return fail(ui, e),
            };
            let resolved = registry::resolve_key(project);
            let root = registry::read_lenient_at(registry_path).find(&resolved).map(|e| e.root.clone()).unwrap_or(resolved);
            let roots: Vec<String> = w.projects.iter().filter(|p| p.root != root).map(|p| p.root.clone()).collect();
            let removed = roots.len() != w.projects.len();
            match api::set_projects_in(workspaces_path, registry_path, &w.id, &roots) {
                Ok(_) => {
                    ui.info(&format!("{} '{project}' {} workspace '{}'", if removed { "removed" } else { "kept" }, if removed { "from" } else { "outside" }, w.name));
                    0
                }
                Err(e) => fail(ui, e),
            }
        }
        other => {
            ui.error(&format!("unknown workspaces command: {other}"));
            usage(ui, other)
        }
    }
}
