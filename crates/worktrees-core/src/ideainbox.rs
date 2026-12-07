//! An idea conversation's inbox: how a lane it started tells it "done" or
//! "stuck" (`feat/idea-lane-reports`).
//!
//! An idea conversation posts as `idea:<idea>/<conv>` ([`IdeaAddress`]), the
//! `.desk/<idea>/<conv>/` folder it was prepared in. The same text is where
//! a place's `report` reaches it. Its messages go in ONE log for every idea
//! conversation, keyed by conversation id (`messages`' `to`), in the engine
//! half of the workspaces' folder ([`inbox_at`]). Every conversation's
//! `--settings` already denies its file tools there
//! (`ideasessions::conv_settings`), and the user's ideas folder, which may
//! sync, holds none of it.
//!
//! **Who may write to it** ([`reach_at`]): a place whose project is
//! registered and not private, and belongs to a workspace that links the
//! conversation's idea. That is the projects the conversation itself may act
//! on (`mcp/ideamode.rs`), so a lane it started, or a place it messaged, can
//! answer. Every refusal reads the same ([`unreachable`]).
//!
//! A lane that a conversation started records it as `started_by.idea`
//! (`store::Link`), and its `report` with no `to` goes there while the
//! conversation's Claude runs ([`takes_reports`]), as a workspace chat's
//! lanes do.

use std::path::{Path, PathBuf};

use crate::ideasessions;

/// What every idea conversation's bus address starts with.
pub const ADDRESS_PREFIX: &str = "idea:";
/// The folder under the workspaces' engine half that holds the inbox.
pub const INBOX_DIR: &str = "ideas";

/// `idea:<idea id>/<conversation id>`, both ULIDs: the idea is the one whose
/// `.desk/` holds the conversation (its id when the conversation started).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdeaAddress {
    pub idea: String,
    pub conv: String,
}

impl IdeaAddress {
    pub fn of(idea: &str, conv: &str) -> IdeaAddress {
        IdeaAddress { idea: idea.to_string(), conv: conv.to_string() }
    }

    /// The address `s` names, or `None` for any other shape.
    pub fn parse(s: &str) -> Option<IdeaAddress> {
        let (idea, conv) = s.trim().strip_prefix(ADDRESS_PREFIX)?.split_once('/')?;
        (crate::ulid::is_valid(idea) && crate::ulid::is_valid(conv)).then(|| IdeaAddress::of(idea, conv))
    }

    /// Whether `s` is meant as an idea conversation's address, well formed or
    /// not. A place slug never holds a `/`, so it never claims one.
    pub fn claims(s: &str) -> bool {
        s.trim().strip_prefix(ADDRESS_PREFIX).is_some_and(|r| r.contains('/'))
    }

    pub fn text(&self) -> String {
        format!("{ADDRESS_PREFIX}{}/{}", self.idea, self.conv)
    }
}

/// The inbox of every idea conversation: `<workspaces root>/.engine/ideas/
/// worktrees-messages`, its folders made the owner's alone, a link refused.
pub fn inbox_at(ws_root: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    crate::wsfolder::refuse_real(ws_root)?;
    std::fs::create_dir_all(ws_root).map_err(|e| format!("{}: {e}", ws_root.display()))?;
    let engine = ws_root.join(crate::wsfolder::ENGINE_DIR);
    let dir = engine.join(INBOX_DIR);
    for d in [&engine, &dir] {
        crate::fsx::make_dir(d).map_err(|e| format!("{}: {e}", d.display()))?;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    Ok(dir.join(crate::messages::DIR_NAME))
}

/// The inbox's path, made nothing: for a reader, which finds no folder as
/// no mail.
pub fn inbox_path(ws_root: &Path) -> PathBuf {
    ws_root.join(crate::wsfolder::ENGINE_DIR).join(INBOX_DIR).join(crate::messages::DIR_NAME)
}

/// The one refusal for an idea conversation a caller may not reach.
pub fn unreachable(addr: &str) -> String {
    format!("{addr} is not an idea conversation linked to a workspace this project belongs to (or that project is private)")
}

/// A conversation another agent reached by its address.
#[derive(Clone, Debug)]
pub struct Reached {
    pub addr: IdeaAddress,
    pub conv: ideasessions::Conversation,
}

/// The conversation `addr` names, for a caller in the registered project at
/// `from_root`: the conversation is in the ideas folder `ideas` under the
/// idea the address names, and a workspace in `ws_file` links that idea (by
/// its live id, so a merge follows it) and holds the project, which is not
/// private. Every refusal is [`unreachable`]'s.
pub fn reach_at(ideas: &Path, ws_file: &Path, reg: &crate::registry::Registry, addr: &IdeaAddress, from_root: &str) -> Result<Reached, String> {
    let no = || unreachable(&addr.text());
    let e = reg.by_root(from_root).filter(|e| !e.private).ok_or_else(no)?;
    if ideasessions::idea_of_conv(ideas, &addr.conv).as_deref() != Some(addr.idea.as_str()) {
        return Err(no());
    }
    let conv = ideasessions::find_at(ideas, &addr.idea, &addr.conv).map_err(|_| no())?;
    let idx = crate::ideas::list_at(ideas).map_err(|_| no())?;
    let live = idx.resolve(&addr.idea).ok().and_then(|d| d.id.clone()).ok_or_else(no)?;
    let live_of = |x: &String| idx.resolve(x).ok().and_then(|d| d.id.clone());
    let linked = crate::workspaces::read_at(ws_file)
        .map_err(|_| no())?
        .workspaces
        .into_iter()
        .any(|w| w.ideas.iter().any(|x| *x == live || live_of(x).as_deref() == Some(live.as_str())) && w.projects.iter().any(|p| p.root == e.root));
    if !linked {
        return Err(no());
    }
    Ok(Reached { addr: addr.clone(), conv })
}

/// What the conversation's Claude is doing, read from the probes like a
/// workspace chat's.
pub fn activity(probes: &[crate::agent::ClaudeProbe], conv: &str) -> crate::activity::Activity {
    let session = ideasessions::session_name(conv);
    match probes.iter().filter(|p| p.is_interactive_cli()).find(|p| p.session() == Some(session.as_str())) {
        Some(p) => crate::activity::Activity {
            provider: Some(crate::provider::CLAUDE.id),
            state: crate::activity::claude_state(&crate::agent::effective_state(p)),
            last_done: None,
            session: Some(session),
            reason: None,
        },
        None => crate::activity::Activity::none(),
    }
}

/// Whether the conversation at `addr` takes the reports of a place of the
/// project at `from_root` that it started: reachable from that project (the
/// user's files) and its Claude runs. The snapshot's `lineage.reports_to`
/// asks this; the MCP `report` asks the same two things.
pub fn takes_reports(from_root: &str, addr: &str, probes: &[crate::agent::ClaudeProbe]) -> bool {
    let Some(a) = IdeaAddress::parse(addr) else { return false };
    let reg = crate::registry::read_lenient();
    reach_at(&crate::ideas::dir(), &crate::workspaces::path(), &reg, &a, from_root)
        .is_ok_and(|r| crate::lineage::counts_as_live(activity(probes, &r.conv.id).state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_round_trips_and_only_its_shape_parses() {
        let (i, c) = (crate::ulid::new(), crate::ulid::new());
        let a = IdeaAddress::of(&i, &c);
        assert_eq!(IdeaAddress::parse(&a.text()), Some(a.clone()));
        assert_eq!(IdeaAddress::parse(&format!("  {}  ", a.text())), Some(a));
        for bad in ["idea:x/y", "idea:", "idea:/", "worktrees:kid", "(main)", &format!("workspace:{i}/{c}")] {
            assert_eq!(IdeaAddress::parse(bad), None, "{bad}");
        }
        assert!(IdeaAddress::claims("idea:x/y") && !IdeaAddress::claims("idea-x") && !IdeaAddress::claims("kid"));
    }

    #[test]
    fn the_inbox_is_in_the_engine_half_and_the_owners_alone() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("wt-ideainbox-{}", crate::ulid::new()));
        let d = inbox_at(&root).unwrap();
        assert_eq!(d, inbox_path(&root));
        assert!(d.starts_with(root.join(crate::wsfolder::ENGINE_DIR)));
        let mode = std::fs::metadata(d.parent().unwrap()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        // A link where the folder should be is refused.
        let linked = std::env::temp_dir().join(format!("wt-ideainbox-l-{}", crate::ulid::new()));
        std::fs::create_dir_all(linked.join(crate::wsfolder::ENGINE_DIR)).unwrap();
        std::os::unix::fs::symlink("/tmp", linked.join(crate::wsfolder::ENGINE_DIR).join(INBOX_DIR)).unwrap();
        assert!(inbox_at(&linked).is_err());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&linked);
    }
}
