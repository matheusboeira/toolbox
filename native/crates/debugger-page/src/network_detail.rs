use std::rc::Rc;

use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, InteractiveElement as _, IntoElement,
    KeyDownEvent, ListHorizontalSizingBehavior, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    uniform_list,
};
use gpui_base::SelectableText;
use gpui_component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    notification::Notification,
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use search_page::syntax::{LineColors, colors_for};
use toolbox_i18n::{Param, format_bytes, t, t_with};
use toolbox_theme::{MONO_FONT, Palette, REM};

use crate::{
    code::{LINE_HEIGHT, syntax_highlights},
    network::{Body, BodyPart, Neighbors},
    network_requests::{NetworkRequest, pretty_body},
    page::DebuggerPage,
    sidebar::Heading,
};

const MAX_SHOWN_BODY_LINES: usize = 2000;
const MAX_BODY_HEIGHT: f32 = 24. * REM;
const JSON_SYNTAX: &str = "body.json";
const BADGE_RADIUS: f32 = 0.375 * REM;
const BODY_RADIUS: f32 = 0.375 * REM;
const RESPONSE_HEADERS: &str = "network-response-headers";
const REQUEST_HEADERS: &str = "network-request-headers";
/// The detail's selectable runs in reading order: each part numbers its own runs from its start.
const URL_ORDER: u64 = 0;
const POSTED_ORDER: u64 = 1 << 32;
const RESPONSE_ORDER: u64 = 2 << 32;
const RESPONSE_HEADERS_ORDER: u64 = 3 << 32;
const REQUEST_HEADERS_ORDER: u64 = 4 << 32;

/// A body as it came, for copying, and as it shows: JSON indented and colored, cut at `MAX_SHOWN_BODY_LINES`.
pub struct BodyText {
    pub raw: String,
    pub lines: Vec<String>,
    pub is_cut: bool,
    pub colors: Vec<LineColors>,
}

fn body_text(raw: String) -> (BodyText, bool) {
    let (pretty, is_json) = pretty_body(&raw);
    let all_lines: Vec<&str> = pretty.split('\n').collect();
    let lines = all_lines
        .iter()
        .take(MAX_SHOWN_BODY_LINES)
        .map(|line| (*line).to_owned())
        .collect();
    let body = BodyText {
        raw,
        lines,
        is_cut: all_lines.len() > MAX_SHOWN_BODY_LINES,
        colors: Vec::new(),
    };
    (body, is_json)
}

impl DebuggerPage {
    pub(crate) fn set_body(&mut self, part: BodyPart, body: Body) {
        match part {
            BodyPart::Posted => self.network.posted = Some(body),
            BodyPart::Response => self.network.response = Some(body),
        }
    }

    fn body_of(&self, part: BodyPart) -> Option<&Body> {
        match part {
            BodyPart::Posted => self.network.posted.as_ref(),
            BodyPart::Response => self.network.response.as_ref(),
        }
    }

    /// JSON is colored off the main thread; the plain text shows until the colors come.
    pub(crate) fn body_arrived(
        &mut self,
        part: BodyPart,
        text: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(text) = text else {
            self.set_body(part, Body::None);
            cx.notify();
            return;
        };
        let (body, is_json) = body_text(text);
        let lines = body.lines.clone();
        self.set_body(part, Body::Text(Rc::new(body)));
        cx.notify();
        if !is_json {
            return;
        }
        let coloring = cx
            .background_executor()
            .spawn(async move { colors_for(JSON_SYNTAX, &lines).unwrap_or_default() });
        self.network.coloring.push(cx.spawn(async move |page, cx| {
            let colors = coloring.await;
            page.update(cx, |page, cx| page.body_colored(part, colors, cx))
                .ok();
        }));
    }

    fn body_colored(&mut self, part: BodyPart, colors: Vec<LineColors>, cx: &mut Context<Self>) {
        let Some(Body::Text(body)) = self.body_of(part) else {
            return;
        };
        let colored = BodyText {
            raw: body.raw.clone(),
            lines: body.lines.clone(),
            is_cut: body.is_cut,
            colors,
        };
        self.set_body(part, Body::Text(Rc::new(colored)));
        cx.notify();
    }

    fn open_neighbor(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.network.open_id.clone() else {
            return;
        };
        let shown = self.network.shown();
        let index = shown.iter().position(|request| request.request_id == open);
        let neighbor = match (event.keystroke.key.as_str(), index) {
            ("up", Some(index)) => index.checked_sub(1).and_then(|index| shown.get(index)),
            ("down", Some(index)) => shown.get(index + 1),
            _ => None,
        };
        let Some(request_id) = neighbor.map(|request| request.request_id.clone()) else {
            return;
        };
        cx.stop_propagation();
        self.open_request(&request_id, window, cx);
    }

    /// ↑ and ↓ walk the list while the detail has the keys.
    pub(crate) fn render_network_detail(
        &self,
        request: &NetworkRequest,
        neighbors: Neighbors,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_finished = request.finished_at.is_some() && request.failure.is_none();
        div()
            .id("network-detail")
            .track_focus(&self.network.detail_focus)
            .on_key_down(cx.listener(Self::open_neighbor))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.75 * REM))
            .overflow_y_scroll()
            .child(self.render_detail_navigation(neighbors, cx))
            .child(
                div().font_family(MONO_FONT).child(
                    SelectableText::new(
                        "network-url",
                        format!("{} {}", request.method, request.url),
                    )
                    .document_order(URL_ORDER),
                ),
            )
            .child(render_facts(
                request,
                self.network.replayed_ids.contains(&request.request_id),
                palette,
            ))
            .child(self.render_request_actions(request, cx))
            .when(request.has_post_data, |detail| {
                match &self.network.body_editor {
                    Some(editor) => {
                        detail.child(self.render_body_editor(editor, request, palette, cx))
                    }
                    None => detail.child(self.render_body(BodyPart::Posted, palette, cx)),
                }
            })
            .when(is_finished, |detail| {
                detail.child(self.render_body(BodyPart::Response, palette, cx))
            })
            .child(self.render_headers(
                (RESPONSE_HEADERS, "debugger.network.responseHeaders"),
                (&request.response_headers, RESPONSE_HEADERS_ORDER),
                palette,
                cx,
            ))
            .child(self.render_headers(
                (REQUEST_HEADERS, "debugger.network.requestHeaders"),
                (&request.request_headers, REQUEST_HEADERS_ORDER),
                palette,
                cx,
            ))
            .into_any_element()
    }

    fn render_detail_navigation(&self, neighbors: Neighbors, cx: &mut Context<Self>) -> Div {
        let step = |id: &'static str, icon: IconName, (label, target): (&str, Option<String>)| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(Icon::new(icon))
                .tooltip(t(label))
                .disabled(target.is_none())
                .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                    if let Some(request_id) = &target {
                        page.open_request(request_id, window, cx);
                    }
                }))
        };
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.25 * REM))
            .child(
                Button::new("network-back")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(IconName::ChevronLeft))
                    .label(t("debugger.network.back"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                        page.network.close_request();
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(step(
                "network-previous",
                IconName::ChevronUp,
                ("debugger.network.previous", neighbors.previous_id),
            ))
            .child(step(
                "network-next",
                IconName::ChevronDown,
                ("debugger.network.next", neighbors.next_id),
            ))
    }

    fn render_body(&self, part: BodyPart, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let title = t(match part {
            BodyPart::Posted => "debugger.network.posted",
            BodyPart::Response => "debugger.network.response",
        });
        let body = self.body_of(part).cloned().unwrap_or(Body::Loading);
        let header = div()
            .flex()
            .items_center()
            .gap(px(0.25 * REM))
            .text_color(palette.muted_foreground)
            .child(div().truncate().child(title));
        let (header, content) = match body {
            Body::Text(text) if !text.raw.is_empty() => (
                header.child(copy_button(part, Rc::clone(&text), cx)),
                render_body_text(text, part, palette).into_any_element(),
            ),
            other => (
                header,
                div()
                    .text_color(palette.muted_foreground)
                    .child(t(body_note_key(&other)))
                    .into_any_element(),
            ),
        };
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(0.25 * REM))
            .child(header)
            .child(content)
    }

    fn render_headers(
        &self,
        (id, title_key): (&'static str, &str),
        (headers, first_order): (&[(String, String)], u64),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let heading = Heading {
            id,
            title: t(title_key),
            count: Some(headers.len()),
        };
        let section = self.render_section(heading, Vec::new(), cx);
        if !self.is_section_open(id) {
            return section.flex_shrink_0();
        }
        section
            .flex_shrink_0()
            .font_family(MONO_FONT)
            .children(headers.iter().enumerate().map(|(index, (name, value))| {
                let title: SharedString = value.clone().into();
                let order = first_order + 2 * index as u64;
                let run = |part: &str, text: &String, order: u64| {
                    SelectableText::new(
                        SharedString::from(format!("{id}-{part}-{index}")),
                        text.clone(),
                    )
                    .document_order(order)
                };
                div()
                    .id(SharedString::from(format!("{id}-{index}")))
                    .flex()
                    .gap(px(0.75 * REM))
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(palette.muted_foreground)
                            .child(run("name", name, order)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(run("value", value, order + 1)),
                    )
            }))
    }
}

fn body_note_key(body: &Body) -> &'static str {
    match body {
        Body::Loading => "debugger.network.loading",
        Body::None => "debugger.network.noBody",
        Body::Unavailable => "debugger.network.unavailable",
        Body::Text(_) => "debugger.network.emptyBody",
    }
}

/// The body is copied on click, not on every frame the button is drawn.
fn copy_button(part: BodyPart, text: Rc<BodyText>, cx: &mut Context<DebuggerPage>) -> Button {
    let id = match part {
        BodyPart::Posted => "copy-posted",
        BodyPart::Response => "copy-response",
    };
    Button::new(id)
        .outline()
        .xsmall()
        .icon(Icon::new(IconName::Copy))
        .label(t("debugger.network.copy"))
        .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.raw.clone()));
            window.push_notification(Notification::success(t("debugger.network.copied")), cx);
        }))
}

/// Only the lines in view are drawn: the box scrolls on its own, up to `MAX_BODY_HEIGHT`.
/// shortcut: a selection copies only the lines drawn, the Copy button has the whole body, draw the selected lines if
/// longer selections turn out common.
fn render_body_text(text: Rc<BodyText>, part: BodyPart, palette: &Palette) -> Div {
    let (id, first_order) = match part {
        BodyPart::Posted => ("posted-lines", POSTED_ORDER),
        BodyPart::Response => ("response-lines", RESPONSE_ORDER),
    };
    let palette = *palette;
    let height = (text.lines.len() as f32 * LINE_HEIGHT).min(MAX_BODY_HEIGHT);
    let is_cut = text.is_cut;
    let lines = uniform_list(id, text.lines.len(), move |range, _, _| {
        range
            .map(|index| {
                let colors = text.colors.get(index).map_or(&[][..], Vec::as_slice);
                let (line, highlights) = syntax_highlights(&text.lines[index], colors, &palette);
                div().h(px(LINE_HEIGHT)).whitespace_nowrap().child(
                    SelectableText::new((id, index), line)
                        .highlights(highlights)
                        .document_order(first_order + index as u64),
                )
            })
            .collect()
    })
    .h(px(height))
    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained);
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .p(px(0.5 * REM))
                .rounded(px(BODY_RADIUS))
                .border_1()
                .border_color(palette.border)
                .bg(palette.background)
                .font_family(MONO_FONT)
                .child(lines),
        )
        .when(is_cut, |body| {
            body.child(
                div()
                    .pt(px(0.25 * REM))
                    .text_color(palette.muted_foreground)
                    .child(t_with(
                        "debugger.network.bodyCut",
                        &[("count", Param::Number(MAX_SHOWN_BODY_LINES as i64))],
                    )),
            )
        })
}

fn badge(text: String, is_failure: bool, palette: &Palette) -> Div {
    let (background, color) = if is_failure {
        (palette.destructive, palette.background)
    } else {
        (palette.muted, palette.foreground)
    };
    div()
        .px(px(0.5 * REM))
        .py(px(0.125 * REM))
        .rounded(px(BADGE_RADIUS))
        .bg(background)
        .text_color(color)
        .child(text)
}

fn render_facts(request: &NetworkRequest, is_replayed: bool, palette: &Palette) -> Div {
    let status = match (&request.failure, request.status) {
        (Some(reason), _) => t_with(
            "debugger.network.failure",
            &[("reason", reason.as_str().into())],
        ),
        (None, Some(status)) => format!("{status} {}", request.status_text),
        (None, None) => t("debugger.network.pending"),
    };
    let duration = request.duration_milliseconds().map(|milliseconds| {
        t_with(
            "debugger.network.duration",
            &[("milliseconds", Param::Number(milliseconds as i64))],
        )
    });
    div()
        .flex()
        .flex_wrap()
        .flex_shrink_0()
        .gap(px(0.375 * REM))
        .child(badge(status, request.is_failed(), palette))
        .children(duration.map(|duration| badge(duration, false, palette)))
        .children(
            request
                .encoded_bytes
                .map(|bytes| badge(format_bytes(bytes), false, palette)),
        )
        .child(badge(request.resource_type.clone(), false, palette))
        .when(is_replayed, |facts| {
            facts.child(
                badge(t("debugger.network.replayed"), false, palette)
                    .bg(palette.primary)
                    .text_color(palette.primary_foreground),
            )
        })
}
