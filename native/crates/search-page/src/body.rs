use gpui::{
    AppContext as _, Context, DragMoveEvent, Empty, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, px, relative,
};
use toolbox_theme::{ActivePalette as _, REM};

use crate::{
    page::SearchPage,
    split::{SPLIT_KEY_STEP, clamp_split, split_at},
};

/// The web UI's `1rem` grid column the handle sits in.
const HANDLE_WIDTH: f32 = REM;

/// What the split handle drags: nothing is drawn under the pointer.
#[derive(Clone)]
struct SplitDrag;

impl Render for SplitDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl SearchPage {
    pub(crate) fn render_body(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let body = div().id("search-body").flex().flex_1().min_h_0();
        if !self.is_showing_results {
            return body.child(self.render_start(cx));
        }
        if self.rows.is_empty() {
            return body.child(self.render_results(cx));
        }

        body.on_drag_move(
            cx.listener(|page, event: &DragMoveEvent<SplitDrag>, _, cx| {
                let bounds = event.bounds;
                page.split = split_at(
                    event.event.position.x.into(),
                    bounds.left().into(),
                    bounds.size.width.into(),
                );
                cx.notify();
            }),
        )
        .on_drop(cx.listener(|page, _: &SplitDrag, _, cx| page.save_split(cx)))
        .child(
            div()
                .flex()
                .flex_none()
                .min_w_0()
                .w(relative(self.split))
                .child(self.render_results(cx)),
        )
        .child(self.render_split_handle(window, cx))
        .child(self.render_preview(cx))
    }

    fn render_split_handle(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let is_focused = self.split_focus.is_focused(window);

        div()
            .id("split-handle")
            .group("split-handle")
            .track_focus(&self.split_focus)
            .flex()
            .flex_none()
            .justify_center()
            .w(px(HANDLE_WIDTH))
            .h_full()
            .cursor_col_resize()
            .on_key_down(cx.listener(Self::step_split))
            .on_drag(SplitDrag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .child(
                div()
                    .id("split-line")
                    .w(px(1.))
                    .h_full()
                    .group_hover("split-handle", |line| line.bg(palette.border))
                    .group_active("split-handle", |line| line.bg(palette.primary))
                    .when(is_focused, |line| line.bg(palette.ring)),
            )
    }

    fn step_split(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let step = match event.keystroke.key.as_str() {
            "left" => -SPLIT_KEY_STEP,
            "right" => SPLIT_KEY_STEP,
            _ => return,
        };
        self.split = clamp_split(self.split + step);
        self.save_split(cx);
        cx.stop_propagation();
    }
}
