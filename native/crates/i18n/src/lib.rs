use std::sync::LazyLock;

use serde_json::Value;

/// The web UI's own file, so both apps read the same texts.
const MESSAGES_JSON: &str = include_str!("../../../../src/i18n/locales/pt-BR.json");

const THOUSANDS_SEPARATOR: char = '.';

static MESSAGES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(MESSAGES_JSON).expect("pt-BR.json is valid JSON"));

/// A value for a `{name}` placeholder. Numbers are formatted for pt-BR, and `count` picks the plural form.
#[derive(Clone, Copy, Debug)]
pub enum Param<'a> {
    Number(i64),
    Text(&'a str),
}

impl From<usize> for Param<'_> {
    fn from(number: usize) -> Self {
        Self::Number(i64::try_from(number).unwrap_or(i64::MAX))
    }
}

impl<'a> From<&'a str> for Param<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(text)
    }
}

/// shortcut: keys are plain strings checked only at run time (a missing key shows itself), generate a typed key
/// list from pt-BR.json in a build script once more pages are ported.
pub fn t(key: &str) -> String {
    t_with(key, &[])
}

pub fn t_with(key: &str, params: &[(&str, Param)]) -> String {
    let Some(message) = lookup(key) else {
        return key.to_owned();
    };
    let count = params
        .iter()
        .find_map(|(name, value)| match (*name, value) {
            ("count", Param::Number(number)) => Some(*number),
            _ => None,
        });
    let text = match (message, count) {
        (Value::Object(forms), count) => plural_form(forms, count.unwrap_or(0)),
        (Value::String(text), _) => Some(text.as_str()),
        _ => None,
    };

    text.map_or_else(|| key.to_owned(), |text| interpolate(text, params))
}

fn lookup(key: &str) -> Option<&'static Value> {
    key.split('.')
        .try_fold(&*MESSAGES, |node, part| node.get(part))
}

/// pt-BR's cardinal rule: 0 and 1 are "one". A `zero` form wins for 0, as in the web UI.
fn plural_form(forms: &serde_json::Map<String, Value>, count: i64) -> Option<&str> {
    let category = match count {
        0 if forms.contains_key("zero") => "zero",
        0 | 1 => "one",
        _ => "other",
    };

    forms
        .get(category)
        .or_else(|| forms.get("other"))
        .and_then(Value::as_str)
}

fn interpolate(text: &str, params: &[(&str, Param)]) -> String {
    params.iter().fold(text.to_owned(), |text, (name, value)| {
        let shown = match value {
            Param::Number(number) => format_number(*number),
            Param::Text(text) => (*text).to_owned(),
        };
        text.replace(&format!("{{{name}}}"), &shown)
    })
}

fn format_number(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(THOUSANDS_SEPARATOR);
        }
        grouped.push(digit);
    }
    if number < 0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_keys() {
        assert_eq!(t("json.format"), "Formatar");
    }

    #[test]
    fn shows_a_missing_key_as_itself() {
        assert_eq!(t("json.nothing"), "json.nothing");
    }

    #[test]
    fn picks_plural_forms_by_count() {
        assert_eq!(t_with("json.tree.keys", &[("count", 0.into())]), "{} vazio");
        assert_eq!(
            t_with("json.tree.keys", &[("count", 1.into())]),
            "{} 1 chave"
        );
        assert_eq!(
            t_with("json.tree.items", &[("count", 2.into())]),
            "[] 2 itens"
        );
    }

    #[test]
    fn formats_numbers_for_pt_br() {
        assert_eq!(
            t_with("json.invalid", &[("line", 12345.into())]),
            "JSON inválido na linha 12.345."
        );
        assert_eq!(format_number(-1000), "-1.000");
        assert_eq!(format_number(999), "999");
    }
}
