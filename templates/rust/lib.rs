//! __NAME__ for Volant, started from `tools/new-extension.py`. It shows the text you type with its
//! character and word counts, without reading any website.
//!
//! To read a website, list its host in manifest.json's `hosts`. Volant then runs the module twice:
//! `plan`, where you return `Reply::fetch` with the URLs to read, and `render`, which receives their
//! responses in `request.responses`. `request` also carries the dropdown `filter`, the owner's
//! `preferences` and, with the `clipboard` permission, the clipboard; rows (`Item`) can carry badges,
//! a symbol, an image and a copy. See `kit/src/protocol.rs` and Volant's network extensions docs.
use volant_extension_kit::{volant_extension, Item, Reply, Request};

const PROMPT: &str = "Type some text to count it.";
const SEPARATOR: &str = " · ";

/// One row for the typed text with its counts, or a prompt when nothing is typed.
fn respond(request: &Request) -> Result<Reply, String> {
    let text = request.query.trim();
    if text.is_empty() {
        return Ok(Reply::items(vec![Item { title: PROMPT.into(), ..Default::default() }]));
    }
    let counts = [format!("{} characters", text.chars().count()), format!("{} words", text.split_whitespace().count())];
    Ok(Reply::items(vec![Item { title: text.into(), subtitle: Some(counts.join(SEPARATOR)), ..Default::default() }]))
}

volant_extension!(respond);

#[cfg(test)]
mod tests {
    use super::*;
    use volant_extension_kit::serde_json::json;
    use volant_extension_kit::testing::{check_manifest, items};

    #[test]
    fn counts_the_typed_text() {
        let rows = items(respond, json!({"phase":"render","query":" hello wide world "}));
        assert_eq!(rows[0]["title"], "hello wide world");
        assert_eq!(rows[0]["subtitle"], "16 characters · 3 words");
    }

    #[test]
    fn asks_for_text_when_nothing_is_typed() {
        assert_eq!(items(respond, json!({"phase":"render","query":""}))[0]["title"], PROMPT);
    }

    /// Checks planned URLs against the manifest's hosts, and that the code names every preference and
    /// filter id it declares. Add the URLs `plan` returns once the extension reads a website.
    #[test]
    fn the_code_matches_its_manifest() {
        check_manifest(include_str!("../manifest.json"), include_str!("lib.rs"), &[]);
    }
}
