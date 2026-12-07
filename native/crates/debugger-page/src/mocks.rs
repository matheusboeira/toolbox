use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use gpui::{AppContext as _, Context, Entity, FocusHandle, Subscription, Task, Window};
use gpui_component::{
    WindowExt as _,
    input::{InputEvent, InputState},
    notification::{Notification, NotificationType},
};
use serde_json::{Value, json};
use toolbox_i18n::t;
use toolbox_storage::AppStore as _;

use crate::{
    mock_editor::MockEditor,
    mock_rules::{
        BodyMode, MockRule, base64_of, header_value, is_response_rule, mock_patterns,
        mock_rule_from, move_rule, response_headers_of, rule_for, stored_rules,
    },
    mock_script::{ScriptCall, run_mock_script},
    mocks_order::RuleOrder,
    network_actions::can_copy_response,
    network_requests::pretty_body,
    page::DebuggerPage,
    protocol::Reply,
    side_tabs::SideTab,
    source_map::decode_base64,
};

const RULES_KEY: &str = "toolbox.debugger.mocks";
const IS_MOCKING_KEY: &str = "toolbox.debugger.isMocking";
const HITS_KEY: &str = "toolbox.debugger.mockHits";
const SCRIPT_FAILED_STATUS: u16 = 500;
const HITS_SAVE_DELAY: Duration = Duration::from_secs(1);

/// The rules belong to the app, not to a page: they answer in whatever tab is attached, on any site.
pub struct Mocks {
    pub rules: Vec<MockRule>,
    pub is_mocking: bool,
    pub hits: HashMap<String, u64>,
    hits_saving: Option<Task<()>>,
    pub mocked_ids: HashSet<String>,
    /// The last error of each rule's script, cleared when it runs again without one or is saved.
    pub script_errors: HashMap<String, String>,
    /// Response-stage pauses waiting for their real body, by the browser's paused request id.
    pub(crate) awaiting_bodies: HashMap<String, (MockRule, PausedRequest)>,
    pub editor: Option<MockEditor>,
    pub filter_input: Entity<InputState>,
    pub order: RuleOrder,
    /// Holds the keys while a rule is being moved with Alt and the arrows.
    pub list_focus: FocusHandle,
    _filter_changes: Subscription,
}

impl Mocks {
    pub fn new(window: &mut Window, cx: &mut Context<DebuggerPage>) -> Self {
        let filter_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("debugger.mocks.filter")));
        let filter_changes = cx.subscribe(&filter_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let stored: Vec<Value> = cx.store().get(RULES_KEY).unwrap_or_default();
        let is_mocking: Option<String> = cx.store().get(IS_MOCKING_KEY);
        Self {
            rules: stored_rules(stored),
            is_mocking: is_mocking.as_deref() != Some("false"),
            hits: cx.store().get(HITS_KEY).unwrap_or_default(),
            hits_saving: None,
            mocked_ids: HashSet::new(),
            script_errors: HashMap::new(),
            awaiting_bodies: HashMap::new(),
            editor: None,
            filter_input,
            order: RuleOrder::default(),
            list_focus: cx.focus_handle(),
            _filter_changes: filter_changes,
        }
    }

    pub fn on_count(&self) -> usize {
        if !self.is_mocking {
            return 0;
        }
        self.rules.iter().filter(|rule| rule.is_on).count()
    }

    fn in_force(&self) -> &[MockRule] {
        if self.is_mocking { &self.rules } else { &[] }
    }
}

/// Unique enough for rules made one click at a time.
pub(crate) fn new_rule_id() -> String {
    format!("{:x}", jiff::Timestamp::now().as_nanosecond())
}

/// A request the browser holds until it is answered or let through. One paused before it was sent carries no
/// response yet.
pub(crate) struct PausedRequest {
    request_id: String,
    network_id: Option<String>,
    method: String,
    url: String,
    request_headers: Vec<(String, String)>,
    post_data: Option<String>,
    response_headers: Option<Vec<(String, String)>>,
}

impl PausedRequest {
    fn of(params: &Value) -> Self {
        let request = &params["request"];
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let response_headers = params["responseHeaders"].as_array().map(|headers| {
            headers
                .iter()
                .map(|header| (text(&header["name"]), text(&header["value"])))
                .collect()
        });
        let is_sent = response_headers.is_some() || params["responseStatusCode"].is_number();
        Self {
            request_id: text(&params["requestId"]),
            network_id: params["networkId"].as_str().map(str::to_owned),
            method: text(&request["method"]),
            url: text(&request["url"]),
            request_headers: request["headers"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, value)| (name.clone(), text(value)))
                .collect(),
            post_data: request["postData"].as_str().map(str::to_owned),
            response_headers: response_headers.or_else(|| is_sent.then(Vec::new)),
        }
    }

    fn is_before_sending(&self) -> bool {
        self.response_headers.is_none()
    }

    fn script_call<'a>(&'a self, response_body: Option<&'a str>) -> ScriptCall<'a> {
        ScriptCall {
            method: &self.method,
            url: &self.url,
            request_headers: &self.request_headers,
            request_body: self.post_data.as_deref(),
            response_headers: self.response_headers.as_deref().unwrap_or_default(),
            response_body,
        }
    }
}

/// The browser hands a body back as base64 when it is not text it can show.
pub(crate) fn body_text(result: &Value) -> Option<String> {
    let body = result["body"].as_str()?;
    if result["base64Encoded"] != true {
        return Some(body.to_owned());
    }
    String::from_utf8(decode_base64(body)?).ok()
}

impl DebuggerPage {
    /// The cache stays off while anything is intercepted, or a cached copy would skip the interception.
    /// Each `Fetch.enable` replaces the patterns before it, so the edited scripts and the mock rules go together.
    pub(crate) fn apply_fetch_patterns(&mut self) {
        let mut patterns = mock_patterns(self.mocks.in_force());
        patterns.extend(self.line_edits.fetch_patterns());
        let is_intercepting = !patterns.is_empty();
        self.call_in_tab(
            Reply::Ignored,
            "Network.setCacheDisabled",
            json!({ "cacheDisabled": is_intercepting }),
        );
        if is_intercepting {
            self.call_in_tab(
                Reply::Ignored,
                "Fetch.enable",
                json!({ "patterns": patterns }),
            );
        } else {
            self.call_in_tab(Reply::Ignored, "Fetch.disable", json!({}));
        }
    }

    pub(crate) fn receive_mocks(
        &mut self,
        method: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> bool {
        if method != "Fetch.requestPaused" {
            return false;
        }
        let paused = PausedRequest::of(params);
        let rule = rule_for(self.mocks.in_force(), &paused.method, &paused.url)
            .filter(|rule| is_response_rule(rule) != paused.is_before_sending())
            .cloned();
        match rule {
            Some(rule) => self.answer_later(rule, paused, cx),
            None => self.call_in_tab(
                Reply::Ignored,
                "Fetch.continueRequest",
                json!({ "requestId": paused.request_id }),
            ),
        }
        true
    }

    fn answer_later(&mut self, rule: MockRule, paused: PausedRequest, cx: &mut Context<Self>) {
        if rule.delay_milliseconds == 0 {
            self.answer(rule, paused, cx);
            return;
        }
        let delay = Duration::from_millis(rule.delay_milliseconds);
        cx.spawn(async move |page, cx| {
            cx.background_executor().timer(delay).await;
            page.update(cx, |page, cx| page.answer(rule, paused, cx))
                .ok();
        })
        .detach();
    }

    fn answer(&mut self, rule: MockRule, paused: PausedRequest, cx: &mut Context<Self>) {
        if rule.body_mode == BodyMode::Json {
            let body = rule.body.clone();
            self.fulfill(&rule, paused, (rule.status, &body), cx);
            return;
        }
        if !is_response_rule(&rule) {
            self.run_rule_script(rule, paused, None, cx);
            return;
        }
        let request_id = paused.request_id.clone();
        self.mocks
            .awaiting_bodies
            .insert(request_id.clone(), (rule, paused));
        self.call_in_tab(
            Reply::MockResponseBody {
                request_id: request_id.clone(),
            },
            "Fetch.getResponseBody",
            json!({ "requestId": request_id }),
        );
    }

    /// A body the browser cannot give leaves the script without `responseBody`, as an empty response would.
    pub(crate) fn mock_response_body_replied(
        &mut self,
        request_id: &str,
        result: Option<&Value>,
        cx: &mut Context<Self>,
    ) {
        let Some((rule, paused)) = self.mocks.awaiting_bodies.remove(request_id) else {
            return;
        };
        let body = result.and_then(body_text);
        self.run_rule_script(rule, paused, body, cx);
    }

    /// Off the main thread, as a script may run up to its time limit.
    fn run_rule_script(
        &mut self,
        rule: MockRule,
        paused: PausedRequest,
        real_body: Option<String>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |page, cx| {
            let script = rule.script.clone();
            let (paused, answer) = cx
                .background_executor()
                .spawn(async move {
                    let answer =
                        run_mock_script(&script, &paused.script_call(real_body.as_deref()));
                    (paused, answer)
                })
                .await;
            page.update(cx, |page, cx| {
                page.script_answered(&rule, paused, answer, cx)
            })
            .ok();
        })
        .detach();
    }

    fn script_answered(
        &mut self,
        rule: &MockRule,
        paused: PausedRequest,
        answer: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let (status, body) = match answer {
            Ok(body) => {
                self.mocks.script_errors.remove(&rule.id);
                (rule.status, body)
            }
            Err(error) => {
                self.mocks
                    .script_errors
                    .insert(rule.id.clone(), error.clone());
                (SCRIPT_FAILED_STATUS, error)
            }
        };
        self.fulfill(rule, paused, (status, &body), cx);
    }

    fn fulfill(
        &mut self,
        rule: &MockRule,
        paused: PausedRequest,
        (status, body): (u16, &str),
        cx: &mut Context<Self>,
    ) {
        let origin = header_value(&paused.request_headers, "origin");
        let real_headers = paused.response_headers.as_deref().unwrap_or_default();
        self.call_in_tab(
            Reply::Ignored,
            "Fetch.fulfillRequest",
            json!({
                "requestId": paused.request_id,
                "responseCode": status,
                "responseHeaders": response_headers_of(rule, origin, real_headers),
                "body": base64_of(body),
            }),
        );
        *self.mocks.hits.entry(rule.id.clone()).or_default() += 1;
        self.save_hits_soon(cx);
        if let Some(network_id) = paused.network_id {
            self.mocks.mocked_ids.insert(network_id);
        }
        self.reset_network_list(cx);
    }

    /// A page can make many calls a second: their counts reach the disk together.
    fn save_hits_soon(&mut self, cx: &mut Context<Self>) {
        if self.mocks.hits_saving.is_some() {
            return;
        }
        self.mocks.hits_saving = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(HITS_SAVE_DELAY).await;
            page.update(cx, |page, cx| {
                page.mocks.hits_saving = None;
                cx.save(HITS_KEY, &page.mocks.hits);
            })
            .ok();
        }));
    }

    pub(crate) fn change_rules(
        &mut self,
        change: impl FnOnce(&mut Vec<MockRule>),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.mocks.rules);
        cx.save(RULES_KEY, &self.mocks.rules);
        self.apply_fetch_patterns();
        cx.notify();
    }

    pub(crate) fn switch_rule(&mut self, id: &str, is_on: bool, cx: &mut Context<Self>) {
        self.change_rules(
            |rules| {
                rules
                    .iter_mut()
                    .filter(|rule| rule.id == id)
                    .for_each(|rule| rule.is_on = is_on)
            },
            cx,
        );
    }

    pub(crate) fn change_mocking(&mut self, is_mocking: bool, cx: &mut Context<Self>) {
        self.mocks.is_mocking = is_mocking;
        cx.save(IS_MOCKING_KEY, &is_mocking.to_string());
        self.apply_fetch_patterns();
        cx.notify();
    }

    pub(crate) fn open_mock(
        &mut self,
        rule: MockRule,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mocks.editor = Some(MockEditor::new(rule, window, cx));
        cx.notify();
    }

    pub(crate) fn close_mock(&mut self, cx: &mut Context<Self>) {
        self.mocks.editor = None;
        cx.notify();
    }

    pub(crate) fn save_mock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.mocks.editor else {
            return;
        };
        let rule = editor.draft(cx);
        self.mocks.script_errors.remove(&rule.id);
        self.change_rules(
            |rules| match rules.iter_mut().find(|kept| kept.id == rule.id) {
                Some(kept) => *kept = rule,
                None => rules.push(rule),
            },
            cx,
        );
        self.close_mock(cx);
        window.push_notification(Notification::success(t("debugger.mocks.saved")), cx);
    }

    pub(crate) fn remove_mock(&mut self, id: &str, cx: &mut Context<Self>) {
        self.change_rules(|rules| rules.retain(|rule| rule.id != id), cx);
        self.mocks.hits.remove(id);
        cx.save(HITS_KEY, &self.mocks.hits);
        self.close_mock(cx);
    }

    /// The copy starts off, right below the rule, so it never answers before it is changed.
    pub(crate) fn duplicate_mock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.mocks.editor else {
            return;
        };
        let draft = editor.draft(cx);
        let copy = MockRule {
            id: new_rule_id(),
            is_on: false,
            ..draft.clone()
        };
        let copied = copy.clone();
        self.change_rules(
            |rules| {
                let below = rules
                    .iter()
                    .position(|kept| kept.id == draft.id)
                    .map_or(rules.len(), |at| at + 1);
                rules.push(copied);
                move_rule(rules, &copy.id, below);
            },
            cx,
        );
        self.open_mock(copy, window, cx);
    }

    /// The rule starts from what the server answered; a body the browser no longer has leaves it empty.
    pub(crate) fn mock_request(
        &mut self,
        request_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self.network.requests.get(request_id) else {
            return;
        };
        if !can_copy_response(request) {
            self.mock_body_replied(request_id.to_owned(), None, window, cx);
            return;
        }
        self.call_in_tab(
            Reply::MockFrom {
                request_id: request_id.to_owned(),
            },
            "Network.getResponseBody",
            json!({ "requestId": request_id }),
        );
    }

    pub(crate) fn mock_body_replied(
        &mut self,
        request_id: String,
        result: Option<&Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self.network.requests.get(&request_id) else {
            return;
        };
        let body = result
            .filter(|result| result["base64Encoded"] != true)
            .and_then(|result| result["body"].as_str())
            .map(str::to_owned);
        let rule = mock_rule_from(new_rule_id(), request, body);
        self.open_mock(rule, window, cx);
        self.show_side_tab(SideTab::Mocks, cx);
    }

    /// The last call the rule takes that the page really made, not one a rule answered.
    pub(crate) fn use_real_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.mocks.editor else {
            return;
        };
        let draft = editor.draft(cx);
        let real = self
            .matching_requests(&draft)
            .into_iter()
            .find(|request| {
                can_copy_response(request) && !self.mocks.mocked_ids.contains(&request.request_id)
            })
            .map(|request| request.request_id.clone());
        let Some(request_id) = real else {
            self.real_response_replied(Err(""), window, cx);
            return;
        };
        self.call_in_tab(
            Reply::MockRealBody,
            "Network.getResponseBody",
            json!({ "requestId": request_id }),
        );
    }

    pub(crate) fn real_response_replied(
        &mut self,
        result: Result<&Value, &str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = result
            .ok()
            .filter(|result| result["base64Encoded"] != true)
            .and_then(|result| result["body"].as_str());
        match (body, &self.mocks.editor) {
            (Some(body), Some(editor)) => {
                let text = pretty_body(body).0;
                editor
                    .body
                    .update(cx, |body, cx| body.set_value(text, window, cx));
            }
            _ => {
                let note = Notification::new()
                    .with_type(NotificationType::Error)
                    .title(t("debugger.mocks.noRealResponse"))
                    .message(result.err().unwrap_or_default().to_owned());
                window.push_notification(note, cx);
            }
        }
    }
}
