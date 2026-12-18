//! Environment names. Every variable is `RIVERPUP_<NAME>`, and the name it had
//! before Riverpup, `WORKTREES_<NAME>`, is still read: when both are set the
//! new one wins. A name is always given in its new spelling; this module
//! derives the old one.
//!
//! Writes follow the reader. A variable that only this build reads (serve's
//! bundle path from the app, a chat's id for its own MCP server) is set under
//! the new name alone. One that a program of another build may read (the
//! `install.sh` the app runs, which can be an older tag's) is set under both
//! ([`both`]).
//!
//! The old spellings are read until 1.10.0 and not after (the owner's
//! decision of 2026-12-17, `docs/proposals/riverpup-standalone.md` D7).
//! `riverpup migrate` lists the ones a shell profile sets, by file and line.
//! `WORKTREES_CLI_VERSION` is not an environment variable: it is the marker the
//! CLI carries in its own bytes (`stale.rs`), and keeps its name.

use std::ffi::OsString;

/// The prefix every variable has.
pub const PREFIX: &str = "RIVERPUP_";
/// The prefix before Riverpup, still read.
pub const LEGACY_PREFIX: &str = "WORKTREES_";

/// `RIVERPUP_<NAME>`'s old spelling, `WORKTREES_<NAME>`; a name without the
/// new prefix has none and comes back unchanged.
pub fn legacy(name: &str) -> String {
    match name.strip_prefix(PREFIX) {
        Some(rest) => format!("{LEGACY_PREFIX}{rest}"),
        None => name.to_string(),
    }
}

/// `std::env::var` under either name: the new one when it is set at all,
/// else the old one.
pub fn var(name: &str) -> Result<String, std::env::VarError> {
    var_in(name, |n| std::env::var_os(n))
}

/// `std::env::var_os` under either name.
pub fn var_os(name: &str) -> Option<OsString> {
    std::env::var_os(name).or_else(|| std::env::var_os(legacy(name)))
}

/// The name that is set, the new one first: for a message that tells the
/// person which variable decided.
pub fn which(name: &str) -> Option<String> {
    if std::env::var_os(name).is_some() {
        return Some(name.to_string());
    }
    let old = legacy(name);
    std::env::var_os(&old).is_some().then_some(old)
}

/// The two names with one value, for a program that may be another build.
pub fn both<V: Clone>(name: &str, value: V) -> [(String, V); 2] {
    [(name.to_string(), value.clone()), (legacy(name), value)]
}

/// [`var`] with the environment given, for tests.
pub fn var_in(name: &str, get: impl Fn(&str) -> Option<OsString>) -> Result<String, std::env::VarError> {
    let v = get(name).or_else(|| get(&legacy(name))).ok_or(std::env::VarError::NotPresent)?;
    v.into_string().map_err(std::env::VarError::NotUnicode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let m: HashMap<String, OsString> = pairs.iter().map(|(k, v)| (k.to_string(), OsString::from(v))).collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn the_new_name_wins_and_the_old_one_is_still_read() {
        assert_eq!(legacy("RIVERPUP_AI_CMD"), "WORKTREES_AI_CMD");
        assert_eq!(legacy("WT_OTHER"), "WT_OTHER");
        assert_eq!(var_in("RIVERPUP_AI_CMD", env(&[("WORKTREES_AI_CMD", "codex")])), Ok("codex".into()));
        assert_eq!(var_in("RIVERPUP_AI_CMD", env(&[("RIVERPUP_AI_CMD", "pi"), ("WORKTREES_AI_CMD", "codex")])), Ok("pi".into()));
        // Set at all is set: an empty new value is the person's choice.
        assert_eq!(var_in("RIVERPUP_AI_CMD", env(&[("RIVERPUP_AI_CMD", ""), ("WORKTREES_AI_CMD", "codex")])), Ok("".into()));
        assert_eq!(var_in("RIVERPUP_AI_CMD", env(&[])), Err(std::env::VarError::NotPresent));
        assert_eq!(both("RIVERPUP_INSTALL_APP", "0"), [("RIVERPUP_INSTALL_APP".to_string(), "0"), ("WORKTREES_INSTALL_APP".to_string(), "0")]);
    }
}
