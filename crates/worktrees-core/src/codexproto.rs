//! The Codex app-server protocol we depend on, pinned per Codex version, and
//! the check that fails when an upgrade breaks it.
//!
//! `codex app-server generate-json-schema` prints the protocol Codex's own IDE
//! extension uses. worktrees prefers it to reading Codex's screen, so what it
//! relies on (the methods, and the properties of the messages it reads and
//! writes) is pinned in `tests/fixtures/codex-appserver/<version>/schema-
//! digest.json`, and [`drift`] says what an installed Codex no longer offers.
//!
//! A change is a DRIFT only when it can break a client written against the
//! pinned shape: a method gone, a property gone, or a property that is now
//! required. New methods and new optional properties are the protocol growing
//! (0.160.1 → 0.174.0 only grew: 104 → 110 requests, no definition removed).
//! The error `code` is not in this list on purpose: `modelNotFound` did not
//! exist in 0.160.1, so code that reads `codexErrorInfo` treats it as a
//! refinement of "the turn failed", never as the only signal.

use serde_json::Value;
use std::collections::BTreeSet;

/// The digest of the protocol as `generate-json-schema` wrote it into `dir`
/// (`ClientRequest.json`, `ServerRequest.json`, `ServerNotification.json`,
/// and the definitions in `codex_app_server_protocol.v2.schemas.json` or the
/// per-message files), for the messages `pinned` names.
pub fn digest_of(dir: &std::path::Path, pinned: &Value) -> Result<Value, String> {
    let read = |f: &str| -> Result<Value, String> {
        let p = dir.join(f);
        let t = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
    };
    let mut methods = serde_json::Map::new();
    for f in ["ClientRequest", "ServerRequest", "ServerNotification"] {
        let d = read(&format!("{f}.json"))?;
        let mut names: Vec<String> = d["oneOf"]
            .as_array()
            .map(|a| a.iter().filter_map(|o| o["properties"]["method"]["enum"][0].as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        names.sort();
        methods.insert(f.into(), names.into());
    }
    let defs = read("codex_app_server_protocol.v2.schemas.json")?;
    let defs = &defs["definitions"];
    let mut used = serde_json::Map::new();
    for name in pinned["used"].as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() {
        let found = if defs.get(&name).is_some() { Some(defs[&name].clone()) } else { read(&format!("{name}.json")).ok() };
        let Some(x) = found else { continue };
        let keys = |k: &str| -> Value {
            let mut v: Vec<String> = match &x[k] {
                Value::Object(o) => o.keys().cloned().collect(),
                Value::Array(a) => a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect(),
                _ => Vec::new(),
            };
            v.sort();
            v.into()
        };
        used.insert(name, serde_json::json!({ "props": keys("properties"), "required": keys("required") }));
    }
    Ok(serde_json::json!({ "methods": methods, "used": used }))
}

fn set(v: &Value) -> BTreeSet<String> {
    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// What the `current` protocol no longer offers a client written against
/// `pinned`. Empty: compatible (it may have grown).
pub fn drift(pinned: &Value, current: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for f in ["ClientRequest", "ServerRequest", "ServerNotification"] {
        for gone in set(&pinned["methods"][f]).difference(&set(&current["methods"][f])) {
            out.push(format!("{f}: method `{gone}` is gone"));
        }
    }
    for (name, was) in pinned["used"].as_object().into_iter().flatten() {
        let Some(now) = current["used"].get(name) else {
            out.push(format!("`{name}` is gone"));
            continue;
        };
        for gone in set(&was["props"]).difference(&set(&now["props"])) {
            out.push(format!("`{name}`: property `{gone}` is gone"));
        }
        for newly in set(&now["required"]).difference(&set(&was["required"])) {
            out.push(format!("`{name}`: `{newly}` is now required"));
        }
    }
    out
}

/// The newest pinned digest (the version a launch is checked against).
pub const PINNED_DIGEST: &str = include_str!("../tests/fixtures/codex-appserver/0.174.0/schema-digest.json");

/// Ask the INSTALLED codex (`bin`) for its schema, never the network, and say
/// what it no longer offers a client written against the pin. `Err` when the
/// schema could not be produced: a launch then falls back to the screen path,
/// saying so.
pub fn installed_drift(bin: &str) -> Result<Vec<String>, String> {
    let pinned: Value = serde_json::from_str(PINNED_DIGEST).map_err(|e| e.to_string())?;
    // A random name, 0700, and `create_dir`, which refuses one that exists.
    let dir = {
        use std::os::unix::fs::DirBuilderExt;
        let mut seed = [0u8; 8];
        std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut seed)).map_err(|e| format!("no randomness: {e}"))?;
        let name: String = seed.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("wt-codexproto-{name}"));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        dir
    };
    let out = crate::childenv::command(bin).args(["app-server", "generate-json-schema", "--out"]).arg(&dir).output();
    let res = match out {
        Ok(o) if o.status.success() => digest_of(&dir, &pinned).map(|now| drift(&pinned, &now)),
        Ok(o) => Err(format!("schema: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("schema: {e}")),
    };
    let _ = std::fs::remove_dir_all(&dir);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINNED: &str = PINNED_DIGEST;

    fn pinned() -> Value {
        serde_json::from_str(PINNED).unwrap()
    }

    #[test]
    fn the_pinned_digest_covers_what_we_use() {
        let p = pinned();
        assert_eq!(p["codex"], "0.174.0");
        for m in ["thread/start", "thread/resume", "thread/loaded/list", "thread/turns/list", "turn/start", "turn/steer", "turn/interrupt", "model/list", "account/rateLimits/read", "initialize"] {
            assert!(set(&p["methods"]["ClientRequest"]).contains(m), "{m}");
        }
        for m in ["item/commandExecution/requestApproval", "item/fileChange/requestApproval", "item/tool/requestUserInput"] {
            assert!(set(&p["methods"]["ServerRequest"]).contains(m), "{m}");
        }
        for m in ["thread/status/changed", "turn/completed", "serverRequest/resolved", "thread/queue/changed"] {
            assert!(set(&p["methods"]["ServerNotification"]).contains(m), "{m}");
        }
        assert!(p["missing"].as_array().is_some_and(Vec::is_empty), "every pinned message was found");
    }

    #[test]
    fn an_identical_or_grown_protocol_is_not_drift() {
        let p = pinned();
        assert!(drift(&p, &p).is_empty());
        let mut grown = p.clone();
        grown["methods"]["ClientRequest"].as_array_mut().unwrap().push("a/new".into());
        grown["used"]["TurnStartParams"]["props"].as_array_mut().unwrap().push("extra".into());
        assert!(drift(&p, &grown).is_empty(), "growth is the protocol growing");
    }

    #[test]
    fn a_removed_method_or_property_or_a_new_required_one_is_drift() {
        let p = pinned();
        let mut a = p.clone();
        a["methods"]["ClientRequest"] = Value::Array(
            a["methods"]["ClientRequest"].as_array().unwrap().iter().filter(|m| *m != "turn/steer").cloned().collect(),
        );
        assert_eq!(drift(&p, &a), vec!["ClientRequest: method `turn/steer` is gone".to_string()]);
        let mut b = p.clone();
        b["used"]["TurnStartParams"]["props"] = Value::Array(
            b["used"]["TurnStartParams"]["props"].as_array().unwrap().iter().filter(|m| *m != "effort").cloned().collect(),
        );
        assert_eq!(drift(&p, &b), vec!["`TurnStartParams`: property `effort` is gone".to_string()]);
        let mut c = p.clone();
        c["used"]["TurnStartParams"]["required"].as_array_mut().unwrap().push("model".into());
        assert_eq!(drift(&p, &c), vec!["`TurnStartParams`: `model` is now required".to_string()]);
        let mut d = p.clone();
        d["used"].as_object_mut().unwrap().remove("Turn");
        assert_eq!(drift(&p, &d), vec!["`Turn` is gone".to_string()]);
    }

    /// The manual check (`docs/codex-manual-checks.md`): run on every Codex
    /// upgrade. It asks the INSTALLED codex for its schema, never the network.
    /// `cargo test -p worktrees-core installed_codex -- --ignored`
    #[test]
    #[ignore = "runs the installed codex; part of the upgrade check"]
    fn installed_codex_still_offers_the_pinned_protocol() {
        let Some(bin) = crate::profile::codex_bin() else { panic!("codex is not installed") };
        let dir = std::env::temp_dir().join(format!("wt-codexproto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out = std::process::Command::new(bin).args(["app-server", "generate-json-schema", "--out"]).arg(&dir).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let now = digest_of(&dir, &pinned()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let d = drift(&pinned(), &now);
        assert!(d.is_empty(), "Codex's app-server protocol drifted from 0.174.0: {d:#?}");
    }
}
