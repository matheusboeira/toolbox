use serde_json::{Map, Value, json};

use crate::network_requests::NetworkRequest;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFormat {
    CurlBash,
    CurlCmd,
    PowerShell,
    Fetch,
    Url,
}

/// The browser and the connection write these themselves; copied, they would clash with what the tool sends.
const SKIPPED_HEADERS: [&str; 3] = ["content-length", "host", "connection"];
const SHELL_LINE_END: &str = " \\\n";
const CMD_LINE_END: &str = " ^\n";
const POWERSHELL_LINE_END: &str = " `\n";
/// Characters cmd reads as they are, besides letters, digits, `_` and spaces.
const CMD_PLAIN: &str = "-:=+~'/.,?;()*`";
/// Windows PowerShell 5.1 refuses these among `-Headers`: they have parameters of their own.
const POWERSHELL_OWN_HEADERS: [&str; 2] = ["content-type", "user-agent"];

impl CopyFormat {
    pub const ALL: [Self; 5] = [
        Self::CurlBash,
        Self::CurlCmd,
        Self::PowerShell,
        Self::Fetch,
        Self::Url,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::CurlBash => "curlBash",
            Self::CurlCmd => "curlCmd",
            Self::PowerShell => "powerShell",
            Self::Fetch => "fetch",
            Self::Url => "url",
        }
    }
}

fn sent_headers(request: &NetworkRequest) -> Vec<(&str, &str)> {
    request
        .request_headers
        .iter()
        .filter(|(name, _)| {
            !name.starts_with(':') && !SKIPPED_HEADERS.contains(&name.to_lowercase().as_str())
        })
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

fn bash_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// cmd has no quoting that stops `&`, `|` or `%`: each special character gets its own `^`, inside `^"…^"` so curl
/// still sees one argument, and `%^` keeps `%name%` from expanding. The browser's own "Copy as cURL (cmd)" does the
/// same.
fn cmd_quoted(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    let mut quoted = String::with_capacity(escaped.len() * 2);
    let mut characters = escaped.chars().peekable();
    while let Some(character) = characters.next() {
        let is_plain =
            is_word(character) || character.is_whitespace() || CMD_PLAIN.contains(character);
        if !is_plain {
            quoted.push('^');
        }
        quoted.push(character);
        if character == '%' && characters.peek().is_some_and(|next| is_word(*next)) {
            quoted.push('^');
        }
    }
    format!(
        "^\"{}^\"",
        quoted.replace("\r\n", "\n").replace('\n', "^\n\n")
    )
}

fn powershell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn curl(
    request: &NetworkRequest,
    post_data: Option<&str>,
    quote: fn(&str) -> String,
    line_end: &str,
) -> String {
    let mut lines = vec![
        format!("curl {}", quote(&request.url)),
        format!("  -X {}", request.method),
    ];
    lines.extend(
        sent_headers(request)
            .into_iter()
            .map(|(name, value)| format!("  -H {}", quote(&format!("{name}: {value}")))),
    );
    lines.extend(post_data.map(|body| format!("  --data-raw {}", quote(body))));
    lines.join(line_end)
}

fn powershell(request: &NetworkRequest, post_data: Option<&str>) -> String {
    let headers = sent_headers(request);
    let header_value = |wanted: &str| {
        headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| powershell_quoted(value))
    };
    let table: Vec<String> = headers
        .iter()
        .filter(|(name, _)| !POWERSHELL_OWN_HEADERS.contains(&name.to_lowercase().as_str()))
        .map(|(name, value)| {
            format!(
                "  {} = {}",
                powershell_quoted(name),
                powershell_quoted(value)
            )
        })
        .collect();
    let mut lines = vec![
        format!(
            "Invoke-WebRequest -UseBasicParsing -Uri {}",
            powershell_quoted(&request.url)
        ),
        format!("-Method {}", request.method),
    ];
    lines.extend(header_value("user-agent").map(|agent| format!("-UserAgent {agent}")));
    lines.push(format!("-Headers @{{\n{}\n}}", table.join("\n")));
    lines.extend(header_value("content-type").map(|kind| format!("-ContentType {kind}")));
    lines.extend(post_data.map(|body| format!("-Body {}", powershell_quoted(body))));
    lines.join(POWERSHELL_LINE_END)
}

/// The `fetch` options for the request, as the page itself would send them.
fn fetch_init(
    request: &NetworkRequest,
    post_data: Option<&str>,
    headers: Map<String, Value>,
) -> Value {
    let mut init = json!({ "method": request.method, "headers": headers });
    if let Some(body) = post_data {
        init["body"] = json!(body);
    }
    init["credentials"] = json!("include");
    init
}

fn fetch_call(request: &NetworkRequest, post_data: Option<&str>) -> String {
    let headers = sent_headers(request)
        .into_iter()
        .map(|(name, value)| (name.to_owned(), json!(value)))
        .collect();
    let init = fetch_init(request, post_data, headers);
    format!(
        "fetch({}, {});",
        json!(request.url),
        serde_json::to_string_pretty(&init).unwrap_or_default()
    )
}

/// Runs in the page, so its cookies and session go along; the browser itself drops headers a page may not set
/// (`Cookie`, `Host`, `Content-Length`…). A failure shows in the request list, so the page only logs it.
pub fn replay_expression(request: &NetworkRequest, body: Option<&str>) -> String {
    let headers = request
        .request_headers
        .iter()
        .filter(|(name, _)| !name.starts_with(':'))
        .map(|(name, value)| (name.clone(), json!(value)))
        .collect();
    format!(
        "fetch({}, {}).catch((error) => console.warn(error))",
        json!(request.url),
        fetch_init(request, body, headers)
    )
}

pub fn copy_text(format: CopyFormat, request: &NetworkRequest, post_data: Option<&str>) -> String {
    match format {
        CopyFormat::CurlBash => curl(request, post_data, bash_quoted, SHELL_LINE_END),
        CopyFormat::CurlCmd => curl(request, post_data, cmd_quoted, CMD_LINE_END),
        CopyFormat::PowerShell => powershell(request, post_data),
        CopyFormat::Fetch => fetch_call(request, post_data),
        CopyFormat::Url => request.url.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"a":"x&y"}"#;

    fn request() -> NetworkRequest {
        let headers = [
            (":authority", "localhost:9090"),
            ("Content-Type", "application/json"),
            ("Content-Length", "12"),
            ("User-Agent", "Edge"),
            ("Authorization", "Bearer D'Ana"),
        ];
        NetworkRequest {
            request_id: "sign-in".into(),
            method: "POST".into(),
            url: "http://localhost:9090/api/sign-in?next=%home".into(),
            request_headers: headers
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .to_vec(),
            ..NetworkRequest::default()
        }
    }

    fn copied(format: CopyFormat) -> String {
        copy_text(format, &request(), Some(BODY))
    }

    #[test]
    fn writes_curl_for_bash_with_single_quotes() {
        let expected = [
            "curl 'http://localhost:9090/api/sign-in?next=%home'",
            "  -X POST",
            "  -H 'Content-Type: application/json'",
            "  -H 'User-Agent: Edge'",
            "  -H 'Authorization: Bearer D'\\''Ana'",
            r#"  --data-raw '{"a":"x&y"}'"#,
        ]
        .join(" \\\n");
        assert_eq!(copied(CopyFormat::CurlBash), expected);
    }

    #[test]
    fn writes_curl_for_cmd_with_every_special_character_escaped() {
        let text = copied(CopyFormat::CurlCmd);
        let lines: Vec<&str> = text.split(" ^\n").collect();

        assert_eq!(
            lines[0],
            r#"curl ^"http://localhost:9090/api/sign-in?next=^%^home^""#
        );
        assert_eq!(
            lines[lines.len() - 1],
            r#"  --data-raw ^"^{^\^"a^\^":^\^"x^&y^\^"^}^""#
        );
    }

    #[test]
    fn writes_powershell_with_content_type_and_user_agent_as_parameters() {
        let expected = [
            "Invoke-WebRequest -UseBasicParsing -Uri 'http://localhost:9090/api/sign-in?next=%home'",
            "-Method POST",
            "-UserAgent 'Edge'",
            "-Headers @{\n  'Authorization' = 'Bearer D''Ana'\n}",
            "-ContentType 'application/json'",
            r#"-Body '{"a":"x&y"}'"#,
        ]
        .join(" `\n");
        assert_eq!(copied(CopyFormat::PowerShell), expected);
    }

    #[test]
    fn writes_a_fetch_call_with_the_body_and_the_page_cookies() {
        let text = copied(CopyFormat::Fetch);
        let init = text
            .strip_prefix(r#"fetch("http://localhost:9090/api/sign-in?next=%home", "#)
            .and_then(|rest| rest.strip_suffix(");"))
            .expect("a fetch call");
        let init: Value = serde_json::from_str(init).expect("JSON options");

        assert_eq!(init["method"], "POST");
        assert_eq!(init["body"], BODY);
        assert_eq!(init["credentials"], "include");
        assert!(init["headers"].get(":authority").is_none());
    }

    #[test]
    fn replays_through_the_page_with_the_edited_body_and_every_header_the_page_sent() {
        let expression = replay_expression(&request(), Some("{}"));

        assert!(expression.starts_with(
            r#"fetch("http://localhost:9090/api/sign-in?next=%home", {"method":"POST","headers":{"Content-Type""#
        ));
        assert!(expression.contains(r#""Content-Length":"12""#));
        assert!(expression.ends_with(
            r#""body":"{}","credentials":"include"}).catch((error) => console.warn(error))"#
        ));
    }
}
