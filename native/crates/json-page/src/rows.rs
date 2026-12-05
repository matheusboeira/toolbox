use std::collections::HashSet;

use serde_json::Value;

pub const ROOT_ID: &str = "[]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonKey {
    Name(String),
    Index(usize),
}

pub type JsonPath = Vec<JsonKey>;

/// `child_count` is `None` for a value that holds no others.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonRow<'a> {
    pub id: String,
    pub path: JsonPath,
    pub value: &'a Value,
    pub child_count: Option<usize>,
    pub is_open: bool,
}

/// The path as a JSON array, the same id the web UI gives it.
pub fn path_id(path: &[JsonKey]) -> String {
    let keys: Vec<Value> = path
        .iter()
        .map(|key| match key {
            JsonKey::Name(name) => Value::from(name.as_str()),
            JsonKey::Index(index) => Value::from(*index),
        })
        .collect();

    Value::Array(keys).to_string()
}

/// The visible rows, in reading order: a container's children follow it only while it is open.
pub fn json_rows<'a>(value: &'a Value, open_ids: &HashSet<String>) -> Vec<JsonRow<'a>> {
    let mut rows = Vec::new();
    add_rows(&mut rows, Vec::new(), value, open_ids);

    rows
}

fn add_rows<'a>(
    rows: &mut Vec<JsonRow<'a>>,
    path: JsonPath,
    value: &'a Value,
    open_ids: &HashSet<String>,
) {
    let id = path_id(&path);
    let children = children_of(value);
    let is_open = children.is_some() && open_ids.contains(&id);
    rows.push(JsonRow {
        id,
        path: path.clone(),
        value,
        child_count: children.as_ref().map(Vec::len),
        is_open,
    });
    if !is_open {
        return;
    }

    for (key, child) in children.into_iter().flatten() {
        add_rows(rows, [path.as_slice(), &[key]].concat(), child, open_ids);
    }
}

fn children_of(value: &Value) -> Option<Vec<(JsonKey, &Value)>> {
    match value {
        Value::Array(items) => Some(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| (JsonKey::Index(index), item))
                .collect(),
        ),
        Value::Object(entries) => Some(
            entries
                .iter()
                .map(|(name, child)| (JsonKey::Name(name.clone()), child))
                .collect(),
        ),
        _ => None,
    }
}

pub fn container_ids(value: &Value) -> Vec<String> {
    let mut ids = Vec::new();
    add_container_ids(&mut ids, &[], value);

    ids
}

fn add_container_ids(ids: &mut Vec<String>, path: &[JsonKey], value: &Value) {
    let Some(children) = children_of(value) else {
        return;
    };
    ids.push(path_id(path));
    for (key, child) in children {
        add_container_ids(ids, &[path, &[key]].concat(), child);
    }
}

/// The path as JavaScript reads it, from `$`, the whole document.
pub fn path_text(path: &[JsonKey]) -> String {
    path.iter().fold(String::from("$"), |text, key| match key {
        JsonKey::Index(index) => format!("{text}[{index}]"),
        JsonKey::Name(name) if is_identifier(name) => format!("{text}.{name}"),
        JsonKey::Name(name) => format!("{text}[{}]", Value::from(name.as_str())),
    })
}

fn is_identifier(name: &str) -> bool {
    let is_part =
        |character: char| character.is_ascii_alphanumeric() || character == '_' || character == '$';
    let mut characters = name.chars();

    characters
        .next()
        .is_some_and(|first| is_part(first) && !first.is_ascii_digit())
        && characters.all(is_part)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn document() -> Value {
        json!({ "user": { "name": "Ana", "tags": ["a", "b"] }, "count": 2 })
    }

    fn name(text: &str) -> JsonKey {
        JsonKey::Name(text.to_owned())
    }

    fn ids(list: &[&str]) -> HashSet<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn shows_only_the_root_while_nothing_is_open() {
        let document = document();
        let rows = json_rows(&document, &HashSet::new());

        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            [ROOT_ID]
        );
    }

    #[test]
    fn lists_the_children_of_open_containers_in_order() {
        let document = document();
        let rows = json_rows(&document, &ids(&[ROOT_ID, &path_id(&[name("user")])]));

        let paths: Vec<JsonPath> = rows.iter().map(|row| row.path.clone()).collect();
        assert_eq!(
            paths,
            [
                vec![],
                vec![name("user")],
                vec![name("user"), name("name")],
                vec![name("user"), name("tags")],
                vec![name("count")],
            ]
        );
        let counts: Vec<Option<usize>> = rows.iter().map(|row| row.child_count).collect();
        assert_eq!(counts, [Some(2), Some(2), None, Some(2), None]);
    }

    #[test]
    fn never_opens_a_plain_value() {
        let value = json!(42);

        assert_eq!(
            json_rows(&value, &ids(&[ROOT_ID])),
            [JsonRow {
                id: ROOT_ID.to_owned(),
                path: vec![],
                value: &value,
                child_count: None,
                is_open: false
            }]
        );
    }

    #[test]
    fn lists_every_object_and_array_the_root_first() {
        assert_eq!(
            container_ids(&document()),
            [
                ROOT_ID.to_owned(),
                path_id(&[name("user")]),
                path_id(&[name("user"), name("tags")])
            ]
        );
    }

    #[test]
    fn writes_ids_as_the_web_ui_does() {
        assert_eq!(path_id(&[name("user"), JsonKey::Index(0)]), r#"["user",0]"#);
    }

    #[test]
    fn reads_paths_like_javascript() {
        assert_eq!(path_text(&[]), "$");
        assert_eq!(
            path_text(&[name("user"), name("tags"), JsonKey::Index(0)]),
            "$.user.tags[0]"
        );
        assert_eq!(
            path_text(&[name("first name"), name("1st")]),
            r#"$["first name"]["1st"]"#
        );
    }
}
