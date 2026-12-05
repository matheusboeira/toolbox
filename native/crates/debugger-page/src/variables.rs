use std::collections::{HashMap, HashSet};

use serde_json::Value;

pub const WATCHES_KEY: &str = "toolbox.debugger.watches";

/// Joins the names on a row's path; a property name may hold any other character.
const PATH_SEPARATOR: char = '\u{1f}';

/// `object_id` is set only for a value that can be opened, so its properties can be asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub object_id: Option<String>,
}

/// A row of a flattened variable tree. Rows are told apart by their path of names, since the browser may hand out a
/// new object id for the same object, and a cycle would otherwise open itself forever.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableRow {
    pub path: String,
    pub depth: usize,
    pub variable: Variable,
    pub is_open: bool,
}

pub struct VariableTree<'tree> {
    pub open_paths: &'tree HashSet<String>,
    pub children: &'tree HashMap<String, Vec<Variable>>,
}

/// Strings are quoted, everything else reads as the browser's own description of it.
pub fn describe_value(remote: &Value) -> String {
    if remote["type"] == "string" {
        return remote["value"].to_string();
    }
    if let Some(description) = remote["description"].as_str() {
        return description.to_owned();
    }
    match &remote["value"] {
        Value::Null if remote.get("value").is_none() => {
            remote["type"].as_str().unwrap_or_default().to_owned()
        }
        value => value.to_string(),
    }
}

pub fn is_expandable(remote: &Value) -> bool {
    remote["type"] == "object" && remote["subtype"] != "null" && remote["objectId"].is_string()
}

pub fn variable_of(name: &str, remote: &Value) -> Variable {
    Variable {
        name: name.to_owned(),
        value: describe_value(remote),
        object_id: is_expandable(remote)
            .then(|| remote["objectId"].as_str().map(str::to_owned))
            .flatten(),
    }
}

/// The variables of a `Runtime.getProperties` answer. A getter has no value until it runs, so it reads as empty.
pub fn variables_of(result: &Value) -> Vec<Variable> {
    let properties = result["result"].as_array().map_or(&[][..], Vec::as_slice);
    properties
        .iter()
        .map(|property| {
            variable_of(
                property["name"].as_str().unwrap_or_default(),
                &property["value"],
            )
        })
        .collect()
}

pub fn with_watch(expressions: &[String], text: &str) -> Vec<String> {
    let expression = text.trim();
    let mut watches = expressions.to_vec();
    if !expression.is_empty() && !watches.iter().any(|known| known == expression) {
        watches.push(expression.to_owned());
    }
    watches
}

pub fn child_path(parent: &str, name: &str) -> String {
    format!("{parent}{PATH_SEPARATOR}{name}")
}

/// An open row shows its properties under it once they have arrived.
pub fn variable_rows(
    parent: &str,
    variables: &[Variable],
    depth: usize,
    tree: &VariableTree,
) -> Vec<VariableRow> {
    variables
        .iter()
        .flat_map(|variable| {
            let path = child_path(parent, &variable.name);
            let is_open = variable.object_id.is_some() && tree.open_paths.contains(&path);
            let children = variable
                .object_id
                .as_ref()
                .filter(|_| is_open)
                .and_then(|object_id| tree.children.get(object_id));
            let nested = children
                .map(|children| variable_rows(&path, children, depth + 1, tree))
                .unwrap_or_default();
            let row = VariableRow {
                path,
                depth,
                variable: variable.clone(),
                is_open,
            };
            std::iter::once(row).chain(nested)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn describes_values_as_the_browser_does() {
        assert_eq!(
            describe_value(&json!({ "type": "string", "value": "ana" })),
            "\"ana\""
        );
        assert_eq!(
            describe_value(&json!({ "type": "object", "description": "Array(2)" })),
            "Array(2)"
        );
        assert_eq!(
            describe_value(&json!({ "type": "boolean", "value": true })),
            "true"
        );
        assert_eq!(describe_value(&json!({ "type": "undefined" })), "undefined");
        assert_eq!(
            describe_value(&json!({ "type": "object", "subtype": "null", "value": null })),
            "null"
        );
        assert_eq!(describe_value(&Value::Null), "");
    }

    #[test]
    fn opens_only_objects_with_an_id() {
        let answer = json!({ "result": [
            { "name": "user", "value": { "type": "object", "objectId": "1", "description": "Object" } },
            { "name": "empty", "value": { "type": "object", "subtype": "null", "value": null } },
            { "name": "getter" },
        ] });

        let variables = variables_of(&answer);

        assert_eq!(variables[0].object_id.as_deref(), Some("1"));
        assert_eq!(variables[1].object_id, None);
        assert_eq!(variables[2].value, "");
    }

    #[test]
    fn adds_a_watch_once_and_ignores_blanks() {
        let watches = vec!["a".to_owned()];

        assert_eq!(with_watch(&watches, " b "), vec!["a", "b"]);
        assert_eq!(with_watch(&watches, "a"), vec!["a"]);
        assert_eq!(with_watch(&watches, "  "), vec!["a"]);
    }

    #[test]
    fn flattens_open_rows_by_path_even_through_a_cycle() {
        let node = |name: &str, object_id: &str| Variable {
            name: name.to_owned(),
            value: "Object".to_owned(),
            object_id: Some(object_id.to_owned()),
        };
        let children = HashMap::from([("1".to_owned(), vec![node("me", "1")])]);
        let me = child_path("scope", "me");
        let open_paths = HashSet::from([me.clone()]);
        let tree = VariableTree {
            open_paths: &open_paths,
            children: &children,
        };

        let rows = variable_rows("scope", &[node("me", "1")], 0, &tree);

        assert_eq!(rows.len(), 2);
        assert!(rows[0].is_open);
        assert_eq!((rows[1].depth, rows[1].is_open), (1, false));
        assert_eq!(rows[1].path, child_path(&me, "me"));
    }
}
