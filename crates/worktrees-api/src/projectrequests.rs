//! A workspace chat's project requests, as the console reads and answers them
//! (slice 3 of docs/proposals/ideas-and-workspaces.md; the store and its rules
//! are `worktrees_core::projreq`).
//!
//! The person approves a request in the EXISTING dialog (Clone from URL…, New
//! project…, Add existing…), which does the work through its own row and
//! validators; this module only lists the requests and records the answer:
//! `decline`, or `done` with the project that dialog made. Each answer checks
//! the workspace is still there (a stale request writes nothing), that the
//! project is registered, and whether it is in the workspace yet (`partial`
//! when not, so a retry adds the membership and never clones again).
use crate::plans::Files;
use crate::Ctx;
use std::path::Path;
use worktrees_core::{projreq, registry, workspaces as store};

fn workspace(f: &Files, id: &str) -> Result<store::Workspace, String> {
    store::read_at(&f.ws)?
        .workspaces
        .into_iter()
        .find(|w| w.id == id)
        .ok_or_else(|| format!("the workspace {id} is no longer in the list: its requests are stale, and nothing was written"))
}

fn canonical(p: &str) -> String {
    std::fs::canonicalize(p).map(|c| c.to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string())
}

pub fn requests_in(f: &Files, id: &str) -> Result<serde_json::Value, String> {
    workspace(f, id)?;
    Ok(serde_json::json!({ "id": id, "requests": projreq::list_at(&f.ws, id)? }))
}

/// `answer`: `decline`, or `done` with `root`, the project the dialog made.
pub fn answer_in(f: &Files, id: &str, req: &str, answer: &str, root: Option<&str>) -> Result<projreq::Request, String> {
    let w = workspace(f, id)?;
    let a = match answer {
        "decline" => projreq::Answer::Decline,
        "done" => {
            let root = root.map(str::trim).filter(|r| !r.is_empty()).ok_or("done needs the project's root")?;
            let at = canonical(root);
            let reg = registry::read_lenient_at(&f.reg);
            if reg.by_root(&at).is_none() && reg.by_root(root).is_none() {
                return Err(format!("{root} is not a registered project: finish it in the dialog, then answer the request"));
            }
            let member = w.projects.iter().any(|p| canonical(&p.root) == at);
            projreq::Answer::Done { root: at, member }
        }
        other => return Err(format!("answer must be decline or done: got {other:?}")),
    };
    projreq::answer_at(&f.ws, id, req, a)
}

pub fn project_requests(ctx: &Ctx, id: String) -> Result<serde_json::Value, String> {
    requests_in(&Files::of(ctx), &id)
}

/// `made`: the root of the project the dialog made (`done` only). Not
/// `root`: the dispatch table reads that name as a project object.
pub fn project_request_answer(ctx: &Ctx, id: String, req: String, answer: String, made: Option<String>) -> Result<projreq::Request, String> {
    answer_in(&Files::of(ctx), &id, &req, &answer, made.as_deref())
}

/// The folders a request may not name: every private project's root, and
/// the workspaces' own folder (`wsfolder::refuse_project`'s rule).
pub fn refused_roots(reg: &registry::Registry, workspaces_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<std::path::PathBuf> = reg
        .projects
        .iter()
        .filter(|e| e.private)
        .map(|e| std::fs::canonicalize(&e.root).unwrap_or_else(|_| std::path::PathBuf::from(&e.root)))
        .collect();
    v.push(std::fs::canonicalize(workspaces_dir).unwrap_or_else(|_| workspaces_dir.to_path_buf()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").current_dir(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(ok.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ok.stderr));
    }

    /// The proposal's slice 3 row, against a temp repository and a local
    /// clone: a declined or stale request writes nothing, a partial success
    /// is retried as membership alone (never a second clone), and the chat's
    /// launch-time reach does not grow.
    #[test]
    fn a_clone_request_is_answered_once_and_a_partial_one_finishes_without_a_second_clone() {
        let d = std::env::temp_dir().join(format!("wt-api-projreq-{}", worktrees_core::ulid::new()));
        fs::create_dir_all(&d).unwrap();
        let f = Files { ideas: d.join("ideas"), ws: d.join("workspaces.json"), reg: d.join("projects.json") };
        let origin = d.join("origin");
        fs::create_dir_all(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]);
        git(&origin, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "one"]);
        let w = store::create_at(&f.ws, "Empty").unwrap().id;
        let (what, why) = projreq::check(
            &projreq::Ask { kind: "clone".into(), url: Some("https://example.invalid/team/origin.git".into()), why: "the plan needs it".into(), ..Default::default() },
            &[],
        )
        .unwrap();
        let (r, _) = projreq::add_at(&f.ws, &w, "C1", what, why).unwrap();
        // The dialog's clone, as the app runs it, minus the workspace step:
        // the person's URL (here a local fixture), the request answered by root.
        let dest = d.join("dest");
        fs::create_dir_all(&dest).unwrap();
        let src = worktrees_core::clone::parse_source(&format!("file://{}", origin.display())).unwrap();
        let target = worktrees_core::clone::plan_target(&dest.to_string_lossy(), &src.name).unwrap();
        worktrees_core::clone::clone_repo(&src, &target, &Default::default(), &std::sync::atomic::AtomicBool::new(false), None).unwrap();
        let root = canonical(&target.to_string_lossy());
        // Not registered yet: refused, nothing written.
        let before = fs::read(projreq::path_beside(&f.ws)).unwrap();
        assert!(answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap_err().contains("not a registered project"));
        assert_eq!(fs::read(projreq::path_beside(&f.ws)).unwrap(), before);
        registry::add_at(&f.reg, &root).unwrap();
        let p = answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap();
        assert_eq!(p.state, projreq::State::Partial, "registered, not yet in the workspace");
        // The retry is membership only: the workspace takes it, the answer
        // finishes, and nothing clones (the target exists: a clone would fail).
        assert!(target.exists(), "the clone is there: what is left is the membership");
        store::set_projects_at(&f.ws, &w, std::slice::from_ref(&root), |_| true).unwrap();
        let done = answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap();
        assert_eq!(done.state, projreq::State::Done);
        // A second answer, and any answer for a gone workspace, write nothing.
        let before = fs::read(projreq::path_beside(&f.ws)).unwrap();
        assert!(answer_in(&f, &w, &r.id, "decline", None).is_err());
        store::remove_at(&f.ws, &w).unwrap();
        assert!(answer_in(&f, &w, &r.id, "done", Some(&root)).unwrap_err().contains("stale"));
        assert!(requests_in(&f, &w).is_err());
        assert_eq!(fs::read(projreq::path_beside(&f.ws)).unwrap(), before);
    }

    #[test]
    fn a_declined_request_writes_no_project_and_no_membership() {
        let d = std::env::temp_dir().join(format!("wt-api-projreq-d-{}", worktrees_core::ulid::new()));
        fs::create_dir_all(&d).unwrap();
        let f = Files { ideas: d.join("ideas"), ws: d.join("workspaces.json"), reg: d.join("projects.json") };
        let w = store::create_at(&f.ws, "Empty").unwrap().id;
        let (r, _) = projreq::add_at(&f.ws, &w, "C1", projreq::What::Create { name: "tidy".into() }, "why".into()).unwrap();
        let ws_before = fs::read(&f.ws).unwrap();
        let x = answer_in(&f, &w, &r.id, "decline", None).unwrap();
        assert_eq!(x.state, projreq::State::Declined);
        assert_eq!(fs::read(&f.ws).unwrap(), ws_before, "the workspace is untouched");
        assert!(!f.reg.exists(), "no project registered");
        assert_eq!(requests_in(&f, &w).unwrap()["requests"][0]["state"], "declined");
    }
}
