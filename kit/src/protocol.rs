//! The JSON Volant and a list extension exchange, typed. [`Request`] holds every field Volant sends and
//! [`Reply`] every part it reads back, and [`Item`] every row field, so an extension never needs to
//! parse the request or its own output again. The field lists mirror `ExtensionNetwork.Request`,
//! `ExtensionNetwork.Reply` and `ExtensionItem` in Volant's Core; `tests::fields_match_volant` checks
//! them against a Volant checkout beside this repository when one is there.
use serde::{Deserialize, Serialize};

const US_UNITS: &str = "us";
const EMPTY_REPLY: &str = "This extension sent an empty reply.";

/// Which request this is. A list extension with hosts gets `Plan`, then `Render` with the responses;
/// one without hosts gets `Render` alone. `Action` follows the owner choosing a row's action, `Opened`
/// follows Return opening a row whose item set `on_open`, and `Run` is a text extension's one request.
/// A phase from a newer Volant is `Other`.
#[derive(Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Plan,
    #[default]
    Render,
    Action,
    Opened,
    Run,
    #[serde(other)]
    Other,
}

/// One request from Volant, with every field it sends. Fields Volant leaves out take their defaults, so
/// a test can send only the ones it is about.
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct Request {
    pub phase: Phase,
    pub query: String,
    /// Seconds since 1970, from the host; modules have no clock of their own.
    pub now: i64,
    /// What Volant fetched for the URLs a previous reply asked for, in that order.
    pub responses: Vec<Response>,
    /// The object this extension last saved, when its manifest declares storage.
    pub storage: Option<serde_json::Value>,
    /// The action chosen in a row's Actions menu, in the `action` phase.
    pub action: Option<String>,
    /// The row an action or an `opened` notice is about.
    pub item: Option<RowRef>,
    /// The state a previous reply returned with its fetches.
    pub state: Option<String>,
    /// The owner's measurement system: "us" or "metric".
    pub units: Option<String>,
    /// Coarse coordinates, sent only when the manifest declares the `location` permission and the
    /// owner allowed it.
    pub location: Option<Location>,
    /// The id of the dropdown choice, for a manifest that declares `filters` (Volant 0.3.9 and later).
    pub filter: Option<String>,
    /// The owner's values for the manifest's `preferences` (Volant 0.3.22 and later).
    pub preferences: Preferences,
    /// The clipboard's text, for a manifest that declares the `clipboard` permission.
    pub clipboard: Option<String>,
    // Volant 0.4.16 and later also send `servers`: the owner's address for each server the manifest
    // declares, by id, such as `{"home": "https://ha.example.com:8123"}`. It is read through
    // `raw_value()` rather than kept as a field, because a new field here changes every extension's
    // module bytes, which would publish an update for each.
    /// The request's JSON text as Volant sent it; read it with [`Request::raw_value`].
    #[serde(skip)]
    pub raw: String,
}

impl Request {
    /// The whole request as JSON, for a field this kit does not know yet. Parsed on each call, and
    /// linked into a module only when an extension calls it.
    pub fn raw_value(&self) -> serde_json::Value {
        serde_json::from_str(&self.raw).unwrap_or_default()
    }

    /// Whether this is the plan phase, which returns URLs to fetch rather than rows.
    pub fn is_plan(&self) -> bool {
        self.phase == Phase::Plan
    }

    /// Whether this is the action phase, after the owner chose a row's action.
    pub fn is_action(&self) -> bool {
        self.phase == Phase::Action
    }

    /// Whether to show US customary units (Fahrenheit, miles per hour) rather than metric.
    pub fn uses_us_units(&self) -> bool {
        self.units.as_deref() == Some(US_UNITS)
    }

    /// The dropdown choice, or `None` when there is none or it is empty.
    pub fn filter(&self) -> Option<&str> {
        self.filter.as_deref().filter(|id| !id.is_empty())
    }

    /// The typed text when it has more than whitespace, otherwise the clipboard's text when it does.
    pub fn text_or_clipboard(&self) -> Option<(&str, TextSource)> {
        let has_text = |text: &str| !text.trim().is_empty();
        if has_text(&self.query) { return Some((&self.query, TextSource::Typed)); }
        self.clipboard.as_deref().filter(|text| has_text(text)).map(|text| (text, TextSource::Clipboard))
    }
}

/// Where [`Request::text_or_clipboard`] found its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSource { Typed, Clipboard }

/// The owner's values for the manifest's declared preferences, with Volant's defaults filled in. Volant
/// versions before 0.3.22 send none, so every reader falls back to the default the caller passes.
#[derive(Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(transparent)]
pub struct Preferences(serde_json::Map<String, serde_json::Value>);

impl Preferences {
    /// A toggle preference, or `default` when it is missing or not a boolean.
    pub fn bool(&self, id: &str, default: bool) -> bool {
        self.0.get(id).and_then(serde_json::Value::as_bool).unwrap_or(default)
    }

    /// A number preference, or `default` when it is missing or not a number. Volant has already checked
    /// it against the manifest's `min` and `max`.
    pub fn number(&self, id: &str, default: f64) -> f64 {
        self.0.get(id).and_then(serde_json::Value::as_f64).unwrap_or(default)
    }

    /// A text or dropdown preference, or `default` when it is missing or not a string.
    pub fn string<'a>(&'a self, id: &str, default: &'a str) -> &'a str {
        self.0.get(id).and_then(serde_json::Value::as_str).unwrap_or(default)
    }
}

/// Where the owner is, rounded by Volant to about ten kilometers.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}

/// The row an action or `opened` notice is about, as Volant sends it back: the parts of the [`Item`]
/// an extension needs to find what the row was.
#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct RowRef {
    pub title: String,
    pub subtitle: Option<String>,
    pub url: Option<String>,
    #[serde(rename = "secondaryURL")]
    pub secondary_url: Option<String>,
}

/// What Volant fetched for one URL. `status` is 0 when the fetch itself failed.
#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct Response {
    pub url: String,
    pub status: i64,
    pub body: String,
}

impl Response {
    /// Whether the fetch succeeded with HTTP 200.
    pub fn ok(&self) -> bool {
        self.status == 200
    }
}

/// One row. Return opens `url`, or runs `primary_action`, or copies `copy` when there is neither;
/// Command-Return opens `secondary_url`.
#[derive(Serialize, Default, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "secondaryURL")]
    pub secondary_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_title: Option<String>,
    /// Entries for the row's Actions menu, at most six.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// Asks Volant to send an `opened` notice after Return opens the row's link.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_open: bool,
    /// An action `id` that Return runs instead of opening the row's link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_action: Option<String>,
    /// One of Volant's row symbols, such as "sun" or "rain", drawn beside the row. Names Volant does
    /// not know are ignored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// How the row reads at a glance: "positive", "warning", "critical" or "info". Volant 0.4.16 and
    /// later draw it as a colored dot; tones Volant does not know are ignored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
    /// Up to three short facts at the row's end, in place of the extension's name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<Badge>,
    /// What the row copies, for a manifest that declares `clipboard-write`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<RowCopy>,
    /// A picture from a declared host in place of the icon, for a manifest that declares `row-images`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<RowImage>,
    /// A weather card Volant draws in place of the row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast: Option<Forecast>,
}

impl Item {
    /// A row with only a title, such as a prompt or an error.
    pub fn titled(title: impl Into<String>) -> Item {
        Item { title: title.into(), ..Default::default() }
    }
}

/// One entry in a row's Actions menu: `id` comes back in the `action` phase.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Action {
    pub id: String,
    pub title: String,
}

impl Action {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Action {
        Action { id: id.into(), title: title.into() }
    }
}

/// A short fact at a row's end: a symbol Volant draws (points, comments, site, author or time) and up
/// to 32 characters of text.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Badge {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub text: String,
}

impl Badge {
    pub fn new(symbol: &str, text: impl Into<String>) -> Badge {
        Badge { symbol: Some(symbol.to_string()), text: text.into() }
    }

    /// A badge with text and no symbol.
    pub fn plain(text: impl Into<String>) -> Badge {
        Badge { symbol: None, text: text.into() }
    }
}

/// What a row puts on the clipboard: `text` itself, or a `url` on a declared host that Volant
/// downloads only when the owner chooses the copy, checked against `type` (such as "svg" or "png").
/// `title` names the entry in the Actions menu, "Copy" when absent.
#[derive(Serialize, Default, Clone, PartialEq, Debug)]
pub struct RowCopy {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "type")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl RowCopy {
    /// Copies `text` as plain text, with an optional Actions menu title.
    pub fn text(text: impl Into<String>, title: Option<&str>) -> RowCopy {
        RowCopy { text: Some(text.into()), title: title.map(str::to_string), ..Default::default() }
    }

    /// Downloads `url` when chosen and copies it as `kind`.
    pub fn download(url: impl Into<String>, kind: &str, title: Option<&str>) -> RowCopy {
        RowCopy { url: Some(url.into()), kind: Some(kind.to_string()), title: title.map(str::to_string), ..Default::default() }
    }
}

/// A picture for a row's leading edge: https on the default port, on a declared host.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct RowImage {
    pub url: String,
}

/// A weather card: the place and its conditions, the day's range, an hourly strip and a daily strip.
/// Temperatures are Celsius, and times are the place's own wall-clock times.
#[derive(Serialize, Default, Clone, PartialEq, Debug)]
pub struct Forecast {
    pub place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low: Option<f64>,
    pub hours: Vec<ForecastHour>,
    pub days: Vec<ForecastDay>,
}

/// One hour of a forecast's strip, such as `2026-11-14T10:00`.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct ForecastHour {
    pub time: String,
    pub temperature: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}

/// One day of a forecast's strip, such as `2026-11-14`.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct ForecastDay {
    pub date: String,
    pub high: f64,
    pub low: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}

/// A request with a method and a JSON body. A POST that changes something, such as adding or completing
/// a task, is sent only from the `action` phase, which the owner starts by choosing a row or an action,
/// to a declared host or one of the owner's servers. From `plan` and `render`, Volant 0.4.16 and later
/// send a POST only to one of a server's declared `readPaths`, such as Home Assistant's `/api/template`.
/// A secret the manifest declares for that host or server is added by Volant as a header; the module
/// never sees it.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Submission {
    pub url: String,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json: Option<serde_json::Value>,
}

/// One entry in a reply's `fetch`: a URL to read, or a [`Submission`] to send.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum Fetch {
    Get(String),
    Send(Submission),
}

/// What a handler returns. Volant reads its parts together: rows, a new storage object, a short
/// confirmation, a text extension's result, or URLs to fetch with state for the next round. A reply
/// with none of them is malformed; [`crate::handle`] turns one into an explaining row. Build one with
/// the constructors and add parts with the `with_` methods.
#[derive(Serialize, Default, Clone, PartialEq, Debug)]
pub struct Reply {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Item>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetch: Option<Vec<Fetch>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

impl Reply {
    /// Rows to show.
    pub fn items(items: Vec<Item>) -> Reply {
        Reply { items: Some(items), ..Default::default() }
    }

    /// A single row with only a title, such as a prompt.
    pub fn message(title: impl Into<String>) -> Reply {
        Reply::items(vec![Item::titled(title)])
    }

    /// URLs to fetch from `plan`; Volant then renders with their responses.
    pub fn fetch(urls: Vec<String>) -> Reply {
        Reply { fetch: Some(urls.into_iter().map(Fetch::Get).collect()), ..Default::default() }
    }

    /// URLs to fetch, then render again with their responses and this state. From `render`, it is
    /// another round, for a lookup that needs one answer before it can ask the next question.
    pub fn continue_with(urls: Vec<String>, state: impl Into<String>) -> Reply {
        Reply { state: Some(state.into()), ..Reply::fetch(urls) }
    }

    /// From `action`: sends these requests, then renders with their responses and this state.
    pub fn submit(requests: Vec<Submission>, state: impl Into<String>) -> Reply {
        Reply { fetch: Some(requests.into_iter().map(Fetch::Send).collect()), state: Some(state.into()), ..Default::default() }
    }

    /// Saves a new storage object; Volant then runs the list again to show the change.
    pub fn save(storage: serde_json::Value) -> Reply {
        Reply { storage: Some(storage), ..Default::default() }
    }

    /// Shows a short confirmation, then Volant runs the list again.
    pub fn notice(text: impl Into<String>) -> Reply {
        Reply { notice: Some(text.into()), ..Default::default() }
    }

    /// A text extension's result.
    pub fn text(text: impl Into<String>) -> Reply {
        Reply { text: Some(text.into()), ..Default::default() }
    }

    /// Also saves a new storage object.
    pub fn with_storage(self, storage: serde_json::Value) -> Reply {
        Reply { storage: Some(storage), ..self }
    }

    /// Also shows a short confirmation.
    pub fn with_notice(self, text: impl Into<String>) -> Reply {
        Reply { notice: Some(text.into()), ..self }
    }

    /// Whether the reply has none of the parts Volant reads, which Volant rejects as malformed.
    pub fn is_empty(&self) -> bool {
        self.items.is_none() && self.storage.is_none() && self.notice.is_none() && self.text.is_none() && self.fetch.is_none()
    }

    /// The JSON Volant reads. An empty reply becomes a row saying so, never a malformed reply.
    pub fn encode(&self) -> String {
        let fallback;
        let reply = if self.is_empty() { fallback = Reply::message(EMPTY_REPLY); &fallback } else { self };
        serde_json::to_string(reply).unwrap_or_default()
    }
}

/// A row that also says how far along something is, from 0 to 1, such as how much of the year has
/// passed. Volant 0.4.18 and later draw it as a short bar before the row's badges, and a widget whose
/// manifest entry says `"template": "stats"` as a ring; values outside 0 to 1 are clamped. It is its own
/// type, written only through [`ProgressReply`], so supporting it changed no other extension's module.
#[derive(Serialize)]
pub struct ProgressItem {
    #[serde(flatten)]
    pub item: Item,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
    /// The same progress as boxes, one per unit, drawn in place of the bar (Volant 0.4.18 and later).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boxes: Option<Boxes>,
}

impl ProgressItem {
    #[inline]
    pub fn new(item: Item, progress: Option<f64>) -> ProgressItem {
        ProgressItem { item, progress, boxes: None }
    }

    /// Also draws the progress as boxes.
    #[inline]
    pub fn with_boxes(self, boxes: Boxes) -> ProgressItem {
        ProgressItem { boxes: Some(boxes), ..self }
    }
}

/// Progress as boxes, one per unit, such as the days of a year: boxes before `filled` are done, the one
/// at `filled` is the current one. Lay them out in `columns` (left to right, then down, such as 7 for a
/// month as a calendar) or `rows` (top to bottom, then across, such as 7 for a year by week), or leave
/// both out for one line; `leading` empty places come first, such as the weekdays before the 1st. Volant
/// draws at most 400 boxes and 60 to a line, and drops boxes it can't draw as declared.
#[derive(Serialize)]
pub struct Boxes {
    pub total: u32,
    pub filled: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leading: Option<u32>,
}

/// The reply of an extension whose rows carry progress: its rows and, optionally, a new storage
/// object. Its methods are `#[inline]`, so they are compiled only into extensions that use them. Return it from a handler declared with [`crate::volant_progress_extension!`].
#[derive(Serialize)]
pub struct ProgressReply {
    pub items: Vec<ProgressItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<serde_json::Value>,
}

impl ProgressReply {
    #[inline]
    pub fn items(items: Vec<ProgressItem>) -> ProgressReply {
        ProgressReply { items, storage: None }
    }

    /// The JSON Volant reads.
    #[inline]
    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The owner's offset from UTC in seconds at the request's `now`, and the calendar's first day of the
/// week (1 is Sunday, 2 Monday, through 7), sent when the manifest declares the `local-time`
/// permission (Volant 0.4.18 and later). Local wall time is `now + utc_offset`.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalTime {
    pub utc_offset: i64,
    pub first_weekday: u8,
}

impl Request {
    /// The owner's UTC offset and first weekday, for a manifest that declares `local-time`. Read from
    /// `raw_value()` rather than kept as a field, and `#[inline]`, so adding it changed no other
    /// extension's module.
    #[inline]
    pub fn local_time(&self) -> Option<LocalTime> {
        serde_json::from_value(self.raw_value().get("localTime")?.clone()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VOLANT_NETWORK: &str = "../../volant/Core/Sources/VolantCore/Extensions/ExtensionNetwork.swift";
    const REQUEST_FIELDS: [&str; 15] = ["phase", "query", "now", "responses", "storage", "action", "item", "state", "units",
                                         "location", "filter", "preferences", "clipboard", "servers", "localTime"];
    const ITEM_FIELDS: [&str; 16] = ["title", "subtitle", "url", "secondaryURL", "secondaryTitle", "actions", "onOpen",
                                      "primaryAction", "symbol", "badges", "copy", "image", "forecast", "tone", "progress", "boxes"];
    const REPLY_FIELDS: [&str; 4] = ["items", "storage", "notice", "text"];

    /// Every row field set, so serializing it names each field the kit writes.
    fn full_item() -> Item {
        Item {
            title: "t".into(), subtitle: Some("s".into()), url: Some("u".into()), secondary_url: Some("v".into()),
            secondary_title: Some("w".into()), actions: vec![Action::new("a", "A")], on_open: true, primary_action: Some("a".into()),
            symbol: Some("sun".into()), badges: vec![Badge::new("points", "1")], copy: Some(RowCopy::text("x", None)),
            image: Some(RowImage { url: "https://example.com/i.png".into() }),
            forecast: Some(Forecast { place: "p".into(), ..Default::default() }),
            tone: Some("positive".into()),
        }
    }

    /// The `let`/`var` names of a Swift struct declared as `struct NAME`, from its body up to the
    /// first `init` or `func`.
    fn swift_fields(source: &str, declaration: &str) -> Vec<String> {
        let start = source.find(declaration).unwrap_or_else(|| panic!("{declaration} not found"));
        let body = &source[start..];
        let end = [body.find(" init("), body.find(" func ")].into_iter().flatten().min().unwrap_or(body.len());
        body[..end].lines().filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("public var ").or_else(|| line.strip_prefix("let ")).or_else(|| line.strip_prefix("var "))?;
            Some(rest.split([':', ' ']).next()?.to_string())
        }).filter(|name| !name.starts_with("maximum")).collect()
    }

    #[test]
    fn the_kit_writes_every_row_field_volant_reads() {
        let boxes = Boxes { total: 7, filled: 2, columns: None, rows: None, leading: None };
        let value = serde_json::to_value(ProgressItem::new(full_item(), Some(0.5)).with_boxes(boxes)).unwrap();
        let mut written: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
        let mut expected = ITEM_FIELDS.to_vec();
        written.sort_unstable();
        expected.sort_unstable();
        assert_eq!(written, expected);
    }

    #[test]
    fn the_kit_reads_every_request_field_volant_sends() {
        let request: Request = serde_json::from_value(serde_json::json!({
            "phase": "opened", "query": "q", "now": 1, "responses": [{"url": "u", "status": 200, "body": "b"}],
            "storage": {"k": 1}, "action": "a", "item": {"title": "t", "secondaryURL": "v"}, "state": "s", "units": "us",
            "location": {"latitude": 1.0, "longitude": 2.0}, "filter": "f", "preferences": {"limit": 3}, "clipboard": "c"})).unwrap();
        assert_eq!(request.phase, Phase::Opened);
        assert!(request.responses[0].ok() && request.uses_us_units());
        assert_eq!((request.filter(), request.clipboard.as_deref(), request.state.as_deref()), (Some("f"), Some("c"), Some("s")));
        assert_eq!(request.item.unwrap().secondary_url.as_deref(), Some("v"));
        assert_eq!(request.preferences.number("limit", 0.0), 3.0);
        assert!(request.storage.is_some() && request.location.is_some() && request.action.is_some());
    }

    #[test]
    fn progress_rows_keep_every_item_field_and_local_time_reads_from_the_raw_request() {
        let reply = ProgressReply::items(vec![ProgressItem::new(Item::titled("2026"), Some(0.95)), ProgressItem::new(Item::titled("Q4"), None)]);
        assert_eq!(reply.encode(), r#"{"items":[{"title":"2026","progress":0.95},{"title":"Q4"}]}"#);
        let raw = r#"{"phase":"render","now":5,"localTime":{"utcOffset":-28800,"firstWeekday":2}}"#;
        let request = Request { raw: raw.into(), ..serde_json::from_str(raw).unwrap() };
        assert_eq!(request.local_time(), Some(LocalTime { utc_offset: -28800, first_weekday: 2 }));
        assert_eq!(Request::default().local_time(), None);
    }

    /// Compares the kit's lists with Volant's own types when a Volant checkout sits beside this
    /// repository, so neither side can add a field without the other noticing. Skipped without one.
    #[test]
    fn fields_match_volant() {
        let Ok(source) = std::fs::read_to_string(VOLANT_NETWORK) else { return };
        let item = swift_fields(&source, "public struct ExtensionItem: Codable");
        let mut item: Vec<&str> = item.iter().map(String::as_str).collect();
        let mut expected = ITEM_FIELDS.to_vec();
        item.sort_unstable();
        expected.sort_unstable();
        assert_eq!(item, expected, "ExtensionItem's fields changed; update Item");
        assert_eq!(swift_fields(&source, "private struct Request: Encodable"), REQUEST_FIELDS, "Volant's request changed; update Request");
        let reply = swift_fields(&source, "public struct Reply: Equatable");
        assert_eq!(reply, REPLY_FIELDS, "Volant's reply changed; update Reply");
    }

    #[test]
    fn unknown_phases_and_missing_fields_still_decode() {
        let request: Request = serde_json::from_str(r#"{"phase":"someday","query":"x"}"#).unwrap();
        assert_eq!((request.phase, request.now, request.preferences.bool("b", true)), (Phase::Other, 0, true));
    }

    #[test]
    fn replies_combine_parts_and_never_go_out_empty() {
        let reply = Reply::items(vec![Item::titled("a")]).with_storage(serde_json::json!({"n": 1})).with_notice("Saved");
        assert_eq!(reply.encode(), r#"{"items":[{"title":"a"}],"storage":{"n":1},"notice":"Saved"}"#);
        assert_eq!(Reply::continue_with(vec!["https://e.com/".into()], "s").encode(), r#"{"fetch":["https://e.com/"],"state":"s"}"#);
        let submit = Reply::submit(vec![Submission { url: "https://e.com/".into(), method: "POST".into(), json: None }], "s");
        assert_eq!(submit.encode(), r#"{"fetch":[{"url":"https://e.com/","method":"POST"}],"state":"s"}"#);
        assert_eq!(Reply::default().encode(), r#"{"items":[{"title":"This extension sent an empty reply."}]}"#);
    }

    #[test]
    fn text_falls_back_to_the_clipboard() {
        let typed: Request = serde_json::from_str(r#"{"query":"hi","clipboard":"there"}"#).unwrap();
        assert_eq!(typed.text_or_clipboard(), Some(("hi", TextSource::Typed)));
        let blank: Request = serde_json::from_str(r#"{"query":" ","clipboard":"there"}"#).unwrap();
        assert_eq!(blank.text_or_clipboard(), Some(("there", TextSource::Clipboard)));
        let neither: Request = serde_json::from_str(r#"{"query":" ","clipboard":"\n"}"#).unwrap();
        assert_eq!(neither.text_or_clipboard(), None);
    }
}
