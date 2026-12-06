use std::ops::Range;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{network_requests::NetworkRequest, urls::split_origin};

pub const SCRIPT_TEMPLATE: &str = "  return {\n    ...responseBody,\n  };";
const MIN_STATUS: u16 = 100;
const MAX_STATUS: u16 = 599;
pub const HTTP_OK: u16 = 200;
const EXPORT_VERSION: u64 = 1;
const DEFAULT_CONTENT_TYPE: &str = "application/json";
const ALLOW_ORIGIN: &str = "Access-Control-Allow-Origin";
/// The browser works these out again for the body it is given.
const RECOMPUTED_HEADERS: [&str; 2] = ["content-length", "content-encoding"];
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64_PAD: char = '=';
const BITS_PER_DIGIT: u32 = 6;
const DIGIT_MASK: u32 = 0b11_1111;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum MockMethod {
    Any,
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl MockMethod {
    pub const ALL: [Self; 6] = [
        Self::Any,
        Self::Get,
        Self::Post,
        Self::Put,
        Self::Patch,
        Self::Delete,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Any => "ANY",
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }

    fn of(method: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.key() == method)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BodyMode {
    #[default]
    Json,
    Javascript,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockHeader {
    pub name: String,
    pub value: String,
}

/// `url_part` is any piece of the address: a rule answers every request whose URL contains it, on any site. Stored
/// with the web UI's field names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockRule {
    pub id: String,
    pub is_on: bool,
    pub method: MockMethod,
    pub url_part: String,
    pub status: u16,
    pub delay_milliseconds: u64,
    pub headers: Vec<MockHeader>,
    pub body: String,
    #[serde(default)]
    pub body_mode: BodyMode,
    #[serde(default = "script_template")]
    pub script: String,
    #[serde(default = "is_calling_api_at_first")]
    pub is_calling_api: bool,
}

fn script_template() -> String {
    SCRIPT_TEMPLATE.to_owned()
}

fn is_calling_api_at_first() -> bool {
    true
}

pub fn is_valid_status(status: u16) -> bool {
    (MIN_STATUS..=MAX_STATUS).contains(&status)
}

/// The well-formed rules among those stored; the others are left out.
pub fn stored_rules(values: Vec<Value>) -> Vec<MockRule> {
    values
        .into_iter()
        .filter_map(|value| serde_json::from_value::<MockRule>(value).ok())
        .filter(|rule| is_valid_status(rule.status))
        .collect()
}

/// The file the web UI writes too, so rules move between both apps.
pub fn exported_rules(rules: &[MockRule]) -> String {
    let file = json!({ "toolboxMocks": EXPORT_VERSION, "rules": rules });
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// The rules of an exported file, or a bare list of them, each with a new id so they never replace the ones kept.
/// Entries that are not rules are left out; text that is not JSON is an error.
pub fn imported_rules(
    text: &str,
    mut new_id: impl FnMut() -> String,
) -> Result<Vec<MockRule>, serde_json::Error> {
    let list = match serde_json::from_str(text)? {
        Value::Array(list) => list,
        Value::Object(mut file) => match file.remove("rules") {
            Some(Value::Array(list)) => list,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(stored_rules(list)
        .into_iter()
        .map(|rule| MockRule {
            id: new_id(),
            ..rule
        })
        .collect())
}

pub fn new_mock_rule(id: String) -> MockRule {
    MockRule {
        id,
        is_on: true,
        method: MockMethod::Any,
        url_part: String::new(),
        status: HTTP_OK,
        delay_milliseconds: 0,
        headers: vec![content_type(DEFAULT_CONTENT_TYPE)],
        body: String::new(),
        body_mode: BodyMode::Json,
        script: script_template(),
        is_calling_api: true,
    }
}

fn content_type(value: &str) -> MockHeader {
    MockHeader {
        name: "Content-Type".to_owned(),
        value: value.to_owned(),
    }
}

/// The path alone, without the query, so the rule still matches when the query changes; ids in the path are left
/// for the user to cut.
pub fn mock_rule_from(id: String, request: &NetworkRequest, body: Option<String>) -> MockRule {
    let status = request
        .status
        .and_then(|status| u16::try_from(status).ok())
        .filter(|&status| is_valid_status(status));
    let response_type = header_value(&request.response_headers, "content-type");
    MockRule {
        method: MockMethod::of(&request.method).unwrap_or(MockMethod::Any),
        url_part: raw_path_of(&request.url).to_owned(),
        status: status.unwrap_or(HTTP_OK),
        headers: vec![content_type(response_type.unwrap_or(DEFAULT_CONTENT_TYPE))],
        body: body.unwrap_or_default(),
        ..new_mock_rule(id)
    }
}

/// As the page wrote it, not decoded, since rules match the URL as sent.
fn raw_path_of(url: &str) -> &str {
    split_origin(url).map_or(url, |(_, rest)| {
        rest.split(['?', '#']).next().unwrap_or(rest)
    })
}

/// `name` in lower case; the browser keeps headers as the server wrote them.
pub fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// Such a rule lets the request reach the server and answers once the real response is back.
pub fn is_response_rule(rule: &MockRule) -> bool {
    rule.body_mode == BodyMode::Javascript && rule.is_calling_api
}

impl MockRule {
    /// A copy that leaves out the body and script, the large part of a rule.
    pub fn without_bodies(&self) -> Self {
        Self {
            id: self.id.clone(),
            is_on: self.is_on,
            method: self.method,
            url_part: self.url_part.clone(),
            status: self.status,
            delay_milliseconds: self.delay_milliseconds,
            headers: self.headers.clone(),
            body: String::new(),
            body_mode: self.body_mode,
            script: String::new(),
            is_calling_api: self.is_calling_api,
        }
    }
}

pub fn does_rule_match(rule: &MockRule, method: &str, url: &str) -> bool {
    !rule.url_part.is_empty()
        && url.contains(&rule.url_part)
        && (rule.method == MockMethod::Any || rule.method.key() == method)
}

/// The first rule that is on and matches wins, so the order of the list decides between overlapping rules.
pub fn rule_for<'a>(rules: &'a [MockRule], method: &str, url: &str) -> Option<&'a MockRule> {
    rules
        .iter()
        .find(|rule| rule.is_on && does_rule_match(rule, method, url))
}

/// An earlier rule that is on answers every call this one would, so this one never answers.
pub fn shadowing_rule<'a>(rules: &'a [MockRule], rule: &MockRule) -> Option<&'a MockRule> {
    let index = rules.iter().position(|kept| kept.id == rule.id)?;
    rules[..index].iter().find(|earlier| {
        earlier.is_on
            && !earlier.url_part.is_empty()
            && rule.url_part.contains(&earlier.url_part)
            && (earlier.method == MockMethod::Any || earlier.method == rule.method)
    })
}

pub fn move_rule(rules: &mut Vec<MockRule>, id: &str, target_index: usize) {
    let Some(index) = rules.iter().position(|rule| rule.id == id) else {
        return;
    };
    let moved = rules.remove(index);
    rules.insert(target_index.min(rules.len()), moved);
}

/// The browser pauses only these requests, once each per stage; the method is checked when one arrives.
pub fn mock_patterns(rules: &[MockRule]) -> Vec<Value> {
    let mut patterns: Vec<Value> = Vec::new();
    for rule in rules
        .iter()
        .filter(|rule| rule.is_on && !rule.url_part.is_empty())
    {
        let stage = if is_response_rule(rule) {
            "Response"
        } else {
            "Request"
        };
        let url_pattern = format!("*{}*", exact_url_pattern(&rule.url_part));
        let pattern = json!({ "urlPattern": url_pattern, "requestStage": stage });
        if !patterns.contains(&pattern) {
            patterns.push(pattern);
        }
    }
    patterns
}

/// `*` and `?` are the browser's wildcards in a pattern, and `\` escapes them.
pub(crate) fn exact_url_pattern(text: &str) -> String {
    text.chars()
        .flat_map(|char| {
            let escape = matches!(char, '\\' | '*' | '?').then_some('\\');
            escape.into_iter().chain([char])
        })
        .collect()
}

/// The server's own headers (CORS, caching) for a body the app replaces, but for those the browser works out again.
pub fn kept_headers_of(real_headers: &[(String, String)]) -> Vec<MockHeader> {
    real_headers
        .iter()
        .filter(|(name, _)| !RECOMPUTED_HEADERS.contains(&name.to_ascii_lowercase().as_str()))
        .map(|(name, value)| MockHeader {
            name: name.clone(),
            value: value.clone(),
        })
        .collect()
}

/// A cross-origin call reads a made-up response only if it allows the calling page, so the page's origin is
/// allowed unless the rule sets that header itself. The rule's headers replace the real ones of the same name.
pub fn response_headers_of(
    rule: &MockRule,
    request_origin: Option<&str>,
    real_headers: &[(String, String)],
) -> Vec<MockHeader> {
    let own: Vec<MockHeader> = rule
        .headers
        .iter()
        .filter(|header| !header.name.trim().is_empty())
        .cloned()
        .collect();
    let is_kept = |name: &str| {
        !own.iter()
            .any(|header| header.name.eq_ignore_ascii_case(name))
            && !RECOMPUTED_HEADERS.contains(&name.to_ascii_lowercase().as_str())
    };
    let mut headers: Vec<MockHeader> = real_headers
        .iter()
        .filter(|(name, _)| is_kept(name))
        .map(|(name, value)| MockHeader {
            name: name.clone(),
            value: value.clone(),
        })
        .chain(own.iter().cloned())
        .collect();
    let has_allow_origin = headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case(ALLOW_ORIGIN));
    if let Some(origin) = request_origin.filter(|_| !has_allow_origin) {
        headers.push(MockHeader {
            name: ALLOW_ORIGIN.to_owned(),
            value: origin.to_owned(),
        });
        headers.push(MockHeader {
            name: "Access-Control-Allow-Credentials".to_owned(),
            value: "true".to_owned(),
        });
    }
    headers
}

/// Where `part` sits in `url`, for marking it.
pub fn part_range(url: &str, part: &str) -> Option<Range<usize>> {
    let start = url.find(part).filter(|_| !part.is_empty())?;
    Some(start..start + part.len())
}

/// The 1-based line where the JSON breaks; an empty body is fine.
pub fn json_error_line(text: &str) -> Option<usize> {
    if text.trim().is_empty() {
        return None;
    }
    serde_json::from_str::<Value>(text)
        .err()
        .map(|error| error.line())
}

/// The browser takes a made-up body as base64 only.
pub fn base64_of(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len().div_ceil(3) * 4);
    for chunk in text.as_bytes().chunks(3) {
        let bits = chunk.iter().enumerate().fold(0u32, |bits, (index, &byte)| {
            bits | u32::from(byte) << (16 - 8 * index)
        });
        for digit in 0..4 {
            let is_padding = digit > chunk.len();
            let index = (bits >> (BITS_PER_DIGIT * (3 - digit as u32))) & DIGIT_MASK;
            encoded.push(if is_padding {
                BASE64_PAD
            } else {
                char::from(BASE64_ALPHABET[index as usize])
            });
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str, method: MockMethod, url_part: &str) -> MockRule {
        MockRule {
            method,
            url_part: url_part.to_owned(),
            ..new_mock_rule(id.to_owned())
        }
    }

    fn ids(rules: &[MockRule]) -> Vec<&str> {
        rules.iter().map(|rule| rule.id.as_str()).collect()
    }

    #[test]
    fn finds_an_earlier_rule_that_takes_every_call_of_this_one() {
        let members = rule("members", MockMethod::Any, "/members");
        let page = rule("page", MockMethod::Get, "/members?page=2");
        let post = rule("post", MockMethod::Post, "/members/new");
        let off = MockRule {
            is_on: false,
            ..members.clone()
        };
        let get_members = MockRule {
            method: MockMethod::Get,
            ..members.clone()
        };
        let shadow = |rules: &[MockRule], rule: &MockRule| {
            shadowing_rule(rules, rule).map(|found| found.id.clone())
        };

        assert_eq!(
            shadow(&[members.clone(), page.clone()], &page).as_deref(),
            Some("members")
        );
        assert_eq!(shadow(&[page.clone(), members.clone()], &page), None);
        assert_eq!(shadow(&[off, page.clone()], &page), None);
        assert_eq!(shadow(&[get_members.clone(), post.clone()], &post), None);
        assert_eq!(
            shadow(&[get_members, page.clone()], &page).as_deref(),
            Some("members")
        );
    }

    #[test]
    fn moves_a_rule_to_the_index_given_clamped_to_the_list() {
        let moved = |id: &str, target: usize| {
            let mut rules: Vec<MockRule> = ["a", "b", "c"]
                .map(|id| rule(id, MockMethod::Any, id))
                .into();
            move_rule(&mut rules, id, target);
            ids(&rules).join("")
        };

        assert_eq!(moved("c", 0), "cab");
        assert_eq!(moved("a", 2), "bca");
        assert_eq!(moved("b", 9), "acb");
    }

    #[test]
    fn matches_a_piece_of_the_url_on_any_site_with_the_method_asked_for() {
        let sign_in = rule("sign-in", MockMethod::Post, "auth/sign-in");
        let members = rule("members", MockMethod::Any, "/members");
        let off = MockRule {
            is_on: false,
            ..rule("off", MockMethod::Any, "/members")
        };
        let found = |rules: &[MockRule], method: &str, url: &str| {
            rule_for(rules, method, url).map(|rule| rule.id.clone())
        };

        let sign_in_url = "https://app.example.com/v2/auth/sign-in?remember=1";
        assert_eq!(
            found(std::slice::from_ref(&sign_in), "POST", sign_in_url).as_deref(),
            Some("sign-in")
        );
        assert_eq!(
            found(&[sign_in], "GET", "http://localhost/api/auth/sign-in"),
            None
        );
        assert_eq!(
            found(
                std::slice::from_ref(&members),
                "DELETE",
                "http://x/api/members"
            )
            .as_deref(),
            Some("members")
        );
        let empty = rule("empty", MockMethod::Any, "");
        assert_eq!(
            found(&[off.clone(), empty], "GET", "http://localhost/members"),
            None
        );
        let later = rule("later", MockMethod::Any, "members");
        assert_eq!(
            found(&[off, members, later], "GET", "/members").as_deref(),
            Some("members")
        );
    }

    #[test]
    fn pauses_each_piece_once_escaping_the_browser_wildcards() {
        let rules = [
            rule("a", MockMethod::Any, "/members"),
            rule("b", MockMethod::Post, "/members"),
            rule("c", MockMethod::Any, "search?q=*"),
            MockRule {
                is_on: false,
                ..rule("d", MockMethod::Any, "off")
            },
            rule("e", MockMethod::Any, ""),
            MockRule {
                body_mode: BodyMode::Javascript,
                ..rule("f", MockMethod::Any, "/members")
            },
            MockRule {
                body_mode: BodyMode::Javascript,
                is_calling_api: false,
                ..rule("g", MockMethod::Any, "/members")
            },
        ];

        assert_eq!(
            mock_patterns(&rules),
            [
                json!({ "urlPattern": "*/members*", "requestStage": "Request" }),
                json!({ "urlPattern": "*search\\?q=\\**", "requestStage": "Request" }),
                json!({ "urlPattern": "*/members*", "requestStage": "Response" }),
            ]
        );
    }

    #[test]
    fn lets_a_cross_origin_page_read_the_response_unless_the_rule_says_otherwise() {
        let mut json_rule = rule("json", MockMethod::Any, "/x");
        json_rule.headers.push(MockHeader {
            name: " ".to_owned(),
            value: "x".to_owned(),
        });
        let names = |headers: Vec<MockHeader>| -> Vec<String> {
            headers
                .into_iter()
                .map(|header| format!("{}: {}", header.name, header.value))
                .collect()
        };

        assert_eq!(
            names(response_headers_of(&json_rule, None, &[])),
            ["Content-Type: application/json"]
        );
        assert_eq!(
            names(response_headers_of(
                &json_rule,
                Some("http://localhost:9090"),
                &[]
            )),
            [
                "Content-Type: application/json",
                "Access-Control-Allow-Origin: http://localhost:9090",
                "Access-Control-Allow-Credentials: true",
            ]
        );
        let own = MockRule {
            headers: vec![MockHeader {
                name: "access-control-allow-origin".to_owned(),
                value: "*".to_owned(),
            }],
            ..json_rule
        };
        assert_eq!(
            response_headers_of(&own, Some("http://localhost:9090"), &[]),
            own.headers
        );
    }

    #[test]
    fn reads_back_exported_rules_with_new_ids_and_skips_what_is_not_a_rule() {
        let kept = [
            rule("a", MockMethod::Get, "/members"),
            MockRule {
                body_mode: BodyMode::Javascript,
                ..rule("b", MockMethod::Any, "/teams")
            },
        ];
        let mut next = 0;
        let imported = imported_rules(&exported_rules(&kept), || {
            next += 1;
            format!("new-{next}")
        });
        let bare = format!(
            "[{}, {{\"id\": \"x\"}}]",
            serde_json::to_string(&kept[0]).unwrap_or_default()
        );

        assert_eq!(
            imported.ok(),
            Some(vec![
                MockRule {
                    id: "new-1".to_owned(),
                    ..kept[0].clone()
                },
                MockRule {
                    id: "new-2".to_owned(),
                    ..kept[1].clone()
                },
            ])
        );
        let ids = |text: &str| -> Vec<String> {
            imported_rules(text, || "y".to_owned())
                .unwrap_or_default()
                .into_iter()
                .map(|rule| rule.id)
                .collect()
        };
        assert_eq!(ids(&bare), ["y"]);
        assert!(ids(r#"{"other": true}"#).is_empty());
        assert!(imported_rules("not json", || "z".to_owned()).is_err());
    }

    #[test]
    fn keeps_the_real_headers_the_rule_does_not_replace_and_drops_the_recomputed_ones() {
        let real = [
            ("content-type".to_owned(), "text/plain".to_owned()),
            ("Content-Length".to_owned(), "12".to_owned()),
            ("x-request".to_owned(), "7".to_owned()),
        ];
        let headers: Vec<String> =
            response_headers_of(&rule("a", MockMethod::Any, "/x"), None, &real)
                .into_iter()
                .map(|header| format!("{}: {}", header.name, header.value))
                .collect();

        assert_eq!(headers, ["x-request: 7", "Content-Type: application/json"]);
    }

    #[test]
    fn keeps_the_cross_origin_headers_of_a_replaced_body() {
        let real = [
            ("Access-Control-Allow-Origin".to_owned(), "*".to_owned()),
            ("Content-Encoding".to_owned(), "gzip".to_owned()),
        ];
        let names: Vec<String> = kept_headers_of(&real)
            .into_iter()
            .map(|header| header.name)
            .collect();

        assert_eq!(names, ["Access-Control-Allow-Origin"]);
    }

    fn request(method: &str, status: Option<u64>) -> NetworkRequest {
        NetworkRequest {
            request_id: "1".to_owned(),
            method: method.to_owned(),
            url: "http://localhost:9090/api/workspaces/66f1/members?page=2".to_owned(),
            resource_type: "Fetch".to_owned(),
            started_at: 0.,
            request_headers: Vec::new(),
            post_data: None,
            has_post_data: false,
            status,
            status_text: String::new(),
            response_headers: vec![(
                "content-type".to_owned(),
                "application/json; charset=utf-8".to_owned(),
            )],
            mime_type: "application/json".to_owned(),
            sent_at: None,
            finished_at: Some(1.),
            encoded_bytes: Some(10),
            failure: None,
            is_from_toolbox: false,
        }
    }

    #[test]
    fn starts_a_rule_from_the_real_call() {
        let body = Some(r#"{"error":1}"#.to_owned());

        assert_eq!(
            mock_rule_from("new".to_owned(), &request("POST", Some(401)), body),
            MockRule {
                method: MockMethod::Post,
                url_part: "/api/workspaces/66f1/members".to_owned(),
                status: 401,
                headers: vec![content_type("application/json; charset=utf-8")],
                body: r#"{"error":1}"#.to_owned(),
                ..new_mock_rule("new".to_owned())
            }
        );
        let made = mock_rule_from("new".to_owned(), &request("OPTIONS", None), None);
        assert_eq!(
            (made.method, made.status, made.body.as_str()),
            (MockMethod::Any, 200, "")
        );
    }

    #[test]
    fn keeps_only_well_formed_stored_rules_completing_old_ones() {
        let good = serde_json::to_value(new_mock_rule("a".to_owned())).unwrap();
        let with = |field: &str, value: Value| {
            let mut changed = good.clone();
            changed[field] = value;
            changed
        };
        let mut old = good.clone();
        for field in ["bodyMode", "script", "isCallingApi"] {
            old.as_object_mut().unwrap().remove(field);
        }
        let stored = vec![
            good.clone(),
            with("status", json!(42)),
            with("method", json!("TRACE")),
            with("headers", json!([{ "name": 1 }])),
            with("bodyMode", json!("xml")),
            Value::Null,
            old,
        ];

        assert_eq!(
            stored_rules(stored),
            [new_mock_rule("a".to_owned()), new_mock_rule("a".to_owned())]
        );
    }

    #[test]
    fn marks_where_the_piece_sits_in_the_url() {
        assert_eq!(
            part_range("http://x/api/auth/sign-in", "auth/sign-in"),
            Some(13..25)
        );
        assert_eq!(part_range("http://x/api", "nope"), None);
        assert_eq!(part_range("http://x/api", ""), None);
    }

    #[test]
    fn tells_the_line_where_the_json_breaks() {
        assert_eq!(json_error_line("  "), None);
        assert_eq!(json_error_line("{\n  \"a\": 1\n}"), None);
        assert_eq!(json_error_line("{\n  \"a\": 1,\n}"), Some(3));
    }

    #[test]
    fn encodes_text_as_base64_with_padding() {
        assert_eq!(base64_of(""), "");
        assert_eq!(base64_of("M"), "TQ==");
        assert_eq!(base64_of("Ma"), "TWE=");
        assert_eq!(base64_of("Man"), "TWFu");
        assert_eq!(base64_of("ação"), "YcOnw6Nv");
    }
}
