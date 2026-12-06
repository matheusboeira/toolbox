use std::collections::HashMap;

use gpui::{Context, Window};
use gpui_component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use serde_json::{Value, json};
use toolbox_core::debugger::BrowserLink;
use toolbox_i18n::{error_text, t};
use toolbox_storage::AppStore as _;

use crate::{
    breakpoints::{self, BREAKPOINTS_ACTIVE_KEY, BREAKPOINTS_KEY, Breakpoint, RuleEditing},
    edit_value::{EditRequest, ValueEditing},
    inspect::{Inspection, scopes_of},
    line_edits::LineEdits,
    mock_rules::MockHeader,
    network::BodyPart,
    network_actions::CopyChoice,
    network_requests::NetworkSpeed,
    network_requests::TOOLBOX_FRAGMENT,
    network_requests::is_page_load,
    open_files::Place,
    page::{DebuggerPage, Frame, Status, TargetTab},
    scripts::{LoadedScript, Source, source_lines},
    session::{self, Incoming},
    side_tabs::SideTab,
    source_map::{inline_source_map, parse_source_map},
    stepping::{PauseReason, PausedAt, Step, StepStart, should_step_again},
    urls::{is_local, origin_of, resolve_source},
    value_hover::HoverRequest,
};

pub const LAST_ORIGIN_KEY: &str = "toolbox.debugger.lastOrigin";
const LIBRARY_PATTERNS: [&str; 1] = ["/node_modules/"];
const DEVTOOLS_SCHEME: &str = "devtools://";
const DATA_SCHEME: &str = "data:";

/// What an answer from the browser is for, by the id of the command it answers.
pub enum Reply {
    Ignored,
    Targets {
        is_attaching: bool,
    },
    Attached,
    TargetInfo,
    SourceMap {
        script_id: String,
    },
    ScriptSource {
        script_id: String,
    },
    Placed {
        key: String,
        line: u32,
    },
    Children {
        path: String,
    },
    Watch {
        expression: String,
        call_frame_id: String,
    },
    EditEvaluated(EditRequest),
    Command,
    Hover(HoverRequest),
    Edited {
        editing: ValueEditing,
    },
    NetworkBody {
        request_id: String,
        part: BodyPart,
    },
    Speed(NetworkSpeed),
    Copy {
        request_id: String,
        choice: CopyChoice,
    },
    Replay,
    SearchBody {
        request_id: String,
    },
    HarBody {
        request_id: String,
    },
    MockFrom {
        request_id: String,
    },
    MockRealBody,
    MockResponseBody {
        request_id: String,
    },
    MockTestBody {
        request_id: String,
    },
    BuiltScript,
    BuiltMap,
    OverrideBody {
        request_id: String,
        url: String,
        headers: Vec<MockHeader>,
    },
}

impl DebuggerPage {
    pub(crate) fn linked(
        &mut self,
        link: Result<BrowserLink, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.connecting = None;
        match link {
            Ok(link) => {
                self.link = Some(session::start(link, window, cx));
                self.status = Status::Connected;
                self.refresh_tabs(true);
            }
            Err(code) => {
                self.status = Status::Disconnected;
                notify_failure(t("debugger.connectFailed"), &code, window, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn closed(&mut self, cx: &mut Context<Self>) {
        self.link = None;
        self.session_id = None;
        self.pending.clear();
        self.tabs.clear();
        self.tab_id = None;
        self.mocks.mocked_ids.clear();
        self.mocks.awaiting_bodies.clear();
        self.status = Status::Disconnected;
        self.reset_page();
        cx.notify();
    }

    /// A reload brings its scripts again: the old ones and their decoded maps go. Placed breakpoints stay, the
    /// browser keeps them by URL.
    fn forget_scripts(&mut self) {
        self.scripts.clear();
        self.sources.clear();
        self.colors.clear();
        self.coloring = None;
        self.code_search.mark_stale();
    }

    pub(crate) fn reset_page(&mut self) {
        self.forget_scripts();
        self.placed.clear();
        self.placing.clear();
        self.outdated_placing.clear();
        self.step_start = None;
        self.frames = None;
        self.inspection = Inspection::default();
        self.console.clear();
        self.network.clear();
        if let Some(storing) = self.line_edits.storing.take() {
            storing.detach();
        }
        self.line_edits = LineEdits::default();
        self.file_editor = None;
    }

    fn call(&mut self, reply: Reply, method: &str, params: Value) {
        if let Some(link) = &mut self.link {
            let id = link.send(method, params, None);
            self.pending.insert(id, reply);
        }
    }

    /// Commands to the attached tab go through its session.
    pub(crate) fn call_in_tab(&mut self, reply: Reply, method: &str, params: Value) {
        let (Some(link), Some(session_id)) = (&mut self.link, &self.session_id) else {
            return;
        };
        let id = link.send(method, params, Some(session_id));
        self.pending.insert(id, reply);
    }

    pub(crate) fn refresh_tabs(&mut self, is_attaching: bool) {
        self.call(
            Reply::Targets { is_attaching },
            "Target.getTargets",
            json!({}),
        );
    }

    pub(crate) fn attach(&mut self, target_id: &str, cx: &mut Context<Self>) {
        if let Some(session_id) = self.session_id.take() {
            self.call(
                Reply::Ignored,
                "Target.detachFromTarget",
                json!({ "sessionId": session_id }),
            );
        }
        self.reset_page();
        self.pending
            .retain(|_, reply| matches!(reply, Reply::Targets { .. }));
        self.tab_id = Some(target_id.to_owned());
        let target = json!({ "targetId": target_id });
        self.call(
            Reply::Attached,
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
        );
        self.call(Reply::TargetInfo, "Target.getTargetInfo", target);
        cx.notify();
    }

    /// Tells whether the page may look different, so a load's stream of unseen events draws nothing.
    pub(crate) fn receive(
        &mut self,
        incoming: Incoming,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match Some(incoming) {
            Some(Incoming::Answer { id, result }) => {
                let Some(reply) = self.pending.remove(&id) else {
                    return false;
                };
                match result {
                    Ok(result) => self.replied(reply, result, window, cx),
                    Err(message) => self.refused(reply, &message, window, cx),
                }
                true
            }
            Some(Incoming::Event {
                method,
                params,
                session_id,
            }) if session_id.is_some() && session_id == self.session_id => {
                self.event(&method, &params, window, cx)
            }
            Some(Incoming::Event { method, params, .. }) if self.is_tab_lost(&method, &params) => {
                self.tab_lost();
                true
            }
            _ => false,
        }
    }

    /// Closing or crashing the debugged tab is told on the browser's own session, naming the tab or its session.
    fn is_tab_lost(&self, method: &str, params: &Value) -> bool {
        let is_ours = |value: &Value, ours: &Option<String>| {
            ours.is_some() && value.as_str() == ours.as_deref()
        };
        match method {
            "Target.detachedFromTarget" => is_ours(&params["sessionId"], &self.session_id),
            "Target.targetCrashed" | "Target.targetDestroyed" => {
                is_ours(&params["targetId"], &self.tab_id)
            }
            _ => false,
        }
    }

    fn tab_lost(&mut self) {
        self.reset_page();
        self.session_id = None;
        self.tab_id = None;
        self.refresh_tabs(false);
    }

    fn replied(
        &mut self,
        reply: Reply,
        result: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match reply {
            Reply::Ignored => {}
            Reply::Targets { is_attaching } => self.listed_tabs(&result, is_attaching, cx),
            Reply::Attached => self.attached(&result, window, cx),
            Reply::TargetInfo => {
                let origin = origin_of(result["targetInfo"]["url"].as_str().unwrap_or_default())
                    .map(str::to_owned);
                let _ = cx
                    .store_mut()
                    .set(LAST_ORIGIN_KEY, &origin.clone().unwrap_or_default());
                self.restore_stored_edits(origin, window, cx);
            }
            Reply::SourceMap { script_id } => {
                let text = result["result"]["value"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                self.read_map(&script_id, move || Some(text), window, cx);
            }
            Reply::ScriptSource { script_id } => self.read_script_source(&script_id, &result),
            Reply::Placed { key, line } => {
                self.placed_breakpoint((&key, line), &result, window, cx)
            }
            Reply::Children { path } => self.children_loaded(path, &result),
            Reply::Watch {
                expression,
                call_frame_id,
            } => self.watch_evaluated(expression, &call_frame_id, &result),
            Reply::EditEvaluated(request) => self.edit_evaluated(request, &result, window, cx),
            Reply::Edited { editing } => self.edited(&editing, &result, window, cx),
            Reply::Command => self.command_answered(&result, cx),
            Reply::Hover(request) => self.hover_evaluated(request, &result, cx),
            Reply::NetworkBody { request_id, part } => {
                self.body_replied((&request_id, part), Some(&result), cx)
            }
            Reply::Speed(speed) => self.speed_changed(speed, cx),
            Reply::Copy { request_id, choice } => {
                self.copy_replied((&request_id, choice), Ok(&result), window, cx)
            }
            Reply::Replay => {}
            Reply::SearchBody { request_id } => {
                self.search_body_replied(request_id, Some(&result), cx)
            }
            Reply::HarBody { request_id } => {
                self.har_body_replied(request_id, Some(&result), window, cx)
            }
            Reply::MockFrom { request_id } => {
                self.mock_body_replied(request_id, Some(&result), window, cx)
            }
            Reply::MockRealBody => self.real_response_replied(Ok(&result), window, cx),
            Reply::MockResponseBody { request_id } => {
                self.mock_response_body_replied(&request_id, Some(&result), cx)
            }
            Reply::MockTestBody { request_id } => {
                self.mock_test_body_replied(&request_id, Some(&result), cx)
            }
            Reply::BuiltScript => self.built_script_replied(Some(&result), window, cx),
            Reply::BuiltMap => {
                let text = result["result"]["value"].as_str().map(str::to_owned);
                self.built_map_replied(text, window, cx)
            }
            Reply::OverrideBody {
                request_id,
                url,
                headers,
            } => {
                self.override_body_replied((&request_id, &url, headers), Some(&result), window, cx)
            }
        }
    }

    fn refused(
        &mut self,
        reply: Reply,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match reply {
            Reply::Ignored
            | Reply::SourceMap { .. }
            | Reply::Children { .. }
            | Reply::Watch { .. }
            | Reply::Hover(_) => return,
            Reply::Placed { key, .. } => {
                self.placing.remove(&key);
            }
            Reply::Command => {
                self.command_refused(message, cx);
                return;
            }
            Reply::NetworkBody { request_id, part } => {
                self.body_replied((&request_id, part), None, cx);
                return;
            }
            Reply::HarBody { request_id } => {
                self.har_body_replied(request_id, None, window, cx);
                return;
            }
            Reply::Copy { request_id, choice } => {
                self.copy_replied((&request_id, choice), Err(message), window, cx);
                return;
            }
            Reply::Replay => {
                self.replay_refused(message, window, cx);
                return;
            }
            Reply::SearchBody { request_id } => {
                self.search_body_replied(request_id, None, cx);
                return;
            }
            Reply::MockFrom { request_id } => {
                self.mock_body_replied(request_id, None, window, cx);
                return;
            }
            Reply::MockRealBody => {
                self.real_response_replied(Err(message), window, cx);
                return;
            }
            Reply::MockResponseBody { request_id } => {
                self.mock_response_body_replied(&request_id, None, cx);
                return;
            }
            Reply::MockTestBody { request_id } => {
                self.mock_test_body_replied(&request_id, None, cx);
                return;
            }
            Reply::BuiltScript => {
                self.built_script_replied(None, window, cx);
                return;
            }
            Reply::BuiltMap => {
                self.built_map_replied(None, window, cx);
                return;
            }
            Reply::OverrideBody { request_id, .. } => {
                self.continue_request(&request_id);
                return;
            }
            _ => {}
        }
        let note = Notification::new()
            .with_type(NotificationType::Error)
            .title(t("debugger.commandFailed"))
            .message(message.to_owned());
        window.push_notification(note, cx);
    }

    fn listed_tabs(&mut self, result: &Value, is_attaching: bool, cx: &mut Context<Self>) {
        let targets = result["targetInfos"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        self.tabs = targets
            .iter()
            .filter(|target| target["type"] == "page")
            .map(|target| TargetTab {
                target_id: target["targetId"].as_str().unwrap_or_default().to_owned(),
                title: target["title"].as_str().unwrap_or_default().to_owned(),
                url: target["url"].as_str().unwrap_or_default().to_owned(),
            })
            .filter(|tab| !tab.url.starts_with(DEVTOOLS_SCHEME))
            .collect();
        let last_origin: Option<String> = cx.store().get(LAST_ORIGIN_KEY);
        let local = local_tab(&self.tabs, last_origin.as_deref()).map(|tab| tab.target_id.clone());
        if let Some(target_id) = local.filter(|_| is_attaching) {
            self.attach(&target_id, cx);
        }
        cx.notify();
    }

    fn attached(&mut self, result: &Value, window: &mut Window, cx: &mut Context<Self>) {
        self.session_id = result["sessionId"].as_str().map(str::to_owned);
        self.call_in_tab(Reply::Ignored, "Network.enable", json!({}));
        self.apply_speed();
        self.apply_fetch_patterns();
        self.call_in_tab(Reply::Ignored, "Runtime.enable", json!({}));
        self.call_in_tab(Reply::Ignored, "Log.enable", json!({}));
        self.call_in_tab(Reply::Ignored, "Debugger.enable", json!({}));
        if !self.are_breakpoints_active {
            self.call_in_tab(
                Reply::Ignored,
                "Debugger.setBreakpointsActive",
                json!({ "active": false }),
            );
        }
        self.call_in_tab(
            Reply::Ignored,
            "Debugger.setBlackboxPatterns",
            json!({ "patterns": LIBRARY_PATTERNS }),
        );
        self.place_waiting(window, cx);
    }

    fn event(
        &mut self,
        method: &str,
        params: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if method == "Network.requestWillBeSent" && is_page_load(params, self.tab_id.as_deref()) {
            self.page_loading(params["request"]["url"].as_str().unwrap_or_default(), cx);
        }
        if let Some(is_changed) = self.receive_network(method, params, cx) {
            return is_changed;
        }
        if self.receive_console(method, params, cx)
            || self.receive_overrides(method, params)
            || self.receive_mocks(method, params, cx)
        {
            return true;
        }
        match method {
            "Debugger.scriptParsed" => self.load_script(params, window, cx),
            "Debugger.paused" => {
                self.paused(params, window);
                self.follow_in_files(cx);
                self.show_side_tab(SideTab::Debug, cx);
                self.update_command_placeholder(window, cx);
            }
            "Debugger.resumed" => {
                self.frames = None;
                self.inspection = Inspection::default();
                self.update_command_placeholder(window, cx);
            }
            "Inspector.targetCrashed" | "Inspector.detached" => self.tab_lost(),
            "Runtime.executionContextsCleared" => {
                self.clear_console(cx);
                self.forget_scripts();
            }
            _ => return false,
        }
        true
    }

    /// shortcut: the edits stay those of the origin first attached to, since restoring another origin's would mix
    /// both in its stored file; restore them here when a session moves between origins often.
    fn page_loading(&mut self, url: &str, cx: &mut Context<Self>) {
        let Some(target_id) = self.tab_id.clone() else {
            return;
        };
        if let Some(origin) = navigated(&mut self.tabs, &target_id, url) {
            let _ = cx.store_mut().set(LAST_ORIGIN_KEY, &origin);
        }
    }

    fn load_script(&mut self, params: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let script_id = params["scriptId"].as_str().unwrap_or_default().to_owned();
        let url = params["url"].as_str().unwrap_or_default();
        let map_url = params["sourceMapURL"].as_str().unwrap_or_default();
        self.scripts
            .insert(script_id.clone(), LoadedScript::new(&script_id, url));
        if url.is_empty() {
            return;
        }
        let external_map = (!map_url.is_empty() && !map_url.starts_with(DATA_SCHEME))
            .then(|| resolve_source(map_url, None, url));
        self.line_edits.note_script(url, external_map.clone());
        if map_url.starts_with(DATA_SCHEME) {
            let map_url = map_url.to_owned();
            self.read_map(&script_id, move || inline_source_map(&map_url), window, cx);
            return;
        }
        if let Some(map_url) = external_map {
            self.fetch_in_page(Reply::SourceMap { script_id }, &map_url);
        }
    }

    /// Fetched by the page itself, so the request carries its cookies; marked so the network list leaves it out.
    pub(crate) fn fetch_in_page(&mut self, reply: Reply, url: &str) {
        let marked = format!("{url}#{TOOLBOX_FRAGMENT}");
        let expression = format!(
            "fetch({}).then((response) => (response.ok ? response.text() : ''))",
            json!(marked)
        );
        self.call_in_tab(
            reply,
            "Runtime.evaluate",
            json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
        );
    }

    /// Decoded in the background: a large bundle's map takes long enough to freeze the window.
    fn read_map(
        &mut self,
        script_id: &str,
        text_of: impl FnOnce() -> Option<String> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut script) = self.scripts.get(script_id).cloned() else {
            return;
        };
        cx.spawn_in(window, async move |page, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let sources = script.read_map(parse_source_map(&text_of()?)?);
                    Some((script, sources))
                })
                .await;
            let Some((script, sources)) = read else {
                return;
            };
            page.update_in(cx, |page, window, cx| {
                page.map_read(script, sources, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// A script the page dropped while its map was read stays dropped.
    fn map_read(
        &mut self,
        script: LoadedScript,
        sources: Vec<Source>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(known) = self.scripts.get_mut(&script.script_id) else {
            return;
        };
        *known = script;
        self.add_sources(sources);
        self.place_waiting(window, cx);
        cx.notify();
    }

    fn read_script_source(&mut self, script_id: &str, result: &Value) {
        let Some(script) = self.scripts.get(script_id) else {
            return;
        };
        let source = Source {
            url: script.url.clone(),
            script_id: script_id.to_owned(),
            source_index: None,
            lines: source_lines(result["scriptSource"].as_str().unwrap_or_default()),
        };
        self.add_sources(vec![source]);
    }

    fn add_sources(&mut self, sources: Vec<Source>) {
        self.code_search.mark_stale();
        let batch: HashMap<String, String> = sources
            .iter()
            .map(|source| {
                let script_url = self
                    .scripts
                    .get(&source.script_id)
                    .map(|script| script.url.clone())
                    .unwrap_or_default();
                (source.url.clone(), script_url)
            })
            .collect();
        for source in sources {
            self.colors.remove(&source.url);
            self.sources.insert(source.url.clone(), source);
        }
        self.line_edits.sources_loaded(&batch, &mut self.sources);
    }

    fn frame_of(&self, call_frame: &Value) -> Frame {
        let location = &call_frame["location"];
        let script_id = location["scriptId"].as_str().unwrap_or_default();
        let line = location["lineNumber"].as_u64().unwrap_or_default() as u32;
        let column = location["columnNumber"].as_u64().unwrap_or_default() as u32;
        let place = match self.scripts.get(script_id) {
            Some(script) => script.source_line(line, column),
            None => crate::scripts::SourceLine {
                source_url: call_frame["url"].as_str().unwrap_or_default().to_owned(),
                line,
            },
        };
        Frame {
            call_frame_id: call_frame["callFrameId"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            name: call_frame["functionName"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            script_id: script_id.to_owned(),
            source_url: place.source_url,
            line: place.line,
            scopes: scopes_of(call_frame),
        }
    }

    fn paused(&mut self, params: &Value, window: &mut Window) {
        let call_frames = params["callFrames"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let frames: Vec<Frame> = call_frames
            .iter()
            .map(|frame| self.frame_of(frame))
            .collect();
        let has_hit_breakpoint = params["hitBreakpoints"]
            .as_array()
            .is_some_and(|hit| !hit.is_empty());
        if self.steps_again(&frames, has_hit_breakpoint) {
            return;
        }
        self.step_start = None;
        let reason = params["reason"].as_str().unwrap_or_default();
        self.pause_reason = PauseReason::of(reason, has_hit_breakpoint, self.last_step.take());
        if let Some(top) = frames.first() {
            let (script_id, shown_url) = (top.script_id.clone(), top.source_url.clone());
            self.ensure_generated_source(&script_id, &shown_url);
            self.open_files = self.open_files.follow(Place {
                url: top.source_url.clone(),
                line: Some(top.line),
            });
        }
        self.frames = Some(frames);
        self.inspection = Inspection::default();
        self.inspect_frame();
        window.activate_window();
    }

    fn steps_again(&mut self, frames: &[Frame], has_hit_breakpoint: bool) -> bool {
        let (Some(start), Some(top)) = (&mut self.step_start, frames.first()) else {
            return false;
        };
        let paused_at = PausedAt {
            source_url: &top.source_url,
            line: top.line,
            depth: frames.len(),
            has_hit_breakpoint,
        };
        if !should_step_again(start, &paused_at) {
            return false;
        }
        start.repeats += 1;
        let method = start.step.method();
        self.call_in_tab(Reply::Ignored, &method, json!({}));
        true
    }

    /// A mapped script is read too when the pause is on a line its map does not cover.
    fn ensure_generated_source(&mut self, script_id: &str, shown_url: &str) {
        let Some(script) = self.scripts.get(script_id) else {
            return;
        };
        if shown_url != script.url || self.sources.contains_key(&script.url) {
            return;
        }
        self.call_in_tab(
            Reply::ScriptSource {
                script_id: script_id.to_owned(),
            },
            "Debugger.getScriptSource",
            json!({ "scriptId": script_id }),
        );
    }

    pub(crate) fn step(&mut self, step: Step) {
        let Some(frames) = &self.frames else {
            return;
        };
        self.step_start = frames
            .first()
            .filter(|_| step.is_by_line())
            .map(|top| StepStart {
                step,
                source_url: top.source_url.clone(),
                line: top.line,
                depth: frames.len(),
                repeats: 0,
            });
        self.last_step = Some(step);
        self.call_in_tab(Reply::Ignored, &step.method(), json!({}));
    }

    pub(crate) fn pause(&mut self) {
        self.last_step = None;
        self.call_in_tab(Reply::Ignored, "Debugger.pause", json!({}));
    }

    pub(crate) fn toggle_breakpoint(
        &mut self,
        source_url: &str,
        line: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = breakpoints::key_of(source_url, line);
        self.unplace(&key);
        self.save_breakpoints(
            breakpoints::toggled(&self.breakpoints, source_url, line),
            cx,
        );
        self.place_waiting(window, cx);
    }

    /// A breakpoint turned off stays in the list but leaves the browser; turned on, it is placed again.
    pub(crate) fn switch_breakpoint(
        &mut self,
        key: &str,
        is_on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !is_on {
            self.unplace(key);
        }
        self.save_breakpoints(breakpoints::switched(&self.breakpoints, key, is_on), cx);
        self.place_waiting(window, cx);
    }

    /// The browser cannot change a placed breakpoint's condition, so it is removed and placed again.
    pub(crate) fn set_breakpoint_rule(
        &mut self,
        editing: &RuleEditing,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unplace(&editing.key);
        let list = breakpoints::with_rule(&self.breakpoints, &editing.key, editing.rule, text);
        self.save_breakpoints(list, cx);
        self.place_waiting(window, cx);
    }

    pub(crate) fn remove_all_breakpoints(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<String> = self.breakpoints.iter().map(Breakpoint::key).collect();
        for key in keys {
            self.unplace(&key);
        }
        self.save_breakpoints(Vec::new(), cx);
    }

    /// Deactivated, the breakpoints stay placed but the browser runs past them, each keeping its own on or off.
    pub(crate) fn activate_breakpoints(&mut self, is_active: bool, cx: &mut Context<Self>) {
        self.call_in_tab(
            Reply::Ignored,
            "Debugger.setBreakpointsActive",
            json!({ "active": is_active }),
        );
        self.are_breakpoints_active = is_active;
        let _ = cx
            .store_mut()
            .set(BREAKPOINTS_ACTIVE_KEY, &is_active.to_string());
        cx.notify();
    }

    fn unplace(&mut self, key: &str) {
        if self.placing.contains(key) {
            self.outdated_placing.insert(key.to_owned());
        }
        if let Some(breakpoint_id) = self.placed.remove(key) {
            self.call_in_tab(
                Reply::Ignored,
                "Debugger.removeBreakpoint",
                json!({ "breakpointId": breakpoint_id }),
            );
        }
    }

    fn save_breakpoints(&mut self, list: Vec<Breakpoint>, cx: &mut Context<Self>) {
        self.breakpoints = list;
        let _ = cx.store_mut().set(BREAKPOINTS_KEY, &self.breakpoints);
        cx.notify();
    }

    /// Places every breakpoint that is on, in a file loaded, and not placed yet. One with no code from its line
    /// on is removed.
    fn place_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session_id.is_none() {
            return;
        }
        let waiting: Vec<Breakpoint> = self
            .breakpoints
            .iter()
            .filter(|breakpoint| {
                let key = breakpoint.key();
                breakpoint.is_on()
                    && self.sources.contains_key(&breakpoint.source_url)
                    && !self.placed.contains_key(&key)
                    && !self.placing.contains(&key)
            })
            .cloned()
            .collect();
        for breakpoint in waiting {
            self.place(&breakpoint, window, cx);
        }
    }

    fn place(&mut self, breakpoint: &Breakpoint, window: &mut Window, cx: &mut Context<Self>) {
        let key = breakpoint.key();
        let target = self.sources.get(&breakpoint.source_url).and_then(|source| {
            let script = self.scripts.get(&source.script_id)?;
            script.breakpoint_target(source, breakpoint.line)
        });
        let Some(target) = target else {
            let note = Notification::new()
                .with_type(NotificationType::Error)
                .title(t("debugger.noCodeHere"));
            window.push_notification(note, cx);
            self.save_breakpoints(breakpoints::removed(&self.breakpoints, &key), cx);
            return;
        };
        let landed_key = breakpoints::key_of(&breakpoint.source_url, target.line);
        let is_known =
            |known: &str| self.placed.contains_key(known) || self.placing.contains(known);
        if breakpoints::lands_on_known(&key, &landed_key, is_known) {
            self.save_breakpoints(breakpoints::moved(&self.breakpoints, &key, target.line), cx);
            return;
        }
        let mut params = json!({
            "urlRegex": target.url_regex,
            "lineNumber": target.line_number,
            "columnNumber": target.column_number,
        });
        if let Some(condition) = breakpoint.browser_condition() {
            params["condition"] = json!(condition);
        }
        self.placing.insert(key.clone());
        self.call_in_tab(
            Reply::Placed {
                key,
                line: target.line,
            },
            "Debugger.setBreakpointByUrl",
            params,
        );
    }

    /// In a script without a map, the browser may move the breakpoint to the next line with code: it says where.
    fn placed_breakpoint(
        &mut self,
        (key, line): (&str, u32),
        result: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.placing.remove(key);
        let breakpoint_id = result["breakpointId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let asked = self.breakpoints.iter().find(|kept| kept.key() == key);
        if self.outdated_placing.remove(key) || asked.is_none() {
            self.call_in_tab(
                Reply::Ignored,
                "Debugger.removeBreakpoint",
                json!({ "breakpointId": breakpoint_id }),
            );
            self.place_waiting(window, cx);
            return;
        }
        let Some(asked) = asked else {
            return;
        };
        let is_unmapped = self
            .sources
            .get(&asked.source_url)
            .is_some_and(|source| source.source_index.is_none());
        let landed = result["locations"][0]["lineNumber"].as_u64();
        let line = landed
            .filter(|_| is_unmapped)
            .map_or(line, |landed| landed as u32);
        let placed_key = breakpoints::key_of(&asked.source_url, line);
        self.placed.insert(placed_key, breakpoint_id);
        self.save_breakpoints(breakpoints::moved(&self.breakpoints, key, line), cx);
    }
}

/// Among the tabs of a local dev server, the one at the origin debugged last, else the first.
fn local_tab<'tabs>(
    tabs: &'tabs [TargetTab],
    last_origin: Option<&str>,
) -> Option<&'tabs TargetTab> {
    let mut local = tabs.iter().filter(|tab| is_local(&tab.url));
    let first = local.clone().next();
    local
        .find(|tab| last_origin.is_some() && origin_of(&tab.url) == last_origin)
        .or(first)
}

/// The tab's address once it loads a page; the origin it moved to, when it changed.
fn navigated(tabs: &mut [TargetTab], target_id: &str, url: &str) -> Option<String> {
    let tab = tabs.iter_mut().find(|tab| tab.target_id == target_id)?;
    let was = origin_of(&tab.url).map(str::to_owned);
    url.clone_into(&mut tab.url);
    origin_of(url)
        .filter(|origin| was.as_deref() != Some(origin))
        .map(str::to_owned)
}

pub fn failure(title: String, message: String) -> Notification {
    Notification::new()
        .with_type(NotificationType::Error)
        .title(title)
        .message(message)
}

pub fn notify_failure(
    title: String,
    code: &str,
    window: &mut Window,
    cx: &mut Context<DebuggerPage>,
) {
    window.push_notification(failure(title, error_text(code)), cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(url: &str) -> TargetTab {
        TargetTab {
            target_id: url.to_owned(),
            title: String::new(),
            url: url.to_owned(),
        }
    }

    #[test]
    fn picks_the_local_tab_at_the_last_origin() {
        let tabs = [
            tab("https://example.com/"),
            tab("http://localhost:3000/"),
            tab("http://localhost:5173/a"),
        ];

        let picked = |origin| local_tab(&tabs, origin).map(|tab| tab.url.as_str());

        assert_eq!(
            picked(Some("http://localhost:5173")),
            Some("http://localhost:5173/a")
        );
        assert_eq!(picked(None), Some("http://localhost:3000/"));
        assert!(local_tab(&tabs[..1], None).is_none());
    }

    #[test]
    fn follows_the_tab_to_another_origin() {
        let mut tabs = [tab("http://localhost:5173/")];

        assert_eq!(
            navigated(
                &mut tabs,
                "http://localhost:5173/",
                "http://localhost:5173/b"
            ),
            None
        );
        assert_eq!(
            navigated(
                &mut tabs,
                "http://localhost:5173/",
                "http://localhost:4173/"
            ),
            Some("http://localhost:4173".to_owned())
        );
        assert_eq!(tabs[0].url, "http://localhost:4173/");
        assert_eq!(navigated(&mut tabs, "other", "http://x.test/"), None);
    }
}
