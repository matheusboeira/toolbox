use std::sync::LazyLock;

use serde_json::Value;

/// The web UI's own file, so both apps read the same texts.
const MESSAGES_JSON: &str = include_str!("../../../../src/i18n/locales/pt-BR.json");

const THOUSANDS_SEPARATOR: char = '.';

const DECIMAL_SEPARATOR: char = ',';

/// Symbols, not unit names, so bytes read "127 B" like the larger sizes.
const BYTE_UNITS: [&str; 4] = ["B", "kB", "MB", "GB"];

const BYTES_PER_UNIT: f64 = 1024.;

/// Intl's pt-BR medium month names.
const MONTHS: [&str; 12] = [
    "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez.",
];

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

/// The Rust side fails with a code (`path-not-found`), and anything else is a failure nobody foresaw.
pub fn error_text(code: &str) -> String {
    let key = format!("errors.{code}");
    if lookup(&key).is_some_and(Value::is_string) {
        t(&key)
    } else {
        t("errors.unknown")
    }
}

/// "127 B", "1,5 kB", "12 MB": one decimal below 10 of a unit, as the web UI's `formatBytes`.
pub fn format_bytes(bytes: u64) -> String {
    let size = bytes.max(1) as f64;
    let exponent = (size.ln() / BYTES_PER_UNIT.ln())
        .floor()
        .clamp(0., (BYTE_UNITS.len() - 1) as f64);
    let value = bytes as f64 / BYTES_PER_UNIT.powf(exponent);
    let unit = BYTE_UNITS[exponent as usize];
    if value < 10. && exponent > 0. {
        let tenths = (value * 10.).round() as i64;
        let shown = if tenths % 10 == 0 {
            format_number(tenths / 10)
        } else {
            format!(
                "{}{DECIMAL_SEPARATOR}{}",
                format_number(tenths / 10),
                tenths % 10
            )
        };
        return format!("{shown} {unit}");
    }

    format!("{} {unit}", format_number(value.round() as i64))
}

/// "5 de dez. de 2026, 01:13", in the system's time zone, as Intl's pt-BR medium date and short time.
pub fn format_date(milliseconds: i64) -> String {
    let Ok(timestamp) = jiff::Timestamp::from_millisecond(milliseconds) else {
        return String::new();
    };
    let date = timestamp.to_zoned_datetime(jiff::tz::TimeZone::system());
    let month = MONTHS[usize::from(date.month().unsigned_abs()) - 1];

    format!(
        "{} de {month} de {}, {:02}:{:02}",
        date.day(),
        date.year(),
        date.hour(),
        date.minute()
    )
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
    fn translates_error_codes_and_falls_back_to_unknown() {
        assert_eq!(error_text("nothing-like-this"), t("errors.unknown"));
        assert_ne!(error_text("invalid-pattern"), t("errors.unknown"));
    }

    #[test]
    fn formats_sizes_as_the_web_ui() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(127), "127 B");
        assert_eq!(format_bytes(1536), "1,5 kB");
        assert_eq!(format_bytes(2048), "2 kB");
        assert_eq!(format_bytes(12 * 1024 * 1024), "12 MB");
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
