//! Test helpers for extensions: run a request through a handler the way Volant does, and check the
//! code against its manifest so a planned URL, a preference or a filter cannot drift from what the
//! owner approves and Volant shows.
use crate::{handle, manifest_permits, Reply, Request};

/// The handler's reply to `request`, as the JSON Volant would read.
pub fn run(handler: fn(&Request) -> Result<Reply, String>, request: serde_json::Value) -> serde_json::Value {
    serde_json::from_str(&handle(request.to_string().as_bytes(), handler)).expect("the kit always encodes JSON")
}

/// The rows of the handler's reply to `request`; empty when the reply has none.
pub fn items(handler: fn(&Request) -> Result<Reply, String>, request: serde_json::Value) -> Vec<serde_json::Value> {
    run(handler, request)["items"].as_array().cloned().unwrap_or_default()
}

/// Panics unless every URL is one Volant would fetch for `manifest` (https on the default port to a
/// declared host), and every preference and filter id the manifest declares appears in `source` as a
/// string literal, so the code reads what Settings offers. Pass `include_str!("../manifest.json")`,
/// `include_str!("lib.rs")` and the URLs the extension plans for a spread of queries.
pub fn check_manifest(manifest: &str, source: &str, urls: &[String]) {
    for url in urls {
        assert!(manifest_permits(manifest, url), "{url} is not on a host the manifest declares");
    }
    let manifest: serde_json::Value = serde_json::from_str(manifest).expect("manifest.json is JSON");
    for list in ["preferences", "filters"] {
        for entry in manifest[list].as_array().into_iter().flatten() {
            let id = entry["id"].as_str().unwrap_or_else(|| panic!("a {list} entry has no id"));
            assert!(source.contains(&format!("\"{id}\"")), "the manifest declares {list} id {id:?}, which the code never names");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"hosts":["example.com"],"preferences":[{"id":"limit"}],"filters":[{"id":"new"}]}"#;

    #[test]
    fn a_manifest_check_passes_when_code_and_manifest_agree() {
        check_manifest(MANIFEST, r#"p.number("limit", 1.0); Some("new")"#, &["https://example.com/a".into()]);
    }

    #[test]
    #[should_panic(expected = "not on a host")]
    fn an_undeclared_host_fails() {
        check_manifest(MANIFEST, r#""limit" "new""#, &["https://other.example/a".into()]);
    }

    #[test]
    #[should_panic(expected = "never names")]
    fn an_unread_preference_fails() {
        check_manifest(MANIFEST, r#""new""#, &[]);
    }
}
