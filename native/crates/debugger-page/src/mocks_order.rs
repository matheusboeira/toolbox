use gpui::{
    Context, Div, InteractiveElement as _, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::{Icon, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_theme::{Palette, REM};

use crate::{mock_rules::move_rule, page::DebuggerPage};

const GRIP_ICON_SIZE: f32 = 0.875 * REM;
const GRIP_RADIUS: f32 = 0.25 * REM;

/// Rules move by their grip: dragged onto another rule, or with Alt and the arrows once the grip was pressed. The
/// order decides which rule answers a call two rules take.
#[derive(Default)]
pub struct RuleOrder {
    pub dragging: Option<String>,
    pub drop_target: Option<String>,
    /// The rule Alt and the arrows move: the one whose grip was pressed last.
    pub moving: Option<String>,
}

impl DebuggerPage {
    fn start_rule_drag(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let order = &mut self.mocks.order;
        order.dragging = Some(id.to_owned());
        order.moving = Some(id.to_owned());
        window.focus(&self.mocks.list_focus, cx);
        cx.notify();
    }

    pub(crate) fn drag_rule_over(&mut self, id: &str, cx: &mut Context<Self>) {
        let order = &mut self.mocks.order;
        if order.dragging.is_none() || order.drop_target.as_deref() == Some(id) {
            return;
        }
        order.drop_target = Some(id.to_owned());
        cx.notify();
    }

    /// The dragged rule takes the target's place, as the web UI's list does.
    pub(crate) fn finish_rule_drag(&mut self, cx: &mut Context<Self>) {
        let order = &mut self.mocks.order;
        let (Some(dragged), target) = (order.dragging.take(), order.drop_target.take()) else {
            return;
        };
        let target_index = target
            .filter(|target| *target != dragged)
            .and_then(|target| self.mocks.rules.iter().position(|rule| rule.id == target));
        match target_index {
            Some(index) => self.change_rules(|rules| move_rule(rules, &dragged, index), cx),
            None => cx.notify(),
        }
    }

    pub(crate) fn cancel_rule_drag(&mut self, cx: &mut Context<Self>) {
        let order = &mut self.mocks.order;
        if order.dragging.take().is_some() {
            order.drop_target = None;
            cx.notify();
        }
    }

    pub(crate) fn move_rule_by_key(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.mocks.order.moving.clone() else {
            return;
        };
        let Some(index) = self.mocks.rules.iter().position(|rule| rule.id == id) else {
            return;
        };
        let target = match (event.keystroke.key.as_str(), event.keystroke.modifiers.alt) {
            ("up", true) => index.checked_sub(1),
            ("down", true) => Some(index + 1),
            _ => None,
        };
        let Some(target) = target else {
            return;
        };
        cx.stop_propagation();
        self.change_rules(|rules| move_rule(rules, &id, target), cx);
    }

    pub(crate) fn render_rule_grip(
        &self,
        id: &str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let order = &self.mocks.order;
        let is_moving =
            order.moving.as_deref() == Some(id) || order.dragging.as_deref() == Some(id);
        let foreground = palette.foreground;
        let grabbed = id.to_owned();
        div()
            .id(SharedString::from(format!("mock-grip-{id}")))
            .flex()
            .flex_shrink_0()
            .items_center()
            .self_stretch()
            .px(px(0.125 * REM))
            .rounded(px(GRIP_RADIUS))
            .cursor_grab()
            .text_color(if is_moving {
                foreground
            } else {
                palette.muted_foreground
            })
            .hover(move |grip| grip.text_color(foreground))
            .tooltip(|window, cx| Tooltip::new(t("debugger.mocks.move")).build(window, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |page, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    page.start_rule_drag(&grabbed, window, cx);
                }),
            )
            .child(Icon::new(IconName::GripVertical).size(px(GRIP_ICON_SIZE)))
    }

    pub(crate) fn rule_drag_listener(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> impl Fn(&MouseMoveEvent, &mut Window, &mut gpui::App) + 'static {
        let id = id.to_owned();
        cx.listener(move |page, _: &MouseMoveEvent, _, cx| page.drag_rule_over(&id, cx))
    }
}
