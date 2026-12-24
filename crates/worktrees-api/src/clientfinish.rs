//! The silent finish of a lane a client of the MCP endpoint started
//! (`docs/proposals/remote-mcp.md`). `(main)` is not told of it, because the
//! lane is not `(main)`'s, and nothing can wake a client; so the poll files one
//! line in the client's own inbox (`clientinbox::tell_finish`).

use std::collections::HashSet;

use worktrees_core::clientinbox::{self, ClientAddress};
use worktrees_core::lanefinish::Finish;

/// The finishes this poll has settled, so a quiet tick reads no log. The log
/// itself remembers across a restart.
#[derive(Default)]
pub struct Told(HashSet<String>);

impl Told {
    /// `views`: each project's root and its lanes' unreported finishes.
    pub fn tick(&mut self, views: &[(String, Vec<Finish>)]) {
        for (root, finishes) in views {
            for f in finishes.iter().filter(|f| ClientAddress::claims(&f.reports_to)) {
                let id = format!("{root}|{}|{}", f.reports_to, f.id());
                if self.0.contains(&id) {
                    continue;
                }
                match clientinbox::tell_finish(root, f) {
                    Ok(_) => {
                        self.0.insert(id);
                    }
                    Err(e) => crate::log::log("warn", &format!("client finish: {}: {e}", f.lane)),
                }
            }
        }
        // Gone from the views: settled, or too old to be news.
        let now: HashSet<String> = views.iter().flat_map(|(root, fs)| fs.iter().map(move |f| format!("{root}|{}|{}", f.reports_to, f.id()))).collect();
        self.0.retain(|id| now.contains(id));
    }
}
