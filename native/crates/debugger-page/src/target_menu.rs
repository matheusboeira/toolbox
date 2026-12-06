use gpui::{
    Anchor, ClickEvent, Context, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Icon,
    button::Button,
    popover::{Popover, PopoverState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, Palette, REM};

use crate::{
    page::{DebuggerPage, TargetTab, browser_key},
    urls::{origin_of, path_of},
};

pub(crate) const MENU_GAP: f32 = 8.;
pub(crate) const MENU_WIDTH: f32 = 16. * REM;
const TARGET_MAX_WIDTH: f32 = 28. * REM;
const ROW_HEIGHT: f32 = 2. * REM;
const ROW_RADIUS: f32 = 0.375 * REM;
const DOT_SIZE: f32 = 0.5 * REM;
const ICON_SIZE: f32 = REM;
const TEXT_XS: f32 = 0.75 * REM;
pub(crate) const TEXT_SM: f32 = 0.875 * REM;
const SCHEMES: [&str; 2] = ["http://", "https://"];

/// A tab with no title of its own reports its address as the title, which the origin next to it already shows.
fn tab_name(tab: &TargetTab) -> String {
    if !tab.title.is_empty() && tab.title != tab.url {
        return tab.title.clone();
    }
    let path = path_of(&tab.url);
    if path == "/" { String::new() } else { path }
}

fn short_origin(url: &str) -> Option<String> {
    let origin = origin_of(url)?;
    let short = SCHEMES
        .iter()
        .find_map(|scheme| origin.strip_prefix(scheme))
        .unwrap_or(origin);
    Some(short.to_owned())
}

pub(crate) fn menu_row(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    label: String,
    palette: &Palette,
) -> Stateful<Div> {
    let accent = palette.accent;
    disabled_menu_row(id, icon, label).hover(move |row| row.bg(accent))
}

/// A row with no hover, for an option that does not apply right now.
pub(crate) fn disabled_menu_row(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    label: String,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(0.5 * REM))
        .h(px(ROW_HEIGHT))
        .px(px(0.5 * REM))
        .rounded(px(ROW_RADIUS))
        .child(
            div()
                .flex_shrink_0()
                .size(px(ICON_SIZE))
                .children(icon.map(|icon| Icon::new(icon).size(px(ICON_SIZE)))),
        )
        .child(div().truncate().child(label))
}

fn menu_label(palette: &Palette) -> Div {
    div()
        .px(px(0.5 * REM))
        .py(px(0.375 * REM))
        .text_size(px(TEXT_XS))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.muted_foreground)
        .child(t("debugger.tab"))
}

impl DebuggerPage {
    /// Browser, tab and origin read as one target; switching tabs and disconnecting live in its menu.
    pub(crate) fn render_target_menu(&self, palette: &Palette, cx: &mut Context<Self>) -> Popover {
        let tab = self
            .tabs
            .iter()
            .find(|known| Some(&known.target_id) == self.tab_id.as_ref());
        let name = tab.map_or_else(|| t("debugger.pickTab"), tab_name);
        let origin = tab.and_then(|tab| short_origin(&tab.url));
        let browser = t(&format!("debugger.browsers.{}", browser_key(self.browser)));
        let summary = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(0.5 * REM))
            .text_size(px(TEXT_SM))
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(DOT_SIZE))
                    .rounded_full()
                    .bg(palette.running),
            )
            .child(div().flex_shrink_0().child(browser))
            .when(!name.is_empty(), |row| {
                row.child(div().truncate().child(format!("· {name}")))
            })
            .children(origin.map(|origin| {
                div()
                    .flex_shrink_0()
                    .text_color(palette.muted_foreground)
                    .child(origin)
            }))
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(px(ICON_SIZE))
                    .text_color(palette.muted_foreground),
            );
        let trigger = Button::new("target-menu")
            .outline()
            .max_w(px(TARGET_MAX_WIDTH))
            .child(summary);
        let tabs = self.tabs.clone();
        let tab_id = self.tab_id.clone();
        let page = cx.entity().downgrade();

        Popover::new("target-menu-popover")
            .anchor(Anchor::TopLeft)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let tab_rows = tabs.iter().enumerate().map(|(index, tab)| {
                    let page = page.clone();
                    let target_id = tab.target_id.clone();
                    let label = if tab.title.is_empty() {
                        tab.url.clone()
                    } else {
                        tab.title.clone()
                    };
                    let icon = (Some(&tab.target_id) == tab_id.as_ref()).then_some(IconName::Check);
                    let full_label: SharedString = label.clone().into();
                    menu_row(("target-tab", index), icon, label, &palette)
                        .tooltip(move |window, cx| {
                            Tooltip::new(full_label.clone()).build(window, cx)
                        })
                        .on_click(cx.listener(move |state, _: &ClickEvent, window, cx| {
                            state.dismiss(window, cx);
                            page.update(cx, |page, cx| page.attach(&target_id, cx)).ok();
                        }))
                });
                let refreshing = page.clone();
                let disconnecting = page.clone();
                let refresh = menu_row(
                    "refresh-tabs",
                    Some(IconName::RefreshCw),
                    t("debugger.refreshTabs"),
                    &palette,
                )
                .on_click(cx.listener(move |state, _: &ClickEvent, window, cx| {
                    state.dismiss(window, cx);
                    refreshing
                        .update(cx, |page, _| page.refresh_tabs(false))
                        .ok();
                }));
                let disconnect = menu_row(
                    "disconnect",
                    Some(IconName::Unplug),
                    t("debugger.disconnect"),
                    &palette,
                )
                .on_click(cx.listener(move |state, _: &ClickEvent, window, cx| {
                    state.dismiss(window, cx);
                    disconnecting
                        .update(cx, |page, cx| page.disconnect(cx))
                        .ok();
                }));

                div()
                    .flex()
                    .flex_col()
                    .w(px(MENU_WIDTH))
                    .text_size(px(TEXT_SM))
                    .child(menu_label(&palette))
                    .children(tab_rows)
                    .child(div().my(px(0.25 * REM)).h(px(1.)).bg(palette.border))
                    .child(refresh)
                    .child(disconnect)
                    .into_any_element()
            })
    }
}
