//! Who a new repository's commits are by.
//!
//! The owner's rule (2026-12-11): before the first commit in a new project,
//! ASK which name and email its commits are attributed to, write them to
//! THAT repository's own config (`user.name`, `user.email`), and never take
//! the global git identity in their place. Every path that makes a new
//! repository's first commit (the app's New project, `init_repo`, the
//! unborn-HEAD "Create initial commit" and a project request's approve)
//! goes through here: [`needed`] decides before anything is made,
//! [`write_local`] writes the answer, and [`first_commit`] refuses to commit
//! in a repository that has no `user.email` of its own, so a caller that
//! skipped the question cannot fall back to the global identity by accident.
//!
//! A repository that already has its own `user.email` keeps it: nothing is
//! asked and nothing is written ([`needed`] answers `None`). Its `user.name`
//! is whatever git resolves for it.
//!
//! Every git call takes a [`GitEnv`]: empty in the app (the person's git, as
//! it is), and in tests a temp `HOME` and `GIT_CONFIG_GLOBAL`, so no test
//! reads or writes the real global config.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The environment of one git call: `Some` sets a variable, `None` removes
/// it. Empty in the app.
pub type GitEnv = [(String, Option<String>)];

/// The variables that would override a repository's own identity in a
/// commit. [`first_commit`] removes them, so the commit is by the identity
/// the repository's config holds and nothing else.
const OVERRIDES: &[&str] = &["GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL"];

/// The longest name or email taken, in characters.
const MAX_CHARS: usize = 200;

/// The refusal when a first commit has nobody to be by. Callers add what
/// happened ("Nothing was made.").
pub const NO_IDENT: &str = "Say who this project's commits are by: give a name and an email for its first commit. \
They are written to the new repository's own git config (user.name, user.email); the global git identity is never used in their place";

/// A name and an email for a repository's commits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ident {
    pub name: String,
    pub email: String,
}

/// One half of an identity a client typed: trimmed, and refused when empty,
/// `-`-led (`argv::safe_arg`'s rule: it would read as a flag), holding a
/// control or invisible character (`harness::invisible`, the Trojan Source
/// set: what git writes must be what the person saw), holding `<` or `>`
/// (git drops them from an identity, so the commit would not say what was
/// typed), or longer than [`MAX_CHARS`].
fn part(v: &str, what: &str) -> Result<String, String> {
    let t = v.trim();
    if t.is_empty() {
        return Err(format!("{what} is required"));
    }
    if t.starts_with('-') {
        return Err(format!("{what} may not begin with '-' (it would be read as a command-line flag)"));
    }
    if t.chars().any(|c| c.is_control() || crate::harness::invisible(c)) {
        return Err(format!("{what} contains a control or invisible character"));
    }
    if t.contains(['<', '>']) {
        return Err(format!("{what} may not contain '<' or '>': git leaves them out of a commit's author"));
    }
    if t.chars().count() > MAX_CHARS {
        return Err(format!("{what} is longer than {MAX_CHARS} characters"));
    }
    Ok(t.to_string())
}

/// A client's name and email, checked ([`part`]); the email also has no
/// whitespace and exactly one `@` with something on both sides.
pub fn checked(name: &str, email: &str) -> Result<Ident, String> {
    let name = part(name, "the commit name")?;
    let email = part(email, "the commit email")?;
    if email.chars().any(char::is_whitespace) {
        return Err("the commit email may not contain spaces".into());
    }
    match email.split_once('@') {
        Some((local, host)) if !local.is_empty() && !host.is_empty() && !host.contains('@') => {}
        _ => return Err(format!("the commit email '{email}' is not an address (name@host)")),
    }
    Ok(Ident { name, email })
}

/// A row's two optional arguments: both absent or blank is no identity
/// (`None`, which [`needed`] then answers), one without the other is refused
/// naming the missing one, and both are [`checked`].
pub fn given(name: Option<&str>, email: Option<&str>) -> Result<Option<Ident>, String> {
    let blank = |v: Option<&str>| v.is_none_or(|s| s.trim().is_empty());
    match (blank(name), blank(email)) {
        (true, true) => Ok(None),
        (true, false) => Err("give the commit name too: an identity is a name and an email".into()),
        (false, true) => Err("give the commit email too: an identity is a name and an email".into()),
        (false, false) => checked(name.unwrap_or_default(), email.unwrap_or_default()).map(Some),
    }
}

/// One git call under `env`, with `unset` removed after it. Captured: the
/// stdout bytes, or git's stderr (and the exit code) as the error.
fn run(dir: Option<&Path>, args: &[&str], env: &GitEnv, unset: &[&str]) -> Result<Vec<u8>, (Option<i32>, String)> {
    let mut c = crate::childenv::command("git");
    if let Some(d) = dir {
        c.arg("-C").arg(d);
    }
    c.args(args);
    for (k, v) in env {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    for k in unset {
        c.env_remove(k);
    }
    let out = c.output().map_err(|e| (None, format!("git: {e}")))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err((out.status.code(), String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

/// `git config -z [--show-scope] --get-regexp` output: (scope, key, value),
/// scope empty without `--show-scope`.
fn entries(raw: &[u8], scoped: bool) -> Vec<(String, String, String)> {
    let text = String::from_utf8_lossy(raw);
    let mut parts = text.split('\0').filter(|s| !s.is_empty());
    let mut out = Vec::new();
    loop {
        let scope = if scoped {
            match parts.next() {
                Some(s) => s.to_string(),
                None => break,
            }
        } else {
            String::new()
        };
        let Some(kv) = parts.next() else { break };
        let (k, v) = kv.split_once('\n').unwrap_or((kv, ""));
        out.push((scope, k.to_ascii_lowercase(), v.to_string()));
    }
    out
}

const USER_KEYS: &str = "^user\\.(name|email)$";

/// A repository's own `user.name` and `user.email` (`--local`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Local {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// `dir`'s repository's own identity; empty when `dir` is no repository (or
/// is not there yet) or its config holds neither key.
pub fn local(dir: &Path, env: &GitEnv) -> Local {
    let Ok(raw) = run(Some(dir), &["config", "-z", "--local", "--get-regexp", USER_KEYS], env, &[]) else {
        return Local::default();
    };
    let mut l = Local::default();
    for (_, k, v) in entries(&raw, false) {
        let v = v.trim().to_string();
        if v.is_empty() {
            continue;
        }
        match k.as_str() {
            "user.name" => l.name = Some(v),
            "user.email" => l.email = Some(v),
            _ => {}
        }
    }
    l
}

/// What a first commit in `dir` needs, decided BEFORE anything is made.
/// `Ok(None)`: the repository already has its own `user.email`, which it
/// keeps (an identity given anyway is not written). `Ok(Some)`: the given
/// identity, to [`write_local`]. Neither: the [`NO_IDENT`] refusal. A folder
/// that is no repository yet has no identity of its own.
pub fn needed(dir: &Path, given: Option<Ident>, env: &GitEnv) -> Result<Option<Ident>, String> {
    if local(dir, env).email.is_some() {
        return Ok(None);
    }
    given.map(Some).ok_or_else(|| NO_IDENT.to_string())
}

/// Write `ident` into `dir`'s repository's own config. Each value goes after
/// `--`, as a positional: never a `-c`, never `--global`.
pub fn write_local(dir: &Path, ident: &Ident, env: &GitEnv) -> Result<(), String> {
    for (key, value) in [("user.name", &ident.name), ("user.email", &ident.email)] {
        run(Some(dir), &["config", "--local", "--", key, value], env, &[])
            .map_err(|(_, e)| format!("could not write {key} to {}'s git config: {e}", dir.display()))?;
    }
    Ok(())
}

/// The bootstrap commit (`--allow-empty`, "Initial commit"), by the identity
/// `dir`'s own config holds. Refused when it holds no `user.email`: that
/// commit would be by whatever the global config says.
pub fn first_commit(dir: &Path, env: &GitEnv) -> Result<(), String> {
    if local(dir, env).email.is_none() {
        return Err(NO_IDENT.to_string());
    }
    run(Some(dir), &["commit", "-q", "--allow-empty", "-m", "Initial commit"], env, OVERRIDES)
        .map(|_| ())
        .map_err(|(_, e)| e)
}

/// What to tell a person whose repository at `root` has no commit yet (`new`
/// refuses an unborn HEAD): the first commit, and before it, when the
/// repository has no `user.email` of its own, the two lines that set one in
/// THAT repository (`git config` with no scope flag writes the repository's
/// config). Following it never makes a commit by the global identity.
pub fn remedy(root: &str, env: &GitEnv) -> Vec<String> {
    let commit = format!("  git -C {root} commit --allow-empty -m \"Initial commit\"");
    if local(Path::new(root), env).email.is_some() {
        return vec!["Make the first commit, then retry:".into(), commit];
    }
    vec![
        "Say who this repo's commits are by (in its own git config, not your global one), make the first commit, then retry:".into(),
        format!("  git -C {root} config user.name \"Your Name\""),
        format!("  git -C {root} config user.email you@example.com"),
        commit,
    ]
}

/// One identity a person could pick for a new project's commits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub name: String,
    pub email: String,
    /// The registered projects whose own config holds it, by name.
    pub projects: Vec<String>,
    /// The global git config's.
    pub global: bool,
}

/// The identities to offer: each one a registered project's own config holds
/// (`projects` is `(name, root)`), and the global one, once each. A project
/// counts when it has its own `user.email`; its name is the one its commits
/// get (its own, else the one git resolves from above). The projects' come
/// first, the most used first, then the global one unless a project uses it
/// too. Nothing is preselected: that is the caller's to keep so.
pub fn choices(projects: &[(String, String)], env: &GitEnv) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    let mut add = |name: String, email: String, project: Option<&str>| {
        let i = match out.iter().position(|c| c.name == name && c.email == email) {
            Some(i) => i,
            None => {
                out.push(Choice { name, email, projects: Vec::new(), global: false });
                out.len() - 1
            }
        };
        match project {
            Some(p) => out[i].projects.push(p.to_string()),
            None => out[i].global = true,
        }
    };
    for (pname, root) in projects {
        let Ok(raw) = run(Some(Path::new(root)), &["config", "-z", "--show-scope", "--get-regexp", USER_KEYS], env, &[]) else {
            continue;
        };
        let (mut name, mut email, mut own_email) = (None, None, false);
        for (scope, k, v) in entries(&raw, true) {
            let v = v.trim().to_string();
            match k.as_str() {
                "user.name" if !v.is_empty() => name = Some(v),
                "user.email" if !v.is_empty() => {
                    own_email = scope == "local";
                    email = Some(v);
                }
                _ => {}
            }
        }
        if let (true, Some(n), Some(e)) = (own_email, name, email) {
            add(n, e, Some(pname));
        }
    }
    if let Ok(raw) = run(None, &["config", "-z", "--global", "--get-regexp", USER_KEYS], env, &[]) {
        let (mut name, mut email) = (None, None);
        for (_, k, v) in entries(&raw, false) {
            let v = v.trim().to_string();
            match k.as_str() {
                "user.name" if !v.is_empty() => name = Some(v),
                "user.email" if !v.is_empty() => email = Some(v),
                _ => {}
            }
        }
        if let (Some(n), Some(e)) = (name, email) {
            add(n, e, None);
        }
    }
    // Stable: the projects' by how many use each, the global-only one last.
    out.sort_by_key(|c| (c.projects.is_empty(), std::cmp::Reverse(c.projects.len())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A scratch HOME with its own global config: every git here reads it
    /// and nothing else (`GIT_CONFIG_NOSYSTEM`), and the identity variables
    /// a developer's shell may carry are removed.
    struct Sandbox {
        d: PathBuf,
        env: Vec<(String, Option<String>)>,
    }

    impl Sandbox {
        fn new(tag: &str) -> Sandbox {
            let d = std::env::temp_dir().join(format!("wt-ident-{tag}-{}", crate::ulid::new()));
            std::fs::create_dir_all(d.join("home")).unwrap();
            let d = std::fs::canonicalize(&d).unwrap();
            let global = d.join("home/gitconfig");
            std::fs::write(&global, "").unwrap();
            let mut env: Vec<(String, Option<String>)> = vec![
                ("HOME".into(), Some(d.join("home").to_string_lossy().into_owned())),
                ("XDG_CONFIG_HOME".into(), Some(d.join("home").to_string_lossy().into_owned())),
                ("GIT_CONFIG_GLOBAL".into(), Some(global.to_string_lossy().into_owned())),
                ("GIT_CONFIG_NOSYSTEM".into(), Some("1".into())),
            ];
            for k in OVERRIDES.iter().chain(&["EMAIL"]) {
                env.push((k.to_string(), None));
            }
            Sandbox { d, env }
        }
        fn global(&self) -> PathBuf {
            self.d.join("home/gitconfig")
        }
        fn git(&self, dir: &Path, args: &[&str]) -> String {
            let out = run(Some(dir), args, &self.env, &[]).unwrap_or_else(|(_, e)| panic!("git {args:?}: {e}"));
            String::from_utf8_lossy(&out).trim().to_string()
        }
        fn repo(&self, name: &str) -> PathBuf {
            let r = self.d.join(name);
            std::fs::create_dir_all(&r).unwrap();
            self.git(&r, &["init", "-q"]);
            r
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.d);
        }
    }

    #[test]
    fn an_identity_is_a_name_and_an_address_with_nothing_git_would_change_or_read_as_a_flag() {
        assert_eq!(checked("  T Tester ", " t@t ").unwrap(), Ident { name: "T Tester".into(), email: "t@t".into() });
        let bad = [
            ("", "t@t", "name is required"),
            ("t", "", "email is required"),
            ("-c", "t@t", "may not begin with '-'"),
            ("t", "--global", "may not begin with '-'"),
            ("t\nx", "t@t", "control"),
            ("t", "t@t\u{7}", "control"),
            ("t\u{202E}x", "t@t", "invisible"),
            ("t <x>", "t@t", "'<' or '>'"),
            ("t", "<t@t>", "'<' or '>'"),
            ("t", "t t@t", "spaces"),
            ("t", "tt", "not an address"),
            ("t", "@t", "not an address"),
            ("t", "t@", "not an address"),
            ("t", "a@b@c", "not an address"),
        ];
        for (n, e, words) in bad {
            let err = checked(n, e).unwrap_err();
            assert!(err.contains(words), "{n:?} {e:?}: {err}");
        }
        assert!(checked(&"x".repeat(MAX_CHARS + 1), "t@t").unwrap_err().contains("longer than"));
        // Both or neither: half an identity is refused naming the other half.
        assert_eq!(given(None, None).unwrap(), None);
        assert_eq!(given(Some(" "), Some("")).unwrap(), None);
        assert!(given(Some("t"), None).unwrap_err().contains("email too"));
        assert!(given(None, Some("t@t")).unwrap_err().contains("name too"));
        assert_eq!(given(Some("t"), Some("t@t")).unwrap().unwrap().email, "t@t");
    }

    /// The rule itself: with no identity given, a repository with none of its
    /// own is refused even though the global config HAS one, and a given one
    /// lands in the repository's own config and is the first commit's author
    /// and committer, while the global config is untouched. The identity
    /// variables in the environment do not override it either.
    #[test]
    fn a_first_commit_is_by_the_identity_given_never_the_global_one() {
        let s = Sandbox::new("first");
        std::fs::write(s.global(), "[user]\n\tname = G Global\n\temail = g@g\n").unwrap();
        let before = std::fs::read(s.global()).unwrap();
        let r = s.repo("fresh");
        let e = needed(&r, None, &s.env).unwrap_err();
        assert!(e.contains("give a name and an email"), "{e}");
        assert!(first_commit(&r, &s.env).unwrap_err().contains("give a name and an email"), "no local identity, no commit");
        assert!(run(Some(&r), &["rev-parse", "--verify", "-q", "HEAD"], &s.env, &[]).is_err(), "nothing committed");

        let want = Ident { name: "T Tester".into(), email: "t@t".into() };
        let ident = needed(&r, Some(want.clone()), &s.env).unwrap().unwrap();
        write_local(&r, &ident, &s.env).unwrap();
        assert_eq!(local(&r, &s.env), Local { name: Some("T Tester".into()), email: Some("t@t".into()) });
        let mut env = s.env.clone();
        env.push(("GIT_AUTHOR_EMAIL".into(), Some("env@env".into())));
        env.push(("GIT_COMMITTER_NAME".into(), Some("Env".into())));
        first_commit(&r, &env).unwrap();
        assert_eq!(s.git(&r, &["log", "-1", "--format=%an|%ae|%cn|%ce|%s"]), "T Tester|t@t|T Tester|t@t|Initial commit");
        assert_eq!(std::fs::read(s.global()).unwrap(), before, "the global config is never written");
    }

    /// A repository that has its own `user.email` keeps it: nothing is asked,
    /// and an identity given anyway is not written over it.
    #[test]
    fn a_repository_with_its_own_email_keeps_it() {
        let s = Sandbox::new("keep");
        let r = s.repo("mine");
        s.git(&r, &["config", "--local", "user.name", "Own"]);
        s.git(&r, &["config", "--local", "user.email", "own@own"]);
        assert_eq!(needed(&r, None, &s.env).unwrap(), None);
        assert_eq!(needed(&r, Some(Ident { name: "x".into(), email: "x@x".into() }), &s.env).unwrap(), None);
        first_commit(&r, &s.env).unwrap();
        assert_eq!(s.git(&r, &["log", "-1", "--format=%an|%ae"]), "Own|own@own");
        // A folder that is no repository has nothing of its own.
        assert_eq!(local(&s.d.join("nowhere"), &s.env), Local::default());
    }

    /// A value that begins with '-' (refused by `checked`, and still written
    /// literally here): `--` keeps it a value, never a flag to git.
    #[test]
    fn a_written_value_is_never_a_flag() {
        let s = Sandbox::new("flag");
        let r = s.repo("r");
        write_local(&r, &Ident { name: "--global".into(), email: "-e@x".into() }, &s.env).unwrap();
        assert_eq!(local(&r, &s.env), Local { name: Some("--global".into()), email: Some("-e@x".into()) });
        assert_eq!(std::fs::read_to_string(s.global()).unwrap(), "", "nothing reached the global config");
    }

    /// The unborn-HEAD remedy sets the repository's own identity first when
    /// it has none, and following it to the letter makes a commit by that
    /// identity, not the global one; with an email of its own, it is the
    /// commit alone.
    #[test]
    fn the_first_commit_remedy_sets_the_repositorys_own_identity_first() {
        let s = Sandbox::new("remedy");
        std::fs::write(s.global(), "[user]\n\tname = G\n\temail = g@g\n").unwrap();
        let r = s.repo("unborn");
        let root = r.to_string_lossy().into_owned();
        let lines = remedy(&root, &s.env);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[1].ends_with("config user.name \"Your Name\"") && lines[2].ends_with("config user.email you@example.com"), "{lines:?}");
        assert!(lines.iter().all(|l| !l.contains("--global")), "{lines:?}");
        // Followed as written (the placeholders are the person's to fill).
        s.git(&r, &["config", "user.name", "Your Name"]);
        s.git(&r, &["config", "user.email", "you@example.com"]);
        assert_eq!(local(&r, &s.env).email.as_deref(), Some("you@example.com"), "a scope-less `git config` writes the repository's own");
        s.git(&r, &["commit", "-q", "--allow-empty", "-m", "Initial commit"]);
        assert_eq!(s.git(&r, &["log", "-1", "--format=%ae"]), "you@example.com");
        // A repository with its own email: the commit line alone.
        let own = s.repo("own");
        s.git(&own, &["config", "--local", "user.email", "o@o"]);
        let lines = remedy(&own.to_string_lossy(), &s.env);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[1].contains("commit --allow-empty"), "{lines:?}");
    }

    /// The choices: every registered project's own identity, once each with
    /// the projects that use it, then the global one, which joins a
    /// project's entry when they are the same. A project with no email of its
    /// own is not one of them (its commits would be the global identity's).
    #[test]
    fn the_choices_are_the_projects_own_identities_and_the_global_one() {
        let s = Sandbox::new("choices");
        std::fs::write(s.global(), "[user]\n\tname = G\n\temail = g@g\n").unwrap();
        let a = s.repo("a");
        let b = s.repo("b");
        let c = s.repo("c");
        let n = s.repo("n");
        let h = s.repo("h");
        for r in [&a, &b] {
            s.git(r, &["config", "--local", "user.name", "W"]);
            s.git(r, &["config", "--local", "user.email", "w@w"]);
        }
        s.git(&c, &["config", "--local", "user.name", "C"]);
        s.git(&c, &["config", "--local", "user.email", "c@c"]);
        // An email of its own and the global name: offered as its commits read.
        s.git(&h, &["config", "--local", "user.email", "h@h"]);
        let roots: Vec<(String, String)> = [("a", &a), ("b", &b), ("c", &c), ("n", &n), ("h", &h)]
            .iter()
            .map(|(k, r)| (k.to_string(), r.to_string_lossy().into_owned()))
            .chain([("gone".to_string(), s.d.join("gone").to_string_lossy().into_owned())])
            .collect();
        let got = choices(&roots, &s.env);
        let flat: Vec<(String, String, Vec<String>, bool)> = got.into_iter().map(|c| (c.name, c.email, c.projects, c.global)).collect();
        assert_eq!(
            flat,
            vec![
                ("W".into(), "w@w".into(), vec!["a".into(), "b".into()], false),
                ("C".into(), "c@c".into(), vec!["c".into()], false),
                ("G".into(), "h@h".into(), vec!["h".into()], false),
                ("G".into(), "g@g".into(), vec![], true),
            ]
        );
        // The global one joins a project's entry when they match.
        s.git(&n, &["config", "--local", "user.email", "g@g"]);
        let got = choices(&roots, &s.env);
        let g = got.iter().find(|c| c.email == "g@g").unwrap();
        assert_eq!((g.projects.clone(), g.global), (vec!["n".to_string()], true));
        // No global identity: only the projects'.
        std::fs::write(s.global(), "").unwrap();
        assert!(choices(&roots, &s.env).iter().all(|c| !c.global));
    }
}
