//! Helpers for Volant list extensions built for ABI 1 (`wasm32-unknown-unknown`).
//!
//! A list extension receives a JSON [`Request`] and returns a [`Reply`]. With network hosts in its
//! manifest it runs twice: `plan` returns [`Reply::fetch`] with URLs, then `render` receives the fetched
//! responses and returns [`Reply::items`]. The module never touches the network; Volant fetches the
//! URLs, and only from hosts the owner approved. Declare the entry point with [`volant_extension!`]:
//!
//! ```ignore
//! fn respond(request: &Request) -> Result<Reply, String> { … }
//! volant_extension!(respond);
//! ```
//!
//! [`Request`] carries every field Volant sends, including the dropdown `filter`, the owner's
//! `preferences`, the `clipboard` and `raw_value()` for anything newer, and [`Item`] every row field Volant
//! reads, so an extension never parses its input or its output itself. [`testing`] checks an extension
//! against its manifest, and [`reader`] keeps the pins, hidden stories and read state the readers save.
//! `serde` and `serde_json` are re-exported for extensions that need no derives of their own.
pub use serde;
pub use serde_json;

mod protocol;
pub mod reader;
pub mod testing;

pub use protocol::*;

/// The label Volant shows for a row's secondary link when it opens a story's discussion.
pub const DISCUSSION_TITLE: &str = "Open Comments";
const HTTPS: &str = "https://";
const HTTP: &str = "http://";
const JUST_NOW: &str = "just now";
const NOT_UNDERSTOOD: &str = "Volant sent a request this extension does not understand";
const NOT_AN_OBJECT: &str = "expected a JSON object";
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const YEAR: i64 = 365 * DAY;
const AGE_UNITS: [(i64, &str); 4] = [(YEAR, "y"), (DAY, "d"), (HOUR, "h"), (MINUTE, "m")];

/// Decodes the request, calls the handler, and encodes its reply. A malformed request, a handler
/// error or an empty reply becomes a single row explaining it, so the launcher always has something
/// to show.
pub fn handle(input: &[u8], handler: fn(&Request) -> Result<Reply, String>) -> String {
    let is_object = input.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'{');
    let decoded = if is_object {
        serde_json::from_slice::<Request>(input)
            .map(|request| Request { raw: String::from_utf8_lossy(input).into_owned(), ..request }).map_err(|error| error.to_string())
    } else {
        Err(NOT_AN_OBJECT.to_string())
    };
    let reply = match decoded {
        Ok(request) => handler(&request).unwrap_or_else(Reply::message),
        Err(error) => Reply::message(format!("{NOT_UNDERSTOOD}: {error}")),
    };
    reply.encode()
}

/// Exports `alloc` and `run` for ABI 1 around a handler `fn(&Request) -> Result<Reply, String>`.
#[macro_export]
macro_rules! volant_extension {
    ($handler:path) => {
        #[no_mangle]
        pub extern "C" fn alloc(len: usize) -> *mut u8 {
            let mut buffer = vec![0u8; len.max(1)].into_boxed_slice();
            let ptr = buffer.as_mut_ptr();
            std::mem::forget(buffer);
            ptr
        }

        #[no_mangle]
        #[allow(clippy::not_unsafe_ptr_arg_deref)]
        pub extern "C" fn run(ptr: *const u8, len: usize) -> *const u8 {
            let input = unsafe { std::slice::from_raw_parts(ptr, len) };
            let output = $crate::handle(input, $handler);
            let mut record = Vec::with_capacity(4 + output.len());
            record.extend_from_slice(&(output.len() as u32).to_le_bytes());
            record.extend_from_slice(output.as_bytes());
            Box::leak(record.into_boxed_slice()).as_ptr()
        }
    };
}

/// "5m ago", "3h ago", "2d ago", "4y ago" between two Unix times.
pub fn age(now: i64, then: i64) -> String {
    let seconds = (now - then).max(0);
    AGE_UNITS.iter().find(|(size, _)| seconds >= *size)
        .map_or_else(|| JUST_NOW.to_string(), |(size, unit)| format!("{}{unit} ago", seconds / size))
}

/// Whether a link is http or https, the only kinds Volant lets a row open.
pub fn is_web_link(url: &str) -> bool {
    url.starts_with(HTTPS) || url.starts_with(HTTP)
}

/// Whether Volant would fetch a planned URL for this manifest: https on the default port, no
/// credentials or fragment, and a host the manifest's `hosts` declares. Extensions call it from tests
/// so a URL in the source cannot drift from the hosts the owner approves.
pub fn manifest_permits(manifest: &str, url: &str) -> bool {
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(manifest) else { return false };
    let Some(rest) = url.strip_prefix(HTTPS) else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if url.contains('#') || authority.contains(['@', ':']) || authority.is_empty() { return false; }
    manifest["hosts"].as_array().is_some_and(|hosts| hosts.iter().any(|host| host.as_str() == Some(authority)))
}

/// The host of an http or https URL without a leading "www.", for showing where a link goes.
pub fn domain(url: &str) -> Option<String> {
    let rest = url.strip_prefix(HTTPS).or_else(|| url.strip_prefix(HTTP))?;
    let host = rest.split(['/', '?', '#']).next()?.split('@').next_back()?.split(':').next()?;
    if host.is_empty() { return None; }
    Some(host.trim_start_matches("www.").to_lowercase())
}

/// Percent-encodes a query string value (RFC 3986 unreserved characters pass through).
pub fn encode_query(value: &str) -> String {
    value.bytes().map(|byte| match byte {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
        _ => format!("%{byte:02X}"),
    }).collect()
}

/// Parses an RFC 3339 timestamp such as "2026-10-11T20:18:09.541-05:00" to Unix seconds.
pub fn parse_rfc3339(text: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let zone = text.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = if zone == "Z" || zone.is_empty() { 0 } else {
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let hours = zone.get(1..3)?.parse::<i64>().ok()?;
        let minutes = zone.get(4..6)?.parse::<i64>().ok()?;
        sign * (hours * 3_600 + minutes * 60)
    };
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let day_of_year = (153 * m + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_read_with_defaults_for_older_volant() {
        let request: Request = serde_json::from_str(r#"{"phase":"plan","preferences":{"limit":12,"showScores":false,"sort":"new"}}"#).unwrap();
        let preferences = &request.preferences;
        assert_eq!(preferences.number("limit", 30.0), 12.0);
        assert!(!preferences.bool("showScores", true));
        assert_eq!(preferences.string("sort", "top"), "new");
        assert_eq!(preferences.string("limit", "fallback"), "fallback", "A different type falls back");
        let older: Request = serde_json::from_str(r#"{"phase":"plan"}"#).unwrap();
        assert_eq!(older.preferences.number("limit", 30.0), 30.0);
        assert!(older.preferences.bool("showScores", true));
    }

    #[test]
    fn handle_keeps_the_raw_request_and_turns_errors_into_rows() {
        fn echo(request: &Request) -> Result<Reply, String> {
            Ok(Reply::message(request.raw_value()["future"].as_str().unwrap_or("none")))
        }
        fn fail(_: &Request) -> Result<Reply, String> { Err("Broken".into()) }
        assert_eq!(handle(br#"{"phase":"render","future":"kept"}"#, echo), r#"{"items":[{"title":"kept"}]}"#);
        assert_eq!(handle(br#"{"phase":"render"}"#, fail), r#"{"items":[{"title":"Broken"}]}"#);
        assert!(handle(b"not json", echo).contains("does not understand"));
        assert!(handle(b"[]", echo).contains("expected a JSON object"));
    }

    #[test]
    fn ages_round_down() {
        assert_eq!(age(1_000, 990), "just now");
        assert_eq!(age(10_000, 10_000 - 300), "5m ago");
        assert_eq!(age(100_000, 100_000 - 7_200), "2h ago");
        assert_eq!(age(1_000_000, 1_000_000 - 3 * 86_400), "3d ago");
        assert_eq!(age(1_000_000_000, 1_000_000_000 - 1_942 * 86_400), "5y ago");
    }

    #[test]
    fn domains_drop_www_ports_and_paths() {
        assert_eq!(domain("https://www.Example.com:8080/a?b").as_deref(), Some("example.com"));
        assert_eq!(domain("http://lobste.rs").as_deref(), Some("lobste.rs"));
        assert_eq!(domain("ftp://example.com"), None);
    }

    #[test]
    fn timestamps_honor_offsets() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_rfc3339("2026-10-11T20:18:09.541-05:00"), Some(1_791_767_889));
        assert_eq!(parse_rfc3339("2000-03-01T00:00:00+01:00"), Some(951_865_200));
        assert_eq!(parse_rfc3339("garbage"), None);
    }

    #[test]
    fn manifests_permit_only_their_https_hosts() {
        let manifest = r#"{"hosts":["example.com"]}"#;
        assert!(manifest_permits(manifest, "https://example.com/a?b=c"));
        assert!(!manifest_permits(manifest, "http://example.com/a"));
        assert!(!manifest_permits(manifest, "https://example.com:8443/a"));
        assert!(!manifest_permits(manifest, "https://user@example.com/a"));
        assert!(!manifest_permits(manifest, "https://example.com/a#b"));
        assert!(!manifest_permits(manifest, "https://other.example.com/a"));
    }

    #[test]
    fn queries_are_percent_encoded() {
        assert_eq!(encode_query("rust & wasm"), "rust%20%26%20wasm");
    }
}

/// [`handle`] for a handler whose rows carry progress. A malformed request or a handler error becomes a
/// single explaining row, as there. `#[inline]` keeps it out of modules that don't call it, so adding it
/// changed no other extension's bytes.
#[inline]
pub fn handle_progress(input: &[u8], handler: fn(&Request) -> Result<ProgressReply, String>) -> String {
    let is_object = input.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'{');
    let decoded = if is_object {
        serde_json::from_slice::<Request>(input)
            .map(|request| Request { raw: String::from_utf8_lossy(input).into_owned(), ..request }).map_err(|error| error.to_string())
    } else {
        Err(NOT_AN_OBJECT.to_string())
    };
    match decoded {
        Ok(request) => handler(&request).map(|reply| reply.encode()).unwrap_or_else(|error| Reply::message(error).encode()),
        Err(error) => Reply::message(format!("{NOT_UNDERSTOOD}: {error}")).encode(),
    }
}

/// [`volant_extension!`] for a handler `fn(&Request) -> Result<ProgressReply, String>`, whose rows carry
/// progress (see [`ProgressItem`]).
#[macro_export]
macro_rules! volant_progress_extension {
    ($handler:path) => {
        #[no_mangle]
        pub extern "C" fn alloc(len: usize) -> *mut u8 {
            let mut buffer = vec![0u8; len.max(1)].into_boxed_slice();
            let ptr = buffer.as_mut_ptr();
            std::mem::forget(buffer);
            ptr
        }

        #[no_mangle]
        #[allow(clippy::not_unsafe_ptr_arg_deref)]
        pub extern "C" fn run(ptr: *const u8, len: usize) -> *const u8 {
            let input = unsafe { std::slice::from_raw_parts(ptr, len) };
            let output = $crate::handle_progress(input, $handler);
            let mut record = Vec::with_capacity(4 + output.len());
            record.extend_from_slice(&(output.len() as u32).to_le_bytes());
            record.extend_from_slice(output.as_bytes());
            Box::leak(record.into_boxed_slice()).as_ptr()
        }
    };
}
