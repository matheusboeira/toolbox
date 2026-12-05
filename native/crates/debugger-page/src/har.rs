use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::{network_requests::NetworkRequest, urls::percent_decode};

const HAR_VERSION: &str = "1.2";
/// HAR's way of saying a size or time is not known.
const UNKNOWN: i64 = -1;
const MILLISECONDS_PER_SECOND: f64 = 1000.;

fn header_list(headers: &[(String, String)]) -> Vec<Value> {
    headers
        .iter()
        .map(|(name, value)| json!({ "name": name, "value": value }))
        .collect()
}

fn query_of(url: &str) -> Vec<Value> {
    let Some((_, query)) = url.split('#').next().unwrap_or(url).split_once('?') else {
        return Vec::new();
    };
    let decode = |text: &str| percent_decode(&text.replace('+', " "));
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            json!({ "name": decode(name), "value": decode(value) })
        })
        .collect()
}

fn content_type(request: &NetworkRequest) -> &str {
    request
        .request_headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map_or("", |(_, value)| value)
}

fn har_request(request: &NetworkRequest) -> Value {
    let mut entry = json!({
        "method": request.method,
        "url": request.url,
        "httpVersion": "",
        "headers": header_list(&request.request_headers),
        "queryString": query_of(&request.url),
        "cookies": [],
        "headersSize": UNKNOWN,
        "bodySize": request.post_data.as_ref().map_or(0, String::len),
    });
    if let Some(text) = &request.post_data {
        entry["postData"] = json!({ "mimeType": content_type(request), "text": text });
    }
    entry
}

fn har_response(request: &NetworkRequest, body: Option<&String>) -> Value {
    let mut content = Map::new();
    content.insert(
        "size".into(),
        body.map_or(json!(UNKNOWN), |body| json!(body.len())),
    );
    content.insert("mimeType".into(), json!(request.mime_type));
    if let Some(body) = body {
        content.insert("text".into(), json!(body));
    }
    json!({
        "status": request.status.unwrap_or_default(),
        "statusText": request.failure.as_ref().unwrap_or(&request.status_text),
        "httpVersion": "",
        "headers": header_list(&request.response_headers),
        "cookies": [],
        "content": content,
        "redirectURL": "",
        "headersSize": UNKNOWN,
        "bodySize": request.encoded_bytes.map_or(json!(UNKNOWN), |bytes| json!(bytes)),
    })
}

fn started_date_time(request: &NetworkRequest) -> String {
    let milliseconds = (request.sent_at.unwrap_or_default() * MILLISECONDS_PER_SECOND) as i64;
    let timestamp = jiff::Timestamp::from_millisecond(milliseconds).unwrap_or_default();
    format!("{timestamp:.3}")
}

fn har_entry(request: &NetworkRequest, body: Option<&String>) -> Value {
    let time = request
        .duration_milliseconds()
        .map_or(json!(UNKNOWN), |milliseconds| json!(milliseconds));
    json!({
        "startedDateTime": started_date_time(request),
        "time": time,
        "request": har_request(request),
        "response": har_response(request, body),
        "cache": {},
        "timings": { "send": 0, "wait": time, "receive": 0 },
    })
}

/// The requests as a HAR log, which the browser's own network panel and most HTTP tools open. `bodies` holds the
/// response bodies the browser still had, by request id.
/// shortcut: the whole time counts as waiting, as only start and end are kept; record the browser's timing if needed.
pub fn har_of(
    requests: &[NetworkRequest],
    bodies: &HashMap<String, String>,
    version: &str,
) -> Value {
    json!({
        "log": {
            "version": HAR_VERSION,
            "creator": { "name": "Toolbox", "version": version },
            "entries": requests
                .iter()
                .map(|request| har_entry(request, bodies.get(&request.request_id)))
                .collect::<Vec<_>>(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> NetworkRequest {
        NetworkRequest {
            request_id: "sign-in".into(),
            method: "POST".into(),
            url: "http://localhost:9090/api/sign-in?next=%2Fhome&q=a+b".into(),
            resource_type: "Fetch".into(),
            started_at: 100.,
            request_headers: vec![("Content-Type".into(), "application/json".into())],
            post_data: Some(r#"{"email":"a@b.c"}"#.into()),
            has_post_data: true,
            status: Some(200),
            status_text: "OK".into(),
            response_headers: vec![("content-type".into(), "application/json".into())],
            mime_type: "application/json".into(),
            finished_at: Some(100.25),
            encoded_bytes: Some(640),
            failure: None,
            is_from_toolbox: false,
            sent_at: Some(1_764_000_000.),
        }
    }

    #[test]
    fn writes_each_request_with_its_headers_query_posted_body_and_the_response_body_kept() {
        let bodies = HashMap::from([("sign-in".to_owned(), r#"{"ok":true}"#.to_owned())]);
        let har = har_of(&[request()], &bodies, "0.1.0");
        let entry = &har["log"]["entries"][0];

        assert_eq!(entry["startedDateTime"], "2025-11-24T16:00:00.000Z");
        assert_eq!(entry["time"], 250);
        assert_eq!(
            entry["request"]["queryString"],
            json!([{ "name": "next", "value": "/home" }, { "name": "q", "value": "a b" }])
        );
        assert_eq!(
            entry["request"]["postData"],
            json!({ "mimeType": "application/json", "text": r#"{"email":"a@b.c"}"# })
        );
        assert_eq!(
            entry["response"]["content"]["text"],
            json!(r#"{"ok":true}"#)
        );
        assert_eq!(entry["response"]["bodySize"], 640);
    }

    #[test]
    fn leaves_out_the_bodies_it_does_not_have() {
        let request = NetworkRequest {
            post_data: None,
            ..request()
        };
        let har = har_of(&[request], &HashMap::new(), "0.1.0");
        let entry = &har["log"]["entries"][0];

        assert!(entry["request"].get("postData").is_none());
        assert_eq!(
            entry["response"]["content"],
            json!({ "size": -1, "mimeType": "application/json" })
        );
    }
}
