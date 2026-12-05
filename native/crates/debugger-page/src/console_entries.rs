use std::rc::Rc;

use serde_json::Value;

use crate::variables::describe_value;

pub const MAX_LOG_ENTRIES: usize = 2000;
const MAX_HISTORY: usize = 100;

/// `Command` is what the user ran from the panel and `Result` what it gave back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LogLevel {
    Error,
    Warning,
    Info,
    Log,
    Debug,
    Command,
    Result,
}

/// The filter menu's groups; the panel's own lines are always shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LevelGroup {
    Errors,
    Warnings,
    Others,
}

impl LevelGroup {
    pub const ALL: [Self; 3] = [Self::Errors, Self::Warnings, Self::Others];

    pub fn key(self) -> &'static str {
        match self {
            Self::Errors => "errors",
            Self::Warnings => "warnings",
            Self::Others => "others",
        }
    }

    fn holds(self, level: LogLevel) -> bool {
        match self {
            Self::Errors => level == LogLevel::Error,
            Self::Warnings => level == LogLevel::Warning,
            Self::Others => matches!(level, LogLevel::Info | LogLevel::Log | LogLevel::Debug),
        }
    }
}

/// Where the browser says a message came from: a line of the script it ran, from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogPlace {
    pub script_id: Option<String>,
    pub url: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub id: u64,
    pub level: LogLevel,
    pub text: String,
    pub place: Option<LogPlace>,
}

fn level_of(kind: &str) -> LogLevel {
    match kind {
        "error" | "assert" => LogLevel::Error,
        "warning" => LogLevel::Warning,
        "info" => LogLevel::Info,
        "debug" | "verbose" => LogLevel::Debug,
        _ => LogLevel::Log,
    }
}

fn property_text(property: &Value) -> String {
    let value = property["value"].as_str();
    if property["type"] == "string" {
        return Value::from(value.unwrap_or_default()).to_string();
    }
    value
        .or_else(|| property["type"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// Plain objects and arrays show their first properties, as the browser's console does; anything else its
/// description, strings quoted.
pub fn value_text(value: &Value) -> String {
    let preview = &value["preview"];
    let subtype = value["subtype"].as_str();
    let is_previewed = matches!(subtype, None | Some("array"));
    if preview.is_null() || value["type"] != "object" || !is_previewed {
        return describe_value(value);
    }
    let is_array = subtype == Some("array");
    let properties = preview["properties"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let mut items: Vec<String> = properties
        .iter()
        .map(|property| match is_array {
            true => property_text(property),
            false => format!(
                "{}: {}",
                property["name"].as_str().unwrap_or_default(),
                property_text(property)
            ),
        })
        .collect();
    if preview["overflow"] == true {
        items.push("…".to_owned());
    }
    let body = items.join(", ");
    let description = value["description"].as_str().unwrap_or_default();
    match (is_array, description) {
        (true, _) => format!("{description} [{body}]"),
        (false, "Object") => format!("{{{body}}}"),
        (false, _) => format!("{description} {{{body}}}"),
    }
}

/// Strings print bare, as the browser's console shows them.
fn argument_text(value: &Value) -> String {
    match value["value"].as_str() {
        Some(text) if value["type"] == "string" => text.to_owned(),
        _ => value_text(value),
    }
}

fn number_of(value: &Value) -> f64 {
    value["value"]
        .as_f64()
        .or_else(|| value["description"].as_str()?.parse().ok())
        .unwrap_or(f64::NAN)
}

fn substitution(token: char, value: &Value) -> Option<String> {
    match token {
        's' => Some(argument_text(value)),
        'd' | 'i' => Some(number_of(value).trunc().to_string()),
        'f' => Some(number_of(value).to_string()),
        'o' | 'O' => Some(value_text(value)),
        'c' => Some(String::new()),
        _ => None,
    }
}

/// A first string argument is a format, as in the browser's console: `%s`, `%d`, `%o`… take the next arguments in
/// turn and `%c` drops its style. Arguments left over follow it.
pub fn formatted_text(args: &[Value]) -> String {
    let Some((first, rest)) = args
        .split_first()
        .filter(|(first, _)| first["type"] == "string")
    else {
        return args.iter().map(argument_text).collect::<Vec<_>>().join(" ");
    };
    let mut remaining = rest.iter();
    let mut text = String::new();
    let mut chars = first["value"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .peekable();
    while let Some(character) = chars.next() {
        let token = chars.peek().copied().filter(|_| character == '%');
        let replaced = token.and_then(|token| {
            let value = remaining.clone().next()?;
            let replaced = substitution(token, value)?;
            remaining.next();
            Some(replaced)
        });
        match replaced {
            Some(replaced) => {
                chars.next();
                text.push_str(&replaced);
            }
            None => text.push(character),
        }
    }
    std::iter::once(text)
        .chain(remaining.map(argument_text))
        .collect::<Vec<_>>()
        .join(" ")
}

fn top_place(stack_trace: &Value) -> Option<LogPlace> {
    let top = stack_trace["callFrames"].get(0)?;
    Some(LogPlace {
        script_id: top["scriptId"].as_str().map(str::to_owned),
        url: top["url"].as_str().unwrap_or_default().to_owned(),
        line: top["lineNumber"].as_u64().unwrap_or_default() as u32,
        column: top["columnNumber"].as_u64().unwrap_or_default() as u32,
    })
}

fn exception_entry(details: &Value) -> (LogLevel, String, Option<LogPlace>) {
    let place = top_place(&details["stackTrace"]).or_else(|| {
        Some(LogPlace {
            script_id: details["scriptId"].as_str().map(str::to_owned),
            url: details["url"].as_str().unwrap_or_default().to_owned(),
            line: details["lineNumber"].as_u64().unwrap_or_default() as u32,
            column: details["columnNumber"].as_u64().unwrap_or_default() as u32,
        })
    });
    let text = details["exception"]["description"]
        .as_str()
        .or_else(|| details["text"].as_str())
        .unwrap_or_default();
    (LogLevel::Error, text.to_owned(), place)
}

fn browser_entry(entry: &Value) -> (LogLevel, String, Option<LogPlace>) {
    let place = entry["url"].as_str().map(|url| LogPlace {
        script_id: None,
        url: url.to_owned(),
        line: entry["lineNumber"].as_u64().unwrap_or_default() as u32,
        column: 0,
    });
    let text = entry["text"].as_str().unwrap_or_default().to_owned();
    (
        level_of(entry["level"].as_str().unwrap_or_default()),
        text,
        place,
    )
}

/// The entry a console event makes, or nothing for any other event.
pub fn entry_of(method: &str, params: &Value, id: u64) -> Option<LogEntry> {
    let (level, text, place) = match method {
        "Runtime.consoleAPICalled" => {
            let args = params["args"].as_array().map_or(&[][..], Vec::as_slice);
            let level = level_of(params["type"].as_str().unwrap_or_default());
            (
                level,
                formatted_text(args),
                top_place(&params["stackTrace"]),
            )
        }
        "Runtime.exceptionThrown" => exception_entry(&params["exceptionDetails"]),
        "Log.entryAdded" => browser_entry(&params["entry"]),
        _ => return None,
    };
    Some(LogEntry {
        id,
        level,
        text,
        place,
    })
}

/// Tells whether the newest entries pushed older ones out.
pub fn add_entries(
    entries: &mut Vec<Rc<LogEntry>>,
    added: impl IntoIterator<Item = LogEntry>,
) -> bool {
    entries.extend(added.into_iter().map(Rc::new));
    let overflow = entries.len().saturating_sub(MAX_LOG_ENTRIES);
    entries.drain(..overflow);
    overflow > 0
}

fn is_level_shown(level: LogLevel, groups: &[LevelGroup]) -> bool {
    matches!(level, LogLevel::Command | LogLevel::Result)
        || groups.iter().any(|group| group.holds(level))
}

pub fn is_log_shown(entry: &LogEntry, filter: &str, groups: &[LevelGroup]) -> bool {
    is_level_shown(entry.level, groups)
        && entry
            .text
            .to_lowercase()
            .contains(&filter.trim().to_lowercase())
}

pub fn with_command(history: &[String], command: &str) -> Vec<String> {
    let mut kept: Vec<String> = history
        .iter()
        .filter(|line| *line != command)
        .cloned()
        .collect();
    kept.push(command.to_owned());
    let overflow = kept.len().saturating_sub(MAX_HISTORY);
    kept.split_off(overflow)
}

/// Where the arrows move in the history: `None` is the empty line past the newest command.
pub fn history_step(position: Option<usize>, length: usize, is_back: bool) -> Option<usize> {
    let current = position.unwrap_or(length);
    let moved = match is_back {
        true => current.saturating_sub(1),
        false => (current + 1).min(length),
    };
    (moved < length).then_some(moved)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn joins_console_arguments_with_the_calling_line() {
        let params = json!({
            "type": "warning",
            "args": [{ "type": "string", "value": "count" }, { "type": "number", "value": 2, "description": "2" }],
            "stackTrace": { "callFrames": [
                { "scriptId": "7", "url": "http://app/main.js", "lineNumber": 3, "columnNumber": 9 },
            ] },
        });

        let entry = entry_of("Runtime.consoleAPICalled", &params, 0).unwrap();

        assert_eq!(entry.level, LogLevel::Warning);
        assert_eq!(entry.text, "count 2");
        assert_eq!(
            entry.place,
            Some(LogPlace {
                script_id: Some("7".to_owned()),
                url: "http://app/main.js".to_owned(),
                line: 3,
                column: 9
            })
        );
    }

    #[test]
    fn shows_an_uncaught_exception_and_browser_entries() {
        let thrown = json!({ "exceptionDetails": {
            "text": "Uncaught",
            "exception": { "type": "object", "description": "TypeError: x is undefined" },
            "lineNumber": 0,
            "columnNumber": 0,
        } });
        let logged = json!({ "entry": { "level": "other", "text": "hi" } });

        let exception = entry_of("Runtime.exceptionThrown", &thrown, 1).unwrap();
        let browser = entry_of("Log.entryAdded", &logged, 2).unwrap();

        assert_eq!(
            (exception.level, exception.text.as_str()),
            (LogLevel::Error, "TypeError: x is undefined")
        );
        assert_eq!(
            (browser.level, browser.text.as_str(), browser.place),
            (LogLevel::Log, "hi", None)
        );
        assert_eq!(entry_of("Debugger.paused", &json!({}), 3), None);
    }

    #[test]
    fn fills_format_strings_in_turn() {
        let text = |value: &str| json!({ "type": "string", "value": value });
        let number = |value: f64| json!({ "type": "number", "value": value, "description": value.to_string() });

        assert_eq!(
            formatted_text(&[
                text("%s has %d items (%f)"),
                text("cart"),
                number(3.7),
                number(1.5),
                number(9.)
            ]),
            "cart has 3 items (1.5) 9"
        );
        assert_eq!(
            formatted_text(&[text("%cBold%c plain"), text("font-weight: bold"), text("")]),
            "Bold plain"
        );
        assert_eq!(
            formatted_text(&[text("%s and %o"), text("one")]),
            "one and %o"
        );
        assert_eq!(formatted_text(&[number(1.), text("%s")]), "1 %s");
        assert_eq!(formatted_text(&[text("100%"), text("x")]), "100% x");
    }

    #[test]
    fn previews_plain_objects_and_arrays() {
        let object = json!({ "type": "object", "description": "Object", "preview": { "overflow": false, "properties": [
            { "name": "a", "type": "number", "value": "1" },
            { "name": "b", "type": "string", "value": "x" },
        ] } });
        let array = json!({ "type": "object", "subtype": "array", "description": "Array(9)", "preview": {
            "overflow": true, "properties": [{ "name": "0", "type": "number", "value": "1" }],
        } });

        assert_eq!(value_text(&object), "{a: 1, b: \"x\"}");
        assert_eq!(value_text(&array), "Array(9) [1, …]");
        assert_eq!(
            value_text(&json!({ "type": "string", "value": "hi" })),
            "\"hi\""
        );
    }

    #[test]
    fn keeps_the_newest_entries_and_filters_them() {
        let entry = |id: u64, level: LogLevel, text: &str| LogEntry {
            id,
            level,
            text: text.to_owned(),
            place: None,
        };
        let mut entries = Vec::new();
        add_entries(
            &mut entries,
            (0..MAX_LOG_ENTRIES as u64).map(|id| entry(id, LogLevel::Log, "a")),
        );

        let has_dropped = add_entries(
            &mut entries,
            [entry(MAX_LOG_ENTRIES as u64, LogLevel::Log, "b")],
        );

        assert!(has_dropped);
        assert_eq!(entries[0].id, 1);
        let mixed = [
            entry(0, LogLevel::Error, "Boom"),
            entry(1, LogLevel::Log, "boom"),
            entry(2, LogLevel::Error, "other"),
            entry(3, LogLevel::Command, "boom()"),
        ];
        let shown: Vec<u64> = mixed
            .iter()
            .filter(|entry| is_log_shown(entry, " boom", &[LevelGroup::Errors]))
            .map(|entry| entry.id)
            .collect();
        assert_eq!(shown, vec![0, 3]);
    }

    #[test]
    fn walks_the_command_history() {
        let history = with_command(&["a".to_owned(), "b".to_owned()], "a");

        assert_eq!(history, vec!["b", "a"]);
        assert_eq!(history_step(None, 2, true), Some(1));
        assert_eq!(history_step(Some(0), 2, true), Some(0));
        assert_eq!(history_step(Some(1), 2, false), None);
        assert_eq!(history_step(None, 0, true), None);
    }
}
