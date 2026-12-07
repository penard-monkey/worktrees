//! Which Codex models exist, read from Codex's own list, never from a table
//! of names kept here.
//!
//! Codex renames its models every few months (the incident of 2026-12-06: a
//! lane asked for `astra`, which is not a slug, and Codex printed an error in a
//! pane nobody was reading). worktrees therefore holds NO model or effort name:
//! it reads `$CODEX_HOME/models_cache.json`, which Codex refreshes itself, at
//! every launch (the app-server's `model/list` answers the same question when a
//! lane's server is up; see `docs/proposals/codex-lane-launch-errors.md`).
//! This module only interprets what the list says.
//!
//! A list that is missing, unparsable or empty is NOT a reason to refuse:
//! [`resolve`] then lets the word through with a warning, and the failed-start
//! check (`codex::Turn::Failed`) is what catches a refusal.

use serde_json::Value;

/// One model, as `models_cache.json` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexModel {
    pub slug: String,
    pub display_name: String,
    /// `visibility` was `list` (what Codex's own picker offers).
    pub visible: bool,
    /// Codex's picker order: smaller is better.
    pub priority: i64,
    /// The named successor of a retiring model.
    pub upgrade: Option<String>,
    pub levels: Vec<String>,
    pub default_level: Option<String>,
}

impl CodexModel {
    /// The word a slug ends with: `gpt-6.2-astra` → `astra`.
    pub fn family(&self) -> &str {
        self.slug.rsplit('-').next().unwrap_or(&self.slug)
    }
}

/// The catalog in `text`; empty when it does not parse.
pub fn parse(text: &str) -> Vec<CodexModel> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let mut out: Vec<CodexModel> = v["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let slug = m["slug"].as_str()?.to_string();
            Some(CodexModel {
                display_name: m["display_name"].as_str().unwrap_or(&slug).to_string(),
                visible: m["visibility"].as_str() == Some("list"),
                priority: m["priority"].as_i64().unwrap_or(i64::MAX),
                upgrade: m["upgrade"]["model"].as_str().map(str::to_string),
                levels: m["supported_reasoning_levels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| l["effort"].as_str().map(str::to_string))
                    .collect(),
                default_level: m["default_reasoning_level"].as_str().map(str::to_string),
                slug,
            })
        })
        .collect();
    out.sort_by_key(|m| m.priority);
    out
}

/// Codex's cache, read now. Empty when there is none.
pub fn catalog() -> Vec<CodexModel> {
    let path = crate::codex::codex_home().join("models_cache.json");
    std::fs::read_to_string(path).map(|t| parse(&t)).unwrap_or_default()
}

/// The model a word names, and what to tell the caller about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub slug: String,
    /// Said whenever the word was not already the slug (`astra → gpt-6.2-astra`).
    pub note: Option<String>,
}

fn offered(cat: &[CodexModel]) -> String {
    cat.iter().filter(|m| m.visible).map(|m| m.slug.as_str()).collect::<Vec<_>>().join(", ")
}

/// Resolve `word` against `cat`:
/// 1. an exact slug, or a display name, either case-insensitively;
/// 2. a family word (`astra`) → the best-priority VISIBLE model of that family;
/// 3. a hidden model → its `upgrade` successor, said; refused with none;
/// 4. anything else → refused, naming the visible models.
///
/// An empty catalog resolves to the word itself with a warning.
pub fn resolve(word: &str, cat: &[CodexModel]) -> Result<Resolved, String> {
    let w = word.trim();
    if cat.is_empty() {
        return Ok(Resolved {
            slug: w.to_string(),
            note: Some("worktrees could not read Codex's model list, so the model was passed as given; Codex will say if it refuses it".into()),
        });
    }
    let lc = w.to_ascii_lowercase();
    let exact = cat.iter().find(|m| m.slug.eq_ignore_ascii_case(w)).or_else(|| cat.iter().find(|m| m.display_name.eq_ignore_ascii_case(w)));
    if let Some(m) = exact {
        let mut m = m;
        let mut hops = 0;
        let mut said = None;
        while !m.visible {
            let next = m.upgrade.as_deref().and_then(|u| cat.iter().find(|c| c.slug == u)).filter(|_| hops < 4);
            let Some(next) = next else {
                return Err(format!("Codex's {} is retired or hidden and has no successor. Offered: {}", m.slug, offered(cat)));
            };
            said.get_or_insert_with(|| format!("{} is retiring", m.slug));
            m = next;
            hops += 1;
        }
        let note = match (said, m.slug.eq_ignore_ascii_case(w) || m.display_name.eq_ignore_ascii_case(w)) {
            (Some(s), _) => Some(format!("{s}; using {}", m.slug)),
            (None, false) => Some(format!("{w} → {}", m.slug)),
            (None, true) => (m.slug != w).then(|| format!("{w} → {}", m.slug)),
        };
        return Ok(Resolved { slug: m.slug.clone(), note });
    }
    if let Some(m) = cat.iter().filter(|m| m.visible && m.family().eq_ignore_ascii_case(&lc)).min_by_key(|m| m.priority) {
        return Ok(Resolved { slug: m.slug.clone(), note: Some(format!("{w} → {} (Codex's top {} model)", m.slug, m.family())) });
    }
    let near: Vec<&str> = cat.iter().filter(|m| m.visible && !lc.is_empty() && m.slug.contains(&lc)).map(|m| m.slug.as_str()).collect();
    let hint = if near.is_empty() { String::new() } else { format!(" Did you mean {}?", near.join(" or ")) };
    Err(format!("Codex does not offer '{w}'.{hint} Offered: {}", offered(cat)))
}

/// Whether `effort` is one `model` supports. Never refuses when the list
/// cannot say (no catalog, or the model is not in it).
pub fn check_effort(slug: &str, effort: &str, cat: &[CodexModel]) -> Result<(), String> {
    if effort.is_empty() || !effort.chars().all(|c| c.is_ascii_alphanumeric()) || effort.len() > 20 {
        return Err("effort must be one word of letters and digits".into());
    }
    let Some(m) = cat.iter().find(|m| m.slug == slug) else { return Ok(()) };
    if m.levels.is_empty() || m.levels.iter().any(|l| l == effort) {
        return Ok(());
    }
    Err(format!("{slug} offers effort {}; not '{effort}'", m.levels.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Codex 0.174.0's list, as captured. The tests name models only because
    /// the fixture is pinned to that version; no code does.
    fn cat() -> Vec<CodexModel> {
        parse(include_str!("../tests/fixtures/codex-models/0.174.0/models_cache.json"))
    }

    #[test]
    fn the_catalog_is_read_in_picker_order() {
        let c = cat();
        assert!(c.len() >= 10);
        assert!(c.windows(2).all(|w| w[0].priority <= w[1].priority));
        let first = &c[0];
        assert!(first.visible && !first.levels.is_empty());
        assert!(c.iter().any(|m| !m.visible && m.upgrade.is_some()), "a retiring model names its successor");
        assert!(parse("not json").is_empty() && parse("{}").is_empty());
    }

    #[test]
    fn an_exact_slug_or_display_name_resolves_without_a_note() {
        let c = cat();
        let top = c.iter().find(|m| m.visible).unwrap();
        assert_eq!(resolve(&top.slug, &c).unwrap(), Resolved { slug: top.slug.clone(), note: None });
        let by_name = resolve(&top.display_name.to_uppercase(), &c).unwrap();
        assert_eq!(by_name.slug, top.slug);
        assert!(by_name.note.is_some(), "a display name is announced: {by_name:?}");
    }

    #[test]
    fn a_family_word_takes_the_best_visible_model_and_says_so() {
        let c = cat();
        let r = resolve("astra", &c).unwrap();
        let best = c.iter().filter(|m| m.visible && m.family() == "astra").min_by_key(|m| m.priority).unwrap();
        assert_eq!(r.slug, best.slug);
        assert!(r.note.as_deref().unwrap().starts_with(&format!("astra → {}", best.slug)), "{r:?}");
        assert_eq!(resolve("ASTRA", &c).unwrap().slug, best.slug, "case-insensitive");
        // A family with several visible models takes the best priority, not the first listed by name.
        let mut shuffled = c.clone();
        shuffled.reverse();
        assert_eq!(resolve("astra", &shuffled).unwrap().slug, best.slug);
    }

    #[test]
    fn a_hidden_model_follows_its_successor_or_is_refused() {
        let c = cat();
        let retiring = c.iter().find(|m| !m.visible && m.upgrade.is_some()).unwrap();
        let r = resolve(&retiring.slug, &c).unwrap();
        assert_eq!(&r.slug, retiring.upgrade.as_ref().unwrap());
        assert!(r.note.as_deref().unwrap().contains("is retiring"), "{r:?}");
        let orphan = c.iter().find(|m| !m.visible && m.upgrade.is_none()).unwrap();
        let e = resolve(&orphan.slug, &c).unwrap_err();
        assert!(e.contains("no successor") && e.contains("Offered:"), "{e}");
    }

    #[test]
    fn an_unknown_word_is_refused_naming_the_offered_models() {
        let c = cat();
        let e = resolve("nonesuch", &c).unwrap_err();
        assert!(e.starts_with("Codex does not offer 'nonesuch'.") && e.contains(&c.iter().find(|m| m.visible).unwrap().slug), "{e}");
        let near = resolve("6.1", &c).unwrap_err();
        assert!(near.contains("Did you mean"), "{near}");
    }

    #[test]
    fn a_missing_catalog_never_blocks_a_launch() {
        let r = resolve("whatever", &[]).unwrap();
        assert_eq!(r.slug, "whatever");
        assert!(r.note.unwrap().contains("could not read"));
    }

    #[test]
    fn an_effort_is_checked_against_the_models_own_levels() {
        let c = cat();
        let m = c.iter().find(|m| m.visible && !m.levels.contains(&"ultra".to_string())).unwrap();
        assert!(check_effort(&m.slug, &m.levels[0], &c).is_ok());
        let e = check_effort(&m.slug, "ultra", &c).unwrap_err();
        assert!(e.contains("offers effort") && e.contains("not 'ultra'"), "{e}");
        assert!(check_effort("unknown-model", "ultra", &c).is_ok(), "cannot say, so never refuse");
        assert!(check_effort(&m.slug, "ultra", &[]).is_ok());
        assert!(check_effort(&m.slug, "x y", &c).is_err());
    }
}
