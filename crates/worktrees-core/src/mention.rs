//! How a place is NAMED inside a Claude session — the `@worktrees:place://…`
//! token the `@` menu completes and the nav drag inserts.
//!
//! This lives in core, and not in the MCP server that serves the resources,
//! because there are now TWO producers of the same token: `worktrees mcp`
//! (`resources/list`, which the client caches and matches a mention against by
//! exact string) and the app's nav drag. The client resolves a mention with
//! `find(r => r.uri === typed)` — first match wins, silently — so a second
//! implementation that drifted by one character would not error, it would
//! quietly reference the wrong place or nothing at all.
//!
//! The app therefore never builds this string: it asks the backend for the
//! finished token. That is deliberately the opposite of `dnd.ts::predictTier`,
//! which mirrors a core rule in TypeScript and needs `dnd-check.mjs` to catch
//! the drift; here there is nothing to mirror.

use std::path::Path;

use crate::model::PlaceRef;

/// The MCP server name a profile launch registers, verbatim (`profile.rs`
/// inserts the stanza under this key, and a profile launch adds
/// `--strict-mcp-config`, which drops any user-scope entry).
///
/// The SAME constant the setup wizard installs under — one name, one place.
pub const DEFAULT_SERVER: &str = crate::mcpsetup::SERVER_KEY;

/// Turn a slug into something that survives Claude Code's TWO @-mention rules.
///
/// `ops::slugify` is `s.replace('/', "-")` and nothing else, so every git-legal
/// branch character reaches a slug — and the client applies two different,
/// narrower filters to a mention:
///
///   * the menu's token charset, `/^@[\p{L}\p{N}\p{M}_\-./\\()[\]~:]*/u`, so a
///     uri containing `@ # % + = , ! &` cannot be typed-to-complete at all
///     (note `%` is excluded — percent-encoding is NOT a way out); and
///   * the submit-time extractor, `/…@([^\s]+:[^\s]+)\b/g`, whose trailing `\b`
///     drops any uri that does not END on a word character.
///
/// `(` and `)` pass the first and fail the second, which is the worst case:
/// `place://(main)` completes in the menu and then silently resolves to
/// nothing. So the output here is deliberately narrower than either rule.
///
/// Two known edges, both requiring a deliberately strange branch name and
/// neither fixable without a general-category table: enclosed alphanumerics
/// (`Ⓐ`) satisfy `is_alphanumeric` but not the menu's `\p{L}\p{N}\p{M}`, and a
/// combining mark is the reverse, so a decomposed `café` folds to `cafe`.
pub fn safe_uri_part(slug: &str) -> String {
    let mut out = String::with_capacity(slug.len());
    for c in slug.chars() {
        // `is_alphanumeric`, not `is_ascii_alphanumeric`: both client rules
        // admit a Cyrillic or CJK slug MID-uri, and folding those to `-` turned
        // every non-ASCII place into `place`, `place-2`, … — names that
        // identify nothing and renumber whenever a sibling appears.
        if c.is_alphanumeric() || c == '_' || c == '.' || c == '-' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches(|c: char| c == '-' || c == '.');
    if trimmed.is_empty() {
        return "place".to_string();
    }
    // The LAST character is the one rule that stays ASCII: JavaScript's `\b` is
    // ASCII even under the `u` flag, so a uri ending in a non-ASCII letter fails
    // the submit extractor exactly the way `wip-` does. `_` is a word character
    // in both of the client's charsets.
    match trimmed.chars().next_back() {
        Some(c) if c.is_ascii_alphanumeric() || c == '_' => trimmed.to_string(),
        _ => format!("{trimmed}_"),
    }
}

/// `place://…` uris for a whole index, deduplicated.
///
/// Two slugs can sanitise to one uri (`feat/x` and `feat-x` both give
/// `feat-x`), and the client takes the FIRST match, so collisions are broken
/// here, in the index's own order (main first, then glob order).
///
/// Pass one reserves every slug that needs no sanitising, because suffixing
/// naively re-created the bug this exists to close: dirs `wip`, `wip-`, `wip-2`
/// mapped to `wip`, `wip-2`, `wip-2-2`, so `place://wip-2` named the dir `wip-`
/// while the dir actually called `wip-2` answered to something else. It was
/// unstable too — creating `wip` renumbered `wip-`.
pub fn uri_map(places: &[PlaceRef]) -> Vec<(String, &PlaceRef)> {
    let mut used: std::collections::HashSet<String> = places
        .iter()
        .filter(|p| safe_uri_part(&p.slug) == p.slug)
        .map(|p| format!("place://{}", p.slug))
        .collect();
    let mut out = Vec::with_capacity(places.len());
    for p in places {
        let base = safe_uri_part(&p.slug);
        let clean = format!("place://{base}");
        if base == p.slug {
            // Reserved above. Two places cannot share a slug, so this is unique.
            out.push((clean, p));
            continue;
        }
        let mut uri = clean;
        let mut n = 2;
        while !used.insert(uri.clone()) {
            uri = format!("place://{base}-{n}");
            n += 1;
        }
        out.push((uri, p));
    }
    out
}

/// The uri for one slug within its own index, or `None` if that slug is not in
/// it. Resolved against the WHOLE index because a uri depends on its
/// neighbours: the same slug can be `place://main` or `place://main-2`
/// depending on who else exists.
pub fn uri_for(places: &[PlaceRef], slug: &str) -> Option<String> {
    uri_map(places).into_iter().find(|(_, p)| p.slug == slug).map(|(u, _)| u)
}

/// The name the Riverpup MCP server is registered under in this user's
/// `~/.claude.json`, if it is there.
///
/// Delegates to `mcpsetup::our_key`, which is the judgement the setup wizard's
/// status and install already use — "is this stanza ours" is one question and
/// must not have two answers. A profile launch does not consult this at all: it
/// writes its own stanza under [`DEFAULT_SERVER`] and passes
/// `--strict-mcp-config`, which drops user scope entirely.
pub fn server_name_in(user_claude_json: &serde_json::Value) -> Option<String> {
    crate::mcpsetup::our_key(user_claude_json)
}

/// The server name the session running in `into_slug` will actually have
/// registered — or why there is none, which is a real and reachable answer.
///
/// Three things decide it, and the obvious reading of the first is wrong:
///
///   * `--strict-mcp-config` (which drops user-scope servers) is added only
///     when the profile does NOT inherit global MCP (`profile.rs`'s
///     `if !p.inherit_global_mcp`). An earlier version of this claimed a
///     profile launch always drops user scope, and would have named the wrong
///     server for an inheriting profile.
///   * `worktrees_mcp: false` registers no stanza at all, so such a session has
///     no worktrees server to address however it was launched.
///   * an unprofiled session has only what `~/.claude.json` gives it, which may
///     be nothing.
///
/// Returning `Err` rather than guessing `worktrees` matters: a guessed name
/// produces a token that completes nowhere and expands to nothing, under a
/// notice that said the drop succeeded.
///
/// One limitation that cannot be fixed here: `profile_id` is a LAUNCH stamp, so
/// a session started by hand or adopted carries the previous launch's value (or
/// none). This is the best available answer, not a certain one.
pub fn server_name_for(
    repo: &str,
    into_slug: &str,
    user_claude_json: &Path,
) -> Result<String, String> {
    let user_scope = || {
        std::fs::read(user_claude_json)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .as_ref()
            .and_then(server_name_in)
    };
    let stamped = crate::store::read_lenient(repo)
        .places
        .get(into_slug)
        .and_then(|d| d.profile_id.clone());

    let Some(pid) = stamped else {
        return user_scope().ok_or_else(|| {
            "that session has no Riverpup MCP server \u{2014} add one from Settings \u{2192} Claude"
                .to_string()
        });
    };
    let profiles = crate::profile::read_lenient();
    let Some(p) = profiles.profiles.get(&pid) else {
        // A dangling stamp: the profile was deleted after launch. What the
        // session actually loaded is unknowable, so fall back rather than
        // assert either way.
        return user_scope().ok_or_else(|| {
            format!("that session was launched with profile '{pid}', which no longer exists")
        });
    };
    if p.worktrees_mcp {
        return Ok(DEFAULT_SERVER.to_string());
    }
    if p.inherit_global_mcp {
        return user_scope().ok_or_else(|| {
            format!("profile '{}' does not provide the Riverpup MCP server", p.name)
        });
    }
    Err(format!(
        "profile '{}' runs with --strict-mcp-config and no Riverpup MCP server",
        p.name
    ))
}

/// The whole token to type, e.g. `@worktrees:place://bug-fixes`.
///
/// Leading and trailing spaces are the CALLER's job — the submit extractor
/// requires whitespace (or start-of-input) before the `@`, and the app cannot
/// see the input buffer to know whether there already is any.
pub fn mention(server: &str, uri: &str) -> String {
    format!("@{server}:{uri}")
}

/// The uri of a place in ANOTHER registered project, as a session's server
/// lists it (cross-project P4): `place://<project>/<slug-part>`, where
/// `<slug-part>` is the place's uri within ITS project (`uri_map`), so two
/// projects' `place://main` stay distinct. A local uri never contains `/`
/// (`safe_uri_part` folds it), which is what makes the two forms unambiguous.
/// `/` passes both of the client's @-mention rules (see `safe_uri_part`).
///
/// The project segment is the registry name AS IS when it is a valid name
/// (`[A-Za-z0-9._-]`, which both client rules admit mid-uri), so two distinct
/// names can never fold into one segment; only a hand-edited, invalid name is
/// folded through `safe_uri_part`.
pub fn foreign_uri(project: &str, local_uri: &str) -> String {
    let part = local_uri.strip_prefix("place://").unwrap_or(local_uri);
    let seg = if crate::registry::valid_name(project).is_ok() { project.to_string() } else { safe_uri_part(project) };
    format!("place://{seg}/{part}")
}

/// The inverse: `Some((project_part, local_uri))` for a foreign uri, `None`
/// for a local one.
pub fn split_foreign_uri(uri: &str) -> Option<(&str, String)> {
    let rest = uri.strip_prefix("place://")?;
    let (project, part) = rest.split_once('/')?;
    (!project.is_empty() && !part.is_empty()).then(|| (project, format!("place://{part}")))
}

/// The plain-text ADDRESS a drag drops where an `@`-mention cannot work:
/// a place in another project (the session's server cannot resolve its
/// resource — cross-project §6.2), or any place dropped into a Codex or pi pane
/// (no `@`-resources there at all). `place <project>:<slug>`, or `place <slug>`
/// for an unregistered project's own place. Built here, beside `mention`, for
/// the same reason: two producers of one string drift.
///
/// An agent that reads it calls `place_status` with the address; on a server
/// too old for qualified addresses that fails LOUDLY ("no such place"), which
/// is why this, and not a token that would silently resolve to nothing, is
/// what a foreign drop types.
pub fn address(project: Option<&str>, slug: &str) -> String {
    match project {
        Some(p) => format!("place {p}:{slug}"),
        None => format!("place {slug}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foreign_uri_round_trips_and_never_collides_with_a_local_one() {
        let u = foreign_uri("beta", "place://lane-x");
        assert_eq!(u, "place://beta/lane-x");
        assert_eq!(split_foreign_uri(&u), Some(("beta", "place://lane-x".to_string())));
        assert_eq!(split_foreign_uri("place://lane-x"), None, "a local uri has no '/'");
        // A slug with '/' was folded by safe_uri_part, so it cannot look foreign.
        assert!(!safe_uri_part("feat/x").contains('/'));
        // A valid name is used as is: `my.app.` and `my.app` stay distinct.
        assert_ne!(foreign_uri("my.app.", "place://main"), foreign_uri("my.app", "place://main"));
        // A hand-edited, invalid name is folded rather than passed through.
        assert_eq!(foreign_uri("has space", "place://main"), "place://has-space/main");
    }

    #[test]
    fn an_address_is_the_qualified_form_place_status_takes() {
        assert_eq!(address(Some("beta"), "lane-x"), "place beta:lane-x");
        assert_eq!(address(Some("beta"), "(main)"), "place beta:(main)");
        assert_eq!(address(None, "lane-x"), "place lane-x");
    }

    fn p(slug: &str, is_main: bool) -> PlaceRef {
        PlaceRef {
            slug: slug.to_string(),
            path: format!("/tmp/{slug}"),
            branch: None,
            registered: true,
            is_main,
        }
    }

    #[test]
    fn a_uri_part_survives_both_of_the_clients_mention_rules() {
        assert_eq!(safe_uri_part("(main)"), "main", "parens must not reach a uri");
        assert_eq!(safe_uri_part("bug-fixes"), "bug-fixes");
        assert_eq!(safe_uri_part("feat/thing"), "feat-thing", "a slash is legal in a slug");
        assert_eq!(safe_uri_part("v1.2"), "v1.2", "a dot is fine mid-uri");
        assert_eq!(safe_uri_part("wip-"), "wip", "a trailing dash would fail \\b");
        assert_eq!(safe_uri_part("x."), "x", "so would a trailing dot");
        assert_eq!(safe_uri_part("a+b=c"), "a-b-c", "chars the MENU cannot type");
        assert_eq!(safe_uri_part("50%"), "50", "percent-encoding is not available either");
        assert_eq!(safe_uri_part("!!!"), "place", "never empty");
        assert_eq!(safe_uri_part("\u{444}\u{443}\u{43d}"), "\u{444}\u{443}\u{43d}_", "a Cyrillic slug keeps its name");
        assert_eq!(safe_uri_part("caf\u{e9}-x"), "caf\u{e9}-x", "\u{2026}and only pays for the trailing rule");
        for s in ["(main)", "feat/x", "a+b", "wip-", "50%", "!!!", "\u{444}\u{443}\u{43d}", "\u{65e5}\u{672c}\u{8a9e}"] {
            let u = safe_uri_part(s);
            assert!(
                u.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '-'),
                "{s} -> {u} left a character outside the safe set"
            );
            let last = u.chars().last().unwrap();
            assert!(last.is_ascii_alphanumeric() || last == '_', "{s} -> {u} ends on a non-word char");
        }
    }

    #[test]
    fn colliding_slugs_get_distinct_uris_and_a_clean_slug_keeps_its_name() {
        let places = vec![p("(main)", true), p("main", false), p("feat/x", false), p("feat-x", false)];
        let got: Vec<String> = uri_map(&places).into_iter().map(|(u, _)| u).collect();
        assert_eq!(
            got,
            vec!["place://main-2", "place://main", "place://feat-x-2", "place://feat-x"],
            "a slug that needs no sanitising keeps its own name; the dirty one moves"
        );

        // The regression that made the two-pass reservation necessary.
        let shadow = vec![p("wip", false), p("wip-", false), p("wip-2", false)];
        let pairs: Vec<(String, String)> =
            uri_map(&shadow).into_iter().map(|(u, r)| (u, r.slug.clone())).collect();
        for (uri, slug) in &pairs {
            if let Some(bare) = uri.strip_prefix("place://") {
                assert!(
                    bare == slug || shadow.iter().all(|p| p.slug != *bare),
                    "{uri} reads as the dir {bare:?} but resolves to {slug:?}"
                );
            }
        }
        for got in [
            uri_map(&places).into_iter().map(|(u, _)| u).collect::<Vec<_>>(),
            pairs.iter().map(|(u, _)| u.clone()).collect::<Vec<_>>(),
        ] {
            let uniq: std::collections::HashSet<&String> = got.iter().collect();
            assert_eq!(uniq.len(), got.len(), "uris must be unique: {got:?}");
        }
    }

    /// The drag and `resources/list` must produce the SAME string for the same
    /// place — the client matches a mention by exact equality, so a one-character
    /// difference is a silent miss, not an error.
    #[test]
    fn uri_for_agrees_with_the_served_list() {
        let places = vec![p("(main)", true), p("main", false), p("feat/x", false)];
        for (served, r) in uri_map(&places) {
            assert_eq!(
                uri_for(&places, &r.slug).as_deref(),
                Some(served.as_str()),
                "the drag's uri for {:?} diverged from the one the server serves",
                r.slug
            );
        }
        assert_eq!(uri_for(&places, "nope"), None);
    }

    #[test]
    fn the_server_name_is_found_by_command_not_by_key() {
        let j = serde_json::json!({ "mcpServers": {
            "other": { "command": "/usr/bin/something", "args": ["mcp"] },
            "wt":    { "command": "/Users/x/.local/bin/riverpup", "args": ["mcp", "--mutations"] },
        }});
        assert_eq!(server_name_in(&j).as_deref(), Some("wt"), "a renamed server is still ours");

        // `riverpup` the binary, but not the MCP subcommand.
        let not_mcp = serde_json::json!({ "mcpServers": {
            "x": { "command": "/usr/local/bin/riverpup", "args": ["ls"] },
        }});
        assert_eq!(server_name_in(&not_mcp), None);
        // Worktrees' server is another program's, under any key.
        let worktrees = serde_json::json!({ "mcpServers": {
            "worktrees": { "command": "/Users/x/.local/bin/worktrees", "args": ["mcp", "--mutations"] },
        }});
        assert_eq!(server_name_in(&worktrees), None);
        assert_eq!(server_name_in(&serde_json::json!({})), None);
        assert_eq!(server_name_in(&serde_json::Value::Null), None);
    }

    /// The rule that was WRONG first: a profile launch does not always drop
    /// user scope (`--strict-mcp-config` is conditional on `inherit_global_mcp`)
    /// and a profile can provide no worktrees server at all, which must be said
    /// rather than guessed.
    #[test]
    fn the_server_name_follows_what_the_profile_actually_registers() {
        let dir = std::env::temp_dir().join(format!("wt-mention-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let repo = dir.to_string_lossy().to_string();
        let user = dir.join("claude.json");
        std::fs::write(
            &user,
            serde_json::json!({ "mcpServers": {
                "wt": { "command": "/Users/x/.local/bin/riverpup", "args": ["mcp"] }
            }})
            .to_string(),
        )
        .unwrap();

        // Unprofiled: whatever the user registered themselves.
        assert_eq!(server_name_for(&repo, "plain", &user).as_deref(), Ok("wt"));

        // Unprofiled with nothing registered is an ERROR, not a guess: a guessed
        // name expands to nothing under a notice that said it worked.
        let empty = dir.join("empty.json");
        std::fs::write(&empty, "{}").unwrap();
        assert!(server_name_for(&repo, "plain", &empty).is_err());

        // A dangling stamp falls back rather than asserting either way.
        crate::store::edit(&repo, "ghost", |d| d.profile_id = Some("gone".into())).unwrap();
        assert_eq!(server_name_for(&repo, "ghost", &user).as_deref(), Ok("wt"));
        assert!(server_name_for(&repo, "ghost", &empty).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mention_is_shaped_the_way_the_client_parses_it() {
        let m = mention(DEFAULT_SERVER, "place://bug-fixes");
        assert_eq!(m, "@riverpup:place://bug-fixes");
        // The client splits on the FIRST colon: server, then the rest as uri.
        let (server, uri) = m[1..].split_once(':').expect("a mention carries a colon");
        assert_eq!(server, "riverpup");
        assert_eq!(uri, "place://bug-fixes");
        assert!(!m.contains(char::is_whitespace), "whitespace would end the token");
    }
}
