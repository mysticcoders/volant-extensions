//! Year Progress: how much of the year, quarter, month, week and day has passed, and of date ranges the
//! owner names, as rows with a progress bar and a widget of rings. Offline: it reads no website.
//!
//! The module has no clock. Volant sends `now` in Unix seconds and, with the `local-time` permission,
//! the Mac's UTC offset and first weekday (Volant 0.4.18 and later), so periods start at the owner's
//! midnight rather than UTC's. The offset is the one in effect now, so a period that began before a
//! daylight saving change is off by that hour, about 0.01% of a year.
use volant_extension_kit::{volant_progress_extension, Badge, Boxes, Item, LocalTime, ProgressItem, ProgressReply, Request};

const DAY: i64 = 86_400;
const SEPARATOR: &str = " · ";
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const SHORT_MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const RANGE_HELP: &str = "Write each range as a name and two dates, such as Launch 2027-01-06 to 2027-03-28";
const NO_MATCH: &str = "No period matches";
const MAX_RANGES: usize = 20;
/// The most days a range draws as boxes; Volant draws at most 400, and a longer range keeps its bar.
const MAX_RANGE_BOXES: i64 = 371;

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date of a day number from `days_from_civil`, as (year, month 1–12, day 1–31).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

/// A span of local time, in local seconds since 1970.
struct Span {
    start: i64,
    end: i64,
}

impl Span {
    fn days(start_day: i64, end_day: i64) -> Span {
        Span { start: start_day * DAY, end: end_day * DAY }
    }

    /// How much has passed at `local`, from 0 to 1.
    fn fraction(&self, local: i64) -> f64 {
        ((local - self.start) as f64 / (self.end - self.start) as f64).clamp(0.0, 1.0)
    }

    /// Which day of the span `local` falls on, from 1, and how many days it has.
    fn day_of(&self, local: i64) -> (i64, i64) {
        (local.div_euclid(DAY) - self.start.div_euclid(DAY) + 1, (self.end - self.start) / DAY)
    }

    /// Whole days from today to the span's end, today included.
    fn days_left(&self, local: i64) -> i64 {
        self.end.div_euclid(DAY) - local.div_euclid(DAY)
    }

    /// The span's days as boxes in week columns, like a contribution graph: one row per weekday from
    /// `first_weekday`, the first day placed on its weekday, and every day before today filled.
    fn day_boxes(&self, local: i64, first_weekday: i64) -> Boxes {
        let (start, total) = (self.start.div_euclid(DAY), (self.end - self.start) / DAY);
        let filled = (local.div_euclid(DAY) - start).clamp(0, total);
        Boxes { total: total as u32, filled: filled as u32, columns: None, rows: Some(7), leading: Some(weekday_place(start, first_weekday) as u32) }
    }
}

/// Where a day falls in a week starting on `first_weekday` (0 is Sunday), from 0.
fn weekday_place(day: i64, first_weekday: i64) -> i64 {
    ((day + 4).rem_euclid(7) - first_weekday).rem_euclid(7)
}

/// "1 day" or "17 days".
fn days(count: i64) -> String {
    if count == 1 { "1 day".into() } else { format!("{count} days") }
}

/// The percentage passed, rounded down so a period reads 100% only once it is over: "95%" or "95.5%".
fn percent(fraction: f64, decimals: usize) -> String {
    let value = fraction * 100.0;
    let shown = if decimals == 0 { value.floor() } else { (value * 10.0).floor() / 10.0 };
    format!("{shown:.decimals$}%")
}

/// "Day 349 of 365 · 17 days left".
fn day_progress(span: &Span, local: i64) -> String {
    let (day, total) = span.day_of(local);
    format!("Day {day} of {total}{SEPARATOR}{} left", days(span.days_left(local)))
}

/// "5 h 48 m left" for the rest of today.
fn time_left(seconds: i64) -> String {
    let minutes = (seconds + 59) / 60;
    match (minutes / 60, minutes % 60) {
        (0, minute) => format!("{minute} m left"),
        (hour, 0) => format!("{hour} h left"),
        (hour, minute) => format!("{hour} h {minute} m left"),
    }
}

/// One row: its title, what it says about the period, how far along it is, the boxes that show it, and
/// words it answers to.
struct Row {
    title: String,
    subtitle: String,
    fraction: f64,
    boxes: Option<Boxes>,
    words: &'static str,
}

/// The calendar periods around `local`: year, quarter, month, the week starting on `first_weekday` (0
/// is Sunday), and today.
fn periods(local: i64, first_weekday: i64) -> Vec<Row> {
    let today = local.div_euclid(DAY);
    let (year, month, _) = civil_from_days(today);
    let quarter = (month - 1) / 3;
    let next_year = days_from_civil(year + 1, 1, 1);
    let year_span = Span::days(days_from_civil(year, 1, 1), next_year);
    let quarter_span = Span::days(days_from_civil(year, quarter * 3 + 1, 1), if quarter == 3 { next_year } else { days_from_civil(year, quarter * 3 + 4, 1) });
    let month_span = Span::days(days_from_civil(year, month, 1), if month == 12 { next_year } else { days_from_civil(year, month + 1, 1) });
    let weekday = (today + 4).rem_euclid(7);
    let week_start = today - (weekday - first_weekday).rem_euclid(7);
    let week_span = Span::days(week_start, week_start + 7);
    let day_span = Span::days(today, today + 1);
    let month_days = (month_span.end - month_span.start) / DAY;
    let month_boxes = Boxes { total: month_days as u32, filled: (today - month_span.start / DAY) as u32, columns: Some(7), rows: None,
                              leading: Some(weekday_place(month_span.start / DAY, first_weekday) as u32) };
    let week_boxes = Boxes { total: 7, filled: (today - week_start) as u32, columns: None, rows: None, leading: None };
    let hour_boxes = Boxes { total: 24, filled: ((local - today * DAY) / 3600) as u32, columns: Some(12), rows: None, leading: None };
    vec![
        Row { title: year.to_string(), subtitle: day_progress(&year_span, local), fraction: year_span.fraction(local),
              boxes: Some(year_span.day_boxes(local, first_weekday)), words: "year" },
        Row { title: format!("Q{}", quarter + 1), subtitle: day_progress(&quarter_span, local), fraction: quarter_span.fraction(local),
              boxes: Some(quarter_span.day_boxes(local, first_weekday)), words: "quarter" },
        Row { title: MONTHS[(month - 1) as usize].into(), subtitle: day_progress(&month_span, local), fraction: month_span.fraction(local),
              boxes: Some(month_boxes), words: "month" },
        Row { title: "This Week".into(), subtitle: format!("{}{SEPARATOR}{} left", WEEKDAYS[weekday as usize], days(week_span.days_left(local))),
              fraction: week_span.fraction(local), boxes: Some(week_boxes), words: "week" },
        Row { title: "Today".into(), subtitle: time_left(day_span.end - local), fraction: day_span.fraction(local), boxes: Some(hour_boxes), words: "day today" },
    ]
}

/// "Jan 6", or "Jan 6, 2027" in another year than `year`.
fn short_date(day: i64, year: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    let month = SHORT_MONTHS[(m - 1) as usize];
    if y == year { format!("{month} {d}") } else { format!("{month} {d}, {y}") }
}

/// The day number of an ISO date such as 2027-01-06, if it is a real date.
fn parse_date(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts[..] else { return None };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let (year, month, day) = (year.parse::<i64>().ok()?, month.parse::<i64>().ok()?, day.parse::<i64>().ok()?);
    let days = days_from_civil(year, month, day);
    (civil_from_days(days) == (year, month, day)).then_some(days)
}

/// One named range from the owner's list, such as "Launch 2027-01-06 to 2027-03-28": the name is the
/// text before the first date, and the range runs through the whole of its last day. Returns the
/// entry as written when it can't be read.
fn parse_range(entry: &str) -> Result<(String, i64, i64), String> {
    let dates: Vec<(usize, i64)> = entry.char_indices()
        .filter_map(|(at, _)| entry.get(at..at + 10).and_then(parse_date).map(|day| (at, day)))
        .collect();
    let (Some(&(first_at, start)), Some(&(_, last))) = (dates.first(), dates.get(1)) else { return Err(entry.into()) };
    let name = entry[..first_at].trim().trim_end_matches([':', '-', '–']).trim();
    if name.is_empty() || last < start {
        return Err(entry.into());
    }
    Ok((name.into(), start, last + 1))
}

/// A row for a named range: how far through it today is, or when it starts or ended, with a box for each
/// day when it is short enough to draw.
fn range_row(name: String, start: i64, end: i64, local: i64, first_weekday: i64) -> Row {
    let span = Span::days(start, end);
    let today = local.div_euclid(DAY);
    let year = civil_from_days(today).0;
    let dates = format!("{} – {}", short_date(start, year), short_date(end - 1, year));
    let state = if local < span.start {
        format!("Starts in {}", days(start - today))
    } else if local >= span.end {
        format!("Ended {}", short_date(end - 1, year))
    } else {
        format!("{} left", days(span.days_left(local)))
    };
    let boxes = (end - start <= MAX_RANGE_BOXES).then(|| span.day_boxes(local, first_weekday));
    Row { title: name, subtitle: format!("{dates}{SEPARATOR}{state}"), fraction: span.fraction(local), boxes, words: "" }
}

/// The calendar periods, then the owner's ranges, filtered by what's typed.
fn respond(request: &Request) -> Result<ProgressReply, String> {
    let LocalTime { utc_offset, first_weekday } = request.local_time().unwrap_or(LocalTime { utc_offset: 0, first_weekday: 2 });
    let local = request.now + utc_offset;
    let first_weekday = match request.preferences.string("weekStart", "system") {
        "sunday" => 0,
        "monday" => 1,
        _ => i64::from(first_weekday.clamp(1, 7)) - 1,
    };
    let decimals = if request.preferences.string("precision", "whole") == "tenths" { 1 } else { 0 };
    let show_boxes = request.preferences.string("rowStyle", "boxes") == "boxes";
    let mut rows = periods(local, first_weekday);
    let mut unreadable = Vec::new();
    for entry in request.preferences.string("ranges", "").split([';', '\n']).map(str::trim).filter(|entry| !entry.is_empty()).take(MAX_RANGES) {
        match parse_range(entry) {
            Ok((name, start, end)) => rows.push(range_row(name, start, end, local, first_weekday)),
            Err(entry) => unreadable.push(entry),
        }
    }
    let query = request.query.trim().to_lowercase();
    let mut items: Vec<ProgressItem> = rows.into_iter()
        .filter(|row| query.is_empty() || row.title.to_lowercase().contains(&query) || row.words.contains(&query))
        .map(|row| {
            let item = ProgressItem::new(Item {
                title: row.title,
                subtitle: Some(row.subtitle),
                badges: vec![Badge { symbol: None, text: percent(row.fraction, decimals) }],
                ..Default::default()
            }, Some(row.fraction));
            match row.boxes.filter(|_| show_boxes) {
                Some(boxes) => item.with_boxes(boxes),
                None => item,
            }
        })
        .collect();
    if query.is_empty() {
        items.extend(unreadable.into_iter().map(|entry| ProgressItem::new(Item {
            title: format!("Couldn’t read “{entry}”"),
            subtitle: Some(RANGE_HELP.into()),
            tone: Some("warning".into()),
            ..Default::default()
        }, None)));
    }
    if items.is_empty() {
        items.push(ProgressItem::new(Item::titled(format!("{NO_MATCH} “{}”", request.query.trim())), None));
    }
    Ok(ProgressReply::items(items))
}

volant_progress_extension!(respond);

#[cfg(test)]
mod tests {
    use super::*;
    use volant_extension_kit::handle_progress;
    use volant_extension_kit::serde_json::{self, json, Value};
    use volant_extension_kit::testing::check_manifest;

    /// 2026-12-15 22:00 in Los Angeles (PST, UTC−8), a Tuesday, which is already the 16th in UTC.
    const NOW: i64 = 1_797_400_800;
    const PACIFIC: i64 = -28_800;

    fn rows(request: Value) -> Vec<Value> {
        let reply: Value = serde_json::from_str(&handle_progress(request.to_string().as_bytes(), respond)).unwrap();
        reply["items"].as_array().cloned().unwrap_or_default()
    }

    /// A request at `NOW` in Los Angeles with Sunday-first weeks, with `extra` fields added or replaced.
    fn pacific(extra: Value) -> Value {
        let mut request = json!({"phase": "render", "query": "", "now": NOW, "localTime": {"utcOffset": PACIFIC, "firstWeekday": 1}});
        if let (Some(request), Some(extra)) = (request.as_object_mut(), extra.as_object()) {
            request.extend(extra.clone());
        }
        request
    }

    #[test]
    fn dates_round_trip_across_leap_years_and_eras() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2024, 12, 31), (2026, 12, 15), (2100, 3, 1), (1969, 12, 31)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(parse_date("2026-02-29"), None, "2026 is not a leap year");
        assert_eq!(parse_date("2028-02-29").map(civil_from_days), Some((2028, 2, 29)));
    }

    #[test]
    fn periods_follow_the_owners_clock_not_utc() {
        let rows = rows(pacific(json!({})));
        let titles: Vec<&str> = rows.iter().map(|row| row["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["2026", "Q4", "December", "This Week", "Today"]);
        assert_eq!(rows[0]["subtitle"], "Day 349 of 365 · 17 days left", "still the 15th in Los Angeles");
        assert_eq!(rows[1]["subtitle"], "Day 76 of 92 · 17 days left");
        assert_eq!(rows[2]["subtitle"], "Day 15 of 31 · 17 days left");
        assert_eq!(rows[3]["subtitle"], "Tuesday · 5 days left", "a Sunday week runs from the 13th to the 19th");
        assert_eq!(rows[4]["subtitle"], "2 h left");
        assert_eq!(rows[0]["badges"][0]["text"], "95%");
        assert_eq!(rows[4]["badges"][0]["text"], "91%");
        assert!((rows[4]["progress"].as_f64().unwrap() - 22.0 / 24.0).abs() < 1e-9);
        assert!((rows[0]["progress"].as_f64().unwrap() - (348.0 + 22.0 / 24.0) / 365.0).abs() < 1e-9);
    }

    #[test]
    fn the_week_starts_where_the_mac_or_the_owner_says() {
        let monday = rows(pacific(json!({"localTime": {"utcOffset": PACIFIC, "firstWeekday": 2}})));
        assert_eq!(monday[3]["subtitle"], "Tuesday · 6 days left");
        let sunday = rows(pacific(json!({"preferences": {"weekStart": "sunday"}, "localTime": {"utcOffset": PACIFIC, "firstWeekday": 2}})));
        assert_eq!(sunday[3]["subtitle"], "Tuesday · 5 days left");
        assert_eq!(rows(pacific(json!({"preferences": {"weekStart": "monday"}})))[3]["subtitle"], "Tuesday · 6 days left");
    }

    #[test]
    fn without_local_time_it_counts_in_utc() {
        assert_eq!(rows(json!({"phase": "render", "now": NOW}))[2]["subtitle"], "Day 16 of 31 · 16 days left");
    }

    #[test]
    fn precision_and_filtering() {
        assert_eq!(rows(pacific(json!({"preferences": {"precision": "tenths"}})))[0]["badges"][0]["text"], "95.5%");
        let week = rows(pacific(json!({"query": "week"})));
        assert_eq!((week.len(), week[0]["title"].as_str()), (1, Some("This Week")));
        assert_eq!(rows(pacific(json!({"query": "today"})))[0]["title"], "Today");
        let none = rows(pacific(json!({"query": "zzz"})));
        assert_eq!(none[0]["title"], "No period matches “zzz”");
        assert!(none[0].get("progress").is_none());
    }

    #[test]
    fn named_ranges_show_progress_before_during_and_after() {
        let ranges = "Launch: 2026-10-01 to 2027-01-31; Trip 2027-02-01..2027-02-10\nSprint 2026-12-01 - 2026-12-14; nonsense; Backwards 2027-01-02 2027-01-01";
        let rows = rows(pacific(json!({"preferences": {"ranges": ranges}})));
        let named: Vec<(&str, &str)> = rows[5..].iter().map(|row| (row["title"].as_str().unwrap(), row["subtitle"].as_str().unwrap())).collect();
        assert_eq!(named[0], ("Launch", "Oct 1 – Jan 31, 2027 · 48 days left"));
        assert_eq!(named[1], ("Trip", "Feb 1, 2027 – Feb 10, 2027 · Starts in 48 days"));
        assert_eq!(named[2], ("Sprint", "Dec 1 – Dec 14 · Ended Dec 14"));
        assert_eq!(named[3].0, "Couldn’t read “nonsense”");
        assert_eq!(named[4].0, "Couldn’t read “Backwards 2027-01-02 2027-01-01”");
        assert_eq!((rows[6]["progress"].as_f64(), rows[7]["progress"].as_f64()), (Some(0.0), Some(1.0)));
        assert_eq!(rows[8]["tone"], "warning");
    }

    #[test]
    fn periods_carry_boxes_laid_out_by_week_and_calendar() {
        let periods = rows(pacific(json!({})));
        assert_eq!(periods[0]["boxes"], json!({"total": 365, "filled": 348, "rows": 7, "leading": 4}), "Jan 1 2026 was a Thursday");
        assert_eq!(periods[1]["boxes"], json!({"total": 92, "filled": 75, "rows": 7, "leading": 4}), "Oct 1 was a Thursday too");
        assert_eq!(periods[2]["boxes"], json!({"total": 31, "filled": 14, "columns": 7, "leading": 2}), "Dec 1 was a Tuesday");
        assert_eq!(periods[3]["boxes"], json!({"total": 7, "filled": 2}));
        assert_eq!(periods[4]["boxes"], json!({"total": 24, "filled": 22, "columns": 12}), "two rows of twelve hours");
        let monday = rows(pacific(json!({"localTime": {"utcOffset": PACIFIC, "firstWeekday": 2}})));
        assert_eq!(monday[2]["boxes"]["leading"], 1, "Monday-first, Tuesday the 1st takes the second place");
        let bars = rows(pacific(json!({"preferences": {"rowStyle": "bars"}})));
        assert!(bars.iter().all(|row| row.get("boxes").is_none()));
        let ranges = rows(pacific(json!({"preferences": {"ranges": "Sprint 2026-12-01 to 2026-12-14; Decade 2020-01-01 to 2029-12-31"}})));
        assert_eq!(ranges[5]["boxes"], json!({"total": 14, "filled": 14, "rows": 7, "leading": 2}));
        assert!(ranges[6].get("boxes").is_none(), "a decade is too many days to draw");
    }

    #[test]
    fn the_code_matches_its_manifest() {
        check_manifest(include_str!("../manifest.json"), include_str!("lib.rs"), &[]);
    }
}
