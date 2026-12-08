use std::{cell::RefCell, collections::HashSet, rc::Rc};

use gpui::{
    Anchor, AnyElement, AppContext as _, ClickEvent, Context, Div, Entity, FocusHandle, FollowMode,
    FontWeight, InteractiveElement as _, IntoElement, ListAlignment, ListState, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, WeakEntity,
    Window, div, list, prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    input::{EditorState, Input, InputEvent, InputState},
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    popover::{Popover, PopoverState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use serde_json::{Value, json};
use toolbox_i18n::{Param, format_bytes, t, t_with};
use toolbox_storage::AppStore as _;
use toolbox_theme::{
    ActivePalette as _, CONTROL_RADIUS, MONO_FONT, Palette, REM, ROW_RADIUS, TEXT_SM, TEXT_XS,
};

use crate::{
    network_actions::{ReplayWait, can_copy_response, copy_menu},
    network_body_search::BodySearch,
    network_export::HarExport,
    network_requests::{
        NetworkRequest, NetworkSpeed, RequestView, Requests, StatusFilter, is_page_load,
        is_shown_change, list_change, request_name, request_path, text_matches, viewed_requests,
    },
    page::DebuggerPage,
    protocol::Reply,
    target_menu::{MENU_GAP, menu_row},
};

const IS_KEPT_ON_LOAD_KEY: &str = "toolbox.debugger.network.isKeptOnLoad";
const LIST_OVERDRAW: f32 = 10. * REM;
const METHOD_WIDTH: f32 = 2.75 * REM;
const STATUS_HEIGHT: f32 = 1.5 * REM;
const TYPE_MENU_WIDTH: f32 = 12. * REM;

/// Which body of the open request an answer from the browser carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyPart {
    Posted,
    Response,
}

/// A body as the detail shows it; `None` is a kind of response the browser gives as bytes, not text.
#[derive(Clone)]
pub enum Body {
    Loading,
    None,
    Unavailable,
    Text(Rc<crate::network_detail::BodyText>),
}

/// The requests the page made, how the list is filtered, and the one open in the detail with its bodies.
pub struct Network {
    pub requests: Requests,
    filter_input: Entity<InputState>,
    /// The filter as applied once typing paused: it can read and search every response body.
    filter: String,
    typing: Option<Task<()>>,
    is_every_type_shown: bool,
    is_toolbox_shown: bool,
    status: StatusFilter,
    is_kept_on_load: bool,
    pub(crate) open_id: Option<String>,
    pub(crate) posted: Option<Body>,
    pub(crate) response: Option<Body>,
    pub(crate) coloring: Vec<Task<()>>,
    pub(crate) detail_focus: FocusHandle,
    pub(crate) speed: NetworkSpeed,
    pub(crate) export: Option<HarExport>,
    pub(crate) replay_wait: Option<ReplayWait>,
    pub(crate) replayed_ids: HashSet<String>,
    pub(crate) body_editor: Option<Entity<EditorState>>,
    pub(crate) body_search: BodySearch,
    list: ListState,
    /// The ids the list was last drawn with, to tell new requests at the end from a list to draw anew.
    listed_ids: RefCell<Vec<String>>,
    _filter_changes: Subscription,
}

impl Network {
    pub fn new(window: &mut Window, cx: &mut Context<DebuggerPage>) -> Self {
        let filter_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("debugger.network.filter")));
        let filter_changes = cx.subscribe(&filter_input, |page, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                page.network.typing = Some(cx.spawn(async move |page, cx| {
                    cx.background_executor()
                        .timer(search_page::SEARCH_DELAY)
                        .await;
                    page.update(cx, |page, cx| page.apply_network_filter(cx))
                        .ok();
                }));
            }
        });
        let is_kept: Option<String> = cx.store().get(IS_KEPT_ON_LOAD_KEY);
        Self {
            requests: Requests::default(),
            filter_input,
            filter: String::new(),
            typing: None,
            is_every_type_shown: false,
            is_toolbox_shown: false,
            status: StatusFilter::All,
            is_kept_on_load: is_kept.as_deref() == Some("true"),
            open_id: None,
            posted: None,
            response: None,
            coloring: Vec::new(),
            detail_focus: cx.focus_handle(),
            speed: NetworkSpeed::Full,
            export: None,
            replay_wait: None,
            replayed_ids: HashSet::new(),
            body_editor: None,
            body_search: BodySearch::default(),
            list: tail_list(),
            listed_ids: RefCell::default(),
            _filter_changes: filter_changes,
        }
    }

    pub fn failed_count(&self) -> usize {
        self.requests
            .iter()
            .filter(|request| request.is_failed())
            .count()
    }

    pub fn clear(&mut self) {
        self.requests.clear();
        self.replay_wait = None;
        self.replayed_ids.clear();
        self.body_search.clear();
        self.close_request();
        self.list.reset(0);
        self.listed_ids.borrow_mut().clear();
    }

    pub(crate) fn close_request(&mut self) {
        self.open_id = None;
        self.posted = None;
        self.response = None;
        self.body_editor = None;
        self.coloring.clear();
    }

    pub(crate) fn view(&self) -> RequestView {
        RequestView {
            is_every_type_shown: self.is_every_type_shown,
            is_toolbox_shown: self.is_toolbox_shown,
            status: self.status,
        }
    }

    pub(crate) fn filter_text(&self) -> &str {
        &self.filter
    }

    pub(crate) fn shown(&self) -> Vec<&NetworkRequest> {
        let viewed = viewed_requests(&self.requests, &self.view());
        text_matches(viewed, &self.filter, self.body_search.searched())
    }
}

/// What a row of the list shows, copied out so the list can draw it after the page is borrowed.
struct RequestRow {
    request_id: String,
    url: SharedString,
    method: String,
    name: String,
    path: String,
    status: String,
    timing: String,
    is_failed: bool,
    is_replayed: bool,
    is_mocked: bool,
    can_copy_response: bool,
}

fn request_row(request: &NetworkRequest, is_replayed: bool, is_mocked: bool) -> RequestRow {
    let timing = match request.duration_milliseconds() {
        None => t("debugger.network.pending"),
        Some(milliseconds) => t_with(
            "debugger.network.timing",
            &[
                ("milliseconds", Param::Number(milliseconds as i64)),
                (
                    "size",
                    format_bytes(request.encoded_bytes.unwrap_or_default())
                        .as_str()
                        .into(),
                ),
            ],
        ),
    };
    let status = match (&request.failure, request.status) {
        (Some(_), _) => t("debugger.network.failed"),
        (None, Some(status)) => status.to_string(),
        (None, None) => String::new(),
    };
    RequestRow {
        request_id: request.request_id.clone(),
        url: request.url.clone().into(),
        method: request.method.clone(),
        name: request_name(&request.url),
        path: request_path(&request.url).to_owned(),
        status,
        timing,
        is_failed: request.is_failed(),
        is_replayed,
        is_mocked,
        can_copy_response: can_copy_response(request),
    }
}

impl DebuggerPage {
    /// `None` when the event is not the network's, else whether the list may look different. A load of the page
    /// empties the list, unless it is kept.
    pub(crate) fn receive_network(
        &mut self,
        method: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let is_reload =
            method == "Network.requestWillBeSent" && is_page_load(params, self.tab_id.as_deref());
        if is_reload {
            self.line_edits.is_reload_pending = false;
        }
        if is_reload && !self.network.is_kept_on_load {
            self.network.clear();
        }
        if !self.network.requests.apply(method, params) {
            return None;
        }
        if !is_shown_change(method) {
            return Some(false);
        }
        self.notice_replay(method, params, cx);
        if method == "Network.loadingFinished" {
            self.read_missing_bodies();
        }
        self.load_open_bodies(cx);
        cx.notify();
        Some(true)
    }

    fn apply_network_filter(&mut self, cx: &mut Context<Self>) {
        self.network.typing = None;
        self.network.filter = self.network.filter_input.read(cx).value().to_string();
        self.reset_network_list(cx);
    }

    pub(crate) fn reset_network_list(&mut self, cx: &mut Context<Self>) {
        self.read_missing_bodies();
        self.network.list.reset(0);
        self.network.listed_ids.borrow_mut().clear();
        cx.notify();
    }

    /// New requests join the end of the list and the oldest leave its top, so it keeps its place; anything else
    /// draws it again.
    fn sync_network_list(&self, ids: Vec<String>) {
        let list = &self.network.list;
        let mut listed = self.network.listed_ids.borrow_mut();
        match list_change(&listed, &ids) {
            Some((dropped, added)) => {
                list.splice(0..dropped, 0);
                let end = list.item_count();
                list.splice(end..end, added);
            }
            None => list.reset(ids.len()),
        }
        *listed = ids;
    }

    pub(crate) fn open_request(
        &mut self,
        request_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.network.detail_focus, cx);
        self.show_request(request_id, cx);
    }

    pub(crate) fn show_request(&mut self, request_id: &str, cx: &mut Context<Self>) {
        self.network.close_request();
        self.network.open_id = Some(request_id.to_owned());
        self.load_open_bodies(cx);
        cx.notify();
    }

    /// Each body is asked for once: the posted one at once, the response once the request has finished well.
    pub(crate) fn load_open_bodies(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self
            .network
            .open_id
            .as_ref()
            .and_then(|id| self.network.requests.get(id))
            .cloned()
        else {
            return;
        };
        if self.network.posted.is_none() && request.has_post_data {
            self.load_posted(&request, cx);
        }
        let is_finished = request.finished_at.is_some() && request.failure.is_none();
        if self.network.response.is_none() && is_finished {
            self.load_response(&request, cx);
        }
    }

    fn load_posted(&mut self, request: &NetworkRequest, cx: &mut Context<Self>) {
        if let Some(text) = &request.post_data {
            self.body_arrived(BodyPart::Posted, Some(text.clone()), cx);
            return;
        }
        self.network.posted = Some(Body::Loading);
        self.call_in_tab(
            Reply::NetworkBody {
                request_id: request.request_id.clone(),
                part: BodyPart::Posted,
            },
            "Network.getRequestPostData",
            json!({ "requestId": request.request_id }),
        );
    }

    /// Images, fonts, scripts and anything that came back as bytes show no body.
    fn load_response(&mut self, request: &NetworkRequest, cx: &mut Context<Self>) {
        if !request.has_readable_body() {
            self.body_arrived(BodyPart::Response, None, cx);
            return;
        }
        self.network.response = Some(Body::Loading);
        self.call_in_tab(
            Reply::NetworkBody {
                request_id: request.request_id.clone(),
                part: BodyPart::Response,
            },
            "Network.getResponseBody",
            json!({ "requestId": request.request_id }),
        );
    }

    pub(crate) fn body_replied(
        &mut self,
        (request_id, part): (&str, BodyPart),
        result: Option<&Value>,
        cx: &mut Context<Self>,
    ) {
        if self.network.open_id.as_deref() != Some(request_id) {
            return;
        }
        let Some(result) = result else {
            self.set_body(part, Body::Unavailable);
            cx.notify();
            return;
        };
        let text = match part {
            BodyPart::Posted => result["postData"].as_str(),
            BodyPart::Response if result["base64Encoded"] == true => None,
            BodyPart::Response => result["body"].as_str(),
        };
        self.body_arrived(part, text.map(str::to_owned), cx);
    }

    fn toggle_every_type_shown(&mut self, is_every_type_shown: bool, cx: &mut Context<Self>) {
        self.network.is_every_type_shown = is_every_type_shown;
        self.reset_network_list(cx);
    }

    fn toggle_toolbox_shown(&mut self, cx: &mut Context<Self>) {
        self.network.is_toolbox_shown = !self.network.is_toolbox_shown;
        self.reset_network_list(cx);
    }

    fn change_status_filter(&mut self, status: StatusFilter, cx: &mut Context<Self>) {
        self.network.status = status;
        self.reset_network_list(cx);
    }

    fn keep_on_load(&mut self, is_kept: bool, cx: &mut Context<Self>) {
        self.network.is_kept_on_load = is_kept;
        cx.save(IS_KEPT_ON_LOAD_KEY, &is_kept.to_string());
        cx.notify();
    }

    pub(crate) fn render_network(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.5 * REM))
            .p(px(0.5 * REM))
            .text_size(px(TEXT_XS));
        let shown = self.network.shown();
        let open = self
            .network
            .open_id
            .as_ref()
            .and_then(|id| self.network.requests.get(id));
        if let Some(request) = open {
            let neighbors = neighbors_of(&shown, &request.request_id);
            return content.child(self.render_network_detail(request, neighbors, palette, cx));
        }
        let ids: Vec<String> = shown
            .iter()
            .map(|request| request.request_id.clone())
            .collect();
        let bytes: u64 = shown
            .iter()
            .map(|request| request.encoded_bytes.unwrap_or_default())
            .sum();
        let ids = Rc::new(ids);
        self.sync_network_list(ids.to_vec());
        content
            .child(self.render_network_bar(cx))
            .child(self.render_status_filter(palette, cx))
            .child(self.render_request_list(ids, palette, cx))
            .child(self.render_network_footer((shown.len(), bytes), palette, cx))
    }

    /// Built only for the rows the list draws.
    fn request_row_of(&self, request_id: &str) -> Option<RequestRow> {
        let request = self.network.requests.get(request_id)?;
        let is_replayed = self.network.replayed_ids.contains(request_id);
        let is_mocked = self.mocks.mocked_ids.contains(request_id);
        Some(request_row(request, is_replayed, is_mocked))
    }

    fn render_network_bar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.5 * REM))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.network.filter_input)
                        .small()
                        .cleanable(true),
                ),
            )
            .child(self.render_type_menu(cx))
            .child(self.render_network_menu(cx))
    }

    /// The menu stays open while options are picked.
    fn render_type_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_every_type_shown = self.network.is_every_type_shown;
        let is_toolbox_shown = self.network.is_toolbox_shown;
        let is_body_searched = self.network.body_search.is_on;
        let label = t("debugger.network.types");
        let trigger = Button::new("network-types")
            .outline()
            .small()
            .icon(Icon::new(IconName::ListFilter))
            .selected(!is_every_type_shown)
            .tooltip(label.clone());
        let page = cx.entity().downgrade();
        Popover::new("network-types-popover")
            .anchor(Anchor::TopRight)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let type_row = |is_every: bool, key: &str| {
                    let page = page.clone();
                    let icon = (is_every == is_every_type_shown).then_some(IconName::Check);
                    menu_row(
                        ("network-type", usize::from(is_every)),
                        icon,
                        t(key),
                        &palette,
                    )
                    .on_click(move |_, _, cx| {
                        update_page(&page, cx, move |page, cx| {
                            page.toggle_every_type_shown(is_every, cx)
                        })
                    })
                };
                let toolbox_page = page.clone();
                let toolbox_icon = is_toolbox_shown.then_some(IconName::Check);
                let body_page = page.clone();
                let body_icon = is_body_searched.then_some(IconName::Check);
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(TYPE_MENU_WIDTH))
                    .text_size(px(TEXT_SM))
                    .child(
                        div()
                            .px(px(0.5 * REM))
                            .py(px(0.25 * REM))
                            .text_size(px(TEXT_XS))
                            .text_color(palette.muted_foreground)
                            .child(label.clone()),
                    )
                    .child(type_row(false, "debugger.network.fetchOnly"))
                    .child(type_row(true, "debugger.network.everyType"))
                    .child(div().my(px(0.25 * REM)).h_px().bg(palette.border))
                    .child(
                        menu_row(
                            "network-toolbox",
                            toolbox_icon,
                            t("debugger.network.toolboxShown"),
                            &palette,
                        )
                        .on_click(move |_, _, cx| {
                            update_page(&toolbox_page, cx, |page, cx| page.toggle_toolbox_shown(cx))
                        }),
                    )
                    .child(
                        menu_row(
                            "network-body-search",
                            body_icon,
                            t("debugger.network.searchBodies"),
                            &palette,
                        )
                        .on_click(move |_, _, cx| {
                            update_page(&body_page, cx, |page, cx| page.toggle_body_search(cx))
                        }),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_status_filter(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let last = StatusFilter::ALL.len() - 1;
        div()
            .flex()
            .flex_shrink_0()
            .children(
                StatusFilter::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, status)| {
                        let is_current = self.network.status == status;
                        div()
                            .id(SharedString::from(format!(
                                "network-status-{}",
                                status.key()
                            )))
                            .flex()
                            .items_center()
                            .h(px(STATUS_HEIGHT))
                            .px(px(0.5 * REM))
                            .border_1()
                            .border_color(palette.input)
                            .when(index > 0, |item| item.border_l_0())
                            .when(index == 0, |item| item.rounded_l(px(CONTROL_RADIUS)))
                            .when(index == last, |item| item.rounded_r(px(CONTROL_RADIUS)))
                            .map(|item| {
                                if is_current {
                                    item.bg(palette.selected)
                                } else {
                                    item.hover(|item| item.bg(palette.muted))
                                }
                            })
                            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                                page.change_status_filter(status, cx)
                            }))
                            .child(t(&format!("debugger.network.statuses.{}", status.key())))
                    }),
            )
    }

    /// Follows new requests at the end until the user scrolls up to read.
    fn render_request_list(
        &self,
        ids: Rc<Vec<String>>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if ids.is_empty() {
            let key = if self.network.requests.is_empty() {
                "debugger.network.empty"
            } else {
                "debugger.network.noMatch"
            };
            return div()
                .flex_1()
                .p(px(0.5 * REM))
                .text_color(palette.muted_foreground)
                .child(t(key))
                .into_any_element();
        }
        let page = cx.entity().downgrade();
        let list_state = self.network.list.clone();
        list(list_state, move |index, _, app| {
            let row = ids
                .get(index)
                .zip(page.upgrade())
                .and_then(|(id, page)| page.read(app).request_row_of(id));
            match row {
                Some(row) => render_request_row(&row, &page, app),
                None => div().into_any_element(),
            }
        })
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_network_footer(
        &self,
        (shown, bytes): (usize, u64),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut summary = t_with(
            "debugger.network.summary",
            &[
                ("shown", Param::Number(shown as i64)),
                ("total", Param::Number(self.network.requests.len() as i64)),
                ("size", format_bytes(bytes).as_str().into()),
            ],
        );
        let hidden = self
            .network
            .requests
            .iter()
            .filter(|request| request.is_from_toolbox)
            .count();
        if hidden > 0 && !self.network.is_toolbox_shown {
            let note = t_with(
                "debugger.network.toolboxHidden",
                &[("count", Param::Number(hidden as i64))],
            );
            summary = format!("{summary} · {note}");
        }
        let summary: SharedString = summary.into();
        let summary_title = summary.clone();
        let keep_title: SharedString = t("debugger.network.keepOnLoadTitle").into();
        let page = cx.entity().downgrade();
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.5 * REM))
            .pt(px(0.5 * REM))
            .border_t_1()
            .border_color(palette.border)
            .text_color(palette.muted_foreground)
            .child(
                div()
                    .id("network-summary")
                    .min_w_0()
                    .truncate()
                    .tooltip(move |window, cx| {
                        Tooltip::new(summary_title.clone()).build(window, cx)
                    })
                    .child(summary),
            )
            .child(
                div()
                    .id("network-keep")
                    .ml_auto()
                    .flex_shrink_0()
                    .tooltip(move |window, cx| Tooltip::new(keep_title.clone()).build(window, cx))
                    .child(
                        Checkbox::new("network-keep-box")
                            .xsmall()
                            .checked(self.network.is_kept_on_load)
                            .label(t("debugger.network.keepOnLoad"))
                            .on_click(move |is_checked, _, cx| {
                                let is_kept = *is_checked;
                                update_page(&page, cx, move |page, cx| {
                                    page.keep_on_load(is_kept, cx)
                                })
                            }),
                    ),
            )
            .child(
                Button::new("network-clear")
                    .ghost()
                    .xsmall()
                    .label(t("debugger.network.clear"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                        page.network.clear();
                        cx.notify();
                    })),
            )
    }
}

fn mock_item(menu: PopupMenu, request_id: &str, page: &WeakEntity<DebuggerPage>) -> PopupMenu {
    let (page, request_id) = (page.clone(), request_id.to_owned());
    menu.item(
        PopupMenuItem::new(t("debugger.network.mock"))
            .icon(Icon::new(IconName::FlaskConical))
            .on_click(move |_, window, cx| {
                page.update(cx, |page, cx| page.mock_request(&request_id, window, cx))
                    .ok();
            }),
    )
}

fn update_page(
    page: &WeakEntity<DebuggerPage>,
    cx: &mut gpui::App,
    change: impl FnOnce(&mut DebuggerPage, &mut Context<DebuggerPage>),
) {
    page.update(cx, change).ok();
}

/// The requests shown before and after the open one, which ↑ and ↓ open.
pub(crate) struct Neighbors {
    pub previous_id: Option<String>,
    pub next_id: Option<String>,
}

fn neighbors_of(shown: &[&NetworkRequest], request_id: &str) -> Neighbors {
    let index = shown
        .iter()
        .position(|request| request.request_id == request_id);
    let id_at = |index: Option<usize>| {
        index
            .and_then(|index| shown.get(index))
            .map(|request| request.request_id.clone())
    };
    Neighbors {
        previous_id: id_at(index.and_then(|index| index.checked_sub(1))),
        next_id: id_at(index.map(|index| index + 1)),
    }
}

fn tail_list() -> ListState {
    let list = ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW));
    list.set_follow_mode(FollowMode::Tail);
    list
}

fn render_request_row(
    row: &RequestRow,
    page: &WeakEntity<DebuggerPage>,
    cx: &mut gpui::App,
) -> AnyElement {
    let palette = *cx.palette();
    let request_id = row.request_id.clone();
    let url = row.url.clone();
    let menu_page = page.clone();
    let menu_target = (row.request_id.clone(), row.can_copy_response);
    let page = page.clone();
    let failed_color = |color| {
        if row.is_failed {
            palette.destructive
        } else {
            color
        }
    };
    div()
        .id(SharedString::from(format!("request-{}", row.request_id)))
        .flex()
        .flex_col()
        .w_full()
        .px(px(0.5 * REM))
        .py(px(0.375 * REM))
        .rounded(px(ROW_RADIUS))
        .hover(|item| item.bg(palette.accent))
        .tooltip(move |window, cx| Tooltip::new(url.clone()).build(window, cx))
        .on_click(move |_, window, cx| {
            let request_id = request_id.clone();
            page.update(cx, |page, cx| page.open_request(&request_id, window, cx))
                .ok();
        })
        .context_menu(move |menu, _, _| {
            let menu = mock_item(menu, &menu_target.0, &menu_page).separator();
            copy_menu(menu, (&menu_target.0, menu_target.1), &menu_page)
        })
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(0.5 * REM))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(METHOD_WIDTH))
                        .font_family(MONO_FONT)
                        .text_color(palette.muted_foreground)
                        .child(row.method.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(failed_color(palette.foreground))
                        .child(row.name.clone()),
                )
                .when(row.is_mocked, |line| {
                    line.child(
                        div()
                            .flex_shrink_0()
                            .text_color(palette.edited)
                            .child(t("debugger.network.mocked")),
                    )
                })
                .when(row.is_replayed, |line| {
                    line.child(
                        div()
                            .flex_shrink_0()
                            .text_color(palette.primary_ink)
                            .child(t("debugger.network.replayed")),
                    )
                })
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(MONO_FONT)
                        .text_color(failed_color(palette.foreground))
                        .child(row.status.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(0.5 * REM))
                .pl(px(METHOD_WIDTH + 0.5 * REM))
                .text_color(palette.muted_foreground)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(MONO_FONT)
                        .child(row.path.clone()),
                )
                .child(div().flex_shrink_0().child(row.timing.clone())),
        )
        .into_any_element()
}
