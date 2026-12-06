use std::collections::{HashMap, VecDeque};

use serde_json::Value;

use crate::urls::{origin_of, split_origin};

pub const MAX_REQUESTS: usize = 1000;
/// Added to the address of what the Toolbox fetches through the page (source maps): the browser does not send a
/// fragment, and reports it apart, so those requests can be told from the page's own.
pub const TOOLBOX_FRAGMENT: &str = "toolbox-internal";
const FETCH_TYPES: [&str; 2] = ["Fetch", "XHR"];
const BODY_TYPES: [&str; 3] = ["Fetch", "XHR", "Document"];
const FIRST_ERROR_STATUS: u64 = 400;
const FIRST_SERVER_ERROR_STATUS: u64 = 500;
const LAST_SERVER_ERROR_STATUS: u64 = 599;
const MILLISECONDS_PER_SECOND: f64 = 1000.;

/// Times are the browser's own clock, in seconds, but `sent_at`, the wall clock's seconds since 1970; sizes are bytes
/// as they came over the wire. Headers keep the browser's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetworkRequest {
    pub request_id: String,
    pub method: String,
    pub url: String,
    pub resource_type: String,
    pub started_at: f64,
    pub request_headers: Vec<(String, String)>,
    pub post_data: Option<String>,
    pub has_post_data: bool,
    pub status: Option<u64>,
    pub status_text: String,
    pub response_headers: Vec<(String, String)>,
    pub mime_type: String,
    pub sent_at: Option<f64>,
    pub finished_at: Option<f64>,
    pub encoded_bytes: Option<u64>,
    pub failure: Option<String>,
    pub is_from_toolbox: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Failed,
    Client,
    Server,
}

impl StatusFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Failed, Self::Client, Self::Server];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Failed => "failed",
            Self::Client => "client",
            Self::Server => "server",
        }
    }

    fn matches(self, request: &NetworkRequest) -> bool {
        let status = request.status.unwrap_or_default();
        match self {
            Self::All => true,
            Self::Failed => request.is_failed(),
            Self::Client => (FIRST_ERROR_STATUS..FIRST_SERVER_ERROR_STATUS).contains(&status),
            Self::Server => {
                (FIRST_SERVER_ERROR_STATUS..=LAST_SERVER_ERROR_STATUS).contains(&status)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkSpeed {
    Full,
    Fast4g,
    Fast3g,
    Slow3g,
    Offline,
}

const KILOBIT_BYTES: f64 = 1024. / 8.;
/// What `Network.emulateNetworkConditions` takes for no limit.
const UNLIMITED_THROUGHPUT: f64 = -1.;

impl NetworkSpeed {
    pub const ALL: [Self; 5] = [
        Self::Full,
        Self::Fast4g,
        Self::Fast3g,
        Self::Slow3g,
        Self::Offline,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Fast4g => "fast4g",
            Self::Fast3g => "fast3g",
            Self::Slow3g => "slow3g",
            Self::Offline => "offline",
        }
    }

    /// Latency in milliseconds, throughput in kilobits per second. The 3G presets are the browser's own.
    fn limits(self) -> (f64, f64, f64) {
        match self {
            Self::Full => (0., UNLIMITED_THROUGHPUT, UNLIMITED_THROUGHPUT),
            Self::Fast4g => (60., 9000., 1500.),
            Self::Fast3g => (562.5, 1440., 675.),
            Self::Slow3g => (2000., 500., 500.),
            Self::Offline => (0., 0., 0.),
        }
    }

    /// What `Network.emulateNetworkConditions` takes: throughput in bytes per second.
    pub fn conditions(self) -> Value {
        let (latency, download, upload) = self.limits();
        let bytes = |kilobits: f64| {
            if kilobits < 0. {
                kilobits
            } else {
                kilobits * KILOBIT_BYTES
            }
        };
        serde_json::json!({
            "offline": self == Self::Offline,
            "latency": latency,
            "downloadThroughput": bytes(download),
            "uploadThroughput": bytes(upload),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestView {
    pub is_every_type_shown: bool,
    pub is_toolbox_shown: bool,
    pub status: StatusFilter,
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn headers_of(value: &Value) -> Vec<(String, String)> {
    value.as_object().map_or_else(Vec::new, |headers| {
        headers
            .iter()
            .map(|(name, value)| (name.clone(), text_of(value)))
            .collect()
    })
}

fn sent_request(params: &Value) -> NetworkRequest {
    let request = &params["request"];
    let post_data = request["postData"].as_str().map(str::to_owned);
    NetworkRequest {
        request_id: text_of(&params["requestId"]),
        method: text_of(&request["method"]),
        url: text_of(&request["url"]),
        resource_type: params["type"].as_str().unwrap_or("Other").to_owned(),
        started_at: params["timestamp"].as_f64().unwrap_or_default(),
        sent_at: params["wallTime"].as_f64(),
        request_headers: headers_of(&request["headers"]),
        has_post_data: request["hasPostData"] == true || post_data.is_some(),
        post_data,
        is_from_toolbox: request["urlFragment"] == format!("#{TOOLBOX_FRAGMENT}"),
        ..NetworkRequest::default()
    }
}

/// The events that change a request; the rest (`dataReceived`, `*ExtraInfo`…) leave the list as it was.
pub fn is_shown_change(method: &str) -> bool {
    matches!(
        method,
        "Network.requestWillBeSent"
            | "Network.responseReceived"
            | "Network.loadingFinished"
            | "Network.loadingFailed"
    )
}

fn update(request: &mut NetworkRequest, method: &str, params: &Value) {
    match method {
        "Network.responseReceived" => {
            let response = &params["response"];
            request.resource_type = text_of(&params["type"]);
            request.status = response["status"].as_u64();
            request.status_text = text_of(&response["statusText"]);
            request.response_headers = headers_of(&response["headers"]);
            request.mime_type = text_of(&response["mimeType"]);
        }
        "Network.loadingFinished" => {
            request.finished_at = params["timestamp"].as_f64();
            request.encoded_bytes = params["encodedDataLength"]
                .as_f64()
                .map(|bytes| bytes as u64);
        }
        "Network.loadingFailed" => {
            request.finished_at = params["timestamp"].as_f64();
            request.failure = Some(text_of(&params["errorText"]));
        }
        _ => {}
    }
}

/// The page's requests, oldest first: past `MAX_REQUESTS`, the oldest leave first.
#[derive(Debug, Default)]
pub struct Requests(VecDeque<NetworkRequest>);

impl Requests {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &NetworkRequest> {
        self.0.iter()
    }

    pub fn get(&self, request_id: &str) -> Option<&NetworkRequest> {
        self.0
            .iter()
            .rev()
            .find(|request| request.request_id == request_id)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// A redirect sends the same request id again: the request starts over at the new address. Tells whether the
    /// event was the network's.
    pub fn apply(&mut self, method: &str, params: &Value) -> bool {
        if method == "Network.requestWillBeSent" {
            let request = sent_request(params);
            self.0
                .retain(|known| known.request_id != request.request_id);
            self.0.push_back(request);
            if self.0.len() > MAX_REQUESTS {
                self.0.pop_front();
            }
            return true;
        }
        if !method.starts_with("Network.") {
            return false;
        }
        let request_id = params["requestId"].as_str().unwrap_or_default();
        let known = self
            .0
            .iter_mut()
            .rev()
            .find(|request| request.request_id == request_id);
        if let Some(request) = known {
            update(request, method, params);
        }
        true
    }
}

impl NetworkRequest {
    pub fn is_failed(&self) -> bool {
        self.failure.is_some() || self.status.unwrap_or_default() >= FIRST_ERROR_STATUS
    }

    pub fn has_readable_body(&self) -> bool {
        BODY_TYPES.contains(&self.resource_type.as_str())
    }

    pub fn duration_milliseconds(&self) -> Option<u64> {
        let finished_at = self.finished_at?;
        Some(((finished_at - self.started_at) * MILLISECONDS_PER_SECOND).round() as u64)
    }
}

/// The tab's top frame has the tab's own id, so its document request is the page loading again.
pub fn is_page_load(params: &Value, target_id: Option<&str>) -> bool {
    params["type"] == "Document"
        && params["frameId"]
            .as_str()
            .is_some_and(|frame_id| Some(frame_id) == target_id)
}

/// Every filter but the text.
pub fn viewed_requests<'a>(requests: &'a Requests, view: &RequestView) -> Vec<&'a NetworkRequest> {
    requests
        .iter()
        .filter(|request| {
            (view.is_toolbox_shown || !request.is_from_toolbox)
                && (view.is_every_type_shown
                    || FETCH_TYPES.contains(&request.resource_type.as_str()))
                && view.status.matches(request)
        })
        .collect()
}

/// How the shown list changed since it was drawn: `(dropped, added)` when only the oldest left and new ones came
/// at the end, else `None` and the list is drawn anew.
pub fn list_change(previous: &[String], next: &[String]) -> Option<(usize, usize)> {
    let dropped = match next.first() {
        Some(first) if !previous.is_empty() => previous.iter().position(|id| id == first)?,
        _ => previous.len(),
    };
    let kept = &previous[dropped..];
    let is_kept = next.len() >= kept.len() && next[..kept.len()] == *kept;
    is_kept.then(|| (dropped, next.len() - kept.len()))
}

/// `bodies`, when bodies are searched too, holds the response bodies read so far, lowercased, by request id.
pub fn text_matches<'a>(
    requests: Vec<&'a NetworkRequest>,
    filter: &str,
    bodies: Option<&HashMap<String, String>>,
) -> Vec<&'a NetworkRequest> {
    let needle = filter.trim().to_lowercase();
    let holds = |text: &str| text.to_lowercase().contains(&needle);
    let has_body_match = |request: &NetworkRequest| {
        bodies.is_some_and(|bodies| {
            !needle.is_empty()
                && (bodies
                    .get(&request.request_id)
                    .is_some_and(|body| body.contains(&needle))
                    || request.post_data.as_deref().is_some_and(holds))
        })
    };
    requests
        .into_iter()
        .filter(|request| holds(&request.url) || has_body_match(request))
        .collect()
}

/// The requests whose response body is worth reading for a search: finished, with text, not read yet.
pub fn bodies_to_read<'a>(
    requests: &[&'a NetworkRequest],
    known: impl Fn(&str) -> bool,
) -> Vec<&'a NetworkRequest> {
    requests
        .iter()
        .copied()
        .filter(|request| {
            request.has_readable_body()
                && request.finished_at.is_some()
                && !known(&request.request_id)
        })
        .collect()
}

/// The path with its query, without the fragment.
pub fn request_path(url: &str) -> &str {
    let rest = split_origin(url).map_or(url, |(_, rest)| rest);
    rest.split('#').next().unwrap_or(rest)
}

/// The last part of the path with its query, as the browser's own network panel names a request.
pub fn request_name(url: &str) -> String {
    let path = request_path(url);
    let (path, query) = path.split_at(path.find('?').unwrap_or(path.len()));
    let name = path
        .rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or_else(|| {
            let origin = origin_of(url).unwrap_or(url);
            origin.split("://").nth(1).unwrap_or(origin)
        });
    format!("{name}{query}")
}

/// JSON is indented; any other text is left as it came. Tells whether it was JSON.
pub fn pretty_body(text: &str) -> (String, bool) {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .map_or_else(|| (text.to_owned(), false), |pretty| (pretty, true))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sent(request_id: &str, kind: &str) -> Value {
        json!({
            "requestId": request_id,
            "timestamp": 10.,
            "type": kind,
            "request": { "url": format!("http://localhost:9090/api/{request_id}"), "method": "GET", "headers": {} }
        })
    }

    fn answered(request_id: &str, status: u64) -> Value {
        json!({ "requestId": request_id, "type": "Fetch", "response": { "status": status, "statusText": "", "headers": {} } })
    }

    #[test]
    fn gives_the_browser_throughput_in_bytes_and_no_limit_as_minus_one() {
        assert_eq!(
            NetworkSpeed::Fast3g.conditions(),
            json!({ "offline": false, "latency": 562.5, "downloadThroughput": 184320., "uploadThroughput": 86400. })
        );
        assert_eq!(NetworkSpeed::Full.conditions()["downloadThroughput"], -1.);
        assert_eq!(NetworkSpeed::Offline.conditions()["offline"], true);
    }

    fn requests_of(events: &[(&str, Value)]) -> Requests {
        let mut requests = Requests::default();
        for (method, params) in events {
            requests.apply(method, params);
        }
        requests
    }

    const SENT: &str = "Network.requestWillBeSent";
    const ANSWERED: &str = "Network.responseReceived";
    const FAILED: &str = "Network.loadingFailed";

    #[test]
    fn follows_a_request_from_sent_to_finished() {
        let requests = requests_of(&[
            (SENT, sent("me", "Fetch")),
            (ANSWERED, answered("me", 401)),
            (
                "Network.loadingFinished",
                json!({ "requestId": "me", "timestamp": 10.042, "encodedDataLength": 120 }),
            ),
        ]);
        let request = requests.get("me").unwrap();

        assert_eq!(request.status, Some(401));
        assert_eq!(request.encoded_bytes, Some(120));
        assert_eq!(request.duration_milliseconds(), Some(42));
        assert!(request.is_failed());
    }

    #[test]
    fn marks_a_request_that_never_got_an_answer_as_failed() {
        let failed = json!({ "requestId": "me", "timestamp": 11., "errorText": "net::ERR_FAILED" });
        let requests = requests_of(&[(SENT, sent("me", "Fetch")), (FAILED, failed)]);
        let request = requests.get("me").unwrap();

        assert_eq!(request.failure.as_deref(), Some("net::ERR_FAILED"));
        assert!(request.is_failed());
    }

    #[test]
    fn drops_the_oldest_requests_past_the_limit() {
        let events: Vec<(&str, Value)> = (0..MAX_REQUESTS + 2)
            .map(|index| (SENT, sent(&index.to_string(), "Fetch")))
            .collect();
        let requests = requests_of(&events);

        assert_eq!(requests.len(), MAX_REQUESTS);
        assert!(requests.get("0").is_none());
        assert!(requests.get(&(MAX_REQUESTS + 1).to_string()).is_some());
    }

    #[test]
    fn starts_a_redirected_request_over_at_the_end() {
        let requests = requests_of(&[
            (SENT, sent("a", "Fetch")),
            (SENT, sent("b", "Fetch")),
            (SENT, sent("a", "Fetch")),
        ]);
        let ids: Vec<&str> = requests
            .iter()
            .map(|request| request.request_id.as_str())
            .collect();

        assert_eq!(ids, ["b", "a"]);
    }

    #[test]
    fn is_a_page_load_when_the_top_frame_loads_a_document() {
        let load = json!({ "type": "Document", "frameId": "tab" });
        let frame = json!({ "type": "Document", "frameId": "iframe" });

        assert!(is_page_load(&load, Some("tab")));
        assert!(!is_page_load(&frame, Some("tab")));
    }

    fn ids(requests: &[&NetworkRequest]) -> Vec<String> {
        requests
            .iter()
            .map(|request| request.request_id.clone())
            .collect()
    }

    fn view(
        is_every_type_shown: bool,
        is_toolbox_shown: bool,
        status: StatusFilter,
    ) -> RequestView {
        RequestView {
            is_every_type_shown,
            is_toolbox_shown,
            status,
        }
    }

    #[test]
    fn shows_only_fetch_and_xhr_unless_every_type_is_asked_filtered_by_url() {
        let requests = requests_of(&[
            (SENT, sent("users", "Fetch")),
            (SENT, sent("logo", "Image")),
            (SENT, sent("teams", "XHR")),
        ]);
        let shown = |filter: &str, is_every_type_shown: bool| {
            let viewed = viewed_requests(
                &requests,
                &view(is_every_type_shown, false, StatusFilter::All),
            );
            ids(&text_matches(viewed, filter, None))
        };

        assert_eq!(shown("", false), ["users", "teams"]);
        assert_eq!(shown(" LOGO ", true), ["logo"]);
    }

    #[test]
    fn tells_how_the_shown_list_changed() {
        let ids =
            |list: &[&str]| -> Vec<String> { list.iter().map(|id| (*id).to_owned()).collect() };

        assert_eq!(list_change(&[], &ids(&["a", "b"])), Some((0, 2)));
        assert_eq!(
            list_change(&ids(&["a", "b"]), &ids(&["a", "b", "c"])),
            Some((0, 1))
        );
        assert_eq!(
            list_change(&ids(&["a", "b"]), &ids(&["b", "c"])),
            Some((1, 1))
        );
        assert_eq!(list_change(&ids(&["a", "b"]), &[]), Some((2, 0)));
        assert_eq!(list_change(&ids(&["a", "b", "c"]), &ids(&["a", "c"])), None);
    }

    #[test]
    fn finds_a_text_in_the_bodies_only_when_they_are_searched() {
        let mut posting = sent("sign-in", "Fetch");
        posting["request"]["postData"] = json!(r#"{"email":"Ana@b.c"}"#);
        let requests = requests_of(&[
            (SENT, sent("users", "Fetch")),
            (SENT, posting),
            (SENT, sent("teams", "Fetch")),
        ]);
        let bodies = HashMap::from([("users".to_owned(), r#"[{"name":"ana"}]"#.to_owned())]);
        assert!(bodies.values().all(|body| *body == body.to_lowercase()));
        let shown = |filter: &str, bodies: Option<&HashMap<String, String>>| {
            let viewed = viewed_requests(&requests, &view(false, false, StatusFilter::All));
            ids(&text_matches(viewed, filter, bodies))
        };

        assert!(shown("ana", None).is_empty());
        assert_eq!(shown("ANA", Some(&bodies)), ["users", "sign-in"]);
        assert_eq!(shown("", Some(&bodies)), ["users", "sign-in", "teams"]);
    }

    #[test]
    fn hides_what_the_toolbox_fetched_through_the_page_unless_asked() {
        let map = json!({
            "requestId": "map",
            "type": "Fetch",
            "request": {
                "url": "http://localhost:9090/app.js.map",
                "urlFragment": "#toolbox-internal",
                "method": "GET",
                "headers": {}
            }
        });
        let requests = requests_of(&[(SENT, sent("users", "Fetch")), (SENT, map)]);
        let shown = |is_toolbox_shown| {
            ids(&viewed_requests(
                &requests,
                &view(false, is_toolbox_shown, StatusFilter::All),
            ))
        };

        assert_eq!(shown(false), ["users"]);
        assert_eq!(shown(true), ["users", "map"]);
    }

    #[test]
    fn narrows_to_failures_4xx_or_5xx() {
        let requests = requests_of(&[
            (SENT, sent("ok", "Fetch")),
            (ANSWERED, answered("ok", 200)),
            (SENT, sent("missing", "Fetch")),
            (ANSWERED, answered("missing", 404)),
            (SENT, sent("broken", "Fetch")),
            (ANSWERED, answered("broken", 503)),
            (SENT, sent("offline", "Fetch")),
            (
                FAILED,
                json!({ "requestId": "offline", "timestamp": 11., "errorText": "net::ERR" }),
            ),
        ]);
        let shown = |status| ids(&viewed_requests(&requests, &view(false, false, status)));

        assert_eq!(
            shown(StatusFilter::All),
            ["ok", "missing", "broken", "offline"]
        );
        assert_eq!(
            shown(StatusFilter::Failed),
            ["missing", "broken", "offline"]
        );
        assert_eq!(shown(StatusFilter::Client), ["missing"]);
        assert_eq!(shown(StatusFilter::Server), ["broken"]);
    }

    #[test]
    fn names_a_request_by_its_last_path_part_with_the_query() {
        assert_eq!(
            request_name("http://localhost:9090/api/notifications/?unread=1"),
            "notifications?unread=1"
        );
        assert_eq!(request_name("http://localhost:9090/"), "localhost:9090");
        assert_eq!(
            request_path("http://localhost:9090/api/x?id=1#top"),
            "/api/x?id=1"
        );
    }

    #[test]
    fn indents_json_and_leaves_other_text_as_it_is() {
        assert_eq!(
            pretty_body(r#"{"id":1}"#),
            ("{\n  \"id\": 1\n}".to_owned(), true)
        );
        assert_eq!(pretty_body("<p>oi</p>"), ("<p>oi</p>".to_owned(), false));
    }
}
