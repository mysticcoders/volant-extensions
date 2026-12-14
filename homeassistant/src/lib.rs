//! Home Assistant for Volant: find a light, switch, fan, cover or lock by name or room and change it
//! from the launcher, and pin the ones you use to a widget.
//!
//! The owner gives their Home Assistant's https address and a long-lived access token when enabling the
//! extension. Volant keeps the token in the Keychain and adds it to requests for that address only; this
//! module never sees it. Each list reads one compact list of controllable entities by POSTing a fixed
//! template to `/api/template`, the server's one declared read path, so the reply stays small however many
//! entities the install has. Changes go to `/api/services/...` only from the `action` phase, after the
//! owner chooses a row or an action.
//!
//! Return toggles a light, switch, input boolean, fan or cover, and locks an unlocked lock. Unlocking is
//! only in the Actions menu, so a stray Return never unlocks a door.
use serde::Deserialize;
use volant_extension_kit::{volant_extension, Action, Badge, Fetch, Item, Reply, Request, Submission};

const SERVER: &str = "home";
const POST: &str = "POST";
const TEMPLATE_PATH: &str = "/api/template";
const SERVICES_PATH: &str = "/api/services/";
const HISTORY_PATH: &str = "/history?entity_id=";
const ENTITY_PARAMETER: &str = "entity_id=";
/// The most entities the module reads, matching the template's own limit.
const MAXIMUM_ENTITIES: usize = 500;
/// The most rows a list shows; Volant shows at most 100.
const MAXIMUM_ROWS: usize = 100;
/// The most entities the widget can hold.
const MAXIMUM_PINNED: usize = 8;
/// Renders every controllable entity as `[entity_id, name, state, area]`, at most 500, as one JSON array.
const TEMPLATE: &str = "{%- set ns = namespace(rows=[]) -%}\
{%- for s in states if s.domain in ['light','switch','input_boolean','fan','cover','lock'] -%}\
{%- if ns.rows | length < 500 -%}\
{%- set ns.rows = ns.rows + [[s.entity_id, s.name, s.state, area_name(s.entity_id) or '']] -%}\
{%- endif -%}\
{%- endfor -%}\
{{ ns.rows | tojson }}";

const PINNED_QUERY: &str = "pinned";
const PINNED_KEY: &str = "pinned";

const LIGHTS: &str = "lights";
const SWITCHES: &str = "switches";
const COVERS: &str = "covers";
const LOCKS: &str = "locks";
const FANS: &str = "fans";

const TOGGLE: &str = "toggle";
const TURN_ON: &str = "turn-on";
const TURN_OFF: &str = "turn-off";
const OPEN: &str = "open";
const CLOSE: &str = "close";
const LOCK: &str = "lock";
const UNLOCK: &str = "unlock";
const PIN: &str = "pin";
const UNPIN: &str = "unpin";

const STATE_SEPARATOR: char = '\n';
const SEPARATOR: &str = " · ";

const NO_SERVER: &str = "Add your Home Assistant address in Settings, Extensions.";
const UNREACHABLE: &str = "Couldn't reach Home Assistant. Check the address in Settings, Extensions.";
const REFUSED: &str = "Home Assistant refused the token. Create a new long-lived access token and enter it again.";
const UNREADABLE: &str = "Home Assistant sent a list Volant couldn't read.";
const NOTHING: &str = "No lights, switches, fans, covers or locks found.";
const NO_MATCH: &str = "Nothing matches that name or room.";
const NO_PINNED: &str = "Pin devices here: choose Show in Widget in a device's Actions.";
const UNKNOWN_ACTION: &str = "This extension doesn't know that action.";
const NO_ENTITY: &str = "Volant didn't say which device that was.";
const FULL: &str = "The widget already shows eight devices. Remove one first.";

/// One controllable entity from the template: its id, friendly name, state and area name.
#[derive(Deserialize, Debug, Clone, PartialEq)]
struct Entity(String, String, String, String);

impl Entity {
    fn id(&self) -> &str {
        &self.0
    }

    fn name(&self) -> &str {
        if self.1.trim().is_empty() { &self.0 } else { &self.1 }
    }

    fn state(&self) -> &str {
        &self.2
    }

    fn area(&self) -> &str {
        &self.3
    }

    fn domain(&self) -> &str {
        self.0.split('.').next().unwrap_or_default()
    }

    fn available(&self) -> bool {
        !matches!(self.state(), "unavailable" | "unknown")
    }
}

/// Handles every phase: plan reads the entity list, render shows it, and action changes a device or
/// the widget's pins.
fn respond(request: &Request) -> Result<Reply, String> {
    let Some(server) = server_address(request) else { return Ok(Reply::message(NO_SERVER)) };
    let server = server.as_str();
    if request.is_action() {
        return Ok(act(request, server));
    }
    if request.action.is_some() {
        return Ok(confirm(request));
    }
    if request.is_plan() {
        return Ok(plan(server));
    }
    Ok(render(request, server))
}

/// The owner's Home Assistant address from the request's `servers`, without a trailing slash.
fn server_address(request: &Request) -> Option<String> {
    let address = request.raw_value().get("servers")?.get(SERVER)?.as_str()?.trim_end_matches('/').to_string();
    (!address.is_empty()).then_some(address)
}

/// A POST with a JSON body.
fn post(url: String, json: serde_json::Value) -> Submission {
    Submission { url, method: POST.to_string(), json: Some(json) }
}

/// The one read: the template, POSTed to the server's declared read path.
fn plan(server: &str) -> Reply {
    Reply { fetch: Some(vec![Fetch::Send(post(format!("{server}{TEMPLATE_PATH}"), serde_json::json!({ "template": TEMPLATE })))]), ..Default::default() }
}

/// The rows for the typed text and the dropdown, or the pinned devices for the widget's query.
fn render(request: &Request, server: &str) -> Reply {
    let entities = match read_entities(request) {
        Ok(entities) => entities,
        Err(message) => return Reply::message(message),
    };
    let pinned = pinned(request);
    let query = request.query.trim().to_lowercase();
    if query == PINNED_QUERY {
        let rows: Vec<Item> = pinned.iter().filter_map(|id| entities.iter().find(|entity| entity.id() == id))
            .map(|entity| row(entity, server, true)).collect();
        return if rows.is_empty() { Reply::message(NO_PINNED) } else { Reply::items(rows) };
    }
    if entities.is_empty() {
        return Reply::message(NOTHING);
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut matches: Vec<&Entity> = entities.iter()
        .filter(|entity| in_filter(entity, request.filter()))
        .filter(|entity| {
            let haystack = format!("{} {} {}", entity.name(), entity.area(), entity.id()).to_lowercase();
            words.iter().all(|word| haystack.contains(word))
        })
        .collect();
    matches.sort_by_key(|entity| (entity.area().to_lowercase(), entity.name().to_lowercase()));
    let rows: Vec<Item> = matches.into_iter().take(MAXIMUM_ROWS)
        .map(|entity| row(entity, server, pinned.iter().any(|id| id == entity.id()))).collect();
    if rows.is_empty() { Reply::message(NO_MATCH) } else { Reply::items(rows) }
}

/// The entity list from the template's response, or why there is none.
fn read_entities(request: &Request) -> Result<Vec<Entity>, &'static str> {
    let response = request.responses.first().ok_or(UNREACHABLE)?;
    match response.status {
        200 => {}
        0 => return Err(UNREACHABLE),
        401 | 403 => return Err(REFUSED),
        _ => return Err(UNREADABLE),
    }
    let entities: Vec<Entity> = serde_json::from_str(response.body.trim()).map_err(|_| UNREADABLE)?;
    Ok(entities.into_iter().take(MAXIMUM_ENTITIES).collect())
}

/// Whether the dropdown's choice includes this entity. The first choice, All, is the default.
fn in_filter(entity: &Entity, filter: Option<&str>) -> bool {
    match filter {
        Some(LIGHTS) => entity.domain() == "light",
        Some(SWITCHES) => matches!(entity.domain(), "switch" | "input_boolean"),
        Some(COVERS) => entity.domain() == "cover",
        Some(LOCKS) => entity.domain() == "lock",
        Some(FANS) => entity.domain() == "fan",
        _ => true,
    }
}

/// One device's row: its name, room and state, a symbol and tone, what Return does, and its Actions.
fn row(entity: &Entity, server: &str, pinned: bool) -> Item {
    let state = state_label(entity.state());
    let subtitle = if entity.area().is_empty() { state.clone() } else { format!("{}{SEPARATOR}{state}", entity.area()) };
    let mut actions: Vec<Action> = Vec::new();
    if entity.available() {
        match entity.domain() {
            "cover" => actions.extend([Action::new(OPEN, "Open"), Action::new(CLOSE, "Close")]),
            "lock" if entity.state() == "locked" => actions.push(Action::new(UNLOCK, "Unlock")),
            "lock" => actions.push(Action::new(LOCK, "Lock")),
            _ => actions.extend([Action::new(TURN_ON, "Turn On"), Action::new(TURN_OFF, "Turn Off")]),
        }
    }
    actions.push(if pinned { Action::new(UNPIN, "Remove from Widget") } else { Action::new(PIN, "Show in Widget") });
    Item {
        title: entity.name().to_string(),
        subtitle: Some(subtitle),
        url: Some(format!("{server}{HISTORY_PATH}{}", entity.id())),
        primary_action: primary_action(entity).map(str::to_string),
        symbol: Some(symbol(entity).to_string()),
        tone: tone(entity).map(str::to_string),
        badges: vec![Badge::plain(state)],
        actions,
        ..Default::default()
    }
}

/// What Return does: toggle most devices and lock an unlocked lock. An unavailable device or a locked
/// lock has none, so Return opens its history instead.
fn primary_action(entity: &Entity) -> Option<&'static str> {
    if !entity.available() {
        return None;
    }
    match entity.domain() {
        "lock" => (entity.state() == "unlocked").then_some(LOCK),
        _ => Some(TOGGLE),
    }
}

/// The Volant row symbol for the device.
fn symbol(entity: &Entity) -> &'static str {
    match entity.domain() {
        "light" => "light",
        "fan" => "fan",
        "cover" => "cover",
        "lock" if entity.state() == "unlocked" => "unlock",
        "lock" => "lock",
        _ => "switch",
    }
}

/// Positive while on or open; warning while unavailable, or a lock that's unlocked, open or jammed.
fn tone(entity: &Entity) -> Option<&'static str> {
    match (entity.domain(), entity.state()) {
        (_, "unavailable" | "unknown") => Some("warning"),
        ("lock", "unlocked" | "open" | "jammed") => Some("warning"),
        ("lock", _) => None,
        (_, "on" | "open" | "opening") => Some("positive"),
        _ => None,
    }
}

/// Home Assistant's state words as the row shows them.
fn state_label(state: &str) -> String {
    let label = match state {
        "on" => "On",
        "off" => "Off",
        "open" => "Open",
        "closed" => "Closed",
        "opening" => "Opening",
        "closing" => "Closing",
        "locked" => "Locked",
        "unlocked" => "Unlocked",
        "locking" => "Locking",
        "unlocking" => "Unlocking",
        "jammed" => "Jammed",
        "unavailable" => "Unavailable",
        "unknown" => "Unknown",
        other => return other.chars().take(24).collect(),
    };
    label.to_string()
}

/// The entity ids pinned to the widget, from storage, in the order they were pinned.
fn pinned(request: &Request) -> Vec<String> {
    request.storage.as_ref().and_then(|storage| storage.get(PINNED_KEY)).and_then(serde_json::Value::as_array)
        .map(|ids| ids.iter().filter_map(serde_json::Value::as_str).filter(|id| is_entity_id(id)).map(str::to_string).collect())
        .unwrap_or_default()
}

/// A Home Assistant entity id: a domain and an object id of lowercase letters, digits and underscores.
fn is_entity_id(id: &str) -> bool {
    let valid = |part: &str| !part.is_empty() && part.len() <= 128 && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    id.split_once('.').is_some_and(|(domain, object)| valid(domain) && valid(object))
}

/// The entity a row was about, from its link, which ends in `entity_id=<id>`, and the row's title.
fn row_entity(request: &Request) -> Option<(String, String)> {
    let item = request.item.as_ref()?;
    let id = item.url.as_deref()?.rsplit(ENTITY_PARAMETER).next()?;
    is_entity_id(id).then(|| (id.to_string(), item.title.clone()))
}

/// Runs a row's action: a service call for a device, or a change to the widget's pins.
fn act(request: &Request, server: &str) -> Reply {
    let Some((id, title)) = row_entity(request) else { return Reply::notice(NO_ENTITY) };
    let action = request.action.as_deref().unwrap_or_default();
    if action == PIN || action == UNPIN {
        return change_pins(request, &id, &title, action == PIN);
    }
    let domain = id.split('.').next().unwrap_or_default();
    let Some((service_domain, service, done)) = service(domain, action) else { return Reply::notice(UNKNOWN_ACTION) };
    let url = format!("{server}{SERVICES_PATH}{service_domain}/{service}");
    Reply::submit(vec![post(url, serde_json::json!({ "entity_id": id }))], format!("{done}{STATE_SEPARATOR}{title}"))
}

/// The service an action calls for a domain, and the word the confirmation starts with.
fn service(domain: &str, action: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match (domain, action) {
        ("cover", TOGGLE) => Some(("cover", "toggle", "Toggled")),
        ("cover", OPEN) => Some(("cover", "open_cover", "Opening")),
        ("cover", CLOSE) => Some(("cover", "close_cover", "Closing")),
        ("lock", LOCK) => Some(("lock", "lock", "Locking")),
        ("lock", UNLOCK) => Some(("lock", "unlock", "Unlocking")),
        ("light" | "switch" | "input_boolean" | "fan", TOGGLE) => Some(("homeassistant", "toggle", "Toggled")),
        ("light" | "switch" | "input_boolean" | "fan", TURN_ON) => Some(("homeassistant", "turn_on", "Turned on")),
        ("light" | "switch" | "input_boolean" | "fan", TURN_OFF) => Some(("homeassistant", "turn_off", "Turned off")),
        _ => None,
    }
}

/// The confirmation after a service call, from the state `act` passed on; the list then runs again.
fn confirm(request: &Request) -> Reply {
    let state = request.state.as_deref().unwrap_or_default();
    let (done, title) = state.split_once(STATE_SEPARATOR).unwrap_or((state, ""));
    match request.responses.first().map(|response| response.status) {
        Some(200 | 201) => Reply::notice(format!("{done} {title}")),
        Some(401 | 403) => Reply::notice(REFUSED),
        Some(0) | None => Reply::notice(UNREACHABLE),
        Some(status) => Reply::notice(format!("Home Assistant couldn't change {title} (error {status}).")),
    }
}

/// Adds or removes a pinned entity and confirms it.
fn change_pins(request: &Request, id: &str, title: &str, pin: bool) -> Reply {
    let mut pins = pinned(request);
    pins.retain(|pinned| pinned != id);
    if pin {
        if pins.len() >= MAXIMUM_PINNED {
            return Reply::notice(FULL);
        }
        pins.push(id.to_string());
    }
    let notice = if pin { format!("{title} is in the widget") } else { format!("Removed {title} from the widget") };
    Reply::save(serde_json::json!({ PINNED_KEY: pins })).with_notice(notice)
}

volant_extension!(respond);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use volant_extension_kit::testing::{check_manifest, items, run};

    const ADDRESS: &str = "https://ha.example.com:8123";
    const LIST: &str = r#"[["light.kitchen","Kitchen","on","Kitchen"],["light.porch","Porch light","off",""],
        ["switch.kettle","Kettle","off","Kitchen"],["input_boolean.guest_mode","Guest mode","on",""],
        ["cover.garage_door","Garage door","closed","Garage"],["lock.front_door","Front door","locked","Hall"],
        ["lock.back_door","Back door","unlocked","Hall"],["fan.bedroom","Bedroom fan","unavailable","Bedroom"]]"#;

    fn request(extra: Value) -> Value {
        let mut base = json!({"phase": "render", "query": "", "now": 0, "servers": {"home": ADDRESS},
                              "responses": [{"url": format!("{ADDRESS}/api/template"), "status": 200, "body": LIST}]});
        for (key, value) in extra.as_object().unwrap() { base[key] = value.clone(); }
        base
    }

    fn titles(rows: &[Value]) -> Vec<&str> {
        rows.iter().map(|row| row["title"].as_str().unwrap()).collect()
    }

    fn action(action: &str, entity: &str, title: &str, storage: Value) -> Value {
        json!({"phase": "action", "query": "", "servers": {"home": ADDRESS}, "action": action, "storage": storage,
               "item": {"title": title, "url": format!("{ADDRESS}/history?entity_id={entity}")}})
    }

    #[test]
    fn plan_posts_the_template_to_the_declared_read_path() {
        let reply = run(respond, json!({"phase": "plan", "query": "", "servers": {"home": ADDRESS}}));
        let fetch = &reply["fetch"][0];
        assert_eq!(fetch["url"], format!("{ADDRESS}/api/template"));
        assert_eq!(fetch["method"], "POST");
        assert!(fetch["json"]["template"].as_str().unwrap().contains("area_name"));
        let manifest: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
        assert_eq!(manifest["servers"][0]["id"], SERVER);
        assert_eq!(manifest["servers"][0]["readPaths"], json!([TEMPLATE_PATH]));
        assert_eq!(manifest["secrets"][0]["server"], SERVER);
        check_manifest(include_str!("../manifest.json"), include_str!("lib.rs"), &[]);
    }

    #[test]
    fn without_an_address_it_explains_instead_of_fetching() {
        let reply = run(respond, json!({"phase": "plan", "query": ""}));
        assert!(reply.get("fetch").is_none());
        assert_eq!(reply["items"][0]["title"], NO_SERVER);
    }

    #[test]
    fn rows_are_sorted_by_room_and_carry_state_symbol_and_actions() {
        let rows = items(respond, request(json!({})));
        assert_eq!(titles(&rows), ["Guest mode", "Porch light", "Bedroom fan", "Garage door", "Back door", "Front door", "Kettle", "Kitchen"]);
        let kitchen = rows.iter().find(|row| row["title"] == "Kitchen").unwrap();
        assert_eq!(kitchen["subtitle"], "Kitchen · On");
        assert_eq!((kitchen["symbol"].as_str(), kitchen["tone"].as_str(), kitchen["primaryAction"].as_str()),
                   (Some("light"), Some("positive"), Some(TOGGLE)));
        assert_eq!(kitchen["url"], format!("{ADDRESS}/history?entity_id=light.kitchen"));
        let front = rows.iter().find(|row| row["title"] == "Front door").unwrap();
        assert!(front.get("primaryAction").is_none(), "Return never unlocks a door");
        assert!(front.get("tone").is_none());
        assert!(front["actions"].as_array().unwrap().iter().any(|action| action["id"] == UNLOCK));
        let back = rows.iter().find(|row| row["title"] == "Back door").unwrap();
        assert_eq!((back["primaryAction"].as_str(), back["symbol"].as_str(), back["tone"].as_str()),
                   (Some(LOCK), Some("unlock"), Some("warning")));
        let fan = rows.iter().find(|row| row["title"] == "Bedroom fan").unwrap();
        assert!(fan.get("primaryAction").is_none(), "an unavailable device has nothing to toggle");
        assert_eq!(fan["actions"].as_array().unwrap().len(), 1, "only the widget action is offered");
    }

    #[test]
    fn typed_words_and_the_dropdown_narrow_the_list() {
        assert_eq!(titles(&items(respond, request(json!({"query": "kitchen"})))), ["Kettle", "Kitchen"]);
        assert_eq!(titles(&items(respond, request(json!({"query": "hall front"})))), ["Front door"]);
        assert_eq!(titles(&items(respond, request(json!({"filter": "lights"})))), ["Porch light", "Kitchen"]);
        assert_eq!(titles(&items(respond, request(json!({"filter": "switches"})))), ["Guest mode", "Kettle"]);
        assert_eq!(titles(&items(respond, request(json!({"filter": "covers"})))), ["Garage door"]);
        assert_eq!(titles(&items(respond, request(json!({"filter": "locks"})))), ["Back door", "Front door"]);
        assert_eq!(titles(&items(respond, request(json!({"filter": "fans"})))), ["Bedroom fan"]);
        assert_eq!(titles(&items(respond, request(json!({"query": "attic"})))), [NO_MATCH]);
    }

    #[test]
    fn failures_explain_themselves() {
        let failing = |status: i64, body: &str| items(respond, request(json!({"responses": [{"url": "", "status": status, "body": body}]})));
        assert_eq!(titles(&failing(0, "")), [UNREACHABLE]);
        assert_eq!(titles(&failing(401, "")), [REFUSED]);
        assert_eq!(titles(&failing(400, "TemplateError")), [UNREADABLE]);
        assert_eq!(titles(&failing(200, "not json")), [UNREADABLE]);
        assert_eq!(titles(&failing(200, "[]")), [NOTHING]);
    }

    #[test]
    fn actions_call_the_matching_service_for_that_entity() {
        let toggle = run(respond, action(TOGGLE, "light.kitchen", "Kitchen", Value::Null));
        assert_eq!(toggle["fetch"][0]["url"], format!("{ADDRESS}/api/services/homeassistant/toggle"));
        assert_eq!(toggle["fetch"][0]["json"], json!({"entity_id": "light.kitchen"}));
        assert_eq!(toggle["state"], "Toggled\nKitchen");
        let unlock = run(respond, action(UNLOCK, "lock.front_door", "Front door", Value::Null));
        assert_eq!(unlock["fetch"][0]["url"], format!("{ADDRESS}/api/services/lock/unlock"));
        let cover = run(respond, action(TOGGLE, "cover.garage_door", "Garage door", Value::Null));
        assert_eq!(cover["fetch"][0]["url"], format!("{ADDRESS}/api/services/cover/toggle"));
        let mismatched = run(respond, action(UNLOCK, "light.kitchen", "Kitchen", Value::Null));
        assert_eq!(mismatched["notice"], UNKNOWN_ACTION, "an action that doesn't fit the device sends nothing");
        let forged = run(respond, action(TOGGLE, "light.kitchen/../x", "Kitchen", Value::Null));
        assert_eq!(forged["notice"], NO_ENTITY);
    }

    #[test]
    fn the_render_after_an_action_confirms_it() {
        let confirm = |status: i64| run(respond, json!({"phase": "render", "action": TOGGLE, "state": "Toggled\nKitchen",
            "servers": {"home": ADDRESS}, "responses": [{"url": "", "status": status, "body": "[]"}]}));
        assert_eq!(confirm(200)["notice"], "Toggled Kitchen");
        assert_eq!(confirm(401)["notice"], REFUSED);
        assert_eq!(confirm(500)["notice"], "Home Assistant couldn't change Kitchen (error 500).");
    }

    #[test]
    fn pinned_devices_fill_the_widget() {
        assert_eq!(titles(&items(respond, request(json!({"query": "pinned"})))), [NO_PINNED]);
        let pin = run(respond, action(PIN, "lock.front_door", "Front door", json!({"pinned": ["light.kitchen"]})));
        assert_eq!(pin["storage"], json!({"pinned": ["light.kitchen", "lock.front_door"]}));
        assert_eq!(pin["notice"], "Front door is in the widget");
        let widget = items(respond, request(json!({"query": "pinned", "storage": pin["storage"].clone()})));
        assert_eq!(titles(&widget), ["Kitchen", "Front door"]);
        assert!(widget[0]["actions"].as_array().unwrap().iter().any(|action| action["id"] == UNPIN));
        let unpin = run(respond, action(UNPIN, "light.kitchen", "Kitchen", pin["storage"].clone()));
        assert_eq!(unpin["storage"], json!({"pinned": ["lock.front_door"]}));
        let full: Vec<String> = (0..8).map(|n| format!("light.l{n}")).collect();
        let refused = run(respond, action(PIN, "lock.front_door", "Front door", json!({"pinned": full})));
        assert_eq!(refused["notice"], FULL);
        assert!(refused.get("storage").is_none());
    }
}
