//! Test helpers for extensions: run a request through a handler the way Volant does, and check the
//! code against its manifest so a planned URL, a preference or a filter cannot drift from what the
//! owner approves and Volant shows.
use crate::{handle, manifest_permits, Reply, Request};

const TEST_MODULE: &str = "#[cfg(test)]";

/// The handler's reply to `request`, as the JSON Volant would read.
pub fn run(handler: fn(&Request) -> Result<Reply, String>, request: serde_json::Value) -> serde_json::Value {
    serde_json::from_str(&handle(request.to_string().as_bytes(), handler)).expect("the kit always encodes JSON")
}

/// The rows of the handler's reply to `request`; empty when the reply has none.
pub fn items(handler: fn(&Request) -> Result<Reply, String>, request: serde_json::Value) -> Vec<serde_json::Value> {
    run(handler, request)["items"].as_array().cloned().unwrap_or_default()
}

/// Panics unless every URL is one Volant would fetch for `manifest` (https on the default port to a
/// declared host), and every preference id and filter id the manifest declares appears in the code
/// before its `#[cfg(test)]` module as a string literal, so the code reads what Settings and the
/// dropdown offer. The first filter is the default, which code may handle as the fallback without
/// naming it. Pass `include_str!("../manifest.json")`, `include_str!("lib.rs")` and the URLs the
/// extension plans for a spread of queries.
pub fn check_manifest(manifest: &str, source: &str, urls: &[String]) {
    for url in urls {
        assert!(manifest_permits(manifest, url), "{url} is not on a host the manifest declares");
    }
    let source = source.split(TEST_MODULE).next().unwrap_or_default();
    let manifest: serde_json::Value = serde_json::from_str(manifest).expect("manifest.json is JSON");
    for (list, skip) in [("preferences", 0), ("filters", 1)] {
        for entry in manifest[list].as_array().into_iter().flatten().skip(skip) {
            let id = entry["id"].as_str().unwrap_or_else(|| panic!("a {list} entry has no id"));
            assert!(source.contains(&format!("\"{id}\"")), "the manifest declares {list} id {id:?}, which the code never names");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"hosts":["example.com"],"preferences":[{"id":"limit"}],"filters":[{"id":"top"},{"id":"new"}]}"#;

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

    #[test]
    #[should_panic(expected = "never names")]
    fn ids_named_only_in_tests_do_not_count() {
        check_manifest(MANIFEST, "\"limit\"\n#[cfg(test)]\n\"new\"", &[]);
    }
}
