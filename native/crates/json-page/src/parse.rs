use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Parsed {
    Empty,
    Invalid { line: usize },
    Valid(Value),
}

pub fn parse(text: &str) -> Parsed {
    if text.trim().is_empty() {
        return Parsed::Empty;
    }

    match serde_json::from_str(text) {
        Ok(value) => Parsed::Valid(value),
        Err(error) => Parsed::Invalid { line: error.line() },
    }
}

/// `JSON.stringify(value, null, 2)`, as the web UI formats.
pub fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

pub fn minified(value: &Value) -> String {
    value.to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn blank_text_is_empty_not_invalid() {
        assert_eq!(parse("  \n "), Parsed::Empty);
    }

    #[test]
    fn names_the_line_of_the_error() {
        assert_eq!(
            parse("{\n  \"a\": 1,\n  \"b\": oops\n}"),
            Parsed::Invalid { line: 3 }
        );
        assert_eq!(parse("{\n  \"a\": 1,\n"), Parsed::Invalid { line: 3 });
    }

    #[test]
    fn formats_with_two_spaces_and_minifies() {
        let value = json!({ "a": [1, 2], "b": {} });

        assert_eq!(
            pretty(&value),
            "{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\": {}\n}"
        );
        assert_eq!(minified(&value), r#"{"a":[1,2],"b":{}}"#);
    }
}
