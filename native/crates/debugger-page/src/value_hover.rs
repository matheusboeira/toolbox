use std::time::Duration;

use gpui::{
    Anchor, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Point, StatefulInteractiveElement as _, Styled as _, anchored, deferred, div, point, px,
};
use serde_json::{Value, json};
use toolbox_theme::{ActivePalette as _, REM};

use crate::{
    code::LINE_HEIGHT,
    files::TEXT_XS,
    hover_expression::expression_at,
    inspect::Inspection,
    page::DebuggerPage,
    protocol::Reply,
    variables::{RowParent, Variable, child_path, variable_of, variable_rows},
};

const HOVER_PAUSE: Duration = Duration::from_millis(150);
const HOVER_PATH: &str = "hover";
const LINE_DISTANCE: f32 = 8.;
const CARD_MIN_WIDTH: f32 = 16. * REM;
const CARD_MAX_WIDTH: f32 = 32. * REM;
const CARD_MAX_HEIGHT: f32 = 20. * REM;
const CARD_RADIUS: f32 = 0.5 * REM;

/// A value read under the pointer. `position` is the pointer's, in window pixels.
#[derive(Clone, Debug)]
pub struct HoveredValue {
    pub variable: Variable,
    pub position: Point<Pixels>,
}

pub struct HoverRequest {
    pub expression: String,
    pub call_frame_id: String,
    pub position: Point<Pixels>,
}

impl Inspection {
    /// Another frame may name another value the same way, so a new hover starts closed.
    fn forget_hover_rows(&mut self) {
        let prefix = child_path(HOVER_PATH, "");
        self.open_paths.retain(|path| !path.starts_with(&prefix));
        self.children.retain(|path, _| !path.starts_with(&prefix));
        self.loaded_objects
            .retain(|path, _| !path.starts_with(&prefix));
    }
}

impl DebuggerPage {
    /// Names are read only while paused in the file shown, so they belong to the frame being looked at.
    pub(crate) fn is_hover_source(&self) -> bool {
        let shown = self.open_files.current.as_ref().map(|place| &place.url);
        self.selected_frame()
            .is_some_and(|frame| Some(&frame.source_url) == shown)
    }

    fn after_pause(
        &mut self,
        action: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.hover_task = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(HOVER_PAUSE).await;
            page.update(cx, action).ok();
        }));
    }

    pub(crate) fn hover_text(
        &mut self,
        text: &str,
        index: Option<usize>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(expression) = index.and_then(|index| expression_at(text, index)) else {
            self.leave_hover(cx);
            return;
        };
        self.after_pause(move |page, _| page.evaluate_hover(expression, position), cx);
    }

    pub(crate) fn leave_hover(&mut self, cx: &mut Context<Self>) {
        self.after_pause(
            |page, cx| {
                if !page.is_hover_kept {
                    page.inspection.hovered = None;
                    page.hover_generation += 1;
                    cx.notify();
                }
            },
            cx,
        );
    }

    /// Getters may run, but anything that changes the page fails instead, as the browser's own hover does.
    fn evaluate_hover(&mut self, expression: String, position: Point<Pixels>) {
        let Some(call_frame_id) = self
            .selected_frame()
            .map(|frame| frame.call_frame_id.clone())
        else {
            return;
        };
        let params = json!({
            "callFrameId": call_frame_id,
            "expression": expression,
            "silent": true,
            "throwOnSideEffect": true,
        });
        let request = HoverRequest {
            expression,
            call_frame_id,
            position,
        };
        self.call_in_tab(
            Reply::Hover(request),
            "Debugger.evaluateOnCallFrame",
            params,
        );
    }

    /// An answer for a frame no longer selected, or one that threw, shows nothing.
    pub(crate) fn hover_evaluated(
        &mut self,
        request: HoverRequest,
        result: &Value,
        cx: &mut Context<Self>,
    ) {
        let selected = self
            .selected_frame()
            .map(|frame| frame.call_frame_id.as_str());
        if selected != Some(request.call_frame_id.as_str()) {
            return;
        }
        self.inspection.forget_hover_rows();
        self.inspection.hovered = result
            .get("exceptionDetails")
            .is_none()
            .then(|| HoveredValue {
                variable: variable_of(&request.expression, &result["result"]),
                position: request.position,
            });
        cx.notify();
    }

    /// Above the hovered line, so the code being read stays in view.
    pub(crate) fn render_value_hover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hovered = self.inspection.hovered.as_ref()?;
        let palette = *cx.palette();
        let parent = RowParent {
            path: HOVER_PATH,
            depth: 0,
            owner: None,
        };
        let rows = variable_rows(
            &parent,
            std::slice::from_ref(&hovered.variable),
            &self.inspection.tree(),
        );
        let elements: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| self.render_variable_row(HOVER_PATH, index, row, &palette, cx))
            .collect();
        let bottom = hovered.position.y - px(LINE_HEIGHT / 2. + LINE_DISTANCE);
        let card = div()
            .id("value-hover")
            .occlude()
            .flex()
            .flex_col()
            .min_w(px(CARD_MIN_WIDTH))
            .max_w(px(CARD_MAX_WIDTH))
            .max_h(px(CARD_MAX_HEIGHT))
            .overflow_y_scroll()
            .p(px(0.375 * REM))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.popover)
            .shadow_md()
            .text_size(px(TEXT_XS))
            .on_hover(cx.listener(|page, is_hovered: &bool, _, cx| {
                page.is_hover_kept = *is_hovered;
                if *is_hovered {
                    page.hover_task = None;
                } else {
                    page.leave_hover(cx);
                }
            }))
            .children(elements);
        let overlay = anchored()
            .position(point(hovered.position.x, bottom))
            .anchor(Anchor::BottomLeft)
            .snap_to_window()
            .child(card);
        Some(deferred(overlay).into_any_element())
    }
}
