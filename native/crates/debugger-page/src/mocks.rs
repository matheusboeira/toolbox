use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use gpui::{AppContext as _, Context, Entity, Subscription, Window};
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
        MockRule, base64_of, header_value, mock_patterns, mock_rule_from, move_rule,
        response_headers_of, rule_for, stored_rules,
    },
    network_actions::can_copy_response,
    network_requests::pretty_body,
    page::DebuggerPage,
    protocol::Reply,
    side_tabs::SideTab,
};

const RULES_KEY: &str = "toolbox.debugger.mocks";
const IS_MOCKING_KEY: &str = "toolbox.debugger.isMocking";
const HITS_KEY: &str = "toolbox.debugger.mockHits";

/// The rules belong to the app, not to a page: they answer in whatever tab is attached, on any site.
pub struct Mocks {
    pub rules: Vec<MockRule>,
    pub is_mocking: bool,
    pub hits: HashMap<String, u64>,
    pub mocked_ids: HashSet<String>,
    pub editor: Option<MockEditor>,
    pub filter_input: Entity<InputState>,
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
            mocked_ids: HashSet::new(),
            editor: None,
            filter_input,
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

/// A request the browser holds until it is answered or let through.
struct PausedRequest {
    request_id: String,
    network_id: Option<String>,
    origin: Option<String>,
}

impl DebuggerPage {
    /// The cache stays off while anything is intercepted, or a cached copy would skip the interception.
    pub(crate) fn apply_mock_patterns(&mut self) {
        let patterns = mock_patterns(self.mocks.in_force());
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
        let request = &params["request"];
        let headers: Vec<(String, String)> = request["headers"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, value)| (name.clone(), value.as_str().unwrap_or_default().to_owned()))
            .collect();
        let paused = PausedRequest {
            request_id: params["requestId"].as_str().unwrap_or_default().to_owned(),
            network_id: params["networkId"].as_str().map(str::to_owned),
            origin: header_value(&headers, "origin").map(str::to_owned),
        };
        let method = request["method"].as_str().unwrap_or_default();
        let url = request["url"].as_str().unwrap_or_default();
        match rule_for(self.mocks.in_force(), method, url).cloned() {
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
            self.answer(&rule, paused, cx);
            return;
        }
        let delay = Duration::from_millis(rule.delay_milliseconds);
        cx.spawn(async move |page, cx| {
            cx.background_executor().timer(delay).await;
            page.update(cx, |page, cx| page.answer(&rule, paused, cx))
                .ok();
        })
        .detach();
    }

    fn answer(&mut self, rule: &MockRule, paused: PausedRequest, cx: &mut Context<Self>) {
        self.call_in_tab(
            Reply::Ignored,
            "Fetch.fulfillRequest",
            json!({
                "requestId": paused.request_id,
                "responseCode": rule.status,
                "responseHeaders": response_headers_of(rule, paused.origin.as_deref()),
                "body": base64_of(&rule.body),
            }),
        );
        *self.mocks.hits.entry(rule.id.clone()).or_default() += 1;
        let _ = cx.store_mut().set(HITS_KEY, &self.mocks.hits);
        if let Some(network_id) = paused.network_id {
            self.mocks.mocked_ids.insert(network_id);
        }
        self.reset_network_list(cx);
    }

    fn change_rules(&mut self, change: impl FnOnce(&mut Vec<MockRule>), cx: &mut Context<Self>) {
        change(&mut self.mocks.rules);
        let _ = cx.store_mut().set(RULES_KEY, &self.mocks.rules);
        self.apply_mock_patterns();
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
        let _ = cx.store_mut().set(IS_MOCKING_KEY, &is_mocking.to_string());
        self.apply_mock_patterns();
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
        let _ = cx.store_mut().set(HITS_KEY, &self.mocks.hits);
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
